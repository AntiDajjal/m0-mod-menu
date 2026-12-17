//! Built-in headless **DLSS 5 Neural Rendering & Frame Generation Engine** (`v3.1.0`).
//!
//! Replaces the external Python/pygame `NeuralScreen.exe` app completely:
//! - Zero external UI popups, zero tray icon, zero Python runtime, zero manual `Num5` window lock.
//! - Runs the standalone native `nvngx.dll --live` worker completely hidden (`CREATE_NO_WINDOW`) at
//!   normal CPU & GPU priority (`NS_GPU_PRIORITY=normal`) with Windows 11 Anti-EcoQoS
//!   (`SetProcessInformation` `ProcessPowerThrottling` + `IGNORE_TIMER_RESOLUTION`) and a
//!   Windows Job Object (`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`) so `larp.exe`/`vodka.exe` never
//!   gets starved or leaves an orphaned overlay window even on a hard crash.
//! - Defaults to hardware-paced 10-bit FP16 Desktop Duplication (`DDA1` via `IDXGIOutput5`) with
//!   optional per-window capture (`WGCW` for OBS/Discord capture), automatic Blackwell hardware
//!   optical flow (`NS_MOTION_BACKEND=nvofa`, 0% CPU), Temporal Edit Stabilizer (`NS_STAB=1`),
//!   Matched Residual Composite (`NS_NR_SMALL=1`), drift-resistant monotonic `FramePacer` (default
//!   `60 FPS` cap), automatic HDR10/SDR sync, and debounced Alt-Tab suspend/resume.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

use crate::config::{
    BoostConfig, Dlss5ArchSpoofMode, Dlss5CaptureMode, Dlss5HdrMode, Dlss5NrPreset,
    HardwareProfile, resolve_larp_root, resolve_stuff_dir,
};

// ---------------------------------------------------------------------------
// Upstream Provenance & Pinned SHA-256 Checksums (perseval-BLR/NeuralScreen v2.7.1)
// ---------------------------------------------------------------------------

/// Official upstream repository providing the open-source `nvngx.dll` C++ worker host
/// (`native/dlss5-feed-host64.cpp`, PolyForm Strict 1.0.0) and NVIDIA NGX DLSS 5 binaries.
pub const NEURALSCREEN_UPSTREAM_REPO: &str = "https://github.com/perseval-BLR/NeuralScreen";
pub const NEURALSCREEN_HOST_SOURCE_URL: &str =
    "https://github.com/perseval-BLR/NeuralScreen/blob/v2.7.1/native/dlss5-feed-host64.cpp";
pub const NEURALSCREEN_RELEASE_VERSION: &str = "v2.7.1";
pub const NEURALSCREEN_ARCHIVE_NAME: &str = "neuralscreen-v2.7.1-full.zip";
pub const NEURALSCREEN_ARCHIVE_HOST: &str = "github.com";
pub const NEURALSCREEN_ARCHIVE_PATH: &str =
    "/perseval-BLR/NeuralScreen/releases/download/v2.7.1/neuralscreen-v2.7.1-full.zip";
pub const NEURALSCREEN_ARCHIVE_URL: &str =
    "https://github.com/perseval-BLR/NeuralScreen/releases/download/v2.7.1/neuralscreen-v2.7.1-full.zip";
pub const NEURALSCREEN_ARCHIVE_SIZE_BYTES: u64 = 229_282_925;
pub const NEURALSCREEN_ARCHIVE_SHA256: &str =
    "b9e2eb4f80d99d2d61f19e284fdfce5cfdcf48e2d028ad2dd75235ee7cab9816";

/// Prior `v2.7.0` `nvngx.dll` host hash preserved for backwards-compatible runtime verification
/// on installs that have not re-downloaded `v2.7.1` yet.
pub const NEURALSCREEN_V270_NVNGX_SHA256: &str =
    "eca29836b809edb072f9bb001c854bb9e02a13d0935d3810c330e0fc208112cd";

/// Exact NIST FIPS 180-4 SHA-256 checksums for all 5 native DLLs inside `native/` of
/// `perseval-BLR/NeuralScreen v2.7.1` (`neuralscreen-v2.7.1-full.zip`).
pub const NEURALSCREEN_PINNED_DLLS: &[(&str, &str)] = &[
    (
        "nvngx.dll",
        "02ff93a6b0ca39723e977a69f74aee9b210f5d669d1a50a1845d4ebe940cd657",
    ),
    (
        "nvngx_dlssnr.dll",
        "dcc0dc2414aedec4a8e084647070383be068554042587180c20c784d4772d36f",
    ),
    (
        "nvngx_dlssg.dll",
        "8d59d49b36410dd6b62fef2503a5871d347415bd85d943fa0848563a95dd50c7",
    ),
    (
        "Spout.dll",
        "4c505aa59ce56d41135e3eb67fd9c4b30a2817ff1e14edca11abcb4b9148941e",
    ),
    (
        "SpoutDX.dll",
        "c7671954d34fbdc262486908a1263da33ff0b8ff91663112fa6e5051399abb3c",
    ),
];

/// Looks up the pinned upstream `NeuralScreen v2.7.0` SHA-256 digest for an allowlisted runtime DLL.
pub fn pinned_dll_sha256(filename: &str) -> Option<&'static str> {
    NEURALSCREEN_PINNED_DLLS
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(filename))
        .map(|(_, sha)| *sha)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuntimeDllHash {
    pub name: &'static str,
    pub sha256: String,
    pub expected_sha256: &'static str,
    pub matches_pinned: bool,
}

#[derive(Clone, Debug)]
pub struct RuntimeHashReport {
    pub files: Vec<RuntimeDllHash>,
    pub all_match_pinned: bool,
}

/// Computes SHA-256 hashes of all present allowlisted DLSS 5 runtime DLLs inside `dir` and
/// compares them against the pinned `perseval-BLR/NeuralScreen v2.7.0` manifest.
pub fn verify_runtime_dir_hashes(dir: &Path) -> Result<RuntimeHashReport, String> {
    let mut files = Vec::new();
    let mut has_host = false;
    let mut has_nr = false;
    let mut all_match = true;

    for &(name, expected) in NEURALSCREEN_PINNED_DLLS {
        let p = dir.join(name);
        if !p.is_file() {
            continue;
        }
        let actual = crate::amd_support::sha256_file(&p)
            .map_err(|e| format!("Failed to hash {}: {e}", p.display()))?;
        let ok = actual.eq_ignore_ascii_case(expected)
            || (name.eq_ignore_ascii_case("nvngx.dll")
                && actual.eq_ignore_ascii_case(NEURALSCREEN_V270_NVNGX_SHA256));
        if !ok {
            all_match = false;
        }
        if name.eq_ignore_ascii_case("nvngx.dll") {
            has_host = true;
        } else if name.eq_ignore_ascii_case("nvngx_dlssnr.dll") {
            has_nr = true;
        }
        files.push(RuntimeDllHash {
            name,
            sha256: actual,
            expected_sha256: expected,
            matches_pinned: ok,
        });
    }

    if !has_host || !has_nr {
        return Err(format!(
            "Runtime directory {} is missing required nvngx.dll / nvngx_dlssnr.dll.",
            dir.display()
        ));
    }

    Ok(RuntimeHashReport {
        files,
        all_match_pinned: all_match,
    })
}

// ---------------------------------------------------------------------------
// Wire Protocol Constants & Packed Structs (pinned to dlss5-feed-host64.cpp)
// ---------------------------------------------------------------------------

pub const WORK_MAX_W: u32 = 2560;
pub const WORK_MAX_H: u32 = 1440;

pub const VIDEO_MAGIC_EXT: u32 = 0x3356_3544; // "D5V3"
pub const FRAME_MAGIC: u32 = 0x314D_5246; // "FRM1"
pub const OUT_MAGIC: u32 = 0x3154_554F; // "OUT1"
pub const CREATE_ACK_MAGIC: u32 = 0x4B43_4143; // "CACK"
pub const RESIZE_MAGIC: u32 = 0x5A53_4E52; // "RNSZ"
pub const RESIZE_ACK_MAGIC: u32 = 0x4B43_4152; // "RACK"
pub const WINDOW_MAGIC: u32 = 0x4F44_4E57; // "WNDO"
pub const WINDOW_ACK_MAGIC: u32 = 0x4B43_4157; // "WACK"
pub const MOTION_MAGIC: u32 = 0x5354_4F4D; // "MOTS"
pub const MOTION_ACK_MAGIC: u32 = 0x4B43_414D; // "MACK"
pub const WGC_MAGIC: u32 = 0x5743_4757; // "WGCW"
pub const WGC_ACK_MAGIC: u32 = 0x4B41_4757; // "WGAK"
pub const GRAY_MAGIC: u32 = 0x5941_5247; // "GRAY"
pub const GRAY_ACK_MAGIC: u32 = 0x4B43_4147; // "GAK\0"
pub const LENS_MAGIC: u32 = 0x534E_454C; // "LENS"
pub const LENS_ACK_MAGIC: u32 = 0x4B41_4E4C; // "LNAK"
pub const UI_RECTS_MAGIC: u32 = 0x4352_4955; // "UIRC"
pub const UI_RECTS_MAX: usize = 32;
pub const SHM_ACK_MAGIC: u32 = 0x4B43_4153; // "SACK"
pub const DDA_MAGIC: u32 = 0x3141_4444; // "DDA1"
pub const DDA_ACK_MAGIC: u32 = 0x4B43_4144; // "DACK"
pub const OUTS_ACK_MAGIC: u32 = 0x324B_414F; // "OAK2"
pub const PER_PASS_ACK_MAGIC: u32 = 0x5041_4150; // "PAAP"

pub const WINDOW_FLAG_DISABLE: u32 = 0x2;
pub const RESIZE_FLAG_NR_SMALL: u32 = 0x1;
pub const RESIZE_FLAG_NR_PASSES_SHIFT: u32 = 2;

pub const FRAME_FLAG_MOTION_SMALL: u32 = 0x0004;
pub const FRAME_FLAG_NO_COLOR: u32 = 0x0008;
pub const FRAME_FLAG_BYPASS: u32 = 0x0010;
pub const FRAME_FLAG_SPLIT: u32 = 0x0020;
pub const FRAME_FLAG_FG_LITE: u32 = 0x0040;
pub const FRAME_FLAG_FG_ENABLE: u32 = 0x0100;
pub const FRAME_FLAG_FG_EXPLICIT: u32 = 0x0800;
pub const FRAME_FLAG_EARLY_REPLY: u32 = 0x2000;
pub const FRAME_FLAG_WORKER_SCENE: u32 = 0x4000;
pub const FRAME_FLAG_FG_MULT_HIGH: u32 = 0x8000;

pub const OUT_STATUS_OK: u32 = 0x1;
pub const OUT_STATUS_FRESH: u32 = 0x2;
pub const OUT_BYTES_IN_SHM: u32 = 0xFFFF_FFFF;

const SMALL_MOTION_W: u32 = 16;
const SMALL_MOTION_H: u32 = 9;
const SMALL_MOTION_BYTES: usize = (SMALL_MOTION_W as usize) * (SMALL_MOTION_H as usize) * 4;
const GRAY_W: u32 = 320;
const GRAY_H: u32 = 180;
const GRAY_BYTES: usize = (GRAY_W as usize) * (GRAY_H as usize);

#[repr(C, packed)]
#[derive(Clone, Copy)]
pub struct VideoHeader {
    pub magic: u32,
    pub width: u32,
    pub height: u32,
    pub warmup: u32,
    pub frame_count: u32,
    pub profile: u32,
    pub preset: u32,
    pub style: u32,
    pub auto_mask: u32,
    pub ui_correction: u32,
    pub intensity: f32,
    pub local_tone: f32,
    pub local_structure: f32,
    pub skin_structure: f32,
    pub full_w: u32,
    pub full_h: u32,
}

#[repr(C, packed)]
#[derive(Clone, Copy)]
pub struct VideoFrameHeader {
    pub magic: u32,
    pub index: u32,
    pub reset: u32,
    pub reserved: u32,
    pub pts: i64,
}

#[repr(C, packed)]
#[derive(Clone, Copy)]
pub struct VideoResultHeader {
    pub magic: u32,
    pub index: u32,
    pub ok: u32,
    pub bytes: u32,
    pub ngx_result: u32,
    pub pts: i64,
}

#[repr(C, packed)]
#[derive(Clone, Copy)]
pub struct VideoAck24 {
    pub magic: u32,
    pub field1: u32,
    pub field2: u32,
    pub field3: u32,
    pub pts: i64,
}

#[repr(C, packed)]
#[derive(Clone, Copy)]
pub struct VideoWgcCmd {
    pub magic: u32,
    pub width: u32,
    pub height: u32,
    pub flags: u32,
    pub pts: i64,
    pub hwnd: u64,
}

#[repr(C, packed)]
#[derive(Clone, Copy)]
pub struct VideoGrayCmd {
    pub magic: u32,
    pub width: u32,
    pub height: u32,
    pub flags: u32,
    pub pts: i64,
    pub name: [u8; 64],
}

#[repr(C, packed)]
#[derive(Clone, Copy)]
pub struct VideoLensCmd {
    pub magic: u32,
    pub flags: u32,
    pub fov: f32,
    pub noise: f32,
    pub pts: i64,
    pub saturation: f32,
    pub exposure: f32,
    pub contrast: f32,
    pub warmth: f32,
    pub tint: f32,
    pub reserved: f32,
}

#[repr(C, packed)]
#[derive(Clone, Copy)]
pub struct VideoUiRectsCmd {
    pub magic: u32,
    pub count: u32,
    pub reserved0: u32,
    pub reserved1: u32,
    pub pts: i64,
    pub rects: [[u16; 4]; UI_RECTS_MAX],
}

// Compile-time protocol layout pinning against native/dlss5-feed-host64.cpp!
const _: () = {
    assert!(std::mem::size_of::<VideoHeader>() == 64);
    assert!(std::mem::size_of::<VideoFrameHeader>() == 24);
    assert!(std::mem::size_of::<VideoResultHeader>() == 28);
    assert!(std::mem::size_of::<VideoAck24>() == 24);
    assert!(std::mem::size_of::<VideoWgcCmd>() == 32);
    assert!(std::mem::size_of::<VideoGrayCmd>() == 88);
    assert!(std::mem::size_of::<VideoLensCmd>() == 48);
    assert!(std::mem::size_of::<VideoUiRectsCmd>() == 280);
};

#[inline]
fn norm_ui_u16(frac: f32) -> u16 {
    (frac.clamp(0.0, 1.0) * 65535.0).round() as u16
}

/// Builds a 280-byte `UIRC` wire packet shielding GTA 6's bottom-left minimap region
/// from DLSS-G interpolation smears when `enabled == true` (or `count = 0` off).
/// Center-screen reticle rects are intentionally omitted so FG never creates a center cutout box.
pub fn build_gta6_ui_rects_cmd(enabled: bool, pts: i64) -> VideoUiRectsCmd {
    let mut rects = [[0u16; 4]; UI_RECTS_MAX];
    let count = if enabled {
        // Bottom-left minimap only (1/65535ths of frame)
        rects[0] = [
            norm_ui_u16(0.015),
            norm_ui_u16(0.750),
            norm_ui_u16(0.190),
            norm_ui_u16(0.225),
        ];
        1
    } else {
        0
    };
    VideoUiRectsCmd {
        magic: UI_RECTS_MAGIC,
        count,
        reserved0: 0,
        reserved1: 0,
        pts,
        rects,
    }
}

fn as_bytes<T: Copy>(val: &T) -> &[u8] {
    unsafe { std::slice::from_raw_parts((val as *const T).cast::<u8>(), std::mem::size_of::<T>()) }
}

/// Exact work-size math matching NeuralScreen `settings_io._work_size()`, optionally stepping
/// 100% native scale down by 2 px/axis (`2558x1438` on 1440p) when `force_residual_boost` is set
/// so `NS_NR_SMALL=1`, `NS_NR_RESIDUAL=1`, and `stabilizer.inl` remain active at 100% scale.
pub fn compute_work_size_for_boost(
    full_w: u32,
    full_h: u32,
    scale_pct: u32,
    force_residual_boost: bool,
) -> (u32, u32) {
    let fw = full_w.max(64);
    let fh = full_h.max(64);
    let pct = scale_pct.clamp(40, 100);
    if pct >= 100 && fw <= WORK_MAX_W && fh <= WORK_MAX_H {
        if force_residual_boost && fw > 66 && fh > 66 {
            return ((fw - 2) & !1, (fh - 2) & !1);
        }
        return (fw, fh);
    }
    let scale = (pct as f64) / 100.0;
    let mut w = ((fw as f64) * scale).round() as u32;
    let mut h = ((fh as f64) * scale).round() as u32;
    if w > WORK_MAX_W || h > WORK_MAX_H {
        let cap = (WORK_MAX_W as f64 / w.max(1) as f64).min(WORK_MAX_H as f64 / h.max(1) as f64);
        w = ((w as f64) * cap).floor() as u32;
        h = ((h as f64) * cap).floor() as u32;
    }
    // Round down to even and enforce NeuralScreen's SafeProcessingSize floor (256x144).
    w = (w & !1).clamp(256.min(fw), fw);
    h = (h & !1).clamp(144.min(fh), fh);
    if w == fw && h == fh && (pct < 100 || force_residual_boost) && fw > 66 && fh > 66 {
        w = (fw - 2) & !1;
        h = (fh - 2) & !1;
    }
    (w.max(64), h.max(64))
}

/// Exact work-size math matching NeuralScreen `settings_io._work_size()`.
pub fn compute_work_size(full_w: u32, full_h: u32, scale_pct: u32) -> (u32, u32) {
    compute_work_size_for_boost(full_w, full_h, scale_pct, false)
}

/// Hard runtime safety interlock: whenever Larp's native F10 Frame Generation (`2x`..`6x`) is
/// active, built-in DLSS 5 Frame Gen MUST be forced OFF (`0`) so double frame generation can NEVER
/// stack on top of Larp FG (prevents ~11 real-FPS starvation, heavy RS smear, and terrible pacing!).
#[inline]
pub fn effective_dlss5_fg_mult(requested_fg_mult: u32, larp_fg_mult: Option<u32>) -> u32 {
    if larp_fg_mult.is_some_and(|m| m >= 2) {
        0
    } else if requested_fg_mult >= 2 {
        requested_fg_mult.clamp(2, 6)
    } else {
        0
    }
}

/// Builds the exact `FRM1.reserved` bitfield for live per-frame control.
pub fn build_frame_flags(
    bypass: bool,
    split_pct: u32,
    fg_mult: u32,
    fg_lite: bool,
    early_reply: bool,
) -> u32 {
    let mut flags = FRAME_FLAG_NO_COLOR | FRAME_FLAG_MOTION_SMALL | FRAME_FLAG_WORKER_SCENE;
    if bypass {
        flags |= FRAME_FLAG_BYPASS;
    }
    if early_reply && !bypass && split_pct == 0 {
        flags |= FRAME_FLAG_EARLY_REPLY;
    }
    // Explicit FG override bit (0x800): always set so worker honors live ON/OFF & multiplier.
    flags |= FRAME_FLAG_FG_EXPLICIT;
    if fg_mult >= 2 {
        flags |= FRAME_FLAG_FG_ENABLE;
        let step = fg_mult.clamp(2, 6) - 2;
        flags |= (step & 3) << 9;
        if (step & 4) != 0 {
            flags |= FRAME_FLAG_FG_MULT_HIGH;
        }
        if fg_lite {
            flags |= FRAME_FLAG_FG_LITE;
        }
    }
    let split = split_pct.min(95);
    if split > 0 && !bypass {
        let frac = (((split as f64) / 100.0) * 65535.0).round() as u32;
        if frac > 0 {
            flags |= FRAME_FLAG_SPLIT | ((frac & 0xFFFF) << 16);
        }
    }
    flags
}

// ---------------------------------------------------------------------------
// Desired Parameters & Live Snapshot State
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NeuralParams {
    pub enabled: bool,
    pub capture_mode: Dlss5CaptureMode,
    pub input_cap: u32,
    pub style: u32,
    pub intensity_pct: u32,
    pub local_tone_pct: u32,
    pub local_structure_pct: u32,
    pub skin_structure_pct: i32,
    pub work_scale_pct: u32,
    pub nr_interval: u32,
    pub nr_passes: u32,
    pub stabilizer: bool,
    pub fg_mult: u32,
    pub fg_lite: bool,
    pub split_pct: u32,
    pub hdr_mode: Dlss5HdrMode,
    pub arch_spoof: bool,
    pub pause_clarity: bool,
    pub transfer_strength_pct: u32,
    pub colour_strength_pct: u32,
    pub skin_protection: bool,
    pub presr_spatial_comp: bool,
    pub nr_preset: Dlss5NrPreset,
    pub phase_profiler: bool,
    pub lens_exposure_pct: i32,
    pub lens_contrast_pct: i32,
    pub lens_saturation_pct: i32,
    pub lens_warmth_pct: i32,
    pub lens_tint_pct: i32,
    pub stab_strength_pct: u32,
    pub gpu_wait_capture: bool,
    pub fg_ui_protect: bool,
}

/// Returns `(nr_interval, fg_lite)` paced cleanly for DLSS 5 + DLSS-G.
/// Note: `fg_lite` is strictly opt-in (Preset C Lite trades motion clarity for GPU headroom),
/// and `nr_interval` is preserved across FG toggles so toggling FG applies live via `FRM1`
/// without triggering a full worker teardown & cold-start!
#[inline]
pub(crate) fn effective_dlss5_fg_pacing(
    nr_interval: u32,
    _fg_mult: u32,
    fg_lite: bool,
    _vram_mb: u64,
) -> (u32, bool) {
    (nr_interval.clamp(1, 3), fg_lite)
}

/// Gates DLSS 5 NR Cascade passes to `1` on <= 12 GiB GPUs (multipass cascade multiplies NR
/// activation VRAM), while allowing `1..=3` passes (`1x Fast` / `2x Cascade` / `3x Deep`) on 16 GB+ GPUs.
/// Both NeuralScreen `v2.7.0` and OptiScaler PreSR automatically zero `LocalTone` on passes 2+
/// so multi-pass relighting strengthens detail without compounding exposure/color shift.
#[inline]
pub(crate) fn effective_dlss5_nr_passes(requested_passes: u32, vram_mb: u64) -> u32 {
    if vram_mb > 0 && vram_mb <= 12_288 {
        1
    } else {
        requested_passes.clamp(1, 3)
    }
}

#[inline]
pub(crate) fn is_low_base_fps_for_fg(eff_fg: u32, measured_source_fps: f32) -> bool {
    eff_fg >= 2 && measured_source_fps >= 5.0 && measured_source_fps < 35.0
}

pub const FG_MULT_COOLDOWN_MS: u64 = 4_500;
pub const LENS_DEBOUNCE_MS: u64 = 150;

/// Clamps the active DLSS-G multiplier to the largest factor `2..=req` that stays within the
/// display refresh envelope (`measured_source_fps * mult <= display_hz * 1.03`), preventing
/// `FgPresenter` DWM VBlank stalls and 3-slot `fg-starvation` drops.
#[inline]
pub fn clamp_fg_mult_for_display(
    requested_fg: u32,
    measured_source_fps: f32,
    display_hz: u32,
) -> u32 {
    if requested_fg < 2 {
        return 0;
    }
    let req = requested_fg.clamp(2, 6);
    if display_hz < 48 || measured_source_fps < 18.0 {
        return req;
    }
    let limit = (display_hz as f32) * 1.03;
    for m in (2..=req).rev() {
        if measured_source_fps * (m as f32) <= limit {
            return m;
        }
    }
    2
}

/// Stateful EMA-smoothed (`alpha = 0.25`) + hysteresis (`>1.04x` down, `<=0.92x` up) +
/// `4_500 ms` cooldown DLSS-G multiplier clamper so minor FPS jitter never thrashes DLSS-G.
#[derive(Clone, Debug, Default)]
pub struct FgMultClamper {
    ema_fps: Option<f32>,
    active_mult: u32,
    last_change_at: Option<Instant>,
}

impl FgMultClamper {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn update_window(&mut self, window_fps: f32) {
        if !window_fps.is_finite() || window_fps < 1.0 {
            return;
        }
        const ALPHA: f32 = 0.25;
        self.ema_fps = Some(match self.ema_fps {
            Some(prev) => prev * (1.0 - ALPHA) + window_fps * ALPHA,
            None => window_fps,
        });
    }

    fn enter_mult_ceiling(ema_fps: f32) -> u32 {
        if ema_fps >= 68.0 {
            6
        } else if ema_fps >= 58.0 {
            3
        } else {
            2
        }
    }

    fn stay_mult_allowed(mult: u32, ema_fps: f32) -> bool {
        if mult >= 4 {
            ema_fps >= 62.0
        } else if mult == 3 {
            ema_fps >= 52.0
        } else {
            true
        }
    }

    pub fn resolve(&mut self, requested_fg: u32, display_hz: u32, now: Instant) -> u32 {
        if requested_fg < 2 {
            self.active_mult = 0;
            self.last_change_at = None;
            return 0;
        }
        let req = requested_fg.clamp(2, 6);
        let Some(ema) = self.ema_fps.filter(|&f| f >= 18.0) else {
            self.active_mult = req;
            return req;
        };
        let eff_hz = if display_hz >= 48 {
            display_hz
        } else {
            // Even when display_hz is unknown/sub-48Hz, enforce base-FPS optical-flow floors.
            let allowed_cap = Self::enter_mult_ceiling(ema).min(req);
            if self.active_mult < 2 || self.active_mult > req {
                self.active_mult = allowed_cap;
                self.last_change_at = Some(now);
            } else {
                let cur = self.active_mult;
                let cooldown_ok = self.last_change_at.is_none_or(|t| {
                    now.saturating_duration_since(t) >= Duration::from_millis(FG_MULT_COOLDOWN_MS)
                });
                if cooldown_ok && !Self::stay_mult_allowed(cur, ema) {
                    self.active_mult = if ema >= 52.0 { 3.min(req) } else { 2 };
                    self.last_change_at = Some(now);
                } else if cooldown_ok && cur < allowed_cap {
                    self.active_mult = allowed_cap;
                    self.last_change_at = Some(now);
                }
            }
            return self.active_mult;
        };
        let hz = eff_hz as f32;
        if self.active_mult < 2 || self.active_mult > req {
            let capped_req = req.min(Self::enter_mult_ceiling(ema));
            let init = clamp_fg_mult_for_display(capped_req, ema, eff_hz);
            self.active_mult = init;
            self.last_change_at = Some(now);
            return init;
        }

        let cur = self.active_mult;
        let cooldown_ok = self.last_change_at.is_none_or(|t| {
            now.saturating_duration_since(t) >= Duration::from_millis(FG_MULT_COOLDOWN_MS)
        });

        let hz_exceeded = ema * (cur as f32) > hz * 1.04;
        let base_fps_violated = !Self::stay_mult_allowed(cur, ema);
        if (hz_exceeded || base_fps_violated) && cur > 2 {
            if !cooldown_ok {
                return cur;
            }
            let down_limit = hz * 1.04;
            let mut next = 2;
            for m in (2..cur).rev() {
                if ema * (m as f32) <= down_limit && Self::stay_mult_allowed(m, ema) {
                    next = m;
                    break;
                }
            }
            if next != cur {
                self.active_mult = next;
                self.last_change_at = Some(now);
            }
            return self.active_mult;
        }

        let enter_ceil = Self::enter_mult_ceiling(ema).min(req);
        if cur < enter_ceil && cooldown_ok {
            let up_limit = hz * 0.92;
            let mut best = cur;
            for m in ((cur + 1)..=enter_ceil).rev() {
                if ema * (m as f32) <= up_limit {
                    best = m;
                    break;
                }
            }
            if best > cur {
                self.active_mult = best;
                self.last_change_at = Some(now);
            }
        }
        self.active_mult
    }
}

/// Applies temporary stderr pressure backoff (`step_down_pct`, 36 FPS floor) onto the automatic
/// game-side headroom cap.
#[inline]
pub fn apply_pressure_backoff_to_cap(base_cap: u32, reduction_pct: u32) -> u32 {
    if base_cap == 0 || reduction_pct == 0 {
        return base_cap;
    }
    let keep = 100u32.saturating_sub(reduction_pct.min(50));
    let scaled = (base_cap.saturating_mul(keep)) / 100;
    scaled.max(36).min(base_cap)
}

/// Computes the automatic host-game FPS cap when DLSS 5 FG is active and the user has no explicit
/// game FPS limit (`user_fps_cap == 0`), keeping ~10% GPU headroom for DLSS 5 NR + NVOFA + DLSS-G
/// and preventing `source_fps * fg_mult` from exceeding the monitor refresh rate.
#[inline]
pub fn compute_game_headroom_fps_cap(
    user_fps_cap: u32,
    requested_fg: u32,
    display_hz: u32,
    vram_mb: u32,
) -> u32 {
    if user_fps_cap > 0 || requested_fg < 2 {
        return 0;
    }
    let fg = requested_fg.clamp(2, 6);
    let eff_hz = if display_hz >= 48 { display_hz } else { 144 };
    let mut cap = eff_hz.saturating_sub(3) / fg;
    // On <= 18 GiB GPUs (e.g. RTX 5060 Ti 16 GB 128-bit) with high-Hz panels (240-300 Hz),
    // also bound interior/menu spikes so the game never hits 99% GPU utilization and starves NGX.
    if vram_mb > 0 && vram_mb <= 18_432 {
        let headroom_ceiling = if fg >= 3 { 72 } else { 90 };
        cap = cap.min(headroom_ceiling);
    }
    cap.max(28)
}

/// Closed-loop GPU headroom governor that detects when an uncapped DX12 game starves
/// `nvngx.dll --live` (e.g. `victory-amd.exe` running ~30-55 FPS native at 95% GPU below static
/// headroom caps) and gently steps a game-side FPS cap down until `nr_fps` catches up 1:1 with
/// `host_fps` and `step_frame()` completes under 22 ms, then gradually recovers upward.
#[derive(Clone, Debug, Default)]
pub struct AdaptiveHeadroomGovernor {
    cap_fps: u32,
    healthy_windows: u32,
    last_step_at: Option<Instant>,
}

impl AdaptiveHeadroomGovernor {
    pub const MIN_CAP_FPS: u32 = 24;
    pub const DEFAULT_CEILING_FPS: u32 = 90;
    pub const STEP_COOLDOWN_MS: u64 = 1_500;
    pub const HEALTHY_WINDOWS_TO_RECOVER: u32 = 8;

    #[inline]
    pub fn current_cap(&self) -> u32 {
        self.cap_fps
    }

    #[inline]
    pub fn effective_cap(&self, base_cap: u32) -> u32 {
        if self.cap_fps > 0 {
            if base_cap > 0 {
                self.cap_fps.min(base_cap)
            } else {
                self.cap_fps
            }
        } else {
            base_cap
        }
    }

    pub fn reset(&mut self) {
        self.cap_fps = 0;
        self.healthy_windows = 0;
        self.last_step_at = None;
    }

    pub fn update(
        &mut self,
        host_fps: f32,
        nr_fps: f32,
        avg_out_ms: f32,
        base_cap: u32,
        now: Instant,
    ) -> u32 {
        let ceiling = if base_cap > 0 {
            base_cap
        } else {
            Self::DEFAULT_CEILING_FPS
        };
        let starved = host_fps >= 18.0 && (nr_fps < host_fps * 0.80 || avg_out_ms > 34.0);
        let healthy = host_fps >= 18.0 && nr_fps >= host_fps * 0.92 && avg_out_ms <= 22.0;

        if starved {
            self.healthy_windows = 0;
            let cooldown_ok = self.cap_fps == 0
                || self.last_step_at.is_none_or(|t| {
                    now.saturating_duration_since(t) >= Duration::from_millis(Self::STEP_COOLDOWN_MS)
                });
            if cooldown_ok {
                if self.cap_fps == 0 {
                    self.cap_fps =
                        ((host_fps * 0.85).floor() as u32).clamp(Self::MIN_CAP_FPS, ceiling);
                } else {
                    let next = ((self.cap_fps as f32 * 0.90).floor() as u32)
                        .min(self.cap_fps.saturating_sub(3))
                        .max(Self::MIN_CAP_FPS);
                    self.cap_fps = next;
                }
                self.last_step_at = Some(now);
            }
        } else if healthy && self.cap_fps > 0 {
            self.healthy_windows = self.healthy_windows.saturating_add(1);
            if self.healthy_windows >= Self::HEALTHY_WINDOWS_TO_RECOVER {
                self.healthy_windows = 0;
                self.cap_fps = (self.cap_fps + 2).min(ceiling);
                if self.cap_fps >= ceiling && base_cap == 0 {
                    self.cap_fps = 0;
                }
                self.last_step_at = Some(now);
            }
        }
        self.effective_cap(base_cap)
    }
}

/// Returns the effective `FramePacer` input cap: `0` whenever a poll was non-fresh (so stale polls
/// NEVER sleep a full 16.67 ms cap slot) OR when DLSS-G FG >= 2x is active (letting DDA's natural
/// frame arrival pace DWM waitable `FgPresent` directly).
#[inline]
pub fn effective_pacer_cap_fps(input_cap: u32, eff_fg: u32, out_fresh: bool) -> u32 {
    if !out_fresh || eff_fg >= 2 {
        0
    } else {
        input_cap
    }
}

impl NeuralParams {
    pub fn from_config(cfg: &BoostConfig) -> Self {
        let arch_spoof = match cfg.dlss5_arch_spoof {
            Dlss5ArchSpoofMode::Auto => GPU_NEEDS_ARCH_SPOOF.load(Ordering::Acquire),
            Dlss5ArchSpoofMode::ForceOn => true,
            Dlss5ArchSpoofMode::ForceOff => false,
        };
        let fg_mult = if cfg.dlss5_fg_mult >= 2 {
            cfg.dlss5_fg_mult.clamp(2, 6)
        } else {
            0
        };
        let vram_mb = u64::from(GPU_VRAM_MB.load(Ordering::Acquire));
        let (nr_interval, fg_lite) = effective_dlss5_fg_pacing(
            cfg.dlss5_nr_interval,
            fg_mult,
            cfg.dlss5_fg_lite,
            vram_mb,
        );
        let nr_passes = effective_dlss5_nr_passes(cfg.dlss5_nr_passes, vram_mb);
        Self {
            enabled: cfg.dlss5_enabled,
            capture_mode: cfg.dlss5_capture_mode,
            input_cap: cfg.dlss5_input_cap.min(240),
            style: cfg.dlss5_style as u32,
            intensity_pct: cfg.dlss5_intensity_pct.min(100),
            local_tone_pct: cfg.dlss5_local_tone_pct.min(200),
            local_structure_pct: cfg.dlss5_local_structure_pct.min(200),
            skin_structure_pct: cfg.dlss5_skin_structure_pct.clamp(-100, 250),
            work_scale_pct: cfg.dlss5_work_scale_pct.clamp(50, 100),
            nr_interval,
            nr_passes,
            stabilizer: cfg.dlss5_stabilizer,
            fg_mult,
            fg_lite,
            split_pct: cfg.dlss5_split_pct.min(90),
            hdr_mode: cfg.dlss5_hdr_mode,
            arch_spoof,
            pause_clarity: cfg.dlss5_pause_clarity,
            transfer_strength_pct: cfg.dlss5_transfer_strength_pct.clamp(50, 150),
            colour_strength_pct: cfg.dlss5_colour_strength_pct.clamp(0, 150),
            skin_protection: cfg.dlss5_skin_protection,
            presr_spatial_comp: cfg.dlss5_presr_spatial_comp,
            nr_preset: cfg.dlss5_nr_preset,
            phase_profiler: cfg.dlss5_phase_profiler,
            lens_exposure_pct: (cfg.dlss5_lens_exposure.clamp(-0.5, 0.5) * 100.0).round() as i32,
            lens_contrast_pct: (cfg.dlss5_lens_contrast.clamp(0.5, 1.5) * 100.0).round() as i32,
            lens_saturation_pct: (cfg.dlss5_lens_saturation.clamp(0.0, 1.5) * 100.0).round() as i32,
            lens_warmth_pct: (cfg.dlss5_lens_warmth.clamp(-0.5, 0.5) * 100.0).round() as i32,
            lens_tint_pct: (cfg.dlss5_lens_tint.clamp(-0.5, 0.5) * 100.0).round() as i32,
            stab_strength_pct: cfg.dlss5_stab_strength_pct.min(100),
            gpu_wait_capture: cfg.dlss5_gpu_wait_capture,
            fg_ui_protect: cfg.dlss5_fg_ui_protect,
        }
    }

    fn lens_tuple(&self) -> (i32, i32, i32, i32, i32) {
        (
            self.lens_exposure_pct,
            self.lens_contrast_pct,
            self.lens_saturation_pct,
            self.lens_warmth_pct,
            self.lens_tint_pct,
        )
    }

    fn has_non_neutral_lens(&self) -> bool {
        self.lens_tuple() != (0, 100, 100, 0, 0)
    }

    pub fn build_lens_cmd(&self, pts: i64) -> VideoLensCmd {
        VideoLensCmd {
            magic: LENS_MAGIC,
            flags: 0,
            fov: 0.0,
            noise: 0.0,
            pts,
            saturation: (self.lens_saturation_pct.clamp(0, 150) as f32) / 100.0,
            exposure: (self.lens_exposure_pct.clamp(-50, 50) as f32) / 100.0,
            contrast: (self.lens_contrast_pct.clamp(50, 150) as f32) / 100.0,
            warmth: (self.lens_warmth_pct.clamp(-50, 50) as f32) / 100.0,
            tint: (self.lens_tint_pct.clamp(-50, 50) as f32) / 100.0,
            reserved: 0.0,
        }
    }

    fn needs_worker_restart(&self, other: &Self, hdr_changed: bool) -> bool {
        self.capture_mode != other.capture_mode
            || self.nr_interval != other.nr_interval
            || self.stabilizer != other.stabilizer
            || self.stab_strength_pct != other.stab_strength_pct
            || self.gpu_wait_capture != other.gpu_wait_capture
            || self.arch_spoof != other.arch_spoof
            || self.transfer_strength_pct != other.transfer_strength_pct
            || self.nr_preset != other.nr_preset
            || self.phase_profiler != other.phase_profiler
            || hdr_changed
    }

    fn needs_rnsz(&self, other: &Self) -> bool {
        self.style != other.style
            || self.intensity_pct != other.intensity_pct
            || self.local_tone_pct != other.local_tone_pct
            || self.local_structure_pct != other.local_structure_pct
            || self.skin_structure_pct != other.skin_structure_pct
            || self.work_scale_pct != other.work_scale_pct
            || self.nr_passes != other.nr_passes
    }

    fn build_header(&self, magic: u32, work_w: u32, work_h: u32, full_w: u32, full_h: u32, warmup: u32) -> VideoHeader {
        let nr_small = work_w < full_w || work_h < full_h;
        let nr_passes = self.nr_passes.clamp(1, 3);
        let flags_or_count = if magic == RESIZE_MAGIC {
            (if nr_small { RESIZE_FLAG_NR_SMALL } else { 0 })
                | ((nr_passes & 0x7) << RESIZE_FLAG_NR_PASSES_SHIFT)
        } else {
            0
        };
        VideoHeader {
            magic,
            width: work_w,
            height: work_h,
            warmup,
            frame_count: flags_or_count,
            profile: 0,
            preset: 0,
            style: self.style.min(2),
            auto_mask: 1,
            ui_correction: 0,
            intensity: (self.intensity_pct as f32) / 100.0,
            local_tone: (self.local_tone_pct as f32) / 100.0,
            local_structure: (self.local_structure_pct as f32) / 100.0,
            skin_structure: if self.skin_structure_pct < 0 {
                -1.0
            } else {
                (self.skin_structure_pct as f32) / 100.0
            },
            full_w: if nr_small { full_w } else { 0 },
            full_h: if nr_small { full_h } else { 0 },
        }
    }
}

pub const WORKER_COLD_START_ACK_TIMEOUT_SECS: u64 = 120;
pub const RNSZ_DEBOUNCE_MS: u64 = 550;
pub const LIVE_FG_DEBOUNCE_MS: u64 = 500;
pub const WORKER_RESTART_DEBOUNCE_MS: u64 = 450;
pub const WORKER_RESTART_DEBOUNCE_MAX_MS: u64 = 1200;
pub const OVERLAY_POST_OPEN_GRACE_MS: u64 = 3000;
pub const OVERLAY_UNFOCUSED_SUSPEND_MS: u64 = 4000;

/// Computes the next sliding debounce deadline when a new UI generation arrives, clamped to
/// `ceiling` so continuous clicks never starve the restart indefinitely.
pub fn next_sliding_debounce_end(now: Instant, ceiling: Instant) -> Instant {
    (now + Duration::from_millis(WORKER_RESTART_DEBOUNCE_MS)).min(ceiling)
}

/// WGC window capture only supports 8-bit BGRA8 SDR; 10-bit FP16 HDR requires DDA capture.
#[inline]
pub fn effective_hdr_for_capture(requested_hdr: bool, using_dda: bool) -> bool {
    requested_hdr && using_dda
}

/// Rejects invalid zero/tiny full-frame dimensions before sending `RNSZ` to `nvngx.dll`.
pub fn validate_rnsz_full_size(full_w: u32, full_h: u32) -> Result<(u32, u32), String> {
    if full_w < 64 || full_h < 64 {
        return Err(format!("RNSZ rejected invalid full size {full_w}x{full_h}"));
    }
    Ok((full_w, full_h))
}

/// Reusable non-blocking quiet-window settle debouncer shared by `RNSZ` and live `FG` cycling.
#[derive(Clone, Debug)]
pub struct SettleDebouncer {
    delay_ms: u64,
    pending: Option<(u64, Instant)>,
}

impl SettleDebouncer {
    pub fn with_delay_ms(delay_ms: u64) -> Self {
        Self {
            delay_ms,
            pending: None,
        }
    }

    pub fn reset(&mut self) {
        self.pending = None;
    }

    pub fn should_apply(&mut self, dirty: bool, generation: u64, now: Instant) -> bool {
        if !dirty {
            self.pending = None;
            return false;
        }
        match self.pending {
            Some((g, t0)) if g == generation => {
                if now.duration_since(t0) >= Duration::from_millis(self.delay_ms) {
                    self.pending = None;
                    true
                } else {
                    false
                }
            }
            _ => {
                self.pending = Some((generation, now));
                false
            }
        }
    }
}

/// Non-blocking settle debouncer so rapid slider steps trigger a single `RNSZ` rebuild.
#[derive(Clone, Debug)]
pub struct RnszDebouncer(SettleDebouncer);

impl Default for RnszDebouncer {
    fn default() -> Self {
        Self::new()
    }
}

impl RnszDebouncer {
    pub fn new() -> Self {
        Self(SettleDebouncer::with_delay_ms(RNSZ_DEBOUNCE_MS))
    }

    pub fn reset(&mut self) {
        self.0.reset();
    }

    pub fn should_apply(&mut self, needs_rnsz: bool, generation: u64, now: Instant) -> bool {
        self.0.should_apply(needs_rnsz, generation, now)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RestartDecision {
    None,
    HeldWaitingApply,
    WaitSettle,
    ExecuteNow,
}

/// Non-blocking sliding-window gate for cold worker restarts (`hdr`, `cap`, `interval`,
/// `stabilizer`, `arch_spoof`, `transfer_strength`, `0x <-> >=2x fg`).
/// Coalesces rapid clicks while keeping `step_frame()` running, and holds cold restarts behind an
/// explicit Apply / menu-exit commit while the user is browsing the `[Insert] -> DLSS 5` menu.
#[derive(Clone, Debug, Default)]
pub struct RestartGate {
    pending: Option<(u64, Instant, Instant)>,
    last_commit_seq: u64,
}

impl RestartGate {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn reset(&mut self) {
        self.pending = None;
    }

    pub fn evaluate(
        &mut self,
        needs_restart: bool,
        menu_open: bool,
        commit_seq: u64,
        generation: u64,
        now: Instant,
    ) -> RestartDecision {
        let committed = commit_seq != self.last_commit_seq;
        if !needs_restart {
            self.pending = None;
            if committed {
                self.last_commit_seq = commit_seq;
            }
            return RestartDecision::None;
        }
        if committed {
            self.last_commit_seq = commit_seq;
            self.pending = None;
            return RestartDecision::ExecuteNow;
        }
        if menu_open {
            // Reset sliding deadline while user browses menu so closing menu still gives a crisp transition.
            let ceiling = now + Duration::from_millis(WORKER_RESTART_DEBOUNCE_MAX_MS);
            self.pending = Some((generation, next_sliding_debounce_end(now, ceiling), ceiling));
            return RestartDecision::HeldWaitingApply;
        }
        match self.pending {
            Some((last_gen, deadline, ceiling)) => {
                let next_deadline = if generation != last_gen {
                    next_sliding_debounce_end(now, ceiling)
                } else {
                    deadline
                };
                if now >= next_deadline {
                    self.pending = None;
                    RestartDecision::ExecuteNow
                } else {
                    self.pending = Some((generation, next_deadline, ceiling));
                    RestartDecision::WaitSettle
                }
            }
            None => {
                let ceiling = now + Duration::from_millis(WORKER_RESTART_DEBOUNCE_MAX_MS);
                self.pending = Some((generation, next_sliding_debounce_end(now, ceiling), ceiling));
                RestartDecision::WaitSettle
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnginePhase {
    Off = 0,
    WaitingWindow = 1,
    Starting = 2,
    Active = 3,
    PausedAltTab = 4,
    Reconfiguring = 5,
    Unavailable = 6,
    Error = 7,
    Stopping = 8,
}

impl EnginePhase {
    pub fn from_u32(v: u32) -> Self {
        match v {
            1 => Self::WaitingWindow,
            2 => Self::Starting,
            3 => Self::Active,
            4 => Self::PausedAltTab,
            5 => Self::Reconfiguring,
            6 => Self::Unavailable,
            7 => Self::Error,
            8 => Self::Stopping,
            _ => Self::Off,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "OFF",
            Self::WaitingWindow => "WAITING FOR GAME",
            Self::Starting => "STARTING NGX...",
            Self::Active => "ACTIVE",
            Self::PausedAltTab => "ALT-TABBED (IDLE)",
            Self::Reconfiguring => "UPDATING...",
            Self::Unavailable => "ADD-ON REQUIRED",
            Self::Error => "ERROR (SEE LOG)",
            Self::Stopping => "STOPPING...",
        }
    }
}

#[derive(Clone, Debug)]
pub struct NeuralEngineSnapshot {
    pub phase: EnginePhase,
    pub runtime_found: bool,
    pub runtime_dir: Option<PathBuf>,
    pub nr_fps: f32,
    pub fg_fps: f32,
    pub fg_live_mult: u32,
    pub nvofa_active: bool,
    pub hdr_active: bool,
    pub full_w: u32,
    pub full_h: u32,
    pub work_w: u32,
    pub work_h: u32,
    pub frames_processed: u64,
    pub low_base_fps_warning: bool,
    pub optiscaler_presr_live: bool,
    pub last_status: String,
}

// ---------------------------------------------------------------------------
// Global Atomic State & Runtime Discovery
// ---------------------------------------------------------------------------

static TARGET_HWND: AtomicUsize = AtomicUsize::new(0);
static BOOT_RENDER_READY: AtomicBool = AtomicBool::new(false);
static DEFERRED_START_ARMED: AtomicBool = AtomicBool::new(false);
static BOOT_RENDER_GATE: OnceLock<Mutex<BootRenderGate>> = OnceLock::new();
static SWAPCHAIN_IS_HDR: AtomicBool = AtomicBool::new(false);
static GPU_NEEDS_ARCH_SPOOF: AtomicBool = AtomicBool::new(false);
static GPU_NON_NVIDIA: AtomicBool = AtomicBool::new(false);
static GPU_VRAM_MB: AtomicU32 = AtomicU32::new(0);
static LIVE_DISPLAY_HZ: AtomicU32 = AtomicU32::new(0);
static USER_FPS_CAP: AtomicU32 = AtomicU32::new(0);
static DLSS5_AUTO_GAME_CAP: AtomicU32 = AtomicU32::new(0);
static DLSS5_WAITING_FOR_FRAME: AtomicBool = AtomicBool::new(false);
static HOST_PRESENT_SEQ: AtomicU64 = AtomicU64::new(0);
static HOST_PRESENT_WAKE: OnceLock<(Mutex<u64>, Condvar)> = OnceLock::new();
static PRESSURE_BACKOFF: OnceLock<Mutex<PressureBackoffState>> = OnceLock::new();

#[derive(Default)]
struct PressureBackoffState {
    hits: Vec<Instant>,
    backoff_until: Option<Instant>,
    step_pct: u32,
}

impl PressureBackoffState {
    fn record_hit(&mut self, now: Instant) -> Option<u32> {
        self.hits
            .retain(|&t| now.saturating_duration_since(t) <= Duration::from_secs(5));
        self.hits.push(now);
        if self.hits.len() >= 2 {
            self.hits.clear();
            self.step_pct = (self.step_pct + 5).min(30);
            self.backoff_until = Some(now + Duration::from_secs(30));
            return Some(self.step_pct);
        }
        None
    }

    fn active_reduction_pct(&mut self, now: Instant) -> u32 {
        if let Some(until) = self.backoff_until {
            if now < until {
                return self.step_pct;
            }
            self.backoff_until = None;
            self.step_pct = 0;
        }
        0
    }

    fn clear(&mut self) {
        self.hits.clear();
        self.backoff_until = None;
        self.step_pct = 0;
    }
}

fn pressure_backoff_state() -> &'static Mutex<PressureBackoffState> {
    PRESSURE_BACKOFF.get_or_init(|| Mutex::new(PressureBackoffState::default()))
}

fn record_stderr_pressure_hit(now: Instant) -> Option<u32> {
    pressure_backoff_state().lock().ok()?.record_hit(now)
}

fn active_pressure_reduction_pct(now: Instant) -> u32 {
    pressure_backoff_state()
        .lock()
        .map(|mut s| s.active_reduction_pct(now))
        .unwrap_or(0)
}

fn clear_pressure_backoff() {
    if let Ok(mut s) = pressure_backoff_state().lock() {
        s.clear();
    }
}

#[inline]
pub fn current_host_present_seq() -> u64 {
    HOST_PRESENT_SEQ.load(Ordering::SeqCst)
}
static STOP_REQUESTED: AtomicBool = AtomicBool::new(false);
static THREAD_STARTED: AtomicBool = AtomicBool::new(false);
static ENGINE_PHASE: AtomicU32 = AtomicU32::new(EnginePhase::Off as u32);
static NR_FPS_X10: AtomicU32 = AtomicU32::new(0);
static FG_FPS_X10: AtomicU32 = AtomicU32::new(0);
static FG_LIVE_MULT: AtomicU32 = AtomicU32::new(0);
static NVOFA_ACTIVE: AtomicBool = AtomicBool::new(false);
static HDR_LIVE: AtomicBool = AtomicBool::new(false);
static LIVE_FULL_W: AtomicU32 = AtomicU32::new(0);
static LIVE_FULL_H: AtomicU32 = AtomicU32::new(0);
static LIVE_WORK_W: AtomicU32 = AtomicU32::new(0);
static LIVE_WORK_H: AtomicU32 = AtomicU32::new(0);
static FRAMES_PROCESSED: AtomicU64 = AtomicU64::new(0);
static LOW_BASE_FPS_FOR_FG: AtomicBool = AtomicBool::new(false);
static RUNTIME_ACTIVE_FOR_CLARITY: AtomicBool = AtomicBool::new(false);
static MENU_DLSS5_BROWSE_OPEN: AtomicBool = AtomicBool::new(false);
static PENDING_RESTART_WAITING: AtomicBool = AtomicBool::new(false);
static FORCE_COMMIT_RESTART_SEQ: AtomicU64 = AtomicU64::new(0);
static SCENE_RESET_REQUESTED: AtomicBool = AtomicBool::new(false);

/// Requests an immediate `reset = 1` flush on the next `FRM1` frame so camera cuts, teleports,
/// protagonist swaps, vehicle spawns, and menu close never leave stale NGX/stabilizer history.
#[inline]
pub fn trigger_scene_reset() {
    SCENE_RESET_REQUESTED.store(true, Ordering::Release);
}

#[inline]
pub(crate) fn consume_scene_reset() -> bool {
    SCENE_RESET_REQUESTED.swap(false, Ordering::AcqRel)
}

struct SharedCtl {
    desired: NeuralParams,
    last_status: String,
    generation: u64,
}

static CTL: OnceLock<(Mutex<SharedCtl>, Condvar)> = OnceLock::new();

fn ctl() -> &'static (Mutex<SharedCtl>, Condvar) {
    CTL.get_or_init(|| {
        (
            Mutex::new(SharedCtl {
                desired: NeuralParams::from_config(&BoostConfig::default()),
                last_status: "Ready (Off)".into(),
                generation: 0,
            }),
            Condvar::new(),
        )
    })
}

fn host_present_wake() -> &'static (Mutex<u64>, Condvar) {
    HOST_PRESENT_WAKE.get_or_init(|| (Mutex::new(0), Condvar::new()))
}

/// Signals `supervisor_loop` immediately after `vodka.exe` / `larp.exe` finishes `SwapChain::Present()`
/// so DDA capture re-polls without waiting out a coarse timer interval.
/// Unconditionally advances `HOST_PRESENT_SEQ` so a Present firing right before
/// `wait_host_present_since()` can never suffer a lost wakeup.
#[inline]
pub fn notify_host_present() {
    let seq_val = HOST_PRESENT_SEQ.fetch_add(1, Ordering::SeqCst).wrapping_add(1);
    if !DLSS5_WAITING_FOR_FRAME.load(Ordering::SeqCst) {
        return;
    }
    let (lock, cv) = host_present_wake();
    if let Ok(mut seq) = lock.lock() {
        *seq = seq_val;
    }
    cv.notify_all();
}

pub(crate) fn wait_host_present_since(seen_seq: u64, timeout: Duration) {
    if HOST_PRESENT_SEQ.load(Ordering::SeqCst) != seen_seq {
        return;
    }
    DLSS5_WAITING_FOR_FRAME.store(true, Ordering::SeqCst);
    if HOST_PRESENT_SEQ.load(Ordering::SeqCst) == seen_seq {
        let (lock, cv) = host_present_wake();
        if let Ok(g) = lock.lock() {
            let _ = cv.wait_timeout_while(g, timeout, |_| {
                HOST_PRESENT_SEQ.load(Ordering::SeqCst) == seen_seq
            });
        }
    }
    DLSS5_WAITING_FOR_FRAME.store(false, Ordering::Release);
}

/// Records the monitor's native refresh rate (`Hz`) and user FPS cap (`0` = Uncapped) so DLSS 5 FG
/// can compute the host headroom cap cleanly.
pub fn report_host_pacing_hints(display_hz: u32, user_fps_cap: u32) {
    if display_hz >= 48 {
        LIVE_DISPLAY_HZ.store(display_hz, Ordering::Relaxed);
    }
    USER_FPS_CAP.store(user_fps_cap, Ordering::Relaxed);
}

/// Returns the active automatic host-game FPS headroom cap when DLSS 5 FG is running (`0` = none).
#[inline]
pub fn active_auto_game_fps_cap() -> u32 {
    DLSS5_AUTO_GAME_CAP.load(Ordering::Acquire)
}

fn set_status_text(msg: impl Into<String>) {
    if let Ok(mut g) = ctl().0.lock() {
        g.last_status = msg.into();
    }
}

/// Returns `true` when `dir` directly contains the NeuralScreen DLSS 5 host (`nvngx.dll`)
/// and NVIDIA Neural Rendering DLL (`nvngx_dlssnr.dll`).
pub fn is_valid_runtime_dir(dir: &Path) -> bool {
    dir.join("nvngx.dll").is_file() && dir.join("nvngx_dlssnr.dll").is_file()
}

/// Checks `dir` and common NeuralScreen sub-layouts (`native\`, `_internal\`, `bin\`, `neural\`).
pub fn find_runtime_inside(dir: &Path) -> Option<PathBuf> {
    if is_valid_runtime_dir(dir) {
        return Some(dir.to_path_buf());
    }
    for sub in ["neural", "native", "_internal", "bin", "runtime"] {
        let p = dir.join(sub);
        if is_valid_runtime_dir(&p) {
            return Some(p);
        }
    }
    None
}

/// Shallow scan of a parent folder (`GTA VI\`, `Downloads\`, `Desktop\`, etc.) for any subfolder
/// whose name looks like NeuralScreen or DLSS 5.
fn scan_parent_for_neural_dir(parent: &Path) -> Option<PathBuf> {
    let entries = std::fs::read_dir(parent).ok()?;
    for entry in entries.flatten().take(64) {
        let p = entry.path();
        if !p.is_dir() {
            continue;
        }
        let low = entry.file_name().to_string_lossy().to_ascii_lowercase();
        if low.contains("neural") || low.contains("dlss5") || low.contains("dlss 5") || low.contains("dlssnr") {
            if let Some(found) = find_runtime_inside(&p) {
                return Some(found);
            }
        }
    }
    None
}

/// Discovers optional standalone DLSS 5 native worker directory (`nvngx.dll` + `nvngx_dlssnr.dll`).
/// Checks `M0_NEURAL_DIR` -> `Larp\M0ModMenu\neural\` -> `Larp\neural\` -> `Larp\larpBoost\neural\`
/// -> `Larp\bin\neural\` -> `Larp\NeuralScreen` / `Larp\DLSS5` -> sibling folders next to `Larp\`
/// -> common user locations (`Downloads`, `Desktop`, `%LOCALAPPDATA%`).
pub fn resolve_runtime_dir_from(stuff_dir: &Path, larp_root: &Path) -> Option<PathBuf> {
    let mut direct = Vec::new();
    if let Ok(env_dir) = std::env::var("M0_NEURAL_DIR")
        && !env_dir.trim().is_empty()
    {
        direct.push(PathBuf::from(env_dir.trim()));
    }
    direct.push(stuff_dir.join("neural"));
    direct.push(larp_root.join("neural"));
    direct.push(larp_root.join("larpBoost").join("neural"));
    direct.push(larp_root.join("bin").join("neural"));
    direct.push(larp_root.join("NeuralScreen"));
    direct.push(larp_root.join("DLSS5"));
    if let Some(parent) = larp_root.parent() {
        direct.push(parent.join("NeuralScreen"));
        direct.push(parent.join("DLSS5"));
        direct.push(parent.join("neural"));
    }

    for dir in direct {
        if let Some(found) = find_runtime_inside(&dir) {
            return Some(found);
        }
    }

    if let Some(parent) = larp_root.parent()
        && let Some(found) = scan_parent_for_neural_dir(parent)
    {
        return Some(found);
    }

    // Also auto-discover if the user extracted NeuralScreen in Downloads, Desktop, or LocalAppData
    if let Ok(profile) = std::env::var("USERPROFILE") {
        let home = PathBuf::from(profile);
        for sub in ["Downloads", "Desktop", "Documents"] {
            if let Some(found) = scan_parent_for_neural_dir(&home.join(sub)) {
                return Some(found);
            }
        }
    }
    if let Ok(local_app) = std::env::var("LOCALAPPDATA")
        && let Some(found) = scan_parent_for_neural_dir(&PathBuf::from(local_app))
    {
        return Some(found);
    }
    None
}

pub fn resolve_runtime_dir() -> Option<PathBuf> {
    static CACHED: OnceLock<Mutex<(Instant, Option<PathBuf>)>> = OnceLock::new();
    let lock = CACHED.get_or_init(|| {
        Mutex::new((
            Instant::now() - Duration::from_secs(60),
            None,
        ))
    });
    if let Ok(mut g) = lock.lock() {
        // Return immediately when already found (and still valid) or checked within the last 3s.
        if let Some(ref p) = g.1
            && is_valid_runtime_dir(p)
        {
            return Some(p.clone());
        }
        if g.0.elapsed() < Duration::from_secs(3) {
            return g.1.clone();
        }
        let found = resolve_runtime_dir_from(&resolve_stuff_dir(), &resolve_larp_root());
        *g = (Instant::now(), found.clone());
        return found;
    }
    resolve_runtime_dir_from(&resolve_stuff_dir(), &resolve_larp_root())
}

pub fn register_target_hwnd(hwnd: usize) {
    if hwnd != 0 {
        let prev = TARGET_HWND.swap(hwnd, Ordering::AcqRel);
        if prev != hwnd {
            ctl().1.notify_all();
        }
    }
}

pub fn report_swapchain_hdr(is_hdr: bool) {
    let prev = SWAPCHAIN_IS_HDR.swap(is_hdr, Ordering::AcqRel);
    if prev != is_hdr {
        ctl().1.notify_all();
    }
}

/// Returns `true` when `larp.exe`'s live DXGI swapchain is actively presenting HDR10 (`R10G10B10A2`) or scRGB (`R16G16B16A16F`).
#[inline]
pub fn swapchain_is_hdr() -> bool {
    SWAPCHAIN_IS_HDR.load(Ordering::Acquire)
}

/// Reports the detected host GPU profile so `Dlss5ArchSpoofMode::Auto` automatically passes
/// `NS_ARCH_SPOOF=1` on RTX 40 (Ada) & RTX 30/20 cards while keeping RTX 50 Blackwell native (`0`),
/// and guards AMD/Intel GPUs from launching the NVIDIA-only `nvngx.dll --live` worker.
pub fn report_gpu_arch(hw: &HardwareProfile) {
    let non_nv = hw.is_amd || hw.is_intel;
    let prev_nv = GPU_NON_NVIDIA.swap(non_nv, Ordering::AcqRel);
    let need = hw.needs_dlss5_arch_spoof();
    let prev = GPU_NEEDS_ARCH_SPOOF.swap(need, Ordering::AcqRel);
    let prev_vram = GPU_VRAM_MB.swap(hw.vram_mb, Ordering::AcqRel);
    if hw.display_hz >= 48 {
        LIVE_DISPLAY_HZ.store(hw.display_hz, Ordering::Relaxed);
    }
    if prev != need || prev_nv != non_nv || prev_vram != hw.vram_mb {
        ctl().1.notify_all();
    }
}

/// True when Built-In DLSS 5 is actively running and configured to auto-pause HLSL Clarity.
#[inline]
pub fn should_pause_clarity_shader() -> bool {
    RUNTIME_ACTIVE_FOR_CLARITY.load(Ordering::Relaxed)
}

#[inline]
pub fn is_active() -> bool {
    matches!(
        EnginePhase::from_u32(ENGINE_PHASE.load(Ordering::Relaxed)),
        EnginePhase::Active
            | EnginePhase::Starting
            | EnginePhase::Reconfiguring
            | EnginePhase::Stopping
    )
}

/// Notifies the supervisor whether the user is currently browsing `[Insert] -> DLSS 5`.
/// While open, cold worker restarts (`interval`, `hdr`, `cap`, etc.) are batched instead of
/// tearing down NGX on every intermediate click; closing the DLSS 5 menu commits once.
pub fn sync_menu_open(open_in_dlss5: bool) {
    let prev = MENU_DLSS5_BROWSE_OPEN.swap(open_in_dlss5, Ordering::AcqRel);
    if prev && !open_in_dlss5 && PENDING_RESTART_WAITING.load(Ordering::Acquire) {
        commit_pending_restarts();
    }
}

/// Returns `true` when cold-restart DLSS 5 settings (`NR Interval`, `HDR`, `Capture`, etc.)
/// have been modified while browsing and are waiting for Apply or menu close.
#[inline]
pub fn has_pending_restart() -> bool {
    PENDING_RESTART_WAITING.load(Ordering::Acquire)
}

/// Immediately commits any batched cold-restart DLSS 5 changes in a single worker reload.
pub fn commit_pending_restarts() {
    FORCE_COMMIT_RESTART_SEQ.fetch_add(1, Ordering::AcqRel);
    PENDING_RESTART_WAITING.store(false, Ordering::Release);
    ctl().1.notify_all();
}

pub fn snapshot() -> NeuralEngineSnapshot {
    let dir = resolve_runtime_dir();
    let opti_live_ini = (!GPU_NON_NVIDIA.load(Ordering::Acquire))
        .then(crate::injector::active_optiscaler_live_nr_ini)
        .flatten();
    let optiscaler_presr_live = opti_live_ini.is_some();
    let last_status = ctl()
        .0
        .lock()
        .map(|g| g.last_status.clone())
        .unwrap_or_default();
    NeuralEngineSnapshot {
        phase: EnginePhase::from_u32(ENGINE_PHASE.load(Ordering::Acquire)),
        runtime_found: dir.is_some() || optiscaler_presr_live,
        runtime_dir: if optiscaler_presr_live {
            opti_live_ini
        } else {
            dir
        },
        nr_fps: (NR_FPS_X10.load(Ordering::Relaxed) as f32) / 10.0,
        fg_fps: (FG_FPS_X10.load(Ordering::Relaxed) as f32) / 10.0,
        fg_live_mult: FG_LIVE_MULT.load(Ordering::Relaxed),
        nvofa_active: NVOFA_ACTIVE.load(Ordering::Relaxed),
        hdr_active: HDR_LIVE.load(Ordering::Relaxed),
        full_w: LIVE_FULL_W.load(Ordering::Relaxed),
        full_h: LIVE_FULL_H.load(Ordering::Relaxed),
        work_w: LIVE_WORK_W.load(Ordering::Relaxed),
        work_h: LIVE_WORK_H.load(Ordering::Relaxed),
        frames_processed: FRAMES_PROCESSED.load(Ordering::Relaxed),
        low_base_fps_warning: LOW_BASE_FPS_FOR_FG.load(Ordering::Relaxed),
        optiscaler_presr_live,
        last_status,
    }
}

/// Gates external DLSS 5 worker startup until `SwapChain::Present()` passes any cold PSO warmup
/// stalls and the focused `Americas` window renders steady frames.
#[derive(Clone, Copy, Debug, Default)]
pub struct BootRenderGate {
    first_present_ms: u64,
    last_present_ms: u64,
    last_stall_ms: u64,
    steady_frames: u32,
    ready: bool,
}

impl BootRenderGate {
    pub const MIN_ELAPSED_MS: u64 = 4_000;
    pub const STALL_GAP_MS: u64 = 400;
    pub const STALL_COOLDOWN_MS: u64 = 2_000;
    pub const MIN_STEADY_FRAMES: u32 = 60;

    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_ready(&self) -> bool {
        self.ready
    }

    pub fn observe_present(
        &mut self,
        now_ms: u64,
        hwnd_visible_and_focused: bool,
        menu_open: bool,
    ) -> bool {
        if self.ready {
            return true;
        }
        if menu_open {
            self.ready = true;
            return true;
        }
        if self.first_present_ms == 0 {
            self.first_present_ms = now_ms;
            self.last_present_ms = now_ms;
            self.last_stall_ms = now_ms;
            return false;
        }
        let dt = now_ms.saturating_sub(self.last_present_ms);
        self.last_present_ms = now_ms;
        if dt > Self::STALL_GAP_MS {
            self.last_stall_ms = now_ms;
            self.steady_frames = 0;
            return false;
        }
        if !hwnd_visible_and_focused {
            self.steady_frames = self.steady_frames.min(10);
            return false;
        }
        self.steady_frames = self.steady_frames.saturating_add(1);
        let elapsed_ok = now_ms.saturating_sub(self.first_present_ms) >= Self::MIN_ELAPSED_MS;
        let cooldown_ok = now_ms.saturating_sub(self.last_stall_ms) >= Self::STALL_COOLDOWN_MS;
        if elapsed_ok && cooldown_ok && self.steady_frames >= Self::MIN_STEADY_FRAMES {
            self.ready = true;
        }
        self.ready
    }
}

#[inline]
pub fn is_boot_render_ready() -> bool {
    BOOT_RENDER_READY.load(Ordering::Acquire)
}

fn ensure_supervisor_started() {
    #[cfg(windows)]
    {
        if !crate::injector::is_larp_process() {
            return;
        }
        if !THREAD_STARTED.swap(true, Ordering::AcqRel) {
            STOP_REQUESTED.store(false, Ordering::Release);
            let _ = std::thread::Builder::new()
                .name("m0-dlss5".into())
                .spawn(supervisor_loop);
        }
    }
}

/// Defers spawning `nvngx.dll --live` until `Present` sees steady focused rendering past the
/// initial cold-boot pipeline hold so DLSS 5 never overlays a blank startup boot window.
pub fn arm_deferred_start(cfg: &BoostConfig) {
    update_config(cfg);
    if !crate::injector::is_larp_process() {
        return;
    }
    DEFERRED_START_ARMED.store(true, Ordering::Release);
    if BOOT_RENDER_READY.load(Ordering::Acquire) {
        ensure_supervisor_started();
    } else if cfg.dlss5_enabled {
        ENGINE_PHASE.store(EnginePhase::WaitingWindow as u32, Ordering::Release);
        set_status_text("Waiting for game boot & Americas focus...");
    }
}

pub fn step_boot_render_gate(now_ms: u64, hwnd_visible_and_focused: bool, menu_open: bool) {
    if BOOT_RENDER_READY.load(Ordering::Acquire) {
        return;
    }
    let gate = BOOT_RENDER_GATE.get_or_init(|| Mutex::new(BootRenderGate::new()));
    let became_ready = if let Ok(mut g) = gate.lock() {
        g.observe_present(now_ms, hwnd_visible_and_focused, menu_open)
    } else {
        false
    };
    if became_ready {
        BOOT_RENDER_READY.store(true, Ordering::Release);
        if DEFERRED_START_ARMED.load(Ordering::Acquire) {
            ensure_supervisor_started();
        }
    }
}

pub fn mark_boot_ready_and_start(cfg: &BoostConfig) {
    BOOT_RENDER_READY.store(true, Ordering::Release);
    start(cfg);
}

pub fn start(cfg: &BoostConfig) {
    update_config(cfg);
    BOOT_RENDER_READY.store(true, Ordering::Release);
    DEFERRED_START_ARMED.store(true, Ordering::Release);
    ensure_supervisor_started();
}

pub fn update_config(cfg: &BoostConfig) {
    let params = NeuralParams::from_config(cfg);
    if let Ok(mut g) = ctl().0.lock() {
        g.desired = params;
        g.generation = g.generation.wrapping_add(1);
    }
    ctl().1.notify_all();
}

pub fn shutdown() {
    STOP_REQUESTED.store(true, Ordering::Release);
    RUNTIME_ACTIVE_FOR_CLARITY.store(false, Ordering::Release);
    DLSS5_AUTO_GAME_CAP.store(0, Ordering::Release);
    notify_host_present();
    ctl().1.notify_all();
}

/// Lock-free, allocation-free immediate termination of the DLSS 5 worker Job Object.
/// Safe to invoke directly from `DllMain(DLL_PROCESS_DETACH)` so `nvngx.dll --live` never lingers
/// for even a millisecond after `larp.exe` exits.
pub fn terminate_worker_job_on_process_exit() {
    STOP_REQUESTED.store(true, Ordering::Release);
    #[cfg(windows)]
    win_impl::terminate_job_now();
}

// ---------------------------------------------------------------------------
// Windows Implementation: Job Object, Shared Gray Section, Wire Session
// ---------------------------------------------------------------------------

#[cfg(windows)]
mod win_impl {
    use super::*;
    use std::ffi::c_void;
    use std::fs::File;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::os::windows::io::FromRawHandle;
    use std::sync::mpsc::{self, Receiver};

    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, HWND, INVALID_HANDLE_VALUE, RECT};
    use windows_sys::Win32::Graphics::Gdi::{
        DEVMODEW, ENUM_CURRENT_SETTINGS, EnumDisplaySettingsW, GetMonitorInfoW,
        MONITOR_DEFAULTTONEAREST, MONITORINFOEXW, MonitorFromWindow,
    };
    use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleA, GetProcAddress};
    use windows_sys::Win32::System::Memory::{CreateFileMappingA, PAGE_READWRITE};
    use windows_sys::Win32::System::Threading::GetCurrentProcessId;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GA_ROOTOWNER, GetAncestor, GetForegroundWindow, GetWindowRect, GetWindowThreadProcessId,
        IsIconic, IsWindow, IsWindowVisible,
    };

    const CREATE_SUSPENDED: u32 = 0x0000_0004;
    const CREATE_UNICODE_ENVIRONMENT: u32 = 0x0000_0400;
    const NORMAL_PRIORITY_CLASS: u32 = 0x0000_0020;
    const HIGH_PRIORITY_CLASS: u32 = 0x0000_0080;
    const ABOVE_NORMAL_PRIORITY_CLASS: u32 = 0x0000_8000;
    const DUPLICATE_SAME_ACCESS: u32 = 0x0000_0002;
    const D3DKMT_SCHEDULINGPRIORITYCLASS_NORMAL: i32 = 2;
    const D3DKMT_SCHEDULINGPRIORITYCLASS_ABOVE_NORMAL: i32 = 3;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const EXTENDED_STARTUPINFO_PRESENT: u32 = 0x0008_0000;
    const STARTF_USESTDHANDLES: u32 = 0x0000_0100;
    const HANDLE_FLAG_INHERIT: u32 = 0x0000_0001;
    const PROC_THREAD_ATTRIBUTE_HANDLE_LIST: usize = 0x0002_0002;
    const WAIT_OBJECT_0: u32 = 0x0000_0000;
    const CREATE_WAITABLE_TIMER_MANUAL_RESET: u32 = 0x0000_0001;
    const CREATE_WAITABLE_TIMER_HIGH_RESOLUTION: u32 = 0x0000_0002;
    const TIMER_ALL_ACCESS: u32 = 0x001F_0003;
    const DWMWA_EXTENDED_FRAME_BOUNDS: u32 = 9;
    const JOB_OBJECT_EXTENDED_LIMIT_INFO_CLASS: u32 = 9;
    const JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE: u32 = 0x0000_2000;
    const PROCESS_INFORMATION_CLASS_POWER_THROTTLING: u32 = 4;
    const PROCESS_POWER_THROTTLING_CURRENT_VERSION: u32 = 1;
    const PROCESS_POWER_THROTTLING_EXECUTION_SPEED: u32 = 0x1;
    const PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION: u32 = 0x4;

    #[repr(C)]
    pub(super) struct SecurityAttributes {
        pub n_length: u32,
        pub lp_security_descriptor: *mut c_void,
        pub b_inherit_handle: i32,
    }

    #[repr(C)]
    struct StartupInfoW {
        cb: u32,
        lp_reserved: *mut u16,
        lp_desktop: *mut u16,
        lp_title: *mut u16,
        dw_x: u32,
        dw_y: u32,
        dw_x_size: u32,
        dw_y_size: u32,
        dw_x_count_chars: u32,
        dw_y_count_chars: u32,
        dw_fill_attribute: u32,
        dw_flags: u32,
        w_show_window: u16,
        cb_reserved2: u16,
        lp_reserved2: *mut u8,
        h_std_input: HANDLE,
        h_std_output: HANDLE,
        h_std_error: HANDLE,
    }

    #[repr(C)]
    struct StartupInfoExW {
        startup_info: StartupInfoW,
        lp_attribute_list: *mut c_void,
    }

    #[repr(C)]
    struct ProcessInformation {
        h_process: HANDLE,
        h_thread: HANDLE,
        dw_process_id: u32,
        dw_thread_id: u32,
    }

    #[cfg(target_arch = "x86_64")]
    const _: () = {
        assert!(std::mem::size_of::<StartupInfoW>() == 104);
        assert!(std::mem::size_of::<StartupInfoExW>() == 112);
        assert!(std::mem::size_of::<ProcessInformation>() == 24);
    };

    #[repr(C)]
    struct ProcessPowerThrottlingState {
        version: u32,
        control_mask: u32,
        state_mask: u32,
    }

    #[repr(C)]
    #[derive(Default)]
    struct JobObjectBasicLimitInfo {
        per_process_user_time_limit: i64,
        per_job_user_time_limit: i64,
        limit_flags: u32,
        minimum_working_set_size: usize,
        maximum_working_set_size: usize,
        active_process_limit: u32,
        affinity: usize,
        priority_class: u32,
        scheduling_class: u32,
    }

    #[repr(C)]
    #[derive(Default)]
    struct IoCounters {
        read_op: u64,
        write_op: u64,
        other_op: u64,
        read_bytes: u64,
        write_bytes: u64,
        other_bytes: u64,
    }

    #[repr(C)]
    #[derive(Default)]
    struct JobObjectExtendedLimitInfo {
        basic: JobObjectBasicLimitInfo,
        io: IoCounters,
        process_memory_limit: usize,
        job_memory_limit: usize,
        peak_process_memory_used: usize,
        peak_job_memory_used: usize,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateJobObjectW(lp_job_attributes: *mut c_void, lp_name: *const u16) -> HANDLE;
        fn SetInformationJobObject(
            h_job: HANDLE,
            info_class: u32,
            lp_info: *const c_void,
            cb_info_len: u32,
        ) -> i32;
        fn AssignProcessToJobObject(h_job: HANDLE, h_process: HANDLE) -> i32;
        fn TerminateJobObject(h_job: HANDLE, u_exit_code: u32) -> i32;
        fn SetProcessInformation(
            h_process: HANDLE,
            process_information_class: u32,
            process_information: *const c_void,
            process_information_size: u32,
        ) -> i32;
        fn CreatePipe(
            h_read_pipe: *mut HANDLE,
            h_write_pipe: *mut HANDLE,
            lp_pipe_attributes: *const SecurityAttributes,
            n_size: u32,
        ) -> i32;
        fn SetHandleInformation(h_object: HANDLE, dw_mask: u32, dw_flags: u32) -> i32;
        fn InitializeProcThreadAttributeList(
            lp_attribute_list: *mut c_void,
            dw_attribute_count: u32,
            dw_flags: u32,
            lp_size: *mut usize,
        ) -> i32;
        fn UpdateProcThreadAttribute(
            lp_attribute_list: *mut c_void,
            dw_flags: u32,
            attribute: usize,
            lp_value: *mut c_void,
            cb_size: usize,
            lp_previous_value: *mut c_void,
            lp_return_size: *mut usize,
        ) -> i32;
        fn DeleteProcThreadAttributeList(lp_attribute_list: *mut c_void);
        fn CreateProcessW(
            lp_application_name: *const u16,
            lp_command_line: *mut u16,
            lp_process_attributes: *const c_void,
            lp_thread_attributes: *const c_void,
            b_inherit_handles: i32,
            dw_creation_flags: u32,
            lp_environment: *const c_void,
            lp_current_directory: *const u16,
            lp_startup_info: *const StartupInfoExW,
            lp_process_information: *mut ProcessInformation,
        ) -> i32;
        fn ResumeThread(h_thread: HANDLE) -> u32;
        fn GetCurrentProcess() -> HANDLE;
        fn DuplicateHandle(
            h_source_process_handle: HANDLE,
            h_source_handle: HANDLE,
            h_target_process_handle: HANDLE,
            lp_target_handle: *mut HANDLE,
            dw_desired_access: u32,
            b_inherit_handle: i32,
            dw_options: u32,
        ) -> i32;
        fn SetPriorityClass(h_process: HANDLE, dw_priority_class: u32) -> i32;
        fn TerminateProcess(h_process: HANDLE, u_exit_code: u32) -> i32;
        fn WaitForSingleObject(h_handle: HANDLE, dw_milliseconds: u32) -> u32;
        fn CreateWaitableTimerExW(
            lp_timer_attributes: *const c_void,
            lp_timer_name: *const u16,
            dw_flags: u32,
            dw_desired_access: u32,
        ) -> HANDLE;
        fn SetWaitableTimer(
            h_timer: HANDLE,
            lp_due_time: *const i64,
            l_period: i32,
            pfn_completion_routine: *const c_void,
            lp_arg_to_completion_routine: *const c_void,
            f_resume: i32,
        ) -> i32;
        fn GetLastError() -> u32;
    }

    #[link(name = "winmm")]
    unsafe extern "system" {
        fn timeBeginPeriod(u_period: u32) -> u32;
        fn timeEndPeriod(u_period: u32) -> u32;
    }

    struct MmTimer1msGuard(bool);
    impl MmTimer1msGuard {
        fn acquire() -> Self {
            Self(unsafe { timeBeginPeriod(1) == 0 })
        }
    }
    impl Drop for MmTimer1msGuard {
        fn drop(&mut self) {
            if self.0 {
                unsafe {
                    let _ = timeEndPeriod(1);
                }
            }
        }
    }

    /// Reusable high-resolution Windows waitable timer (`CREATE_WAITABLE_TIMER_HIGH_RESOLUTION`)
    /// with a brief spin-tail so DLSS-G's 4–8 ms present windows never hit 15.6 ms sleep jitter.
    pub(super) struct HiResTimer(HANDLE);
    impl HiResTimer {
        pub(super) fn new() -> Self {
            unsafe {
                let h = CreateWaitableTimerExW(
                    std::ptr::null(),
                    std::ptr::null(),
                    CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
                    TIMER_ALL_ACCESS,
                );
                if !h.is_null() {
                    return Self(h);
                }
                let h2 = CreateWaitableTimerExW(
                    std::ptr::null(),
                    std::ptr::null(),
                    CREATE_WAITABLE_TIMER_MANUAL_RESET,
                    TIMER_ALL_ACCESS,
                );
                Self(h2)
            }
        }

        pub(super) fn sleep_until(&self, deadline: Instant) {
            const SPIN_TAIL: Duration = Duration::from_micros(1_200);
            loop {
                let now = Instant::now();
                if now >= deadline {
                    return;
                }
                let rem = deadline - now;
                if rem <= SPIN_TAIL || self.0.is_null() {
                    if rem > Duration::from_millis(2) && self.0.is_null() {
                        std::thread::sleep(rem - Duration::from_millis(2));
                    }
                    while Instant::now() < deadline {
                        std::hint::spin_loop();
                    }
                    return;
                }
                let wait_dur = rem - SPIN_TAIL;
                // Negative 100-ns units indicate relative wait duration for SetWaitableTimer.
                let due_100ns = -((wait_dur.as_nanos() / 100).max(1) as i64);
                let ok = unsafe {
                    SetWaitableTimer(
                        self.0,
                        &due_100ns,
                        0,
                        std::ptr::null(),
                        std::ptr::null(),
                        0,
                    ) != 0
                };
                if ok {
                    let ms = (wait_dur.as_millis() as u32).saturating_add(4);
                    unsafe {
                        let _ = WaitForSingleObject(self.0, ms);
                    }
                } else {
                    std::thread::sleep(Duration::from_millis(1));
                }
            }
        }
    }
    impl Drop for HiResTimer {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    let _ = CloseHandle(self.0);
                }
                self.0 = std::ptr::null_mut();
            }
        }
    }

    #[link(name = "dwmapi")]
    unsafe extern "system" {
        fn DwmGetWindowAttribute(
            hwnd: HWND,
            dw_attribute: u32,
            pv_attribute: *mut c_void,
            cb_attribute: u32,
        ) -> i32;
    }

    static WORKER_JOB: AtomicUsize = AtomicUsize::new(0);

    fn ensure_kill_on_close_job() -> HANDLE {
        let existing = WORKER_JOB.load(Ordering::Acquire);
        if existing != 0 {
            return existing as HANDLE;
        }
        unsafe {
            let job = CreateJobObjectW(std::ptr::null_mut(), std::ptr::null());
            if job.is_null() {
                return std::ptr::null_mut();
            }
            let mut info = JobObjectExtendedLimitInfo::default();
            info.basic.limit_flags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            let ok = SetInformationJobObject(
                job,
                JOB_OBJECT_EXTENDED_LIMIT_INFO_CLASS,
                (&info as *const JobObjectExtendedLimitInfo).cast(),
                std::mem::size_of::<JobObjectExtendedLimitInfo>() as u32,
            );
            if ok == 0 {
                let _ = CloseHandle(job);
                return std::ptr::null_mut();
            }
            match WORKER_JOB.compare_exchange(0, job as usize, Ordering::AcqRel, Ordering::Acquire) {
                Ok(_) => job,
                Err(prev) => {
                    let _ = CloseHandle(job);
                    prev as HANDLE
                }
            }
        }
    }

    pub(super) fn terminate_job_now() {
        let job = WORKER_JOB.load(Ordering::Acquire) as HANDLE;
        if !job.is_null() {
            unsafe {
                let _ = TerminateJobObject(job, 0);
            }
        }
    }

    fn assign_handle_to_job(process_handle: HANDLE) {
        let job = ensure_kill_on_close_job();
        if !job.is_null() && !process_handle.is_null() {
            unsafe {
                let _ = AssignProcessToJobObject(job, process_handle);
            }
        }
    }

    /// Opts the hidden `nvngx.dll` worker out of Windows 11 EcoQoS background CPU throttling
    /// and coarse 15.6 ms timer demotion (exact match to NeuralScreen `app/power.py`).
    fn disable_worker_power_throttling_handle(handle: HANDLE) {
        if handle.is_null() {
            return;
        }
        let mut state = ProcessPowerThrottlingState {
            version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
            control_mask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED
                | PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION,
            state_mask: 0,
        };
        let ok = unsafe {
            SetProcessInformation(
                handle,
                PROCESS_INFORMATION_CLASS_POWER_THROTTLING,
                (&state as *const ProcessPowerThrottlingState).cast(),
                std::mem::size_of::<ProcessPowerThrottlingState>() as u32,
            )
        };
        if ok == 0 {
            // Older Windows builds may reject IGNORE_TIMER_RESOLUTION (0x4); retry EXECUTION_SPEED.
            state.control_mask = PROCESS_POWER_THROTTLING_EXECUTION_SPEED;
            unsafe {
                let _ = SetProcessInformation(
                    handle,
                    PROCESS_INFORMATION_CLASS_POWER_THROTTLING,
                    (&state as *const ProcessPowerThrottlingState).cast(),
                    std::mem::size_of::<ProcessPowerThrottlingState>() as u32,
                );
            }
        }
    }

    fn encode_wide_z(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn build_unicode_env_block(overrides: &[(&str, Option<String>)]) -> Vec<u16> {
        // Strip port-specific host env vars (`BOGDY_*`, `LARP_*`, `VICTORY_*`) so the isolated
        // `nvngx.dll` worker never inherits stray game-engine switches.
        let mut pairs: Vec<(String, String)> = std::env::vars_os()
            .map(|(k, v)| (k.to_string_lossy().into_owned(), v.to_string_lossy().into_owned()))
            .filter(|(k, _)| {
                let up = k.to_ascii_uppercase();
                !up.starts_with("BOGDY_")
                    && !up.starts_with("LARP_")
                    && !up.starts_with("VICTORY_")
            })
            .collect();
        for (k, val_opt) in overrides {
            pairs.retain(|(ek, _)| !ek.eq_ignore_ascii_case(k));
            if let Some(v) = val_opt {
                pairs.push(((*k).to_owned(), v.clone()));
            }
        }
        pairs.sort_by(|a, b| a.0.to_ascii_uppercase().cmp(&b.0.to_ascii_uppercase()));

        let mut block = Vec::<u16>::with_capacity(4096);
        for (k, v) in pairs {
            block.extend(k.encode_utf16());
            block.push(b'=' as u16);
            block.extend(v.encode_utf16());
            block.push(0);
        }
        block.push(0);
        block
    }

    /// Strict single-flight slot tracking any active or terminating `nvngx.dll` child process.
    /// Ensures a new worker is NEVER spawned until the previous process handle is signaled dead.
    static ACTIVE_CHILD_HANDLE: OnceLock<Mutex<Option<(usize, u32)>>> = OnceLock::new();
    static SINGLE_FLIGHT_LIFECYCLE: OnceLock<Mutex<()>> = OnceLock::new();

    fn active_child_slot() -> &'static Mutex<Option<(usize, u32)>> {
        ACTIVE_CHILD_HANDLE.get_or_init(|| Mutex::new(None))
    }

    fn single_flight_lock() -> &'static Mutex<()> {
        SINGLE_FLIGHT_LIFECYCLE.get_or_init(|| Mutex::new(()))
    }

    fn register_active_child(handle: HANDLE, pid: u32) {
        if handle.is_null() {
            return;
        }
        unsafe {
            let mut dup: HANDLE = std::ptr::null_mut();
            let cur = GetCurrentProcess();
            if DuplicateHandle(cur, handle, cur, &mut dup, 0, 0, DUPLICATE_SAME_ACCESS) != 0
                && !dup.is_null()
            {
                if let Ok(mut slot) = active_child_slot().lock() {
                    if let Some((old_h, old_pid)) = slot.take() {
                        let oh = old_h as HANDLE;
                        if WaitForSingleObject(oh, 0) != WAIT_OBJECT_0 {
                            let _ = TerminateProcess(oh, 1);
                            let _ = WaitForSingleObject(oh, 5000);
                            crate::config::append_boost_log(&format!(
                                "[DLSS5] Reaped leftover handle pid={old_pid} before registering pid={pid}"
                            ));
                        }
                        let _ = CloseHandle(oh);
                    }
                    *slot = Some((dup as usize, pid));
                } else {
                    let _ = CloseHandle(dup);
                }
            }
        }
    }

    fn clear_active_child_if_pid(pid: u32) {
        if let Ok(mut slot) = active_child_slot().lock()
            && slot.is_some_and(|(_, p)| p == pid)
            && let Some((h, _)) = slot.take()
        {
            unsafe {
                let _ = CloseHandle(h as HANDLE);
            }
        }
    }

    /// Blocks until any previously spawned `nvngx.dll` child process handle is signaled dead
    /// (`WAIT_OBJECT_0`), terminating it cleanly if it did not exit gracefully within 3 seconds.
    fn ensure_previous_worker_dead(context: &str) {
        let taken = active_child_slot().lock().ok().and_then(|mut g| g.take());
        let Some((h_raw, old_pid)) = taken else {
            return;
        };
        let h = h_raw as HANDLE;
        unsafe {
            if WaitForSingleObject(h, 0) != WAIT_OBJECT_0 {
                ENGINE_PHASE.store(EnginePhase::Stopping as u32, Ordering::Release);
                set_status_text("Stopping previous DLSS 5 worker...");
                if WaitForSingleObject(h, 3000) != WAIT_OBJECT_0 {
                    let _ = TerminateProcess(h, 1);
                    let mut reaped = false;
                    for _ in 0..4 {
                        if WaitForSingleObject(h, 4000) == WAIT_OBJECT_0 {
                            reaped = true;
                            break;
                        }
                        let _ = TerminateProcess(h, 1);
                    }
                    crate::config::append_boost_log(&format!(
                        "[DLSS5] Single-flight reap pid={old_pid} ({context}): {}",
                        if reaped { "dead (WAIT_OBJECT_0)" } else { "kernel handle timeout" }
                    ));
                }
            }
            let _ = CloseHandle(h);
        }
    }

    fn reap_child_until_dead(child: &mut IsolatedChild, context: &str, try_graceful_first: bool) {
        let dead_pid = child.pid();
        if !child.has_exited() {
            if !try_graceful_first || !child.wait_timeout(3000) {
                child.kill();
                let mut reaped = false;
                for _ in 0..4 {
                    if child.wait_timeout(4000) {
                        reaped = true;
                        break;
                    }
                    child.kill();
                }
                crate::config::append_boost_log(&format!(
                    "[DLSS5] Reaped worker pid={dead_pid} ({context}): {}",
                    if reaped { "dead" } else { "timeout" }
                ));
            }
        }
        clear_active_child_if_pid(dead_pid);
    }

    fn set_child_priority_split(
        handle: HANDLE,
        pid: u32,
        cpu_prio: u32,
        gpu_above_normal: bool,
        msg: &str,
    ) {
        if handle.is_null() {
            return;
        }
        let gpu_prio = if gpu_above_normal {
            D3DKMT_SCHEDULINGPRIORITYCLASS_ABOVE_NORMAL
        } else {
            D3DKMT_SCHEDULINGPRIORITYCLASS_NORMAL
        };
        unsafe {
            let _ = SetPriorityClass(handle, cpu_prio);
            let name = b"gdi32.dll\0";
            let hmod = GetModuleHandleA(name.as_ptr());
            if !hmod.is_null() {
                let proc_name = b"D3DKMTSetProcessSchedulingPriorityClass\0";
                if let Some(addr) = GetProcAddress(hmod, proc_name.as_ptr()) {
                    type FnSetGpuPrio = unsafe extern "system" fn(HANDLE, i32) -> i32;
                    let func: FnSetGpuPrio = std::mem::transmute(addr);
                    let _ = func(handle, gpu_prio);
                }
            }
        }
        crate::config::append_boost_log(&format!("[DLSS5] {msg} (pid={pid})"));
    }

    fn step_down_init_high_priority_to_above_normal(handle: HANDLE, pid: u32) {
        set_child_priority_split(
            handle,
            pid,
            ABOVE_NORMAL_PRIORITY_CLASS,
            true,
            "NGX cold-start CACK complete — stepped worker CPU priority down from High to AboveNormal",
        );
    }

    fn raise_child_priority_to_above_normal(handle: HANDLE, pid: u32) {
        set_child_priority_split(
            handle,
            pid,
            ABOVE_NORMAL_PRIORITY_CLASS,
            true,
            "Live FG >= 2x active — raised worker CPU/GPU priority to above_normal",
        );
    }

    fn lower_child_priority_to_normal(handle: HANDLE, pid: u32) {
        // VIctory Bogdy runs with `AboveNormal` process priority + `BOGDY_THIN_BOOST=highest`
        // (priority 12) and `BOGDY_DSTORAGE_PRIORITY=above` (priority 11) — 25+ threads above
        // `NORMAL_PRIORITY_CLASS` (8) plus heavy uncapped DX12 GPU load. Keep both worker CPU and
        // GPU scheduling priority at `ABOVE_NORMAL` on Bogdy so neither pipe/DDA polling nor the
        // lightweight NR + Present queue starves into stuttering or `OUT1 timed out`.
        if crate::injector::is_bogdy_process() {
            set_child_priority_split(
                handle,
                pid,
                ABOVE_NORMAL_PRIORITY_CLASS,
                true,
                "NR-only active (Bogdy) — keeping worker CPU/GPU priority at AboveNormal",
            );
        } else {
            set_child_priority_split(
                handle,
                pid,
                NORMAL_PRIORITY_CLASS,
                false,
                "NR-only active — lowered worker CPU/GPU priority to normal",
            );
        }
    }

    /// Child process spawned with `PROC_THREAD_ATTRIBUTE_HANDLE_LIST` containing ONLY its 3 private
    /// stdin/stdout/stderr pipes.
    ///
    /// Critical fix: prevents `nvngx.dll --live` from inheriting `larp.exe`'s redirected
    /// `logs\play.log` / `logs\play.log.err` file handles (which otherwise raced with
    /// `launch.ps1:60` `Add-Content` and threw "file is being used by another process" on exit!).
    pub(super) struct IsolatedChild {
        process_handle: HANDLE,
        pid: u32,
    }

    impl IsolatedChild {
        pub fn spawn(
            exe: &Path,
            args: &str,
            cwd: &Path,
            env_overrides: &[(&str, Option<String>)],
            creation_flags: u32,
            assign_job: bool,
        ) -> Result<(Self, File, File, File), String> {
            unsafe {
                let sa = SecurityAttributes {
                    n_length: std::mem::size_of::<SecurityAttributes>() as u32,
                    lp_security_descriptor: std::ptr::null_mut(),
                    b_inherit_handle: 1,
                };
                let mut stdin_r: HANDLE = std::ptr::null_mut();
                let mut stdin_w: HANDLE = std::ptr::null_mut();
                let mut stdout_r: HANDLE = std::ptr::null_mut();
                let mut stdout_w: HANDLE = std::ptr::null_mut();
                let mut stderr_r: HANDLE = std::ptr::null_mut();
                let mut stderr_w: HANDLE = std::ptr::null_mut();

                let close_if = |h: HANDLE| {
                    if !h.is_null() {
                        let _ = CloseHandle(h);
                    }
                };

                if CreatePipe(&mut stdin_r, &mut stdin_w, &sa, 0) == 0
                    || CreatePipe(&mut stdout_r, &mut stdout_w, &sa, 0) == 0
                    || CreatePipe(&mut stderr_r, &mut stderr_w, &sa, 0) == 0
                {
                    let err = GetLastError();
                    close_if(stdin_r);
                    close_if(stdin_w);
                    close_if(stdout_r);
                    close_if(stdout_w);
                    close_if(stderr_r);
                    close_if(stderr_w);
                    return Err(format!("CreatePipe failed (win32={err})"));
                }

                // Parent ends MUST NOT be inherited; child ends MUST be explicitly allowlisted.
                let _ = SetHandleInformation(stdin_w, HANDLE_FLAG_INHERIT, 0);
                let _ = SetHandleInformation(stdout_r, HANDLE_FLAG_INHERIT, 0);
                let _ = SetHandleInformation(stderr_r, HANDLE_FLAG_INHERIT, 0);

                let mut attr_size = 0usize;
                let _ = InitializeProcThreadAttributeList(
                    std::ptr::null_mut(),
                    1,
                    0,
                    &mut attr_size,
                );
                let mut attr_buf = vec![0u64; (attr_size + 7) / 8 + 1];
                let attr_list = attr_buf.as_mut_ptr().cast::<c_void>();
                if attr_size == 0
                    || InitializeProcThreadAttributeList(attr_list, 1, 0, &mut attr_size) == 0
                {
                    let err = GetLastError();
                    close_if(stdin_r);
                    close_if(stdin_w);
                    close_if(stdout_r);
                    close_if(stdout_w);
                    close_if(stderr_r);
                    close_if(stderr_w);
                    return Err(format!("InitializeProcThreadAttributeList failed (win32={err})"));
                }

                let mut inherit_list: [HANDLE; 3] = [stdin_r, stdout_w, stderr_w];
                if UpdateProcThreadAttribute(
                    attr_list,
                    0,
                    PROC_THREAD_ATTRIBUTE_HANDLE_LIST,
                    inherit_list.as_mut_ptr().cast(),
                    std::mem::size_of_val(&inherit_list),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                ) == 0
                {
                    let err = GetLastError();
                    DeleteProcThreadAttributeList(attr_list);
                    close_if(stdin_r);
                    close_if(stdin_w);
                    close_if(stdout_r);
                    close_if(stdout_w);
                    close_if(stderr_r);
                    close_if(stderr_w);
                    return Err(format!("UpdateProcThreadAttribute failed (win32={err})"));
                }

                let exe_s = exe.to_string_lossy();
                let mut cmdline_w = encode_wide_z(&if args.is_empty() {
                    format!("\"{exe_s}\"")
                } else {
                    format!("\"{exe_s}\" {args}")
                });
                let app_w = encode_wide_z(&exe_s);
                let cwd_w = encode_wide_z(&cwd.to_string_lossy());
                let env_w = build_unicode_env_block(env_overrides);

                let mut si: StartupInfoExW = std::mem::zeroed();
                si.startup_info.cb = std::mem::size_of::<StartupInfoExW>() as u32;
                si.startup_info.dw_flags = STARTF_USESTDHANDLES;
                si.startup_info.h_std_input = stdin_r;
                si.startup_info.h_std_output = stdout_w;
                si.startup_info.h_std_error = stderr_w;
                si.lp_attribute_list = attr_list;

                let mut pi: ProcessInformation = std::mem::zeroed();
                let flags = creation_flags
                    | EXTENDED_STARTUPINFO_PRESENT
                    | CREATE_UNICODE_ENVIRONMENT
                    | CREATE_SUSPENDED;
                let ok = CreateProcessW(
                    app_w.as_ptr(),
                    cmdline_w.as_mut_ptr(),
                    std::ptr::null(),
                    std::ptr::null(),
                    1, // bInheritHandles = TRUE, strictly filtered by PROC_THREAD_ATTRIBUTE_HANDLE_LIST!
                    flags,
                    env_w.as_ptr().cast(),
                    cwd_w.as_ptr(),
                    &si,
                    &mut pi,
                );
                let err = if ok == 0 { GetLastError() } else { 0 };
                DeleteProcThreadAttributeList(attr_list);

                // Parent immediately closes child ends so EOF works cleanly on exit.
                close_if(stdin_r);
                close_if(stdout_w);
                close_if(stderr_w);

                if ok == 0 {
                    close_if(stdin_w);
                    close_if(stdout_r);
                    close_if(stderr_r);
                    return Err(format!("CreateProcessW failed (win32={err})"));
                }

                if assign_job {
                    assign_handle_to_job(pi.h_process);
                }
                disable_worker_power_throttling_handle(pi.h_process);
                let _ = ResumeThread(pi.h_thread);
                let _ = CloseHandle(pi.h_thread);

                let child = Self {
                    process_handle: pi.h_process,
                    pid: pi.dw_process_id,
                };
                let stdin = File::from_raw_handle(stdin_w as *mut c_void);
                let stdout = File::from_raw_handle(stdout_r as *mut c_void);
                let stderr = File::from_raw_handle(stderr_r as *mut c_void);
                Ok((child, stdin, stdout, stderr))
            }
        }

        pub fn pid(&self) -> u32 {
            self.pid
        }

        pub fn raw_handle(&self) -> HANDLE {
            self.process_handle
        }

        pub fn has_exited(&self) -> bool {
            if self.process_handle.is_null() {
                return true;
            }
            unsafe { WaitForSingleObject(self.process_handle, 0) == WAIT_OBJECT_0 }
        }

        pub fn kill(&mut self) {
            if !self.process_handle.is_null() {
                unsafe {
                    let _ = TerminateProcess(self.process_handle, 1);
                }
            }
        }

        pub fn wait_timeout(&self, ms: u32) -> bool {
            if self.process_handle.is_null() {
                return true;
            }
            unsafe { WaitForSingleObject(self.process_handle, ms) == WAIT_OBJECT_0 }
        }
    }

    impl Drop for IsolatedChild {
        fn drop(&mut self) {
            if !self.process_handle.is_null() {
                unsafe {
                    let _ = CloseHandle(self.process_handle);
                }
                self.process_handle = std::ptr::null_mut();
            }
        }
    }

    /// Drift-resistant monotonic input frame pacer backed by `CREATE_WAITABLE_TIMER_HIGH_RESOLUTION`
    /// + spin-tail. Only runs on fresh frames (`OUT_STATUS_FRESH`) and is bypassed while DLSS-G FG is ON
    /// so `FgPresenter` stays phase-locked to real game `Present()` arrival without sleep quantization.
    struct FramePacer {
        deadline: Option<Instant>,
        fps: u32,
        timer: HiResTimer,
    }

    impl FramePacer {
        fn new() -> Self {
            Self {
                deadline: None,
                fps: 0,
                timer: HiResTimer::new(),
            }
        }

        fn reset(&mut self) {
            self.deadline = None;
            self.fps = 0;
        }

        fn wait(&mut self, fps: u32, frame_started: Instant) {
            if fps == 0 {
                self.reset();
                return;
            }
            let interval = Duration::from_secs_f64(1.0 / (fps as f64));
            let now = Instant::now();
            let dl = match self.deadline {
                Some(prev) if self.fps == fps => {
                    if now.saturating_duration_since(prev) > interval {
                        now
                    } else {
                        prev
                    }
                }
                _ => {
                    self.fps = fps;
                    frame_started + interval
                }
            };
            if dl > now {
                self.timer.sleep_until(dl);
            }
            self.deadline = Some(dl + interval);
        }
    }

    /// Waits for a host `SwapChain::Present()` signal (up to 1.2 ms on DDA or 3 ms on WGC) when a
    /// capture poll returned a non-fresh duplicate frame, keeping DDA phase-aligned with zero 16.7 ms stalls.
    fn wait_non_fresh_poll(seen_present_seq: u64, using_dda: bool, fg_active: bool) {
        let timeout = if fg_active {
            if using_dda {
                Duration::from_micros(900)
            } else {
                Duration::from_millis(3)
            }
        } else if using_dda {
            Duration::from_micros(1200)
        } else {
            Duration::from_millis(4)
        };
        wait_host_present_since(seen_present_seq, timeout);
    }

    struct GraySection {
        handle: HANDLE,
        name: String,
    }

    impl GraySection {
        fn create(seq: u64) -> Option<Self> {
            let name = format!("M0ModMenuNsGray_{}_{}", std::process::id(), seq);
            let mut c_name = name.as_bytes().to_vec();
            c_name.push(0);
            let h = unsafe {
                CreateFileMappingA(
                    INVALID_HANDLE_VALUE,
                    std::ptr::null(),
                    PAGE_READWRITE,
                    0,
                    GRAY_BYTES as u32,
                    c_name.as_ptr(),
                )
            };
            if h.is_null() {
                None
            } else {
                Some(Self { handle: h, name })
            }
        }
    }

    impl Drop for GraySection {
        fn drop(&mut self) {
            if !self.handle.is_null() {
                unsafe {
                    let _ = CloseHandle(self.handle);
                }
                self.handle = std::ptr::null_mut();
            }
        }
    }

    pub(super) enum WorkerReply {
        Ack(VideoAck24),
        Out(VideoResultHeader),
        Eof,
    }

    fn read_exact_or_eof(r: &mut impl Read, buf: &mut [u8]) -> bool {
        let mut off = 0;
        while off < buf.len() {
            match r.read(&mut buf[off..]) {
                Ok(0) => return false,
                Ok(n) => off += n,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(_) => return false,
            }
        }
        true
    }

    fn spawn_stdout_reader(mut stdout: impl Read + Send + 'static) -> Receiver<WorkerReply> {
        let (tx, rx) = mpsc::channel();
        let _ = std::thread::Builder::new()
            .name("larp-boost-dlss5-rx".into())
            .spawn(move || {
                let mut drain_buf = Vec::new();
                loop {
                    let mut m_bytes = [0u8; 4];
                    if !read_exact_or_eof(&mut stdout, &mut m_bytes) {
                        let _ = tx.send(WorkerReply::Eof);
                        break;
                    }
                    let magic = u32::from_le_bytes(m_bytes);
                    if magic == OUT_MAGIC {
                        let mut raw = [0u8; 28];
                        raw[..4].copy_from_slice(&m_bytes);
                        if !read_exact_or_eof(&mut stdout, &mut raw[4..]) {
                            let _ = tx.send(WorkerReply::Eof);
                            break;
                        }
                        let hdr: VideoResultHeader =
                            unsafe { std::ptr::read_unaligned(raw.as_ptr().cast()) };
                        let pay = hdr.bytes;
                        if pay > 0 && pay != OUT_BYTES_IN_SHM && pay <= 128 * 1024 * 1024 {
                            drain_buf.resize(pay as usize, 0);
                            if !read_exact_or_eof(&mut stdout, &mut drain_buf) {
                                let _ = tx.send(WorkerReply::Eof);
                                break;
                            }
                        }
                        if tx.send(WorkerReply::Out(hdr)).is_err() {
                            break;
                        }
                    } else if matches!(
                        magic,
                        CREATE_ACK_MAGIC
                            | RESIZE_ACK_MAGIC
                            | WINDOW_ACK_MAGIC
                            | MOTION_ACK_MAGIC
                            | WGC_ACK_MAGIC
                            | GRAY_ACK_MAGIC
                            | LENS_ACK_MAGIC
                            | SHM_ACK_MAGIC
                            | DDA_ACK_MAGIC
                            | OUTS_ACK_MAGIC
                            | PER_PASS_ACK_MAGIC
                    ) {
                        let mut raw = [0u8; 24];
                        raw[..4].copy_from_slice(&m_bytes);
                        if !read_exact_or_eof(&mut stdout, &mut raw[4..]) {
                            let _ = tx.send(WorkerReply::Eof);
                            break;
                        }
                        let ack: VideoAck24 =
                            unsafe { std::ptr::read_unaligned(raw.as_ptr().cast()) };
                        if tx.send(WorkerReply::Ack(ack)).is_err() {
                            break;
                        }
                    } else {
                        crate::config::append_boost_log(&format!(
                            "[DLSS5] Unknown worker wire magic 0x{magic:08X}; ending stream"
                        ));
                        let _ = tx.send(WorkerReply::Eof);
                        break;
                    }
                }
            });
        rx
    }

    fn parse_fg_displayed_line(line: &str) {
        // Contract from native/frame_generation.inl:
        // "[fg] displayed 128.4 FPS (real + generated, 3x); ..."
        let Some(pos) = line.find("[fg] displayed ") else {
            return;
        };
        let rest = &line[pos + "[fg] displayed ".len()..];
        if let Some(fps_str) = rest.split_whitespace().next()
            && let Ok(fps) = fps_str.parse::<f32>()
        {
            FG_FPS_X10.store((fps * 10.0).round().clamp(0.0, 9999.0) as u32, Ordering::Relaxed);
        }
        if let Some(m_pos) = rest.find("generated, ") {
            let after = &rest[m_pos + "generated, ".len()..];
            if let Some(x_pos) = after.find('x')
                && let Ok(m) = after[..x_pos].trim().parse::<u32>()
            {
                FG_LIVE_MULT.store(m.min(6), Ordering::Relaxed);
            }
        }
    }

    fn spawn_stderr_drain(stderr: impl Read + Send + 'static) {
        let _ = std::thread::Builder::new()
            .name("larp-boost-dlss5-err".into())
            .spawn(move || {
                let reader = BufReader::new(stderr);
                let mut last_fg_log = Instant::now()
                    .checked_sub(Duration::from_secs(30))
                    .unwrap_or_else(Instant::now);
                for line in reader.lines().map_while(Result::ok) {
                    if line.contains("[fg] displayed ") {
                        parse_fg_displayed_line(&line);
                        if last_fg_log.elapsed() >= Duration::from_secs(10) {
                            last_fg_log = Instant::now();
                            crate::config::append_boost_log(&format!("[DLSS5] {line}"));
                        }
                        continue;
                    }
                    if line.contains("[fg] disabled")
                        || line.contains("[fg] off")
                        || line.contains("[fg] unavailable")
                        || line.contains("[fg] failed")
                    {
                        FG_FPS_X10.store(0, Ordering::Relaxed);
                        FG_LIVE_MULT.store(0, Ordering::Relaxed);
                    }
                    if line.contains("[nvofa] unavailable:") {
                        NVOFA_ACTIVE.store(false, Ordering::Relaxed);
                    } else if line.contains("[nvofa]") && !line.contains("unavailable") {
                        NVOFA_ACTIVE.store(true, Ordering::Relaxed);
                    }
                    if line.contains("[hdr] capture=") {
                        HDR_LIVE.store(
                            line.contains("capture=HDR") || line.contains("scRGB"),
                            Ordering::Relaxed,
                        );
                    }
                    if line.contains("[main] NR cannot keep up") || line.contains("fg-starvation") {
                        if let Some(pct) = record_stderr_pressure_hit(Instant::now()) {
                            crate::config::append_boost_log(&format!(
                                "[DLSS5] Worker pressure detected — stepping game headroom cap down -{pct}% for 30s"
                            ));
                        }
                    }
                    if line.contains("[pure]")
                        || line.contains("[host]")
                        || line.contains("[ngx]")
                        || line.contains("[live]")
                        || line.contains("[main]")
                        || line.contains("[failure]")
                        || line.contains("[dda]")
                        || line.contains("[cap]")
                        || line.contains("[gpu]")
                        || line.contains("[wgc]")
                        || line.contains("[nvofa]")
                        || line.contains("[fg]")
                        || line.contains("[hdr]")
                        || line.contains("[present]")
                        || line.contains("[stab]")
                        || line.contains("[nr]")
                        || (line.contains("[video]") && !line.contains("delivered frame"))
                    {
                        crate::config::append_boost_log(&format!("[DLSS5] {line}"));
                    }
                }
            });
    }

    /// Opts the current thread (`m0-dlss5` supervisor) into `DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2`.
    ///
    /// Critical fix: `larp.exe` sets DPI awareness per-thread rather than process-wide, so background
    /// threads default to DPI-unaware and receive scaled logical coordinates from `GetMonitorInfoW` /
    /// `GetWindowRect` (e.g. `2560x1440` on a `3840x2160` @ 150% display), while `nvngx.dll` calls
    /// `SetProcessDPIAware()` and renders physical pixels — causing DLSS 5 to only cover the top-left
    /// corner on any monitor with Windows Display Scaling > 100%!
    pub(super) fn enable_thread_per_monitor_dpi_v2() -> bool {
        type SetThreadDpiAwarenessContextFn = unsafe extern "system" fn(isize) -> isize;
        const DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE: isize = -3;
        const DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2: isize = -4;

        unsafe {
            let user32 = GetModuleHandleA(b"user32.dll\0".as_ptr());
            if user32.is_null() {
                return false;
            }
            let proc = GetProcAddress(user32, b"SetThreadDpiAwarenessContext\0".as_ptr());
            let Some(f) = proc else {
                return false;
            };
            let set_ctx: SetThreadDpiAwarenessContextFn = std::mem::transmute(f);
            if set_ctx(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) != 0 {
                return true;
            }
            set_ctx(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE) != 0
        }
    }

    /// Queries the true hardware physical resolution, virtual-desktop origin, and refresh rate
    /// (`dmDisplayFrequency`) of `device_name` (or the primary display when `device_name` is null)
    /// via `EnumDisplaySettingsW(ENUM_CURRENT_SETTINGS)`.
    /// Always returns physical pixels regardless of Windows Display Scaling (125% / 150% / 175% / 200%).
    pub(super) fn query_physical_display_mode(
        device_name: *const u16,
    ) -> Option<((i32, i32), (u32, u32), u32)> {
        unsafe {
            let mut dm: DEVMODEW = std::mem::zeroed();
            dm.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
            if EnumDisplaySettingsW(device_name, ENUM_CURRENT_SETTINGS, &mut dm) == 0 {
                return None;
            }
            let w = dm.dmPelsWidth;
            let h = dm.dmPelsHeight;
            if w < 64 || h < 64 {
                return None;
            }
            let pos = dm.Anonymous1.Anonymous2.dmPosition;
            let hz = dm.dmDisplayFrequency;
            if hz >= 48 {
                LIVE_DISPLAY_HZ.store(hz, Ordering::Relaxed);
            }
            Some(((pos.x, pos.y), (w, h), hz))
        }
    }

    fn query_window_frame_rect(hwnd: HWND) -> Option<((i32, i32), (u32, u32))> {
        if hwnd.is_null() || unsafe { IsWindow(hwnd) } == 0 || unsafe { IsIconic(hwnd) } != 0 {
            return None;
        }
        let mut rc = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        let ok_dwm = unsafe {
            DwmGetWindowAttribute(
                hwnd,
                DWMWA_EXTENDED_FRAME_BOUNDS,
                (&mut rc as *mut RECT).cast(),
                std::mem::size_of::<RECT>() as u32,
            )
        } == 0;
        if !ok_dwm && unsafe { GetWindowRect(hwnd, &mut rc) } == 0 {
            return None;
        }
        let w = (rc.right - rc.left).max(0) as u32;
        let h = (rc.bottom - rc.top).max(0) as u32;
        if w >= 64 && h >= 64 {
            Some(((rc.left, rc.top), (w, h)))
        } else {
            None
        }
    }

    fn query_monitor_info(hwnd: HWND) -> ((i32, i32), Option<(u32, u32)>, Option<String>) {
        if hwnd.is_null() {
            return ((0, 0), None, None);
        }
        unsafe {
            let hmon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
            if hmon.is_null() {
                return ((0, 0), None, None);
            }
            let mut mi: MONITORINFOEXW = std::mem::zeroed();
            mi.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
            if GetMonitorInfoW(hmon, (&mut mi as *mut MONITORINFOEXW).cast()) == 0 {
                return ((0, 0), None, None);
            }
            let end = mi
                .szDevice
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(mi.szDevice.len());
            let name = String::from_utf16_lossy(&mi.szDevice[..end]);

            // Prefer EnumDisplaySettingsW(ENUM_CURRENT_SETTINGS) for true physical pixels & origin
            // (100% immune to DPI virtualization on 125% / 150% / 175% / 200% displays).
            if let Some((phys_origin, phys_size, _hz)) =
                query_physical_display_mode(mi.szDevice.as_ptr())
            {
                return (phys_origin, Some(phys_size), (!name.is_empty()).then_some(name));
            }

            let mw = (mi.monitorInfo.rcMonitor.right - mi.monitorInfo.rcMonitor.left).max(0) as u32;
            let mh = (mi.monitorInfo.rcMonitor.bottom - mi.monitorInfo.rcMonitor.top).max(0) as u32;
            let size = (mw >= 64 && mh >= 64).then_some((mw, mh));
            (
                (mi.monitorInfo.rcMonitor.left, mi.monitorInfo.rcMonitor.top),
                size,
                (!name.is_empty()).then_some(name),
            )
        }
    }

    /// Returns `(foreground_ok, is_minimized)` so transient focus handoffs to the game/worker
    /// or 1-frame NULL foreground transitions do not tear down `WNDO` + `DDA1`.
    fn is_larp_foreground_and_visible(hwnd: HWND, worker_pid: u32) -> (bool, bool) {
        if hwnd.is_null() {
            return (false, false);
        }
        unsafe {
            if IsWindow(hwnd) == 0 {
                return (false, false);
            }
            if IsIconic(hwnd) != 0 {
                return (false, true);
            }
            let fg = GetForegroundWindow();
            if fg.is_null() {
                return (IsWindowVisible(hwnd) != 0, false);
            }
            let self_pid = GetCurrentProcessId();
            let mut fg_pid = 0u32;
            GetWindowThreadProcessId(fg, &mut fg_pid);
            if fg_pid == self_pid || (worker_pid != 0 && fg_pid == worker_pid) {
                return (true, false);
            }
            let root = GetAncestor(fg, GA_ROOTOWNER);
            if !root.is_null() && root != fg {
                let mut root_pid = 0u32;
                GetWindowThreadProcessId(root, &mut root_pid);
                if root_pid == self_pid || (worker_pid != 0 && root_pid == worker_pid) {
                    return (true, false);
                }
            }
            (false, false)
        }
    }

    pub(super) struct WorkerSession {
        child: IsolatedChild,
        stdin: Option<File>,
        rx: Receiver<WorkerReply>,
        gray: Option<GraySection>,
        gray_seq: u64,
        pub full_w: u32,
        pub full_h: u32,
        pub work_w: u32,
        pub work_h: u32,
        pub overlay_origin: (i32, i32),
        pub overlay_open: bool,
        pub capture_active: bool,
        pub using_dda: bool,
        active_params: NeuralParams,
        pub effective_hdr: bool,
        init_priority_lowered: bool,
        frame_index: u32,
        pts: i64,
        zero_motion: Vec<u8>,
        pub fg_clamper: FgMultClamper,
        pub last_ui_rects_active: bool,
    }

    impl WorkerSession {
        pub fn spawn_headless(
            runtime_dir: &Path,
            params: &NeuralParams,
            init_w: u32,
            init_h: u32,
            effective_hdr: bool,
            mon_origin: (i32, i32),
            mon_name: Option<&str>,
            warmup: u32,
            seq: u64,
        ) -> Result<Self, String> {
            let _sf_guard = single_flight_lock().lock();
            ensure_previous_worker_dead("before spawn_headless");
            ENGINE_PHASE.store(EnginePhase::Starting as u32, Ordering::Release);

            let exe = runtime_dir.join("nvngx.dll");
            let force_residual_boost = params.stabilizer || params.nr_passes > 1;
            let (work_w, work_h) = compute_work_size_for_boost(
                init_w,
                init_h,
                params.work_scale_pct,
                force_residual_boost,
            );
            let nr_small = work_w < init_w || work_h < init_h;

            // Always start initialization with `NS_GPU_PRIORITY=above_normal` (class 3) +
            // `ABOVE_NORMAL_PRIORITY_CLASS` so loading the 165 MB `nvngx_dlssnr.dll` + feature 18
            // completes promptly even while `vodka.exe` pushes 8,000-11,800 draws/frame.
            // Steady-state NR-only (`fg < 2`) lowers cleanly back to normal after warmup settles.
            let mut env_overrides: Vec<(&str, Option<String>)> = vec![
                ("NS_GPU", Some("0".into())),
                ("NS_GPU_PRIORITY", Some("above_normal".into())),
                ("NS_MOTION_BACKEND", Some("nvofa".into())),
                ("NS_NR_SMALL", Some(if nr_small { "1" } else { "0" }.into())),
                ("NS_NR_RESIDUAL", Some("1".into())),
                ("NS_STAB", Some(if params.stabilizer { "1" } else { "0" }.into())),
                (
                    "NS_GPU_WAIT_CAPTURE",
                    Some(
                        if params.gpu_wait_capture
                            && params.capture_mode == Dlss5CaptureMode::DdaDisplay
                        {
                            "1"
                        } else {
                            "0"
                        }
                        .into(),
                    ),
                ),
                ("NS_HDR", Some(if effective_hdr { "1" } else { "0" }.into())),
                ("NS_ARCH_SPOOF", Some(if params.arch_spoof { "1" } else { "0" }.into())),
                ("NS_DRED", Some("0".into())),
                ("NS_SPOUT", Some("0".into())),
                ("NS_CLIENT_WATCHDOG_MS", Some("10000".into())),
                (
                    "NS_WINDOW_POS",
                    Some(format!("{},{}", mon_origin.0, mon_origin.1)),
                ),
            ];
            if params.stabilizer {
                let st = format!("{:.2}", (params.stab_strength_pct.min(100) as f32) / 100.0);
                env_overrides.push(("NS_STAB_STRENGTH", Some(st)));
            } else {
                env_overrides.push(("NS_STAB_STRENGTH", None));
            }
            if params.nr_interval > 1 {
                env_overrides.push(("NS_NR_INTERVAL", Some(params.nr_interval.to_string())));
            } else {
                env_overrides.push(("NS_NR_INTERVAL", None));
            }
            if params.transfer_strength_pct != 100 {
                let s = format!("{:.2}", (params.transfer_strength_pct.clamp(50, 150) as f32) / 100.0);
                env_overrides.push(("NS_NR_RESIDUAL_STRENGTH", Some(s)));
            } else {
                env_overrides.push(("NS_NR_RESIDUAL_STRENGTH", None));
            }
            if let Some(m) = mon_name {
                env_overrides.push(("NS_OUTPUT", Some(m.to_owned())));
            }
            if params.nr_preset != Dlss5NrPreset::Auto {
                env_overrides.push(("NS_NR_PRESET", Some(params.nr_preset.ini_val().to_owned())));
            } else {
                env_overrides.push(("NS_NR_PRESET", None));
            }
            if params.fg_mult >= 2 || crate::injector::is_bogdy_process() {
                env_overrides.push(("NS_GPU_QUEUE_PRIORITY", Some("high".into())));
            } else {
                env_overrides.push(("NS_GPU_QUEUE_PRIORITY", None));
            }
            if params.phase_profiler {
                env_overrides.push(("NS_PHASE", Some("1".into())));
            } else {
                env_overrides.push(("NS_PHASE", None));
            }
            clear_pressure_backoff();

            // Spawn at `HIGH_PRIORITY_CLASS` (priority 13) strictly for the brief `NVSDK_NGX_D3D12_Init`
            // + `CreateFeature(18)` -> `CACK` cold start so single-threaded WinVerifyTrust / NGX OTA
            // checks aren't starved past timeout by host games with 20+ AboveNormal/Highest threads
            // (especially `victory-amd.exe` with `BOGDY_THIN_BOOST=highest` & `BOGDY_DSTORAGE_PRIORITY=above`),
            // while remaining cleanly below `TimeCritical` (15) audio threads. Stepped down to
            // `ABOVE_NORMAL_PRIORITY_CLASS` immediately after `CACK` returns!
            let spawn_flags = CREATE_NO_WINDOW | HIGH_PRIORITY_CLASS;
            let (mut child, mut stdin, stdout, stderr) = IsolatedChild::spawn(
                &exe,
                "--live",
                runtime_dir,
                &env_overrides,
                spawn_flags,
                true,
            )
            .map_err(|e| format!("Failed to launch native DLSS 5 worker: {e}"))?;
            register_active_child(child.raw_handle(), child.pid());

            let rx = spawn_stdout_reader(stdout);
            spawn_stderr_drain(stderr);

            let terminate_failed_child = |c: &mut IsolatedChild, reason: &str| {
                ENGINE_PHASE.store(EnginePhase::Stopping as u32, Ordering::Release);
                reap_child_until_dead(c, reason, false);
            };

            let hdr = params.build_header(VIDEO_MAGIC_EXT, work_w, work_h, init_w, init_h, warmup);
            if let Err(e) = stdin
                .write_all(as_bytes(&hdr))
                .and_then(|_| stdin.flush())
            {
                drop(stdin);
                terminate_failed_child(&mut child, "D5V3 header send failed");
                return Err(format!("Failed sending D5V3 header: {e}"));
            }

            // Wait up to 120s for NGX init + CreateFeature(18) -> CACK (accommodates cold NGX OTA
            // `nvngx_update.exe` checks while still detecting unexpected worker exit via EOF immediately).
            let cack = match wait_ack(
                &rx,
                CREATE_ACK_MAGIC,
                Duration::from_secs(WORKER_COLD_START_ACK_TIMEOUT_SECS),
            ) {
                Ok(ack) => ack,
                Err(err) => {
                    drop(stdin);
                    terminate_failed_child(&mut child, "CACK ack timeout/EOF");
                    return Err(err);
                }
            };
            if cack.field1 == 0 {
                let code = cack.field2;
                let cat = cack.field3;
                drop(stdin);
                terminate_failed_child(&mut child, "CACK refused");
                return Err(format!(
                    "NGX DLSS 5 CreateFeature refused (0x{code:08X}, cat={cat})"
                ));
            }
            step_down_init_high_priority_to_above_normal(child.raw_handle(), child.pid());

            // `D5V3` cold-starts at 1 NR pass; record `nr_passes = 1` on `active_params` so if
            // the user requested `2x Cascade` (`params.nr_passes == 2`), `needs_rnsz()` emits an
            // immediate `RNSZ` packet with `2 << RESIZE_FLAG_NR_PASSES_SHIFT` right after startup.
            let mut active_params = params.clone();
            active_params.nr_passes = 1;

            let sess = Self {
                child,
                stdin: Some(stdin),
                rx,
                gray: None,
                gray_seq: seq,
                full_w: init_w,
                full_h: init_h,
                work_w,
                work_h,
                overlay_origin: mon_origin,
                overlay_open: false,
                capture_active: false,
                using_dda: false,
                active_params,
                effective_hdr,
                init_priority_lowered: false,
                frame_index: 0,
                pts: 0,
                zero_motion: vec![0u8; SMALL_MOTION_BYTES],
                fg_clamper: FgMultClamper::new(),
                last_ui_rects_active: false,
            };

            LIVE_FULL_W.store(sess.full_w, Ordering::Relaxed);
            LIVE_FULL_H.store(sess.full_h, Ordering::Relaxed);
            LIVE_WORK_W.store(sess.work_w, Ordering::Relaxed);
            LIVE_WORK_H.store(sess.work_h, Ordering::Relaxed);
            // Defer publishing `HDR_LIVE` until `attach_capture_and_overlay()` confirms DDA 10-bit
            // capture (WGC window capture always drops to 8-bit BGRA8 SDR).
            HDR_LIVE.store(false, Ordering::Relaxed);
            Ok(sess)
        }

        pub fn reassert_worker_power(&self) {
            disable_worker_power_throttling_handle(self.child.raw_handle());
        }

        /// Arms `GRAY` (320x180 luminance mapping -> enables Blackwell hardware NVOFA) and
        /// `MOTS` (16x9 tiny motion stub) in exact NeuralScreen order.
        pub fn arm_gray_and_motion(&mut self) -> Result<(), String> {
            if self.gray.is_none() {
                self.gray_seq = self.gray_seq.wrapping_add(1);
                self.gray = GraySection::create(self.gray_seq);
            }
            if let Some(ref gray) = self.gray {
                let mut name_buf = [0u8; 64];
                let bytes = gray.name.as_bytes();
                let copy_n = bytes.len().min(63);
                name_buf[..copy_n].copy_from_slice(&bytes[..copy_n]);
                let gcmd = VideoGrayCmd {
                    magic: GRAY_MAGIC,
                    width: GRAY_W,
                    height: GRAY_H,
                    flags: 0,
                    pts: self.pts,
                    name: name_buf,
                };
                self.write_all(as_bytes(&gcmd))?;
                let gak = wait_ack(&self.rx, GRAY_ACK_MAGIC, Duration::from_secs(10))?;
                if gak.field1 != 0 {
                    NVOFA_ACTIVE.store(true, Ordering::Relaxed);
                }
            }

            let mcmd = VideoAck24 {
                magic: MOTION_MAGIC,
                field1: SMALL_MOTION_W,
                field2: SMALL_MOTION_H,
                field3: 0,
                pts: self.pts,
            };
            self.write_all(as_bytes(&mcmd))?;
            let mack = wait_ack(&self.rx, MOTION_ACK_MAGIC, Duration::from_secs(10))?;
            if mack.field1 == 0 {
                return Err("Worker rejected MOTS (16x9)".into());
            }
            Ok(())
        }

        fn write_all(&mut self, bytes: &[u8]) -> Result<(), String> {
            let stdin = self
                .stdin
                .as_mut()
                .ok_or_else(|| "Worker stdin closed".to_owned())?;
            stdin
                .write_all(bytes)
                .and_then(|_| stdin.flush())
                .map_err(|e| format!("Worker pipe write failed: {e}"))
        }

        /// Opens channels in exact NeuralScreen order:
        /// `WNDO` (hidden from capture) -> `DDA1` (10-bit FP16, or `WGCW` if chosen/fallback)
        /// -> `GRAY` (NVOFA) -> `MOTS` (16x9).
        pub fn attach_capture_and_overlay(
            &mut self,
            hwnd: HWND,
            mode: Dlss5CaptureMode,
        ) -> Result<(), String> {
            self.set_overlay_open(true)?;

            let mut attached_dda = false;
            if mode == Dlss5CaptureMode::DdaDisplay {
                let dcmd = VideoAck24 {
                    magic: DDA_MAGIC,
                    field1: self.full_w,
                    field2: self.full_h,
                    field3: 0,
                    pts: self.pts,
                };
                self.write_all(as_bytes(&dcmd))?;
                let dack = wait_ack(&self.rx, DDA_ACK_MAGIC, Duration::from_secs(15))?;
                if dack.field1 != 0 {
                    attached_dda = true;
                    self.using_dda = true;
                    self.capture_active = true;
                } else {
                    crate::config::append_boost_log(
                        "[DLSS5] DDA1 unavailable on this display; falling back to Window WGCW",
                    );
                }
            }

            if !attached_dda {
                let wgc = VideoWgcCmd {
                    magic: WGC_MAGIC,
                    width: 0,
                    height: 0,
                    flags: 0,
                    pts: self.pts,
                    hwnd: hwnd as usize as u64,
                };
                self.write_all(as_bytes(&wgc))?;
                let wgak = wait_ack(&self.rx, WGC_ACK_MAGIC, Duration::from_secs(15))?;
                let aw = wgak.field2;
                let ah = wgak.field3;
                if wgak.field1 == 0 || aw < 64 || ah < 64 {
                    return Err(format!("WGCW capture failed for game window ({aw}x{ah})"));
                }
                self.using_dda = false;
                self.capture_active = true;
                if aw != self.full_w || ah != self.full_h {
                    let _ = self.set_overlay_open(false);
                    self.reconfigure_rnsz(&self.active_params.clone(), aw, ah, 10)?;
                    self.set_overlay_open(true)?;
                }
            }

            if !self.using_dda && self.effective_hdr {
                self.effective_hdr = false;
                crate::config::append_boost_log(
                    "[DLSS5] WGC capture uses 8-bit SDR (BGRA8); cleared HDR_LIVE (switch to DDA Display for 10-bit HDR).",
                );
            }
            HDR_LIVE.store(
                effective_hdr_for_capture(self.effective_hdr, self.using_dda),
                Ordering::Relaxed,
            );
            self.arm_gray_and_motion()?;
            Ok(())
        }

        /// Cleanly suspends BOTH presentation (`WNDO`) and capture (`DDA1` / `WGCW`) when
        /// Alt-Tabbed so the worker stays warm (zero NGX reload!) at 0% GPU & 0% DWM overhead.
        pub fn suspend_for_idle(&mut self) {
            if self.overlay_open {
                let _ = self.set_overlay_open(false);
            }
            if self.capture_active {
                if self.using_dda {
                    let dcmd = VideoAck24 {
                        magic: DDA_MAGIC,
                        field1: 0,
                        field2: 0,
                        field3: 0,
                        pts: self.pts,
                    };
                    if self.write_all(as_bytes(&dcmd)).is_ok() {
                        let _ = wait_ack(&self.rx, DDA_ACK_MAGIC, Duration::from_secs(5));
                    }
                } else {
                    let wgc = VideoWgcCmd {
                        magic: WGC_MAGIC,
                        width: 0,
                        height: 0,
                        flags: 0,
                        pts: self.pts,
                        hwnd: 0,
                    };
                    if self.write_all(as_bytes(&wgc)).is_ok() {
                        let _ = wait_ack(&self.rx, WGC_ACK_MAGIC, Duration::from_secs(5));
                    }
                }
                self.capture_active = false;
            }
        }

        pub fn apply_ui_rects(&mut self, active: bool) -> Result<(), String> {
            let cmd = build_gta6_ui_rects_cmd(active, self.pts);
            self.write_all(as_bytes(&cmd))?;
            self.last_ui_rects_active = active;
            Ok(())
        }

        pub fn apply_lens(&mut self, params: &NeuralParams) -> Result<(), String> {
            let cmd = params.build_lens_cmd(self.pts);
            self.write_all(as_bytes(&cmd))?;
            let lak = wait_ack(&self.rx, LENS_ACK_MAGIC, Duration::from_secs(5))?;
            self.active_params.lens_exposure_pct = params.lens_exposure_pct;
            self.active_params.lens_contrast_pct = params.lens_contrast_pct;
            self.active_params.lens_saturation_pct = params.lens_saturation_pct;
            self.active_params.lens_warmth_pct = params.lens_warmth_pct;
            self.active_params.lens_tint_pct = params.lens_tint_pct;
            if lak.field1 == 0 {
                crate::config::append_boost_log(
                    "[DLSS5] Worker LENS command returned 0 (using pass-through)",
                );
            }
            Ok(())
        }

        pub fn reconfigure_rnsz(
            &mut self,
            params: &NeuralParams,
            full_w: u32,
            full_h: u32,
            warmup: u32,
        ) -> Result<(), String> {
            let (full_w, full_h) = validate_rnsz_full_size(full_w, full_h)?;
            let force_residual_boost = params.stabilizer || params.nr_passes > 1;
            let (work_w, work_h) = compute_work_size_for_boost(
                full_w,
                full_h,
                params.work_scale_pct,
                force_residual_boost,
            );
            let cmd = params.build_header(RESIZE_MAGIC, work_w, work_h, full_w, full_h, warmup);
            self.write_all(as_bytes(&cmd))?;
            let rack = wait_ack(&self.rx, RESIZE_ACK_MAGIC, Duration::from_secs(20))?;
            if rack.field1 == 0 {
                let code = rack.field2;
                return Err(format!("RNSZ refused (0x{code:08X})"));
            }
            self.full_w = full_w;
            self.full_h = full_h;
            self.work_w = work_w;
            self.work_h = work_h;
            self.active_params = params.clone();
            LIVE_FULL_W.store(full_w, Ordering::Relaxed);
            LIVE_FULL_H.store(full_h, Ordering::Relaxed);
            LIVE_WORK_W.store(work_w, Ordering::Relaxed);
            LIVE_WORK_H.store(work_h, Ordering::Relaxed);
            // Match NeuralScreen pipeline.py: re-sync MOTS + GRAY after every RNSZ!
            if self.capture_active {
                let _ = self.arm_gray_and_motion();
            }
            Ok(())
        }

        pub fn set_overlay_open(&mut self, open: bool) -> Result<(), String> {
            if self.overlay_open == open {
                return Ok(());
            }
            let cmd = if open {
                VideoAck24 {
                    magic: WINDOW_MAGIC,
                    field1: self.full_w,
                    field2: self.full_h,
                    field3: 0,
                    pts: self.pts,
                }
            } else {
                VideoAck24 {
                    magic: WINDOW_MAGIC,
                    field1: 0,
                    field2: 0,
                    field3: WINDOW_FLAG_DISABLE,
                    pts: self.pts,
                }
            };
            self.write_all(as_bytes(&cmd))?;
            let wack = wait_ack(&self.rx, WINDOW_ACK_MAGIC, Duration::from_secs(12))?;
            if open && wack.field1 == 0 {
                return Err("WNDO overlay creation refused".into());
            }
            self.overlay_open = open;
            Ok(())
        }

        pub fn step_frame(
            &mut self,
            params: &NeuralParams,
            reset: bool,
        ) -> Result<(VideoResultHeader, u32), String> {
            // Hard live interlock: if Larp native F10 Frame Gen is ON, force DLSS 5 FG OFF (0)
            // instantaneously while keeping DLSS 5 Neural Rendering active with zero conflict!
            let eff_fg_base = effective_dlss5_fg_mult(
                params.fg_mult,
                crate::injector::active_framegen_multiplier(),
            );
            let hz = LIVE_DISPLAY_HZ.load(Ordering::Relaxed);
            let eff_fg = self
                .fg_clamper
                .resolve(eff_fg_base, hz, Instant::now());
            let flags = build_frame_flags(
                false,
                params.split_pct,
                eff_fg,
                params.fg_lite,
                true,
            );
            let idx = self.frame_index;
            self.frame_index = self.frame_index.wrapping_add(1);
            self.pts = self.pts.wrapping_add(1);

            let fh = VideoFrameHeader {
                magic: FRAME_MAGIC,
                index: idx,
                reset: u32::from(reset),
                reserved: flags,
                pts: self.pts,
            };
            {
                let stdin = self
                    .stdin
                    .as_mut()
                    .ok_or_else(|| "Worker stdin closed".to_owned())?;
                stdin
                    .write_all(as_bytes(&fh))
                    .and_then(|_| stdin.write_all(&self.zero_motion))
                    .and_then(|_| stdin.flush())
                    .map_err(|e| format!("FRM1 send failed: {e}"))?;
            }

            let timeout_secs = if idx == 0 { 60 } else { 15 };
            let deadline = Instant::now() + Duration::from_secs(timeout_secs);
            loop {
                let rem = deadline.saturating_duration_since(Instant::now());
                if rem.is_zero() {
                    return Err(format!("Worker OUT1 timed out ({timeout_secs}s)"));
                }
                match self.rx.recv_timeout(rem) {
                    Ok(WorkerReply::Out(out)) => {
                        if eff_fg < 2 {
                            FG_FPS_X10.store(0, Ordering::Relaxed);
                            FG_LIVE_MULT.store(0, Ordering::Relaxed);
                        }
                        return Ok((out, eff_fg));
                    }
                    Ok(WorkerReply::Ack(_)) => continue,
                    Ok(WorkerReply::Eof) => return Err("Worker exited unexpectedly".into()),
                    Err(_) => return Err("Worker OUT1 timed out".into()),
                }
            }
        }

        pub fn close_gracefully(mut self) {
            let _sf_guard = single_flight_lock().lock();
            ENGINE_PHASE.store(EnginePhase::Stopping as u32, Ordering::Release);
            set_status_text("Stopping DLSS 5 worker...");
            // Disarm live DLSS-G Frame Generation cleanly BEFORE shutting down WNDO so
            // nvngx_dlssg.dll releases its FG swapchain presenter cleanly on RTX 50/40/30.
            if self.capture_active
                && self.overlay_open
                && (FG_LIVE_MULT.load(Ordering::Relaxed) >= 2 || self.active_params.fg_mult >= 2)
            {
                let flags = build_frame_flags(true, 0, 0, false, false);
                let idx = self.frame_index;
                self.frame_index = self.frame_index.wrapping_add(1);
                self.pts = self.pts.wrapping_add(1);
                let fh = VideoFrameHeader {
                    magic: FRAME_MAGIC,
                    index: idx,
                    reset: 0,
                    reserved: flags,
                    pts: self.pts,
                };
                if let Some(stdin) = self.stdin.as_mut() {
                    let _ = stdin.write_all(as_bytes(&fh));
                    let _ = stdin.write_all(&self.zero_motion);
                    let _ = stdin.flush();
                }
                let deadline = Instant::now() + Duration::from_millis(250);
                while let Some(rem) = deadline.checked_duration_since(Instant::now()) {
                    if rem.is_zero() {
                        break;
                    }
                    match self.rx.recv_timeout(rem) {
                        Ok(WorkerReply::Out(_)) | Ok(WorkerReply::Eof) => break,
                        Ok(WorkerReply::Ack(_)) => continue,
                        Err(_) => break,
                    }
                }
                FG_FPS_X10.store(0, Ordering::Relaxed);
                FG_LIVE_MULT.store(0, Ordering::Relaxed);
            }
            self.suspend_for_idle();
            drop(self.stdin.take());
            reap_child_until_dead(&mut self.child, "close_gracefully", true);
        }
    }

    impl Drop for WorkerSession {
        fn drop(&mut self) {
            drop(self.stdin.take());
            reap_child_until_dead(&mut self.child, "session_drop", false);
        }
    }

    fn wait_ack(
        rx: &Receiver<WorkerReply>,
        expected_magic: u32,
        timeout: Duration,
    ) -> Result<VideoAck24, String> {
        let deadline = Instant::now() + timeout;
        loop {
            let rem = deadline.saturating_duration_since(Instant::now());
            if rem.is_zero() {
                return Err(format!("Timed out waiting for ack 0x{expected_magic:08X}"));
            }
            match rx.recv_timeout(rem) {
                Ok(WorkerReply::Ack(ack)) if { ack.magic } == expected_magic => return Ok(ack),
                Ok(WorkerReply::Ack(_)) | Ok(WorkerReply::Out(_)) => continue,
                Ok(WorkerReply::Eof) => {
                    return Err(format!("Worker closed before ack 0x{expected_magic:08X}"));
                }
                Err(_) => return Err(format!("Timed out waiting for ack 0x{expected_magic:08X}")),
            }
        }
    }

    fn desired_snapshot() -> NeuralParams {
        ctl()
            .0
            .lock()
            .map(|g| g.desired.clone())
            .unwrap_or_else(|_| NeuralParams::from_config(&BoostConfig::default()))
    }

    fn resolve_effective_hdr(mode: Dlss5HdrMode) -> bool {
        match mode {
            Dlss5HdrMode::Auto => SWAPCHAIN_IS_HDR.load(Ordering::Acquire),
            Dlss5HdrMode::ForceHdr10 => true,
            Dlss5HdrMode::ForceSdr => false,
        }
    }

    fn clear_live_metrics(phase: EnginePhase) {
        ENGINE_PHASE.store(phase as u32, Ordering::Release);
        NR_FPS_X10.store(0, Ordering::Relaxed);
        FG_FPS_X10.store(0, Ordering::Relaxed);
        FG_LIVE_MULT.store(0, Ordering::Relaxed);
        LOW_BASE_FPS_FOR_FG.store(false, Ordering::Release);
        RUNTIME_ACTIVE_FOR_CLARITY.store(false, Ordering::Release);
    }

    pub(super) fn supervisor_loop() {
        let dpi_ok = enable_thread_per_monitor_dpi_v2();
        crate::config::append_boost_log(&format!(
            "[DLSS5] Supervisor thread Per-Monitor DPI v2: {}",
            if dpi_ok { "ACTIVE" } else { "fallback (EnumDisplaySettingsW physical pixels)" }
        ));
        let mut seq = 1u64;
        let mut backoff_until: Option<Instant> = None;
        let mut dda_fallback_to_wgc = false;
        let mut wgc_fallback_to_dda = false;
        let mut verified_runtime_key: Option<(PathBuf, u64, u64)> = None;
        let mut opti_last_sig = None;
        let mut opti_last_write: Option<Instant> = None;

        while !STOP_REQUESTED.load(Ordering::Acquire) {
            let desired = desired_snapshot();
            // Backend A (`OptiScaler-NR v0.8.93+`): auto-suspend standalone `nvngx.dll --live`
            // so the user never pays double D3D12/VRAM cost, and live-sync `[DlssNr]` into
            // `OptiScaler.ini` (OptiScaler polls file mtime every 200 ms with zero restart!).
            if !GPU_NON_NVIDIA.load(Ordering::Acquire)
                && let Some(opti_ini) = crate::injector::active_optiscaler_live_nr_ini()
            {
                let cur_sig = (
                    (
                        desired.enabled,
                        desired.style,
                        desired.intensity_pct,
                        desired.local_tone_pct,
                        desired.local_structure_pct,
                        desired.skin_structure_pct,
                    ),
                    (
                        desired.nr_passes,
                        desired.work_scale_pct,
                        desired.transfer_strength_pct,
                        desired.colour_strength_pct,
                        desired.skin_protection,
                        desired.presr_spatial_comp,
                        desired.nr_preset,
                    ),
                );
                let first_sync = opti_last_sig.is_none();
                if opti_last_sig != Some(cur_sig) {
                    let wait_ms = opti_last_write
                        .map(|t| 220u64.saturating_sub(t.elapsed().as_millis() as u64))
                        .unwrap_or(0);
                    if wait_ms > 0 {
                        std::thread::sleep(Duration::from_millis(wait_ms));
                    }
                    match crate::injector::sync_optiscaler_live_nr_ini_at(
                        &opti_ini,
                        desired.enabled,
                        desired.style,
                        desired.intensity_pct,
                        desired.local_tone_pct,
                        desired.local_structure_pct,
                        desired.skin_structure_pct,
                        desired.nr_passes,
                        desired.work_scale_pct,
                        desired.transfer_strength_pct,
                        desired.colour_strength_pct,
                        desired.skin_protection,
                        desired.presr_spatial_comp,
                        desired.nr_preset,
                        first_sync,
                    ) {
                        Ok(changed) => {
                            opti_last_sig = Some(cur_sig);
                            if changed {
                                opti_last_write = Some(Instant::now());
                            }
                            if first_sync {
                                crate::config::append_boost_log(&format!(
                                    "[DLSS5] OptiScaler-NR v0.8.93 PreSR Live Bridge ACTIVE ({}) — standalone worker suspended (zero double VRAM!)",
                                    opti_ini.display()
                                ));
                            }
                        }
                        Err(e) => {
                            crate::config::append_boost_log(&format!(
                                "[DLSS5] OptiScaler live INI sync warning: {e}"
                            ));
                        }
                    }
                }
                DLSS5_AUTO_GAME_CAP.store(0, Ordering::Release);
                clear_live_metrics(if desired.enabled {
                    EnginePhase::Active
                } else {
                    EnginePhase::Off
                });
                RUNTIME_ACTIVE_FOR_CLARITY.store(
                    desired.enabled && desired.pause_clarity,
                    Ordering::Release,
                );
                set_status_text(if desired.enabled {
                    format!(
                        "OptiScaler PreSR Live ({}x Pass @ {}%, {:.2}x Strength)",
                        desired.nr_passes,
                        desired.work_scale_pct,
                        (desired.transfer_strength_pct as f32) / 100.0
                    )
                } else {
                    "OptiScaler PreSR Live Ready (Off)".into()
                });
                let (lock, cv) = ctl();
                if let Ok(g) = lock.lock() {
                    let _ = cv.wait_timeout(g, Duration::from_millis(250));
                }
                continue;
            }

            if !desired.enabled {
                dda_fallback_to_wgc = false;
                wgc_fallback_to_dda = false;
                clear_live_metrics(EnginePhase::Off);
                set_status_text("Off — toggle ON in DLSS 5 Neural Engine");
                let (lock, cv) = ctl();
                if let Ok(g) = lock.lock() {
                    let _ = cv.wait_timeout(g, Duration::from_millis(250));
                }
                continue;
            }

            if let Some(until) = backoff_until
                && Instant::now() < until
            {
                std::thread::sleep(Duration::from_millis(100));
                continue;
            }
            backoff_until = None;

            if GPU_NON_NVIDIA.load(Ordering::Acquire) {
                clear_live_metrics(EnginePhase::Unavailable);
                set_status_text(
                    "NVIDIA NGX worker is NVIDIA-only — on AMD use AMDLSS5 / NeuralHub + FSR 4.1.2",
                );
                std::thread::sleep(Duration::from_millis(1000));
                continue;
            }

            let Some(runtime_dir) = resolve_runtime_dir() else {
                clear_live_metrics(EnginePhase::Unavailable);
                set_status_text("External NeuralScreen files not found");
                std::thread::sleep(Duration::from_millis(1000));
                continue;
            };

            let hwnd_raw = TARGET_HWND.load(Ordering::Acquire);
            if hwnd_raw == 0 {
                clear_live_metrics(EnginePhase::WaitingWindow);
                set_status_text("Waiting for Larp D3D12 window...");
                std::thread::sleep(Duration::from_millis(200));
                continue;
            }
            let hwnd = hwnd_raw as HWND;
            let (mon_origin, mon_size, mon_name) = query_monitor_info(hwnd);
            let win_rect = query_window_frame_rect(hwnd);
            let win_origin = win_rect.map(|(o, _)| o);
            let win_size = win_rect.map(|(_, s)| s);
            let is_vodka = crate::injector::is_vodka_process() || crate::injector::is_bogdy_process();
            let effective_mode = if wgc_fallback_to_dda {
                Dlss5CaptureMode::DdaDisplay
            } else if dda_fallback_to_wgc {
                Dlss5CaptureMode::WgcWindow
            } else {
                desired.capture_mode
            };
            if is_vodka && effective_mode == Dlss5CaptureMode::WgcWindow {
                crate::config::append_boost_log(
                    "[DLSS5] Note: WGC capture on VODKA/Bogdy shares DWM with Streamline — DDA 10-bit is recommended for maximum stability",
                );
            }
            let (origin, init_size) = match effective_mode {
                Dlss5CaptureMode::DdaDisplay => (mon_origin, mon_size.or(win_size)),
                Dlss5CaptureMode::WgcWindow => {
                    (win_origin.unwrap_or(mon_origin), win_size.or(mon_size))
                }
            };
            let Some((init_w, init_h)) = init_size else {
                clear_live_metrics(EnginePhase::WaitingWindow);
                set_status_text("Waiting for visible Larp window...");
                std::thread::sleep(Duration::from_millis(250));
                continue;
            };

            ENGINE_PHASE.store(EnginePhase::Starting as u32, Ordering::Release);
            set_status_text(format!(
                "Initializing DLSS 5 ({}x{} @ {}%, {})...",
                init_w,
                init_h,
                desired.work_scale_pct,
                effective_mode.ini_val().to_ascii_uppercase()
            ));
            let requested_hdr = resolve_effective_hdr(desired.hdr_mode);
            let effective_hdr = effective_hdr_for_capture(
                requested_hdr,
                effective_mode == Dlss5CaptureMode::DdaDisplay,
            );
            if requested_hdr && !effective_hdr {
                crate::config::append_boost_log(
                    "[DLSS5] WGC window capture only supports 8-bit SDR (BGRA8); forcing HDR off (switch to DDA Display for 10-bit FP16 HDR).",
                );
            }
            let eff_startup_fg = effective_dlss5_fg_mult(
                desired.fg_mult,
                crate::injector::active_framegen_multiplier(),
            );
            crate::config::append_boost_log(&format!(
                "[DLSS5] Starting built-in headless engine from {} ({}x{} @ {},{}, cap={}, cap_fps={}, scale={}%, hdr={}, spoof={}, interval={}x, fg={}x{}, lite={})",
                runtime_dir.display(),
                init_w,
                init_h,
                origin.0,
                origin.1,
                effective_mode.ini_val(),
                desired.input_cap,
                desired.work_scale_pct,
                effective_hdr,
                desired.arch_spoof,
                desired.nr_interval,
                eff_startup_fg,
                if desired.fg_mult >= 2 && eff_startup_fg == 0 {
                    " [LOCKED by Larp F10 FG]"
                } else {
                    ""
                },
                desired.fg_lite
            ));

            // Verify runtime SHA-256 provenance once per unique runtime folder on this background thread
            // (zero overhead on the DX12 Present thread and zero re-hashing on worker restarts).
            let rt_key = (
                runtime_dir.clone(),
                std::fs::metadata(runtime_dir.join("nvngx.dll"))
                    .map(|m| m.len())
                    .unwrap_or(0),
                std::fs::metadata(runtime_dir.join("nvngx_dlssnr.dll"))
                    .map(|m| m.len())
                    .unwrap_or(0),
            );
            if verified_runtime_key.as_ref() != Some(&rt_key) {
                match verify_runtime_dir_hashes(&runtime_dir) {
                    Ok(rep) => {
                        let summary = rep
                            .files
                            .iter()
                            .map(|f| {
                                let short = &f.sha256[..12.min(f.sha256.len())];
                                format!(
                                    "{}={}({})",
                                    f.name,
                                    short,
                                    if f.matches_pinned { "pinned" } else { "custom" }
                                )
                            })
                            .collect::<Vec<_>>()
                            .join(", ");
                        if rep.all_match_pinned {
                            crate::config::append_boost_log(&format!(
                                "[DLSS5] Runtime SHA-256 VERIFIED against official perseval-BLR/NeuralScreen {}: {} (host src: {})",
                                NEURALSCREEN_RELEASE_VERSION, summary, NEURALSCREEN_HOST_SOURCE_URL
                            ));
                        } else {
                            crate::config::append_boost_log(&format!(
                                "[DLSS5] Runtime SHA-256 NOTE: custom/unpinned user-imported build detected (expected NeuralScreen {}): {}",
                                NEURALSCREEN_RELEASE_VERSION, summary
                            ));
                        }
                    }
                    Err(e) => {
                        crate::config::append_boost_log(&format!(
                            "[DLSS5] Runtime SHA-256 verification warning: {e}"
                        ));
                    }
                }
                verified_runtime_key = Some(rt_key);
            }

            if USER_FPS_CAP.load(Ordering::Relaxed) == 0 {
                DLSS5_AUTO_GAME_CAP.store(30, Ordering::Release);
            }
            seq = seq.wrapping_add(1);
            let mut sess = match WorkerSession::spawn_headless(
                &runtime_dir,
                &desired,
                init_w,
                init_h,
                effective_hdr,
                origin,
                mon_name.as_deref(),
                30,
                seq,
            ) {
                Ok(s) => s,
                Err(err) => {
                    DLSS5_AUTO_GAME_CAP.store(0, Ordering::Release);
                    crate::config::append_boost_log(&format!("[DLSS5] Start error: {err}"));
                    clear_live_metrics(EnginePhase::Error);
                    set_status_text(err);
                    backoff_until = Some(Instant::now() + Duration::from_secs(6));
                    continue;
                }
            };

            // Configure 2x/3x Cascade immediately after D5V3 -> CACK (before WNDO opens) so the
            // user never hits a multi-second RNSZ hitch right as the overlay appears!
            if desired.nr_passes > 1
                && let Err(err) = sess.reconfigure_rnsz(&desired, init_w, init_h, 10)
            {
                DLSS5_AUTO_GAME_CAP.store(0, Ordering::Release);
                crate::config::append_boost_log(&format!(
                    "[DLSS5] Initial {}x cascade RNSZ error: {err}",
                    desired.nr_passes
                ));
                sess.close_gracefully();
                clear_live_metrics(EnginePhase::Error);
                set_status_text(err);
                backoff_until = Some(Instant::now() + Duration::from_secs(4));
                continue;
            }
            if desired.has_non_neutral_lens() {
                let _ = sess.apply_lens(&desired);
            }
            if desired.fg_ui_protect && desired.fg_mult >= 2 {
                let _ = sess.apply_ui_rects(true);
            }

            let (init_fg_ok, init_minimized) =
                is_larp_foreground_and_visible(hwnd, sess.child.pid());
            if init_fg_ok && !init_minimized {
                if let Err(err) = sess.attach_capture_and_overlay(hwnd, effective_mode) {
                    DLSS5_AUTO_GAME_CAP.store(0, Ordering::Release);
                    crate::config::append_boost_log(&format!("[DLSS5] Attach error: {err}"));
                    if is_vodka && effective_mode == Dlss5CaptureMode::WgcWindow {
                        wgc_fallback_to_dda = true;
                    }
                    sess.close_gracefully();
                    clear_live_metrics(EnginePhase::Error);
                    set_status_text(err);
                    backoff_until = Some(Instant::now() + Duration::from_secs(5));
                    continue;
                }
                if desired.capture_mode == Dlss5CaptureMode::DdaDisplay && !sess.using_dda {
                    dda_fallback_to_wgc = true;
                }
                let cap_tag = if sess.using_dda { "DDA 10-bit" } else { "WGC" };
                ENGINE_PHASE.store(EnginePhase::Active as u32, Ordering::Release);
                RUNTIME_ACTIVE_FOR_CLARITY.store(desired.pause_clarity, Ordering::Release);
                set_status_text(format!(
                    "Active {}x{} -> work {}x{} ({} + NVOFA)",
                    sess.full_w, sess.full_h, sess.work_w, sess.work_h, cap_tag
                ));
            } else {
                crate::config::append_boost_log(
                    "[DLSS5] Worker initialized; waiting for focused Americas window before opening overlay/capture",
                );
                ENGINE_PHASE.store(EnginePhase::PausedAltTab as u32, Ordering::Release);
                RUNTIME_ACTIVE_FOR_CLARITY.store(false, Ordering::Release);
                set_status_text("Waiting for Americas window focus...");
            }

            let sess_started_at = Instant::now();
            let mut last_overlay_opened_at = Instant::now();

            let mut pacer = FramePacer::new();
            let _mm_timer_guard = MmTimer1msGuard::acquire();
            let mut fps_win_start = Instant::now();
            let mut fps_win_frames = 0u32;
            let mut host_win_present_seq = current_host_present_seq();
            let mut out_ms_sum: f32 = 0.0;
            let mut out_ms_count: u32 = 0;
            let mut headroom_gov = AdaptiveHeadroomGovernor::default();
            let mut unfocused_since: Option<Instant> = None;
            let mut pending_resize: Option<((i32, i32), (u32, u32), Instant)> = None;
            let mut last_size_poll = Instant::now();
            let mut last_power_reassert = Instant::now();
            let mut rnsz_debouncer = RnszDebouncer::new();
            let mut fg_debouncer = SettleDebouncer::with_delay_ms(LIVE_FG_DEBOUNCE_MS);
            let mut lens_debouncer = SettleDebouncer::with_delay_ms(LENS_DEBOUNCE_MS);
            let mut restart_gate = RestartGate::new();
            let mut committed_fg_mult = sess.active_params.fg_mult;
            let mut committed_fg_lite = sess.active_params.fg_lite;
            let mut committed_split_pct = sess.active_params.split_pct;
            let mut rnsz_invalid_logged = false;
            let mut force_reset = true;

            // Hot loop: runs completely off Present thread with drift-resistant pacing!
            loop {
                if STOP_REQUESTED.load(Ordering::Acquire) {
                    PENDING_RESTART_WAITING.store(false, Ordering::Release);
                    DLSS5_AUTO_GAME_CAP.store(0, Ordering::Release);
                    sess.close_gracefully();
                    clear_live_metrics(EnginePhase::Off);
                    return;
                }

                let cur = desired_snapshot();
                if !cur.enabled {
                    PENDING_RESTART_WAITING.store(false, Ordering::Release);
                    DLSS5_AUTO_GAME_CAP.store(0, Ordering::Release);
                    sess.close_gracefully();
                    clear_live_metrics(EnginePhase::Off);
                    set_status_text("Off");
                    break;
                }

                RUNTIME_ACTIVE_FOR_CLARITY.store(cur.pause_clarity, Ordering::Release);
                let cur_gen = ctl().0.lock().map(|g| g.generation).unwrap_or(0);
                let now_loop = Instant::now();

                // Non-blocking restart gate: keeps rendering smoothly during debounce AND holds
                // cold-restart toggles (interval/hdr/cap) behind Apply/menu-close while browsing UI.
                let want_hdr =
                    effective_hdr_for_capture(resolve_effective_hdr(cur.hdr_mode), sess.using_dda);
                let restart_decision = restart_gate.evaluate(
                    cur.needs_worker_restart(&sess.active_params, want_hdr != sess.effective_hdr),
                    MENU_DLSS5_BROWSE_OPEN.load(Ordering::Acquire),
                    FORCE_COMMIT_RESTART_SEQ.load(Ordering::Acquire),
                    cur_gen,
                    now_loop,
                );
                match restart_decision {
                    RestartDecision::HeldWaitingApply => {
                        PENDING_RESTART_WAITING.store(true, Ordering::Release);
                    }
                    RestartDecision::WaitSettle | RestartDecision::None => {
                        PENDING_RESTART_WAITING.store(false, Ordering::Release);
                    }
                    RestartDecision::ExecuteNow => {
                        PENDING_RESTART_WAITING.store(false, Ordering::Release);
                        if cur.capture_mode != sess.active_params.capture_mode {
                            dda_fallback_to_wgc = false;
                            wgc_fallback_to_dda = false;
                        }
                        ENGINE_PHASE.store(EnginePhase::Stopping as u32, Ordering::Release);
                        set_status_text("Applying Capture / HDR / Stabilizer / Interval change...");
                        FG_FPS_X10.store(0, Ordering::Relaxed);
                        FG_LIVE_MULT.store(0, Ordering::Relaxed);
                        sess.close_gracefully();
                        // Short settle after confirmed WAIT_OBJECT_0 so driver releases NGX mappings.
                        std::thread::sleep(Duration::from_millis(150));
                        break;
                    }
                }

                // Debounced live Frame-Gen / Lite / Split changes (500ms) so cycling 2x..6x never
                // triggers intermediate ~1.1s compositor FG teardowns.
                let live_fg_dirty = cur.fg_mult != committed_fg_mult
                    || cur.fg_lite != committed_fg_lite
                    || cur.split_pct != committed_split_pct;
                if fg_debouncer.should_apply(live_fg_dirty, cur_gen, now_loop) {
                    let prev_fg_mult = committed_fg_mult;
                    committed_fg_mult = cur.fg_mult;
                    committed_fg_lite = cur.fg_lite;
                    committed_split_pct = cur.split_pct;
                    sess.active_params.fg_mult = cur.fg_mult;
                    sess.active_params.fg_lite = cur.fg_lite;
                    sess.active_params.split_pct = cur.split_pct;
                    if prev_fg_mult < 2 && committed_fg_mult >= 2 {
                        sess.init_priority_lowered = false;
                        raise_child_priority_to_above_normal(
                            sess.child.raw_handle(),
                            sess.child.pid(),
                        );
                    } else if prev_fg_mult >= 2
                        && committed_fg_mult < 2
                        && sess.capture_active
                        && sess.frame_index >= 16
                    {
                        sess.init_priority_lowered = true;
                        lower_child_priority_to_normal(
                            sess.child.raw_handle(),
                            sess.child.pid(),
                        );
                    }
                }

                let lens_dirty = cur.lens_tuple() != sess.active_params.lens_tuple();
                if lens_debouncer.should_apply(lens_dirty, cur_gen, now_loop)
                    && let Err(err) = sess.apply_lens(&cur)
                {
                    crate::config::append_boost_log(&format!("[DLSS5] LENS error: {err}"));
                }
                let want_ui_protect = cur.fg_ui_protect && committed_fg_mult >= 2;
                if want_ui_protect != sess.last_ui_rects_active
                    && let Err(err) = sess.apply_ui_rects(want_ui_protect)
                {
                    crate::config::append_boost_log(&format!("[DLSS5] UIRC error: {err}"));
                }

                if cur.needs_rnsz(&sess.active_params) {
                    if rnsz_debouncer.should_apply(true, cur_gen, now_loop) {
                        let fw = sess.full_w;
                        let fh = sess.full_h;
                        if let Err(size_err) = validate_rnsz_full_size(fw, fh) {
                            if !rnsz_invalid_logged {
                                rnsz_invalid_logged = true;
                                crate::config::append_boost_log(&format!(
                                    "[DLSS5] Skipping RNSZ: {size_err}"
                                ));
                            }
                        } else {
                            rnsz_invalid_logged = false;
                            if let Err(err) = sess.reconfigure_rnsz(&cur, fw, fh, 10) {
                                crate::config::append_boost_log(&format!(
                                    "[DLSS5] RNSZ error: {err}"
                                ));
                                if is_vodka
                                    && !sess.using_dda
                                    && sess_started_at.elapsed() < Duration::from_secs(15)
                                {
                                    wgc_fallback_to_dda = true;
                                }
                                sess.close_gracefully();
                                clear_live_metrics(EnginePhase::Error);
                                set_status_text(err);
                                backoff_until = Some(Instant::now() + Duration::from_secs(4));
                                break;
                            }
                            // Preserve committed (debounced) FG fields in case RNSZ ran earlier.
                            sess.active_params.fg_mult = committed_fg_mult;
                            sess.active_params.fg_lite = committed_fg_lite;
                            sess.active_params.split_pct = committed_split_pct;
                            let tag = if sess.using_dda { "DDA 10-bit" } else { "WGC" };
                            set_status_text(format!(
                                "Active {}x{} -> work {}x{} ({} + NVOFA)",
                                sess.full_w, sess.full_h, sess.work_w, sess.work_h, tag
                            ));
                        }
                    }
                } else {
                    rnsz_debouncer.reset();
                    rnsz_invalid_logged = false;
                    sess.active_params.input_cap = cur.input_cap;
                    sess.active_params.pause_clarity = cur.pause_clarity;
                }

                // Automatic Alt-Tab / Minimize guard (3s post-open grace + 4s unfocused debounce):
                // suspends overlay & capture cleanly at 0% GPU without thrashing on transient focus changes.
                let (fg_ok, is_minimized) =
                    is_larp_foreground_and_visible(hwnd, sess.child.pid());
                if is_minimized {
                    unfocused_since = None;
                    DLSS5_AUTO_GAME_CAP.store(0, Ordering::Release);
                    headroom_gov.reset();
                    out_ms_sum = 0.0;
                    out_ms_count = 0;
                    host_win_present_seq = current_host_present_seq();
                    if sess.overlay_open || sess.capture_active {
                        sess.suspend_for_idle();
                        pacer.reset();
                    }
                    ENGINE_PHASE.store(EnginePhase::PausedAltTab as u32, Ordering::Release);
                    NR_FPS_X10.store(0, Ordering::Relaxed);
                    FG_FPS_X10.store(0, Ordering::Relaxed);
                    LOW_BASE_FPS_FOR_FG.store(false, Ordering::Relaxed);
                    set_status_text("Minimized (Paused — 0% GPU, instant resume)");
                    std::thread::sleep(Duration::from_millis(60));
                    continue;
                } else if !fg_ok {
                    let hold_unopened = !sess.overlay_open && !sess.capture_active;
                    if !hold_unopened
                        && last_overlay_opened_at.elapsed()
                            < Duration::from_millis(OVERLAY_POST_OPEN_GRACE_MS)
                    {
                        unfocused_since = None;
                    } else {
                        let since = *unfocused_since.get_or_insert_with(Instant::now);
                        if hold_unopened
                            || since.elapsed() >= Duration::from_millis(OVERLAY_UNFOCUSED_SUSPEND_MS)
                        {
                            DLSS5_AUTO_GAME_CAP.store(0, Ordering::Release);
                            headroom_gov.reset();
                            out_ms_sum = 0.0;
                            out_ms_count = 0;
                            host_win_present_seq = current_host_present_seq();
                            if sess.overlay_open || sess.capture_active {
                                sess.suspend_for_idle();
                                pacer.reset();
                            }
                            ENGINE_PHASE.store(EnginePhase::PausedAltTab as u32, Ordering::Release);
                            NR_FPS_X10.store(0, Ordering::Relaxed);
                            FG_FPS_X10.store(0, Ordering::Relaxed);
                            LOW_BASE_FPS_FOR_FG.store(false, Ordering::Relaxed);
                            set_status_text(if hold_unopened {
                                "Waiting for Americas window focus..."
                            } else {
                                "Alt-Tabbed (Paused — 0% GPU, instant resume)"
                            });
                            std::thread::sleep(Duration::from_millis(60));
                            continue;
                        }
                    }
                } else {
                    unfocused_since = None;
                    if !sess.overlay_open || !sess.capture_active {
                        if let Err(err) = sess.attach_capture_and_overlay(hwnd, effective_mode) {
                            crate::config::append_boost_log(&format!(
                                "[DLSS5] Overlay resume failed: {err}"
                            ));
                            sess.close_gracefully();
                            break;
                        }
                        last_overlay_opened_at = Instant::now();
                        sess.reassert_worker_power();
                        pacer.reset();
                        ENGINE_PHASE.store(EnginePhase::Active as u32, Ordering::Release);
                        let tag = if sess.using_dda { "DDA 10-bit" } else { "WGC" };
                        set_status_text(format!(
                            "Active {}x{} -> work {}x{} ({} + NVOFA)",
                            sess.full_w, sess.full_h, sess.work_w, sess.work_h, tag
                        ));
                        force_reset = true;
                        fps_win_start = Instant::now();
                        fps_win_frames = 0;
                        host_win_present_seq = current_host_present_seq();
                        out_ms_sum = 0.0;
                        out_ms_count = 0;
                        headroom_gov.reset();
                    }
                }

                // Debounced live resolution & window-move detection (500 ms settle, >2px threshold).
                if last_size_poll.elapsed() >= Duration::from_millis(500) {
                    last_size_poll = Instant::now();
                    let observed: Option<((i32, i32), (u32, u32))> = if sess.using_dda {
                        let (mo, ms, _) = query_monitor_info(hwnd);
                        ms.map(|s| (mo, s))
                    } else {
                        query_window_frame_rect(hwnd)
                    };
                    if let Some((ro, (rw, rh))) = observed {
                        let size_diff = rw.abs_diff(sess.full_w).max(rh.abs_diff(sess.full_h));
                        let pos_diff = ro
                            .0
                            .abs_diff(sess.overlay_origin.0)
                            .max(ro.1.abs_diff(sess.overlay_origin.1));
                        if size_diff > 2 || pos_diff > 2 {
                            match pending_resize {
                                Some((po, sz, t0)) if po == ro && sz == (rw, rh) => {
                                    if t0.elapsed() >= Duration::from_millis(500) {
                                        pending_resize = None;
                                        if sess.using_dda || pos_diff > 2 {
                                            // Display mode or window position changed: cleanly rebuild worker at new origin/size.
                                            sess.close_gracefully();
                                            std::thread::sleep(Duration::from_millis(400));
                                            break;
                                        }
                                        sess.suspend_for_idle();
                                        if let Err(err) =
                                            sess.attach_capture_and_overlay(hwnd, effective_mode)
                                        {
                                            crate::config::append_boost_log(&format!(
                                                "[DLSS5] Resize reconfigure failed: {err}"
                                            ));
                                            sess.close_gracefully();
                                            break;
                                        }
                                        force_reset = true;
                                    }
                                }
                                _ => pending_resize = Some((ro, (rw, rh), Instant::now())),
                            }
                        } else {
                            pending_resize = None;
                        }
                    }
                }

                // Once NR-only init + initial frames complete, drop above_normal init boost back to normal.
                if !sess.init_priority_lowered
                    && committed_fg_mult < 2
                    && sess.capture_active
                    && sess.frame_index >= 16
                {
                    sess.init_priority_lowered = true;
                    lower_child_priority_to_normal(sess.child.raw_handle(), sess.child.pid());
                }

                // Keep host-game headroom cap synchronized when committed DLSS 5 FG is active so an
                // uncapped foreground DX12 game leaves ~10% GPU headroom for NR + NVOFA + DLSS-G.
                let user_cap_live = USER_FPS_CAP.load(Ordering::Relaxed);
                let larp_fg_live = crate::injector::active_framegen_multiplier();
                let requested_eff_fg = effective_dlss5_fg_mult(committed_fg_mult, larp_fg_live);
                let base_auto_cap = compute_game_headroom_fps_cap(
                    user_cap_live,
                    requested_eff_fg,
                    LIVE_DISPLAY_HZ.load(Ordering::Relaxed),
                    GPU_VRAM_MB.load(Ordering::Relaxed),
                );
                let gov_cap = if user_cap_live > 0 {
                    0
                } else if sess.frame_index < 4 {
                    30
                } else {
                    headroom_gov.effective_cap(base_auto_cap)
                };
                let auto_cap = apply_pressure_backoff_to_cap(
                    gov_cap,
                    active_pressure_reduction_pct(now_loop),
                );
                DLSS5_AUTO_GAME_CAP.store(auto_cap, Ordering::Release);

                // Periodically re-assert Anti-EcoQoS by wall-clock elapsed time (every 10s), never
                // by raw iteration count which spikes when polling tightly on static/paused frames.
                if last_power_reassert.elapsed() >= Duration::from_secs(10) {
                    last_power_reassert = Instant::now();
                    sess.reassert_worker_power();
                }

                let mut step_params = cur.clone();
                step_params.fg_mult = committed_fg_mult;
                step_params.fg_lite = committed_fg_lite;
                step_params.split_pct = committed_split_pct;

                let seen_present_seq = current_host_present_seq();
                force_reset |= consume_scene_reset();
                let loop_start = Instant::now();
                match sess.step_frame(&step_params, force_reset) {
                    Ok((out, eff_fg)) => {
                        let out_ms = loop_start.elapsed().as_secs_f32() * 1000.0;
                        out_ms_sum += out_ms;
                        out_ms_count = out_ms_count.saturating_add(1);
                        force_reset = false;
                        FRAMES_PROCESSED.fetch_add(1, Ordering::Relaxed);
                        let fresh = (out.ok & OUT_STATUS_FRESH) != 0;
                        if fresh {
                            fps_win_frames += 1;
                        }
                        if eff_fg < 2 {
                            LOW_BASE_FPS_FOR_FG.store(false, Ordering::Relaxed);
                        }
                        let dt = fps_win_start.elapsed().as_secs_f32();
                        if dt >= 0.75 {
                            let fps = (fps_win_frames as f32) / dt;
                            let cur_pseq = current_host_present_seq();
                            let host_fps =
                                (cur_pseq.saturating_sub(host_win_present_seq) as f32) / dt;
                            host_win_present_seq = cur_pseq;
                            let avg_out_ms = if out_ms_count > 0 {
                                out_ms_sum / (out_ms_count as f32)
                            } else {
                                0.0
                            };
                            out_ms_sum = 0.0;
                            out_ms_count = 0;

                            if user_cap_live == 0 && sess.frame_index >= 8 {
                                let prev_gov = headroom_gov.current_cap();
                                let eff_gov = headroom_gov.update(
                                    host_fps,
                                    fps,
                                    avg_out_ms,
                                    base_auto_cap,
                                    Instant::now(),
                                );
                                let _ = eff_gov;
                                if headroom_gov.current_cap() != prev_gov {
                                    crate::config::append_boost_log(&format!(
                                        "[DLSS5] Adaptive GPU headroom cap -> {} FPS (host={:.1} FPS, nr={:.1} FPS, out={:.1} ms)",
                                        headroom_gov.current_cap(),
                                        host_fps,
                                        fps,
                                        avg_out_ms
                                    ));
                                }
                            } else if user_cap_live > 0 && headroom_gov.current_cap() != 0 {
                                headroom_gov.reset();
                            }

                            sess.fg_clamper.update_window(fps);
                            NR_FPS_X10.store(
                                (fps * 10.0).round().clamp(0.0, 9999.0) as u32,
                                Ordering::Relaxed,
                            );
                            let low_base = is_low_base_fps_for_fg(eff_fg, fps);
                            let prev_low = LOW_BASE_FPS_FOR_FG.swap(low_base, Ordering::Release);
                            if low_base != prev_low {
                                let tag = if sess.using_dda { "DDA 10-bit" } else { "WGC" };
                                if low_base {
                                    set_status_text(format!(
                                        "LOW BASE FPS ({:.1} < 35) — Use Native F10 FG + NR-Only!",
                                        fps
                                    ));
                                } else {
                                    set_status_text(format!(
                                        "Active {}x{} -> work {}x{} ({} + NVOFA)",
                                        sess.full_w, sess.full_h, sess.work_w, sess.work_h, tag
                                    ));
                                }
                            }
                            fps_win_start = Instant::now();
                            fps_win_frames = 0;
                        }
                        let eff_pacer_cap = effective_pacer_cap_fps(cur.input_cap, eff_fg, fresh);
                        if eff_pacer_cap > 0 {
                            pacer.wait(eff_pacer_cap, loop_start);
                        } else {
                            pacer.reset();
                            if !fresh {
                                wait_non_fresh_poll(seen_present_seq, sess.using_dda, eff_fg >= 2);
                            } else if eff_fg < 2 && sess.using_dda {
                                // Lockstep phase-sync DDA NR-only with the game's next SwapChain::Present()
                                // so we never busy-poll DDA mid-frame and re-capture stale frames.
                                wait_host_present_since(seen_present_seq, Duration::from_millis(16));
                            }
                        }
                    }
                    Err(err) => {
                        DLSS5_AUTO_GAME_CAP.store(0, Ordering::Release);
                        crate::config::append_boost_log(&format!("[DLSS5] Stream error: {err}"));
                        if is_vodka && !sess.using_dda && sess_started_at.elapsed() < Duration::from_secs(15) {
                            wgc_fallback_to_dda = true;
                            crate::config::append_boost_log(
                                "[DLSS5] WGC exited early on VODKA — falling back to DDA 10-bit automatically",
                            );
                        }
                        sess.close_gracefully();
                        clear_live_metrics(EnginePhase::Error);
                        set_status_text(err);
                        backoff_until = Some(Instant::now() + Duration::from_secs(4));
                        break;
                    }
                }
            }
        }
    }

    /// Headless non-intrusive smoke test (no overlay window opened!) used by `cargo test`.
    #[cfg(test)]
    pub(super) fn run_headless_cack_smoke_test() -> Result<(), String> {
        let Some(dir) = resolve_runtime_dir() else {
            return Ok(());
        };
        let params = NeuralParams::from_config(&BoostConfig::default());
        let mut sess = WorkerSession::spawn_headless(
            &dir,
            &params,
            640,
            360,
            false,
            (0, 0),
            None,
            1,
            999,
        )?;
        sess.arm_gray_and_motion()?;
        assert_eq!(sess.full_w, 640);
        assert_eq!(sess.full_h, 360);
        sess.close_gracefully();
        Ok(())
    }
}

#[cfg(windows)]
use win_impl::supervisor_loop;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn work_size_and_frame_flags_match_neuralscreen_protocol() {
        // 1440p @ 65% -> 1664x936 (exact even work size for Boost Matched Residual Composite!)
        assert_eq!(compute_work_size(2560, 1440, 65), (1664, 936));
        assert_eq!(compute_work_size(2560, 1440, 100), (2560, 1440));
        assert_eq!(
            compute_work_size_for_boost(2560, 1440, 100, true),
            (2558, 1438)
        );
        assert_eq!(
            compute_work_size_for_boost(2560, 1440, 100, false),
            (2560, 1440)
        );
        // 4K is always capped to <= 2560x1440 (NGX feature 18 ceiling).
        let (w4k, h4k) = compute_work_size(3840, 2160, 100);
        assert!(w4k <= WORK_MAX_W && h4k <= WORK_MAX_H);
        assert_eq!((w4k, h4k), (2560, 1440));

        // Frame flags bitpacking check: FG 6x + FG Lite + 50% Split Wipe.
        let flags_6x = build_frame_flags(false, 50, 6, true, true);
        assert_ne!(flags_6x & FRAME_FLAG_NO_COLOR, 0);
        assert_ne!(flags_6x & FRAME_FLAG_MOTION_SMALL, 0);
        assert_ne!(flags_6x & FRAME_FLAG_WORKER_SCENE, 0);
        assert_ne!(flags_6x & FRAME_FLAG_FG_EXPLICIT, 0);
        assert_ne!(flags_6x & FRAME_FLAG_FG_ENABLE, 0);
        assert_ne!(flags_6x & FRAME_FLAG_FG_LITE, 0);
        // step = 6 - 2 = 4 -> low 2 bits = 0, high bit (0x8000) = 1.
        assert_eq!((flags_6x >> 9) & 3, 0);
        assert_ne!(flags_6x & FRAME_FLAG_FG_MULT_HIGH, 0);
        // Split active -> EARLY_REPLY must be suppressed (as NeuralScreen requires).
        assert_ne!(flags_6x & FRAME_FLAG_SPLIT, 0);
        assert_eq!(flags_6x & FRAME_FLAG_EARLY_REPLY, 0);
        assert_eq!((flags_6x >> 16) & 0xFFFF, 32768);

        // FG 3x without split -> EARLY_REPLY enabled, step = 1 -> bits 9..10 == 1.
        let flags_3x = build_frame_flags(false, 0, 3, false, true);
        assert_ne!(flags_3x & FRAME_FLAG_EARLY_REPLY, 0);
        assert_eq!((flags_3x >> 9) & 3, 1);
        assert_eq!(flags_3x & FRAME_FLAG_FG_MULT_HIGH, 0);
    }

    #[test]
    fn resolve_runtime_dir_finds_m0_and_legacy_larpboost_neural() {
        let tmp = std::env::temp_dir().join(format!("m0_nr_dir_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let larp = tmp.join("Larp");
        let stuff = larp.join("M0ModMenu");
        let legacy = larp.join("larpBoost").join("neural");
        std::fs::create_dir_all(&legacy).unwrap();
        std::fs::write(legacy.join("nvngx.dll"), b"MZ").unwrap();
        std::fs::write(legacy.join("nvngx_dlssnr.dll"), b"MZ").unwrap();

        // Fallback discovers legacy Larp\larpBoost\neural\ automatically
        assert_eq!(resolve_runtime_dir_from(&stuff, &larp), Some(legacy));

        // Primary Larp\M0ModMenu\neural\ takes precedence when present
        let primary = stuff.join("neural");
        std::fs::create_dir_all(&primary).unwrap();
        std::fs::write(primary.join("nvngx.dll"), b"MZ").unwrap();
        std::fs::write(primary.join("nvngx_dlssnr.dll"), b"MZ").unwrap();
        assert_eq!(resolve_runtime_dir_from(&stuff, &larp), Some(primary));

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[cfg(windows)]
    #[test]
    fn isolated_child_does_not_inherit_parent_inheritable_file_handles() {
        use std::ffi::c_void;
        use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
        use windows_sys::Win32::Storage::FileSystem::{
            CREATE_ALWAYS, CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_GENERIC_WRITE,
            FILE_SHARE_READ,
        };

        let tmp_log = std::env::temp_dir().join(format!(
            "m0_play_log_lock_test_{}.log",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&tmp_log);
        let wide: Vec<u16> = tmp_log
            .to_string_lossy()
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();

        // Simulate launch.ps1 opening `logs\play.log` as an INHERITABLE handle on larp.exe!
        let sa = win_impl::SecurityAttributes {
            n_length: std::mem::size_of::<win_impl::SecurityAttributes>() as u32,
            lp_security_descriptor: std::ptr::null_mut(),
            b_inherit_handle: 1,
        };
        let fh: HANDLE = unsafe {
            CreateFileW(
                wide.as_ptr(),
                FILE_GENERIC_WRITE,
                FILE_SHARE_READ, // exclusive write — mirrors PowerShell -RedirectStandardOutput!
                (&sa as *const win_impl::SecurityAttributes).cast(),
                CREATE_ALWAYS,
                FILE_ATTRIBUTE_NORMAL,
                std::ptr::null_mut(),
            )
        };
        assert_ne!(fh, INVALID_HANDLE_VALUE);

        let sys_root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        let cmd_exe = PathBuf::from(&sys_root).join("System32").join("cmd.exe");
        let (mut child, _stdin, _stdout, _stderr) = win_impl::IsolatedChild::spawn(
            &cmd_exe,
            "/C ping -n 6 127.0.0.1 >nul",
            &std::env::temp_dir(),
            &[],
            0x0800_0000, // CREATE_NO_WINDOW
            false,
        )
        .expect("IsolatedChild::spawn must launch cmd.exe cleanly");

        // Close parent's file handle while child is STILL running:
        // If handle leaked (old std::process::Command bug), writing/deleting tmp_log FAILS with sharing violation!
        unsafe {
            let _ = CloseHandle(fh);
        }
        assert!(
            !child.has_exited(),
            "child should still be running when testing handle isolation"
        );
        std::fs::OpenOptions::new()
            .append(true)
            .open(&tmp_log)
            .expect("play.log MUST NOT be locked by isolated DLSS 5 child process!");
        std::fs::remove_file(&tmp_log)
            .expect("play.log MUST be removable while isolated child is alive!");

        child.kill();
        let _ = child.wait_timeout(2000);
        let _ = std::ptr::null::<c_void>();
    }

    #[cfg(windows)]
    #[test]
    fn dpi_awareness_and_physical_monitor_mode_return_valid_pixels() {
        let _ = win_impl::enable_thread_per_monitor_dpi_v2();
        let (_origin, (w, h), _hz) = win_impl::query_physical_display_mode(std::ptr::null())
            .expect("EnumDisplaySettingsW(ENUM_CURRENT_SETTINGS) must return primary display mode");
        assert!(w >= 640 && h >= 480, "unexpected physical display size: {w}x{h}");
    }

    #[test]
    fn dlss5_arch_spoof_auto_enables_for_rtx_40_ada_and_stays_off_for_blackwell() {
        let mut hw_ada = HardwareProfile::default();
        hw_ada.update_gpu_full(crate::config::DxgiGpuInfo {
            name: "NVIDIA GeForce RTX 4080 SUPER".into(),
            vendor_id: 0x10DE,
            device_id: 0x2702,
            vram_mb: 16_384,
        });
        report_gpu_arch(&hw_ada);
        let mut cfg = BoostConfig::for_hardware(&hw_ada);
        assert_eq!(cfg.dlss5_arch_spoof, Dlss5ArchSpoofMode::Auto);
        assert!(NeuralParams::from_config(&cfg).arch_spoof);

        cfg.dlss5_arch_spoof = Dlss5ArchSpoofMode::ForceOff;
        assert!(!NeuralParams::from_config(&cfg).arch_spoof);

        let mut hw_bw = HardwareProfile::default();
        hw_bw.update_gpu_full(crate::config::DxgiGpuInfo {
            name: "NVIDIA GeForce RTX 5060 Ti".into(),
            vendor_id: 0x10DE,
            device_id: 0x2D04,
            vram_mb: 16_384,
        });
        report_gpu_arch(&hw_bw);
        let mut cfg_bw = BoostConfig::for_hardware(&hw_bw);
        assert!(!NeuralParams::from_config(&cfg_bw).arch_spoof);

        cfg_bw.dlss5_arch_spoof = Dlss5ArchSpoofMode::ForceOn;
        assert!(NeuralParams::from_config(&cfg_bw).arch_spoof);
    }

    #[test]
    fn dlss5_fg_hard_locked_off_whenever_larp_fg_is_active() {
        // Any active Larp native F10 Frame Gen (2x..6x) MUST hard-force built-in DLSS 5 FG to 0 (Off)!
        for larp_m in [2u32, 3, 4, 5, 6] {
            assert_eq!(effective_dlss5_fg_mult(6, Some(larp_m)), 0);
            assert_eq!(effective_dlss5_fg_mult(4, Some(larp_m)), 0);
            assert_eq!(effective_dlss5_fg_mult(3, Some(larp_m)), 0);
            assert_eq!(effective_dlss5_fg_mult(2, Some(larp_m)), 0);
        }
        // When Larp native FG is OFF (`None`), built-in DLSS 5 FG works cleanly (2x..6x).
        assert_eq!(effective_dlss5_fg_mult(0, None), 0);
        assert_eq!(effective_dlss5_fg_mult(1, None), 0);
        assert_eq!(effective_dlss5_fg_mult(3, None), 3);
        assert_eq!(effective_dlss5_fg_mult(6, None), 6);
        assert_eq!(effective_dlss5_fg_mult(9, None), 6);
    }

    #[test]
    fn neuralscreen_v270_pinned_hashes_and_dir_verifier_detect_tampering() {
        assert_eq!(NEURALSCREEN_ARCHIVE_SHA256.len(), 64);
        assert_eq!(
            NEURALSCREEN_ARCHIVE_URL,
            "https://github.com/perseval-BLR/NeuralScreen/releases/download/v2.7.1/neuralscreen-v2.7.1-full.zip"
        );
        assert_eq!(NEURALSCREEN_ARCHIVE_SIZE_BYTES, 229_282_925);
        assert!(NEURALSCREEN_HOST_SOURCE_URL.ends_with("/native/dlss5-feed-host64.cpp"));
        assert_eq!(NEURALSCREEN_PINNED_DLLS.len(), 5);
        for &(name, sha) in NEURALSCREEN_PINNED_DLLS {
            assert_eq!(sha.len(), 64, "SHA-256 for {name} must be 64 hex chars");
            assert_eq!(pinned_dll_sha256(name), Some(sha));
            assert_eq!(pinned_dll_sha256(&name.to_ascii_uppercase()), Some(sha));
        }
        assert_eq!(pinned_dll_sha256("unknown.dll"), None);
        assert_eq!(NEURALSCREEN_V270_NVNGX_SHA256.len(), 64);

        let tmp = std::env::temp_dir().join(format!("m0_ns_hash_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        std::fs::write(tmp.join("nvngx.dll"), b"tampered-host-binary").unwrap();
        std::fs::write(tmp.join("nvngx_dlssnr.dll"), b"tampered-nr-binary").unwrap();

        let rep = verify_runtime_dir_hashes(&tmp).expect("hash report for present DLLs");
        assert_eq!(rep.files.len(), 2);
        assert!(!rep.all_match_pinned, "tampered bytes must NOT match pinned SHA-256");
        assert!(rep.files.iter().all(|f| !f.matches_pinned));

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[cfg(windows)]
    #[test]
    fn headless_blackwell_cack_protocol_handshake_succeeds() {
        // Verifies our Rust binary protocol spawns native nvngx.dll --live (zero windows!),
        // completes D5V3 -> CACK (feature 18 created on Blackwell!), GRAY -> GAK, MOTS -> MACK,
        // and shuts down cleanly via EOF!
        if std::env::var("LARP_BOOST_RUN_LIVE_NR_TEST").ok().as_deref() == Some("1") {
            win_impl::run_headless_cack_smoke_test().expect("headless DLSS 5 CACK handshake");
        }
    }

    #[test]
    fn rnsz_debouncer_batches_rapid_slider_steps_and_validates_full_size() {
        let mut debouncer = RnszDebouncer::new();
        let t0 = Instant::now();

        // 7 rapid slider steps within 300ms MUST NOT emit intermediate RNSZ rebuilds!
        for step in 1u64..=7 {
            let t = t0 + Duration::from_millis(step * 45);
            assert!(
                !debouncer.should_apply(true, step, t),
                "step {step} should remain debounced"
            );
        }

        // Just before 700ms quiet window elapses, still debounced.
        assert!(!debouncer.should_apply(true, 7, t0 + Duration::from_millis(315 + RNSZ_DEBOUNCE_MS - 1)));
        // At >=700ms of quiet, triggers once and clears pending state.
        assert!(debouncer.should_apply(true, 7, t0 + Duration::from_millis(315 + RNSZ_DEBOUNCE_MS)));
        // Clearing needs_rnsz keeps pending empty.
        assert!(!debouncer.should_apply(false, 8, t0 + Duration::from_millis(1200)));

        // WGC full 0x0 guard checks.
        assert!(validate_rnsz_full_size(0, 0).is_err());
        assert!(validate_rnsz_full_size(2560, 0).is_err());
        assert!(validate_rnsz_full_size(0, 1440).is_err());
        assert!(validate_rnsz_full_size(32, 32).is_err());
        assert_eq!(validate_rnsz_full_size(2560, 1440).unwrap(), (2560, 1440));

        // Timeout & overlay grace constants.
        assert_eq!(WORKER_COLD_START_ACK_TIMEOUT_SECS, 120);
        assert!(OVERLAY_UNFOCUSED_SUSPEND_MS >= 4000);
        assert!(OVERLAY_POST_OPEN_GRACE_MS >= 3000);
    }

    #[test]
    fn dlss5_fg_pacing_preserves_interval_keeps_lite_opt_in_and_avoids_restart_on_fg_toggle() {
        // Preserves nr_interval & opts out of Preset C Lite unless explicitly requested so FG stays crisp!
        assert_eq!(effective_dlss5_fg_pacing(1, 2, false, 16_050), (1, false));
        assert_eq!(effective_dlss5_fg_pacing(3, 4, false, 16_384), (3, false));
        assert_eq!(effective_dlss5_fg_pacing(1, 2, true, 16_050), (1, true));
        assert_eq!(effective_dlss5_fg_pacing(1, 0, false, 16_050), (1, false));
        assert_eq!(effective_dlss5_fg_pacing(1, 2, false, 24_576), (1, false));

        // Low base FPS guard flags DLSS 5 FG when real source cadence falls under 35 FPS.
        assert!(!is_low_base_fps_for_fg(0, 18.0));
        assert!(!is_low_base_fps_for_fg(2, 0.0));
        assert!(is_low_base_fps_for_fg(2, 18.5));
        assert!(is_low_base_fps_for_fg(3, 34.9));
        assert!(!is_low_base_fps_for_fg(2, 35.0));

        // Non-fresh polls NEVER call FramePacer; FG>=2x bypasses FramePacer so DDA drives FgPresent.
        assert_eq!(effective_pacer_cap_fps(60, 0, true), 60);
        assert_eq!(effective_pacer_cap_fps(60, 0, false), 0);
        assert_eq!(effective_pacer_cap_fps(60, 2, true), 0);
        assert_eq!(effective_pacer_cap_fps(60, 3, false), 0);

        // Refresh-rate clamping keeps source_fps * mult <= display_hz * 1.03!
        assert_eq!(clamp_fg_mult_for_display(4, 55.0, 144), 2);
        assert_eq!(clamp_fg_mult_for_display(3, 45.0, 144), 3);
        assert_eq!(clamp_fg_mult_for_display(4, 70.0, 300), 4);
        assert_eq!(clamp_fg_mult_for_display(0, 60.0, 144), 0);

        // Automatic game-side headroom cap when user fps_cap==0:
        assert_eq!(compute_game_headroom_fps_cap(60, 3, 144, 16_050), 0);
        assert_eq!(compute_game_headroom_fps_cap(0, 0, 144, 16_050), 0);
        assert_eq!(compute_game_headroom_fps_cap(0, 2, 144, 16_050), 70);
        assert_eq!(compute_game_headroom_fps_cap(0, 3, 144, 16_050), 47);
        assert_eq!(compute_game_headroom_fps_cap(0, 3, 300, 16_050), 72);
        assert_eq!(compute_game_headroom_fps_cap(0, 3, 300, 24_576), 99);

        // Toggling HDR Mode under WGC (both want_hdr==false -> hdr_changed=false) must NOT trigger restart.
        let mut a = NeuralParams::from_config(&BoostConfig::default());
        let mut b = a.clone();
        a.hdr_mode = Dlss5HdrMode::Auto;
        b.hdr_mode = Dlss5HdrMode::ForceHdr10;
        assert!(!b.needs_worker_restart(&a, false));
        assert!(b.needs_worker_restart(&a, true));

        // Toggling FG 0x <-> >=2x or stepping 2x <-> 4x updates live via FRM1 & priority helpers
        // WITHOUT forcing a cold worker restart; changing NR model preset or phase profiler DOES restart.
        let mut fg2 = a.clone();
        fg2.fg_mult = 2;
        assert!(!fg2.needs_worker_restart(&a, false));
        assert!(!a.needs_worker_restart(&fg2, false));
        let mut fg4 = fg2.clone();
        fg4.fg_mult = 4;
        assert!(!fg4.needs_worker_restart(&fg2, false));

        let mut preset_b = a.clone();
        preset_b.nr_preset = Dlss5NrPreset::OptimizedB;
        assert!(preset_b.needs_worker_restart(&a, false));
        let mut prof = a.clone();
        prof.phase_profiler = true;
        assert!(prof.needs_worker_restart(&a, false));
    }

    #[test]
    fn sliding_worker_restart_debounce_extends_up_to_ceiling_and_wgc_gates_hdr() {
        let t0 = Instant::now();
        let ceiling = t0 + Duration::from_millis(WORKER_RESTART_DEBOUNCE_MAX_MS);
        let d0 = next_sliding_debounce_end(t0, ceiling);
        assert_eq!(d0.duration_since(t0), Duration::from_millis(WORKER_RESTART_DEBOUNCE_MS));

        // A click at +400ms extends the deadline to +850ms (past initial +450ms).
        let d1 = next_sliding_debounce_end(t0 + Duration::from_millis(400), ceiling);
        assert_eq!(d1.duration_since(t0), Duration::from_millis(850));

        // A click at +1000ms clamps cleanly to the 1200ms hard ceiling.
        let d2 = next_sliding_debounce_end(t0 + Duration::from_millis(1000), ceiling);
        assert_eq!(d2, ceiling);

        // WGC capture forces HDR off; only DDA capture allows HDR.
        assert!(effective_hdr_for_capture(true, true));
        assert!(!effective_hdr_for_capture(false, true));
        assert!(!effective_hdr_for_capture(true, false));
        assert!(!effective_hdr_for_capture(false, false));
    }

    #[test]
    fn dlss5_nr_passes_gates_12gb_bitpacks_rnsz_and_triggers_rebuild() {
        // <= 12 GiB VRAM cards stay gated to 1 pass; 16 GB+ cards permit 1..=3 passes.
        assert_eq!(effective_dlss5_nr_passes(2, 12_000), 1);
        assert_eq!(effective_dlss5_nr_passes(3, 12_288), 1);
        assert_eq!(effective_dlss5_nr_passes(2, 16_050), 2);
        assert_eq!(effective_dlss5_nr_passes(3, 16_050), 3);
        assert_eq!(effective_dlss5_nr_passes(5, 24_576), 3);
        assert_eq!(effective_dlss5_nr_passes(0, 16_050), 1);

        let p1 = NeuralParams::from_config(&BoostConfig::default());
        assert_eq!(p1.nr_passes, 1);

        let mut p2 = p1.clone();
        p2.nr_passes = 2;
        assert!(p2.needs_rnsz(&p1));

        let mut p3 = p1.clone();
        p3.nr_passes = 3;
        assert!(p3.needs_rnsz(&p2));

        let mut p_xform = p1.clone();
        p_xform.transfer_strength_pct = 125;
        assert!(p_xform.needs_worker_restart(&p1, false));

        let hdr1 = p1.build_header(RESIZE_MAGIC, 1536, 864, 2560, 1440, 10);
        let hdr2 = p2.build_header(RESIZE_MAGIC, 1536, 864, 2560, 1440, 10);
        let hdr3 = p3.build_header(RESIZE_MAGIC, 1536, 864, 2560, 1440, 10);
        assert_eq!(({ hdr1.frame_count } >> RESIZE_FLAG_NR_PASSES_SHIFT) & 0x7, 1);
        assert_eq!(({ hdr2.frame_count } >> RESIZE_FLAG_NR_PASSES_SHIFT) & 0x7, 2);
        assert_eq!(({ hdr3.frame_count } >> RESIZE_FLAG_NR_PASSES_SHIFT) & 0x7, 3);
        assert_ne!({ hdr1.frame_count } & RESIZE_FLAG_NR_SMALL, 0);
        assert_ne!({ hdr3.frame_count } & RESIZE_FLAG_NR_SMALL, 0);

        let hdr_boot = p3.build_header(VIDEO_MAGIC_EXT, 1536, 864, 2560, 1440, 10);
        assert_eq!({ hdr_boot.frame_count }, 0);
    }

    #[test]
    fn boot_render_gate_waits_for_cold_pso_stalls_and_window_focus() {
        let mut gate = BootRenderGate::new();
        assert!(!gate.observe_present(1_000, true, false));

        // Simulate 42s cold PSO warmup with multi-second stalls (`dt = 1200ms`).
        for i in 1..=20u64 {
            assert!(!gate.observe_present(1_000 + i * 1_200, false, false));
        }

        // Terminal holds focus even after stalls stop: must stay gated (`!ready`).
        let mut t = 30_000u64;
        for _ in 0..90 {
            t += 33;
            assert!(!gate.observe_present(t, false, false));
        }

        // Once Americas gains focus cleanly for 60 consecutive steady frames (>2s stall-free), unlock!
        let mut unlocked_at = None;
        for frame in 1..=70u32 {
            t += 16;
            if gate.observe_present(t, true, false) {
                unlocked_at = Some(frame);
                break;
            }
        }
        assert!(
            unlocked_at.is_some_and(|f| f >= 50),
            "expected steady focused frames to unlock gate after cooldown, got {unlocked_at:?}"
        );
        assert!(gate.is_ready());

        // Opening M0 menu unlocks immediately when the user interacts live.
        let mut menu_gate = BootRenderGate::new();
        assert!(menu_gate.observe_present(500, false, true));
    }

    #[test]
    fn live_fg_settle_and_menu_batched_restart_gate_prevent_intermediate_rebuilds() {
        let t0 = Instant::now();
        // 1. Live FG debouncer suppresses 2x -> 3x -> 4x -> 5x -> 6x intermediate clicks for 500ms.
        let mut fg_debouncer = SettleDebouncer::with_delay_ms(LIVE_FG_DEBOUNCE_MS);
        for step in 1u64..=5 {
            let t = t0 + Duration::from_millis(step * 60);
            assert!(!fg_debouncer.should_apply(true, step, t));
        }
        assert!(!fg_debouncer.should_apply(true, 5, t0 + Duration::from_millis(300 + LIVE_FG_DEBOUNCE_MS - 1)));
        assert!(fg_debouncer.should_apply(true, 5, t0 + Duration::from_millis(300 + LIVE_FG_DEBOUNCE_MS)));

        // 2. Cold-restart gate holds while DLSS 5 menu is open, and commits immediately on Apply / menu close.
        let mut gate = RestartGate::new();
        assert_eq!(gate.evaluate(true, true, 0, 1, t0), RestartDecision::HeldWaitingApply);
        assert_eq!(
            gate.evaluate(true, true, 0, 3, t0 + Duration::from_millis(1500)),
            RestartDecision::HeldWaitingApply
        );
        // Explicit Apply (`commit_seq = 1`) fires once immediately even while menu stays open.
        assert_eq!(
            gate.evaluate(true, true, 1, 3, t0 + Duration::from_millis(1600)),
            RestartDecision::ExecuteNow
        );

        // When menu closes (`menu_open = false`), gate runs sliding 450ms settle window (max 1200ms).
        let t1 = t0 + Duration::from_millis(2000);
        assert_eq!(gate.evaluate(true, false, 1, 4, t1), RestartDecision::WaitSettle);
        assert_eq!(
            gate.evaluate(true, false, 1, 5, t1 + Duration::from_millis(300)),
            RestartDecision::WaitSettle
        );
        assert_eq!(
            gate.evaluate(true, false, 1, 5, t1 + Duration::from_millis(749)),
            RestartDecision::WaitSettle
        );
        assert_eq!(
            gate.evaluate(true, false, 1, 5, t1 + Duration::from_millis(750)),
            RestartDecision::ExecuteNow
        );
    }

    #[test]
    fn host_present_seq_prevents_lost_wakeup_race() {
        let seen = current_host_present_seq();
        // Simulate Present finishing between step_frame() and wait_non_fresh_poll().
        notify_host_present();
        let t0 = Instant::now();
        wait_host_present_since(seen, Duration::from_millis(500));
        assert!(
            t0.elapsed() < Duration::from_millis(30),
            "notify_host_present before wait_host_present_since must not sleep out timeout"
        );
    }

    #[test]
    fn fg_mult_clamper_smooths_jitter_enforces_hysteresis_and_cooldown() {
        let t0 = Instant::now();
        // 1. Display-refresh envelope test at 240 Hz with base FPS ~78 (passes >= 68 FPS 4x+ floor):
        //    78 * 3 = 234 <= 240 * 1.04 (249.6) holds 3x across +-3 FPS jitter.
        let mut clamper = FgMultClamper::new();
        clamper.update_window(78.0);
        assert_eq!(clamper.resolve(3, 240, t0), 3);

        for (i, fps) in [81.0, 75.0, 82.0, 76.0, 81.0, 77.0].iter().enumerate() {
            clamper.update_window(*fps);
            let now = t0 + Duration::from_millis(((i + 1) as u64) * 500);
            assert_eq!(
                clamper.resolve(3, 240, now),
                3,
                "minor +-3 FPS jitter around 240/3 must not oscillate multiplier at step {i}"
            );
        }

        // Sustained jump to 92 FPS past 4500ms cooldown (92 * 3 = 276 > 240 * 1.04 = 249.6) steps 3x -> 2x.
        for _ in 0..8 {
            clamper.update_window(92.0);
        }
        let t_down = t0 + Duration::from_millis(FG_MULT_COOLDOWN_MS + 100);
        assert_eq!(clamper.resolve(3, 240, t_down), 2);

        // Dropping back to 70 FPS (70 * 3 = 210 <= 240 * 0.92 = 220.8, and >= 58 FPS) waits for cooldown.
        for _ in 0..8 {
            clamper.update_window(70.0);
        }
        assert_eq!(clamper.resolve(3, 240, t_down + Duration::from_millis(1000)), 2);
        assert_eq!(
            clamper.resolve(3, 240, t_down + Duration::from_millis(FG_MULT_COOLDOWN_MS + 50)),
            3
        );

        // 2. Phase 4.2 Base-FPS optical-flow floors across 50 / 60 / 72 FPS on a 360 Hz panel (req = 4x):
        let mut base_clamper = FgMultClamper::new();
        // Enter at 72 FPS (>= 68 FPS floor) -> 4x allowed.
        for _ in 0..8 {
            base_clamper.update_window(72.0);
        }
        assert_eq!(base_clamper.resolve(4, 360, t0), 4);

        // Dip to 64 FPS (inside [62, 68) hysteresis band) -> holds 4x without thrashing!
        for _ in 0..16 {
            base_clamper.update_window(64.0);
        }
        let t1 = t0 + Duration::from_millis(FG_MULT_COOLDOWN_MS + 100);
        assert_eq!(base_clamper.resolve(4, 360, t1), 4);

        // Drop below 62 FPS (60.0 FPS) -> steps down 4x -> 3x.
        for _ in 0..16 {
            base_clamper.update_window(60.0);
        }
        assert_eq!(base_clamper.resolve(4, 360, t1), 3);

        // Dip to 54 FPS (inside [52, 58) hysteresis band) past cooldown -> holds 3x!
        for _ in 0..16 {
            base_clamper.update_window(54.0);
        }
        let t2 = t1 + Duration::from_millis(FG_MULT_COOLDOWN_MS + 100);
        assert_eq!(base_clamper.resolve(4, 360, t2), 3);

        // Drop below 52 FPS (50.0 FPS) past cooldown -> steps down 3x -> 2x.
        for _ in 0..16 {
            base_clamper.update_window(50.0);
        }
        let t3 = t2 + Duration::from_millis(FG_MULT_COOLDOWN_MS + 100);
        assert_eq!(base_clamper.resolve(4, 360, t3), 2);

        // Recover to 60 FPS (>= 58 FPS enter floor for 3x) -> steps up 2x -> 3x after cooldown.
        for _ in 0..16 {
            base_clamper.update_window(60.0);
        }
        let t4 = t3 + Duration::from_millis(FG_MULT_COOLDOWN_MS + 100);
        assert_eq!(base_clamper.resolve(4, 360, t4), 3);

        // Recover to 72 FPS (>= 68 FPS enter floor for 4x) -> steps up 3x -> 4x after cooldown.
        for _ in 0..16 {
            base_clamper.update_window(72.0);
        }
        let t5 = t4 + Duration::from_millis(FG_MULT_COOLDOWN_MS + 100);
        assert_eq!(base_clamper.resolve(4, 360, t5), 4);
    }

    #[test]
    fn stderr_pressure_backoff_steps_cap_down_and_respects_floor() {
        let t0 = Instant::now();
        let mut st = PressureBackoffState::default();
        assert_eq!(st.record_hit(t0), None);
        // Second pressure line within 5s triggers -5% backoff for 30s.
        assert_eq!(st.record_hit(t0 + Duration::from_secs(2)), Some(5));
        assert_eq!(st.active_reduction_pct(t0 + Duration::from_secs(3)), 5);
        assert_eq!(apply_pressure_backoff_to_cap(70, 5), 66);
        assert_eq!(apply_pressure_backoff_to_cap(37, 20), 36);
        // After 30s expires back to 0%.
        assert_eq!(st.active_reduction_pct(t0 + Duration::from_secs(33)), 0);
    }

    #[test]
    fn video_lens_cmd_wire_layout_and_48_byte_serialization() {
        assert_eq!(std::mem::size_of::<VideoLensCmd>(), 48);
        let mut cfg = BoostConfig::default();
        cfg.dlss5_lens_exposure = 0.25;
        cfg.dlss5_lens_contrast = 1.20;
        cfg.dlss5_lens_saturation = 1.15;
        cfg.dlss5_lens_warmth = -0.10;
        cfg.dlss5_lens_tint = 0.05;
        let p = NeuralParams::from_config(&cfg);
        assert!(p.has_non_neutral_lens());
        let cmd = p.build_lens_cmd(77);
        let bytes = as_bytes(&cmd);
        assert_eq!(bytes.len(), 48);
        assert_eq!(u32::from_le_bytes(bytes[0..4].try_into().unwrap()), LENS_MAGIC);
        assert_eq!(i64::from_le_bytes(bytes[16..24].try_into().unwrap()), 77);
        assert!((f32::from_le_bytes(bytes[24..28].try_into().unwrap()) - 1.15).abs() < 0.001);
        assert!((f32::from_le_bytes(bytes[28..32].try_into().unwrap()) - 0.25).abs() < 0.001);
        assert!((f32::from_le_bytes(bytes[32..36].try_into().unwrap()) - 1.20).abs() < 0.001);
        assert!((f32::from_le_bytes(bytes[36..40].try_into().unwrap()) - (-0.10)).abs() < 0.001);
        assert!((f32::from_le_bytes(bytes[40..44].try_into().unwrap()) - 0.05).abs() < 0.001);
    }

    #[test]
    fn phase4_scene_reset_consumes_once_and_ui_rects_wire_layout_is_280_bytes() {
        let _ = consume_scene_reset();
        assert!(!consume_scene_reset());
        trigger_scene_reset();
        assert!(consume_scene_reset());
        assert!(!consume_scene_reset());

        assert_eq!(std::mem::size_of::<VideoUiRectsCmd>(), 280);
        let on_cmd = build_gta6_ui_rects_cmd(true, 123);
        let bytes = as_bytes(&on_cmd);
        assert_eq!(bytes.len(), 280);
        assert_eq!(u32::from_le_bytes(bytes[0..4].try_into().unwrap()), UI_RECTS_MAGIC);
        assert_eq!(u32::from_le_bytes(bytes[4..8].try_into().unwrap()), 1);
        let rects = on_cmd.rects;
        assert_eq!(rects[1], [0u16; 4], "center reticle cutout rect must stay zeroed");
        assert_eq!(i64::from_le_bytes(bytes[16..24].try_into().unwrap()), 123);

        let off_cmd = build_gta6_ui_rects_cmd(false, 124);
        assert_eq!({ off_cmd.count }, 0);

        // NS_STAB_STRENGTH / NS_GPU_WAIT_CAPTURE trigger restart; fg_ui_protect is opt-in and stays live.
        let p1 = NeuralParams::from_config(&BoostConfig::default());
        assert_eq!(p1.stab_strength_pct, 60);
        assert!(p1.gpu_wait_capture);
        assert!(!p1.fg_ui_protect);
        let mut p2 = p1.clone();
        p2.stab_strength_pct = 75;
        assert!(p2.needs_worker_restart(&p1, false));
        p2.stab_strength_pct = 60;
        p2.gpu_wait_capture = false;
        assert!(p2.needs_worker_restart(&p1, false));
        p2.gpu_wait_capture = true;
        p2.fg_ui_protect = true;
        assert!(!p2.needs_worker_restart(&p1, false));
    }

    #[test]
    fn adaptive_headroom_governor_steps_down_on_starvation_and_recovers_cleanly() {
        let mut gov = AdaptiveHeadroomGovernor::default();
        let t0 = Instant::now();

        // No cap needed when NR keeps up with host FPS cleanly.
        assert_eq!(gov.update(45.0, 44.0, 12.0, 90, t0), 90);
        assert_eq!(gov.current_cap(), 0);

        // Starved under 95% game GPU load: 44 FPS host vs 14 FPS NR / 65 ms out -> caps to 37 FPS immediately.
        let c1 = gov.update(
            44.0,
            14.0,
            65.0,
            90,
            t0 + Duration::from_millis(200),
        );
        assert_eq!(c1, 37);
        assert_eq!(gov.current_cap(), 37);

        // Still starved after 1.6s cooldown -> steps down cleanly (floor 24).
        let c2 = gov.update(
            37.0,
            18.0,
            50.0,
            90,
            t0 + Duration::from_millis(1_800),
        );
        assert_eq!(c2, 33);

        // Sustained 8 healthy windows -> steps back up by +2 FPS.
        let mut c3 = c2;
        for step in 1..=8 {
            c3 = gov.update(
                33.0,
                32.5,
                14.0,
                90,
                t0 + Duration::from_millis(2_000 + step * 750),
            );
        }
        assert_eq!(c3, 35);
    }
}
