//! 100% Larp-native pre-device switch injector, atomic `options.ini` + `settings.ini` sync,
//! live `settings.ini` Frame-Gen watcher (stays in sync with Larp's F10 menu!), NVIDIA shader
//! heap diagnostics + 1-click Admin fix helper, clean `series-x.cmd` / `series-s.cmd` restart,
//! and live environment auditor.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime};

use crate::config::{
    BoostConfig, F10PictureTarget, HardwareProfile, ReflexMode, atomic_write_text, resolve_bin_dir,
    resolve_larp_root,
};

static PHASE_A_DONE: AtomicBool = AtomicBool::new(false);
static PHASE_B_DONE: AtomicBool = AtomicBool::new(false);
static INJECTION_REPORT: OnceLock<Mutex<InjectionReport>> = OnceLock::new();

#[derive(Clone, Debug, Default)]
pub struct InjectionReport {
    pub phase_a_ran: bool,
    pub phase_b_ran: bool,
    pub is_larp_host: bool,
    pub injected: Vec<(String, String)>,
    pub preserved_existing: Vec<(String, String)>,
    pub warnings: Vec<String>,
}

fn report_lock() -> &'static Mutex<InjectionReport> {
    INJECTION_REPORT.get_or_init(|| Mutex::new(InjectionReport::default()))
}

pub fn latest_report() -> InjectionReport {
    report_lock().lock().map(|g| g.clone()).unwrap_or_default()
}

/// Returns `true` when the executable filename is a launcher or M0 helper GUI (e.g.
/// `vodka-launcher.exe`, `larp-launcher.exe`, `M0-Vodka-Booster.exe`) rather than the game runtime.
/// `dxgi.dll` MUST act as a pure passthrough inside launcher processes so it never hooks launcher
/// input IAT entries or leaks stale `LARP_*` env vars into child `vodka.exe` / `larp.exe` processes.
pub fn is_launcher_exe_name(exe_name: &str) -> bool {
    let lower = exe_name.to_ascii_lowercase();
    lower.contains("launcher")
        || lower.starts_with("m0-vodka-booster")
        || lower.starts_with("m0-victorybogdy")
        || lower.starts_with("m0-bogdy")
        || lower.starts_with("m0-mod-menu-larp")
        || lower.starts_with("m0-mod-menu-setup")
        || lower.starts_with("m0-trainer-only")
}

/// Returns `true` when the current process is a launcher GUI (`*launcher*.exe`, etc.).
pub fn is_launcher_process() -> bool {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .is_some_and(|n| is_launcher_exe_name(&n))
}

pub fn is_vodka_exe_name(exe_name: &str) -> bool {
    let lower = exe_name.to_ascii_lowercase();
    lower.contains("vodka") && !is_launcher_exe_name(&lower)
}

/// Returns `true` when the executable is Tequila's runtime (`tequila.exe` / `tequila-native.exe`),
/// never matching `tequila-launcher.exe`.
pub fn is_tequila_exe_name(exe_name: &str) -> bool {
    let lower = exe_name.to_ascii_lowercase();
    lower.contains("tequila") && !is_launcher_exe_name(&lower)
}

/// Returns `true` when the current process is Tequila (`tequila.exe` or `tequila-native.exe`).
pub fn is_tequila_process() -> bool {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .is_some_and(|n| is_tequila_exe_name(&n))
}

/// Returns `true` when `root` looks like a Tequila installation folder (`tequila.exe` or `tequila-portable.txt`).
pub fn is_tequila_root(root: &Path) -> bool {
    root.join("tequila.exe").is_file()
        || root.join("tequila-portable.txt").is_file()
        || root.join("native").join("tequila-native.exe").is_file()
}

/// Returns `true` when the executable is Suspect's runtime (`suspect-classic.exe` / `suspect-native.exe`).
pub fn is_suspect_exe_name(exe_name: &str) -> bool {
    let lower = exe_name.to_ascii_lowercase();
    !is_launcher_exe_name(&lower) && lower.contains("suspect")
}

/// Returns `true` when the executable is Mandy's runtime (`mandy.exe`, `leonida.exe`, `leonida-native.exe`).
pub fn is_mandy_exe_name(exe_name: &str) -> bool {
    let lower = exe_name.to_ascii_lowercase();
    !is_launcher_exe_name(&lower)
        && (lower == "mandy.exe"
            || lower.starts_with("mandy-")
            || lower == "leonida.exe"
            || lower.starts_with("leonida-"))
}

/// Returns `true` when the executable is Leila's standalone portable runtime (`leila.exe` / `leila.v2.3.exe`).
/// Leila uses `LEILA_*` environment variables, NOT `LARP_*`, so it must stay isolated from `LARP_*` emission.
pub fn is_leila_exe_name(exe_name: &str) -> bool {
    let lower = exe_name.to_ascii_lowercase();
    !is_launcher_exe_name(&lower) && (lower == "leila.exe" || lower.starts_with("leila."))
}

/// Returns `true` when the current process is Leila.
pub fn is_leila_process() -> bool {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .is_some_and(|n| is_leila_exe_name(&n))
}

/// Returns `true` when `root` looks like a Leila installation folder (`leila.exe` or `Leila.V*.exe`).
pub fn is_leila_root(root: &Path) -> bool {
    if root.join("leila.exe").is_file() {
        return true;
    }
    if let Ok(rd) = std::fs::read_dir(root) {
        for entry in rd.flatten().take(48) {
            let p = entry.path();
            if p.is_file()
                && let Some(n) = p.file_name().and_then(|n| n.to_str())
                && is_leila_exe_name(n)
                && n.to_ascii_lowercase().ends_with(".exe")
            {
                return true;
            }
        }
    }
    false
}

/// Returns `true` when the executable is `recklessfish/cnf-v2`'s D3D12 runtime (`cnf.exe`).
/// CNF v2 uses its own `settings.ini` + signed NVIDIA Streamline DLLs and must stay isolated from `LARP_*`.
pub fn is_cnf_exe_name(exe_name: &str) -> bool {
    let lower = exe_name.to_ascii_lowercase();
    !is_launcher_exe_name(&lower)
        && (lower == "cnf.exe" || lower.starts_with("cnf-") || lower.starts_with("cnf_"))
}

/// Returns `true` when the current process is `cnf.exe`.
pub fn is_cnf_process() -> bool {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .is_some_and(|n| is_cnf_exe_name(&n))
}

/// Returns `true` when `root` looks like a CNF v2 install (`bin\cnf.exe` or root `cnf.exe`).
pub fn is_cnf_root(root: &Path) -> bool {
    root.join("bin").join("cnf.exe").is_file() || root.join("cnf.exe").is_file()
}

/// Returns `true` when the executable is VIctory Bogdy's runtime (`victory-amd.exe`, etc.).
pub fn is_bogdy_exe_name(exe_name: &str) -> bool {
    let lower = exe_name.to_ascii_lowercase();
    !is_launcher_exe_name(&lower)
        && (lower.starts_with("victory-amd")
            || lower.starts_with("victory-bogdy")
            || lower.contains("bogdy"))
}

fn release_manifest_is_lmb(root: &Path) -> bool {
    let path = root.join("release-manifest.json");
    let Ok(meta) = std::fs::metadata(&path) else {
        return false;
    };
    if !meta.is_file() || meta.len() > 256 * 1024 {
        return false;
    }
    let Ok(txt) = std::fs::read_to_string(&path) else {
        return false;
    };
    let lower = txt.to_ascii_lowercase();
    lower.contains("moonshot")
        || lower.contains("larp_runtime")
        || lower.contains("larp-abi-")
        || lower.contains("larp-more-better")
        || lower.contains("larpmorebetter")
}

pub fn is_lmb_root(root: &Path) -> bool {
    root.join("lmb.toml").is_file()
        || root.join("larp-launcher.exe").is_file()
        || root.join("bin").join("larp-znver5.exe").is_file()
        || root.join("tools").join("larp_runtime.dll").is_file()
        || root.join("tools").join("larp_runtime_znver5.dll").is_file()
        || root.join("tools").join("larp_hal.dll").is_file()
        || release_manifest_is_lmb(root)
        || (root.join("env.ini").is_file()
            && (root.join("bin").join("larp.exe").is_file()
                || root.join("bin").join("larp-znver5.exe").is_file()
                || root.join("larp.exe").is_file()))
}

pub fn is_lmb_process() -> bool {
    if is_launcher_process() || is_vodka_process() || is_bogdy_process() {
        return false;
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(name) = exe.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase())
            && (name == "larp-znver5.exe"
                || name == "lmb.exe"
                || name.starts_with("lmb-")
                || name.starts_with("lmb_")
                || name.starts_with("larp-more-better"))
        {
            return true;
        }
        if let Some(dir) = exe.parent()
            && (is_lmb_root(dir) || dir.parent().is_some_and(is_lmb_root))
        {
            return true;
        }
    }
    let root = crate::config::resolve_larp_root();
    is_lmb_root(&root)
}

pub fn is_larp_exe_name(exe_name: &str) -> bool {
    let lower = exe_name.to_ascii_lowercase();
    !is_launcher_exe_name(&lower)
        && !is_leila_exe_name(&lower)
        && !is_cnf_exe_name(&lower)
        && (lower.contains("larp")
            || lower == "lmb.exe"
            || lower.starts_with("lmb-")
            || lower.starts_with("lmb_")
            || lower.contains("vodka")
            || lower.contains("tequila")
            || is_suspect_exe_name(&lower)
            || is_mandy_exe_name(&lower)
            || is_bogdy_exe_name(&lower))
}

pub fn is_vodka_process() -> bool {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .is_some_and(|n| is_vodka_exe_name(&n))
}

pub fn is_bogdy_process() -> bool {
    if is_launcher_process() {
        return false;
    }
    if std::env::var_os("BOGDY_GAME_DIR").is_some()
        || std::env::var_os("BOGDY_DATA_DIR").is_some()
        || std::env::var_os("BOGDY_CACHE_DIR").is_some()
    {
        return true;
    }
    std::env::current_exe()
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .is_some_and(|n| is_bogdy_exe_name(&n))
}

pub fn is_larp_process() -> bool {
    if is_launcher_process() || is_leila_process() || is_cnf_process() {
        return false;
    }
    if is_bogdy_process() {
        return true;
    }
    if std::env::var_os("LARP_GAME_DIR").is_some()
        || std::env::var_os("LARP_DATA_DIR").is_some()
        || std::env::var_os("LARP_CACHE_DIR").is_some()
        || std::env::var_os("LARP_SHADER_REPLACE").is_some()
    {
        return true;
    }
    std::env::current_exe()
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .is_some_and(|n| is_larp_exe_name(&n))
}

/// Keys owned by VIctory Bogdy's launcher / `ENV_AMD.ps1` / M0 Direct Play.
/// Preserved when already supplied in the environment so cache/data/game/shield paths are never clobbered.
const BOGDY_LAUNCHER_MANAGED_KEYS: &[&str] = &[
    "BOGDY_GAME_DIR",
    "BOGDY_DATA_DIR",
    "BOGDY_CACHE_DIR",
    "BOGDY_DLSS_PATH",
    "BOGDY_FSR_PATH",
    "BOGDY_XESS_PATH",
    "BOGDY_STREAMLINE_DIR",
    "BOGDY_SHADER_REPLACE",
    "BOGDY_MODS_DIR",
    "BOGDY_MNK_BINDINGS",
    "BOGDY_GPU_VENDOR",
    "BOGDY_RT",
    "BOGDY_RESOLUTION",
    "BOGDY_ULTRAWIDE",
    "BOGDY_HDR",
    "BOGDY_UPSCALER_SCALE_DEFAULT",
    "BOGDY_FRAME_GENERATION_DEFAULT",
    "BOGDY_FRAME_GENERATOR_START",
    "BOGDY_PROMPTS",
];

fn is_bogdy_launcher_managed_key(key: &str) -> bool {
    BOGDY_LAUNCHER_MANAGED_KEYS
        .iter()
        .any(|k| k.eq_ignore_ascii_case(key))
}

/// Translates a Larp/VODKA `LARP_*` switch key/value into VIctory Bogdy's verified `BOGDY_*`
/// environment key (matching `scripts\engine-switches.txt` in VIctory Bogdy V2.5.0).
/// Returns `None` for Larp-only switches that `victory-amd.exe` does not read.
pub fn larp_key_to_bogdy_key(
    larp_key: &str,
    val: &str,
    streamline_shield: bool,
) -> Option<(&'static str, String)> {
    match larp_key {
        "LARP_PIPELINE_WAIT_MS" => Some(("BOGDY_PIPELINE_WAIT_MS", val.to_owned())),
        "LARP_KEEP_DRAWN_PIPELINES" => Some(("BOGDY_KEEP_DRAWN_PIPELINES", val.to_owned())),
        "LARP_KEEP_WORLD_LOAD" => Some(("BOGDY_KEEP_WORLD_LOAD", val.to_owned())),
        "LARP_KEEP_GRAPHICS_PIPELINES" => Some(("BOGDY_KEEP_GRAPHICS_PIPELINES", val.to_owned())),
        "LARP_QUAD_PREWARM" => Some(("BOGDY_QUAD_PREWARM", val.to_owned())),
        "LARP_RESIDENCY_PRIORITY" => Some(("BOGDY_RESIDENCY_PRIORITY", val.to_owned())),
        "LARP_RESIDENCY_ALIAS_POOL" => Some(("BOGDY_RESIDENCY_ALIAS_POOL", val.to_owned())),
        "LARP_WAIT_SPIN_US" => Some(("BOGDY_WAIT_SPIN_US", val.to_owned())),
        "LARP_WEATHER_FIX" => Some(("BOGDY_WEATHER_FIX", val.to_owned())),
        "LARP_PRELOAD_THREADS" => Some(("BOGDY_PRELOAD_THREADS", val.to_owned())),
        "LARP_PIPELINE_HOLD_PRIORITY" => Some(("BOGDY_PIPELINE_HOLD_PRIORITY", val.to_owned())),
        "LARP_SUBRENDER_WORKERS" => Some(("BOGDY_SUBRENDER_WORKERS", val.to_owned())),
        "LARP_CORES" => Some(("BOGDY_CORES", val.to_owned())),
        "LARP_DSTORAGE_STAGING_MB" => Some(("BOGDY_DSTORAGE_STAGING_MB", val.to_owned())),
        "LARP_DSTORAGE_WORKERS" => Some(("BOGDY_DSTORAGE_WORKERS", val.to_owned())),
        "LARP_DSTORAGE_CACHE_GB" => Some(("BOGDY_DSTORAGE_CACHE_GB", val.to_owned())),
        "LARP_DSTORAGE_PRIORITY" => Some(("BOGDY_DSTORAGE_PRIORITY", val.to_owned())),
        "LARP_INFLATE_CACHE_MB" => Some(("BOGDY_INFLATE_CACHE_MB", val.to_owned())),
        "LARP_DSP_REVERB" => {
            if matches!(val.trim(), "0" | "off" | "false") {
                Some(("BOGDY_REVERB_BYPASS", "1".into()))
            } else {
                None
            }
        }
        "LARP_ALIAS_SHARE" => Some(("BOGDY_ALIAS_SHARE", val.to_owned())),
        "LARP_KEPT_MIPS_MB" => Some(("BOGDY_KEPT_MIPS_MB", val.to_owned())),
        "LARP_RT_POSITIONS_MB" => Some(("BOGDY_RT_POSITIONS_MB", val.to_owned())),
        "LARP_ONE_QUEUE" => Some(("BOGDY_ONE_QUEUE", val.to_owned())),
        "LARP_RT_WHOLE" => Some(("BOGDY_RT_WHOLE", val.to_owned())),
        "LARP_DLSS_PRESET" => Some(("BOGDY_DLSS_PRESET", val.to_owned())),
        "LARP_MIP_BIAS" => Some(("BOGDY_MIP_BIAS", val.to_owned())),
        "LARP_HOST_FLOAT" => Some(("BOGDY_HOST_FLOAT", val.to_owned())),
        "LARP_CVV" => Some(("BOGDY_CVV", val.to_owned())),
        "LARP_REFLEX" => Some(("BOGDY_REFLEX", val.to_owned())),
        "LARP_MFG_UNLOCKER" => (!streamline_shield)
            .then(|| ("BOGDY_MFG_UNLOCKER", val.to_owned())),
        "LARP_REFLEX2" | "LARP_LATEWARP" => (!streamline_shield)
            .then(|| ("BOGDY_FRAME_WARP", val.to_owned())),
        "LARP_FRAME_WARP_ORBIT" => (!streamline_shield)
            .then(|| ("BOGDY_FRAME_WARP_ORBIT", val.to_owned())),
        "LARP_FRAME_WARP_PITCH" => (!streamline_shield)
            .then(|| ("BOGDY_FRAME_WARP_PITCH", val.to_owned())),
        "LARP_UPSCALER" => Some(("BOGDY_UPSCALER", val.to_owned())),
        "LARP_FRAME_GENERATOR" => {
            if streamline_shield && val.eq_ignore_ascii_case("dlss") {
                Some(("BOGDY_FRAME_GENERATOR", "fsr".into()))
            } else {
                Some(("BOGDY_FRAME_GENERATOR", val.to_owned()))
            }
        }
        "LARP_TEXTURE_AT_CACHE" => Some(("BOGDY_TEXTURE_AT_CACHE", val.to_owned())),
        "LARP_DISPLAY_MODE" => Some(("BOGDY_DISPLAY_MODE", val.to_owned())),
        "LARP_BORDERLESS_COMPOSED" => Some(("BOGDY_BORDERLESS_COMPOSED", val.to_owned())),
        "LARP_BORDERLESS_EXACT" => Some(("BOGDY_BORDERLESS_EXACT", val.to_owned())),
        "LARP_NO_TEARING" => Some(("BOGDY_NO_TEARING", val.to_owned())),
        "LARP_STRETCH" => Some(("BOGDY_BORDERLESS_STRETCH", val.to_owned())),
        "LARP_HDR" => Some(("BOGDY_HDR", val.to_owned())),
        "LARP_PROMPTS" => Some(("BOGDY_PROMPTS", val.to_owned())),
        "LARP_FG_PACE_MADE" => Some(("BOGDY_FG_PACE_MADE", val.to_owned())),
        "LARP_DS_TRIGGERS" => Some(("BOGDY_DS_TRIGGERS", val.to_owned())),
        "LARP_PERF_OVERLAY" => Some(("BOGDY_PERF_OVERLAY", val.to_owned())),
        "LARP_HIDE_PIPELINE_BANNER" => Some(("BOGDY_HIDE_PIPELINE_BANNER", val.to_owned())),
        "LARP_VSYNC" => Some(("BOGDY_VSYNC", val.to_owned())),
        "LARP_ASYNC_COMPUTE" => Some(("BOGDY_ASYNC_COMPUTE", val.to_owned())),
        "LARP_FILLED_LEVELS" => Some(("BOGDY_FILLED_LEVELS", val.to_owned())),
        "LARP_RT_FAST_TRACE" => Some(("BOGDY_RT_FAST_TRACE", val.to_owned())),
        "LARP_DEFER_LISTS" => Some(("BOGDY_DEFER_LISTS", val.to_owned())),
        "LARP_SEND_AS_PREPARED" => Some(("BOGDY_SEND_AS_PREPARED", val.to_owned())),
        "LARP_THIN_THREADS" => Some(("BOGDY_THIN_THREADS", val.to_owned())),
        "LARP_DRIVER_CACHE_TRIM" => Some(("BOGDY_DRIVER_CACHE_TRIM", val.to_owned())),
        "LARP_OPT_FEED_UNLOCKED" => Some(("BOGDY_OPT_FEED_UNLOCKED", val.to_owned())),
        "LARP_WAIT_PIPELINES" => Some(("BOGDY_WAIT_PIPELINES", val.to_owned())),
        "LARP_PIPELINE_WORKERS" => Some(("BOGDY_PIPELINE_WORKERS", val.to_owned())),
        "LARP_IN_WORLD_PIPELINE_WORKERS" => {
            Some(("BOGDY_IN_WORLD_PIPELINE_WORKERS", val.to_owned()))
        }
        "LARP_DLSS_INT8" => Some(("BOGDY_DLSS_INT8", val.to_owned())),
        "LARP_STREAMLINE_DIR" => (!streamline_shield)
            .then(|| ("BOGDY_STREAMLINE_DIR", val.to_owned())),
        "LARP_DLSS_PATH" => Some(("BOGDY_DLSS_PATH", val.to_owned())),
        "LARP_RESOLUTION" => Some(("BOGDY_RESOLUTION", val.to_owned())),
        _ => None,
    }
}

/// Resolves the empty Streamline crash-shield directory for a VIctory Bogdy root.
/// Prefers `<parent>\no-streamline` (e.g. `D:\VIctoryBogdy\no-streamline`) if present,
/// otherwise `<bogdy_root>\M0ModMenu\no-streamline`.
pub fn resolve_bogdy_no_streamline_dir(bogdy_root: &Path) -> PathBuf {
    if let Some(parent) = bogdy_root.parent() {
        let shared = parent.join("no-streamline");
        if shared.is_dir() {
            return shared;
        }
    }
    bogdy_root.join("M0ModMenu").join("no-streamline")
}

/// Resolves the clean 6-DLL NVIDIA VODKA Streamline runtime directory (`streamline-nv`)
/// for VIctory Bogdy (contains `sl.interposer.dll`, `sl.common.dll`, `sl.dlss_g.dll`,
/// `sl.reflex.dll`, `sl.pcl.dll`, `nvngx_dlssg.dll` — explicitly without `sl.dlss.dll`).
pub fn resolve_bogdy_vodka_streamline_dir(bogdy_root: &Path) -> PathBuf {
    bogdy_root.join("M0ModMenu").join("streamline-nv")
}

/// Keys owned by `vodka-launcher.exe` (`MANAGED_LARP_ENV_KEYS`). M0 preserves values already
/// supplied by the VODKA launcher instead of overwriting or stripping them at runtime.
const VODKA_LAUNCHER_MANAGED_KEYS: &[&str] = &[
    "LARP_GAME_DIR",
    "LARP_DATA_DIR",
    "LARP_CACHE_DIR",
    "LARP_SHADER_REPLACE",
    "LARP_DLSS_PATH",
    "LARP_FSR_PATH",
    "LARP_XESS_PATH",
    "LARP_STREAMLINE_DIR",
    "LARP_MFG_UNLOCKER",
    "LARP_OVERLAY_THEME",
    "LARP_DLSS_PRESET",
    "LARP_SUBRENDER_WORKERS",
    "LARP_LAZY_PIPELINES",
    "LARP_ULTRAWIDE",
    "LARP_NO_TEARING",
    "LARP_VSYNC",
    "LARP_ASYNC_COMPUTE",
    "LARP_HIDE_PIPELINE_BANNER",
    "LARP_RT",
    "LARP_PERF_OVERLAY",
    "LARP_WEATHER_FIX",
    "LARP_MIP_BIAS",
    "LARP_KEPT_MIPS_MB",
    "LARP_DSTORAGE_CACHE_GB",
    "LARP_DS_TRIGGERS",
    "LARP_DLSS_INT8_FG",
    "LARP_RAIN_FIX",
    "LARP_OVERLAY_OPACITY",
    "LARP_NO_LETTERBOX",
    "LARP_MODS_DIR_ONLY",
    "LARP_FRAME_PACING",
    "LARP_COLOR_FILTER",
    "LARP_PANEL_POSITION",
    "LARP_MENU_SCALE",
    "LARP_PANEL_KEY",
];

fn is_vodka_launcher_managed_key(key: &str) -> bool {
    VODKA_LAUNCHER_MANAGED_KEYS
        .iter()
        .any(|k| k.eq_ignore_ascii_case(key))
}

/// Detects the current console tier (`series-x` or `series-s`) from `larp.exe`'s CLI args.
pub fn current_console_tier() -> &'static str {
    let mut args = std::env::args();
    while let Some(arg) = args.next() {
        if arg.eq_ignore_ascii_case("--console")
            && let Some(val) = args.next()
        {
            if val.trim().eq_ignore_ascii_case("series-s") {
                return "series-s";
            }
            if val.trim().eq_ignore_ascii_case("series-x") {
                return "series-x";
            }
        } else if let Some(val) = arg.strip_prefix("--console=") {
            if val.trim().eq_ignore_ascii_case("series-s") {
                return "series-s";
            }
            if val.trim().eq_ignore_ascii_case("series-x") {
                return "series-x";
            }
        }
    }
    "series-x"
}

pub fn resolve_options_ini_path() -> PathBuf {
    resolve_larp_root().join("options.ini")
}

pub fn resolve_larp_settings_ini_path() -> PathBuf {
    if is_bogdy_process() {
        if let Ok(data) = std::env::var("BOGDY_DATA_DIR") {
            let t = data.trim();
            if !t.is_empty() {
                return PathBuf::from(t).join("7952987A").join("settings.ini");
            }
        }
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            return PathBuf::from(local)
                .join("VIctoryBogdy")
                .join("data")
                .join("7952987A")
                .join("settings.ini");
        }
    }
    if let Ok(data) = std::env::var("LARP_DATA_DIR") {
        let t = data.trim();
        if !t.is_empty() {
            return PathBuf::from(t).join("7952987A").join("settings.ini");
        }
    }
    let root = resolve_larp_root();
    let portable = root
        .join("data")
        .join("7952987A")
        .join("settings.ini");
    if is_vodka_process() && !portable.is_file() {
        if let Some(cfg_data_ini) = resolve_vodka_data_dir_from_launcher_config(&root)
            .map(|d| d.join("7952987A").join("settings.ini"))
            .filter(|p| p.is_file())
        {
            return cfg_data_ini;
        }
        if let Some(sibling) = root.parent().map(|p| {
            p.join("app.skuza.vodka")
                .join("data")
                .join("7952987A")
                .join("settings.ini")
        }) && sibling.is_file()
        {
            return sibling;
        }
        if let Some(appdata) = std::env::var_os("APPDATA") {
            let vodka_appdata = PathBuf::from(appdata)
                .join("app.skuza.vodka")
                .join("data")
                .join("7952987A")
                .join("settings.ini");
            if vodka_appdata.is_file() {
                return vodka_appdata;
            }
        }
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            return PathBuf::from(local)
                .join("larp")
                .join("data")
                .join("7952987A")
                .join("settings.ini");
        }
    }
    portable
}

/// Parses Larp's `frame_generation` value (`off`, `2x`, `3x`, `4x`, `5x`, `6x`, `1`..`6`, etc.).
/// Note: in Larp `v1.1.10+` / `v1.1.12`, RTX 50 Blackwell supports native `2x`–`6x` MFG!
pub fn parse_larp_fg_value(raw: &str) -> Option<u32> {
    let t = raw.trim().to_ascii_lowercase();
    if t.is_empty() || matches!(t.as_str(), "off" | "0" | "none" | "false" | "default") {
        return None;
    }
    if let Some(prefix) = t.strip_suffix('x')
        && let Ok(n) = prefix.trim().parse::<u32>()
    {
        return (n >= 2).then_some(n.min(6));
    }
    if let Ok(n) = t.parse::<u32>() {
        return match n {
            1 => Some(2),
            2 => Some(2),
            3 => Some(3),
            4 => Some(4),
            5 => Some(5),
            6 => Some(6),
            _ => None,
        };
    }
    None
}

/// Live Larp native F10 Frame Generation state resolved from `LARP_FRAME_GENERATION` env var
/// and `Larp\data\7952987A\settings.ini`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LarpFgLiveState {
    /// Larp F10 Frame Generation is actively ON (`2..=6`).
    Active(u32),
    /// `settings.ini` (or `LARP_FRAME_GENERATION`) explicitly has Frame Generation OFF (`off`/`default`/`0`).
    ExplicitlyOff,
    /// `settings.ini` does not exist yet (e.g. fresh install before first launch or unit tests).
    Unknown,
}

struct LiveFgCache {
    last_check: Instant,
    last_mtime: Option<SystemTime>,
    last_len: Option<u64>,
    cached_exists: bool,
    cached_mult: Option<u32>,
    cached_gen: Option<String>,
}

static LIVE_FG_CACHE: OnceLock<Mutex<LiveFgCache>> = OnceLock::new();

fn read_fg_from_settings_ini(path: &Path) -> (bool, Option<u32>, Option<String>) {
    let Ok(text) = std::fs::read_to_string(path) else {
        return (false, None, None);
    };
    let mut found_mult: Option<String> = None;
    let mut found_gen: Option<String> = None;
    for line in text.lines() {
        let t = line.trim();
        if t.is_empty() || t.starts_with(';') || t.starts_with('#') || t.starts_with('[') {
            continue;
        }
        if let Some((k, v)) = t.split_once('=') {
            let clean = v.split([';', '#']).next().unwrap_or("").trim();
            if k.trim().eq_ignore_ascii_case("frame_generation") {
                found_mult = Some(clean.to_owned());
            } else if k.trim().eq_ignore_ascii_case("frame_generator")
                && !clean.is_empty()
                && !clean.eq_ignore_ascii_case("default")
            {
                found_gen = Some(clean.to_ascii_uppercase());
            }
        }
    }
    (true, found_mult.as_deref().and_then(parse_larp_fg_value), found_gen)
}

fn refresh_fg_cache() -> (bool, Option<u32>, Option<String>) {
    let cache = LIVE_FG_CACHE.get_or_init(|| {
        Mutex::new(LiveFgCache {
            last_check: Instant::now() - Duration::from_secs(5),
            last_mtime: None,
            last_len: None,
            cached_exists: false,
            cached_mult: None,
            cached_gen: None,
        })
    });
    let Ok(mut c) = cache.lock() else {
        return (false, None, None);
    };
    if c.last_check.elapsed() < Duration::from_millis(250) {
        return (c.cached_exists, c.cached_mult, c.cached_gen.clone());
    }
    c.last_check = Instant::now();
    let path = resolve_larp_settings_ini_path();
    let meta = std::fs::metadata(&path).ok();
    let mtime = meta.as_ref().and_then(|m| m.modified().ok());
    let len = meta.as_ref().map(|m| m.len());
    if mtime != c.last_mtime || len != c.last_len || (mtime.is_none() && c.cached_exists) {
        c.last_mtime = mtime;
        c.last_len = len;
        let (exists, m, g) = read_fg_from_settings_ini(&path);
        c.cached_exists = exists;
        c.cached_mult = m;
        c.cached_gen = g;
    }
    (c.cached_exists, c.cached_mult, c.cached_gen.clone())
}

/// Returns the authoritative live Larp F10 Frame Generation state so toggling Frame Generation
/// OFF in Larp's F10 menu unlocks M0's built-in DLSS 5 Frame Gen immediately (never shadowed by
/// a stale `f10_picture_target` in `M0Config.ini`).
pub fn live_framegen_state() -> LarpFgLiveState {
    for env_key in ["BOGDY_FRAME_GENERATION", "LARP_FRAME_GENERATION"] {
        if let Ok(env_val) = std::env::var(env_key) {
            let trimmed = env_val.trim();
            if !trimmed.is_empty() {
                return match parse_larp_fg_value(trimmed) {
                    Some(m) => LarpFgLiveState::Active(m),
                    None => LarpFgLiveState::ExplicitlyOff,
                };
            }
        }
    }
    let (exists, mult, _) = refresh_fg_cache();
    if let Some(m) = mult {
        LarpFgLiveState::Active(m)
    } else if exists {
        LarpFgLiveState::ExplicitlyOff
    } else {
        LarpFgLiveState::Unknown
    }
}

/// Returns `Some(2..=6)` when DLSS/FSR/MFG Frame Generation is currently active in Larp,
/// checking BOTH `LARP_FRAME_GENERATION` env var AND live `data\7952987A\settings.ini`
/// (throttled to 250ms via file mtime so toggling Frame Gen live in F10 updates UI immediately!).
pub fn active_framegen_multiplier() -> Option<u32> {
    match live_framegen_state() {
        LarpFgLiveState::Active(m) => Some(m),
        LarpFgLiveState::ExplicitlyOff | LarpFgLiveState::Unknown => None,
    }
}

pub fn active_frame_generator_name() -> Option<String> {
    for env_key in ["BOGDY_FRAME_GENERATOR", "LARP_FRAME_GENERATOR"] {
        if let Ok(env_val) = std::env::var(env_key) {
            let trimmed = env_val.trim();
            if !trimmed.is_empty() && !trimmed.eq_ignore_ascii_case("default") {
                return Some(trimmed.to_ascii_uppercase());
            }
        }
    }
    refresh_fg_cache().2
}

pub fn is_framegen_active() -> bool {
    active_framegen_multiplier().is_some()
}

/// Immediately invalidates the 1-second `settings.ini` FG cache so UI/engine locks react in 0 ms
/// after M0 writes `settings.ini` (`sync_f10_settings_ini_at`, `set_larp_f10_framegen_off_at`, etc.).
pub fn invalidate_fg_cache() {
    if let Some(cache) = LIVE_FG_CACHE.get()
        && let Ok(mut c) = cache.lock()
    {
        c.last_check = Instant::now() - Duration::from_secs(5);
        c.last_mtime = None;
        c.last_len = None;
    }
}

/// Disables Larp native F10 Frame Generation (`frame_generation = off` in `settings.ini`)
/// and clears `LARP_FRAME_GENERATION` if set, unlocking M0's built-in DLSS 5 Frame Gen cleanly.
pub fn set_larp_f10_framegen_off_at(path: &Path) -> Result<String, String> {
    let existing = match std::fs::read_to_string(path) {
        Ok(s) => s,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(format!("read settings.ini failed: {e}")),
    };
    let mut lines: Vec<String> = existing.lines().map(str::to_owned).collect();
    let target_section = if lines
        .iter()
        .any(|l| l.trim().eq_ignore_ascii_case("[picture]"))
    {
        Some("picture")
    } else {
        None
    };
    upsert_ini_key(&mut lines, target_section, "frame_generation", "off");
    let mut out = lines.join("\n");
    out.push('\n');
    atomic_write_text(path, &out).map_err(|e| format!("write settings.ini failed: {e}"))?;
    let had_env = [
        "BOGDY_FRAME_GENERATION_DEFAULT",
        "BOGDY_FRAME_GENERATION",
        "LARP_FRAME_GENERATION",
    ]
    .into_iter()
    .any(|k| {
        std::env::var(k)
            .ok()
            .as_deref()
            .and_then(parse_larp_fg_value)
            .is_some()
    });
    remove_env_var("LARP_FRAME_GENERATION");
    remove_env_var("BOGDY_FRAME_GENERATION");
    remove_env_var("BOGDY_FRAME_GENERATION_DEFAULT");
    invalidate_fg_cache();
    Ok(if had_env {
        "Larp F10 Frame Gen set OFF — DLSS 5 FG unlocked (also press F10 -> Frame Generation -> Off if live!)".into()
    } else {
        "Larp F10 Frame Gen set OFF — DLSS 5 FG is now unlocked!".into()
    })
}

pub fn set_larp_f10_framegen_off() -> Result<String, String> {
    let path = resolve_larp_settings_ini_path();
    set_larp_f10_framegen_off_at(&path)
}

/// Immediately enforces game-side Streamline FG & Reflex exclusion in the live process
/// environment whenever `[DLSS5]` Frame Generation is enabled (`dlss5_enabled && dlss5_fg_mult >= 2`).
/// Never sets `LARP_FRAME_GENERATION` in the environment (VODKA/Larp locks the F10 menu row as
/// immutable `[environment]` for the entire session if present); `settings.ini` handles FG off.
pub fn enforce_live_dlss5_fg_exclusion(cfg: &BoostConfig, hw: &HardwareProfile) {
    if !is_larp_process() || !hw.is_nvidia {
        return;
    }
    let bogdy = is_bogdy_process();
    if std::env::var("LARP_FRAME_GENERATION").is_ok_and(|v| v.eq_ignore_ascii_case("off")) {
        remove_env_var("LARP_FRAME_GENERATION");
        invalidate_fg_cache();
    }
    if std::env::var("BOGDY_FRAME_GENERATION").is_ok_and(|v| v.eq_ignore_ascii_case("off")) {
        remove_env_var("BOGDY_FRAME_GENERATION");
        invalidate_fg_cache();
    }
    if cfg.dlss5_enabled && cfg.dlss5_fg_mult >= 2 {
        if bogdy {
            set_env_var("BOGDY_REFLEX", "0");
            set_env_var("BOGDY_MFG_UNLOCKER", "0");
        } else {
            set_env_var("LARP_REFLEX", "0");
            set_env_var("LARP_REFLEX_SLEEP", "0");
            set_env_var("LARP_SL_REFLEX_SLEEP", "0");
            set_env_var("LARP_REFLEX_CPU_SLEEP", "never");
            set_env_var("LARP_MFG_UNLOCKER", "0");
        }
        invalidate_fg_cache();
    } else if cfg.reflex_mode != ReflexMode::Off {
        if bogdy && std::env::var("BOGDY_REFLEX").is_ok_and(|v| v == "0") {
            remove_env_var("BOGDY_REFLEX");
            invalidate_fg_cache();
        } else if !bogdy && std::env::var("LARP_REFLEX").is_ok_and(|v| v == "0") {
            remove_env_var("LARP_REFLEX");
            invalidate_fg_cache();
        }
    }
}

/// Builds the real `LARP_*` environment switch plan for Phase B pre-device injection.
pub fn build_switch_plan(cfg: &BoostConfig, hw: &HardwareProfile) -> Vec<(&'static str, String)> {
    let mut plan: Vec<(&'static str, String)> = Vec::with_capacity(20);
    if cfg.is_stock_clean() {
        return plan;
    }

    // Graphics pipeline stutter cap (`crates/larp-gpu/src/pipeline/make.rs:355`)
    if cfg.pipeline_wait_ms > 0 {
        plan.push(("LARP_PIPELINE_WAIT_MS", cfg.pipeline_wait_ms.to_string()));
    }
    if !cfg.keep_drawn_pipelines {
        plan.push(("LARP_KEEP_DRAWN_PIPELINES", "0".into()));
    }
    if cfg.keep_world_load {
        plan.push(("LARP_KEEP_WORLD_LOAD", "1".into()));
    }
    let allow_keep_gfx_pso = cfg.keep_graphics_pipelines
        && (hw.total_ram_mb == 0
            || hw.total_ram_mb >= HardwareProfile::KEEP_GRAPHICS_PIPELINES_MIN_RAM_MB);
    if allow_keep_gfx_pso {
        plan.push(("LARP_KEEP_GRAPHICS_PIPELINES", "1".into()));
    }
    if cfg.quad_prewarm {
        plan.push(("LARP_QUAD_PREWARM", "1".into()));
    }
    // Compute effective VRAM alias sharing first so `LARP_RESIDENCY_ALIAS_POOL` is NEVER forced
    // unless Shared alias pooling is actually active (forcing alias pool on Auto/Dedicated causes
    // LarpCity to evict/downgrade high-res textures down to low-res mips!).
    let eff_alias = if cfg.dlss5_enabled
        && (hw.is_amd || (hw.vram_mb > 0 && hw.vram_mb <= 12_288))
    {
        crate::config::AliasShareMode::Shared
    } else if cfg.dlss5_enabled && hw.vram_mb <= 18_432 {
        // Leave unset (Auto) on <=18 GiB GPUs with external DLSS 5 so the separate 2-3.5 GB worker
        // device stays under the ~15 GB WDDM budget without triggering LARP_RESIDENCY_ALIAS_POOL=1.
        crate::config::AliasShareMode::Auto
    } else if cfg.auto_vram_tuning {
        hw.recommended_alias_share()
    } else {
        cfg.alias_share
    };
    if cfg.residency_priority {
        plan.push(("LARP_RESIDENCY_PRIORITY", "1".into()));
        if eff_alias == crate::config::AliasShareMode::Shared {
            plan.push(("LARP_RESIDENCY_ALIAS_POOL", "1".into()));
        }
    }
    if cfg.wait_spin_us > 0 {
        let eff_wait_spin = if cfg.dlss5_enabled && hw.logical_cpus > 0 && hw.logical_cpus <= 12 {
            cfg.wait_spin_us.min(10)
        } else {
            cfg.wait_spin_us
        };
        if eff_wait_spin > 0 {
            plan.push(("LARP_WAIT_SPIN_US", eff_wait_spin.to_string()));
        }
    }
    if cfg.weather_fix {
        plan.push(("LARP_WEATHER_FIX", "1".into()));
    }
    if let Some(v) = cfg.descriptor_stripes.env_val() {
        plan.push(("LARP_DESCRIPTOR_STRIPES", v.to_owned()));
    }
    // Background shader compiler threads (`make.rs`) — leave unset on Auto so Larp uses
    // smart CPU+RAM scaling (100% logical cores on menu hold, 75% in-world!)
    if let Some(v) = cfg.preload_threads.env_val() {
        plan.push(("LARP_PRELOAD_THREADS", v.to_owned()));
    }
    if let Some(v) = cfg.pipeline_hold_prio.env_val() {
        plan.push(("LARP_PIPELINE_HOLD_PRIORITY", v.to_owned()));
    }
    if let Some(v) = cfg.subrender_workers.env_val() {
        plan.push(("LARP_SUBRENDER_WORKERS", v.to_owned()));
    }
    plan.push(("LARP_CORES", cfg.cores_mode.env_val().to_owned()));
    // DirectStorage NVMe staging buffer (`dstorage.rs:236`) & cache cap (`store.rs:129`)
    let eff_ds_staging =
        if (cfg.auto_vram_tuning || cfg.dlss5_enabled) && (hw.is_amd || hw.logical_cpus <= 12) {
            cfg.dstorage_staging_mb.min(64)
        } else {
            cfg.dstorage_staging_mb
        };
    plan.push(("LARP_DSTORAGE_STAGING_MB", eff_ds_staging.to_string()));
    if cfg.dstorage_workers > 0 {
        plan.push(("LARP_DSTORAGE_WORKERS", cfg.dstorage_workers.to_string()));
    }
    plan.push(("LARP_DSTORAGE_CACHE_GB", cfg.dstorage_cache_gb.to_string()));

    // Native XMA audio thread priority (`audio.rs`) + APU working-set RAM lock (`LARP_AUDIO_LOCK`)
    if cfg.audio_guard_xma {
        plan.push(("LARP_XMA_PRIORITY", "2".into()));
        plan.push(("LARP_AUDIO_LOCK", "1".into()));
    }
    // LarpCity v1.2.6-rc.2+: optional CPU convolution reverb bypass (`LARP_DSP_REVERB=0`) for audio stutter testing
    if cfg.dsp_reverb_bypass {
        plan.push(("LARP_DSP_REVERB", "0".into()));
    }

    // VRAM alias pool sharing (`cardmem.rs:255`) & kept mip cap (`LARP_KEPT_MIPS_MB`).
    // Leave unset (`Auto`) unless explicitly Shared or Dedicated so LarpCity keeps high-res mips resident.
    if let Some(v) = eff_alias.env_val() {
        plan.push(("LARP_ALIAS_SHARE", v.to_owned()));
    }
    let eff_kept_mips = if cfg.auto_vram_tuning {
        hw.recommended_kept_mips_mb()
    } else {
        cfg.kept_mips_mb
    };
    if eff_kept_mips > 0 {
        plan.push(("LARP_KEPT_MIPS_MB", eff_kept_mips.to_string()));
    }

    // DXR Ray-Tracing triangle positions sparse pool (`rt.rs:112`, up to 4095 MiB)
    let eff_rt_pos = if cfg.auto_vram_tuning {
        hw.recommended_rt_positions_mb()
    } else {
        cfg.rt_positions_mb
    };
    if eff_rt_pos > 0 {
        plan.push(("LARP_RT_POSITIONS_MB", eff_rt_pos.to_string()));
    }
    if cfg.amd_crash_shield {
        plan.push(("LARP_ONE_QUEUE", "1".into()));
        plan.push(("LARP_RT_WHOLE", "1".into()));
    }
    if cfg.memory_orphans {
        plan.push(("LARP_MEMORY_ORPHANS", "1".into()));
    }

    let reflex2_on = hw.is_nvidia
        && hw.supports_reflex2()
        && cfg.reflex_mode == ReflexMode::Reflex2FrameWarp;

    // Strictly vendor-safe NVIDIA switches (NEVER emitted on AMD Radeon or Intel Arc GPUs!)
    if hw.supports_dlss()
        && let Some(preset) = cfg.dlss_preset.env_val_opt()
    {
        plan.push(("LARP_DLSS_PRESET", preset.to_owned()));
    }
    if cfg.ultra_rt_visuals {
        plan.push(("LARP_MIP_BIAS", "-0.5".into()));
    }
    let dlss5_no_f10_fg = hw.is_nvidia && cfg.f10_picture_target.is_dlss5_no_fg();
    let dlss5_fg_active = hw.is_nvidia && cfg.dlss5_enabled && cfg.dlss5_fg_mult >= 2;
    let dlss5_excludes_larp_fg = dlss5_no_f10_fg || dlss5_fg_active;
    if hw.is_nvidia {
        // Larp v1.3.1 opt-in native NVIDIA float forms (FMax/FMin, med3 clamp, legacy_mul)
        if cfg.host_float_fast {
            plan.push(("LARP_HOST_FLOAT", "1".into()));
        }
        // Larp v1.3.1 opt-in NVAPI CPU-Visible VRAM (ReBAR GPUs without D3D12 GPU_UPLOAD)
        if cfg.nvapi_cvv {
            plan.push(("LARP_CVV", "1".into()));
        }
        if let Some(v) = cfg.nvidia_shadow_replace.env_val() {
            plan.push(("LARP_NVIDIA_SHADOW_REPLACE", v.to_owned()));
        }
        if !cfg.reflex_sleep || dlss5_fg_active {
            plan.push(("LARP_REFLEX_SLEEP", "0".into()));
            plan.push(("LARP_SL_REFLEX_SLEEP", "0".into()));
            plan.push(("LARP_REFLEX_CPU_SLEEP", "never".into()));
        }
        if reflex2_on {
            plan.push(("LARP_FG_BACKEND", "streamline".into()));
            plan.push(("LARP_REFLEX2", "1".into()));
            plan.push(("LARP_LATEWARP", "1".into()));
            if !cfg.reflex2_allow_fg {
                // Keep F10 `Frame generation` editable (`settings.ini` sets `frame_generation = off`);
                // never inject `LARP_FRAME_GENERATION=off` into env or VODKA/Larp locks F10 all session.
                plan.push(("LARP_MFG_UNLOCKER", "0".into()));
            } else if cfg.mfg_unlocker && hw.gpu_arch == crate::config::GpuArch::NvidiaAda && cfg.dlss5_enabled {
                // VODKA v0.8.0+: RTX 40 + openNR keeps native 2x DLSS FG without MFGUnlocker (which pauses openNR at 3x/4x).
                plan.push(("LARP_MFG_UNLOCKER", "0".into()));
            } else if cfg.mfg_unlocker && hw.gpu_arch != crate::config::GpuArch::NvidiaBlackwell {
                plan.push(("LARP_MFG_UNLOCKER", "1".into()));
            }
            if cfg.reflex2_anti_smear {
                plan.push(("LARP_FRAME_WARP_ORBIT", "0".into()));
                plan.push(("LARP_FRAME_WARP_PITCH", "0".into()));
            }
            let ahead_env = if cfg.reflex2_draw_ahead_pct == 0 {
                "0".to_owned()
            } else {
                format!("{:.1}", (cfg.reflex2_draw_ahead_pct.min(200) as f32) / 100.0)
            };
            plan.push(("LARP_FRAME_WARP_AHEAD", ahead_env));
            if std::env::var_os("LARP_STREAMLINE_DIR").is_none() {
                let sl_dir = resolve_streamline_dir_for_root(&resolve_larp_root());
                if sl_dir.join("sl.interposer.dll").is_file() {
                    plan.push((
                        "LARP_STREAMLINE_DIR",
                        sl_dir.to_string_lossy().into_owned(),
                    ));
                }
            }
        } else {
            if cfg.reflex_mode == ReflexMode::Off || dlss5_fg_active {
                plan.push(("LARP_REFLEX", "0".into()));
            }
            if dlss5_excludes_larp_fg {
                // Separate DLSS 5 Neural preset or active DLSS 5 FG: disable MFG Unlocker here and
                // rely on `settings.ini` (`frame_generation = off`) instead of `LARP_FRAME_GENERATION=off`
                // so VODKA/Larp F10 stays live-editable instead of locked to `[environment]`.
                plan.push(("LARP_MFG_UNLOCKER", "0".into()));
            } else if cfg.mfg_unlocker && hw.gpu_arch == crate::config::GpuArch::NvidiaAda && cfg.dlss5_enabled {
                // VODKA v0.8.0+: RTX 40 + openNR keeps native 2x DLSS FG without MFGUnlocker (which pauses openNR at 3x/4x).
                plan.push(("LARP_MFG_UNLOCKER", "0".into()));
            } else if cfg.mfg_unlocker && hw.gpu_arch != crate::config::GpuArch::NvidiaBlackwell {
                // Larp v1.2.4 built-in native Ada MFG Unlocker (unlocks 2x-6x DLSS MFG on RTX 40 with zero external DLLs;
                // Blackwell RTX 50 already supports native 2x-6x MFG so never inject unnecessarily there).
                plan.push(("LARP_MFG_UNLOCKER", "1".into()));
            }
        }
    }
    // Strictly vendor-safe AMD Radeon & universal FSR / DittoSR / MVFG switches
    if let Some(v) = cfg.upscaler_choice.env_val() {
        if v != "dlss" || hw.supports_dlss() {
            plan.push(("LARP_UPSCALER", v.to_owned()));
        }
    }
    if (!reflex2_on || cfg.reflex2_allow_fg)
        && !dlss5_excludes_larp_fg
        && let Some(v) = cfg.frame_generator_choice.env_val()
    {
        if v != "dlss" || hw.supports_dlss_fg() {
            plan.push(("LARP_FRAME_GENERATOR", v.to_owned()));
        }
    }
    if !cfg.fsr_auto_exposure {
        plan.push(("LARP_FSR_AUTO_EXPOSURE", "0".into()));
    }
    let fsr_fg_applicable = hw.is_amd
        || cfg.frame_generator_choice == crate::config::FrameGeneratorChoiceMode::Fsr;
    if fsr_fg_applicable && let Some(v) = cfg.fsr_fg_version.env_val() {
        plan.push(("LARP_FSR_FG_VERSION", v.to_owned()));
    }
    if hw.is_amd {
        if cfg.amd_antilag2 {
            plan.push(("LARP_ANTILAG2", "1".into()));
        }
        if cfg.amd_inline_small_copies {
            plan.push(("LARP_INLINE_SMALL_COPIES", "1".into()));
        }
    }
    if cfg.keep_game_taa {
        plan.push(("LARP_KEEP_GAME_TAA", "1".into()));
    }
    if cfg.texture_at_cache {
        plan.push(("LARP_TEXTURE_AT_CACHE", "1".into()));
    }
    if cfg.copy_memo {
        plan.push(("LARP_COPY_MEMO", "1".into()));
    }

    // Display, Borderless Flip, Tearing, Aspect Stretch, HDR10, Prompts, Mouse Camera, Keyboard Driving, HUDLESS FG, Pacing, DualSense, Trainer
    plan.push((
        "LARP_DISPLAY_MODE",
        cfg.display_mode.env_val().to_owned(),
    ));
    match cfg.borderless_flip {
        crate::config::BorderlessFlipMode::Auto => {}
        crate::config::BorderlessFlipMode::ComposedDsc => {
            plan.push(("LARP_BORDERLESS_COMPOSED", "1".into()));
        }
        crate::config::BorderlessFlipMode::ExactVrr => {
            plan.push(("LARP_BORDERLESS_EXACT", "1".into()));
        }
    }
    if cfg.no_tearing {
        plan.push(("LARP_NO_TEARING", "1".into()));
    }
    if cfg.stretch_aspect {
        plan.push(("LARP_STRETCH", "1".into()));
    }
    if cfg.hdr_enabled {
        plan.push(("LARP_HDR", "1".into()));
        plan.push(("DARNER_HDR", "1".into()));
    }
    if cfg.prompts_mode != crate::config::PromptsModeOpt::Auto {
        plan.push(("LARP_PROMPTS", cfg.prompts_mode.env_val().to_owned()));
    }
    if let Some(v) = cfg.mouse_camera.env_val() {
        plan.push(("LARP_MOUSE_CAMERA", v.to_owned()));
    }
    if cfg.keyboard_driving {
        plan.push(("LARP_KEYBOARD_DRIVING", "1".into()));
    }
    if cfg.flight_mouse {
        plan.push(("LARP_FLIGHT_MOUSE", "1".into()));
    }
    if !cfg.fg_hudless {
        plan.push(("LARP_FG_HUDLESS", "0".into()));
    }
    if !cfg.fg_pace_made {
        plan.push(("LARP_FG_PACE_MADE", "0".into()));
    }
    if cfg.even_pacing {
        plan.push(("LARP_EVEN_PACING", "1".into()));
    }
    plan.push(("LARP_DS_TRIGGERS", u8::from(cfg.ds_triggers).to_string()));
    if cfg.trainer_compat {
        plan.push(("LARP_TRAINER", "1".into()));
    }
    if cfg.larp_perf_overlay_boot {
        plan.push(("LARP_PERF_OVERLAY", "1".into()));
    }

    // Golden Hour v0.6.8 / Frontier opt-out & RR switches (default ON => unset except RR_RAW=1)
    if !cfg.gh_rr_raw {
        plan.push(("LARP_RR_RAW", "0".into()));
    } else if hw.is_nvidia && cfg.vodka_ray_reconstruction {
        plan.push(("LARP_RR_RAW", "1".into()));
    }
    if !cfg.gh_rr_coat {
        plan.push(("LARP_RR_COAT", "0".into()));
    }
    if !cfg.gh_rt_gi_ultra {
        plan.push(("LARP_RT_GI_ULTRA", "0".into()));
    }
    if !cfg.gh_skip_aim_prefetch {
        plan.push(("LARP_SKIP_AIM_PREFETCH", "0".into()));
    }
    if !cfg.gh_wave_folded {
        plan.push(("LARP_WAVE_FOLDED", "0".into()));
    }
    if !cfg.gh_d16_bias {
        plan.push(("LARP_D16_BIAS", "0".into()));
    }
    if !cfg.gh_record_room {
        plan.push(("LARP_RECORD_ROOM", "0".into()));
    }
    if !cfg.gh_native_menu {
        plan.push(("LARP_NATIVE_MENU", "0".into()));
    }

    plan
}

/// Clears stale Golden Hour / Frontier `LARP_*` overrides from the process environment so
/// toggling switches back to `true` (or switching to Stock Clean) removes leftover `"0"` values.
pub fn cleanup_golden_hour_env(cfg: &BoostConfig, hw: &HardwareProfile) {
    if cfg.is_stock_clean() {
        for k in [
            "LARP_RR_RAW",
            "LARP_RR_COAT",
            "LARP_RT_GI_ULTRA",
            "LARP_SKIP_AIM_PREFETCH",
            "LARP_WAVE_FOLDED",
            "LARP_D16_BIAS",
            "LARP_RECORD_ROOM",
            "LARP_NATIVE_MENU",
        ] {
            remove_env_var(k);
        }
        return;
    }
    if cfg.gh_rr_raw && !(hw.is_nvidia && cfg.vodka_ray_reconstruction) {
        remove_env_var("LARP_RR_RAW");
    }
    if cfg.gh_rr_coat {
        remove_env_var("LARP_RR_COAT");
    }
    if cfg.gh_rt_gi_ultra {
        remove_env_var("LARP_RT_GI_ULTRA");
    }
    if cfg.gh_skip_aim_prefetch {
        remove_env_var("LARP_SKIP_AIM_PREFETCH");
    }
    if cfg.gh_wave_folded {
        remove_env_var("LARP_WAVE_FOLDED");
    }
    if cfg.gh_d16_bias {
        remove_env_var("LARP_D16_BIAS");
    }
    if cfg.gh_record_room {
        remove_env_var("LARP_RECORD_ROOM");
    }
    if cfg.gh_native_menu {
        remove_env_var("LARP_NATIVE_MENU");
    }
}

/// Stack/loader-lock-safe Phase A env subset parsed directly from `M0Config.ini` without
/// touching `OnceLock`s, `Mutex`es, DXGI, or user32 display APIs.
#[derive(Clone, Copy, Debug)]
struct PhaseABootFlags {
    mod_menu_only: bool,
    inject_enabled: bool,
    stock_clean: bool,
    hdr_enabled: bool,
    display_mode: crate::config::DisplayModeOpt,
    stretch_aspect: bool,
    borderless_flip: crate::config::BorderlessFlipMode,
    no_tearing: bool,
    prompts_mode: crate::config::PromptsModeOpt,
    cores_mode: Option<crate::config::CoresMode>,
    ds_triggers: bool,
    trainer_compat: bool,
    dsp_reverb_bypass: bool,
    /// DLSS model preset, set here (not only in Phase B) because Larp reads `LARP_DLSS_PRESET`
    /// once at startup, and Phase B can run too late or with the GPU not yet identified.
    dlss_preset: Option<crate::config::DlssPresetMode>,
    /// The GPU M0 saw on an earlier run (`auto_tuned_gpu`) is NVIDIA, so NVIDIA-only switches are safe.
    saved_gpu_is_nvidia: bool,
}

fn gpu_name_is_nvidia(name: &str) -> bool {
    let low = name.to_ascii_lowercase();
    low.contains("nvidia") || low.contains("geforce") || low.contains("rtx")
}

impl Default for PhaseABootFlags {
    fn default() -> Self {
        Self {
            mod_menu_only: false,
            inject_enabled: true,
            stock_clean: false,
            hdr_enabled: false,
            display_mode: crate::config::DisplayModeOpt::Borderless,
            stretch_aspect: false,
            borderless_flip: crate::config::BorderlessFlipMode::Auto,
            no_tearing: false,
            prompts_mode: crate::config::PromptsModeOpt::Auto,
            cores_mode: None,
            ds_triggers: false,
            trainer_compat: false,
            dsp_reverb_bypass: false,
            dlss_preset: None,
            saved_gpu_is_nvidia: false,
        }
    }
}

impl PhaseABootFlags {
    fn from_config(cfg: &BoostConfig) -> Self {
        Self {
            mod_menu_only: cfg.mod_menu_only,
            inject_enabled: cfg.inject_enabled,
            stock_clean: cfg.is_stock_clean(),
            hdr_enabled: cfg.hdr_enabled,
            display_mode: cfg.display_mode,
            stretch_aspect: cfg.stretch_aspect,
            borderless_flip: cfg.borderless_flip,
            no_tearing: cfg.no_tearing,
            prompts_mode: cfg.prompts_mode,
            cores_mode: Some(cfg.cores_mode),
            ds_triggers: cfg.ds_triggers,
            trainer_compat: cfg.trainer_compat,
            dsp_reverb_bypass: cfg.dsp_reverb_bypass,
            dlss_preset: Some(cfg.dlss_preset),
            saved_gpu_is_nvidia: gpu_name_is_nvidia(&cfg.auto_tuned_gpu),
        }
    }

    fn parse_ini(text: &str) -> Self {
        let mut flags = Self::default();
        let parse_bool = |v: &str| -> bool {
            matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes" | "on")
        };
        for raw in text.lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') || line.starts_with(';') || line.starts_with('[') {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let val = v.trim();
            match k.trim().to_ascii_lowercase().as_str() {
                "mod_menu_only" => flags.mod_menu_only = parse_bool(val),
                "inject_enabled" => flags.inject_enabled = parse_bool(val),
                "active_profile" => {
                    flags.stock_clean = val.eq_ignore_ascii_case("stock_clean");
                }
                "hdr_enabled" => flags.hdr_enabled = parse_bool(val),
                "display_mode" => flags.display_mode = crate::config::DisplayModeOpt::from_str(val),
                "stretch_aspect" => flags.stretch_aspect = parse_bool(val),
                "borderless_flip" => {
                    flags.borderless_flip = crate::config::BorderlessFlipMode::from_str(val);
                }
                "no_tearing" => flags.no_tearing = parse_bool(val),
                "prompts_mode" => flags.prompts_mode = crate::config::PromptsModeOpt::from_str(val),
                "cores_mode" => {
                    flags.cores_mode = Some(crate::config::CoresMode::from_str(val));
                }
                "ds_triggers" => flags.ds_triggers = parse_bool(val),
                "trainer_compat" => flags.trainer_compat = parse_bool(val),
                "dsp_reverb_bypass" => flags.dsp_reverb_bypass = parse_bool(val),
                "dlss_preset" => {
                    flags.dlss_preset = Some(crate::config::DlssPresetMode::from_str(val));
                }
                "auto_tuned_gpu" => flags.saved_gpu_is_nvidia = gpu_name_is_nvidia(val),
                _ => {}
            }
        }
        flags
    }
}

fn scrub_false_positive_debug_vars_with(mut on_scrub: impl FnMut(&str)) {
    for k in [
        "LARP_D3D12_DEBUG",
        "LARP_D3D12_GBV",
        "LARP_D3D12_DRED",
        "BOGDY_D3D12_DEBUG",
        "BOGDY_D3D12_GBV",
        "BOGDY_D3D12_DRED",
    ] {
        if let Ok(val) = std::env::var(k) {
            let trimmed = val.trim().to_ascii_lowercase();
            if matches!(
                trimmed.as_str(),
                "" | "0" | "off" | "false" | "no" | "default"
            ) {
                remove_env_var(k);
                on_scrub(k);
            }
        }
    }
}

/// Scrubs presence-checked debug flags (e.g. `LARP_D3D12_DEBUG=0`, which STILL enables
/// the D3D12 debug layer in `larp.exe` because it uses `var_os(...).is_some()`!).
pub fn scrub_false_positive_debug_vars(rep: &mut InjectionReport) {
    scrub_false_positive_debug_vars_with(|k| {
        rep.injected.push((k.to_owned(), "<scrubbed 0>".into()));
    });
}

fn apply_phase_a_flags_env(
    flags: PhaseABootFlags,
    vodka: bool,
    bogdy: bool,
    mut on_set: impl FnMut(&str, &str),
) {
    if !flags.inject_enabled || flags.stock_clean {
        return;
    }
    let mut set_early = |k: &str, v: &str| {
        let existing = std::env::var(k).ok();
        let need = existing
            .as_deref()
            .is_none_or(|cur| !cur.trim().eq_ignore_ascii_case(v));
        if need {
            set_env_var(k, v);
            on_set(k, v);
        }
    };

    if bogdy {
        if flags.hdr_enabled {
            set_early("BOGDY_HDR", "1");
        } else {
            remove_env_var("BOGDY_HDR");
        }
        set_early("BOGDY_DISPLAY_MODE", flags.display_mode.env_val());
        if std::env::var_os("BOGDY_SWAPCHAIN_WINDOW").is_none() {
            set_early("BOGDY_SWAPCHAIN_WINDOW", "0");
        }
        if flags.stretch_aspect {
            set_early("BOGDY_BORDERLESS_STRETCH", "1");
        } else {
            remove_env_var("BOGDY_BORDERLESS_STRETCH");
        }
        match flags.borderless_flip {
            crate::config::BorderlessFlipMode::Auto => {
                remove_env_var("BOGDY_BORDERLESS_COMPOSED");
                remove_env_var("BOGDY_BORDERLESS_EXACT");
            }
            crate::config::BorderlessFlipMode::ComposedDsc => {
                remove_env_var("BOGDY_BORDERLESS_EXACT");
                set_early("BOGDY_BORDERLESS_COMPOSED", "1");
            }
            crate::config::BorderlessFlipMode::ExactVrr => {
                remove_env_var("BOGDY_BORDERLESS_COMPOSED");
                set_early("BOGDY_BORDERLESS_EXACT", "1");
            }
        }
        if std::env::var_os("BOGDY_NO_TEARING").is_none() && flags.no_tearing {
            set_early("BOGDY_NO_TEARING", "1");
        }
        if flags.prompts_mode != crate::config::PromptsModeOpt::Auto {
            set_early("BOGDY_PROMPTS", flags.prompts_mode.env_val());
        }
        if let Some(cores) = flags.cores_mode {
            set_early("BOGDY_CORES", cores.env_val());
        }
        if std::env::var_os("BOGDY_DS_TRIGGERS").is_none() {
            set_early("BOGDY_DS_TRIGGERS", if flags.ds_triggers { "1" } else { "0" });
        }
        if flags.dsp_reverb_bypass {
            set_early("BOGDY_REVERB_BYPASS", "1");
        } else {
            remove_env_var("BOGDY_REVERB_BYPASS");
        }
        return;
    }

    if flags.hdr_enabled {
        set_early("LARP_HDR", "1");
        set_early("DARNER_HDR", "1");
    } else {
        remove_env_var("LARP_HDR");
        remove_env_var("DARNER_HDR");
    }
    set_early("LARP_DISPLAY_MODE", flags.display_mode.env_val());
    if flags.stretch_aspect {
        set_early("LARP_STRETCH", "1");
    } else {
        remove_env_var("LARP_STRETCH");
    }
    match flags.borderless_flip {
        crate::config::BorderlessFlipMode::Auto => {
            remove_env_var("LARP_BORDERLESS_COMPOSED");
            remove_env_var("LARP_BORDERLESS_EXACT");
        }
        crate::config::BorderlessFlipMode::ComposedDsc => {
            remove_env_var("LARP_BORDERLESS_EXACT");
            set_early("LARP_BORDERLESS_COMPOSED", "1");
        }
        crate::config::BorderlessFlipMode::ExactVrr => {
            remove_env_var("LARP_BORDERLESS_COMPOSED");
            set_early("LARP_BORDERLESS_EXACT", "1");
        }
    }
    if !vodka || std::env::var_os("LARP_NO_TEARING").is_none() {
        if flags.no_tearing {
            set_early("LARP_NO_TEARING", "1");
        } else if !vodka {
            remove_env_var("LARP_NO_TEARING");
        }
    }
    if flags.prompts_mode != crate::config::PromptsModeOpt::Auto {
        set_early("LARP_PROMPTS", flags.prompts_mode.env_val());
    }
    if let Some(cores) = flags.cores_mode {
        set_early("LARP_CORES", cores.env_val());
    }
    if !vodka || std::env::var_os("LARP_DS_TRIGGERS").is_none() {
        set_early("LARP_DS_TRIGGERS", if flags.ds_triggers { "1" } else { "0" });
    }
    if flags.trainer_compat {
        set_early("LARP_TRAINER", "1");
    }
    if flags.dsp_reverb_bypass {
        set_early("LARP_DSP_REVERB", "0");
    } else {
        remove_env_var("LARP_DSP_REVERB");
    }
    // A value the VODKA launcher already set is left alone.
    if flags.saved_gpu_is_nvidia
        && let Some(preset) = flags.dlss_preset.and_then(|p| p.env_val_opt())
        && (!vodka || std::env::var_os("LARP_DLSS_PRESET").is_none())
    {
        set_early("LARP_DLSS_PRESET", preset);
    }
}

/// Applies GPU-vendor-independent display/HDR/boot switches immediately in Phase A
/// (before `CreateDXGIFactory` executes) so `larp.exe` always sees `LARP_HDR=1` and display
/// mode flags even on strict `options.ps1` Larp builds (`2026.12.05+`).
pub fn apply_phase_a_boot_display_vars(cfg: &BoostConfig, rep: &mut InjectionReport) {
    apply_phase_a_flags_env(
        PhaseABootFlags::from_config(cfg),
        is_vodka_process(),
        is_bogdy_process(),
        |k, v| rep.injected.push((k.to_owned(), v.to_owned())),
    );
}

fn resolve_stuff_dir_for_dll_dir(dll_dir: Option<&Path>) -> Option<PathBuf> {
    let bin = if let Some(d) = dll_dir {
        d.to_path_buf()
    } else {
        std::env::current_exe().ok()?.parent()?.to_path_buf()
    };
    if bin.join("trainer").join("rvas.json").is_file() || bin.join("M0Config.ini").is_file() {
        return Some(bin);
    }
    let root = if bin.file_name().is_some_and(|n| {
        let s = n.to_string_lossy();
        s.eq_ignore_ascii_case("bin") || s.eq_ignore_ascii_case("mods")
    }) {
        bin.parent().map(Path::to_path_buf).unwrap_or(bin)
    } else {
        bin
    };
    Some(root.join("M0ModMenu"))
}

/// Loader-lock-safe Phase A env pre-injection executed inside `DllMain(DLL_PROCESS_ATTACH)`
/// BEFORE the host creates its `Americas` window (`CreateWindowExW`) so `LARP_DISPLAY_MODE`
/// and display boot switches take effect on a fresh build's 1st launch.
/// Uses ONLY `kernel32` file I/O + env APIs (never touches `OnceLock`, `Mutex`, DXGI, or CCD).
pub fn apply_phase_a_loader_safe_in_dll_attach(dll_dir: Option<&Path>) {
    if is_launcher_process()
        || !is_larp_process()
        || is_lmb_process()
        || is_leila_process()
        || is_cnf_process()
    {
        return;
    }
    let flags = resolve_stuff_dir_for_dll_dir(dll_dir)
        .and_then(|dir| std::fs::read_to_string(dir.join("M0Config.ini")).ok())
        .map(|txt| PhaseABootFlags::parse_ini(&txt))
        .unwrap_or_default();
    if flags.mod_menu_only {
        return;
    }
    scrub_false_positive_debug_vars_with(|_| {});
    apply_phase_a_flags_env(flags, is_vodka_process(), is_bogdy_process(), |_, _| {});
}

/// Phase A: runs on the very first DXGI call in `larp.exe` (before `CreateDXGIFactory` executes).
/// Scrubs false-positive debug traps and injects GPU-independent display/HDR/boot switches
/// (`LARP_HDR`, `LARP_DISPLAY_MODE`, `LARP_CORES`); GPU-vendor switches run in Phase B once DXGI
/// identifies whether the user has an NVIDIA, AMD, or Intel GPU.
pub fn apply_phase_a_early(cfg: &BoostConfig, _hw: &HardwareProfile) {
    if PHASE_A_DONE.swap(true, Ordering::AcqRel) {
        return;
    }
    let larp = is_larp_process();
    let lmb = is_lmb_process();
    let mut rep = report_lock().lock().unwrap_or_else(|e| e.into_inner());
    rep.phase_a_ran = true;
    rep.is_larp_host = larp;
    if !larp || lmb || is_leila_process() || is_cnf_process() {
        return;
    }
    // Always protect larp.exe from accidental `=0` D3D12 debug layer activation!
    scrub_false_positive_debug_vars(&mut rep);
    // Inject LARP_HDR=1 / DARNER_HDR=1 and display/boot vars BEFORE CreateDXGIFactory!
    apply_phase_a_boot_display_vars(cfg, &mut rep);
    // Engage Windows Display HDR via CCD (Win11 24H2 SET_HDR_STATE) BEFORE larp.exe calls
    // IDXGIOutput6::GetDesc1(), bypassing the in-game Win+Alt+B / ACM revert bug cleanly.
    if cfg.inject_enabled && !cfg.is_stock_clean() && cfg.hdr_enabled {
        match crate::hdr_ctl::ensure_windows_hdr_enabled_for_boot() {
            Ok(msg) => {
                crate::config::append_boost_log(&format!("[M0 Mod Menu] HDR10: {msg}"));
            }
            Err(err) => {
                crate::config::append_boost_log(&format!("[M0 Mod Menu] HDR10 WARN: {err}"));
                rep.warnings.push(format!("HDR10: {err}"));
            }
        }
    }
}

/// Phase B: runs after real DXGI adapter VRAM/vendor has been probed, right before D3D12
/// subsystems (`dlss`, `dstorage`, `pipeline`, `audio`, `cardmem`, `rt`) read their `OnceLock`s!
pub fn maybe_apply_phase_b_pre_device(cfg: &BoostConfig, hw: &HardwareProfile) {
    if PHASE_B_DONE.swap(true, Ordering::AcqRel) {
        return;
    }
    let larp = is_larp_process();
    let lmb = is_lmb_process();
    let mut rep = report_lock().lock().unwrap_or_else(|e| e.into_inner());
    rep.phase_b_ran = true;
    rep.is_larp_host = larp;

    if !larp || lmb || is_leila_process() || is_cnf_process() || cfg.is_stock_clean() {
        if larp && !lmb && !is_leila_process() && !is_cnf_process() && cfg.is_stock_clean() {
            cleanup_golden_hour_env(cfg, hw);
        }
        return;
    }

    scrub_false_positive_debug_vars(&mut rep);

    // Clear opt-in flags if explicitly disabled in `larpBoost.ini`
    if !cfg.stretch_aspect {
        remove_env_var("LARP_STRETCH");
    }
    if !cfg.hdr_enabled {
        remove_env_var("LARP_HDR");
        remove_env_var("DARNER_HDR");
    }
    if cfg.mouse_camera.env_val().is_none() {
        remove_env_var("LARP_MOUSE_CAMERA");
    }
    if cfg.keep_drawn_pipelines {
        remove_env_var("LARP_KEEP_DRAWN_PIPELINES");
    }
    if !cfg.keep_world_load {
        remove_env_var("LARP_KEEP_WORLD_LOAD");
    }
    let allow_keep_gfx_pso = cfg.keep_graphics_pipelines
        && (hw.total_ram_mb == 0
            || hw.total_ram_mb >= HardwareProfile::KEEP_GRAPHICS_PIPELINES_MIN_RAM_MB);
    if !allow_keep_gfx_pso {
        remove_env_var("LARP_KEEP_GRAPHICS_PIPELINES");
        if cfg.keep_graphics_pipelines && hw.total_ram_mb > 0 {
            crate::config::append_boost_log(&format!(
                "[M0 Safety Guard] Blocked LARP_KEEP_GRAPHICS_PIPELINES=1 on {} GB RAM (Larp v1.3.1 requires 64 GB+ RAM; prevents 26+ GB commit & nvwgf2umx PSO crashes).",
                hw.total_ram_gb_rounded()
            ));
        }
    }
    let vodka = is_vodka_process();
    let bogdy = is_bogdy_process();
    // Auto-clean any duplicate keys or misplaced [picture] keep_graphics_pipelines in settings.ini
    // before Larp reads it (zero disk writes when already clean!).
    let settings_path = resolve_larp_settings_ini_path();
    if let Ok(cleaned) = sanitize_larp_settings_ini_at(&settings_path)
        && cleaned > 0
    {
        crate::config::append_boost_log(&format!(
            "[M0 Mod Menu] Cleaned {cleaned} duplicate/misplaced line(s) in F10 settings.ini"
        ));
    }
    if vodka && hw.is_amd {
        if let Ok(fixed) = sanitize_amd_vodka_settings_ini_at(&settings_path, cfg.amd_antilag2)
            && fixed > 0
        {
            crate::config::append_boost_log(&format!(
                "[M0 AMD VODKA Guard] Sanitized {fixed} AMD-incompatible/recompiling setting(s) in VODKA settings.ini"
            ));
        }
    }
    if !cfg.quad_prewarm {
        remove_env_var("LARP_QUAD_PREWARM");
    }
    let eff_alias_env = if cfg.dlss5_enabled
        && (hw.is_amd || (hw.vram_mb > 0 && hw.vram_mb <= 12_288))
    {
        crate::config::AliasShareMode::Shared
    } else if cfg.auto_vram_tuning {
        hw.recommended_alias_share()
    } else {
        cfg.alias_share
    };
    if !cfg.residency_priority {
        remove_env_var("LARP_RESIDENCY_PRIORITY");
        remove_env_var("LARP_RESIDENCY_ALIAS_POOL");
    } else if eff_alias_env != crate::config::AliasShareMode::Shared {
        remove_env_var("LARP_RESIDENCY_ALIAS_POOL");
    }
    if eff_alias_env.env_val().is_none() {
        remove_env_var("LARP_ALIAS_SHARE");
    }
    if cfg.wait_spin_us == 0 {
        remove_env_var("LARP_WAIT_SPIN_US");
    }
    if !vodka && !cfg.weather_fix {
        remove_env_var("LARP_WEATHER_FIX");
    }
    if !hw.is_nvidia || !cfg.host_float_fast {
        remove_env_var("LARP_HOST_FLOAT");
    }
    if !hw.is_nvidia || !cfg.nvapi_cvv {
        remove_env_var("LARP_CVV");
    }
    // Only drop a Phase A `LARP_DLSS_PRESET` when the GPU is known not to do DLSS: an
    // unidentified GPU (vendor Unknown) keeps it.
    let gpu_known = hw.gpu_vendor != crate::config::GpuVendor::Unknown;
    if !vodka && ((gpu_known && !hw.supports_dlss()) || cfg.dlss_preset.env_val_opt().is_none()) {
        remove_env_var("LARP_DLSS_PRESET");
    }
    if cfg.descriptor_stripes.env_val().is_none() {
        remove_env_var("LARP_DESCRIPTOR_STRIPES");
    }
    if !vodka && !cfg.no_tearing {
        remove_env_var("LARP_NO_TEARING");
    }
    if !cfg.even_pacing {
        remove_env_var("LARP_EVEN_PACING");
    }
    if !hw.is_amd || !cfg.amd_antilag2 {
        remove_env_var("LARP_ANTILAG2");
    }
    if !hw.is_amd || !cfg.amd_inline_small_copies {
        remove_env_var("LARP_INLINE_SMALL_COPIES");
    }
    let fsr_fg_applicable = hw.is_amd
        || cfg.frame_generator_choice == crate::config::FrameGeneratorChoiceMode::Fsr;
    if !fsr_fg_applicable || cfg.fsr_fg_version.env_val().is_none() {
        remove_env_var("LARP_FSR_FG_VERSION");
    }
    if cfg.upscaler_choice.env_val().is_none()
        || (cfg.upscaler_choice == crate::config::UpscalerChoiceMode::Dlss && !hw.supports_dlss())
    {
        remove_env_var("LARP_UPSCALER");
    }
    if cfg.frame_generator_choice.env_val().is_none()
        || (cfg.frame_generator_choice == crate::config::FrameGeneratorChoiceMode::Dlss
            && !hw.supports_dlss_fg())
    {
        remove_env_var("LARP_FRAME_GENERATOR");
    }
    if cfg.fsr_auto_exposure {
        remove_env_var("LARP_FSR_AUTO_EXPOSURE");
    }
    let eff_kept_mips = if cfg.auto_vram_tuning {
        hw.recommended_kept_mips_mb()
    } else {
        cfg.kept_mips_mb
    };
    if !vodka && eff_kept_mips == 0 {
        remove_env_var("LARP_KEPT_MIPS_MB");
    }
    if !cfg.amd_crash_shield && !(vodka && hw.is_amd) {
        remove_env_var("LARP_ONE_QUEUE");
        remove_env_var("LARP_RT_WHOLE");
    }
    let reflex2_on = hw.supports_reflex2() && cfg.reflex_mode == ReflexMode::Reflex2FrameWarp;
    crate::telemetry::set_reflex2_active(reflex2_on);

    let dlss5_fg_active = hw.is_nvidia && cfg.dlss5_enabled && cfg.dlss5_fg_mult >= 2;
    if !vodka {
        remove_env_var("LARP_WAIT_PIPELINES");
        remove_env_var("LARP_PIPELINE_WORKERS");
        remove_env_var("LARP_IN_WORLD_PIPELINE_WORKERS");
        remove_env_var("LARP_DLSS_INT8");
        if !(hw.is_nvidia && (cfg.reflex_mode == ReflexMode::Off || dlss5_fg_active)) {
            remove_env_var("LARP_REFLEX");
        }
    }
    if cfg.nvidia_shadow_replace.env_val().is_none() {
        remove_env_var("LARP_NVIDIA_SHADOW_REPLACE");
    }
    if !cfg.keep_game_taa {
        remove_env_var("LARP_KEEP_GAME_TAA");
    }
    if cfg.reflex_sleep && !dlss5_fg_active {
        remove_env_var("LARP_REFLEX_SLEEP");
        remove_env_var("LARP_SL_REFLEX_SLEEP");
        remove_env_var("LARP_REFLEX_CPU_SLEEP");
    }
    // Never leave a stale `LARP_FRAME_GENERATION=off` env var that locks VODKA/Larp's F10 row.
    if std::env::var("LARP_FRAME_GENERATION").is_ok_and(|v| v.eq_ignore_ascii_case("off")) {
        remove_env_var("LARP_FRAME_GENERATION");
    }
    if !reflex2_on {
        remove_env_var("LARP_REFLEX2");
        remove_env_var("LARP_LATEWARP");
        remove_env_var("LARP_FG_BACKEND");
        remove_env_var("LARP_FRAME_WARP_ORBIT");
        remove_env_var("LARP_FRAME_WARP_PITCH");
        remove_env_var("LARP_FRAME_WARP_AHEAD");
    } else if !cfg.reflex2_anti_smear {
        remove_env_var("LARP_FRAME_WARP_ORBIT");
        remove_env_var("LARP_FRAME_WARP_PITCH");
    }
    if !vodka
        && !dlss5_fg_active
        && cfg.f10_picture_target != F10PictureTarget::SeriesX1440Dlss5NoFg
        && ((reflex2_on && !cfg.reflex2_allow_fg)
            || !cfg.mfg_unlocker
            || !hw.is_nvidia
            || hw.gpu_arch == crate::config::GpuArch::NvidiaBlackwell)
    {
        remove_env_var("LARP_MFG_UNLOCKER");
    }
    if !cfg.keyboard_driving {
        remove_env_var("LARP_KEYBOARD_DRIVING");
    }
    if !cfg.flight_mouse {
        remove_env_var("LARP_FLIGHT_MOUSE");
    }
    if cfg.fg_pace_made {
        remove_env_var("LARP_FG_PACE_MADE");
    }
    if !cfg.texture_at_cache {
        remove_env_var("LARP_TEXTURE_AT_CACHE");
    }
    if !cfg.copy_memo {
        remove_env_var("LARP_COPY_MEMO");
    }
    match cfg.borderless_flip {
        crate::config::BorderlessFlipMode::Auto => {
            remove_env_var("LARP_BORDERLESS_COMPOSED");
            remove_env_var("LARP_BORDERLESS_EXACT");
        }
        crate::config::BorderlessFlipMode::ComposedDsc => {
            remove_env_var("LARP_BORDERLESS_EXACT");
        }
        crate::config::BorderlessFlipMode::ExactVrr => {
            remove_env_var("LARP_BORDERLESS_COMPOSED");
        }
    }
    if cfg.fg_hudless {
        // v1.1.6 enables HUD-free Frame Gen natively when LARP_FG_HUDLESS is unset!
        remove_env_var("LARP_FG_HUDLESS");
    }
    if !cfg.larp_perf_overlay_boot {
        remove_env_var("LARP_PERF_OVERLAY");
    }
    if cfg.pipeline_wait_ms == 0 {
        remove_env_var("LARP_PIPELINE_WAIT_MS");
    }
    if cfg.preload_threads.env_val().is_none() {
        remove_env_var("LARP_PRELOAD_THREADS");
    }
    if cfg.pipeline_hold_prio.env_val().is_none() {
        remove_env_var("LARP_PIPELINE_HOLD_PRIORITY");
    }
    if vodka && (hw.vram_mb < 10_500 || (cfg.dlss5_enabled && hw.vram_mb <= 18_432)) {
        remove_env_var("LARP_FILLED_LEVELS");
    }
    if !cfg.memory_orphans {
        remove_env_var("LARP_MEMORY_ORPHANS");
    }
    if !cfg.audio_guard_xma {
        remove_env_var("LARP_AUDIO_LOCK");
    }
    if !cfg.dsp_reverb_bypass {
        remove_env_var("LARP_DSP_REVERB");
    }
    cleanup_golden_hour_env(cfg, hw);

    let mut plan = build_switch_plan(cfg, hw);
    if bogdy {
        let bogdy_plan =
            apply_bogdy_nvidia_switch_plan_adjustments_at(&plan, cfg, hw, &resolve_larp_root());
        for (k, v) in bogdy_plan {
            let existing = std::env::var(k).ok();
            if is_bogdy_launcher_managed_key(k) {
                let force_shield = hw.is_nvidia
                    && cfg.bogdy_streamline_shield
                    && k == "BOGDY_STREAMLINE_DIR"
                    && existing
                        .as_deref()
                        .is_none_or(|cur| !cur.to_ascii_lowercase().contains("no-streamline"));
                let force_nv_sl = hw.is_nvidia
                    && !cfg.bogdy_streamline_shield
                    && k == "BOGDY_STREAMLINE_DIR"
                    && v.to_ascii_lowercase().contains("streamline-nv")
                    && existing
                        .as_deref()
                        .is_none_or(|cur| !cur.to_ascii_lowercase().contains("streamline-nv"));
                if !force_shield
                    && !force_nv_sl
                    && let Some(ref cur) = existing
                    && !cur.trim().is_empty()
                {
                    rep.preserved_existing.push((k.to_owned(), cur.clone()));
                    continue;
                }
            }
            let should_write = existing
                .as_deref()
                .is_none_or(|cur| !cur.trim().eq_ignore_ascii_case(&v));
            if should_write {
                set_env_var(k, &v);
                rep.injected.push((k.to_owned(), v));
            } else if let Some(cur) = existing {
                rep.preserved_existing.push((k.to_owned(), cur));
            }
        }
    } else {
        if vodka {
            apply_vodka_switch_plan_adjustments(&mut plan, cfg, hw);
        } else if is_tequila_process() {
            apply_tequila_switch_plan_adjustments_at(&mut plan, cfg, hw, &resolve_larp_root());
        }
        for (k, v) in plan {
            let existing = std::env::var(k).ok();
            if vodka && is_vodka_launcher_managed_key(k) {
                let force_reflex2_override = reflex2_on
                    && (matches!(k, "LARP_VSYNC" | "LARP_STREAMLINE_DIR" | "LARP_NO_TEARING")
                        || (k == "LARP_MFG_UNLOCKER" && !cfg.reflex2_allow_fg));
                let force_dlss5_fg_override = (dlss5_fg_active
                    || (hw.is_nvidia && cfg.f10_picture_target.is_dlss5_no_fg()))
                    && k == "LARP_MFG_UNLOCKER";
                if !((hw.is_amd || cfg.dlss5_enabled) && k == "LARP_ASYNC_COMPUTE")
                    && !force_reflex2_override
                    && !force_dlss5_fg_override
                    && let Some(ref cur) = existing
                    && !cur.trim().is_empty()
                {
                    rep.preserved_existing.push((k.to_owned(), cur.clone()));
                    continue;
                }
            }
            let should_write = existing
                .as_deref()
                .is_none_or(|cur| !cur.trim().eq_ignore_ascii_case(&v));
            if should_write {
                set_env_var(k, &v);
                rep.injected.push((k.to_owned(), v));
            } else if let Some(cur) = existing {
                rep.preserved_existing.push((k.to_owned(), cur));
            }
        }
    }

    // Strictly on RTX 40 (Ada) when MFG Unlocker is enabled (and Reflex 2 Frame Warp is OFF):
    // arm our in-memory sm_89 temporal midpoint PTX fix BEFORE NGX loads nvngx_dlssg.dll so 3x/4x/6x
    // frames interpolate at true 1/4, 2/4, 3/4 timestamps instead of duplicating t=0.5 midpoints.
    if !reflex2_on && cfg.mfg_unlocker && hw.supports_ada_builtin_mfg_unlock() {
        crate::ada_mfg::arm_temporal_midpoint_fix();
    }

    let hdr_warns: Vec<String> = rep
        .warnings
        .iter()
        .filter(|w| w.starts_with("HDR10:"))
        .cloned()
        .collect();
    rep.warnings = detect_env_traps(hw);
    rep.warnings.extend(hdr_warns);
}

pub fn detect_env_traps(hw: &HardwareProfile) -> Vec<String> {
    let mut warnings = Vec::new();
    let env_eq = |k: &str, v: &str| {
        std::env::var(k)
            .ok()
            .as_deref()
            .is_some_and(|s| s.trim().eq_ignore_ascii_case(v))
    };

    let wait_key = if is_bogdy_process() {
        "BOGDY_PIPELINE_WAIT_MS"
    } else {
        "LARP_PIPELINE_WAIT_MS"
    };
    if std::env::var(wait_key)
        .ok()
        .and_then(|v| v.trim().parse::<u32>().ok())
        .unwrap_or(0)
        == 0
    {
        warnings.push(format!(
            "TIP: {wait_key}=0 — set to 3-4ms to eliminate late-shader driving hitches!"
        ));
    }
    if std::env::var_os("LARP_D3D12_DEBUG").is_some() {
        warnings.push(
            "TRAP: LARP_D3D12_DEBUG is set — D3D12 debug layer cuts FPS by 30-60%!".into(),
        );
    }
    if std::env::var_os("BOGDY_D3D12_DEBUG").is_some() {
        warnings.push(
            "TRAP: BOGDY_D3D12_DEBUG is set — D3D12 debug layer cuts FPS by 30-60%!".into(),
        );
    }
    if std::env::var_os("LARP_D3D12_GBV").is_some() {
        warnings.push(
            "TRAP: LARP_D3D12_GBV is set — GPU-Based Validation severely slows shaders!".into(),
        );
    }
    if std::env::var_os("BOGDY_D3D12_GBV").is_some() {
        warnings.push(
            "TRAP: BOGDY_D3D12_GBV is set — GPU-Based Validation severely slows shaders!".into(),
        );
    }
    if std::env::var_os("LARP_EXPOSURE").is_some() || std::env::var_os("LARP_LANGUAGE").is_some() {
        warnings.push(
            "INFO: LARP_EXPOSURE/LARP_LANGUAGE in env locks those rows in F10 menu.".into(),
        );
    }
    if !hw.is_amd && env_eq("LARP_ONE_QUEUE", "1") {
        warnings.push("WARN: LARP_ONE_QUEUE=1 serializes async compute onto graphics queue.".into());
    }
    if env_eq("LARP_SHADER_OPT", "0") {
        warnings.push("WARN: LARP_SHADER_OPT=0 disables DXIL optimizer passes (lower GPU FPS)!".into());
    }
    if env_eq("LARP_XMA_PRIORITY", "0") || env_eq("LARP_XMA_PRIORITY", "-1") {
        warnings.push("WARN: LARP_XMA_PRIORITY <= 0 can cause crackling audio under load.".into());
    }
    if hw.is_amd && env_eq("LARP_AMD_GLASS_PREPASS", "1") {
        warnings.push("TRAP: LARP_AMD_GLASS_PREPASS=1 can trigger amdxc64 crash on RX 9000!".into());
    }
    for fast_path in [
        "LARP_OPT_LIST_REUSE",
        "LARP_OPT_COPY_BATCH",
        "LARP_OPT_RELEASE_HELD",
        "LARP_OPT_VIEW_MIRROR",
        "LARP_FAST_HEAP_TABLES",
        "LARP_FG_PACE_MADE",
    ] {
        if env_eq(fast_path, "0") {
            warnings.push(format!(
                "WARN: {fast_path}=0 disables a v1.1.6 built-in performance fast-path!"
            ));
        }
    }
    if env_eq("LARP_OWNERLESS_VIEWS", "0") {
        warnings.push(
            "TRAP: LARP_OWNERLESS_VIEWS=0 disables v1.1.8's host RAM-leak cap (up to 16 GB/hr)!".into(),
        );
    }
    if env_eq("LARP_RESIDENCY_PRIORITY", "0") || env_eq("LARP_RESIDENCY_PRIORITY", "off") {
        warnings.push(
            "WARN: LARP_RESIDENCY_PRIORITY=0 disables v1.2.4 WDDM VRAM residency priorities!".into(),
        );
    }
    if env_eq("LARP_PIPELINE_BLOBS", "0") {
        warnings.push(
            "WARN: LARP_PIPELINE_BLOBS=0 disables disk shader cache (recompiles every launch!).".into(),
        );
    }
    warnings
}

#[derive(Clone, Debug)]
pub struct SwitchAuditRow {
    pub key: &'static str,
    pub label: &'static str,
    pub live_value: String,
    pub optimal: bool,
}

pub fn audit_live_switches() -> Vec<SwitchAuditRow> {
    audit_live_switches_for(&HardwareProfile::default())
}

pub fn audit_live_switches_for(hw: &HardwareProfile) -> Vec<SwitchAuditRow> {
    let check = |key: &'static str, label: &'static str, wanted: &str| -> SwitchAuditRow {
        let cur = std::env::var(key).unwrap_or_default();
        let shown = if cur.is_empty() {
            "<default>".to_owned()
        } else {
            cur.clone()
        };
        let optimal = if wanted == "*" {
            !cur.is_empty() && cur != "0"
        } else if wanted == "any" {
            true
        } else {
            cur.trim().eq_ignore_ascii_case(wanted)
        };
        SwitchAuditRow {
            key,
            label,
            live_value: shown,
            optimal,
        }
    };

    let console_row = SwitchAuditRow {
        key: "--console",
        label: "Active Console Tier",
        live_value: current_console_tier().to_owned(),
        optimal: true,
    };
    let fg_row = SwitchAuditRow {
        key: "frame_generation",
        label: "Live Frame Generation",
        live_value: match (active_framegen_multiplier(), active_frame_generator_name()) {
            (Some(m), Some(g)) => format!("{m}x ({g})"),
            (Some(m), None) => format!("{m}x Active"),
            (None, _) => "Off".into(),
        },
        optimal: true,
    };
    let fg_hudless_on = !std::env::var("LARP_FG_HUDLESS")
        .ok()
        .is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "0" | "false" | "off"));
    let fg_hudless_row = SwitchAuditRow {
        key: "LARP_FG_HUDLESS",
        label: "HUD-Free Frame Gen",
        live_value: if fg_hudless_on {
            "ON (Default)".into()
        } else {
            "OFF (0)".into()
        },
        optimal: fg_hudless_on,
    };
    let fast_paths_off = [
        "LARP_OPT_LIST_REUSE",
        "LARP_OPT_COPY_BATCH",
        "LARP_OPT_RELEASE_HELD",
        "LARP_OPT_VIEW_MIRROR",
        "LARP_FAST_HEAP_TABLES",
    ]
    .iter()
    .filter(|&&k| {
        std::env::var(k)
            .ok()
            .is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "0" | "false" | "off"))
    })
    .count();
    let fast_paths_row = SwitchAuditRow {
        key: "LARP_OPT_*",
        label: "Engine Fast-Paths",
        live_value: if fast_paths_off == 0 {
            "ALL 5 ON".into()
        } else {
            format!("{}/5 ON", 5 - fast_paths_off)
        },
        optimal: fast_paths_off == 0,
    };
    let debug_off = std::env::var_os("LARP_D3D12_DEBUG").is_none();
    let debug_row = SwitchAuditRow {
        key: "LARP_D3D12_DEBUG",
        label: "D3D12 Debug Layer",
        live_value: if debug_off {
            "OFF (Fast)".into()
        } else {
            "ACTIVE (SLOW!)".into()
        },
        optimal: debug_off,
    };

    let ownerless_ok = !std::env::var("LARP_OWNERLESS_VIEWS")
        .ok()
        .is_some_and(|v| v.trim() == "0");
    let ownerless_row = SwitchAuditRow {
        key: "LARP_OWNERLESS_VIEWS",
        label: "RAM Leak View Cap",
        live_value: if ownerless_ok {
            std::env::var("LARP_OWNERLESS_VIEWS")
                .ok()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| "1048576 (ON)".into())
        } else {
            "OFF (LEAKS!)".into()
        },
        optimal: ownerless_ok,
    };

    let rt_pool_row = SwitchAuditRow {
        key: "LARP_RT_POSITIONS_MB",
        label: "RT Positions Pool",
        live_value: match std::env::var("LARP_RT_POSITIONS_MB").ok() {
            Some(v) if !v.trim().is_empty() => format!("{} MiB (Sparse)", v.trim()),
            _ => "512 MiB (Default)".into(),
        },
        optimal: true,
    };
    let borderless_flip_row = SwitchAuditRow {
        key: "LARP_BORDERLESS_*",
        label: "Borderless Flip",
        live_value: if std::env::var("LARP_BORDERLESS_COMPOSED")
            .ok()
            .is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "on" | "true"))
        {
            "Composed (DSC)".into()
        } else if std::env::var("LARP_BORDERLESS_EXACT")
            .ok()
            .is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "on" | "true"))
        {
            "Exact (VRR)".into()
        } else {
            "Auto (Native)".into()
        },
        optimal: true,
    };

    let drawn_pso_ok = !std::env::var("LARP_KEEP_DRAWN_PIPELINES")
        .ok()
        .is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "0" | "false" | "off"));
    let drawn_pso_row = SwitchAuditRow {
        key: "LARP_KEEP_DRAWN_PIPELINES",
        label: "Hot Drawn PSOs",
        live_value: if drawn_pso_ok {
            "ON (Resident)".into()
        } else {
            "OFF (Opted Out)".into()
        },
        optimal: drawn_pso_ok,
    };

    let shadow_fix_row = SwitchAuditRow {
        key: "LARP_NVIDIA_SHADOW_REPLACE",
        label: "NVIDIA Shadow Fix",
        live_value: match std::env::var("LARP_NVIDIA_SHADOW_REPLACE").ok() {
            Some(v) if !v.trim().is_empty() => v.trim().to_owned(),
            _ => "Auto (-Od/-O3)".into(),
        },
        optimal: true,
    };

    let tex_cache_on = std::env::var("LARP_TEXTURE_AT_CACHE")
        .ok()
        .is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "on" | "true" | "yes"));
    let copy_memo_on = std::env::var("LARP_COPY_MEMO")
        .ok()
        .is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "on" | "true" | "yes"));
    let world_load_on = std::env::var("LARP_KEEP_WORLD_LOAD")
        .ok()
        .is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "on" | "true" | "yes"));
    let host_float_on = std::env::var("LARP_HOST_FLOAT")
        .ok()
        .is_some_and(|v| !matches!(v.trim().to_ascii_lowercase().as_str(), "" | "0" | "off" | "false"));
    let residency_on = std::env::var("LARP_RESIDENCY_PRIORITY")
        .ok()
        .is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "on" | "true" | "yes"));
    let gfx_pso_on = std::env::var("LARP_KEEP_GRAPHICS_PIPELINES")
        .ok()
        .is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "on" | "true" | "yes"));
    let quad_warm_on = std::env::var("LARP_QUAD_PREWARM")
        .ok()
        .is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "on" | "true" | "yes"));
    let stripes_val = std::env::var("LARP_DESCRIPTOR_STRIPES")
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| s == "1" || s == "2");
    let mut cache_parts: Vec<&str> = Vec::new();
    if host_float_on {
        cache_parts.push("HostFlt");
    }
    if residency_on {
        cache_parts.push("ResPrio");
    }
    if gfx_pso_on {
        cache_parts.push("GfxPSO");
    }
    if quad_warm_on {
        cache_parts.push("QuadPre");
    }
    if world_load_on {
        cache_parts.push("WorldPSO");
    }
    if tex_cache_on {
        cache_parts.push("Tex");
    }
    if copy_memo_on {
        cache_parts.push("Copy");
    }
    if let Some(ref s) = stripes_val {
        cache_parts.push(if s == "2" { "16K-Lock" } else { "1K-Lock" });
    }
    let v124_caches_row = SwitchAuditRow {
        key: "LARP_HOST_FLOAT",
        label: "v1.3.1 Engine Boosts",
        live_value: if cache_parts.is_empty() {
            "Default (Off)".into()
        } else {
            cache_parts.join(" + ")
        },
        optimal: true,
    };

    let residency_ok = !std::env::var("LARP_RESIDENCY_PRIORITY")
        .ok()
        .is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "0" | "off" | "false" | "no"));
    let residency_row = SwitchAuditRow {
        key: "LARP_RESIDENCY_PRIORITY",
        label: "WDDM Residency Priority",
        live_value: if residency_ok {
            "ON (Default)".into()
        } else {
            "OFF (0)".into()
        },
        optimal: residency_ok,
    };

    let mfg_unlocker_on = std::env::var("LARP_MFG_UNLOCKER")
        .ok()
        .is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "on" | "true" | "yes"));
    let mfg_unlocker_row = SwitchAuditRow {
        key: "LARP_MFG_UNLOCKER",
        label: "RTX 40 MFG Unlocker",
        live_value: if mfg_unlocker_on {
            if crate::ada_mfg::is_midpoint_patched() {
                format!(
                    "ON (Ada 3x-6x + Midpoint x{})",
                    crate::ada_mfg::patched_descriptor_count()
                )
            } else if crate::ada_mfg::is_armed() {
                "ON (Ada 3x-6x, Midpoint Armed)".into()
            } else {
                "ON (Ada 3x-6x)".into()
            }
        } else {
            "OFF (Native)".into()
        },
        optimal: true,
    };

    let larp_root = resolve_larp_root();
    let fsr_st = crate::amd_support::detect_fsr_runtime(&larp_root);
    let fsr_runtime_row = SwitchAuditRow {
        key: "Larp\\bin\\fsr\\",
        label: "AMD FSR Runtime",
        live_value: fsr_st.short_badge(),
        optimal: fsr_st.is_ready() || !hw.is_amd,
    };
    let amd_nr = crate::amd_support::detect_amd_neural_backend(&larp_root);
    let amd_nr_row = SwitchAuditRow {
        key: "AMD DLSS 5",
        label: "AMD Neural Backend",
        live_value: amd_nr.short_badge().to_owned(),
        optimal: true,
    };

    let nv_rt_audit = detect_nvidia_dlss_runtime(&resolve_larp_root());
    let reflex2_env = std::env::var("LARP_REFLEX2")
        .ok()
        .is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "on" | "true" | "yes"));
    let reflex_off_env = std::env::var("LARP_REFLEX")
        .ok()
        .is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "0" | "off" | "false" | "no"));
    let reflex_row = SwitchAuditRow {
        key: "LARP_REFLEX2",
        label: "Reflex / Frame Warp",
        live_value: if reflex_off_env {
            "OFF".into()
        } else if reflex2_env {
            format!("Reflex 2 ({})", nv_rt_audit.reflex2_status_badge())
        } else if nv_rt_audit.has_latewarp_dlls() {
            "Reflex 1 (Latewarp DLLs Staged)".into()
        } else {
            "Reflex 1 (Boost)".into()
        },
        optimal: !reflex2_env || nv_rt_audit.has_latewarp_dlls(),
    };

    let mut rows = vec![
        console_row,
        fg_row,
        fsr_runtime_row,
    ];
    if hw.is_amd {
        rows.push(amd_nr_row);
    } else {
        rows.push(mfg_unlocker_row);
        if hw.is_nvidia {
            rows.push(reflex_row);
        }
    }
    rows.extend([
        fg_hudless_row,
        fast_paths_row,
        residency_row,
        drawn_pso_row,
    ]);
    if !hw.is_amd {
        rows.push(shadow_fix_row);
    }
    rows.extend([
        v124_caches_row,
        ownerless_row,
        rt_pool_row,
        borderless_flip_row,
        debug_row,
        check("LARP_PIPELINE_WAIT_MS", "Pipeline Wait Cap (ms)", "*"),
        check("LARP_UPSCALER", "Upscaler Backend", "any"),
        check("LARP_FRAME_GENERATOR", "Frame Generator", "any"),
    ]);
    if hw.is_amd {
        rows.push(check("LARP_FSR_FG_VERSION", "AMD FSR FG Version", "any"));
        rows.push(check("LARP_FSR_AUTO_EXPOSURE", "FSR Auto-Exposure", "any"));
        rows.push(check("LARP_ANTILAG2", "AMD Anti-Lag 2", "any"));
    } else {
        rows.push(check("LARP_DLSS_PRESET", "DLSS Model Preset", "any"));
    }
    rows.extend([
        check("LARP_PRELOAD_THREADS", "Preload Shader Workers", "any"),
        check("LARP_SUBRENDER_WORKERS", "Subrender Rec Threads", "any"),
        check("LARP_THIN_THREADS", "Thin Translator Threads", "any"),
        check("LARP_DEFER_LISTS", "Deferred Command Lists", "any"),
        check("LARP_CORES", "CPU Core Placement", "any"),
        check("LARP_DSTORAGE_STAGING_MB", "DirectStorage Staging", "*"),
        check("LARP_DSTORAGE_PRIORITY", "DirectStorage Thread Prio", "any"),
        check("LARP_INFLATE_CACHE_MB", "Zlib Inflate Cache (MB)", "any"),
        check("LARP_DSTORAGE_CACHE_GB", "DirectStorage Cache Cap", "any"),
        check("LARP_XMA_PRIORITY", "XMA Audio Priority", "2"),
        check("LARP_AUDIO_LOCK", "Audio Heap RAM Lock", "1"),
        check("LARP_DSP_REVERB", "Audio DSP Reverb Bypass", "any"),
        check("LARP_ALIAS_SHARE", "VRAM Alias Pool Share", "any"),
        check("LARP_MOUSE_CAMERA", "Direct 1:1 Mouse Camera", "any"),
        check("LARP_DISPLAY_MODE", "Startup Display Mode", "*"),
        check("LARP_HDR", "Native HDR10 Output", "any"),
        check("LARP_TRAINER", "External Trainer Share", "1"),
    ]);
    rows
}

// ---------------------------------------------------------------------------
// NVIDIA Shader Heap Probe (cached off Present thread) + 1-Click Admin Fix
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct NvHeapStatus {
    pub label: String,
    pub ok: bool,
}

static NV_HEAP_CACHE: OnceLock<Mutex<Option<NvHeapStatus>>> = OnceLock::new();

pub fn cached_nv_heap_status() -> NvHeapStatus {
    NV_HEAP_CACHE
        .get_or_init(|| Mutex::new(None))
        .lock()
        .ok()
        .and_then(|g| g.clone())
        .unwrap_or(NvHeapStatus {
            label: "Probing...".into(),
            ok: true,
        })
}

/// Queries `larp.exe nv-profile` (or `victory-amd.exe nvprofile` on VIctory Bogdy) once on a
/// background thread (never blocks `Present()`).
pub fn spawn_nv_heap_probe(is_nvidia: bool) {
    if !is_nvidia {
        if let Ok(mut g) = NV_HEAP_CACHE.get_or_init(|| Mutex::new(None)).lock() {
            *g = Some(NvHeapStatus {
                label: "N/A (Non-NVIDIA)".into(),
                ok: true,
            });
        }
        return;
    }
    let _ = std::thread::Builder::new()
        .name("m0-nvprobe".into())
        .spawn(|| {
            let bin_dir = resolve_bin_dir();
            let bogdy_exe = bin_dir.join("victory-amd.exe");
            let larp_exe = bin_dir.join("larp.exe");
            let status = if bogdy_exe.is_file() {
                #[cfg(windows)]
                {
                    use std::os::windows::process::CommandExt;
                    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
                    match std::process::Command::new(&bogdy_exe)
                        .arg("nvprofile")
                        .creation_flags(CREATE_NO_WINDOW)
                        .output()
                    {
                        Ok(out) => {
                            let code = out.status.code().unwrap_or(-1);
                            if code == 0 || code == 3 {
                                NvHeapStatus {
                                    label: "1024+ MiB (Bogdy Profile OK)".into(),
                                    ok: true,
                                }
                            } else if code == 2 {
                                NvHeapStatus {
                                    label: "Not Set (RUN FIX!)".into(),
                                    ok: false,
                                }
                            } else {
                                NvHeapStatus {
                                    label: "Checked".into(),
                                    ok: true,
                                }
                            }
                        }
                        Err(_) => NvHeapStatus {
                            label: "Unavailable".into(),
                            ok: true,
                        },
                    }
                }
                #[cfg(not(windows))]
                NvHeapStatus {
                    label: "N/A".into(),
                    ok: true,
                }
            } else if !larp_exe.is_file() {
                NvHeapStatus {
                    label: "larp.exe not found".into(),
                    ok: true,
                }
            } else {
                #[cfg(windows)]
                {
                    use std::os::windows::process::CommandExt;
                    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
                    match std::process::Command::new(&larp_exe)
                        .arg("nv-profile")
                        .creation_flags(CREATE_NO_WINDOW)
                        .output()
                    {
                        Ok(out) => {
                            let text = String::from_utf8_lossy(&out.stdout);
                            let low = text.to_ascii_lowercase();
                            if low.contains("2048") {
                                NvHeapStatus {
                                    label: "2048 MiB (Optimal)".into(),
                                    ok: true,
                                }
                            } else if low.contains("1024") {
                                NvHeapStatus {
                                    label: "1024 MiB (OK)".into(),
                                    ok: true,
                                }
                            } else if low.contains("512") || low.contains("not set") {
                                NvHeapStatus {
                                    label: "512 MiB (RUN FIX!)".into(),
                                    ok: false,
                                }
                            } else {
                                NvHeapStatus {
                                    label: "Checked".into(),
                                    ok: true,
                                }
                            }
                        }
                        Err(_) => NvHeapStatus {
                            label: "Unavailable".into(),
                            ok: true,
                        },
                    }
                }
                #[cfg(not(windows))]
                NvHeapStatus {
                    label: "N/A".into(),
                    ok: true,
                }
            };
            if let Ok(mut g) = NV_HEAP_CACHE.get_or_init(|| Mutex::new(None)).lock() {
                *g = Some(status);
            }
        });
}

pub fn launch_nvidia_heap_fix() -> Result<String, String> {
    let root = resolve_larp_root();
    if is_bogdy_process() || root.join("victory-amd.exe").is_file() {
        let bogdy_exe = root.join("victory-amd.exe");
        let cmd_candidates = [
            root.join("Fix-NVIDIA-Profile-RunAsAdmin.cmd"),
            root.parent()
                .map(|p| p.join("Fix-NVIDIA-Profile-RunAsAdmin.cmd"))
                .unwrap_or_default(),
        ];
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            use std::process::Stdio;
            const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;
            if let Some(fix_cmd) = cmd_candidates.into_iter().find(|p| p.is_file()) {
                let dir = fix_cmd.parent().unwrap_or(&root);
                std::process::Command::new("powershell.exe")
                    .args([
                        "-NoProfile",
                        "-ExecutionPolicy",
                        "Bypass",
                        "-Command",
                        &format!(
                            "Start-Process -FilePath '{}' -WorkingDirectory '{}' -Verb RunAs",
                            fix_cmd.display().to_string().replace('\'', "''"),
                            dir.display().to_string().replace('\'', "''")
                        ),
                    ])
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .creation_flags(CREATE_NEW_CONSOLE)
                    .spawn()
                    .map_err(|e| format!("Failed to elevate Fix-NVIDIA-Profile-RunAsAdmin.cmd: {e}"))?;
                return Ok(
                    "Opened elevated NVIDIA Shader Heap fix for victory-amd.exe (accept UAC prompt)!".into()
                );
            }
            if bogdy_exe.is_file() {
                std::process::Command::new("powershell.exe")
                    .args([
                        "-NoProfile",
                        "-ExecutionPolicy",
                        "Bypass",
                        "-Command",
                        &format!(
                            "Start-Process -FilePath '{}' -ArgumentList 'nvprofile' -WorkingDirectory '{}' -Verb RunAs",
                            bogdy_exe.display().to_string().replace('\'', "''"),
                            root.display().to_string().replace('\'', "''")
                        ),
                    ])
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .creation_flags(CREATE_NEW_CONSOLE)
                    .spawn()
                    .map_err(|e| format!("Failed to elevate victory-amd.exe nvprofile: {e}"))?;
                return Ok(
                    "Launched elevated victory-amd.exe nvprofile (accept UAC prompt to set NVIDIA shader heap)!".into()
                );
            }
        }
    }
    let fix_cmd = root.join("fix-nvidia-heap.cmd");
    if !fix_cmd.is_file() {
        return Err(format!("fix-nvidia-heap.cmd not found at {}", fix_cmd.display()));
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        use std::process::Stdio;
        const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;
        std::process::Command::new("cmd.exe")
            .args(["/C", &fix_cmd.to_string_lossy()])
            .current_dir(&root)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NEW_CONSOLE)
            .spawn()
            .map_err(|e| format!("Failed to start fix-nvidia-heap.cmd: {e}"))?;
    }
    Ok("Opened fix-nvidia-heap.cmd — accept UAC prompt to set 2048 MiB!".into())
}

pub fn run_larp_zip_logs() -> Result<String, String> {
    let larp_exe = resolve_bin_dir().join("larp.exe");
    if !larp_exe.is_file() {
        return Err("larp.exe not found in Larp\\bin\\".into());
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let out = std::process::Command::new(&larp_exe)
            .arg("zip-logs")
            .env("LARP_DATA_DIR", resolve_larp_root().join("data"))
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| format!("zip-logs failed: {e}"))?;
        if !out.status.success() {
            return Err("larp zip-logs returned an error".into());
        }
    }
    Ok("Bundled sanitized logs -> Larp\\logs\\larp-logs-*.zip".into())
}

pub fn launch_external_neuralscreen() -> Result<String, String> {
    let root = resolve_larp_root();
    let mut candidates = vec![root.join("NeuralScreen.exe")];
    if let Some(parent) = root.parent() {
        candidates.push(parent.join("NeuralScreen.exe"));
    }
    let Some(exe) = candidates.into_iter().find(|p| p.is_file()) else {
        return Err("External NeuralScreen.exe not found (M0 built-in Neural Clarity Shader is active!).".into());
    };
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        use std::process::Stdio;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        let dir = exe.parent().unwrap_or_else(|| Path::new("."));
        std::process::Command::new(&exe)
            .current_dir(dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NEW_PROCESS_GROUP)
            .spawn()
            .map_err(|e| format!("Could not launch NeuralScreen.exe: {e}"))?;
    }
    Ok("Launched NeuralScreen DLSS 5 — press Num5 to attach to Larp window!".into())
}

/// Optional external trainer helper discovery (no hardcoded user paths).
pub fn find_zrox_exe() -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::with_capacity(6);
    if let Ok(game_dir) = std::env::var("LARP_GAME_DIR") {
        let trimmed = game_dir.trim();
        if !trimmed.is_empty() {
            candidates.push(PathBuf::from(trimmed).join("Z-ROX.exe"));
        }
    }
    let root = resolve_larp_root();
    candidates.push(root.join("Z-ROX.exe"));
    if let Some(parent) = root.parent() {
        candidates.push(parent.join("Z-ROX.exe"));
    }
    candidates.push(root.join("mods").join("Z-ROX.exe"));
    candidates.push(resolve_bin_dir().join("Z-ROX.exe"));

    candidates.into_iter().find(|p| p.is_file())
}

#[cfg(windows)]
pub fn is_process_running(exe_name: &str) -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
        TH32CS_SNAPPROCESS,
    };
    let h = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if h == INVALID_HANDLE_VALUE || h.is_null() {
        return false;
    }
    let mut pe = PROCESSENTRY32W {
        dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
        ..unsafe { std::mem::zeroed() }
    };
    let mut found = false;
    let mut ok = unsafe { Process32FirstW(h, &mut pe) != 0 };
    while ok {
        let len = pe
            .szExeFile
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(pe.szExeFile.len());
        let name = String::from_utf16_lossy(&pe.szExeFile[..len]);
        if name.eq_ignore_ascii_case(exe_name) {
            found = true;
            break;
        }
        pe.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        ok = unsafe { Process32NextW(h, &mut pe) != 0 };
    }
    unsafe {
        let _ = CloseHandle(h);
    }
    found
}

#[cfg(not(windows))]
pub fn is_process_running(_exe_name: &str) -> bool {
    false
}

/// Runs `Z-ROX.exe` (one-shot CUI trainer injector) cleanly in the background with
/// `CREATE_NO_WINDOW` (zero focus-steal over borderless fullscreen!), duplicate-instance guard,
/// UAC fallback, and async stdout/stderr logging to `Larp\larpBoost\larp_boost.log`.
pub fn launch_zrox_mod() -> Result<String, String> {
    let Some(exe) = find_zrox_exe() else {
        let msg = "Z-ROX.exe not found in game folder or Larp\\".to_owned();
        crate::config::append_boost_log(&format!("[M0 Mod Menu] Z-ROX launch skipped: {msg}"));
        return Err(msg);
    };
    if is_process_running("Z-ROX.exe") {
        return Ok("Z-ROX.exe is already running!".into());
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        use std::process::Stdio;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let dir = exe.parent().unwrap_or_else(|| Path::new("."));
        crate::config::append_boost_log(&format!(
            "[M0 Mod Menu] Launching Z-ROX injector: {}",
            exe.display()
        ));
        match std::process::Command::new(&exe)
            .current_dir(dir)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .creation_flags(CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP)
            .spawn()
        {
            Ok(child) => {
                // Capture injector stdout/stderr asynchronously so Present/UI never blocks!
                let _ = std::thread::Builder::new()
                    .name("larp-boost-zrox-log".into())
                    .spawn(move || {
                        if let Ok(out) = child.wait_with_output() {
                            let stdout = String::from_utf8_lossy(&out.stdout);
                            let stderr = String::from_utf8_lossy(&out.stderr);
                            let summary = stdout
                                .lines()
                                .chain(stderr.lines())
                                .map(str::trim)
                                .filter(|l| !l.is_empty())
                                .take(4)
                                .collect::<Vec<_>>()
                                .join(" | ");
                            let code = out
                                .status
                                .code()
                                .map_or_else(|| "?".to_owned(), |c| c.to_string());
                            crate::config::append_boost_log(&format!(
                                "[M0 Mod Menu] Z-ROX.exe finished (code={code}): {}",
                                if summary.is_empty() {
                                    "<no output>"
                                } else {
                                    &summary
                                }
                            ));
                        }
                    });
            }
            Err(e) if e.raw_os_error() == Some(740) => {
                // ERROR_ELEVATION_REQUIRED: delegate cleanly to Shell Execute via PowerShell Start-Process
                std::process::Command::new("powershell.exe")
                    .args([
                        "-NoProfile",
                        "-WindowStyle",
                        "Hidden",
                        "-Command",
                        "Start-Process -FilePath $env:LARP_BOOST_ZROX -WorkingDirectory $env:LARP_BOOST_ZROX_DIR",
                    ])
                    .env("LARP_BOOST_ZROX", &exe)
                    .env("LARP_BOOST_ZROX_DIR", dir)
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .creation_flags(CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP)
                    .spawn()
                    .map_err(|e2| {
                        let msg = format!("Could not launch Z-ROX.exe (elevated): {e2}");
                        crate::config::append_boost_log(&format!("[M0 Mod Menu] {msg}"));
                        msg
                    })?;
                crate::config::append_boost_log(
                    "[M0 Mod Menu] Z-ROX.exe delegated via UAC Start-Process.",
                );
            }
            Err(e) => {
                let msg = format!("Could not launch Z-ROX.exe: {e}");
                crate::config::append_boost_log(&format!("[M0 Mod Menu] {msg}"));
                return Err(msg);
            }
        }
    }
    Ok(format!(
        "Injected {} (press F4 in-world for Z-ROX menu)!",
        exe.file_name().unwrap_or_default().to_string_lossy()
    ))
}

// ---------------------------------------------------------------------------
// Atomic Sync -> `Larp\options.ini` + `Larp\data\7952987A\settings.ini`
// ---------------------------------------------------------------------------

fn upsert_ini_key_styled(
    lines: &mut Vec<String>,
    section: Option<&str>,
    key: &str,
    value: &str,
    compact_eq: bool,
) {
    let formatted = if compact_eq {
        format!("{key}={value}")
    } else {
        format!("{key} = {value}")
    };

    let is_key_line = |l: &str| {
        let t = l.trim();
        !t.starts_with(';')
            && !t.starts_with('#')
            && !t.starts_with('[')
            && t.split_once('=')
                .is_some_and(|(k, _)| k.trim().eq_ignore_ascii_case(key))
    };

    if let Some(sec) = section {
        let header = format!("[{sec}]");
        if let Some(start) = lines
            .iter()
            .position(|l| l.trim().eq_ignore_ascii_case(&header))
        {
            let end = lines[start + 1..]
                .iter()
                .position(|l| l.trim().starts_with('['))
                .map_or(lines.len(), |n| start + 1 + n);
            let matches: Vec<usize> = (start + 1..end).filter(|&i| is_key_line(&lines[i])).collect();
            if let Some(&first) = matches.first() {
                lines[first] = formatted;
                // Deduplicate any stale duplicate lines of the same key within this section.
                for &dup in matches[1..].iter().rev() {
                    lines.remove(dup);
                }
                return;
            }
            let after = (start + 1..end)
                .rev()
                .find(|&i| {
                    let t = lines[i].trim();
                    !t.is_empty() && !t.starts_with(';') && !t.starts_with('#')
                })
                .unwrap_or(start);
            lines.insert(after + 1, formatted);
            return;
        }
        if !lines.is_empty() && !lines.last().is_some_and(|l| l.trim().is_empty()) {
            lines.push(String::new());
        }
        lines.push(header);
        lines.push(formatted);
    } else {
        let matches: Vec<usize> = (0..lines.len()).filter(|&i| is_key_line(&lines[i])).collect();
        if let Some(&first) = matches.first() {
            lines[first] = formatted;
            for &dup in matches[1..].iter().rev() {
                lines.remove(dup);
            }
        } else {
            lines.push(formatted);
        }
    }
}

pub fn upsert_ini_key(lines: &mut Vec<String>, section: Option<&str>, key: &str, value: &str) {
    upsert_ini_key_styled(lines, section, key, value, false);
}

/// Removes duplicate key lines within every `[section]` of an INI file (keeping the last
/// active value for each key so effective semantics match Larp's last-write-wins parser, placed
/// at the first occurrence's line so section comments stay right above the key).
fn dedup_ini_sections(lines: &mut Vec<String>) -> usize {
    use std::collections::HashMap;
    let mut removed = 0usize;
    let mut sec_start = 0usize;
    while sec_start < lines.len() {
        let mut sec_end = sec_start + 1;
        while sec_end < lines.len() && !lines[sec_end].trim().starts_with('[') {
            sec_end += 1;
        }
        let body_start = if lines[sec_start].trim().starts_with('[') {
            sec_start + 1
        } else {
            sec_start
        };
        let mut first_idx: HashMap<String, usize> = HashMap::new();
        let mut to_remove: Vec<usize> = Vec::new();
        for i in body_start..sec_end {
            let t = lines[i].trim();
            if t.is_empty() || t.starts_with(';') || t.starts_with('#') || t.starts_with('[') {
                continue;
            }
            if let Some((k_raw, _)) = t.split_once('=') {
                let k = k_raw.trim().to_ascii_lowercase();
                if k.is_empty() {
                    continue;
                }
                if let Some(&first) = first_idx.get(&k) {
                    // Keep the newest value in the original slot (preserving comments above `first`).
                    lines[first] = lines[i].clone();
                    to_remove.push(i);
                } else {
                    first_idx.insert(k, i);
                }
            }
        }
        for &idx in to_remove.iter().rev() {
            lines.remove(idx);
            removed += 1;
        }
        sec_start = sec_end - to_remove.len();
    }
    removed
}

/// Non-destructively cleans duplicate keys across all sections and removes any misplaced
/// `[picture] keep_graphics_pipelines` (which belongs under `[layer]` in Larp v1.3.1).
/// Only rewrites the file when at least one problematic line is actually found.
pub fn sanitize_larp_settings_ini_at(path: &Path) -> Result<usize, String> {
    if !path.is_file() {
        return Ok(0);
    }
    let existing =
        std::fs::read_to_string(path).map_err(|e| format!("read settings.ini failed: {e}"))?;
    let mut lines: Vec<String> = existing.lines().map(str::to_owned).collect();
    let before = lines.len();
    remove_ini_key(&mut lines, Some("picture"), "keep_graphics_pipelines");
    let misplaced = before.saturating_sub(lines.len());
    let dups = dedup_ini_sections(&mut lines);
    let total = misplaced + dups;
    if total > 0 {
        let mut out = lines.join("\n");
        out.push('\n');
        atomic_write_text(path, &out).map_err(|e| format!("write settings.ini failed: {e}"))?;
    }
    Ok(total)
}

fn read_ini_section_key(lines: &[String], section: &str, key: &str) -> Option<String> {
    let header = format!("[{section}]");
    let start = lines
        .iter()
        .position(|l| l.trim().eq_ignore_ascii_case(&header))?;
    let end = lines[start + 1..]
        .iter()
        .position(|l| l.trim().starts_with('['))
        .map_or(lines.len(), |n| start + 1 + n);
    let mut found = None;
    for l in &lines[start + 1..end] {
        let t = l.trim();
        if t.is_empty() || t.starts_with(';') || t.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = t.split_once('=')
            && k.trim().eq_ignore_ascii_case(key)
        {
            found = Some(v.trim().to_owned());
        }
    }
    found
}

const AMD_VODKA_DEFAULT_SCREEN_KEYS: &[&str] = &[
    "depth_of_field",
    "vignette",
    "aim_vignette",
    "dark_edges",
    "heat_haze",
];

fn repair_amd_vodka_picture_keys(
    lines: &mut Vec<String>,
    antilag2: bool,
    force_enforce: bool,
) -> usize {
    let mut changed = 0usize;
    for &key in AMD_VODKA_DEFAULT_SCREEN_KEYS {
        if let Some(cur) = read_ini_section_key(lines, "picture", key)
            && !cur.eq_ignore_ascii_case("default")
        {
            upsert_ini_key(lines, Some("picture"), key, "default");
            changed += 1;
        }
    }
    if let Some(cur) = read_ini_section_key(lines, "picture", "upscaler")
        && cur.eq_ignore_ascii_case("dlss")
    {
        upsert_ini_key(lines, Some("picture"), "upscaler", "fsr");
        changed += 1;
    }
    if let Some(cur) = read_ini_section_key(lines, "picture", "frame_generator")
        && cur.eq_ignore_ascii_case("dlss")
    {
        upsert_ini_key(lines, Some("picture"), "frame_generator", "fsr");
        changed += 1;
    }
    let ray_cur = read_ini_section_key(lines, "picture", "ray_reconstruction");
    if force_enforce {
        if ray_cur.as_deref().is_none_or(|v| !v.eq_ignore_ascii_case("off")) {
            upsert_ini_key(lines, Some("picture"), "ray_reconstruction", "off");
            changed += 1;
        }
    } else if ray_cur.is_some_and(|v| !v.eq_ignore_ascii_case("off")) {
        upsert_ini_key(lines, Some("picture"), "ray_reconstruction", "off");
        changed += 1;
    }
    let reflex_cur = read_ini_section_key(lines, "picture", "reflex");
    if force_enforce {
        if reflex_cur.as_deref().is_none_or(|v| !v.eq_ignore_ascii_case("off")) {
            upsert_ini_key(lines, Some("picture"), "reflex", "off");
            changed += 1;
        }
    } else if reflex_cur.is_some_and(|v| !v.eq_ignore_ascii_case("off")) {
        upsert_ini_key(lines, Some("picture"), "reflex", "off");
        changed += 1;
    }
    let al2_target = if antilag2 { "on" } else { "off" };
    let al2_cur = read_ini_section_key(lines, "picture", "antilag2");
    if force_enforce {
        if al2_cur
            .as_deref()
            .is_none_or(|v| !v.eq_ignore_ascii_case(al2_target))
        {
            upsert_ini_key(lines, Some("picture"), "antilag2", al2_target);
            changed += 1;
        }
    } else if al2_cur.is_some_and(|v| !v.eq_ignore_ascii_case(al2_target)) {
        upsert_ini_key(lines, Some("picture"), "antilag2", al2_target);
        changed += 1;
    }
    changed
}

/// Sanitizes AMD-incompatible or shader-cache-invalidating `[picture]` entries in VODKA's
/// `settings.ini` on boot (rewrites stale `upscaler`/`frame_generator = dlss` to `fsr`,
/// forces `ray_reconstruction = off` / `reflex = off`, restores screen-effect shader strips to
/// `default` so `amdxc64.dll` does not bypass pre-translated shaders). Only writes when needed.
pub fn sanitize_amd_vodka_settings_ini_at(path: &Path, antilag2: bool) -> Result<usize, String> {
    if !path.is_file() {
        return Ok(0);
    }
    let existing =
        std::fs::read_to_string(path).map_err(|e| format!("read settings.ini failed: {e}"))?;
    let mut lines: Vec<String> = existing.lines().map(str::to_owned).collect();
    let changed = repair_amd_vodka_picture_keys(&mut lines, antilag2, false);
    if changed > 0 {
        let _ = dedup_ini_sections(&mut lines);
        let mut out = lines.join("\n");
        out.push('\n');
        atomic_write_text(path, &out).map_err(|e| format!("write settings.ini failed: {e}"))?;
        invalidate_fg_cache();
    }
    Ok(changed)
}

fn remove_ini_key(lines: &mut Vec<String>, section: Option<&str>, key: &str) {
    let is_key_line = |l: &str| {
        let t = l.trim();
        !t.starts_with(';')
            && !t.starts_with('#')
            && !t.starts_with('[')
            && t.split_once('=')
                .is_some_and(|(k, _)| k.trim().eq_ignore_ascii_case(key))
    };
    if let Some(sec) = section {
        let header = format!("[{sec}]");
        if let Some(start) = lines
            .iter()
            .position(|l| l.trim().eq_ignore_ascii_case(&header))
        {
            let end = lines[start + 1..]
                .iter()
                .position(|l| l.trim().starts_with('['))
                .map_or(lines.len(), |n| start + 1 + n);
            for i in (start + 1..end).rev() {
                if is_key_line(&lines[i]) {
                    lines.remove(i);
                }
            }
        }
    } else {
        lines.retain(|l| !is_key_line(l));
    }
}

#[derive(Default)]
struct StrictOptionsSchema {
    allowed: std::collections::HashSet<String>,
    defaults: std::collections::HashMap<String, String>,
    allowed_values: std::collections::HashMap<String, Vec<String>>,
}

impl StrictOptionsSchema {
    /// Normalizes any candidate value for `key` so it is guaranteed to satisfy both the `$opt`
    /// default convention (`on`/`off` vs `1`/`0` vs `default`) and any explicit `-notin '...'`
    /// whitelist parsed from `bin\launch.ps1` / `bin\options.ps1`.
    fn coerce_value(&self, key: &str, raw_val: &str) -> String {
        let k = key.to_ascii_lowercase();
        let v = raw_val.trim().to_ascii_lowercase();
        let def = self.defaults.get(&k).map(String::as_str);
        let list = self.allowed_values.get(&k);

        let wants_on_off = list.is_some_and(|vals| {
            vals.iter().any(|x| x == "on")
                && vals.iter().any(|x| x == "off")
                && !vals.iter().any(|x| x == "1" || x == "0")
        }) || matches!(def, Some("on" | "off"));

        let wants_01 = !wants_on_off
            && (list.is_some_and(|vals| {
                vals.iter().any(|x| x == "0")
                    && vals.iter().any(|x| x == "1")
                    && !vals.iter().any(|x| x == "on" || x == "off")
            }) || matches!(def, Some("0" | "1")));

        let mut cand = if wants_on_off {
            match v.as_str() {
                "on" | "1" | "true" | "yes" => "on".to_owned(),
                "off" | "0" | "false" | "no" => "off".to_owned(),
                "default" | "auto" => def.unwrap_or("on").to_owned(),
                _ => v,
            }
        } else if wants_01 {
            match v.as_str() {
                "on" | "1" | "true" | "yes" => "1".to_owned(),
                "off" | "0" | "false" | "no" => "0".to_owned(),
                "default" | "auto" => def.unwrap_or("0").to_owned(),
                _ => v,
            }
        } else {
            v
        };

        if let Some(vals) = list {
            if !vals.iter().any(|x| x == &cand) {
                if let Some(d) = def
                    && vals.iter().any(|x| x == d)
                {
                    cand = d.to_owned();
                } else if let Some(first) = vals.first() {
                    cand = first.clone();
                }
            }
            return cand;
        }

        if k == "frame_rate" && !matches!(cand.as_str(), "30" | "40" | "60") {
            return def
                .filter(|d| matches!(*d, "30" | "40" | "60"))
                .unwrap_or("60")
                .to_owned();
        }
        if k == "stream_budget" && !is_valid_strict_stream_budget(&cand) {
            return def
                .filter(|d| is_valid_strict_stream_budget(d))
                .unwrap_or("default")
                .to_owned();
        }
        if k == "fsr_fg_version" && !is_valid_strict_fsr_fg_version(&cand) {
            return def
                .filter(|d| is_valid_strict_fsr_fg_version(d))
                .unwrap_or("default")
                .to_owned();
        }
        cand
    }
}

fn parse_ps_string_literals(expr: &str) -> Vec<String> {
    let bytes = expr.as_bytes();
    let len = bytes.len();
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < len {
        let b = bytes[i];
        if b == b'{' || b == b';' || b == b'#' {
            break;
        }
        if b == b'\'' || b == b'"' {
            let q = b;
            i += 1;
            let start = i;
            while i < len && bytes[i] != q {
                if q == b'"' && bytes[i] == b'`' && i + 1 < len {
                    i += 2;
                    continue;
                }
                i += 1;
            }
            if i <= len {
                let val = expr[start..i].trim().to_ascii_lowercase();
                if !val.is_empty() && !val.contains('$') {
                    out.push(val);
                }
            }
            if i < len {
                i += 1;
            }
        } else {
            i += 1;
        }
    }
    out
}

/// Parses strict `options.ini` schema (allowed keys, `$opt` default values, and `-notin` value
/// allowlists) from `bin\options.ps1` or `bin\launch.ps1` across all Larp builds & forks.
fn parse_strict_options_schema(src: &str) -> StrictOptionsSchema {
    let mut schema = StrictOptionsSchema::default();
    let src = src.trim_start_matches('\u{FEFF}');
    let bytes = src.as_bytes();
    let len = bytes.len();

    // 1. Scan every `@{ ... }` hashtable literal and capture `key = default_val` entries.
    let mut i = 0usize;
    while i + 1 < len {
        if bytes[i] == b'@' && bytes[i + 1] == b'{' {
            let pre_start = i.saturating_sub(40);
            let pre = src[pre_start..i].to_ascii_lowercase();
            let is_opt_table = pre.contains("$opt") || pre.contains("$default");

            let body_start = i + 2;
            let mut depth = 1i32;
            let mut j = body_start;
            let mut in_sq = false;
            let mut in_dq = false;
            let mut in_comment = false;
            let mut block_entries: Vec<(String, Option<String>)> = Vec::new();
            let mut line_start = body_start;

            let flush_entry = |seg: &str, out: &mut Vec<(String, Option<String>)>| {
                for stmt in seg.split(';') {
                    let s = stmt.trim();
                    if s.is_empty() || s.starts_with('#') {
                        continue;
                    }
                    if let Some((lhs, rhs)) = s.split_once('=') {
                        let k = lhs
                            .trim()
                            .trim_matches(|c| c == '\'' || c == '"')
                            .trim()
                            .to_ascii_lowercase();
                        if !k.is_empty()
                            && k.bytes()
                                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
                        {
                            let v_raw = rhs
                                .trim()
                                .trim_matches(|c| c == '\'' || c == '"')
                                .trim()
                                .to_ascii_lowercase();
                            let v_opt = if !v_raw.is_empty()
                                && !v_raw.contains('$')
                                && !v_raw.contains('(')
                                && !v_raw.contains('{')
                            {
                                Some(v_raw)
                            } else {
                                None
                            };
                            out.push((k, v_opt));
                        }
                    }
                }
            };

            while j < len && depth > 0 {
                let b = bytes[j];
                if in_comment {
                    if b == b'\n' {
                        in_comment = false;
                        line_start = j + 1;
                    }
                    j += 1;
                    continue;
                }
                if in_sq {
                    if b == b'\'' {
                        in_sq = false;
                    }
                    j += 1;
                    continue;
                }
                if in_dq {
                    if b == b'`' && j + 1 < len {
                        j += 2;
                        continue;
                    }
                    if b == b'"' {
                        in_dq = false;
                    }
                    j += 1;
                    continue;
                }
                match b {
                    b'#' => {
                        if depth == 1 && j > line_start {
                            flush_entry(&src[line_start..j], &mut block_entries);
                        }
                        in_comment = true;
                    }
                    b'\'' => in_sq = true,
                    b'"' => in_dq = true,
                    b'{' => depth += 1,
                    b'}' => {
                        if depth == 1 && j > line_start {
                            flush_entry(&src[line_start..j], &mut block_entries);
                        }
                        depth -= 1;
                    }
                    b'\n' => {
                        if depth == 1 && j > line_start {
                            flush_entry(&src[line_start..j], &mut block_entries);
                        }
                        line_start = j + 1;
                    }
                    _ => {}
                }
                j += 1;
            }

            let looks_like_schema = is_opt_table
                || block_entries.iter().any(|(k, _)| {
                    matches!(
                        k.as_str(),
                        "stream_budget"
                            | "frame_rate"
                            | "output_size"
                            | "resolution"
                            | "upscaler"
                            | "fg_hudless"
                    )
                });
            if looks_like_schema {
                for (k, v_opt) in block_entries {
                    if let Some(v) = v_opt {
                        schema.defaults.entry(k.clone()).or_insert(v);
                    }
                    schema.allowed.insert(k);
                }
            }
            i = j;
        } else {
            i += 1;
        }
    }

    // 2. Pick up explicit `$opt['foo']` lookups + `-notin 'a', 'b'` discrete value allowlists.
    for line in src.lines() {
        let code = line.split('#').next().unwrap_or("");
        let low = code.to_ascii_lowercase();
        let mut rest = low.as_str();
        while let Some(pos) = rest.find("$opt[") {
            let after = &rest[pos + 5..];
            if let Some(end) = after.find(']') {
                let k = after[..end]
                    .trim()
                    .trim_matches(|c| c == '\'' || c == '"')
                    .trim();
                let tail = &after[end + 1..];
                if !k.is_empty()
                    && k.bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
                {
                    schema.allowed.insert(k.to_owned());
                    let tail_trim = tail.trim_start();
                    if let Some(after_op) = tail_trim
                        .strip_prefix("-notin")
                        .or_else(|| tail_trim.strip_prefix("-inotin"))
                    {
                        let vals = parse_ps_string_literals(after_op);
                        if !vals.is_empty() {
                            schema.allowed_values.insert(k.to_owned(), vals);
                        }
                    }
                }
                rest = tail;
            } else {
                break;
            }
        }
    }

    schema
}

/// Extracts valid `options.ini` keys from Larp's strict `bin\options.ps1` / `bin\launch.ps1`,
/// which throws `"not an option"` on any key not present in its `$opt = @{ ... }` schema table.
pub fn parse_allowed_keys_from_options_ps1(src: &str) -> std::collections::HashSet<String> {
    parse_strict_options_schema(src).allowed
}

enum OptionsIniSchema {
    /// Strict `bin\options.ps1` / `bin\launch.ps1` detected — ONLY these keys & values are accepted.
    StrictAllowed(StrictOptionsSchema),
    /// Strict `bin\options.ps1` detected, but schema couldn't be parsed — never append new keys.
    StrictPreserveExistingOnly,
    /// Legacy / custom `launch.ps1` without strict `options.ps1`.
    Permissive { allow_card_budget: bool },
}

fn detect_options_ini_schema(options_ini_path: &Path) -> OptionsIniSchema {
    let Some(larp_root) = options_ini_path.parent() else {
        return OptionsIniSchema::Permissive {
            allow_card_budget: true,
        };
    };
    let bin_dir = larp_root.join("bin");
    let opts_ps1 = bin_dir.join("options.ps1");
    if let Ok(src) = std::fs::read_to_string(&opts_ps1) {
        let schema = parse_strict_options_schema(&src);
        if !schema.allowed.is_empty() {
            return OptionsIniSchema::StrictAllowed(schema);
        }
        return OptionsIniSchema::StrictPreserveExistingOnly;
    }
    let launch_ps1 = bin_dir.join("launch.ps1");
    if let Ok(src) = std::fs::read_to_string(&launch_ps1) {
        let low = src.to_ascii_lowercase();
        if low.contains("not an option") || low.contains("-notin") {
            let schema = parse_strict_options_schema(&src);
            if !schema.allowed.is_empty() {
                return OptionsIniSchema::StrictAllowed(schema);
            }
            return OptionsIniSchema::StrictPreserveExistingOnly;
        }
        return OptionsIniSchema::Permissive {
            allow_card_budget: low.contains("card_budget"),
        };
    }
    OptionsIniSchema::Permissive {
        allow_card_budget: true,
    }
}

fn is_valid_strict_stream_budget(v: &str) -> bool {
    v == "default"
        || (!v.is_empty()
            && v.len() <= 7
            && !v.starts_with('0')
            && v.bytes().all(|b| b.is_ascii_digit()))
}

fn is_valid_strict_fsr_fg_version(v: &str) -> bool {
    if v == "default" {
        return true;
    }
    let parts: Vec<&str> = v.split('.').collect();
    (1..=3).contains(&parts.len())
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
}

fn sanitize_unsupported_options_lines(
    lines: &mut [String],
    schema: &StrictOptionsSchema,
) -> usize {
    let mut cleaned = 0usize;
    for line in lines.iter_mut() {
        let t = line.trim();
        if t.is_empty() || t.starts_with(';') || t.starts_with('#') {
            continue;
        }
        if t.starts_with('[') {
            *line = format!("; [M0-cleaned unsupported section] {t}");
            cleaned += 1;
            continue;
        }
        if let Some((k_raw, v_raw)) = t.split_once('=') {
            let k = k_raw.trim().to_ascii_lowercase();
            let v = v_raw
                .split([';', '#'])
                .next()
                .unwrap_or("")
                .trim()
                .to_ascii_lowercase();
            if !k.is_empty() && !schema.allowed.contains(&k) {
                *line = format!("; [M0-cleaned unsupported key] {t}");
                cleaned += 1;
            } else if !k.is_empty() {
                let coerced = schema.coerce_value(&k, &v);
                if coerced != v {
                    *line = format!("{k} = {coerced}");
                    cleaned += 1;
                }
            }
        } else {
            *line = format!("; [M0-cleaned malformed line] {t}");
            cleaned += 1;
        }
    }
    cleaned
}

/// Auto-repairs `Larp\options.ini` against `Larp\bin\options.ps1` (if strict Larp `2026.12.05+`),
/// commenting out any unsupported keys (such as `card_budget = default`) that would cause
/// `options.ps1` to throw `"not an option"` on launch. Returns the number of cleaned lines.
pub fn repair_options_ini_at(path: &Path) -> Result<usize, String> {
    if !path.is_file() {
        return Ok(0);
    }
    let schema = detect_options_ini_schema(path);
    let existing =
        std::fs::read_to_string(path).map_err(|e| format!("read options.ini failed: {e}"))?;
    let mut lines: Vec<String> = existing
        .trim_start_matches('\u{FEFF}')
        .lines()
        .map(str::to_owned)
        .collect();

    let cleaned = match schema {
        OptionsIniSchema::StrictAllowed(ref allowed) => {
            sanitize_unsupported_options_lines(&mut lines, allowed)
        }
        OptionsIniSchema::StrictPreserveExistingOnly => {
            let mut n = 0usize;
            for line in lines.iter_mut() {
                let t = line.trim();
                if !t.starts_with(';')
                    && !t.starts_with('#')
                    && t.split_once('=')
                        .is_some_and(|(k, _)| k.trim().eq_ignore_ascii_case("card_budget"))
                {
                    *line = format!("; [M0-cleaned unsupported key] {t}");
                    n += 1;
                }
            }
            n
        }
        OptionsIniSchema::Permissive { .. } => 0,
    };

    if cleaned > 0 {
        let mut out = lines.join("\r\n");
        out.push_str("\r\n");
        atomic_write_text(path, &out).map_err(|e| format!("write options.ini failed: {e}"))?;
    }
    Ok(cleaned)
}

pub fn sync_options_ini_at(
    path: &Path,
    cfg: &BoostConfig,
    hw: &HardwareProfile,
) -> Result<(), String> {
    let existing = match std::fs::read_to_string(path) {
        Ok(s) => s,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(format!("read options.ini failed: {e}")),
    };
    if path.is_file() {
        let bak = path.with_extension("ini.pre-boost.bak");
        if !bak.exists() {
            let _ = std::fs::copy(path, &bak);
        }
    }

    let schema = detect_options_ini_schema(path);
    let mut lines: Vec<String> = existing
        .trim_start_matches('\u{FEFF}')
        .lines()
        .map(str::to_owned)
        .collect();

    let eff_stream = if cfg.auto_vram_tuning {
        hw.recommended_stream_budget_mb()
    } else {
        cfg.stream_budget_mb
    };
    let stream_str = if eff_stream == 0 {
        "default".to_owned()
    } else {
        eff_stream.to_string()
    };
    let card_str = if cfg.card_budget_mb == 0 {
        "default".to_owned()
    } else {
        cfg.card_budget_mb.to_string()
    };
    let eff_alias = if cfg.dlss5_enabled
        && (hw.is_amd || (hw.vram_mb > 0 && hw.vram_mb <= 12_288))
    {
        crate::config::AliasShareMode::Shared
    } else if cfg.dlss5_enabled && hw.vram_mb <= 18_432 {
        // Leave unset (Auto) on <=18 GiB GPUs with external DLSS 5 so the separate 2-3.5 GB worker
        // device stays under the ~15 GB WDDM budget without triggering LARP_RESIDENCY_ALIAS_POOL=1.
        crate::config::AliasShareMode::Auto
    } else if cfg.auto_vram_tuning {
        hw.recommended_alias_share()
    } else {
        cfg.alias_share
    };
    let alias_str = eff_alias.env_val().unwrap_or("default");
    let eff_rt_pos = if cfg.auto_vram_tuning {
        hw.recommended_rt_positions_mb()
    } else {
        cfg.rt_positions_mb
    };
    let rt_pos_str = if eff_rt_pos == 0 {
        "default".to_owned()
    } else {
        eff_rt_pos.to_string()
    };
    let eff_kept_mips = if cfg.auto_vram_tuning {
        hw.recommended_kept_mips_mb()
    } else {
        cfg.kept_mips_mb
    };
    let eff_ds_staging =
        if (cfg.auto_vram_tuning || cfg.dlss5_enabled) && (hw.is_amd || hw.logical_cpus <= 12) {
            cfg.dstorage_staging_mb.min(64)
        } else {
            cfg.dstorage_staging_mb
        };
    let ds_workers_str = if cfg.dstorage_workers == 0 {
        "default".to_owned()
    } else {
        cfg.dstorage_workers.to_string()
    };

    let pairs: Vec<(&str, String)> = if cfg.is_stock_clean() {
        vec![
            ("stream_budget", stream_str),
            ("card_budget", card_str),
            ("alias_share", "default".to_owned()),
            ("rt_positions_mb", rt_pos_str),
            ("memory_orphans", "0".to_owned()),
            ("display_mode", "borderless".to_owned()),
            ("borderless_flip", "default".to_owned()),
            ("stretch", "0".to_owned()),
            ("hdr", "0".to_owned()),
            ("dlss_preset", "default".to_owned()),
            ("pipeline_wait_ms", "default".to_owned()),
            ("preload_threads", "default".to_owned()),
            ("pipeline_hold_priority", "default".to_owned()),
            ("subrender_workers", "default".to_owned()),
            ("cores", "fast".to_owned()),
            ("dstorage_staging_mb", "default".to_owned()),
            ("dstorage_workers", "default".to_owned()),
            ("dstorage_cache_gb", "default".to_owned()),
            ("xma_priority", "default".to_owned()),
            ("audio_lock", "0".to_owned()),
            ("prompts", "default".to_owned()),
            ("mouse_camera", "default".to_owned()),
            ("keyboard_driving", "default".to_owned()),
            ("flight_mouse", "default".to_owned()),
            ("fg_hudless", "default".to_owned()),
            ("fg_pace_made", "default".to_owned()),
            ("even_pacing", "0".to_owned()),
            ("antilag2", "0".to_owned()),
            ("fsr_fg_version", "default".to_owned()),
            ("no_tearing", "0".to_owned()),
            ("keep_drawn_pipelines", "default".to_owned()),
            ("keep_world_load", "0".to_owned()),
            ("texture_at_cache", "0".to_owned()),
            ("copy_memo", "0".to_owned()),
            ("descriptor_stripes", "0".to_owned()),
            ("kept_mips_mb", "default".to_owned()),
            ("nvidia_shadow_replace", "default".to_owned()),
            ("reflex_sleep", "default".to_owned()),
            ("keep_game_taa", "default".to_owned()),
            ("ds_triggers", u8::from(cfg.ds_triggers).to_string()),
            ("trainer", "0".to_owned()),
            ("perf_overlay", "0".to_owned()),
            ("d3d12_debug", "0".to_owned()),
        ]
    } else {
        let prompts_str = match cfg.prompts_mode {
            crate::config::PromptsModeOpt::Auto => "default",
            other => other.env_val(),
        };
        let kept_mips_str = if eff_kept_mips == 0 {
            "default".to_owned()
        } else {
            eff_kept_mips.to_string()
        };
        vec![
            ("stream_budget", stream_str),
            ("card_budget", card_str),
            ("alias_share", alias_str.to_owned()),
            ("rt_positions_mb", rt_pos_str),
            ("memory_orphans", u8::from(cfg.memory_orphans).to_string()),
            ("display_mode", cfg.display_mode.env_val().to_owned()),
            ("borderless_flip", cfg.borderless_flip.ini_val().to_owned()),
            ("stretch", u8::from(cfg.stretch_aspect).to_string()),
            ("hdr", u8::from(cfg.hdr_enabled).to_string()),
            ("dlss_preset", if hw.supports_dlss() { cfg.dlss_preset.env_val() } else { "default" }.to_owned()),
            ("pipeline_wait_ms", cfg.pipeline_wait_ms.to_string()),
            (
                "preload_threads",
                cfg.preload_threads
                    .env_val()
                    .unwrap_or("default")
                    .to_owned(),
            ),
            (
                "pipeline_hold_priority",
                cfg.pipeline_hold_prio.ini_val().to_owned(),
            ),
            (
                "subrender_workers",
                cfg.subrender_workers
                    .env_val()
                    .unwrap_or("default")
                    .to_owned(),
            ),
            ("cores", cfg.cores_mode.env_val().to_owned()),
            ("dstorage_staging_mb", eff_ds_staging.to_string()),
            ("dstorage_workers", ds_workers_str),
            ("dstorage_cache_gb", cfg.dstorage_cache_gb.to_string()),
            (
                "xma_priority",
                if cfg.audio_guard_xma { "2" } else { "1" }.to_owned(),
            ),
            ("audio_lock", u8::from(cfg.audio_guard_xma).to_string()),
            ("prompts", prompts_str.to_owned()),
            ("mouse_camera", cfg.mouse_camera.ini_val().to_owned()),
            (
                "keyboard_driving",
                if cfg.keyboard_driving { "1" } else { "default" }.to_owned(),
            ),
            (
                "flight_mouse",
                if cfg.flight_mouse { "1" } else { "default" }.to_owned(),
            ),
            (
                "fg_hudless",
                if cfg.fg_hudless { "default" } else { "0" }.to_owned(),
            ),
            (
                "fg_pace_made",
                if cfg.fg_pace_made { "default" } else { "0" }.to_owned(),
            ),
            ("even_pacing", u8::from(cfg.even_pacing).to_string()),
            (
                "antilag2",
                if hw.is_amd && cfg.amd_antilag2 { "1" } else { "0" }.to_owned(),
            ),
            (
                "fsr_fg_version",
                if hw.is_amd
                    || cfg.frame_generator_choice == crate::config::FrameGeneratorChoiceMode::Fsr
                {
                    cfg.fsr_fg_version.ini_val()
                } else {
                    "default"
                }
                .to_owned(),
            ),
            ("no_tearing", u8::from(cfg.no_tearing).to_string()),
            (
                "keep_drawn_pipelines",
                if cfg.keep_drawn_pipelines { "default" } else { "0" }.to_owned(),
            ),
            ("keep_world_load", u8::from(cfg.keep_world_load).to_string()),
            ("texture_at_cache", u8::from(cfg.texture_at_cache).to_string()),
            ("copy_memo", u8::from(cfg.copy_memo).to_string()),
            (
                "descriptor_stripes",
                cfg.descriptor_stripes.ini_val().to_owned(),
            ),
            ("kept_mips_mb", kept_mips_str),
            (
                "nvidia_shadow_replace",
                if hw.is_nvidia {
                    cfg.nvidia_shadow_replace.ini_val()
                } else {
                    "default"
                }
                .to_owned(),
            ),
            (
                "reflex_sleep",
                if !hw.is_nvidia || cfg.reflex_sleep {
                    "default"
                } else {
                    "0"
                }
                .to_owned(),
            ),
            (
                "keep_game_taa",
                if cfg.keep_game_taa { "1" } else { "default" }.to_owned(),
            ),
            ("ds_triggers", u8::from(cfg.ds_triggers).to_string()),
            ("trainer", u8::from(cfg.trainer_compat).to_string()),
            (
                "perf_overlay",
                u8::from(cfg.larp_perf_overlay_boot).to_string(),
            ),
            ("d3d12_debug", "0".to_owned()),
        ]
    };

    match &schema {
        OptionsIniSchema::StrictAllowed(strict) => {
            let cleaned = sanitize_unsupported_options_lines(&mut lines, strict);
            if cleaned > 0 {
                crate::config::append_boost_log(&format!(
                    "[M0 Mod Menu] Cleaned/normalized {cleaned} options.ini line(s) for strict Larp launch.ps1"
                ));
            }
            for (k, v) in pairs {
                let kl = k.to_ascii_lowercase();
                if strict.allowed.contains(&kl) {
                    let safe_v = strict.coerce_value(&kl, &v);
                    upsert_ini_key(&mut lines, None, k, &safe_v);
                }
            }
        }
        OptionsIniSchema::StrictPreserveExistingOnly => {
            // Defensive fallback: only update active keys already present in options.ini (never append unknown keys!)
            let present: std::collections::HashSet<String> = lines
                .iter()
                .filter_map(|l| {
                    let t = l.trim();
                    if t.is_empty() || t.starts_with(';') || t.starts_with('#') || t.starts_with('[') {
                        return None;
                    }
                    t.split_once('=').map(|(k, _)| k.trim().to_ascii_lowercase())
                })
                .collect();
            for (k, v) in pairs {
                let kl = k.to_ascii_lowercase();
                if kl != "card_budget" && present.contains(&kl) {
                    upsert_ini_key(&mut lines, None, k, &v);
                }
            }
        }
        OptionsIniSchema::Permissive { allow_card_budget } => {
            for (k, v) in pairs {
                if !allow_card_budget && k.eq_ignore_ascii_case("card_budget") {
                    continue;
                }
                upsert_ini_key(&mut lines, None, k, &v);
            }
            if cfg.fps_cap == 0
                && !matches!(
                    cfg.active_profile,
                    crate::config::ActiveProfile::Template(crate::config::SmartPreset::StockClean)
                )
            {
                let has_60_cap = lines.iter().any(|l| {
                    let t = l.trim();
                    !t.starts_with(';')
                        && !t.starts_with('#')
                        && t.split_once('=').is_some_and(|(k, v)| {
                            k.trim().eq_ignore_ascii_case("frame_rate")
                                && v.split([';', '#']).next().unwrap_or("").trim() == "60"
                        })
                });
                if has_60_cap {
                    upsert_ini_key(&mut lines, None, "frame_rate", "unlimited");
                }
            }
        }
    }

    let mut out = lines.join("\r\n");
    out.push_str("\r\n");
    atomic_write_text(path, &out).map_err(|e| format!("write options.ini failed: {e}"))
}

/// Shader-hash-safe `[untested]` CPU draw-call & texture knobs for City-Safe Max RT profiles
/// using Larp v1.3.x's current `settings.ini` key names (`texture_level_bias`,
/// `texture_upgrades_a_frame`, `object_detail_distance`).
/// IMPORTANT: Never change RT/GI/Reflection/Lighting/Volumetrics/Shadow quality permutations away
/// from `default`, because Larp's HLSL replacement shaders in `bin\shader-replace\` match the
/// Xbox title's exact built-in shader hashes — changing those permutations drops unreplaced RT
/// compute dispatches (`0x80070057`) and causes milky/washed-out fog!
const MAX_RT_CITY_SAFE_UNTESTED: &[(&str, &str)] = &[
    // --- Shader-Hash-Safe Sharp Textures & Fast Streaming (Larp v1.3.x names) ---
    ("texture_level_bias", "-0.5"),
    ("texture_upgrades_a_frame", "20"),
    // --- Shader-Hash-Safe City CPU Draw-Call Slashers ---
    ("small_cull_threshold", "2"),
    ("object_detail_distance", "0.75"),
    ("grass_lod", "0.5"),
    ("shadow_grass_shadows", "low"),
    ("shadow_particle_shadows", "off"),
    ("decal_quality", "medium"),
    ("hair_simulation_quality", "low"),
    ("fur_display_quality", "low"),
];

/// Obsolete pre-v1.3 `[untested]` key names renamed by Larp v1.3.0+ — scrubbed cleanly on sync so
/// Larp never logs unknown-key warnings or carries stale duplicate entries.
const LEGACY_RENAMED_UNTESTED_KEYS: &[&str] = &[
    "manual_mip_bias",
    "max_tex_upgrades_per_frame",
    "lod_scale",
];

/// Legacy shader-permutation keys written by v2.1.0 that MUST be restored to `default` whenever
/// `; [LarpBoost:MaxRtCitySafe]` is present so all 85 Larp RT replacement shaders match 100%!
const SHADER_HASH_SENSITIVE_UNTESTED: &[&str] = &[
    "global_illumination_quality",
    "reflection_quality",
    "lighting_quality",
    "rt_directional_shadows",
    "rt_local_shadows",
    "rt_dynamic_shadows",
    "rt_lod_light_shadows",
    "bvh_quality",
    "volumetrics_quality",
    "water_quality",
    "pom_quality",
    "ssro_sample_count",
    "directional_shadow_quality",
    "local_shadow_quality",
    "shadow_long_shadows",
    "tree_tessellation_enabled",
    "vehicle_hd_count",
    "imposter_quality",
    "mirror_quality",
];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NvidiaDlssRuntimeStatus {
    pub dlss_present: bool,
    pub streamline_present: bool,
    pub dlssg_present: bool,
    pub reflex_present: bool,
    pub pcl_present: bool,
    pub latewarp_plugin_present: bool,
    pub latewarp_ngx_present: bool,
    pub streamline_dir: Option<PathBuf>,
    pub host_latewarp_advertised: bool,
    pub is_vodka_fw_patched: bool,
}

impl NvidiaDlssRuntimeStatus {
    pub fn has_streamline_fg(&self) -> bool {
        self.streamline_present && self.dlssg_present
    }

    pub fn has_reflex_streamline(&self) -> bool {
        self.streamline_present && self.reflex_present && self.pcl_present
    }

    pub fn has_latewarp_dlls(&self) -> bool {
        (self.has_reflex_streamline()
            && self.latewarp_plugin_present
            && self.latewarp_ngx_present)
            || (self.dlss_present && self.latewarp_ngx_present)
    }

    pub fn reflex2_status_badge(&self) -> &'static str {
        if self.has_latewarp_dlls() && (self.host_latewarp_advertised || self.is_vodka_fw_patched) {
            "READY (Latewarp + Host)"
        } else if self.dlss_present && self.latewarp_ngx_present && !self.latewarp_plugin_present {
            "READY (NGX Latewarp)"
        } else if self.has_latewarp_dlls() {
            "DLLs Staged (Host Pending)"
        } else if self.has_reflex_streamline() {
            "Reflex 1 Ready (No Latewarp)"
        } else {
            "Streamline Missing"
        }
    }

    pub fn short_badge(&self, mfg_ready: bool) -> &'static str {
        if self.dlss_present && self.has_streamline_fg() && mfg_ready {
            "DLSS + Streamline + MFG"
        } else if self.dlss_present && self.has_streamline_fg() {
            "DLSS + Streamline FG"
        } else if self.dlss_present {
            "DLSS Upscaler"
        } else {
            "Stock / No DLSS DLLs"
        }
    }
}

/// Resolves the canonical Streamline staging directory for Larp (`<Larp>\bin\streamline`),
/// VODKA (`<Vodka>\streamline`), or VIctory Bogdy (`<Bogdy>\streamline`).
pub fn resolve_streamline_dir_for_root(root: &Path) -> PathBuf {
    if root.join("vodka-continued.exe").is_file()
        || root.join("vodka-continued-launcher.exe").is_file()
        || root.join("vodka.exe").is_file()
        || root.join("vodka-launcher.exe").is_file()
        || root.join("victory-amd.exe").is_file()
        || root.join("tequila.exe").is_file()
        || root.join("leonida.exe").is_file()
        || root.join("Mandy.exe").is_file()
    {
        root.join("streamline")
    } else {
        root.join("bin").join("streamline")
    }
}

/// Returns `true` when log output shows the host emulator build advertises `kFeatureLatewarp`,
/// `sl.latewarp`, or VODKA's native `NVIDIA Reflex 2 (NGX)` Frame Warp.
pub fn log_text_advertises_latewarp(text: &str) -> bool {
    let low = text.to_ascii_lowercase();
    low.contains("kfeaturelatewarp")
        || low.contains("sl.latewarp")
        || low.contains("latewarp: enabled")
        || low.contains("latewarp supported")
        || low.contains("nvidia reflex 2 (ngx)")
        || low.contains("nvngx_latewarp")
        || low.contains("vodka-fw")
        || low.contains("frame_warp = on")
        || low.contains("larp_reflex2")
        || low.contains("larp_latewarp")
}

/// Scans recent Larp / VODKA logs (plus `vodka-stock.exe` / `whiskey-stock.exe` patched markers)
/// to detect whether the user's host build advertises Latewarp / NGX Frame Warp.
pub fn detect_host_latewarp_support(root: &Path) -> bool {
    use std::io::{Read, Seek, SeekFrom};

    if std::env::var("LARP_REFLEX2_FORCE")
        .ok()
        .is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes" | "on"))
    {
        return true;
    }

    if root.join("vodka-stock.exe").is_file() || root.join("whiskey-stock.exe").is_file() {
        return true;
    }

    let mut candidates = vec![
        root.join("logs").join("play.log"),
        root.join("bin").join("logs").join("play.log"),
        root.join("vodka.log"),
    ];
    if let Some(parent) = root.parent() {
        candidates.push(
            parent
                .join("app.skuza.vodka")
                .join("logs")
                .join("vodka.log"),
        );
    }
    if let Some(appdata) = std::env::var_os("APPDATA") {
        candidates.push(PathBuf::from(appdata).join("Vodka").join("logs").join("play.log"));
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        candidates.push(PathBuf::from(local).join("larp").join("logs").join("play.log"));
    }

    for path in candidates {
        let Ok(mut f) = std::fs::File::open(&path) else {
            continue;
        };
        let len = f.metadata().map(|m| m.len()).unwrap_or(0);
        if len == 0 {
            continue;
        }
        let read_len = len.min(65_536) as usize;
        if len > read_len as u64 {
            let _ = f.seek(SeekFrom::End(-(read_len as i64)));
        }
        let mut buf = Vec::with_capacity(read_len);
        if f.read_to_end(&mut buf).is_ok() {
            let text = String::from_utf8_lossy(&buf);
            if log_text_advertises_latewarp(&text) {
                return true;
            }
        }
    }
    false
}

/// Inspects `LARP_DLSS_PATH`, `LARP_STREAMLINE_DIR`, `Larp\bin\dlss\`, `Larp\bin\streamline\`, `Larp\bin\`,
/// and VODKA root folders (`<Vodka>\dlss\`, `<Vodka>\streamline\`, `<Vodka>\`) for installed NVIDIA DLSS,
/// Streamline (`sl.interposer.dll`), DLSS-G, and Reflex 2 Latewarp (`sl.latewarp.dll` + `nvngx_latewarp.dll`).
pub fn detect_nvidia_dlss_runtime(larp_root: &Path) -> NvidiaDlssRuntimeStatus {
    let bin = larp_root.join("bin");
    let mut dirs = Vec::with_capacity(8);
    for env_key in [
        "BOGDY_DLSS_PATH",
        "BOGDY_STREAMLINE_DIR",
        "LARP_DLSS_PATH",
        "LARP_STREAMLINE_DIR",
    ] {
        if let Ok(env_p) = std::env::var(env_key) {
            let t = env_p.trim();
            if !t.is_empty() {
                dirs.push(PathBuf::from(t));
            }
        }
    }
    dirs.push(bin.join("dlss"));
    dirs.push(bin.join("streamline"));
    dirs.push(bin);
    dirs.push(larp_root.join("dlss"));
    dirs.push(larp_root.join("streamline"));
    dirs.push(larp_root.to_path_buf());

    let mut st = NvidiaDlssRuntimeStatus::default();
    for dir in &dirs {
        if dir.join("nvngx_dlss.dll").is_file() {
            st.dlss_present = true;
        }
        if dir.join("sl.interposer.dll").is_file() {
            st.streamline_present = true;
            if st.streamline_dir.is_none() {
                st.streamline_dir = Some(dir.clone());
            }
        }
        if dir.join("nvngx_dlssg.dll").is_file() || dir.join("sl.dlss_g.dll").is_file() {
            st.dlssg_present = true;
        }
        if dir.join("sl.reflex.dll").is_file() {
            st.reflex_present = true;
        }
        if dir.join("sl.pcl.dll").is_file() {
            st.pcl_present = true;
        }
        if dir.join("sl.latewarp.dll").is_file() {
            st.latewarp_plugin_present = true;
        }
        if dir.join("nvngx_latewarp.dll").is_file() {
            st.latewarp_ngx_present = true;
        }
    }
    st.is_vodka_fw_patched =
        larp_root.join("vodka-stock.exe").is_file() || larp_root.join("whiskey-stock.exe").is_file();
    st.host_latewarp_advertised = detect_host_latewarp_support(larp_root);
    st
}

pub fn sync_f10_settings_ini_at(
    path: &Path,
    cfg: &BoostConfig,
    hw: &HardwareProfile,
) -> Result<(), String> {
    sync_f10_settings_ini_at_impl(path, cfg, hw, false)
}

fn sync_f10_settings_ini_at_impl(
    path: &Path,
    cfg: &BoostConfig,
    hw: &HardwareProfile,
    for_vodka: bool,
) -> Result<(), String> {
    if cfg.is_stock_clean() {
        // Strict 0-M0-Graphics-Intervention: leave settings.ini completely untouched!
        return Ok(());
    }
    let reflex2_on = hw.supports_reflex2() && cfg.reflex_mode == ReflexMode::Reflex2FrameWarp;
    let dlss5_fg_excludes_larp = hw.is_nvidia && cfg.dlss5_enabled && cfg.dlss5_fg_mult >= 2;
    let force_fg_off = (reflex2_on && !cfg.reflex2_allow_fg) || dlss5_fg_excludes_larp;
    let reflex_dirty = cfg
        .vodka_sync_mask
        .contains(crate::config::VodkaSyncMask::REFLEX);
    if cfg.f10_picture_target == F10PictureTarget::KeepUserCurrent {
        if (!force_fg_off && !reflex_dirty) || !path.is_file() {
            return Ok(());
        }
        let existing = std::fs::read_to_string(path)
            .map_err(|e| format!("read settings.ini failed: {e}"))?;
        let mut lines: Vec<String> = existing.lines().map(str::to_owned).collect();
        if force_fg_off {
            upsert_ini_key(&mut lines, Some("picture"), "frame_generation", "off");
            if reflex2_on {
                upsert_ini_key(&mut lines, Some("untested"), "desired_fps", "default");
            }
        }
        if !reflex2_on && reflex_dirty {
            let r_val =
                if !hw.is_nvidia || cfg.reflex_mode == ReflexMode::Off || dlss5_fg_excludes_larp {
                    "off"
                } else if cfg.dlss5_enabled {
                    "on"
                } else {
                    "boost"
                };
            upsert_ini_key(&mut lines, Some("picture"), "reflex", r_val);
        }
        let _ = dedup_ini_sections(&mut lines);
        let mut out = lines.join("\n");
        out.push('\n');
        atomic_write_text(path, &out).map_err(|e| format!("write settings.ini failed: {e}"))?;
        invalidate_fg_cache();
        return Ok(());
    }
    let existing = match std::fs::read_to_string(path) {
        Ok(s) => s,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(format!("read settings.ini failed: {e}")),
    };
    if path.is_file() {
        let bak = path.with_extension("ini.pre-boost.bak");
        if !bak.exists() {
            let _ = std::fs::copy(path, &bak);
        }
    }

    // Resolve Larp / VODKA root from `<Root>\data\7952987A\settings.ini` to detect installed DLSS/Streamline/FSR runtimes.
    let larp_root_opt = path
        .ancestors()
        .nth(3)
        .filter(|r| {
            r.join("bin").is_dir()
                || r.join("vodka-continued.exe").is_file()
                || r.join("vodka.exe").is_file()
                || r.join("tequila.exe").is_file()
        });
    let nv_rt = larp_root_opt.map(detect_nvidia_dlss_runtime);
    let fsr_rt = larp_root_opt.map(crate::amd_support::detect_fsr_runtime);

    let upscaler = match cfg.upscaler_choice.env_val() {
        Some("dlss") if !hw.supports_dlss() => hw.recommended_upscaler(),
        Some(v) => v,
        None => {
            if hw.supports_dlss() {
                if let (Some(nv), Some(fsr)) = (&nv_rt, &fsr_rt) {
                    if !nv.dlss_present && fsr.is_ready() {
                        "fsr"
                    } else {
                        "dlss"
                    }
                } else {
                    "dlss"
                }
            } else {
                hw.recommended_upscaler()
            }
        }
    };
    let frame_gen_backend = match cfg.frame_generator_choice.env_val() {
        Some("dlss") if !hw.supports_dlss_fg() => hw.recommended_frame_generator(),
        Some(v) => v,
        None => {
            if hw.supports_dlss_fg() {
                if let (Some(nv), Some(fsr)) = (&nv_rt, &fsr_rt) {
                    if !nv.has_streamline_fg() && fsr.fg_present {
                        "fsr"
                    } else {
                        "dlss"
                    }
                } else {
                    "dlss"
                }
            } else {
                hw.recommended_frame_generator()
            }
        }
    };
    let fg_max = if frame_gen_backend == "fsr" || (frame_gen_backend == "xess" && !hw.is_intel) {
        2
    } else {
        cfg.effective_max_fg_mult(hw)
    };
    let is_max_fps_preset = !cfg.ultra_rt_visuals
        && !cfg.ps5_pro_quality
        && (matches!(
            cfg.active_profile,
            crate::config::ActiveProfile::Template(
                crate::config::SmartPreset::MaxFpsSeriesS
                    | crate::config::SmartPreset::LowVramSafe
            )
        ) || matches!(
            cfg.f10_picture_target,
            F10PictureTarget::SeriesS1080NoFg
                | F10PictureTarget::SeriesS1080Quality2xFg
                | F10PictureTarget::SeriesS1440NoFg
                | F10PictureTarget::SeriesS1440Quality2xFg
        ));
    let mfg_boost_on_high_hz = !is_max_fps_preset
        && hw.is_nvidia
        && frame_gen_backend == "dlss"
        && fg_max >= 3
        && hw.display_hz >= 120;
    let fg_2x = if mfg_boost_on_high_hz { "3x" } else { "2x" };
    let fg_3x = if fg_max >= 3 { "3x" } else { "2x" };
    let fg_4x = if fg_max >= 4 { "4x" } else if fg_max >= 3 { "3x" } else { "2x" };
    let eff_stream = if cfg.auto_vram_tuning {
        hw.recommended_stream_budget_mb()
    } else {
        cfg.stream_budget_mb
    };
    let is_low_vram = (eff_stream > 0 && eff_stream <= 2000)
        || (hw.vram_mb > 0 && hw.vram_mb < 7_500);
    let is_perf_or_balanced_preset = !is_max_fps_preset
        && !cfg.ultra_rt_visuals
        && !cfg.ps5_pro_quality
        && matches!(
            cfg.active_profile,
            crate::config::ActiveProfile::Template(
                crate::config::SmartPreset::SeriesXBalanced
                    | crate::config::SmartPreset::SmartBalanced
            )
        );
    let is_series_x_balanced = !is_max_fps_preset
        && !cfg.ultra_rt_visuals
        && !cfg.ps5_pro_quality
        && matches!(
            cfg.active_profile,
            crate::config::ActiveProfile::Template(crate::config::SmartPreset::SeriesXBalanced)
        );

    let tex_detail = if is_low_vram || is_max_fps_preset {
        "1 level down"
    } else {
        "full"
    };
    let reflex2_enabled = hw.supports_reflex2() && cfg.reflex_mode == ReflexMode::Reflex2FrameWarp;
    let reflex = if !hw.is_nvidia || cfg.reflex_mode == ReflexMode::Off {
        "off"
    } else if reflex2_enabled {
        // Leave existing settings.ini `reflex` untouched for Reflex 2 (`LARP_REFLEX2=1` drives Latewarp).
        "__KEEP__"
    } else if cfg.dlss5_enabled {
        // External DLSS 5 worker shares GPU queues; reflex=boost causes 85-101ms Streamline stalls.
        if cfg.dlss5_fg_mult >= 2 {
            "off"
        } else {
            "on"
        }
    } else {
        "boost"
    };
    let amd_nr_present = hw.is_amd
        && path
            .ancestors()
            .nth(3)
            .is_some_and(|root| crate::amd_support::detect_amd_neural_backend(root).is_installed());
    // AMDLSS5 & NeuralHub explicitly require upscaler sharpening = OFF so the neural pass
    // does not amplify FSR sharpening noise into halos or flickering around characters.
    // Otherwise use Larp's zero-copy native NIS / FSR RCAS (`0.3` with RS Anti-Blur, `0.2` standard —
    // exact allowed values in Larp v1.3.1's `upscaler_sharpening` list: `0.1..1`).
    let sharp = if amd_nr_present || cfg.neural_clarity != crate::config::NeuralClarityMode::Off {
        "off"
    } else if cfg.rs_anti_blur {
        "0.3"
    } else {
        "0.2"
    };

    let entries: Vec<(&str, &str)> = if let Some(res) = cfg.f10_picture_target.target_resolution() {
        let up_mode = if is_max_fps_preset {
            if hw.display_res_tier() >= 2160 {
                "ultra performance"
            } else {
                "performance"
            }
        } else if cfg.f10_picture_target == F10PictureTarget::SeriesX1440Balanced3xFg
            || is_series_x_balanced
        {
            "balanced"
        } else {
            "quality"
        };
        let dlss5_no_fg = cfg.f10_picture_target.is_dlss5_no_fg()
            || (hw.is_nvidia && cfg.dlss5_enabled && cfg.dlss5_fg_mult >= 2);
        let sharp_val = if dlss5_no_fg { "off" } else { sharp };
        let fg_val = if dlss5_no_fg {
            "off"
        } else {
            match cfg.f10_picture_target {
                F10PictureTarget::SeriesS1080NoFg
                | F10PictureTarget::SeriesS1440NoFg
                | F10PictureTarget::SeriesX1080NoFg
                | F10PictureTarget::SeriesX1440NoFg
                | F10PictureTarget::SeriesX4kNoFg
                | F10PictureTarget::SeriesX1080Dlss5NoFg
                | F10PictureTarget::SeriesX1440Dlss5NoFg
                | F10PictureTarget::SeriesX4kDlss5NoFg => "off",
                F10PictureTarget::SeriesS1080Quality2xFg
                | F10PictureTarget::SeriesS1440Quality2xFg
                | F10PictureTarget::SeriesX1080Quality2xFg
                | F10PictureTarget::SeriesX1440Quality2xFg => fg_2x,
                F10PictureTarget::SeriesX1440Balanced3xFg
                | F10PictureTarget::SeriesS1440MaxRtDlss5
                | F10PictureTarget::SeriesS4kMaxRtDlss5
                | F10PictureTarget::SeriesX4kQuality3xFg => fg_3x,
                F10PictureTarget::SeriesX1440MaxRtDlss5
                | F10PictureTarget::SeriesX4kMaxRtDlss5 => fg_4x,
                F10PictureTarget::KeepUserCurrent => "off",
            }
        };
        let mut v = vec![
            ("resolution", res),
            ("frame_rate", "60"),
            ("upscaler", upscaler),
            ("upscaler_mode", up_mode),
            ("upscaler_sharpening", sharp_val),
            ("frame_generation", fg_val),
        ];
        if !dlss5_no_fg {
            v.push(("frame_generator", frame_gen_backend));
        }
        v.extend([
            ("reflex", reflex),
            ("texture_detail", tex_detail),
            ("motion_blur", "off"),
        ]);
        v
    } else {
        Vec::new()
    };

    let mut lines: Vec<String> = existing.lines().map(str::to_owned).collect();
    for (k, v) in entries {
        if k == "reflex" && v == "__KEEP__" {
            continue;
        }
        if for_vodka && k == "resolution" {
            continue;
        }
        upsert_ini_key(&mut lines, Some("picture"), k, v);
    }
    if force_fg_off {
        upsert_ini_key(&mut lines, Some("picture"), "frame_generation", "off");
    }
    if hw.is_amd {
        upsert_ini_key(
            &mut lines,
            Some("picture"),
            "antilag2",
            if cfg.amd_antilag2 { "on" } else { "off" },
        );
    }

    // Larp v1.3.1 engine & anti-blur F10 keys:
    // - Clear stale `desired_fps` (e.g. `40`) so title frame pacing never secretly caps below 60!
    // - Sync `[layer] keep_graphics_pipelines` (64 GB+ RAM only; scrub any misplaced `[picture]` entry!),
    //   `[picture] weather_fix`, and `[picture] nvapi_cvv`.
    // - When RS Camera Anti-Blur is ON: leave `taa = default` under DLSS/FSR/DittoSR (Larp v1.3.1
    //   explicitly warns that the title already bypasses TAA2 on its FidelityFX upscaler path!),
    //   clamp residual motion blur (`motion_blur_limit = 4`, `motion_blur_scale = 0.25`), turn off
    //   edge-blurring `vignette` & `film_grain`, and sharpen texture mipmaps (`texture_level_bias = -0.5` on non-AMD).
    upsert_ini_key(&mut lines, Some("untested"), "desired_fps", "default");
    remove_ini_key(&mut lines, Some("picture"), "keep_graphics_pipelines");
    if !for_vodka {
        let allow_keep_gfx_pso = cfg.keep_graphics_pipelines
            && (hw.total_ram_mb == 0
                || hw.total_ram_mb >= HardwareProfile::KEEP_GRAPHICS_PIPELINES_MIN_RAM_MB);
        upsert_ini_key(
            &mut lines,
            Some("layer"),
            "keep_graphics_pipelines",
            if allow_keep_gfx_pso { "on" } else { "default" },
        );
        upsert_ini_key(
            &mut lines,
            Some("picture"),
            "weather_fix",
            if cfg.weather_fix { "on" } else { "default" },
        );
    }
    if hw.is_nvidia && cfg.nvapi_cvv {
        upsert_ini_key(&mut lines, Some("picture"), "nvapi_cvv", "on");
    }
    if cfg.rs_anti_blur {
        let using_temporal_upscaler = matches!(upscaler, "dlss" | "fsr" | "dittosr");
        if using_temporal_upscaler && !cfg.keep_game_taa {
            upsert_ini_key(&mut lines, Some("picture"), "taa", "default");
        }
        upsert_ini_key(&mut lines, Some("picture"), "motion_blur", "off");
        upsert_ini_key(&mut lines, Some("picture"), "motion_blur_limit", "4");
        upsert_ini_key(&mut lines, Some("picture"), "motion_blur_scale", "0.25");
        upsert_ini_key(&mut lines, Some("picture"), "vignette", "off");
        if !for_vodka {
            upsert_ini_key(&mut lines, Some("picture"), "film_grain", "off");
            let allow_neg_mip_bias = !hw.is_amd
                && !is_max_fps_preset
                && !is_perf_or_balanced_preset
                && (hw.vram_mb == 0 || hw.vram_mb >= 14_500);
            if allow_neg_mip_bias {
                upsert_ini_key(&mut lines, Some("untested"), "texture_level_bias", "-0.5");
            } else {
                upsert_ini_key(&mut lines, Some("untested"), "texture_level_bias", "default");
            }
        }
    }
    if cfg.ultra_rt_visuals && !for_vodka {
        upsert_ini_key(&mut lines, Some("untested"), "texture_level_bias", "-0.5");
        upsert_ini_key(&mut lines, Some("picture"), "vrs_enabled", "off");
        upsert_ini_key(&mut lines, Some("picture"), "texture_detail", "full");
        if hw.is_nvidia && cfg.dlss5_neural_opt_out {
            upsert_ini_key(&mut lines, Some("picture"), "neural_rendering", "off");
        }
    } else if cfg.ps5_pro_quality && !for_vodka {
        upsert_ini_key(&mut lines, Some("picture"), "texture_detail", "full");
        upsert_ini_key(&mut lines, Some("picture"), "anisotropy", "16x");
        for &(k, v) in PS5_PRO_SETTINGS {
            upsert_ini_key(&mut lines, Some("untested"), k, v);
        }
    } else if is_max_fps_preset && !for_vodka {
        // Keep VRS off: coarse 2x2 shading destabilizes shadow edges and reflections.
        upsert_ini_key(&mut lines, Some("picture"), "vrs_enabled", "off");
        upsert_ini_key(&mut lines, Some("picture"), "texture_detail", "1 level down");
        upsert_ini_key(&mut lines, Some("untested"), "texture_level_bias", "default");
        for (k, v) in [
            ("global_illumination_quality", "medium"),
            ("reflection_quality", "low"),
            ("bvh_quality", "low"),
            ("directional_shadow_quality", "medium"),
            ("local_shadow_quality", "low"),
            ("volumetrics_quality", "low"),
        ] {
            upsert_ini_key(&mut lines, Some("untested"), k, v);
        }
        apply_extended_max_fps_downgrade_existing(&mut lines);
    } else if is_perf_or_balanced_preset && !for_vodka {
        upsert_ini_key(&mut lines, Some("picture"), "vrs_enabled", "default");
        upsert_ini_key(&mut lines, Some("untested"), "texture_level_bias", "default");
        reset_existing_ultra_keys_to_default(&mut lines, Some("untested"));
    }
    if hw.needs_amd_rt_local_shadows_low() && !for_vodka {
        upsert_ini_key(&mut lines, Some("untested"), "rt_local_shadows", "low");
    }
    // Tequila v1.0.1-rc2 `settings.ini` extensions (only written on Tequila installs so Larp/VODKA
    // never see unknown keys): `beer_rr` (Max RT reflections), `full_reflections`, and `frame_rate`
    // unlock (`120`/`240`/`default` instead of Larp's 60 ceiling).
    let tequila_host = !for_vodka
        && path
            .ancestors()
            .take(4)
            .any(is_tequila_root);
    if tequila_host {
        if cfg.ultra_rt_visuals || cfg.ps5_pro_quality {
            upsert_ini_key(&mut lines, Some("picture"), "full_reflections", "on");
            if hw.is_nvidia && cfg.vodka_ray_reconstruction && !hw.is_under_12gb_vram() {
                upsert_ini_key(&mut lines, Some("picture"), "beer_rr", "on");
            }
        } else if is_max_fps_preset {
            upsert_ini_key(&mut lines, Some("picture"), "full_reflections", "off");
            upsert_ini_key(&mut lines, Some("picture"), "beer_rr", "off");
            upsert_ini_key(&mut lines, Some("picture"), "ray_reconstruction", "off");
        } else if is_perf_or_balanced_preset {
            upsert_ini_key(&mut lines, Some("picture"), "full_reflections", "default");
            upsert_ini_key(&mut lines, Some("picture"), "beer_rr", "default");
        }
        // Tequila supports frame_rate up to 240 FPS (`default, 20..240`).
        let fr_val = match cfg.fps_cap {
            0 => "default",
            1..=25 => "25",
            26..=30 => "30",
            31..=40 => "40",
            41..=60 => "60",
            61..=80 => "80",
            81..=100 => "100",
            101..=120 => "120",
            121..=144 => "144",
            _ => "240",
        };
        upsert_ini_key(&mut lines, Some("picture"), "frame_rate", fr_val);
    }

    // Scrub obsolete pre-v1.3 renamed keys so settings.ini never accumulates unknown-key noise.
    for &legacy in LEGACY_RENAMED_UNTESTED_KEYS {
        remove_ini_key(&mut lines, Some("untested"), legacy);
    }

    const MAX_RT_MARKER: &str = "; [M0ModMenu:MaxRtCitySafe]";
    const LEGACY_RT_MARKER: &str = "; [LarpBoost:MaxRtCitySafe]";
    let had_max_rt_marker = lines
        .iter()
        .any(|l| l.trim() == MAX_RT_MARKER || l.trim() == LEGACY_RT_MARKER);
    let is_max_rt_city = matches!(
        cfg.f10_picture_target,
        F10PictureTarget::SeriesX1440MaxRtDlss5
            | F10PictureTarget::SeriesS1440MaxRtDlss5
            | F10PictureTarget::SeriesX4kMaxRtDlss5
            | F10PictureTarget::SeriesS4kMaxRtDlss5
    );
    if is_max_rt_city {
        for &k in SHADER_HASH_SENSITIVE_UNTESTED {
            upsert_ini_key(&mut lines, Some("untested"), k, "default");
        }
        let allow_neg_mip_bias = !hw.is_amd && (hw.vram_mb == 0 || hw.vram_mb >= 14_500);
        for &(k, v) in MAX_RT_CITY_SAFE_UNTESTED {
            if for_vodka
                && matches!(
                    k,
                    "weather_fix"
                        | "film_grain"
                        | "texture_level_bias"
                        | "texture_upgrades_a_frame"
                        | "object_detail_distance"
                        | "keep_graphics_pipelines"
                )
            {
                continue;
            }
            let eff_v = if !allow_neg_mip_bias && k == "texture_level_bias" {
                "default"
            } else if hw.is_amd && k == "texture_upgrades_a_frame" {
                "8"
            } else {
                v
            };
            upsert_ini_key(&mut lines, Some("untested"), k, eff_v);
        }
        lines.retain(|l| l.trim() != LEGACY_RT_MARKER);
        if !lines.iter().any(|l| l.trim() == MAX_RT_MARKER) {
            if let Some(pos) = lines
                .iter()
                .position(|l| l.trim().eq_ignore_ascii_case("[untested]"))
            {
                lines.insert(pos + 1, MAX_RT_MARKER.to_owned());
            } else {
                lines.push(MAX_RT_MARKER.to_owned());
            }
        }
    } else if had_max_rt_marker {
        lines.retain(|l| l.trim() != MAX_RT_MARKER && l.trim() != LEGACY_RT_MARKER);
        for &k in SHADER_HASH_SENSITIVE_UNTESTED {
            if for_vodka
                && matches!(
                    k,
                    "weather_fix"
                        | "film_grain"
                        | "texture_level_bias"
                        | "texture_upgrades_a_frame"
                        | "object_detail_distance"
                        | "keep_graphics_pipelines"
                )
            {
                continue;
            }
            upsert_ini_key(&mut lines, Some("untested"), k, "default");
        }
        let allow_neg_mip_bias = !hw.is_amd && (hw.vram_mb == 0 || hw.vram_mb >= 14_500);
        for &(k, _) in MAX_RT_CITY_SAFE_UNTESTED {
            if for_vodka
                && matches!(
                    k,
                    "weather_fix"
                        | "film_grain"
                        | "texture_level_bias"
                        | "texture_upgrades_a_frame"
                        | "object_detail_distance"
                        | "keep_graphics_pipelines"
                )
            {
                continue;
            }
            let reset_v = if k == "texture_level_bias" && cfg.rs_anti_blur && allow_neg_mip_bias {
                "-0.5"
            } else {
                "default"
            };
            upsert_ini_key(&mut lines, Some("untested"), k, reset_v);
        }
    }

    let _ = dedup_ini_sections(&mut lines);
    let mut out = lines.join("\n");
    out.push('\n');
    atomic_write_text(path, &out).map_err(|e| format!("write settings.ini failed: {e}"))?;
    invalidate_fg_cache();
    Ok(())
}

/// Syncs VODKA's `<dataDir>\7952987A\settings.ini` (`skuza-oss/vodka` v0.5+):
/// applies the full F10 upscaler / FG / Reflex / texture profile AND adds VODKA-native
/// `[picture]` screen-effect strips (`depth_of_field = off`, `aim_vignette = off`,
/// `dark_edges = off`, `heat_haze = off`, `sharpener = rcas`) when RS Anti-Blur is enabled.
/// Never touches `options.ini` (VODKA does not use `options.ini`).
/// Locates VODKA's NVIDIA NGX DLSS directory (`<vodka_root>\dlss` or `<vodka_root>`) containing `nvngx_dlss.dll`.
pub fn resolve_vodka_dlss_dir(vodka_root: &Path) -> Option<PathBuf> {
    [vodka_root.join("dlss"), vodka_root.to_path_buf()]
        .into_iter()
        .find(|d| d.join("nvngx_dlss.dll").is_file())
}

/// Extracts `"launch": { "resolution": "<W>x<H>" }` from VODKA's `launcher-config.json` when present.
pub fn resolve_vodka_resolution_from_launcher_config(vodka_root: &Path) -> Option<String> {
    let cfg_path = find_vodka_launcher_config_for_root(vodka_root)?;
    let text = std::fs::read_to_string(cfg_path).ok()?;
    let (obj_start, obj_end) = json_launch_object_range(&text);
    let (rs, re) = json_find_value_span_in_slice(&text[obj_start..obj_end], "resolution")?;
    let raw = text[obj_start + rs..obj_start + re].trim();
    let trimmed = raw.strip_prefix('"').and_then(|s| s.strip_suffix('"'))?.trim();
    let (w_s, h_s) = trimmed.split_once('x').or_else(|| trimmed.split_once('X'))?;
    let w = w_s.trim().parse::<u32>().ok()?;
    let h = h_s.trim().parse::<u32>().ok()?;
    if w >= 1280 && h >= 720 {
        Some(format!("{w}x{h}"))
    } else {
        None
    }
}

/// Returns `true` when VODKA's `launcher-config.json` has `"launch.ultrawide": true`.
pub fn vodka_launcher_config_ultrawide_enabled(vodka_root: &Path) -> bool {
    let Some(cfg_path) = find_vodka_launcher_config_for_root(vodka_root) else {
        return false;
    };
    let Ok(text) = std::fs::read_to_string(cfg_path) else {
        return false;
    };
    let (obj_start, obj_end) = json_launch_object_range(&text);
    json_find_value_span_in_slice(&text[obj_start..obj_end], "ultrawide")
        .is_some_and(|(s, e)| text[obj_start + s..obj_start + e].trim() == "true")
}

/// Returns `true` when VODKA's `launcher-config.json` enables `"launch.dlssInt8"` (either `true`
/// or any non-empty quoted string other than `"off"`, `"false"`, or `"0"`).
pub fn vodka_launcher_config_dlss_int8_enabled(vodka_root: &Path) -> bool {
    let Some(cfg_path) = find_vodka_launcher_config_for_root(vodka_root) else {
        return false;
    };
    let Ok(text) = std::fs::read_to_string(cfg_path) else {
        return false;
    };
    let (obj_start, obj_end) = json_launch_object_range(&text);
    let Some((s, e)) = json_find_value_span_in_slice(&text[obj_start..obj_end], "dlssInt8") else {
        return false;
    };
    let raw = text[obj_start + s..obj_start + e].trim();
    if raw == "true" {
        return true;
    }
    if let Some(inner) = raw.strip_prefix('"').and_then(|v| v.strip_suffix('"')) {
        let t = inner.trim();
        return !t.is_empty()
            && !t.eq_ignore_ascii_case("off")
            && !t.eq_ignore_ascii_case("false")
            && t != "0";
    }
    false
}

/// Detects whether a VODKA installation includes v0.7.6+ scheduler & DirectStorage inflate
/// fixes (priority inheritance in `thin.rs`/`pipeline::make` removing the <=12T `LARP_DEFER_LISTS=0`
/// stall workaround, plus `LARP_THIN_THREADS`, `LARP_INFLATE_CACHE_MB`, and `LARP_DSTORAGE_PRIORITY`).
pub fn vodka_has_v076_scheduler(vodka_root: &Path) -> bool {
    for dir in [Some(vodka_root), vodka_root.parent()].into_iter().flatten() {
        let cl = dir.join("CHANGELOG.md");
        if let Ok(txt) = std::fs::read_to_string(&cl) {
            if txt.contains("## 0.7.6")
                || txt.contains("## 0.7.7")
                || txt.contains("## 0.7.8")
                || txt.contains("## 0.7.9")
                || txt.contains("## 0.8.")
                || txt.contains("## 0.9.")
                || txt.contains("## 1.")
                || txt.contains("LARP_THIN_STREAM_YIELD")
            {
                return true;
            }
        }
    }
    false
}

/// Detects whether a VODKA installation is v0.9.0+ (adds `LARP_MODS_DIR_ONLY`,
/// smooth frame pacing `frame_pacing`/`LARP_FRAME_PACING`, `color_filter`, and default-on `rainFix`).
pub fn vodka_has_v090_runtime(vodka_root: &Path) -> bool {
    for dir in [Some(vodka_root), vodka_root.parent()].into_iter().flatten() {
        let cl = dir.join("CHANGELOG.md");
        if let Ok(txt) = std::fs::read_to_string(&cl) {
            if txt.contains("## 0.9.")
                || txt.contains("## 1.")
                || txt.contains("LARP_MODS_DIR_ONLY")
                || txt.contains("LARP_FRAME_PACING")
            {
                return true;
            }
        }
    }
    false
}

/// Computes VODKA CPU scheduler & DirectStorage inflate env switches shared between `dxgi.dll`
/// Phase B (`apply_vodka_switch_plan_adjustments_at`) and Direct Play (`vodka_direct_launch_env`).
pub fn vodka_v076_scheduler_tuning(
    hw: &HardwareProfile,
    dstorage_thread_priority_low: bool,
    has_v076_scheduler: bool,
) -> Vec<(&'static str, String)> {
    let mut out = Vec::new();
    if hw.is_nvidia {
        // NVIDIA Blackwell driver 621.47 crashes inside nvwgf2umx.dll -> ntdll!RtlpAllocateHeapInternal
        // under concurrent deferred command-list SetPipelineState calls (`LARP_DEFER_LISTS=1` thin
        // workers) and split-flight submissions (`LARP_SEND_AS_PREPARED=1`). Disable both and omit
        // `LARP_THIN_THREADS`; on <=12T also avoid unlocked heapfeed submission waits.
        out.push(("LARP_DEFER_LISTS", "0".into()));
        out.push(("LARP_SEND_AS_PREPARED", "0".into()));
        if hw.logical_cpus > 0 && hw.logical_cpus <= 12 {
            out.push(("LARP_OPT_FEED_UNLOCKED", "0".into()));
        }
        if has_v076_scheduler {
            let inflate_mb = if hw.total_ram_mb >= 56_000 {
                Some("1024")
            } else if hw.total_ram_mb >= 28_000 {
                Some("512")
            } else if hw.total_ram_mb >= 20_000 {
                Some("256")
            } else if hw.total_ram_mb >= 14_000 {
                Some("128")
            } else {
                None
            };
            if let Some(mb) = inflate_mb {
                out.push(("LARP_INFLATE_CACHE_MB", mb.into()));
            }
            if !dstorage_thread_priority_low && hw.total_ram_mb >= 20_000 {
                out.push(("LARP_DSTORAGE_PRIORITY", "match".into()));
            }
        }
        return out;
    }
    if has_v076_scheduler {
        if hw.logical_cpus > 0 && hw.logical_cpus <= 12 {
            // VODKA v0.7.6+ fixed 6C/12T priority starvation so deferred lists boost driving FPS cleanly.
            out.push(("LARP_DEFER_LISTS", "1".into()));
        } else if hw.logical_cpus > 12 {
            out.push(("LARP_SEND_AS_PREPARED", "1".into()));
        }
        // Align thin translator count to avoid oversubscribing 6C/12T alongside subrender workers.
        if !hw.is_intel_hybrid_cpu && (8..=16).contains(&hw.logical_cpus) {
            let phys = if hw.logical_cpus <= 12 {
                4
            } else {
                (hw.logical_cpus / 2).clamp(4, 6)
            };
            out.push(("LARP_THIN_THREADS", phys.to_string()));
        }
        let inflate_mb = if hw.total_ram_mb >= 56_000 {
            Some("1024")
        } else if hw.total_ram_mb >= 28_000 {
            Some("512")
        } else if hw.total_ram_mb >= 20_000 {
            Some("256")
        } else if hw.total_ram_mb >= 14_000 {
            Some("128")
        } else {
            None
        };
        if let Some(mb) = inflate_mb {
            out.push(("LARP_INFLATE_CACHE_MB", mb.into()));
        }
        if !dstorage_thread_priority_low && hw.total_ram_mb >= 20_000 {
            out.push(("LARP_DSTORAGE_PRIORITY", "match".into()));
        }
    } else if hw.logical_cpus > 0 && hw.logical_cpus <= 12 {
        out.push(("LARP_OPT_FEED_UNLOCKED", "0".into()));
        out.push(("LARP_DEFER_LISTS", "0".into()));
    } else if hw.logical_cpus > 12 {
        out.push(("LARP_SEND_AS_PREPARED", "1".into()));
    }
    out
}

/// Applies Tequila v1.0.1-rc2 Classic+Native verified runtime & preset switches (strictly
/// scoped to `tequila.exe` / `tequila-native.exe` so Larp/VODKA/Bogdy never receive unknown keys):
/// - `LARP_MESH_PACK=0`: fixes v1.0.1-rc1 NVIDIA flicker (`Ememas07#92` reverted in rc2).
/// - `LARP_LONG_NOISE=1`: 64-frame rotating dither mask (less foliage/hair/shadow speckle).
/// - `LARP_STREET_LAMPS=1`: 850 m distant street lamp road illumination (`Ememas07#90`).
/// - `LARP_WATER_STEP=clock`: clock-paced shallow water waves above 30 FPS (`Ememas07#89`).
/// - `LARP_SHADER_KIN=1`: prefetches adjacent compiled shaders when 4 GB+ RAM free (`Ememas07#91`).
/// - `LARP_BUFFER_DEADLINE=1`: high-FPS save timeout fix (`Ememas07#88`).
/// - `LARP_PRO_LEAF_SHADOWS=1` on PS5 Pro / Top-Notch (`Ememas07#76`) and `LARP_RR_RAW_TITLE=beer`
///   when Beer RR is enabled on NVIDIA RTX with `>= 12 GB` VRAM.
/// - `LARP_FULL_REFLECTIONS=1` on PS5 Pro / Top-Notch (`0` on MaxFps).
/// - `LARP_SUBRENDER_WORKERS=8` on 16–23T CPUs when async compute is off (`Ememas07#20`).
/// - Never sets `LARP_RT_LOCAL_SHADOWS_ABOVE_RETAIL=1` on AMD RX 7000/9000 (`Ememas07#73`).
pub fn apply_tequila_switch_plan_adjustments_at(
    plan: &mut Vec<(&'static str, String)>,
    cfg: &BoostConfig,
    hw: &HardwareProfile,
    tequila_root: &Path,
) {
    if cfg.is_stock_clean() {
        plan.clear();
        return;
    }
    let upsert = |p: &mut Vec<(&'static str, String)>, k: &'static str, v: String| {
        if let Some(slot) = p.iter_mut().find(|(ek, _)| *ek == k) {
            slot.1 = v;
        } else {
            p.push((k, v));
        }
    };
    upsert(plan, "LARP_MESH_PACK", "0".into());
    upsert(plan, "LARP_LONG_NOISE", "1".into());
    upsert(plan, "LARP_STREET_LAMPS", "1".into());
    upsert(plan, "LARP_WATER_STEP", "clock".into());
    upsert(plan, "LARP_SHADER_KIN", "1".into());
    upsert(plan, "LARP_BUFFER_DEADLINE", "1".into());
    if hw.is_nvidia && !tequila_root.join("dlss").join("nvngx_dlss.dll").is_file() {
        // Leave LARP_DLSS_PATH alone when absent.
    } else if hw.is_nvidia && std::env::var_os("LARP_DLSS_PATH").is_none() {
        upsert(
            plan,
            "LARP_DLSS_PATH",
            tequila_root.join("dlss").to_string_lossy().into_owned(),
        );
    }
    if cfg.ultra_rt_visuals || cfg.ps5_pro_quality {
        upsert(plan, "LARP_FULL_REFLECTIONS", "1".into());
        upsert(plan, "LARP_PRO_LEAF_SHADOWS", "1".into());
        if hw.is_nvidia && cfg.vodka_ray_reconstruction && !hw.is_under_12gb_vram() {
            upsert(plan, "LARP_RR_RAW_TITLE", "beer".into());
        }
    } else if matches!(
        cfg.active_profile,
        crate::config::ActiveProfile::Template(
            crate::config::SmartPreset::MaxFpsSeriesS | crate::config::SmartPreset::LowVramSafe
        )
    ) {
        upsert(plan, "LARP_FULL_REFLECTIONS", "0".into());
        upsert(plan, "LARP_PRO_LEAF_SHADOWS", "0".into());
    }
    if !cfg.vodka_async_compute && (16..=23).contains(&hw.logical_cpus) {
        upsert(
            plan,
            "LARP_SUBRENDER_WORKERS",
            hw.tequila_auto_subrender_workers(false).to_string(),
        );
    }
    if hw.needs_amd_rt_local_shadows_low() {
        plan.retain(|(k, _)| *k != "LARP_RT_LOCAL_SHADOWS_ABOVE_RETAIL");
    }
}

/// Applies VODKA-specific env adjustments, DLSS/Streamline/resolution paths, CPU contention caps,
/// VODKA v0.7.6+ thin-scheduler/inflate optimizations, and caps `LARP_RT_POSITIONS_MB` when DLSS 5
/// is active on GPUs <= 18 GiB.
pub fn apply_vodka_switch_plan_adjustments(
    plan: &mut Vec<(&'static str, String)>,
    cfg: &BoostConfig,
    hw: &HardwareProfile,
) {
    let vodka_root = resolve_larp_root();
    apply_vodka_switch_plan_adjustments_at(plan, cfg, hw, &vodka_root);
}

pub fn apply_vodka_switch_plan_adjustments_at(
    plan: &mut Vec<(&'static str, String)>,
    cfg: &BoostConfig,
    hw: &HardwareProfile,
    vodka_root: &Path,
) {
    if cfg.is_stock_clean() {
        plan.clear();
        return;
    }
    if hw.is_nvidia {
        plan.push(("LARP_RT_FAST_TRACE", "1".into()));
        if std::env::var_os("LARP_DLSS_PATH").is_none()
            && !plan.iter().any(|(k, _)| *k == "LARP_DLSS_PATH")
            && let Some(dlss_dir) = resolve_vodka_dlss_dir(vodka_root)
        {
            plan.push(("LARP_DLSS_PATH", dlss_dir.to_string_lossy().into_owned()));
        }
        if std::env::var_os("LARP_STREAMLINE_DIR").is_none()
            && !plan.iter().any(|(k, _)| *k == "LARP_STREAMLINE_DIR")
        {
            let sl_dir = resolve_streamline_dir_for_root(vodka_root);
            if sl_dir.join("sl.interposer.dll").is_file() {
                plan.push((
                    "LARP_STREAMLINE_DIR",
                    sl_dir.to_string_lossy().into_owned(),
                ));
            }
        }
    }
    let ultrawide_on = vodka_launcher_config_ultrawide_enabled(vodka_root);
    if ultrawide_on
        && std::env::var_os("LARP_ULTRAWIDE").is_none()
        && !plan.iter().any(|(k, _)| *k == "LARP_ULTRAWIDE")
    {
        plan.push(("LARP_ULTRAWIDE", "1".into()));
    }
    if std::env::var_os("LARP_RESOLUTION").is_none()
        && !plan.iter().any(|(k, _)| *k == "LARP_RESOLUTION")
    {
        let res = resolve_vodka_resolution_from_launcher_config(vodka_root).or_else(|| {
            (!ultrawide_on && hw.display_w >= 1280 && hw.display_h >= 720)
                .then(|| format!("{}x{}", hw.display_w, hw.display_h))
        });
        if let Some(r) = res {
            plan.push(("LARP_RESOLUTION", r));
        }
    }
    let has_v076 = vodka_has_v076_scheduler(vodka_root);
    for (k, v) in vodka_v076_scheduler_tuning(hw, cfg.dstorage_thread_priority < 0, has_v076) {
        if std::env::var_os(k).is_none() && !plan.iter().any(|(pk, _)| *pk == k) {
            plan.push((k, v));
        }
    }
    if hw.vram_mb >= 10_500 && !(cfg.dlss5_enabled && hw.vram_mb <= 18_432) {
        plan.push(("LARP_FILLED_LEVELS", "1".into()));
    }
    plan.push((
        "LARP_HIDE_PIPELINE_BANNER",
        if cfg.vodka_hide_pipeline_banner { "1" } else { "0" }.into(),
    ));
    let reflex2_on = hw.supports_reflex2() && cfg.reflex_mode == ReflexMode::Reflex2FrameWarp;
    if matches!(
        hw.gpu_arch,
        crate::config::GpuArch::NvidiaTuring | crate::config::GpuArch::NvidiaAmpere
    ) && vodka_launcher_config_dlss_int8_enabled(vodka_root)
        && !cfg.dlss5_enabled
        && !(reflex2_on && !cfg.reflex2_allow_fg)
    {
        if std::env::var_os("LARP_DLSS_INT8_FG").is_none()
            && !plan.iter().any(|(k, _)| *k == "LARP_DLSS_INT8_FG")
        {
            plan.push(("LARP_DLSS_INT8_FG", "1".into()));
        }
        if let Some((_, mfg_val)) = plan.iter_mut().find(|(k, _)| *k == "LARP_MFG_UNLOCKER") {
            *mfg_val = "0".into();
        } else {
            plan.push(("LARP_MFG_UNLOCKER", "0".into()));
        }
    }
    let vsync_on = cfg.vodka_vsync && !reflex2_on;
    plan.push((
        "LARP_VSYNC",
        if vsync_on { "1" } else { "0" }.into(),
    ));
    plan.push((
        "LARP_ASYNC_COMPUTE",
        if !hw.is_amd && !cfg.dlss5_enabled && cfg.vodka_async_compute {
            "1"
        } else {
            "0"
        }
        .into(),
    ));

    if !hw.is_nvidia {
        plan.push(("LARP_DLSS_INT8", "0".into()));
    }
    if hw.is_amd {
        if cfg.pipeline_wait_ms > 0 {
            plan.push(("LARP_WAIT_PIPELINES", "0".into()));
        }
        if cfg.preload_threads == crate::config::PreloadThreadsMode::Auto {
            let workers = if hw.logical_cpus <= 12 {
                2
            } else if hw.logical_cpus <= 16 {
                3
            } else {
                4
            };
            plan.push(("LARP_PIPELINE_WORKERS", workers.to_string()));
        }
        plan.push(("LARP_IN_WORLD_PIPELINE_WORKERS", "1".into()));
        if !plan.iter().any(|(k, _)| *k == "LARP_ONE_QUEUE") {
            plan.push(("LARP_ONE_QUEUE", "1".into()));
        }
        if !plan.iter().any(|(k, _)| *k == "LARP_RT_WHOLE") {
            plan.push(("LARP_RT_WHOLE", "1".into()));
        }
        plan.push(("LARP_REFLEX", "0".into()));
    }

    if cfg.dlss5_enabled && hw.vram_mb <= 18_432 {
        for (k, v) in plan.iter_mut() {
            if *k == "LARP_RT_POSITIONS_MB" {
                if let Ok(mb) = v.parse::<u32>() {
                    if mb > 1024 {
                        *v = "1024".into();
                    }
                }
            }
        }
    }
    if hw.is_nvidia && cfg.dlss5_enabled && cfg.dlss5_fg_mult >= 2 && !reflex2_on {
        plan.retain(|(k, _)| {
            !matches!(
                *k,
                "LARP_FRAME_GENERATOR"
                    | "LARP_FRAME_GENERATION"
                    | "LARP_REFLEX"
                    | "LARP_REFLEX_SLEEP"
                    | "LARP_MFG_UNLOCKER"
            )
        });
        plan.push(("LARP_REFLEX", "0".into()));
        plan.push(("LARP_REFLEX_SLEEP", "0".into()));
        plan.push(("LARP_MFG_UNLOCKER", "0".into()));
    }
}

/// Builds VIctory Bogdy V2.5.0's NVIDIA-oriented `BOGDY_*` switch plan from M0's base
/// `LARP_*` plan (`build_switch_plan`) + hardware profile:
/// - Translates every valid `LARP_*` key to its verified `BOGDY_*` counterpart from `engine-switches.txt`.
/// - Enforces `BOGDY_GPU_VENDOR=NVIDIA` and `BOGDY_SWAPCHAIN_WINDOW=0` (1:1 borderless swapchain).
/// - Applies the **NVIDIA Streamline Crash Shield** (`BOGDY_STREAMLINE_DIR=<no-streamline>`) when
///   `cfg.bogdy_streamline_shield` is ON so `sl.dlss_g.dll` never crashes `nvwgf2umx.dll` on RTX 50
///   drivers while keeping native NGX DLSS (`dlss\nvngx_dlss.dll`, Preset M), NVAPI Reflex, and
///   clean FSR 2x Frame Generation (`BOGDY_FSR_FG_PROXY=0`, `BOGDY_FSR_FG_PACING_TUNING=1`) intact.
/// - Enables proven V2.5.0 CPU/streaming/NVIDIA memory switches skipped by upstream `ENV_AMD.ps1`
///   (`BOGDY_NV_DLSSG_RELEASE_WHEN_OFF`, `BOGDY_NV_RESIDENCY_PRIORITY`, `BOGDY_DSTORAGE_STAGING_MB=256`,
///   `BOGDY_DSTORAGE_PRIORITY=above`, `BOGDY_DSTORAGE_YIELD_MS=4`, `BOGDY_THIN_BOOST=highest`,
///   `BOGDY_THIN_REWRITE_BOOST=1`, `BOGDY_OPT_VIEW_MIRROR=1`, `BOGDY_OPT_RELEASE_HELD=1`,
///   `BOGDY_FEED_QUEUES=1`, `BOGDY_CORE_THREADS=main`, `BOGDY_COLD_SKIP=1`, `BOGDY_SUBRENDER_WORKERS`).
pub fn apply_bogdy_nvidia_switch_plan_adjustments_at(
    base_plan: &[(&'static str, String)],
    cfg: &BoostConfig,
    hw: &HardwareProfile,
    bogdy_root: &Path,
) -> Vec<(&'static str, String)> {
    if cfg.is_stock_clean() {
        return Vec::new();
    }
    let shield_on = hw.is_nvidia && cfg.bogdy_streamline_shield;
    let mut out: Vec<(&'static str, String)> = Vec::with_capacity(base_plan.len() + 24);
    fn upsert(out: &mut Vec<(&'static str, String)>, k: &'static str, v: String) {
        if let Some(slot) = out.iter_mut().find(|(ek, _)| *ek == k) {
            slot.1 = v;
        } else {
            out.push((k, v));
        }
    }

    for (lk, lv) in base_plan {
        if let Some((bk, bv)) = larp_key_to_bogdy_key(lk, lv, shield_on) {
            upsert(&mut out, bk, bv);
        }
    }

    if hw.is_nvidia {
        upsert(&mut out, "BOGDY_GPU_VENDOR", "NVIDIA".into());
        upsert(&mut out, "BOGDY_HOST_NVIDIA", "1".into());
        upsert(&mut out, "BOGDY_F16_NATIVE", "1".into());
        upsert(&mut out, "BOGDY_GPU_UPLOAD", "1".into());
        upsert(&mut out, "BOGDY_RT_FAST_TRACE", "1".into());
        upsert(&mut out, "BOGDY_NV_DLSSG_RELEASE_WHEN_OFF", "1".into());
        upsert(&mut out, "BOGDY_NV_RESIDENCY_PRIORITY", "1".into());
        upsert(&mut out, "BOGDY_NV_PRELOAD_L3", "1".into());
        upsert(&mut out, "BOGDY_NV_HOLD_FREED_VIEWS", "1".into());
        upsert(&mut out, "BOGDY_NV_ALIAS_SHARE_BY_NEED", "1".into());
        upsert(&mut out, "BOGDY_THROTTLE_NV_COMPILER", "1".into());
        upsert(
            &mut out,
            "BOGDY_SHARPENER",
            if cfg.vodka_sharpener == crate::config::VodkaSharpenerMode::Rcas {
                "rcas"
            } else {
                "cas"
            }
            .into(),
        );
        let rt_env_off = std::env::var("BOGDY_RT")
            .ok()
            .is_some_and(|v| v.trim().eq_ignore_ascii_case("off"));
        if cfg.ultra_rt_visuals
            && cfg.vodka_ray_reconstruction
            && !rt_env_off
            && !(cfg.dlss5_enabled && (hw.vram_mb == 0 || hw.vram_mb <= 18_432))
        {
            upsert(&mut out, "BOGDY_RR", "on".into());
            upsert(&mut out, "BOGDY_RR_PREWARM_SR", "1".into());
        }
        if hw.vram_mb > 0 && hw.vram_mb <= 18_432 {
            // Prevents DXGI_ERROR_DEVICE_HUNG / nvlddmkm Event 153 TDR under heavy FG on <=18 GB RTX
            upsert(&mut out, "BOGDY_SEND_AS_PREPARED", "0".into());
        }
        if !out.iter().any(|(k, _)| *k == "BOGDY_DLSS_PRESET") {
            let preset = cfg.dlss_preset.env_val_opt().unwrap_or("M");
            upsert(&mut out, "BOGDY_DLSS_PRESET", preset.to_owned());
        }
        if let Some(dlss_dir) = resolve_vodka_dlss_dir(bogdy_root) {
            upsert(&mut out, "BOGDY_DLSS_PATH", dlss_dir.to_string_lossy().into_owned());
        }
        if shield_on {
            let no_sl = resolve_bogdy_no_streamline_dir(bogdy_root);
            let _ = std::fs::create_dir_all(&no_sl);
            upsert(&mut out, "BOGDY_STREAMLINE_DIR", no_sl.to_string_lossy().into_owned());
        } else {
            // VODKA-parity NVIDIA Streamline DLSS FG: prefer clean 6-DLL `M0ModMenu\streamline-nv`
            // (which omits conflicting `sl.dlss.dll`) and pair with VODKA FG pacing switches.
            let nv_sl = resolve_bogdy_vodka_streamline_dir(bogdy_root);
            if nv_sl.join("sl.interposer.dll").is_file() && !nv_sl.join("sl.dlss.dll").is_file() {
                upsert(&mut out, "BOGDY_STREAMLINE_DIR", nv_sl.to_string_lossy().into_owned());
            } else {
                let sl_dir = resolve_streamline_dir_for_root(bogdy_root);
                if sl_dir.join("sl.interposer.dll").is_file() {
                    upsert(&mut out, "BOGDY_STREAMLINE_DIR", sl_dir.to_string_lossy().into_owned());
                }
            }
            upsert(&mut out, "BOGDY_NO_TEARING", "0".into());
            upsert(&mut out, "BOGDY_FG_PACE_MADE", "1".into());
            upsert(&mut out, "BOGDY_FG_EVEN_START", "1".into());
            upsert(&mut out, "BOGDY_MFG_STREAMLINE_MOST", "1".into());
            upsert(
                &mut out,
                "BOGDY_VSYNC",
                if cfg.vodka_vsync { "1" } else { "0" }.into(),
            );
        }
    }

    // Lock 1:1 picture-sized swapchain instead of window client area mismatch
    upsert(&mut out, "BOGDY_SWAPCHAIN_WINDOW", "0".into());

    // Proven VIctory Bogdy V2.5.0 streaming, hitch, and CPU overhead tuning (no AMD wave switches!)
    upsert(&mut out, "BOGDY_DSTORAGE_STAGING_MB", "256".into());
    upsert(&mut out, "BOGDY_DSTORAGE_PRIORITY", "above".into());
    upsert(&mut out, "BOGDY_DSTORAGE_YIELD_MS", "4".into());
    upsert(&mut out, "BOGDY_THIN_BOOST", "highest".into());
    upsert(&mut out, "BOGDY_THIN_REWRITE_BOOST", "1".into());
    upsert(&mut out, "BOGDY_OPT_VIEW_MIRROR", "1".into());
    upsert(&mut out, "BOGDY_OPT_RELEASE_HELD", "1".into());
    upsert(&mut out, "BOGDY_FEED_QUEUES", "1".into());
    upsert(&mut out, "BOGDY_CORE_THREADS", "main".into());
    upsert(&mut out, "BOGDY_COLD_SKIP", "1".into());
    // VIctory Bogdy V3.0.0 / V2.7.0 / V2.6.0 verified runtime stutter-fix & fast-load switches
    upsert(&mut out, "BOGDY_LIST_FENCE_EARLY_STALE", "2048".into());
    upsert(&mut out, "BOGDY_LIST_FENCE_RELEASE_BATCH", "4096".into());
    upsert(&mut out, "BOGDY_PIPELINE_PACK", "1".into());
    upsert(&mut out, "BOGDY_TEX_KEEP_HOT", "1".into());
    upsert(&mut out, "BOGDY_COPY_SLAB_REUSE", "1".into());
    upsert(&mut out, "BOGDY_EMPTY_LIST_FAST", "1".into());
    upsert(&mut out, "BOGDY_HIRES_SLEEP", "1".into());
    upsert(&mut out, "BOGDY_CONST_BARRIER_MERGE", "1".into());
    upsert(&mut out, "BOGDY_ASYNC_SAVES", "1".into());
    upsert(&mut out, "BOGDY_RETIRE_HOLD", "1".into());
    upsert(&mut out, "BOGDY_IDLE_SCRATCH_FREE", "1".into());
    upsert(&mut out, "BOGDY_EMPTY_HEAP_RELEASE_S", "10".into());
    upsert(&mut out, "BOGDY_CARD_HEAP_AHEAD", "1".into());
    upsert(&mut out, "BOGDY_MIP_BIAS_SANITIZE", "1".into());
    upsert(&mut out, "BOGDY_IDLE_BACKOFF", "1".into());
    upsert(&mut out, "BOGDY_CRASH_MINIDUMP", "1".into());
    if hw.is_amd {
        upsert(&mut out, "BOGDY_AMD_NIGHT_BARRIER", "1".into());
        upsert(&mut out, "BOGDY_AMD_KEPT_GHOSTS", "1".into());
        upsert(&mut out, "BOGDY_FSR_HUDLESS", "1".into());
        if hw.is_amd_rx_9000() {
            upsert(&mut out, "BOGDY_FSR_FG_PROXY", "1".into());
            upsert(&mut out, "BOGDY_FSR_FG_PROXY_HUDLESS", "1".into());
        } else {
            upsert(&mut out, "BOGDY_FSR_FG_PROXY", "0".into());
        }
    } else {
        upsert(&mut out, "BOGDY_FSR_FG_PROXY", "0".into());
    }
    upsert(&mut out, "BOGDY_FSR_FG_PACING_TUNING", "1".into());

    if cfg.ps5_pro_quality {
        upsert(&mut out, "BOGDY_PRESET_PS5", "1".into());
    }
    if cfg.ultra_rt_visuals {
        upsert(&mut out, "BOGDY_MIP_BIAS", "-0.5".into());
    }

    if cfg.ds_triggers {
        upsert(&mut out, "BOGDY_DUALSENSE", "1".into());
        upsert(&mut out, "BOGDY_DS_HAPTICS", "1".into());
        upsert(&mut out, "BOGDY_DS_TRIGGERS", "1".into());
        upsert(&mut out, "BOGDY_DS_LIGHTBAR", "1".into());
    } else {
        upsert(&mut out, "BOGDY_DS_TRIGGERS", "0".into());
        upsert(&mut out, "BOGDY_DS_HAPTICS", "0".into());
    }

    if cfg.keep_drawn_pipelines {
        upsert(&mut out, "BOGDY_KEEP_DRAWN_PIPELINES", "1".into());
    }
    if cfg.keep_world_load {
        upsert(&mut out, "BOGDY_KEEP_WORLD_LOAD", "1".into());
    }
    let wait_ms = if cfg.pipeline_wait_ms > 0 {
        cfg.pipeline_wait_ms
    } else {
        3
    };
    upsert(&mut out, "BOGDY_PIPELINE_WAIT_MS", wait_ms.to_string());

    if hw.logical_cpus > 0 && hw.logical_cpus <= 12 {
        let bogdy_workers = match cfg.subrender_workers.env_val() {
            Some("6") => "6",
            Some("8") => "8",
            _ => "5",
        };
        upsert(&mut out, "BOGDY_SUBRENDER_WORKERS", bogdy_workers.into());
    }
    if hw.vram_mb >= 15_000 {
        upsert(&mut out, "BOGDY_KEPT_MIPS_MB", "2048".into());
    } else if hw.vram_mb >= 10_000 {
        upsert(&mut out, "BOGDY_KEPT_MIPS_MB", "1024".into());
    }
    if hw.total_ram_mb >= 28_000 {
        upsert(&mut out, "BOGDY_DRIVER_CACHE_TRIM", "0".into());
    }

    upsert(
        &mut out,
        "BOGDY_HIDE_PIPELINE_BANNER",
        if cfg.vodka_hide_pipeline_banner { "1" } else { "0" }.into(),
    );
    upsert(&mut out, "BOGDY_VSYNC", if cfg.vodka_vsync { "1" } else { "0" }.into());

    let dlss5_fg_active = hw.is_nvidia && cfg.dlss5_enabled && cfg.dlss5_fg_mult >= 2;
    if dlss5_fg_active {
        upsert(&mut out, "BOGDY_REFLEX", "0".into());
        upsert(&mut out, "BOGDY_MFG_UNLOCKER", "0".into());
        upsert(&mut out, "BOGDY_ASYNC_COMPUTE", "0".into());
    }

    out
}

/// Syncs VIctory Bogdy's `<BOGDY_DATA_DIR>\7952987A\settings.ini` with NVIDIA-safe V2.5.0 settings:
/// - Always uses `display_mode = borderless` (pairs with `BOGDY_SWAPCHAIN_WINDOW=0` for exact 1:1).
/// - On NVIDIA: sets `upscaler = dlss`, `dlss_preset = M` (or chosen preset), `vsync = off` (unless
///   explicitly requested), `scaling_mode = default` (prevents native 1/1 override traps), and
///   `ray_reconstruction = off` unless RT + sufficient VRAM are active.
/// - When Streamline Shield is ON: routes `frame_generator = fsr` so optional 2x FG works cleanly
///   without loading `sl.dlss_g.dll`.
/// - Never touches `options.ini` or launcher `config.json` (preserves built shader cache identity!).
/// Parses inline `; Values: ...` comment lines from a Bogdy `settings.ini` so
/// `sync_bogdy_settings_ini_at` never writes values rejected by the host schema
/// (for example `upscaler = dlss` or `frame_generator = dlss` on AMD-only Bogdy v3.1.1).
fn bogdy_ini_inline_allowed_values(lines: &[String], key: &str) -> Option<Vec<String>> {
    let mut pending_vals: Option<Vec<String>> = None;
    for raw in lines {
        let t = raw.trim();
        if let Some(rest) = t.strip_prefix(';').or_else(|| t.strip_prefix('#')) {
            let r = rest.trim();
            if let Some(after) = r
                .strip_prefix("Values:")
                .or_else(|| r.strip_prefix("values:"))
            {
                let cut_paren = after.split('(').next().unwrap_or(after);
                let cut_sent = cut_paren.split(". ").next().unwrap_or(cut_paren);
                let cut_dot = cut_sent.trim_end_matches('.');
                let vals: Vec<String> = cut_dot
                    .split(',')
                    .map(|s| s.trim().to_ascii_lowercase())
                    .filter(|s| !s.is_empty())
                    .collect();
                if !vals.is_empty() {
                    pending_vals = Some(vals);
                }
            }
            continue;
        }
        if t.is_empty() || t.starts_with('[') {
            pending_vals = None;
            continue;
        }
        if let Some((k, _)) = t.split_once('=') {
            if k.trim().eq_ignore_ascii_case(key) {
                return pending_vals;
            }
            pending_vals = None;
        }
    }
    None
}

/// Syncs VIctory Bogdy's `<BOGDY_DATA_DIR>\7952987A\settings.ini` with schema-valid settings:
/// respects inline `; Values:` constraints (e.g. Bogdy v3.1.1 AMD-only `upscaler`/`frame_generator`),
/// never writes invalid `ray_tracing = on` (normalizing to `full`/`lite`/`off`), and cleanly
/// downgrades stale `[untested]` ultra keys when switching presets.
pub fn sync_bogdy_settings_ini_at(
    path: &Path,
    cfg: &BoostConfig,
    hw: &HardwareProfile,
) -> Result<(), String> {
    if cfg.is_stock_clean() {
        // Strict 0-M0-Graphics-Intervention: leave Bogdy settings.ini completely untouched!
        return Ok(());
    }
    let existing = match std::fs::read_to_string(path) {
        Ok(s) => s,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(format!("read Bogdy settings.ini failed: {e}")),
    };
    if path.is_file() {
        let bak = path.with_extension("ini.pre-m0.bak");
        if !bak.exists() {
            let _ = std::fs::copy(path, &bak);
        }
    }

    let mut lines: Vec<String> = existing.lines().map(str::to_owned).collect();
    let shield_on = hw.is_nvidia && cfg.bogdy_streamline_shield;
    let dlss5_fg_excludes = hw.is_nvidia && cfg.dlss5_enabled && cfg.dlss5_fg_mult >= 2;

    // 1:1 swapchain stability: borderless pairs cleanly with BOGDY_SWAPCHAIN_WINDOW=0
    let disp_mode = match cfg.display_mode {
        crate::config::DisplayModeOpt::Windowed => "windowed",
        crate::config::DisplayModeOpt::Fullscreen | crate::config::DisplayModeOpt::Borderless => {
            "borderless"
        }
    };
    upsert_ini_key(&mut lines, Some("picture"), "display_mode", disp_mode);
    upsert_ini_key(&mut lines, Some("picture"), "scaling_mode", "default");
    upsert_ini_key(
        &mut lines,
        Some("picture"),
        "vsync",
        if cfg.vodka_vsync { "on" } else { "off" },
    );

    let rt_env_off = std::env::var("BOGDY_RT")
        .ok()
        .is_some_and(|v| v.trim().eq_ignore_ascii_case("off"));
    let rt_launcher_off = std::env::var("BOGDY_RT").is_err()
        && std::env::var_os("LOCALAPPDATA")
            .map(|l| {
                PathBuf::from(l)
                    .join("VIctoryBogdy")
                    .join("launcher")
                    .join("config.json")
            })
            .and_then(|p| std::fs::read_to_string(p).ok())
            .is_some_and(|txt| {
                txt.find("\"ray_tracing\"")
                    .and_then(|pos| txt[pos..].find(':').map(|c| &txt[pos + c + 1..]))
                    .is_some_and(|rest| rest.trim_start().starts_with("false"))
            });
    let rt_is_off = rt_env_off || rt_launcher_off;

    let allowed_upscaler = bogdy_ini_inline_allowed_values(&lines, "upscaler");
    let allowed_fg = bogdy_ini_inline_allowed_values(&lines, "frame_generator");
    let upscaler_allows_dlss = allowed_upscaler
        .as_ref()
        .is_none_or(|vals| vals.iter().any(|v| v == "dlss"));
    let fg_allows_dlss = allowed_fg
        .as_ref()
        .is_none_or(|vals| vals.iter().any(|v| v == "dlss"));

    // Sanitize any legacy invalid `ray_tracing = on` (Bogdy v3.1.1 only accepts default, off, lite, full).
    for line in &mut lines {
        let t = line.trim();
        if !t.starts_with(';')
            && !t.starts_with('#')
            && let Some((k, v)) = t.split_once('=')
            && k.trim().eq_ignore_ascii_case("ray_tracing")
            && v.split([';', '#'])
                .next()
                .unwrap_or("")
                .trim()
                .eq_ignore_ascii_case("on")
        {
            *line = "ray_tracing = full".to_owned();
        }
    }

    if hw.is_nvidia {
        let raw_up = match cfg.upscaler_choice.env_val() {
            Some(v) => v,
            None => "dlss",
        };
        let up = if raw_up == "dlss" && !upscaler_allows_dlss {
            if allowed_upscaler
                .as_ref()
                .is_some_and(|vals| vals.iter().any(|v| v == "fsr"))
            {
                "fsr"
            } else {
                "default"
            }
        } else if let Some(ref vals) = allowed_upscaler
            && !vals.iter().any(|v| v.eq_ignore_ascii_case(raw_up))
        {
            if vals.iter().any(|v| v == "fsr") {
                "fsr"
            } else {
                "default"
            }
        } else {
            raw_up
        };
        upsert_ini_key(&mut lines, Some("picture"), "upscaler", up);
        if upscaler_allows_dlss {
            let preset = cfg.dlss_preset.env_val_opt().unwrap_or("M").to_ascii_uppercase();
            upsert_ini_key(&mut lines, Some("picture"), "dlss_preset", &preset);
        }

        let raw_fg = if shield_on || !fg_allows_dlss {
            "fsr"
        } else {
            cfg.frame_generator_choice.env_val().unwrap_or("dlss")
        };
        let fg_backend = if let Some(ref vals) = allowed_fg
            && !vals.iter().any(|v| v.eq_ignore_ascii_case(raw_fg))
        {
            if vals.iter().any(|v| v == "fsr") {
                "fsr"
            } else {
                "default"
            }
        } else {
            raw_fg
        };
        upsert_ini_key(&mut lines, Some("picture"), "frame_generator", fg_backend);

        let reflex_val = if cfg.reflex_mode == ReflexMode::Off || dlss5_fg_excludes {
            "off"
        } else if cfg.dlss5_enabled {
            "on"
        } else {
            "boost"
        };
        // Remove trailing duplicate `reflex` that VIctory Bogdy's default-settings.ini places under [controls]
        remove_ini_key(&mut lines, Some("controls"), "reflex");
        upsert_ini_key(&mut lines, Some("picture"), "reflex", reflex_val);

        // Keep Ray Reconstruction OFF whenever RT is disabled (in BOGDY_RT env OR Bogdy launcher config.json),
        // when the installed Bogdy engine rejects DLSS (AMD-only v3.1.1), or when VRAM-constrained by DLSS 5.
        let allow_rr = upscaler_allows_dlss
            && cfg.vodka_ray_reconstruction
            && !rt_is_off
            && !(cfg.dlss5_enabled && (hw.vram_mb == 0 || hw.vram_mb <= 18_432));
        upsert_ini_key(
            &mut lines,
            Some("picture"),
            "ray_reconstruction",
            if allow_rr { "on" } else { "off" },
        );
    }

    let ultra_fg_cap_2x =
        cfg.ultra_rt_visuals && hw.is_nvidia && hw.vram_mb > 0 && hw.vram_mb <= 18_432;

    let bogdy_max_fps = !cfg.ultra_rt_visuals
        && !cfg.ps5_pro_quality
        && (matches!(
            cfg.active_profile,
            crate::config::ActiveProfile::Template(
                crate::config::SmartPreset::MaxFpsSeriesS
                    | crate::config::SmartPreset::LowVramSafe
            )
        ) || matches!(
            cfg.f10_picture_target,
            F10PictureTarget::SeriesS1080NoFg
                | F10PictureTarget::SeriesS1080Quality2xFg
                | F10PictureTarget::SeriesS1440NoFg
                | F10PictureTarget::SeriesS1440Quality2xFg
        ));
    let bogdy_series_x_balanced = !bogdy_max_fps
        && !cfg.ultra_rt_visuals
        && !cfg.ps5_pro_quality
        && matches!(
            cfg.active_profile,
            crate::config::ActiveProfile::Template(crate::config::SmartPreset::SeriesXBalanced)
        );
    let bogdy_balanced = !bogdy_max_fps
        && !bogdy_series_x_balanced
        && !cfg.ultra_rt_visuals
        && !cfg.ps5_pro_quality
        && matches!(
            cfg.active_profile,
            crate::config::ActiveProfile::Template(crate::config::SmartPreset::SmartBalanced)
        );

    if cfg.f10_picture_target != F10PictureTarget::KeepUserCurrent {
        let up_mode = if bogdy_max_fps {
            if hw.display_res_tier() >= 2160 {
                "ultra performance"
            } else {
                "performance"
            }
        } else if cfg.f10_picture_target == F10PictureTarget::SeriesX1440Balanced3xFg
            || bogdy_series_x_balanced
        {
            "balanced"
        } else {
            "quality"
        };
        upsert_ini_key(&mut lines, Some("picture"), "upscaler_mode", up_mode);
        let fg_val = if dlss5_fg_excludes
            || cfg.f10_picture_target.is_dlss5_no_fg()
            || (shield_on && hw.is_nvidia)
        {
            "off"
        } else {
            match cfg.f10_picture_target {
                F10PictureTarget::SeriesS1080NoFg
                | F10PictureTarget::SeriesS1440NoFg
                | F10PictureTarget::SeriesX1080NoFg
                | F10PictureTarget::SeriesX1440NoFg
                | F10PictureTarget::SeriesX4kNoFg => "off",
                F10PictureTarget::SeriesS1080Quality2xFg
                | F10PictureTarget::SeriesS1440Quality2xFg
                | F10PictureTarget::SeriesX1080Quality2xFg
                | F10PictureTarget::SeriesX1440Quality2xFg => "2x",
                F10PictureTarget::SeriesX1440Balanced3xFg
                | F10PictureTarget::SeriesS1440MaxRtDlss5
                | F10PictureTarget::SeriesS4kMaxRtDlss5
                | F10PictureTarget::SeriesX4kQuality3xFg => {
                    if shield_on || ultra_fg_cap_2x { "2x" } else { "3x" }
                }
                F10PictureTarget::SeriesX1440MaxRtDlss5
                | F10PictureTarget::SeriesX4kMaxRtDlss5 => {
                    if shield_on || ultra_fg_cap_2x { "2x" } else { "4x" }
                }
                _ => "off",
            }
        };
        upsert_ini_key(&mut lines, Some("picture"), "frame_generation", fg_val);
        upsert_ini_key(&mut lines, Some("picture"), "frame_rate", "unlimited");
        upsert_ini_key(&mut lines, Some("picture"), "anisotropy", "16x");
    } else if dlss5_fg_excludes || (shield_on && hw.is_nvidia) {
        upsert_ini_key(&mut lines, Some("picture"), "frame_generation", "off");
    } else if hw.is_nvidia {
        let has_fg_key = lines.iter().any(|l| {
            let t = l.trim();
            !t.starts_with(';')
                && !t.starts_with('#')
                && t.split_once('=')
                    .is_some_and(|(k, _)| k.trim().eq_ignore_ascii_case("frame_generation"))
        });
        let exceeds_2x = lines.iter().any(|l| {
            let t = l.trim();
            !t.starts_with(';')
                && !t.starts_with('#')
                && t.split_once('=').is_some_and(|(k, v)| {
                    k.trim().eq_ignore_ascii_case("frame_generation")
                        && matches!(v.trim().to_ascii_lowercase().as_str(), "3x" | "4x")
                })
        });
        if !has_fg_key || (ultra_fg_cap_2x && exceeds_2x) {
            upsert_ini_key(&mut lines, Some("picture"), "frame_generation", "2x");
        }
    }

    if cfg.rs_anti_blur {
        upsert_ini_key(&mut lines, Some("picture"), "motion_blur", "off");
        upsert_ini_key(&mut lines, Some("picture"), "vignette", "off");
        upsert_ini_key(&mut lines, Some("picture"), "aim_vignette", "off");
        upsert_ini_key(&mut lines, Some("picture"), "dark_edges", "off");
        upsert_ini_key(&mut lines, Some("picture"), "heat_haze", "off");
    }

    // Scrub stray [picture] copies of keys that Bogdy defines strictly under [untested]
    for key in [
        "global_illumination_quality",
        "reflection_quality",
        "manual_mip_bias",
    ] {
        remove_ini_key(&mut lines, Some("picture"), key);
    }

    if cfg.ultra_rt_visuals {
        if hw.is_nvidia {
            upsert_ini_key(
                &mut lines,
                Some("picture"),
                "neural_rendering",
                if cfg.dlss5_neural_opt_out { "off" } else { "on" },
            );
        }
        upsert_ini_key(&mut lines, Some("picture"), "texture_detail", "full");
        upsert_ini_key(&mut lines, Some("picture"), "anisotropy", "16x");
        upsert_ini_key(&mut lines, Some("picture"), "depth_of_field", "off");
        upsert_ini_key(&mut lines, Some("picture"), "vrs_enabled", "off");

        for (k, v) in [
            ("global_illumination_quality", "ultra"),
            ("reflection_quality", "ultra"),
            ("lighting_quality", "ultra"),
            ("directional_shadow_quality", "ultra"),
            ("local_shadow_quality", "ultra"),
            ("shadow_soft_shadows", "ultra"),
            ("volumetrics_quality", "ultra"),
            ("subsurface_scatter_quality", "ultra"),
            ("pom_quality", "ultra"),
            ("water_quality", "ultra"),
            ("mirror_quality", "ultra"),
            ("texture_streaming_quality", "ultra"),
            ("ped_max_texture_quality", "ultra"),
            ("weapon_max_texture_quality", "ultra"),
            ("max_tex_upgrades_per_frame", "20"),
            ("lod_scale", "1.5"),
            ("grass_lod", "1.5"),
            ("manual_mip_bias", "-0.5"),
        ] {
            upsert_ini_key(&mut lines, Some("untested"), k, v);
        }
        if !rt_is_off {
            for (k, v) in [
                ("bvh_quality", "ultra"),
                ("rt_directional_shadows", "ultra"),
                ("rt_local_shadows", "ultra"),
                ("rt_dynamic_shadows", "on"),
            ] {
                upsert_ini_key(&mut lines, Some("untested"), k, v);
            }
        }
    } else if cfg.ps5_pro_quality {
        upsert_ini_key(&mut lines, Some("picture"), "texture_detail", "full");
        upsert_ini_key(&mut lines, Some("picture"), "anisotropy", "16x");
        for &(k, v) in PS5_PRO_SETTINGS {
            if rt_is_off
                && matches!(
                    k,
                    "bvh_quality"
                        | "rt_directional_shadows"
                        | "rt_lod_light_shadows"
                        | "rt_dynamic_shadows"
                )
            {
                continue;
            }
            upsert_ini_key(&mut lines, Some("untested"), k, v);
        }
    } else if bogdy_max_fps {
        upsert_ini_key(&mut lines, Some("picture"), "picture_mode", "series-s");
        upsert_ini_key(
            &mut lines,
            Some("picture"),
            "upscaler_mode",
            if hw.display_res_tier() >= 2160 {
                "ultra performance"
            } else {
                "performance"
            },
        );
        // Keep VRS off and RT moving shadows on to prevent shadow edge/object flickering.
        upsert_ini_key(&mut lines, Some("picture"), "vrs_enabled", "off");
        upsert_ini_key(&mut lines, Some("picture"), "texture_detail", "1 level down");
        for (k, v) in [
            ("global_illumination_quality", "medium"),
            ("reflection_quality", "low"),
            ("lighting_quality", "medium"),
            ("bvh_quality", "low"),
            ("rt_directional_shadows", "low"),
            ("rt_local_shadows", "low"),
            ("rt_dynamic_shadows", "on"),
            ("directional_shadow_quality", "medium"),
            ("local_shadow_quality", "low"),
            ("shadow_soft_shadows", "default"),
            ("directional_screen_space_shadow_quality", "0"),
            ("volumetrics_quality", "low"),
            ("subsurface_scatter_quality", "low"),
            ("pom_quality", "low"),
            ("water_quality", "low"),
            ("mirror_quality", "low"),
            ("texture_streaming_quality", "low"),
            ("ped_max_texture_quality", "medium"),
            ("weapon_max_texture_quality", "low"),
            ("max_tex_upgrades_per_frame", "5"),
            ("lod_scale", "0.5"),
            ("grass_lod", "0.25"),
            ("manual_mip_bias", "0"),
        ] {
            upsert_ini_key(&mut lines, Some("untested"), k, v);
        }
        apply_extended_max_fps_downgrade_existing(&mut lines);
    } else if bogdy_series_x_balanced || bogdy_balanced {
        upsert_ini_key(&mut lines, Some("picture"), "picture_mode", "series-x");
        upsert_ini_key(
            &mut lines,
            Some("picture"),
            "upscaler_mode",
            if bogdy_series_x_balanced { "balanced" } else { "quality" },
        );
        upsert_ini_key(&mut lines, Some("picture"), "vrs_enabled", "default");
        for k in [
            "global_illumination_quality",
            "reflection_quality",
            "lighting_quality",
            "bvh_quality",
            "rt_directional_shadows",
            "rt_local_shadows",
            "rt_dynamic_shadows",
            "directional_shadow_quality",
            "local_shadow_quality",
            "shadow_soft_shadows",
            "volumetrics_quality",
            "subsurface_scatter_quality",
            "pom_quality",
            "water_quality",
            "mirror_quality",
            "texture_streaming_quality",
            "ped_max_texture_quality",
            "weapon_max_texture_quality",
            "max_tex_upgrades_per_frame",
            "lod_scale",
            "grass_lod",
            "manual_mip_bias",
        ] {
            upsert_ini_key(&mut lines, Some("untested"), k, "default");
        }
        reset_existing_ultra_keys_to_default(&mut lines, Some("untested"));
    }
    if hw.needs_amd_rt_local_shadows_low() && !rt_is_off {
        upsert_ini_key(&mut lines, Some("untested"), "rt_local_shadows", "low");
    }

    let sharp = if cfg.neural_clarity != crate::config::NeuralClarityMode::Off
        || (cfg.dlss5_enabled && cfg.dlss5_pause_clarity)
    {
        "off"
    } else if cfg.ultra_rt_visuals {
        "0.3"
    } else if cfg.rs_anti_blur {
        "0.2"
    } else {
        "default"
    };
    upsert_ini_key(&mut lines, Some("picture"), "upscaler_sharpening", sharp);

    let _ = dedup_ini_sections(&mut lines);
    let mut out = lines.join("\n");
    out.push('\n');
    atomic_write_text(path, &out).map_err(|e| format!("write Bogdy settings.ini failed: {e}"))?;
    invalidate_fg_cache();
    Ok(())
}

const EXTENDED_MAX_FPS_DOWNGRADE: &[(&str, &str)] = &[
    ("global_illumination_quality", "medium"),
    ("reflection_quality", "low"),
    ("mirror_quality", "low"),
    ("lighting_quality", "medium"),
    ("bvh_quality", "low"),
    ("rt_directional_shadows", "low"),
    ("rt_local_shadows", "low"),
    ("rt_lod_light_shadows", "off"),
    ("rt_dynamic_shadows", "on"),
    ("directional_shadow_quality", "medium"),
    ("local_shadow_quality", "low"),
    ("shadow_soft_shadows", "default"),
    ("directional_screen_space_shadow_quality", "0"),
    ("shadow_alpha_shadow_quality", "low"),
    ("shadow_alpha_tinted_shadows", "off"),
    ("shadow_grass_shadows", "low"),
    ("shadow_long_shadows", "off"),
    ("shadow_particle_shadows", "default"),
    ("volumetrics_quality", "low"),
    ("volumetrics_lighting_quality", "low"),
    ("volumetrics_raymarch_resolution_unclamped", "off"),
    ("water_quality", "low"),
    ("water_lighting_quality", "low"),
    ("water_simulation_quality", "low"),
    ("water_surface_wave_sim_quality", "low"),
    ("water_tessellation_quality", "low"),
    ("water_reflection_ssr", "off"),
    ("particle_quality", "low"),
    ("subsurface_scatter_quality", "low"),
    ("tessellation", "low"),
    ("pom_quality", "low"),
    ("decal_quality", "low"),
    ("texture_streaming_quality", "low"),
    ("ped_max_texture_quality", "medium"),
    ("people_texture_limit", "medium"),
    ("ped_prop_max_texture_quality", "medium"),
    ("people_props_texture_limit", "medium"),
    ("vehicle_max_texture_quality", "medium"),
    ("vehicle_texture_limit", "medium"),
    ("weapon_max_texture_quality", "low"),
    ("weapon_texture_limit", "low"),
    ("vehicle_hd_count", "0"),
    ("lod_scale", "0.5"),
    ("object_detail_distance", "0.5"),
    ("grass_lod", "0.25"),
    ("small_cull_threshold", "4"),
    ("max_tex_upgrades_per_frame", "5"),
    ("texture_upgrades_a_frame", "5"),
    ("tree_quality", "low"),
    ("tree_tessellation_enabled", "off"),
    ("imposter_quality", "low"),
    ("vehicle_lod_bias", "0.5"),
    ("hair_simulation_quality", "low"),
    ("fur_display_quality", "low"),
];

/// Downgrades any already-present extended quality/RT/streaming keys in-place for Max FPS
/// (never appends unknown keys on minimal/older builds and preserves section placement & key aliases).
fn apply_extended_max_fps_downgrade_existing(lines: &mut [String]) {
    for line in lines.iter_mut() {
        let t = line.trim();
        if t.is_empty() || t.starts_with(';') || t.starts_with('#') || t.starts_with('[') {
            continue;
        }
        let Some((k, _)) = t.split_once('=') else {
            continue;
        };
        let key_trim = k.trim();
        if let Some(&(_, target)) = EXTENDED_MAX_FPS_DOWNGRADE
            .iter()
            .find(|(ek, _)| ek.eq_ignore_ascii_case(key_trim))
        {
            *line = format!("{key_trim} = {target}");
        }
    }
}

/// Resets any already-present quality/RT/streaming key left at `ultra` back to `default` in-place
/// when switching down to Performance / Balanced presets.
fn reset_existing_ultra_keys_to_default(lines: &mut [String], _preferred_section: Option<&str>) {
    for line in lines.iter_mut() {
        let t = line.trim();
        if t.is_empty() || t.starts_with(';') || t.starts_with('#') || t.starts_with('[') {
            continue;
        }
        let Some((k, v)) = t.split_once('=') else {
            continue;
        };
        let key_trim = k.trim();
        let val_trim = v.split([';', '#']).next().unwrap_or("").trim();
        if val_trim.eq_ignore_ascii_case("ultra")
            && EXTENDED_MAX_FPS_DOWNGRADE
                .iter()
                .any(|(ek, _)| ek.eq_ignore_ascii_case(key_trim))
        {
            *line = format!("{key_trim} = default");
        }
    }
}

pub const PS5_PRO_SETTINGS: &[(&str, &str)] = &[
    ("global_illumination_quality", "high"),
    ("reflection_quality", "high"),
    ("mirror_quality", "high"),
    ("lighting_quality", "high"),
    ("directional_shadow_quality", "high"),
    ("local_shadow_quality", "medium"),
    ("shadow_soft_shadows", "high"),
    ("directional_screen_space_shadow_quality", "2"),
    ("shadow_alpha_shadow_quality", "high"),
    ("shadow_alpha_tinted_shadows", "on"),
    ("shadow_grass_shadows", "high"),
    ("shadow_long_shadows", "on"),
    ("shadow_particle_shadows", "on"),
    ("bvh_quality", "ultra"),
    ("rt_directional_shadows", "low"),
    ("rt_lod_light_shadows", "on"),
    ("rt_dynamic_shadows", "on"),
    ("particle_quality", "high"),
    ("subsurface_scatter_quality", "high"),
    ("tessellation", "high"),
    ("volumetrics_quality", "high"),
    ("volumetrics_lighting_quality", "medium"),
    ("volumetrics_raymarch_resolution_unclamped", "on"),
    ("water_quality", "high"),
    ("water_lighting_quality", "high"),
    ("water_simulation_quality", "high"),
    ("water_surface_wave_sim_quality", "high"),
    ("damage_models_enabled", "on"),
    ("decal_quality", "high"),
    ("decoration_resolution_shift", "0"),
    ("deepsurface_quality", "high"),
    ("fur_display_quality", "high"),
    ("hair_gpu_memory_budget", "high"),
    ("hair_simulation_quality", "high"),
    ("pom_quality", "high"),
    ("max_tex_upgrades_per_frame", "20"),
    ("texture_streaming_quality", "high"),
    ("ped_max_texture_quality", "ultra"),
    ("ped_prop_max_texture_quality", "ultra"),
    ("vehicle_max_texture_quality", "ultra"),
    ("vehicle_hd_count", "2"),
    ("weapon_max_texture_quality", "high"),
    ("tree_tessellation_enabled", "off"),
    ("map_msaa", "on"),
    ("vrs_enabled", "off"),
    ("timecycle_quality", "medium"),
    ("async_compute_enabled", "off"),
];

pub fn vodka_draw_scale_ini_val(pct: u32) -> &'static str {
    if pct <= 55 {
        "50%"
    } else if pct <= 65 {
        "60%"
    } else if pct <= 75 {
        "70%"
    } else if pct <= 85 {
        "80%"
    } else if pct <= 95 {
        "90%"
    } else {
        "default"
    }
}

pub fn vodka_density_ini_val(pct: u32) -> &'static str {
    if pct <= 57 {
        "50%"
    } else if pct <= 70 {
        "65%"
    } else if pct <= 80 {
        "75%"
    } else if pct <= 92 {
        "85%"
    } else {
        "default"
    }
}

pub fn sync_vodka_settings_ini_at(
    path: &Path,
    cfg: &BoostConfig,
    hw: &HardwareProfile,
) -> Result<(), String> {
    use crate::config::VodkaSyncMask;

    if cfg.is_stock_clean() {
        // Strict 0-M0-Graphics-Intervention: leave VODKA settings.ini completely untouched!
        return Ok(());
    }
    let mask = cfg.vodka_sync_mask;
    let is_tuned_active_preset = matches!(
        cfg.active_profile,
        crate::config::ActiveProfile::Template(p)
            if p != crate::config::SmartPreset::SmartBalanced
                && p != crate::config::SmartPreset::StockClean
    );
    let full_sync = cfg.f10_picture_target != F10PictureTarget::KeepUserCurrent
        || is_tuned_active_preset
        || mask.contains(VodkaSyncMask::ALL);
    let vodka_max_fps = !cfg.ultra_rt_visuals
        && !cfg.ps5_pro_quality
        && (matches!(
            cfg.active_profile,
            crate::config::ActiveProfile::Template(
                crate::config::SmartPreset::MaxFpsSeriesS
                    | crate::config::SmartPreset::LowVramSafe
            )
        ) || matches!(
            cfg.f10_picture_target,
            F10PictureTarget::SeriesS1080NoFg
                | F10PictureTarget::SeriesS1080Quality2xFg
                | F10PictureTarget::SeriesS1440NoFg
                | F10PictureTarget::SeriesS1440Quality2xFg
        ));
    let vodka_series_x_balanced = !vodka_max_fps
        && !cfg.ultra_rt_visuals
        && !cfg.ps5_pro_quality
        && matches!(
            cfg.active_profile,
            crate::config::ActiveProfile::Template(crate::config::SmartPreset::SeriesXBalanced)
        );
    let reflex2_on = hw.supports_reflex2() && cfg.reflex_mode == ReflexMode::Reflex2FrameWarp;
    let dlss5_fg_excludes_larp = cfg.dlss5_enabled && cfg.dlss5_fg_mult >= 2;
    let dlss5_vram_guard = cfg.dlss5_enabled && (hw.vram_mb == 0 || hw.vram_mb <= 18_432);
    let clamp_fg = hw.logical_cpus > 0
        && hw.logical_cpus <= 12
        && (full_sync || mask.contains(VodkaSyncMask::FIRST_BOOT_OR_PRESET));

    if cfg.f10_picture_target != F10PictureTarget::KeepUserCurrent {
        sync_f10_settings_ini_at_impl(path, cfg, hw, true)?;
    } else if !path.is_file() {
        return Ok(());
    }

    let existing = std::fs::read_to_string(path)
        .map_err(|e| format!("re-read VODKA settings.ini failed: {e}"))?;
    let mut lines: Vec<String> = existing.lines().map(str::to_owned).collect();

    // Remove legacy incorrect key written by pre-v1.7.6 M0 builds (`vodka.exe` reads `upscaler_sharpener`).
    remove_ini_key(&mut lines, Some("picture"), "sharpener");

    // 1. Anti-blur post-processing keys: only write on preset/full sync OR explicit ANTI_BLUR toggle.
    if full_sync || mask.contains(VodkaSyncMask::ANTI_BLUR) {
        if cfg.rs_anti_blur {
            upsert_ini_key(&mut lines, Some("picture"), "motion_blur", "off");
            if !hw.is_amd {
                upsert_ini_key(&mut lines, Some("picture"), "depth_of_field", "off");
                upsert_ini_key(&mut lines, Some("picture"), "vignette", "off");
                upsert_ini_key(&mut lines, Some("picture"), "aim_vignette", "off");
                upsert_ini_key(&mut lines, Some("picture"), "dark_edges", "off");
                upsert_ini_key(&mut lines, Some("picture"), "heat_haze", "off");
            }
        } else {
            upsert_ini_key(&mut lines, Some("picture"), "motion_blur", "default");
            upsert_ini_key(&mut lines, Some("picture"), "motion_blur_limit", "default");
            upsert_ini_key(&mut lines, Some("picture"), "motion_blur_scale", "default");
            if !hw.is_amd {
                upsert_ini_key(&mut lines, Some("picture"), "depth_of_field", "default");
                upsert_ini_key(&mut lines, Some("picture"), "vignette", "default");
                upsert_ini_key(&mut lines, Some("picture"), "aim_vignette", "default");
                upsert_ini_key(&mut lines, Some("picture"), "dark_edges", "default");
                upsert_ini_key(&mut lines, Some("picture"), "heat_haze", "default");
            }
        }
    }

    // 2. upscaler_sharpener: pause RCAS (`off`) while DLSS 5 is active to prevent double-sharpening,
    //    and restore `cfg.vodka_sharpener` on full/explicit sync or after an M0 DLSS 5 pause.
    let pause_rcas_for_dlss5 = cfg.dlss5_enabled
        && cfg.dlss5_pause_clarity
        && cfg.vodka_sharpener == crate::config::VodkaSharpenerMode::Rcas;
    if pause_rcas_for_dlss5 {
        upsert_ini_key(&mut lines, Some("picture"), "upscaler_sharpener", "off");
    } else if full_sync
        || mask.contains(VodkaSyncMask::SHARPENER)
        || lines.iter().any(|l| {
            l.trim().split_once('=').is_some_and(|(k, v)| {
                k.trim().eq_ignore_ascii_case("upscaler_sharpener")
                    && v.trim().eq_ignore_ascii_case("off")
            })
        })
    {
        upsert_ini_key(
            &mut lines,
            Some("picture"),
            "upscaler_sharpener",
            cfg.vodka_sharpener.ini_val(),
        );
    }

    // 3. upscaler_sharpening: write "off" (valid VODKA value, never "0"), or heal legacy stuck "0".
    if full_sync || mask.contains(VodkaSyncMask::SHARPENING) {
        let target_sharp = if cfg.neural_clarity != crate::config::NeuralClarityMode::Off {
            "off"
        } else if cfg.ultra_rt_visuals && !cfg.dlss5_enabled {
            "0.3"
        } else {
            "default"
        };
        upsert_ini_key(&mut lines, Some("picture"), "upscaler_sharpening", target_sharp);
    } else {
        let stuck_zero = lines.iter().any(|l| {
            l.trim().split_once('=').is_some_and(|(k, v)| {
                k.trim().eq_ignore_ascii_case("upscaler_sharpening") && v.trim() == "0"
            })
        });
        if stuck_zero {
            let target_sharp = if cfg.neural_clarity != crate::config::NeuralClarityMode::Off {
                "off"
            } else {
                "default"
            };
            upsert_ini_key(&mut lines, Some("picture"), "upscaler_sharpening", target_sharp);
        }
    }

    // 4. ray_reconstruction: write on preset/RAY_RECON toggle, OR enforce "off" under <=18GB DLSS 5.
    if full_sync || mask.contains(VodkaSyncMask::RAY_RECON) {
        upsert_ini_key(
            &mut lines,
            Some("picture"),
            "ray_reconstruction",
            if hw.is_nvidia && cfg.vodka_ray_reconstruction && !dlss5_vram_guard {
                "on"
            } else {
                "off"
            },
        );
    } else if dlss5_vram_guard {
        upsert_ini_key(&mut lines, Some("picture"), "ray_reconstruction", "off");
    }

    if hw.is_amd {
        let _ = repair_amd_vodka_picture_keys(&mut lines, cfg.amd_antilag2, full_sync);
    }

    // 5. draw_scale, crowd_density, traffic_density: only touch on preset/DENSITY_SCALE toggle.
    if full_sync || mask.contains(VodkaSyncMask::DENSITY_SCALE) {
        upsert_ini_key(
            &mut lines,
            Some("picture"),
            "draw_scale",
            vodka_draw_scale_ini_val(cfg.vodka_draw_scale_pct),
        );
        upsert_ini_key(
            &mut lines,
            Some("picture"),
            "crowd_density",
            vodka_density_ini_val(cfg.vodka_crowd_density_pct),
        );
        upsert_ini_key(
            &mut lines,
            Some("picture"),
            "traffic_density",
            vodka_density_ini_val(cfg.vodka_traffic_density_pct),
        );
    }

    // 6. Frame Generation, Frame Warp & Reflex arbitration:
    //    - Reflex 2: sync VODKA native `frame_warp = on`, `frame_warp_ahead`, `frame_warp_truekeys`,
    //      and enforce `frame_generation = off` unless `reflex2_allow_fg` (for patched vodka-fw) is on.
    //    - clamp_vodka_fg_to_2x: ONLY during preset apply or first-time auto-tune (never KeepUserCurrent!).
    let is_vodka_fw_patched = path.ancestors().take(4).any(|d| {
        d.join("vodka-stock.exe").is_file() || d.join("whiskey-stock.exe").is_file()
    });
    let had_frame_warp_on = lines.iter().any(|l| {
        l.trim().split_once('=').is_some_and(|(k, v)| {
            k.trim().eq_ignore_ascii_case("frame_warp") && v.trim().eq_ignore_ascii_case("on")
        })
    });
    let had_truekeys_key = lines.iter().any(|l| {
        l.trim()
            .split_once('=')
            .is_some_and(|(k, _)| k.trim().eq_ignore_ascii_case("frame_warp_truekeys"))
    });
    if reflex2_on {
        upsert_ini_key(&mut lines, Some("picture"), "frame_warp", "on");
        if is_vodka_fw_patched {
            let ahead_val = if cfg.reflex2_draw_ahead_pct == 0 {
                "off".to_owned()
            } else {
                format!("{:.1}", (cfg.reflex2_draw_ahead_pct.min(200) as f32) / 100.0)
            };
            upsert_ini_key(&mut lines, Some("picture"), "frame_warp_ahead", &ahead_val);
        } else {
            // Stock vodka.exe ignores `frame_warp_ahead` with a WARN; keep settings.ini clean.
            remove_ini_key(&mut lines, None, "frame_warp_ahead");
        }
        if is_vodka_fw_patched && cfg.reflex2_truekeys {
            upsert_ini_key(&mut lines, Some("picture"), "frame_warp_truekeys", "on");
        } else if is_vodka_fw_patched && had_truekeys_key {
            upsert_ini_key(&mut lines, Some("picture"), "frame_warp_truekeys", "off");
        } else if !is_vodka_fw_patched {
            remove_ini_key(&mut lines, None, "frame_warp_truekeys");
        }
        if !cfg.reflex2_allow_fg {
            upsert_ini_key(&mut lines, Some("picture"), "frame_generation", "off");
            upsert_ini_key(&mut lines, Some("untested"), "desired_fps", "default");
        } else if clamp_fg && !dlss5_fg_excludes_larp {
            clamp_vodka_fg_to_2x(&mut lines);
        }
    } else {
        if !hw.is_amd && (full_sync || mask.contains(VodkaSyncMask::REFLEX) || had_frame_warp_on) {
            upsert_ini_key(&mut lines, Some("picture"), "frame_warp", "off");
        }
        if !is_vodka_fw_patched {
            remove_ini_key(&mut lines, None, "frame_warp_ahead");
            remove_ini_key(&mut lines, None, "frame_warp_truekeys");
        }
        if clamp_fg && !dlss5_fg_excludes_larp {
            clamp_vodka_fg_to_2x(&mut lines);
        }
    }

    // Remove keys that vodka.exe does not read (including anisotropy, which is Bogdy-only) so settings.ini stays clean.
    for key in ["resolution", "weather_fix", "film_grain"] {
        remove_ini_key(&mut lines, Some("picture"), key);
    }
    remove_ini_key(&mut lines, None, "anisotropy");
    for key in [
        "texture_level_bias",
        "texture_upgrades_a_frame",
        "object_detail_distance",
    ] {
        remove_ini_key(&mut lines, Some("untested"), key);
    }
    remove_ini_key(&mut lines, Some("layer"), "keep_graphics_pipelines");
    remove_ini_key(&mut lines, Some("picture"), "keep_graphics_pipelines");
    remove_empty_ini_section(&mut lines, "layer");

    // Only reset small_cull_threshold / hair / fur on preset/full sync so manual F10 edits persist.
    if full_sync {
        for key in [
            "small_cull_threshold",
            "hair_simulation_quality",
            "fur_display_quality",
        ] {
            upsert_ini_key(&mut lines, Some("untested"), key, "default");
        }
        if cfg.ultra_rt_visuals {
            upsert_ini_key(&mut lines, Some("picture"), "global_illumination_quality", "ultra");
            upsert_ini_key(&mut lines, Some("picture"), "reflection_quality", "ultra");
            upsert_ini_key(&mut lines, Some("picture"), "bvh_quality", "ultra");
            upsert_ini_key(&mut lines, Some("picture"), "vrs_enabled", "off");
            upsert_ini_key(&mut lines, Some("picture"), "upscaler_mode", "quality");
            if hw.is_nvidia {
                upsert_ini_key(
                    &mut lines,
                    Some("picture"),
                    "neural_rendering",
                    if cfg.dlss5_neural_opt_out { "off" } else { "on" },
                );
            }
            upsert_ini_key(&mut lines, Some("picture"), "texture_detail", "full");
        } else if cfg.ps5_pro_quality {
            upsert_ini_key(&mut lines, Some("picture"), "texture_detail", "full");
            for &(k, v) in PS5_PRO_SETTINGS {
                upsert_ini_key(&mut lines, Some("untested"), k, v);
            }
        } else if vodka_max_fps {
            let max_fps_up_mode = if hw.display_res_tier() >= 2160 {
                "ultra performance"
            } else {
                "performance"
            };
            for (k, v) in [
                ("global_illumination_quality", "medium"),
                ("reflection_quality", "low"),
                ("bvh_quality", "low"),
                ("mirror_quality", "low"),
                ("directional_shadow_quality", "medium"),
                ("local_shadow_quality", "low"),
                ("volumetrics_quality", "low"),
                ("texture_detail", "1 level down"),
                ("vrs_enabled", "off"),
                ("upscaler_mode", max_fps_up_mode),
                ("ray_reconstruction", "off"),
            ] {
                upsert_ini_key(&mut lines, Some("picture"), k, v);
            }
            apply_extended_max_fps_downgrade_existing(&mut lines);
            let ds = if cfg.vodka_draw_scale_pct < 96 {
                vodka_draw_scale_ini_val(cfg.vodka_draw_scale_pct)
            } else {
                "70%"
            };
            let cd = if cfg.vodka_crowd_density_pct < 93 {
                vodka_density_ini_val(cfg.vodka_crowd_density_pct)
            } else {
                "75%"
            };
            let td = if cfg.vodka_traffic_density_pct < 93 {
                vodka_density_ini_val(cfg.vodka_traffic_density_pct)
            } else {
                "75%"
            };
            upsert_ini_key(&mut lines, Some("picture"), "draw_scale", ds);
            upsert_ini_key(&mut lines, Some("picture"), "crowd_density", cd);
            upsert_ini_key(&mut lines, Some("picture"), "traffic_density", td);
        } else if vodka_series_x_balanced
            || matches!(
                cfg.active_profile,
                crate::config::ActiveProfile::Template(crate::config::SmartPreset::SmartBalanced)
            )
        {
            reset_existing_ultra_keys_to_default(&mut lines, Some("picture"));
            upsert_ini_key(&mut lines, Some("picture"), "vrs_enabled", "default");
            upsert_ini_key(
                &mut lines,
                Some("picture"),
                "upscaler_mode",
                if vodka_series_x_balanced { "balanced" } else { "quality" },
            );
        }
        if hw.needs_amd_rt_local_shadows_low() && !cfg.f10_picture_target.is_series_s() {
            upsert_ini_key(&mut lines, Some("untested"), "rt_local_shadows", "low");
        }
    }

    let _ = dedup_ini_sections(&mut lines);
    flatten_vodka_ini_lines(&mut lines);

    if dlss5_fg_excludes_larp {
        upsert_ini_key(&mut lines, None, "frame_generation", "off");
    }

    if !reflex2_on && !hw.is_amd {
        if full_sync || mask.contains(VodkaSyncMask::REFLEX) {
            let r_val = if !hw.is_nvidia || cfg.reflex_mode == ReflexMode::Off {
                "off"
            } else if cfg.dlss5_enabled {
                if cfg.dlss5_fg_mult >= 2 { "off" } else { "on" }
            } else {
                "boost"
            };
            upsert_ini_key(&mut lines, None, "reflex", r_val);
        } else if cfg.dlss5_enabled {
            let dlss5_reflex = if cfg.dlss5_fg_mult >= 2 || cfg.reflex_mode == ReflexMode::Off {
                Some("off")
            } else if lines.iter().any(|l| {
                l.trim().split_once('=').is_some_and(|(k, v)| {
                    k.trim().eq_ignore_ascii_case("reflex") && v.trim().eq_ignore_ascii_case("boost")
                })
            }) {
                Some("on")
            } else {
                None
            };
            if let Some(v) = dlss5_reflex {
                upsert_ini_key(&mut lines, None, "reflex", v);
            }
        }
    }
    let mut out = lines.join("\n");
    out.push('\n');
    if out != existing {
        atomic_write_text(path, &out).map_err(|e| format!("write VODKA settings.ini failed: {e}"))?;
        invalidate_fg_cache();
    }
    Ok(())
}

/// Flattens VODKA `settings.ini` to top-level `key = value` lines with zero `[section]` headers
/// (preventing `WARN larp_hle::settings: not a key = value line, ignored`) and deduplicates keys
/// case-insensitively keeping the most recently assigned value.
fn flatten_vodka_ini_lines(lines: &mut Vec<String>) {
    let mut flat: Vec<String> = Vec::with_capacity(lines.len());
    let mut key_pos: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    let mut last_blank = false;

    for raw in lines.iter() {
        let t = raw.trim();
        if t.starts_with('[') && t.ends_with(']') {
            continue;
        }
        if t.is_empty() {
            if !flat.is_empty() && !last_blank {
                flat.push(String::new());
                last_blank = true;
            }
            continue;
        }
        last_blank = false;
        if !t.starts_with(';')
            && !t.starts_with('#')
            && let Some((k, v)) = t.split_once('=')
        {
            let key_clean = k.trim();
            let norm = format!("{key_clean} = {}", v.trim());
            let low = key_clean.to_ascii_lowercase();
            if let Some(&idx) = key_pos.get(&low) {
                flat[idx] = norm;
            } else {
                key_pos.insert(low, flat.len());
                flat.push(norm);
            }
        } else {
            flat.push(raw.clone());
        }
    }
    while flat.last().is_some_and(|l| l.trim().is_empty()) {
        flat.pop();
    }
    *lines = flat;
}

fn remove_empty_ini_section(lines: &mut Vec<String>, section: &str) {
    let header = format!("[{section}]");
    let Some(start) = lines
        .iter()
        .position(|l| l.trim().eq_ignore_ascii_case(&header))
    else {
        return;
    };
    let end = lines[start + 1..]
        .iter()
        .position(|l| l.trim().starts_with('['))
        .map_or(lines.len(), |n| start + 1 + n);
    let has_content = lines[start + 1..end].iter().any(|l| {
        let t = l.trim();
        !t.is_empty() && !t.starts_with(';') && !t.starts_with('#')
    });
    if !has_content {
        lines.drain(start..end);
        while lines.last().is_some_and(|l| l.trim().is_empty()) {
            lines.pop();
        }
    }
}

fn clamp_vodka_fg_to_2x(lines: &mut [String]) {
    // Support both flat VODKA settings.ini (top-level keys before any header) and legacy [picture].
    let mut in_picture = true;
    for line in lines.iter_mut() {
        let t = line.trim();
        if t.starts_with('[') {
            in_picture = t.eq_ignore_ascii_case("[picture]");
            continue;
        }
        if in_picture
            && !t.starts_with(';')
            && !t.starts_with('#')
            && let Some((k, v)) = t.split_once('=')
            && k.trim().eq_ignore_ascii_case("frame_generation")
        {
            let val = v.trim().to_ascii_lowercase();
            if matches!(val.as_str(), "3x" | "4x" | "5x" | "6x") {
                *line = "frame_generation = 2x".to_owned();
            }
        }
    }
}

/// Locates `launcher-config.json` for a VODKA installation root (checks `vodka_root`, exe dir,
/// legacy `F:\UserData\larp-launcher`, and `%APPDATA%\app.skuza.vodka`).
pub fn find_vodka_launcher_config_for_root(vodka_root: &Path) -> Option<PathBuf> {
    let mut candidates = Vec::new();
    candidates.push(vodka_root.join("launcher-config.json"));
    if let Some(parent) = vodka_root.parent() {
        let sibling = parent.join("app.skuza.vodka").join("launcher-config.json");
        if sibling != candidates[0] {
            candidates.push(sibling);
        }
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let c = dir.join("launcher-config.json");
        if c != candidates[0] {
            candidates.push(c);
        }
    }
    candidates.push(PathBuf::from(r"F:\UserData\larp-launcher\launcher-config.json"));
    if let Some(appdata) = std::env::var_os("APPDATA") {
        candidates.push(
            PathBuf::from(appdata)
                .join("app.skuza.vodka")
                .join("launcher-config.json"),
        );
    }
    candidates.into_iter().find(|p| p.is_file())
}

fn resolve_vodka_data_dir_from_launcher_config(vodka_root: &Path) -> Option<PathBuf> {
    let cfg_path = find_vodka_launcher_config_for_root(vodka_root)?;
    let text = std::fs::read_to_string(cfg_path).ok()?;
    let (s, e) = json_find_value_span_in_slice(&text, "dataDir")?;
    let raw = text[s..e].trim();
    let unquoted = raw.strip_prefix('"')?.strip_suffix('"')?;
    let mut unescaped = String::with_capacity(unquoted.len());
    let mut chars = unquoted.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('\\') => unescaped.push('\\'),
                Some('/') => unescaped.push('/'),
                Some('"') => unescaped.push('"'),
                Some(other) => {
                    unescaped.push('\\');
                    unescaped.push(other);
                }
                None => {}
            }
        } else {
            unescaped.push(c);
        }
    }
    let trimmed = unescaped.trim();
    (!trimmed.is_empty()).then(|| PathBuf::from(trimmed))
}

fn json_escape_str_val(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            other => out.push(other),
        }
    }
    out.push('"');
    out
}

fn json_find_value_span_in_slice(json: &str, key: &str) -> Option<(usize, usize)> {
    let bytes = json.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'"' {
            i += 1;
            let mut parsed = String::new();
            while i < bytes.len() {
                if bytes[i] == b'\\' && i + 1 < bytes.len() {
                    i += 1;
                    parsed.push(bytes[i] as char);
                    i += 1;
                } else if bytes[i] == b'"' {
                    i += 1;
                    break;
                } else {
                    let ch = json[i..].chars().next()?;
                    parsed.push(ch);
                    i += ch.len_utf8();
                }
            }
            let mut j = i;
            while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            if parsed == key && j < bytes.len() && bytes[j] == b':' {
                j += 1;
                while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                    j += 1;
                }
                if j >= bytes.len() {
                    return None;
                }
                let val_start = j;
                if bytes[j] == b'"' {
                    j += 1;
                    while j < bytes.len() {
                        if bytes[j] == b'\\' && j + 1 < bytes.len() {
                            j += 2;
                        } else if bytes[j] == b'"' {
                            j += 1;
                            return Some((val_start, j));
                        } else {
                            j += 1;
                        }
                    }
                    return None;
                } else {
                    while j < bytes.len()
                        && !matches!(bytes[j], b',' | b'}' | b']' | b' ' | b'\t' | b'\r' | b'\n')
                    {
                        j += 1;
                    }
                    if j > val_start {
                        return Some((val_start, j));
                    }
                    return None;
                }
            }
        } else {
            i += 1;
        }
    }
    None
}

fn json_launch_object_range(json: &str) -> (usize, usize) {
    if let Some((start, _)) = json_find_value_span_in_slice(json, "launch") {
        let bytes = json.as_bytes();
        if start < bytes.len() && bytes[start] == b'{' {
            let mut depth = 0i32;
            let mut in_str = false;
            let mut i = start;
            while i < bytes.len() {
                if in_str {
                    if bytes[i] == b'\\' && i + 1 < bytes.len() {
                        i += 2;
                        continue;
                    }
                    if bytes[i] == b'"' {
                        in_str = false;
                    }
                } else {
                    match bytes[i] {
                        b'"' => in_str = true,
                        b'{' => depth += 1,
                        b'}' => {
                            depth -= 1;
                            if depth == 0 {
                                return (start, i + 1);
                            }
                        }
                        _ => {}
                    }
                }
                i += 1;
            }
        }
    }
    (0, json.len())
}

fn json_patch_launch_field(json: &mut String, key: &str, raw_value: &str) -> bool {
    let (obj_start, obj_end) = json_launch_object_range(json);
    if let Some((rel_s, rel_e)) = json_find_value_span_in_slice(&json[obj_start..obj_end], key) {
        let start = obj_start + rel_s;
        let end = obj_start + rel_e;
        if &json[start..end] != raw_value {
            json.replace_range(start..end, raw_value);
            return true;
        }
    }
    false
}

/// Maps M0's `DlssPresetMode` to the exact uppercase string accepted by `skuza-oss/vodka`'s
/// `launcher/src-tauri/src/config.rs::validate()` (`"default" | "M" | "L" | "K" | "J" | "E" | "D" | "C" | "B" | "A"`).
/// Note: VODKA's validator rejects lowercase letters (e.g. `"m"`) and `"F"` with `"Choose a supported DLSS preset"`.
pub fn vodka_launcher_dlss_preset_val(mode: crate::config::DlssPresetMode) -> &'static str {
    match mode {
        crate::config::DlssPresetMode::ModelM => "M",
        crate::config::DlssPresetMode::ModelL => "L",
        crate::config::DlssPresetMode::ModelK => "K",
        crate::config::DlssPresetMode::ModelJ => "J",
        crate::config::DlssPresetMode::ModelE => "E",
        crate::config::DlssPresetMode::ModelF | crate::config::DlssPresetMode::Auto => "default",
    }
}

/// Syncs M0's active VODKA & Boost settings into `launcher-config.json`'s `"launch"` object
/// without touching `paths`, `theme`, `language`, `autoMinimize`, `gameLanguage`, or `resolution`
/// when `ultrawide` is `true`. Returns the number of modified JSON fields.
pub fn patch_vodka_launcher_config_at(
    path: &Path,
    cfg: &BoostConfig,
    hw: &HardwareProfile,
) -> Result<usize, String> {
    use crate::config::VodkaSyncMask;

    if cfg.is_stock_clean() {
        // Strict 0-M0-Graphics-Intervention: leave launcher-config.json completely untouched!
        return Ok(0);
    }
    let mut text = std::fs::read_to_string(path)
        .map_err(|e| format!("read launcher-config.json {}: {e}", path.display()))?;
    let mut changed = 0usize;

    let mask = cfg.vodka_sync_mask;
    let is_tuned_active_preset = matches!(
        cfg.active_profile,
        crate::config::ActiveProfile::Template(p)
            if p != crate::config::SmartPreset::SmartBalanced
                && p != crate::config::SmartPreset::StockClean
    );
    let full_sync = cfg.f10_picture_target != F10PictureTarget::KeepUserCurrent
        || is_tuned_active_preset
        || mask.contains(VodkaSyncMask::ALL);
    let sync_budgets = full_sync || mask.contains(VodkaSyncMask::LAUNCHER_BUDGETS);
    let sync_dlss_preset = full_sync || mask.contains(VodkaSyncMask::LAUNCHER_DLSS_PRESET);
    let sync_subrender = full_sync
        || mask.contains(VodkaSyncMask::LAUNCHER_SUBRENDER)
        || mask.contains(VodkaSyncMask::FIRST_BOOT_OR_PRESET);

    let (obj_start, obj_end) = json_launch_object_range(&text);
    let ultrawide_on = json_find_value_span_in_slice(&text[obj_start..obj_end], "ultrawide")
        .is_some_and(|(s, e)| &text[obj_start + s..obj_start + e] == "true");

    if let Some(console) = cfg.f10_picture_target.target_console()
        && json_patch_launch_field(&mut text, "console", &json_escape_str_val(console))
    {
        changed += 1;
    }
    if !ultrawide_on
        && let Some(res) = cfg.f10_picture_target.target_resolution()
        && json_patch_launch_field(&mut text, "resolution", &json_escape_str_val(res))
    {
        changed += 1;
    }

    if sync_budgets {
        let eff_stream = if cfg.auto_vram_tuning {
            hw.recommended_stream_budget_mb()
        } else {
            cfg.stream_budget_mb
        };
        if eff_stream > 0
            && json_patch_launch_field(&mut text, "streamBudget", &eff_stream.to_string())
        {
            changed += 1;
        }

        if cfg.card_budget_mb > 0
            && json_patch_launch_field(&mut text, "cardBudget", &cfg.card_budget_mb.to_string())
        {
            changed += 1;
        }

        let eff_mips = if cfg.auto_vram_tuning {
            hw.recommended_kept_mips_mb()
        } else {
            cfg.kept_mips_mb
        };
        if eff_mips > 0 && json_patch_launch_field(&mut text, "keptMipsMb", &eff_mips.to_string())
        {
            changed += 1;
        }
    }

    let dlss_p = if hw.supports_dlss() {
        vodka_launcher_dlss_preset_val(cfg.dlss_preset)
    } else {
        "default"
    };
    let need_dlss_preset_repair = {
        let (ls, le) = json_launch_object_range(&text);
        json_find_value_span_in_slice(&text[ls..le], "dlssPreset").is_some_and(|(s, e)| {
            let cur = text[ls + s..ls + e]
                .trim()
                .trim_matches('"');
            if hw.supports_dlss() {
                !matches!(cur, "M" | "L" | "K" | "J" | "E" | "F" | "default")
            } else {
                cur != "default"
            }
        })
    };
    if (sync_dlss_preset || need_dlss_preset_repair)
        && json_patch_launch_field(&mut text, "dlssPreset", &json_escape_str_val(dlss_p))
    {
        changed += 1;
    }

    // `skuza-oss/vodka` `Config::validate()` enforces `(5..=8).contains(&subrender_workers)`;
    // runtime `LARP_SUBRENDER_WORKERS` env still tunes 6C/12T cleanly without failing launcher validation.
    let workers = cfg
        .subrender_workers
        .env_val()
        .or_else(|| hw.recommended_subrender_workers().env_val())
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(if hw.logical_cpus <= 12 { 5 } else { 8 })
        .clamp(5, 8);
    let need_workers_repair = {
        let (ls, le) = json_launch_object_range(&text);
        json_find_value_span_in_slice(&text[ls..le], "subrenderWorkers").is_some_and(|(s, e)| {
            text[ls + s..ls + e]
                .trim()
                .parse::<u32>()
                .is_ok_and(|w| !(5..=8).contains(&w))
        })
    };
    if (sync_subrender || need_workers_repair)
        && json_patch_launch_field(&mut text, "subrenderWorkers", &workers.to_string())
    {
        changed += 1;
    }

    if sync_budgets {
        let ds_cache = if cfg.dstorage_cache_gb > 0 {
            cfg.dstorage_cache_gb
        } else {
            hw.recommended_dstorage_cache_gb()
        };
        if ds_cache > 0
            && json_patch_launch_field(&mut text, "dstorageCacheGb", &ds_cache.to_string())
        {
            changed += 1;
        }
    }

    let reflex2_on = hw.supports_reflex2() && cfg.reflex_mode == ReflexMode::Reflex2FrameWarp;
    if reflex2_on || full_sync || mask.contains(VodkaSyncMask::LAUNCHER_TEARING) {
        let allow_tearing = if cfg.no_tearing && !reflex2_on {
            "false"
        } else {
            "true"
        };
        if json_patch_launch_field(&mut text, "allowTearing", allow_tearing) {
            changed += 1;
        }
    }
    if reflex2_on || full_sync || mask.contains(VodkaSyncMask::LAUNCHER_VSYNC) {
        if json_patch_launch_field(
            &mut text,
            "vsync",
            if cfg.vodka_vsync && !reflex2_on {
                "true"
            } else {
                "false"
            },
        ) {
            changed += 1;
        }
    }
    if hw.is_amd || cfg.dlss5_enabled || full_sync || mask.contains(VodkaSyncMask::LAUNCHER_ASYNC) {
        if json_patch_launch_field(
            &mut text,
            "asyncCompute",
            if !hw.is_amd && !cfg.dlss5_enabled && cfg.vodka_async_compute {
                "true"
            } else {
                "false"
            },
        ) {
            changed += 1;
        }
    }
    if !hw.is_nvidia {
        let (ls, le) = json_launch_object_range(&text);
        let dlss_int8_val = json_find_value_span_in_slice(&text[ls..le], "dlssInt8")
            .and_then(|(s, _)| text.as_bytes().get(ls + s).copied())
            .map_or("\"off\"", |b| if b == b'"' { "\"off\"" } else { "false" });
        if json_patch_launch_field(&mut text, "dlssInt8", dlss_int8_val) {
            changed += 1;
        }
    }
    if cfg.ultra_rt_visuals && full_sync {
        if json_patch_launch_field(&mut text, "rt", &json_escape_str_val("hardware")) {
            changed += 1;
        }
        if json_patch_launch_field(&mut text, "mipBias", "-0.5") {
            changed += 1;
        }
    } else if cfg.ps5_pro_quality && full_sync {
        if json_patch_launch_field(&mut text, "rt", &json_escape_str_val("hardware")) {
            changed += 1;
        }
        if json_patch_launch_field(&mut text, "weatherFix", "true") {
            changed += 1;
        }
    }

    if (full_sync || mask.contains(VodkaSyncMask::LAUNCHER_BANNER))
        && json_patch_launch_field(
            &mut text,
            "hidePipelineBanner",
            if cfg.vodka_hide_pipeline_banner { "true" } else { "false" },
        )
    {
        changed += 1;
    }
    if (full_sync || mask.contains(VodkaSyncMask::LAUNCHER_WEATHER))
        && json_patch_launch_field(
            &mut text,
            "weatherFix",
            if cfg.weather_fix { "true" } else { "false" },
        )
    {
        changed += 1;
    }
    if (full_sync || mask.contains(VodkaSyncMask::LAUNCHER_DS_TRIGGERS))
        && json_patch_launch_field(
            &mut text,
            "dsTriggers",
            if cfg.ds_triggers { "true" } else { "false" },
        )
    {
        changed += 1;
    }
    if (full_sync || mask.contains(VodkaSyncMask::LAUNCHER_PERF))
        && json_patch_launch_field(
            &mut text,
            "perfOverlay",
            if cfg.larp_perf_overlay_boot { "true" } else { "false" },
        )
    {
        changed += 1;
    }

    let dlss5_no_f10_fg = hw.is_nvidia
        && (cfg.f10_picture_target.is_dlss5_no_fg()
            || (cfg.dlss5_enabled && cfg.dlss5_fg_mult >= 2));
    let ada_dlss5_native = hw.gpu_arch == crate::config::GpuArch::NvidiaAda && cfg.dlss5_enabled;
    let use_mfg = hw.is_nvidia
        && cfg.mfg_unlocker
        && (!reflex2_on || cfg.reflex2_allow_fg)
        && !dlss5_no_f10_fg
        && !ada_dlss5_native
        && hw.gpu_arch != crate::config::GpuArch::NvidiaBlackwell;
    if reflex2_on
        || dlss5_no_f10_fg
        || ada_dlss5_native
        || full_sync
        || mask.contains(VodkaSyncMask::LAUNCHER_MFG)
    {
        if json_patch_launch_field(
            &mut text,
            "useMfgUnlocker",
            if use_mfg { "true" } else { "false" },
        ) {
            changed += 1;
        }
    }

    if changed > 0 {
        atomic_write_text(path, &text)
            .map_err(|e| format!("write launcher-config.json {}: {e}", path.display()))?;
    }
    Ok(changed)
}

/// Applies AMD-optimized F10 `settings.ini` values for either:
/// - `disable_f10_fg = true`: **AMD DLSS 5 NR-Safe** (`upscaler = fsr`, `upscaler_mode = quality`,
///   `upscaler_sharpening = off`, `frame_generation = off` for AMDLSS5 Neural Apex / NeuralHub FG,
///   `antilag2 = on`, `reflex = off`).
/// - `disable_f10_fg = false`: **Pure FSR 4.1.2 + 2x FSR FG** (`upscaler = fsr`, `upscaler_mode = quality`,
///   `upscaler_sharpening = 0.2`, `frame_generation = 2x`, `frame_generator = fsr`, `antilag2 = on`,
///   `reflex = off`).
pub fn apply_amd_f10_profile_at(path: &Path, disable_f10_fg: bool) -> Result<String, String> {
    let existing = match std::fs::read_to_string(path) {
        Ok(s) => s,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(format!("read settings.ini failed: {e}")),
    };
    if path.is_file() {
        let bak = path.with_extension("ini.pre-boost.bak");
        if !bak.exists() {
            let _ = std::fs::copy(path, &bak);
        }
    }
    let mut lines: Vec<String> = existing.lines().map(str::to_owned).collect();
    let entries: &[(&str, &str)] = if disable_f10_fg {
        &[
            ("upscaler", "fsr"),
            ("upscaler_mode", "quality"),
            ("upscaler_sharpening", "off"),
            ("ray_reconstruction", "off"),
            ("frame_generation", "off"),
            ("frame_generator", "fsr"),
            ("reflex", "off"),
            ("antilag2", "on"),
            ("motion_blur", "off"),
        ]
    } else {
        &[
            ("upscaler", "fsr"),
            ("upscaler_mode", "quality"),
            ("upscaler_sharpening", "0.2"),
            ("ray_reconstruction", "off"),
            ("frame_generation", "2x"),
            ("frame_generator", "fsr"),
            ("reflex", "off"),
            ("antilag2", "on"),
            ("motion_blur", "off"),
        ]
    };
    for &(k, v) in entries {
        upsert_ini_key(&mut lines, Some("picture"), k, v);
    }
    let mut out = lines.join("\n");
    out.push('\n');
    atomic_write_text(path, &out).map_err(|e| format!("write settings.ini failed: {e}"))?;
    Ok(if disable_f10_fg {
        "Applied AMD NR-Safe F10 profile (FSR Quality, Sharpening OFF, F10 FG OFF for AMDNR 0.3.5.8 / AMDLSS5 / NeuralHub) — Restart Larp!".into()
    } else {
        "Applied FSR 4.1.2 Quality + 2x FSR FG profile to F10 settings.ini — Restart Larp!".into()
    })
}

pub fn apply_amd_f10_profile(disable_f10_fg: bool) -> Result<String, String> {
    let set_path = resolve_larp_settings_ini_path();
    apply_amd_f10_profile_at(&set_path, disable_f10_fg)
}

/// Status of an optional OptiScaler v10+, PreSR-Multipass v0.8.93+, or `AMDNR 0.3.5.8.30`
/// installation inside `Larp\bin\` (or `Vodka\`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OptiScalerStatus {
    pub ini_present: bool,
    pub dll_present: bool,
    pub xefg_present: bool,
    pub fsr4_loader_present: bool,
    pub is_amdnr: bool,
    /// OptiScaler DLL contains `"DLSS-NR live settings"` (OptiScaler-NR v0.8.93+ live INI reload).
    pub is_dlssnr_live: bool,
    /// OptiScaler DLL or `OptiScaler.ini` carries `[DlssNr]` PreSR-Multipass keys.
    pub is_dlssnr_presr: bool,
    pub ini_path: PathBuf,
}

impl OptiScalerStatus {
    pub fn is_installed(&self) -> bool {
        self.ini_present || self.dll_present || self.is_amdnr || self.is_dlssnr_live
    }

    pub fn short_badge(&self) -> &'static str {
        if self.is_amdnr {
            "AMDNR 0.3.5.8 Detected"
        } else if self.is_dlssnr_live {
            "OptiScaler PreSR v0.8.93 (Live)"
        } else if self.is_dlssnr_presr {
            "OptiScaler PreSR-NR Detected"
        } else if self.dll_present && self.ini_present {
            "OptiScaler v10 Detected"
        } else if self.ini_present {
            "OptiScaler.ini Found"
        } else {
            "Not Installed"
        }
    }
}

fn bytes_contain_ascii(haystack: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty()
        && haystack.len() >= needle.len()
        && haystack.windows(needle.len()).any(|w| w == needle)
}

/// Scans OptiScaler candidate DLLs inside `exe_dir` (`Larp\bin\` or `Vodka\`) for:
/// - `b"DLSS-NR live settings"` (`OptiScaler-DLSSNR-PreSR-Multipass v0.8.93+`)
/// - `b"RunBeforeSR"` / `b"TransferStrength"` / `b"[DlssNr]"` (PreSR-Multipass builds)
fn scan_optiscaler_nr_dll_markers(exe_dir: &Path) -> (bool, bool, bool) {
    let sub = exe_dir.join("OptiScaler");
    let mut found_dll = false;
    let mut found_live = false;
    let mut found_presr = false;
    for dir in [exe_dir, sub.as_path()] {
        for name in [
            "OptiScaler.dll",
            "dxgi.dll",
            "dxgi_chain.dll",
            "version.dll",
            "winmm.dll",
            "d3d12.dll",
            "dbghelp.dll",
            "wininet.dll",
            "winhttp.dll",
        ] {
            let p = dir.join(name);
            let Ok(meta) = std::fs::metadata(&p) else {
                continue;
            };
            if !meta.is_file() || meta.len() == 0 || meta.len() > 64 * 1024 * 1024 {
                continue;
            }
            let Ok(bytes) = std::fs::read(&p) else {
                continue;
            };
            if bytes_contain_ascii(&bytes, b"M0ModMenu") || bytes_contain_ascii(&bytes, b"m0_mod_menu") {
                continue;
            }
            if !bytes_contain_ascii(&bytes, b"OptiScaler") {
                continue;
            }
            found_dll = true;
            if bytes_contain_ascii(&bytes, b"DLSS-NR live settings") {
                found_live = true;
                found_presr = true;
            } else if bytes_contain_ascii(&bytes, b"RunBeforeSR")
                || bytes_contain_ascii(&bytes, b"TransferStrength")
            {
                found_presr = true;
            }
            if found_live {
                return (true, true, true);
            }
        }
    }
    (found_dll, found_live, found_presr)
}

/// Inspects an executable folder (`Larp\bin\` or `Vodka\`) for OptiScaler v10+ and
/// `OptiScaler-DLSSNR-PreSR-Multipass v0.8.93+`.
pub fn detect_optiscaler_v10_in_exe_dir(exe_dir: &Path, larp_root: &Path) -> OptiScalerStatus {
    let ini_path = exe_dir.join("OptiScaler.ini");
    let sub = exe_dir.join("OptiScaler");
    let amdnr_st = crate::amd_support::inspect_amdnr_install(larp_root);
    let (marker_dll, is_dlssnr_live, dll_presr) = scan_optiscaler_live_markers_cached_or_scan(exe_dir);
    let dll_present = marker_dll
        || exe_dir.join("OptiScaler.dll").is_file()
        || exe_dir.join("dxgi_chain.dll").is_file()
        || exe_dir.join("version.dll").is_file()
        || exe_dir.join("winmm.dll").is_file()
        || sub.is_dir()
        || amdnr_st.installed;
    let xefg_present = amdnr_st.has_xefg
        || exe_dir.join("libxell.dll").is_file()
        || sub.join("libxefg.dll").is_file()
        || sub.join("libxess_fg.dll").is_file()
        || exe_dir.join("libxess_fg.dll").is_file();
    let fsr4_loader_present = exe_dir.join("amd_fidelityfx_loader_dx12.dll").is_file()
        || sub.join("amd_fidelityfx_loader_dx12.dll").is_file()
        || exe_dir
            .join("fsr")
            .join("amd_fidelityfx_loader_dx12.dll")
            .is_file();
    let ini_presr = ini_path.is_file()
        && std::fs::read_to_string(&ini_path)
            .map(|s| {
                let low = s.to_ascii_lowercase();
                low.contains("[dlssnr]")
                    || low.contains("runbeforesr")
                    || low.contains("transferstrength")
            })
            .unwrap_or(false);
    OptiScalerStatus {
        ini_present: ini_path.is_file(),
        dll_present,
        xefg_present,
        fsr4_loader_present,
        is_amdnr: amdnr_st.installed,
        is_dlssnr_live,
        is_dlssnr_presr: dll_presr || ini_presr,
        ini_path,
    }
}

fn scan_optiscaler_live_markers_cached_or_scan(exe_dir: &Path) -> (bool, bool, bool) {
    scan_optiscaler_nr_dll_markers(exe_dir)
}

/// Detects OptiScaler v10 (`OptiScaler.ini`, `OptiScaler.dll` / `dxgi_chain.dll`, `OptiScaler\` DLLs),
/// `OptiScaler-DLSSNR-PreSR-Multipass v0.8.93+`, and `AMDNR 0.3.5.8.30` in `Larp\bin\` (or `Vodka\`).
pub fn detect_optiscaler_v10(larp_root: &Path) -> OptiScalerStatus {
    let bin = larp_root.join("bin");
    let exe_dir = if !bin.is_dir()
        && (larp_root.join("vodka-continued.exe").is_file()
            || larp_root.join("vodka.exe").is_file()
            || larp_root.join("OptiScaler.ini").is_file())
    {
        larp_root.to_path_buf()
    } else {
        bin
    };
    detect_optiscaler_v10_in_exe_dir(&exe_dir, larp_root)
}

/// Returns the live `OptiScaler.ini` path inside `dir` when an OptiScaler DLL with the
/// `"DLSS-NR live settings"` v0.8.93+ marker is present alongside it.
pub fn detect_dlssnr_live_settings_in_dir(dir: &Path) -> Option<PathBuf> {
    let (_, is_live, _) = scan_optiscaler_nr_dll_markers(dir);
    if is_live {
        Some(dir.join("OptiScaler.ini"))
    } else {
        None
    }
}

static LIVE_OPTISCALER_INI_CACHE: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();

/// Cached runtime check for `OptiScaler-NR v0.8.93+` (`"DLSS-NR live settings"`) inside the
/// active game directory (`Larp\bin\` or `Vodka\`). Runs disk scan once per process so the
/// supervisor loop incurs zero per-frame filesystem or binary scanning overhead.
pub fn active_optiscaler_live_nr_ini() -> Option<PathBuf> {
    if !is_larp_process() {
        return None;
    }
    LIVE_OPTISCALER_INI_CACHE
        .get_or_init(|| {
            let root = resolve_larp_root();
            for cand in [root.join("bin"), root.clone()] {
                if let Some(ini) = detect_dlssnr_live_settings_in_dir(&cand) {
                    return Some(ini);
                }
            }
            if let Ok(exe) = std::env::current_exe()
                && let Some(exe_dir) = exe.parent()
                && let Some(ini) = detect_dlssnr_live_settings_in_dir(exe_dir)
            {
                return Some(ini);
            }
            None
        })
        .clone()
}

/// Live-syncs `[DlssNr]` keys inside `OptiScaler.ini` (`OptiScaler-NR v0.8.93+` polls mtime every
/// 200 ms and hot-reloads without restarting). Preserves any unrelated `[DlssNr]` / other sections.
#[allow(clippy::too_many_arguments)]
pub fn sync_optiscaler_live_nr_ini_at(
    path: &Path,
    enabled: bool,
    style: u32,
    intensity_pct: u32,
    local_tone_pct: u32,
    local_structure_pct: u32,
    skin_structure_pct: i32,
    nr_passes: u32,
    work_scale_pct: u32,
    transfer_strength_pct: u32,
    colour_strength_pct: u32,
    skin_protection: bool,
    presr_spatial_comp: bool,
    nr_preset: crate::config::Dlss5NrPreset,
    include_boot_keys: bool,
) -> Result<bool, String> {
    let existing = match std::fs::read_to_string(path) {
        Ok(s) => s,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(format!("read OptiScaler.ini failed: {e}")),
    };
    let mut lines: Vec<String> = existing.lines().map(str::to_owned).collect();

    if include_boot_keys {
        upsert_ini_key_styled(&mut lines, Some("DlssNr"), "RunBeforeSR", "true", true);
        upsert_ini_key_styled(&mut lines, Some("DlssNr"), "MatchGuides", "true", true);
        upsert_ini_key_styled(
            &mut lines,
            Some("DlssNr"),
            "RenderMotionScale",
            "true",
            true,
        );
    }
    upsert_ini_key_styled(
        &mut lines,
        Some("DlssNr"),
        "SpatialCompression",
        if presr_spatial_comp { "true" } else { "false" },
        true,
    );
    let preset_val = match nr_preset {
        crate::config::Dlss5NrPreset::Auto => "auto",
        crate::config::Dlss5NrPreset::OriginalA => "A",
        crate::config::Dlss5NrPreset::OptimizedB => "B",
    };
    upsert_ini_key_styled(&mut lines, Some("DlssNr"), "ModelPreset", preset_val, true);
    upsert_ini_key_styled(&mut lines, Some("DlssNr"), "Pass2Preset", preset_val, true);
    upsert_ini_key_styled(&mut lines, Some("DlssNr"), "Pass3Preset", preset_val, true);

    upsert_ini_key_styled(
        &mut lines,
        Some("DlssNr"),
        "Enabled",
        if enabled { "true" } else { "false" },
        true,
    );
    upsert_ini_key_styled(
        &mut lines,
        Some("DlssNr"),
        "Style",
        &style.min(2).to_string(),
        true,
    );
    upsert_ini_key_styled(
        &mut lines,
        Some("DlssNr"),
        "Intensity",
        &format!("{:.2}", (intensity_pct.min(100) as f32) / 100.0),
        true,
    );
    upsert_ini_key_styled(
        &mut lines,
        Some("DlssNr"),
        "LocalStructure",
        &format!("{:.2}", (local_structure_pct.min(200) as f32) / 100.0),
        true,
    );
    upsert_ini_key_styled(
        &mut lines,
        Some("DlssNr"),
        "LocalTone",
        &format!("{:.2}", (local_tone_pct.min(200) as f32) / 100.0),
        true,
    );
    let skin_str = if skin_structure_pct < 0 {
        "-1.00".to_owned()
    } else {
        format!("{:.2}", (skin_structure_pct.clamp(-100, 250) as f32) / 100.0)
    };
    upsert_ini_key_styled(&mut lines, Some("DlssNr"), "SkinStructure", &skin_str, true);
    upsert_ini_key_styled(&mut lines, Some("DlssNr"), "AutoMask", "true", true);
    upsert_ini_key_styled(&mut lines, Some("DlssNr"), "UnlockPasses", "true", true);
    upsert_ini_key_styled(
        &mut lines,
        Some("DlssNr"),
        "Passes",
        &nr_passes.clamp(1, 3).to_string(),
        true,
    );
    upsert_ini_key_styled(
        &mut lines,
        Some("DlssNr"),
        "WorkingScale",
        &format!("{:.2}", (work_scale_pct.clamp(50, 100) as f32) / 100.0),
        true,
    );
    upsert_ini_key_styled(
        &mut lines,
        Some("DlssNr"),
        "TransferStrength",
        &format!(
            "{:.2}",
            (transfer_strength_pct.clamp(50, 150) as f32) / 100.0
        ),
        true,
    );
    upsert_ini_key_styled(
        &mut lines,
        Some("DlssNr"),
        "ColourStrength",
        &format!("{:.2}", (colour_strength_pct.clamp(0, 150) as f32) / 100.0),
        true,
    );
    upsert_ini_key_styled(
        &mut lines,
        Some("DlssNr"),
        "SkinProtection",
        if skin_protection { "true" } else { "false" },
        true,
    );

    let mut out = lines.join("\r\n");
    out.push_str("\r\n");
    let normalized_existing = existing.replace("\r\n", "\n");
    let normalized_new = out.replace("\r\n", "\n");
    if normalized_existing == normalized_new {
        return Ok(false);
    }
    atomic_write_text(path, &out).map_err(|e| format!("write OptiScaler.ini failed: {e}"))?;
    Ok(true)
}

/// Tunes an `OptiScaler.ini` (v10.0.0-pre1+ or `AMDNR 0.3.5.8.30`) specifically for Larp v1.3.1:
/// - **AMDNR 0.3.5.8.30 on AMD Radeon:** disables double post-sharpening (`OverrideSharpness=false`,
///   `[CAS] Enabled=false`) so Mochi 0.1.1 / lmxxf 0.4.6.2 / NeuralHub never halo characters or
///   foliage, enforces `[Spoofing] Dxgi=auto`, preserves all existing AMDNR NR keys, routes
///   `FGOutput=xefg` (up to 6x XeFG MFG) on RDNA 3/4 when XeFG DLLs are present or `fsrfg` on RDNA 2,
///   applies FSRFG Frame Pacing Set B, and keeps `[Hotfix] DisableOverlays=false`.
/// - **Standard OptiScaler v10 (NVIDIA RTX 20/30/40/50, Intel, non-NR AMD):** enables FP16
///   `OptiSharpenModel=2` + Right-Stick `MotionSharpness`, FSRFG Pacing Set B, `RenderPresetOverride=auto`,
///   16x AF + `-0.5` mip bias, XeFG/FSRFG routing on RTX 20/30 (leaving RTX 40/50 native Streamline
///   DLSS-G/MFG untouched), and `[Hotfix] DisableOverlays=false`.
pub fn optimize_optiscaler_v10_ini_at(
    path: &Path,
    cfg: &BoostConfig,
    hw: &HardwareProfile,
) -> Result<String, String> {
    if cfg.is_stock_clean() {
        // Strict 0-M0-Graphics-Intervention: leave OptiScaler.ini completely untouched!
        return Ok("Stock Clean (0 M0 Gfx): OptiScaler.ini left untouched".into());
    }
    let existing = match std::fs::read_to_string(path) {
        Ok(s) => s,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(format!("read OptiScaler.ini failed: {e}")),
    };
    if path.is_file() {
        let bak = path.with_extension("ini.pre-m0.bak");
        if !bak.exists() {
            let _ = std::fs::copy(path, &bak);
        }
    }
    let mut lines: Vec<String> = existing.lines().map(str::to_owned).collect();
    let motion_sharp = format!(
        "{:.2}",
        ((cfg.rs_motion_sharpness_pct.clamp(15, 100) as f32) / 100.0 * 0.85).clamp(0.15, 0.85)
    );
    let mip_bias = if hw.is_amd && hw.vram_mb > 0 && hw.vram_mb < 14_500 {
        "auto"
    } else {
        "-0.5"
    };

    let larp_root = path.parent().and_then(|b| b.parent());
    let opti_status = path
        .parent()
        .map(|exe_dir| {
            detect_optiscaler_v10_in_exe_dir(exe_dir, larp_root.unwrap_or(exe_dir))
        })
        .unwrap_or_default();
    let has_xefg = opti_status.xefg_present;
    let is_amdnr = opti_status.is_amdnr || crate::amd_support::optiscaler_ini_has_amdnr_markers(path);
    let is_amdnr_on_amd = hw.is_amd && is_amdnr;
    let is_presr_on_nv = hw.is_nvidia && !is_amdnr && (opti_status.is_dlssnr_live || opti_status.is_dlssnr_presr);

    if is_amdnr_on_amd || (is_presr_on_nv && cfg.dlss5_enabled && cfg.dlss5_pause_clarity) {
        // NR-Safe rule: disable double post-sharpening when Mochi / NeuralHub / OptiScaler-NR
        // is actively driving neural relighting so edges/faces stay clean with zero halos.
        upsert_ini_key_styled(&mut lines, Some("Sharpness"), "OverrideSharpness", "false", true);
        upsert_ini_key_styled(&mut lines, Some("CAS"), "Enabled", "false", true);
        upsert_ini_key_styled(&mut lines, Some("CAS"), "MotionSharpnessEnabled", "false", true);
        if is_amdnr_on_amd {
            upsert_ini_key_styled(&mut lines, Some("Spoofing"), "Dxgi", "auto", true);
        }
    } else {
        // Sharpness + OptiScaler v10 Motion-Adaptive OptiSharpen (eliminates RS pan blur!)
        upsert_ini_key_styled(&mut lines, Some("Sharpness"), "OverrideSharpness", "true", true);
        upsert_ini_key_styled(&mut lines, Some("Sharpness"), "Sharpness", "0.4", true);
        upsert_ini_key_styled(&mut lines, Some("Sharpness"), "Shader", "opti", true);

        upsert_ini_key_styled(&mut lines, Some("CAS"), "Enabled", "true", true);
        upsert_ini_key_styled(
            &mut lines,
            Some("CAS"),
            "MotionSharpnessEnabled",
            if cfg.rs_anti_blur { "true" } else { "false" },
            true,
        );
        upsert_ini_key_styled(&mut lines, Some("CAS"), "MotionSharpness", &motion_sharp, true);
        upsert_ini_key_styled(&mut lines, Some("CAS"), "MotionSharpnessDebug", "false", true);
        upsert_ini_key_styled(&mut lines, Some("CAS"), "MotionThreshold", "1.0", true);
        upsert_ini_key_styled(&mut lines, Some("CAS"), "MotionScaleLimit", "10.0", true);
        upsert_ini_key_styled(&mut lines, Some("CAS"), "Contrast", "0.0", true);
        // Model 2 = Natural D10 FP16 packed (fastest DX12 shader in OptiScaler v10!)
        upsert_ini_key_styled(&mut lines, Some("CAS"), "OptiSharpenModel", "2", true);
    }

    // FSR Frame Generation — Tuning Set B (recovers lost FPS & stabilizes frame pacing)
    upsert_ini_key_styled(&mut lines, Some("FSRFG"), "FramePacingTuning", "true", true);
    upsert_ini_key_styled(&mut lines, Some("FSRFG"), "FPTSafetyMarginInMs", "0.01", true);
    upsert_ini_key_styled(&mut lines, Some("FSRFG"), "FPTVarianceFactor", "0.3", true);
    upsert_ini_key_styled(&mut lines, Some("FSRFG"), "FPTHybridSpin", "false", true);
    upsert_ini_key_styled(
        &mut lines,
        Some("FSRFG"),
        "FPTAllowWaitForSingleObjectOnFence",
        "false",
        true,
    );

    // DLSS — Leave RenderPresetOverride=auto per Larp FRAME-GENERATION.md to avoid shimmer!
    upsert_ini_key_styled(&mut lines, Some("DLSS"), "Enabled", "true", true);
    upsert_ini_key_styled(&mut lines, Some("DLSS"), "RenderPresetOverride", "auto", true);

    // Texture clarity goodies (16x AF + crisp -0.5 mip bias)
    upsert_ini_key_styled(&mut lines, Some("Anisotropy"), "AnisotropyOverride", "16", true);
    upsert_ini_key_styled(&mut lines, Some("Mipmap"), "MipmapBiasOverride", mip_bias, true);

    // GPU-aware FrameGen routing
    let amd_fg_output = if has_xefg
        && matches!(
            hw.gpu_arch,
            crate::config::GpuArch::AmdRdna3 | crate::config::GpuArch::AmdRdna4
        ) {
        "xefg"
    } else {
        "fsrfg"
    };
    if hw.is_nvidia && !hw.supports_dlss_fg() {
        // RTX 20 / 30: route Streamline DLSS-G calls to XeFG (2x-6x MFG if present) or FSRFG
        upsert_ini_key_styled(&mut lines, Some("FrameGen"), "FGInput", "dlssg", true);
        upsert_ini_key_styled(
            &mut lines,
            Some("FrameGen"),
            "FGOutput",
            if has_xefg { "xefg" } else { "fsrfg" },
            true,
        );
    } else if hw.is_amd {
        // RDNA 3/4 with XeFG DLLs unlocks XeFG up to 6x MFG; RDNA 2 stays safely on FSRFG!
        upsert_ini_key_styled(&mut lines, Some("FrameGen"), "FGOutput", amd_fg_output, true);
    } else if hw.is_intel {
        upsert_ini_key_styled(
            &mut lines,
            Some("FrameGen"),
            "FGOutput",
            if has_xefg { "xefg" } else { "fsrfg" },
            true,
        );
    } else {
        // RTX 40 / 50: let Larp's native Streamline DLSS-G / MFG run untouched
        upsert_ini_key_styled(&mut lines, Some("FrameGen"), "FGType", "auto", true);
    }

    // Never hide M0 Mod Menu overlay
    upsert_ini_key_styled(&mut lines, Some("Hotfix"), "DisableOverlays", "false", true);

    let mut out = lines.join("\r\n");
    out.push_str("\r\n");
    atomic_write_text(path, &out).map_err(|e| format!("write OptiScaler.ini failed: {e}"))?;
    if is_presr_on_nv {
        let _ = sync_optiscaler_live_nr_ini_at(
            path,
            cfg.dlss5_enabled,
            cfg.dlss5_style as u32,
            cfg.dlss5_intensity_pct,
            cfg.dlss5_local_tone_pct,
            cfg.dlss5_local_structure_pct,
            cfg.dlss5_skin_structure_pct,
            cfg.dlss5_nr_passes,
            cfg.dlss5_work_scale_pct,
            cfg.dlss5_transfer_strength_pct,
            cfg.dlss5_colour_strength_pct,
            cfg.dlss5_skin_protection,
            cfg.dlss5_presr_spatial_comp,
            cfg.dlss5_nr_preset,
            true,
        );
    }
    if is_amdnr_on_amd {
        let fg_label = if amd_fg_output == "xefg" {
            "XeFG 6x MFG"
        } else {
            "FSRFG Set B"
        };
        Ok(format!(
            "Tuned AMDNR 0.3.5.8 ({} — NR-Safe Sharpening OFF + {} + Dxgi=auto + 16x AF)",
            path.file_name().unwrap_or_default().to_string_lossy(),
            fg_label
        ))
    } else {
        Ok(format!(
            "Tuned OptiScaler v10 ({} — OptiSharpen FP16 + RS MotionSharp {} + FSRFG Set B + 16x AF)",
            path.file_name().unwrap_or_default().to_string_lossy(),
            motion_sharp
        ))
    }
}

pub fn optimize_optiscaler_v10_in_larp(
    cfg: &BoostConfig,
    hw: &HardwareProfile,
) -> Result<String, String> {
    let root = resolve_larp_root();
    let bin_ini = root.join("bin").join("OptiScaler.ini");
    let ini = if bin_ini.is_file() {
        bin_ini
    } else {
        let root_ini = root.join("OptiScaler.ini");
        if root_ini.is_file() || is_vodka_process() {
            root_ini
        } else {
            bin_ini
        }
    };
    optimize_optiscaler_v10_ini_at(&ini, cfg, hw)
}

pub fn sync_to_larp_files(
    cfg: &BoostConfig,
    hw: &HardwareProfile,
) -> Result<String, String> {
    let root = resolve_larp_root();
    if is_bogdy_process() {
        // VIctory Bogdy does NOT use options.ini — sync Bogdy F10 settings.ini & optional OptiScaler.ini only!
        let mut synced: Vec<&'static str> = Vec::new();
        let set_path = resolve_larp_settings_ini_path();
        if cfg.f10_picture_target != F10PictureTarget::KeepUserCurrent || set_path.is_file() {
            sync_bogdy_settings_ini_at(&set_path, cfg, hw)?;
            synced.push("Bogdy settings.ini");
        }
        let opti_ini = [root.join("OptiScaler.ini"), root.join("bin").join("OptiScaler.ini")]
            .into_iter()
            .find(|p| p.is_file());
        if let Some(ini) = opti_ini
            && optimize_optiscaler_v10_ini_at(&ini, cfg, hw).is_ok()
        {
            synced.push("OptiScaler.ini");
        }
        if synced.is_empty() {
            synced.push("M0Config.ini (VIctory Bogdy)");
        }
        return Ok(synced.join(" + "));
    }
    if is_vodka_process() {
        // VODKA does NOT use options.ini — sync VODKA F10 settings.ini, launcher-config.json & OptiScaler.ini only!
        let mut synced: Vec<&'static str> = Vec::new();
        let set_path = resolve_larp_settings_ini_path();
        if cfg.f10_picture_target != F10PictureTarget::KeepUserCurrent || set_path.is_file() {
            sync_vodka_settings_ini_at(&set_path, cfg, hw)?;
            synced.push("VODKA settings.ini");
        }
        if let Some(lcfg) = find_vodka_launcher_config_for_root(&root)
            && patch_vodka_launcher_config_at(&lcfg, cfg, hw).is_ok()
        {
            synced.push("launcher-config.json");
        }
        let opti_ini = [root.join("OptiScaler.ini"), root.join("bin").join("OptiScaler.ini")]
            .into_iter()
            .find(|p| p.is_file());
        if let Some(ini) = opti_ini
            && optimize_optiscaler_v10_ini_at(&ini, cfg, hw).is_ok()
        {
            synced.push("OptiScaler.ini");
        }
        if synced.is_empty() {
            synced.push("M0Config.ini (VODKA)");
        }
        return Ok(synced.join(" + "));
    }

    let opt_path = resolve_options_ini_path();
    sync_options_ini_at(&opt_path, cfg, hw)?;
    let mut synced = vec!["options.ini"];
    if cfg.f10_picture_target != F10PictureTarget::KeepUserCurrent {
        let set_path = resolve_larp_settings_ini_path();
        sync_f10_settings_ini_at(&set_path, cfg, hw)?;
        synced.push("F10 settings.ini");
    }
    let opti_ini = root.join("bin").join("OptiScaler.ini");
    if opti_ini.is_file() && optimize_optiscaler_v10_ini_at(&opti_ini, cfg, hw).is_ok() {
        synced.push("OptiScaler.ini");
    }
    Ok(synced.join(" + "))
}

pub fn sync_and_restart_larp(cfg: &BoostConfig, hw: &HardwareProfile) -> Result<(), String> {
    if !is_larp_process() {
        return Err("Restart is only active inside larp.exe / vodka.exe".into());
    }
    sync_to_larp_files(cfg, hw)?;
    let _ = cfg.save(&crate::config::resolve_stuff_dir());

    let root = resolve_larp_root();
    let target_console = cfg
        .f10_picture_target
        .target_console()
        .unwrap_or_else(current_console_tier);

    // VODKA / VIctory Bogdy relaunch path: re-invoke active exe with its live CLI args (updating
    // --console if target changed) and preserve launcher-managed env vars.
    let bogdy_proc = is_bogdy_process();
    if is_vodka_process() || bogdy_proc {
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            use std::process::Stdio;
            const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;
            const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;

            let cur_exe = std::env::current_exe()
                .map_err(|e| format!("Failed resolving host exe path: {e}"))?;
            let raw_args: Vec<String> = std::env::args().skip(1).collect();
            let mut updated_args: Vec<String> = Vec::with_capacity(raw_args.len());
            let mut i = 0;
            while i < raw_args.len() {
                if raw_args[i].eq_ignore_ascii_case("--console") && i + 1 < raw_args.len() {
                    updated_args.push("--console".into());
                    updated_args.push(target_console.into());
                    i += 2;
                } else if raw_args[i].to_ascii_lowercase().starts_with("--console=") {
                    updated_args.push(format!("--console={target_console}"));
                    i += 1;
                } else {
                    updated_args.push(raw_args[i].clone());
                    i += 1;
                }
            }
            let launcher_exe = if bogdy_proc {
                [
                    root.join("VIctory-Bogdy-Launcher.exe"),
                    root.parent()
                        .map(|p| p.join("VIctory-Bogdy-Launcher.exe"))
                        .unwrap_or_default(),
                ]
                .into_iter()
                .find(|p| p.is_file())
            } else {
                [
                    root.join("vodka-continued-launcher.exe"),
                    cur_exe
                        .parent()
                        .unwrap_or(&root)
                        .join("vodka-continued-launcher.exe"),
                    root.join("vodka-launcher.exe"),
                    cur_exe
                        .parent()
                        .unwrap_or(&root)
                        .join("vodka-launcher.exe"),
                ]
                .into_iter()
                .find(|p| p.is_file())
            };

            let (relaunch_exe, relaunch_args) = if !updated_args.is_empty() {
                (cur_exe, updated_args)
            } else if let Some(l) = launcher_exe {
                (l, Vec::new())
            } else {
                return Err(format!(
                    "Relaunch failed: neither active CLI args nor launcher exe found in {}",
                    root.display()
                ));
            };

            const VODKA_RELAUNCH_PS: &str = concat!(
                "$oldPid = [int]$env:M0_OLD_PID; ",
                "Wait-Process -Id $oldPid -Timeout 10 -ErrorAction SilentlyContinue; ",
                "Start-Sleep -Milliseconds 500; ",
                "Set-Location -LiteralPath $env:M0_ROOT; ",
                "$argsList = @(); ",
                "if ($env:M0_VODKA_ARGS) { $argsList = $env:M0_VODKA_ARGS -split \"`n\" | Where-Object { $_ -ne '' } }; ",
                "if ($argsList.Count -gt 0) { ",
                "  Start-Process -FilePath $env:M0_VODKA_EXE -ArgumentList $argsList -WorkingDirectory $env:M0_ROOT ",
                "} else { ",
                "  Start-Process -FilePath $env:M0_VODKA_EXE -WorkingDirectory $env:M0_ROOT ",
                "}"
            );

            let mut cmd = std::process::Command::new("powershell.exe");
            cmd.args([
                "-NoProfile",
                "-ExecutionPolicy",
                "Bypass",
                "-Command",
                VODKA_RELAUNCH_PS,
            ])
            .current_dir(&root)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NEW_CONSOLE | CREATE_NEW_PROCESS_GROUP)
            .env("M0_OLD_PID", std::process::id().to_string())
            .env("M0_ROOT", &root)
            .env("M0_VODKA_EXE", &relaunch_exe)
            .env("M0_VODKA_ARGS", relaunch_args.join("\n"));

            // Scrub only M0 unmanaged LARP_* / BOGDY_* overrides so fresh M0Config.ini applies cleanly,
            // while preserving launcher path variables (`*_GAME_DIR`, `*_DATA_DIR`, `*_CACHE_DIR`, etc.).
            for (k, _) in std::env::vars_os() {
                let up = k.to_string_lossy().to_ascii_uppercase();
                if bogdy_proc {
                    if (up.starts_with("BOGDY_") && !is_bogdy_launcher_managed_key(&up))
                        || up.starts_with("LARP_")
                        || up == "DARNER_HDR"
                    {
                        cmd.env_remove(&k);
                    }
                } else if (up.starts_with("LARP_") && !is_vodka_launcher_managed_key(&up))
                    || up == "DARNER_HDR"
                {
                    cmd.env_remove(&k);
                }
            }

            crate::hdr_ctl::mark_restarting_keep_hdr();
            cmd.spawn()
                .map_err(|e| format!("Failed to spawn relauncher: {e}"))?;

            std::thread::spawn(|| {
                std::thread::sleep(Duration::from_millis(150));
                unsafe {
                    windows_sys::Win32::System::Threading::TerminateProcess(
                        windows_sys::Win32::System::Threading::GetCurrentProcess(),
                        0,
                    );
                }
            });
        }
        return Ok(());
    }
    let launcher_candidates: &[&str] = if target_console == "series-s" {
        &["series-s.cmd", "series-s.bat", "Series S.cmd", "Series S.bat"]
    } else {
        &["series-x.cmd", "series-x.bat", "Series X.cmd", "Series X.bat"]
    };
    let launcher = launcher_candidates
        .iter()
        .map(|name| root.join(name))
        .find(|p| p.is_file());
    let ps1_fallback = root.join("bin").join("launch.ps1");
    if launcher.is_none() && !ps1_fallback.is_file() {
        return Err(format!(
            "Launcher not found in {} (expected series-x.cmd / series-s.cmd or bin\\launch.ps1)",
            root.display()
        ));
    }

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        use std::process::Stdio;
        const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;

        const RELAUNCH_PS: &str = concat!(
            "$oldPid = [int]$env:M0_OLD_PID; ",
            "Wait-Process -Id $oldPid -Timeout 10 -ErrorAction SilentlyContinue; ",
            "Start-Sleep -Milliseconds 500; ",
            "Set-Location -LiteralPath $env:M0_ROOT; ",
            "if ($env:M0_LAUNCHER) { ",
            "  $cmdExe = Join-Path $env:SystemRoot 'System32\\cmd.exe'; ",
            "  Start-Process -FilePath $cmdExe -ArgumentList @('/D', '/C', \"`\"`\"$($env:M0_LAUNCHER)`\"`\"\") -WorkingDirectory $env:M0_ROOT ",
            "} else { ",
            "  $psExe = Join-Path $env:SystemRoot 'System32\\WindowsPowerShell\\v1.0\\powershell.exe'; ",
            "  $a = @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', $env:M0_LAUNCH_PS1); ",
            "  if ($env:M0_SERIES_S -eq '1') { $a += '-SeriesS' }; ",
            "  Start-Process -FilePath $psExe -ArgumentList $a -WorkingDirectory $env:M0_ROOT ",
            "}"
        );

        let mut cmd = std::process::Command::new("powershell.exe");
        cmd.args([
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            RELAUNCH_PS,
        ])
        .current_dir(&root)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NEW_CONSOLE | CREATE_NEW_PROCESS_GROUP);

        // Scrub stale session LARP_* / DARNER_HDR vars so launch.ps1 loads fresh options.ini cleanly!
        for (k, _) in std::env::vars_os() {
            let up = k.to_string_lossy().to_ascii_uppercase();
            if up.starts_with("LARP_") || up == "DARNER_HDR" {
                cmd.env_remove(&k);
            }
        }
        cmd.env("M0_OLD_PID", std::process::id().to_string())
            .env("M0_ROOT", &root)
            .env("M0_SERIES_S", if target_console == "series-s" { "1" } else { "0" });
        if let Some(ref batch) = launcher {
            cmd.env("M0_LAUNCHER", batch);
            cmd.env_remove("M0_LAUNCH_PS1");
        } else {
            cmd.env_remove("M0_LAUNCHER");
            cmd.env("M0_LAUNCH_PS1", &ps1_fallback);
        }

        crate::hdr_ctl::mark_restarting_keep_hdr();

        cmd.spawn()
            .map_err(|e| format!("Failed to spawn Larp relauncher: {e}"))?;

        std::thread::spawn(|| {
            std::thread::sleep(Duration::from_millis(150));
            unsafe {
                windows_sys::Win32::System::Threading::TerminateProcess(
                    windows_sys::Win32::System::Threading::GetCurrentProcess(),
                    0,
                );
            }
        });
    }
    Ok(())
}

fn set_env_var(key: &str, val: &str) {
    unsafe {
        std::env::set_var(key, val);
    }
}

fn remove_env_var(key: &str) {
    unsafe {
        std::env::remove_var(key);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::SmartPreset;

    #[test]
    fn parse_larp_frame_generation_values() {
        assert_eq!(parse_larp_fg_value("off"), None);
        assert_eq!(parse_larp_fg_value("0"), None);
        assert_eq!(parse_larp_fg_value("default"), None);
        assert_eq!(parse_larp_fg_value("2x"), Some(2));
        assert_eq!(parse_larp_fg_value("3x"), Some(3));
        assert_eq!(parse_larp_fg_value("4x"), Some(4));
        assert_eq!(parse_larp_fg_value("5x"), Some(5));
        assert_eq!(parse_larp_fg_value("6x"), Some(6));
        assert_eq!(parse_larp_fg_value("2"), Some(2));
        assert_eq!(parse_larp_fg_value("3"), Some(3));
        assert_eq!(parse_larp_fg_value("5"), Some(5));
        assert_eq!(parse_larp_fg_value("6"), Some(6));
    }

    #[test]
    fn phase_a_scrubs_zero_d3d12_debug_trap() {
        set_env_var("LARP_D3D12_DEBUG", "0");
        set_env_var("LARP_D3D12_GBV", "false");
        let mut rep = InjectionReport::default();
        scrub_false_positive_debug_vars(&mut rep);
        assert!(std::env::var_os("LARP_D3D12_DEBUG").is_none());
        assert!(std::env::var_os("LARP_D3D12_GBV").is_none());

        set_env_var("LARP_D3D12_DEBUG", "1");
        let hw = HardwareProfile::default();
        let warns = detect_env_traps(&hw);
        assert!(warns.iter().any(|w| w.contains("LARP_D3D12_DEBUG")));
        remove_env_var("LARP_D3D12_DEBUG");

        // Verify Phase A injects LARP_HDR=1 + DARNER_HDR=1 before CreateDXGIFactory when hdr_enabled=true,
        // and clears both when hdr_enabled=false!
        let mut cfg = BoostConfig::for_hardware(&hw);
        cfg.hdr_enabled = true;
        let mut rep_hdr = InjectionReport::default();
        apply_phase_a_boot_display_vars(&cfg, &mut rep_hdr);
        assert_eq!(std::env::var("LARP_HDR").ok().as_deref(), Some("1"));
        assert_eq!(std::env::var("DARNER_HDR").ok().as_deref(), Some("1"));

        cfg.hdr_enabled = false;
        apply_phase_a_boot_display_vars(&cfg, &mut rep_hdr);
        assert!(std::env::var_os("LARP_HDR").is_none());
        assert!(std::env::var_os("DARNER_HDR").is_none());
    }

    #[test]
    fn sync_options_and_f10_settings_preserve_comments() {
        let dir =
            std::env::temp_dir().join(format!("larp_boost_sync_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let opt_path = dir.join("options.ini");
        std::fs::write(&opt_path, "; user comment\r\nexposure = 0.25\r\n").unwrap();

        let set_path = dir.join("settings.ini");
        std::fs::write(
            &set_path,
            "; F10 settings\n[picture]\nresolution = 1920x1080\n\n[untested]\nwater_quality = high\n",
        )
        .unwrap();

        let mut hw = HardwareProfile {
            display_w: 2560,
            display_h: 1440,
            display_hz: 100,
            ..HardwareProfile::default()
        };
        hw.update_gpu("NVIDIA GeForce RTX 5060 Ti".into(), 16_300);
        let mut cfg = BoostConfig::for_hardware(&hw);
        cfg.apply_preset(SmartPreset::SeriesXBalanced, &hw);
        assert_eq!(cfg.dlss_preset, crate::config::DlssPresetMode::ModelM);
        assert_eq!(cfg.reflex_mode, ReflexMode::Reflex1);
        assert!(!cfg.reflex_sleep);

        sync_options_ini_at(&opt_path, &cfg, &hw).unwrap();
        sync_f10_settings_ini_at(&set_path, &cfg, &hw).unwrap();

        let opt_txt = std::fs::read_to_string(&opt_path).unwrap();
        assert!(opt_txt.contains("; user comment"));
        assert!(opt_txt.contains("exposure = 0.25"));
        let expected_wait = format!("pipeline_wait_ms = {}", hw.recommended_pipeline_wait_ms());
        assert!(opt_txt.contains(&expected_wait));
        assert!(opt_txt.contains("dlss_preset = m"));
        assert!(opt_txt.contains("alias_share = 0"));
        assert!(opt_txt.contains("d3d12_debug = 0"));

        let set_txt = std::fs::read_to_string(&set_path).unwrap();
        assert!(set_txt.contains("; F10 settings"));
        assert!(set_txt.contains("water_quality = high"));
        assert!(set_txt.contains("resolution = 2560x1440"));
        assert!(set_txt.contains("frame_rate = 60"));
        assert!(set_txt.contains("upscaler_sharpening = 0.3"));
        assert!(set_txt.contains("frame_generation = 2x"));
        assert!(set_txt.contains("reflex = boost"));
        assert!(set_txt.contains("taa = default"));
        assert!(set_txt.contains("motion_blur_limit = 4"));
        assert!(set_txt.contains("motion_blur_scale = 0.25"));
        assert!(set_txt.contains("vignette = off"));
        assert!(set_txt.contains("film_grain = off"));
        assert!(set_txt.contains("desired_fps = default"));

        // Verify SeriesX1440Balanced3xFg target
        cfg.f10_picture_target = F10PictureTarget::SeriesX1440Balanced3xFg;
        sync_f10_settings_ini_at(&set_path, &cfg, &hw).unwrap();
        let set_3x = std::fs::read_to_string(&set_path).unwrap();
        assert!(set_3x.contains("upscaler_mode = balanced"));
        assert!(set_3x.contains("frame_generation = 3x"));

        // Verify SeriesX1440MaxRtDlss5 writes ONLY shader-hash-safe City CPU Draw-Call Slashers
        // (preserving Larp v1.1.6's 86 patched RT shaders!) and resets reflection_quality/water_quality!
        cfg.apply_preset(SmartPreset::MaxRtDlss5CitySafe, &hw);
        cfg.reflex_mode = ReflexMode::Reflex1;
        cfg.mouse_camera = crate::config::MouseCameraMode::ForceDirect;
        cfg.flight_mouse = true;
        cfg.fg_hudless = false;
        cfg.fg_pace_made = false;
        cfg.texture_at_cache = true;
        cfg.copy_memo = true;
        sync_options_ini_at(&opt_path, &cfg, &hw).unwrap();
        let opt_v116 = std::fs::read_to_string(&opt_path).unwrap();
        assert!(opt_v116.contains("mouse_camera = direct"));
        assert!(opt_v116.contains("flight_mouse = 1"));
        assert!(opt_v116.contains("fg_hudless = 0"));
        assert!(opt_v116.contains("fg_pace_made = 0"));
        assert!(opt_v116.contains("texture_at_cache = 1"));
        assert!(opt_v116.contains("copy_memo = 1"));

        sync_f10_settings_ini_at(&set_path, &cfg, &hw).unwrap();
        let set_rt = std::fs::read_to_string(&set_path).unwrap();
        assert!(set_rt.contains("frame_generation = 4x"));
        assert!(set_rt.contains("small_cull_threshold = 2"));
        assert!(set_rt.contains("object_detail_distance = 0.75"));
        assert!(set_rt.contains("texture_level_bias = -0.5"));
        assert!(set_rt.contains("texture_upgrades_a_frame = 20"));
        assert!(!set_rt.contains("manual_mip_bias"));
        assert!(!set_rt.contains("lod_scale"));
        assert!(set_rt.contains("reflection_quality = default"));
        assert!(set_rt.contains("water_quality = default"));
        assert!(!set_rt.contains("global_illumination_quality = ultra"));

        // Verify Max RT Series S 2K + Series X 4K + Series S 4K targets!
        let mut hw_4k = hw.clone();
        hw_4k.display_w = 3840;
        hw_4k.display_h = 2160;
        hw_4k.display_hz = 144;
        cfg.apply_preset(SmartPreset::MaxRtSeriesS2k, &hw_4k);
        cfg.reflex_mode = ReflexMode::Reflex1;
        assert_eq!(cfg.f10_picture_target.target_console(), Some("series-s"));
        sync_f10_settings_ini_at(&set_path, &cfg, &hw_4k).unwrap();
        let set_s2k = std::fs::read_to_string(&set_path).unwrap();
        assert!(set_s2k.contains("resolution = 2560x1440"));
        assert!(set_s2k.contains("frame_generation = 3x"));
        assert!(set_s2k.contains("small_cull_threshold = 2"));

        cfg.apply_preset(SmartPreset::MaxRtSeriesX4k, &hw_4k);
        cfg.reflex_mode = ReflexMode::Reflex1;
        assert_eq!(cfg.f10_picture_target.target_console(), Some("series-x"));
        sync_f10_settings_ini_at(&set_path, &cfg, &hw_4k).unwrap();
        let set_x4k = std::fs::read_to_string(&set_path).unwrap();
        assert!(set_x4k.contains("resolution = 3840x2160"));
        assert!(set_x4k.contains("frame_generation = 4x"));
        assert!(set_x4k.contains("small_cull_threshold = 2"));

        cfg.apply_preset(SmartPreset::MaxRtSeriesS4k, &hw_4k);
        cfg.reflex_mode = ReflexMode::Reflex1;
        assert_eq!(cfg.f10_picture_target.target_console(), Some("series-s"));
        sync_f10_settings_ini_at(&set_path, &cfg, &hw_4k).unwrap();
        let set_s4k = std::fs::read_to_string(&set_path).unwrap();
        assert!(set_s4k.contains("resolution = 3840x2160"));
        assert!(set_s4k.contains("frame_generation = 3x"));
        assert!(set_s4k.contains("small_cull_threshold = 2"));

        cfg.f10_picture_target = F10PictureTarget::SeriesX1440Quality2xFg;
        sync_f10_settings_ini_at(&set_path, &cfg, &hw).unwrap();
        let set_reset = std::fs::read_to_string(&set_path).unwrap();
        assert!(set_reset.contains("small_cull_threshold = default"));
        assert!(set_reset.contains("object_detail_distance = default"));
        // RS Anti-Blur stays active on non-AMD -> keeps texture_level_bias = -0.5!
        assert!(set_reset.contains("texture_level_bias = -0.5"));

        // Verify StockClean writes clean defaults
        cfg.apply_preset(SmartPreset::StockClean, &hw);
        sync_options_ini_at(&opt_path, &cfg, &hw).unwrap();
        let opt_stock = std::fs::read_to_string(&opt_path).unwrap();
        assert!(opt_stock.contains("pipeline_wait_ms = default"));
        assert!(opt_stock.contains("alias_share = default"));
        assert!(opt_stock.contains("mouse_camera = default"));
        assert!(opt_stock.contains("fg_hudless = default"));

        // Verify AMD & Intel GPUs NEVER receive NVIDIA-only env switches and get FSR in F10 sync
        let mut hw_amd = HardwareProfile::default();
        hw_amd.update_gpu_full(crate::config::DxgiGpuInfo {
            name: "AMD Radeon RX 7800 XT".into(),
            vendor_id: 0x1002,
            device_id: 0x747E,
            vram_mb: 16_384,
        });
        let mut cfg_amd = BoostConfig::for_hardware(&hw_amd);
        cfg_amd.apply_preset(SmartPreset::SeriesXBalanced, &hw_amd);
        let plan_amd = build_switch_plan(&cfg_amd, &hw_amd);
        assert!(!plan_amd.iter().any(|(k, _)| *k == "LARP_DLSS_PRESET"));
        assert!(!plan_amd.iter().any(|(k, _)| *k == "LARP_NVIDIA_SHADOW_REPLACE"));
        assert!(!plan_amd.iter().any(|(k, _)| *k == "LARP_REFLEX_SLEEP"));
        sync_f10_settings_ini_at(&set_path, &cfg_amd, &hw_amd).unwrap();
        let set_amd = std::fs::read_to_string(&set_path).unwrap();
        assert!(set_amd.contains("upscaler = fsr"));
        assert!(set_amd.contains("frame_generator = fsr"));
        assert!(set_amd.contains("reflex = off"));

        // Verify AMD RX 7900 XT (20 GB RDNA 3) upgrading from an older M0Config.ini with
        // auto_vram_tuning=true gets live AMD-safe budgets + AMD Crash Shield switches!
        let mut hw_7900 = HardwareProfile {
            logical_cpus: 16,
            total_ram_mb: 32_768,
            ..HardwareProfile::default()
        };
        hw_7900.update_gpu_full(crate::config::DxgiGpuInfo {
            name: "AMD Radeon RX 7900 XT".into(),
            vendor_id: 0x1002,
            device_id: 0x744C,
            vram_mb: 20_480,
        });
        let mut cfg_old_7900 = BoostConfig::for_hardware(&hw_7900);
        cfg_old_7900.auto_vram_tuning = true;
        cfg_old_7900.alias_share = crate::config::AliasShareMode::Dedicated;
        cfg_old_7900.kept_mips_mb = 0;
        cfg_old_7900.rt_positions_mb = 2048;
        cfg_old_7900.dstorage_staging_mb = 128;
        cfg_old_7900.amd_crash_shield = true;
        let plan_7900 = build_switch_plan(&cfg_old_7900, &hw_7900);
        // 20 GB AMD RX 7900 XT preserves stock LarpCity high-res texture streaming (no forced
        // alias share / kept mips cap / alias residency pool), while keeping AMD sparse RT & staging guards!
        assert!(!plan_7900.iter().any(|(k, _)| *k == "LARP_ALIAS_SHARE"));
        assert!(!plan_7900.iter().any(|(k, _)| *k == "LARP_KEPT_MIPS_MB"));
        assert!(!plan_7900.iter().any(|(k, _)| *k == "LARP_RESIDENCY_ALIAS_POOL"));
        assert!(plan_7900.contains(&("LARP_RT_POSITIONS_MB", "1024".into())));
        assert!(plan_7900.contains(&("LARP_DSTORAGE_STAGING_MB", "64".into())));
        assert!(plan_7900.contains(&("LARP_ONE_QUEUE", "1".into())));
        assert!(plan_7900.contains(&("LARP_RT_WHOLE", "1".into())));
        set_env_var("LARP_ONE_QUEUE", "1");
        assert!(!detect_env_traps(&hw_7900).iter().any(|w| w.contains("LARP_ONE_QUEUE")));
        remove_env_var("LARP_ONE_QUEUE");

        hw_7900.display_w = 3840;
        hw_7900.display_h = 2160;
        hw_7900.display_hz = 144;
        cfg_old_7900.apply_preset(SmartPreset::MaxRtSeriesX4k, &hw_7900);
        sync_f10_settings_ini_at(&set_path, &cfg_old_7900, &hw_7900).unwrap();
        let set_7900 = std::fs::read_to_string(&set_path).unwrap();
        assert!(set_7900.contains("texture_level_bias = default"));
        assert!(set_7900.contains("texture_upgrades_a_frame = 8"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn strict_options_ps1_blocks_card_budget_and_repairs_broken_ini() {
        let dir = std::env::temp_dir().join(format!(
            "m0_strict_opt_ps1_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let bin_dir = dir.join("bin");
        std::fs::create_dir_all(&bin_dir).unwrap();

        // Simulate upstream Larp 2026.12.05+ bin\options.ps1 with strict whitelist (no card_budget/alias_share/etc.)
        let strict_ps1 = r#"
$opt = @{
    frame_rate    = '60'
    output_size   = '3840x2160'
    stream_budget = 'default'
    add_ons       = 'none'
}
foreach ($line in Get-Content $Ini) {
    if (-not $opt.ContainsKey($k)) { throw "${Ini}: not an option: $line" }
}
"#;
        std::fs::write(bin_dir.join("options.ps1"), strict_ps1).unwrap();

        // Simulate a user's options.ini previously polluted with card_budget = default & alias_share = 0
        let opt_path = dir.join("options.ini");
        std::fs::write(
            &opt_path,
            "; Larp options\r\nframe_rate = 60\r\noutput_size = 3840x2160\r\nstream_budget = default\r\ncard_budget = default\r\nalias_share = 0\r\n",
        )
        .unwrap();

        let cleaned = repair_options_ini_at(&opt_path).unwrap();
        assert_eq!(cleaned, 2);
        let repaired = std::fs::read_to_string(&opt_path).unwrap();
        assert!(repaired.contains("frame_rate = 60"));
        assert!(repaired.contains("; [M0-cleaned unsupported key] card_budget = default"));
        assert!(repaired.contains("; [M0-cleaned unsupported key] alias_share = 0"));

        // Now run sync_options_ini_at with Cinema/MaxRT preset: must ONLY touch stream_budget and NEVER re-add card_budget/alias_share!
        let mut hw = HardwareProfile::default();
        hw.update_gpu("NVIDIA GeForce RTX 5090".into(), 32_600);
        let mut cfg = BoostConfig::for_hardware(&hw);
        cfg.apply_preset(SmartPreset::MaxRtSeriesX4k, &hw);
        cfg.reflex_mode = ReflexMode::Reflex1;
        sync_options_ini_at(&opt_path, &cfg, &hw).unwrap();

        let after = std::fs::read_to_string(&opt_path).unwrap();
        for line in after.lines() {
            let t = line.trim();
            if t.is_empty() || t.starts_with(';') || t.starts_with('#') {
                continue;
            }
            let k = t.split_once('=').unwrap().0.trim().to_ascii_lowercase();
            assert!(
                matches!(k.as_str(), "frame_rate" | "output_size" | "stream_budget" | "add_ons"),
                "Unexpected unsupported key written to strict options.ini: {line}"
            );
        }

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn larpcity_v124_and_v124_amd_strict_launch_ps1_and_vendor_safety() {
        let dir = std::env::temp_dir().join(format!(
            "m0_larpcity_v124_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let bin_dir = dir.join("bin");
        std::fs::create_dir_all(&bin_dir).unwrap();

        // 1. Exact LarpCity v1.2.4 (Windows NVIDIA) inline strict $opt launch.ps1
        let v124_nv_launch = r#"
$opt = @{ frame_rate = '60'; stream_budget = 'default' }
if (Test-Path $ini) {
    foreach ($line in Get-Content $ini) {
        if ($null -eq $v -or -not $opt.ContainsKey($k)) { throw "${ini}: not an option: $line" }
        $opt[$k] = $v
    }
}
"#;
        std::fs::write(bin_dir.join("launch.ps1"), v124_nv_launch).unwrap();
        let opt_path = dir.join("options.ini");
        std::fs::write(
            &opt_path,
            "; Legacy v1.2.3 options.ini\r\nframe_rate = default\r\nstream_budget = default\r\nalias_share = 0\r\npipeline_wait_ms = 8\r\nfsr_fg_version = 3.1\r\n",
        )
        .unwrap();

        let cleaned = repair_options_ini_at(&opt_path).unwrap();
        assert_eq!(cleaned, 4);
        let repaired_nv = std::fs::read_to_string(&opt_path).unwrap();
        assert!(repaired_nv.contains("frame_rate = 60"));

        let mut hw_nv = HardwareProfile::default();
        hw_nv.update_gpu_full(crate::config::DxgiGpuInfo {
            name: "NVIDIA GeForce RTX 5080".into(),
            vendor_id: 0x10DE,
            device_id: 0x2C02,
            vram_mb: 16_384,
        });
        let mut cfg_nv = BoostConfig::for_hardware(&hw_nv);
        cfg_nv.keep_world_load = true;
        cfg_nv.descriptor_stripes = crate::config::DescriptorStripesMode::Medium1024;
        cfg_nv.no_tearing = true;
        cfg_nv.even_pacing = true;
        cfg_nv.cores_mode = crate::config::CoresMode::Ccd;
        cfg_nv.prompts_mode = crate::config::PromptsModeOpt::PlayStation;
        // Even if AMD toggles were flipped in config, NVIDIA must NEVER emit AMD-only env vars!
        cfg_nv.amd_antilag2 = true;
        cfg_nv.fsr_fg_version = crate::config::FsrFgVersionMode::V31;

        let plan_nv = build_switch_plan(&cfg_nv, &hw_nv);
        assert!(plan_nv.contains(&("LARP_KEEP_WORLD_LOAD", "1".into())));
        assert!(plan_nv.contains(&("LARP_DESCRIPTOR_STRIPES", "1".into())));
        assert!(plan_nv.contains(&("LARP_NO_TEARING", "1".into())));
        assert!(plan_nv.contains(&("LARP_EVEN_PACING", "1".into())));
        assert!(plan_nv.contains(&("LARP_CORES", "ccd".into())));
        assert!(plan_nv.contains(&("LARP_PROMPTS", "playstation".into())));
        assert!(!plan_nv.iter().any(|(k, _)| *k == "LARP_ANTILAG2"));
        assert!(!plan_nv.iter().any(|(k, _)| *k == "LARP_FSR_FG_VERSION"));

        sync_options_ini_at(&opt_path, &cfg_nv, &hw_nv).unwrap();
        let nv_ini = std::fs::read_to_string(&opt_path).unwrap();
        for line in nv_ini.lines() {
            let t = line.trim();
            if t.is_empty() || t.starts_with(';') || t.starts_with('#') {
                continue;
            }
            let k = t.split_once('=').unwrap().0.trim().to_ascii_lowercase();
            assert!(
                matches!(k.as_str(), "frame_rate" | "stream_budget"),
                "Unexpected key in LarpCity v1.2.4 NVIDIA options.ini: {line}"
            );
        }

        // 2. Exact LarpCity v1.2.4-amd inline strict $opt launch.ps1 (adds fsr_fg_version!)
        let v124_amd_launch = r#"
$opt = @{ frame_rate = '60'; stream_budget = 'default'; fsr_fg_version = 'default' }
if (Test-Path $ini) {
    foreach ($line in Get-Content $ini) {
        if ($null -eq $v -or -not $opt.ContainsKey($k)) { throw "${ini}: not an option: $line" }
        $opt[$k] = $v
    }
}
"#;
        std::fs::write(bin_dir.join("launch.ps1"), v124_amd_launch).unwrap();

        let mut hw_amd = HardwareProfile::default();
        hw_amd.update_gpu_full(crate::config::DxgiGpuInfo {
            name: "AMD Radeon RX 9070 XT".into(),
            vendor_id: 0x1002,
            device_id: 0x7550,
            vram_mb: 16_384,
        });
        let mut cfg_amd = BoostConfig::for_hardware(&hw_amd);
        cfg_amd.keep_world_load = true;
        cfg_amd.descriptor_stripes = crate::config::DescriptorStripesMode::High16384;
        cfg_amd.no_tearing = true;
        cfg_amd.even_pacing = true;
        cfg_amd.amd_antilag2 = true;
        cfg_amd.fsr_fg_version = crate::config::FsrFgVersionMode::V31;

        let plan_amd = build_switch_plan(&cfg_amd, &hw_amd);
        assert!(plan_amd.contains(&("LARP_KEEP_WORLD_LOAD", "1".into())));
        assert!(plan_amd.contains(&("LARP_DESCRIPTOR_STRIPES", "2".into())));
        assert!(plan_amd.contains(&("LARP_NO_TEARING", "1".into())));
        assert!(plan_amd.contains(&("LARP_EVEN_PACING", "1".into())));
        assert!(plan_amd.contains(&("LARP_ANTILAG2", "1".into())));
        assert!(plan_amd.contains(&("LARP_FSR_FG_VERSION", "3.1".into())));
        assert!(!plan_amd.iter().any(|(k, _)| *k == "LARP_DLSS_PRESET"));
        assert!(!plan_amd.iter().any(|(k, _)| *k == "LARP_NVIDIA_SHADOW_REPLACE"));

        sync_options_ini_at(&opt_path, &cfg_amd, &hw_amd).unwrap();
        let amd_ini = std::fs::read_to_string(&opt_path).unwrap();
        assert!(amd_ini.contains("fsr_fg_version = 3.1"));
        assert!(amd_ini.contains("stream_budget = default"));
        for line in amd_ini.lines() {
            let t = line.trim();
            if t.is_empty() || t.starts_with(';') || t.starts_with('#') {
                continue;
            }
            let k = t.split_once('=').unwrap().0.trim().to_ascii_lowercase();
            assert!(
                matches!(k.as_str(), "frame_rate" | "stream_budget" | "fsr_fg_version"),
                "Unexpected key in LarpCity v1.2.4-amd options.ini: {line}"
            );
        }

        // 3. Verify LARP_RESIDENCY_PRIORITY=0 warning in detect_env_traps
        set_env_var("LARP_RESIDENCY_PRIORITY", "0");
        assert!(
            detect_env_traps(&hw_nv)
                .iter()
                .any(|w| w.contains("LARP_RESIDENCY_PRIORITY"))
        );
        remove_env_var("LARP_RESIDENCY_PRIORITY");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn rtx_40_ada_mfg_unlocker_emits_env_and_unlocks_3x_4x_f10_while_vendor_safe() {
        let dir = std::env::temp_dir().join("m0_ada_mfg_unlocker_test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let settings_path = dir.join("settings.ini");

        // 1. RTX 4090 (Ada): Auto-Tune enables mfg_unlocker -> injects LARP_MFG_UNLOCKER=1 & writes 4x F10 FG
        let mut hw_ada = HardwareProfile::default();
        hw_ada.update_gpu_full(crate::config::DxgiGpuInfo {
            name: "NVIDIA GeForce RTX 4090".into(),
            vendor_id: 0x10DE,
            device_id: 0x2684,
            vram_mb: 24_576,
        });
        let mut cfg_ada = BoostConfig::for_hardware(&hw_ada);
        assert!(cfg_ada.mfg_unlocker);
        let plan_ada = build_switch_plan(&cfg_ada, &hw_ada);
        assert!(plan_ada.contains(&("LARP_MFG_UNLOCKER", "1".into())));

        cfg_ada.f10_picture_target = crate::config::F10PictureTarget::SeriesX4kMaxRtDlss5;
        sync_f10_settings_ini_at(&settings_path, &cfg_ada, &hw_ada).unwrap();
        let ini_4x = std::fs::read_to_string(&settings_path).unwrap();
        assert!(ini_4x.contains("frame_generation = 4x"));

        // Turning mfg_unlocker OFF on Ada cleanly returns to stock 2x cap and omits LARP_MFG_UNLOCKER
        cfg_ada.mfg_unlocker = false;
        let plan_ada_off = build_switch_plan(&cfg_ada, &hw_ada);
        assert!(!plan_ada_off.iter().any(|(k, _)| *k == "LARP_MFG_UNLOCKER"));
        sync_f10_settings_ini_at(&settings_path, &cfg_ada, &hw_ada).unwrap();
        let ini_2x = std::fs::read_to_string(&settings_path).unwrap();
        assert!(ini_2x.contains("frame_generation = 2x"));

        // 2. RTX 5060 Ti (Blackwell): already native 2x-6x -> never emits LARP_MFG_UNLOCKER
        let mut hw_bw = HardwareProfile::default();
        hw_bw.update_gpu_full(crate::config::DxgiGpuInfo {
            name: "NVIDIA GeForce RTX 5060 Ti".into(),
            vendor_id: 0x10DE,
            device_id: 0x2D04,
            vram_mb: 16_384,
        });
        let mut cfg_bw = BoostConfig::for_hardware(&hw_bw);
        cfg_bw.reflex_mode = ReflexMode::Reflex1;
        cfg_bw.mfg_unlocker = true; // even if forced on, Blackwell never needs it
        let plan_bw = build_switch_plan(&cfg_bw, &hw_bw);
        assert!(!plan_bw.iter().any(|(k, _)| *k == "LARP_MFG_UNLOCKER"));

        // 3. AMD Radeon: NEVER emits LARP_MFG_UNLOCKER even if manually toggled
        let mut hw_amd = HardwareProfile::default();
        hw_amd.update_gpu_full(crate::config::DxgiGpuInfo {
            name: "AMD Radeon RX 7900 XTX".into(),
            vendor_id: 0x1002,
            device_id: 0x744C,
            vram_mb: 24_576,
        });
        let mut cfg_amd = BoostConfig::for_hardware(&hw_amd);
        cfg_amd.mfg_unlocker = true;
        let plan_amd = build_switch_plan(&cfg_amd, &hw_amd);
        assert!(!plan_amd.iter().any(|(k, _)| *k == "LARP_MFG_UNLOCKER"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn dlss_preset_f_cycles_parses_and_injects_on_rtx_2070() {
        use crate::config::DlssPresetMode;

        assert_eq!(DlssPresetMode::from_str("f"), DlssPresetMode::ModelF);
        assert_eq!(DlssPresetMode::from_str("F"), DlssPresetMode::ModelF);
        assert_eq!(DlssPresetMode::from_str("6"), DlssPresetMode::ModelF);
        assert_eq!(DlssPresetMode::ModelF.env_val(), "f");
        assert_eq!(DlssPresetMode::ModelJ.next(1), DlssPresetMode::ModelF);
        assert_eq!(DlssPresetMode::ModelF.next(1), DlssPresetMode::ModelE);
        assert_eq!(DlssPresetMode::ModelE.next(-1), DlssPresetMode::ModelF);

        let mut hw_2070 = HardwareProfile::default();
        hw_2070.update_gpu_full(crate::config::DxgiGpuInfo {
            name: "NVIDIA GeForce RTX 2070".into(),
            vendor_id: 0x10DE,
            device_id: 0x1F02,
            vram_mb: 8192,
        });
        let mut cfg = BoostConfig::for_hardware(&hw_2070);
        cfg.dlss_preset = DlssPresetMode::ModelF;
        let plan = build_switch_plan(&cfg, &hw_2070);
        assert!(plan.contains(&("LARP_DLSS_PRESET", "f".into())));

        // INI round-trip preserves Preset F cleanly
        let dir = std::env::temp_dir().join(format!("m0_preset_f_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        cfg.save(&dir).unwrap();
        let reloaded = BoostConfig::load(&dir, &hw_2070);
        assert_eq!(reloaded.dlss_preset, DlssPresetMode::ModelF);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn amd_full_support_fsr_412_switches_ini_roundtrip_and_nr_safe_f10_profile() {
        use crate::config::{
            DxgiGpuInfo, FrameGeneratorChoiceMode, FsrFgVersionMode, GpuArch, UpscalerChoiceMode,
        };

        let mut hw_9070 = HardwareProfile::default();
        hw_9070.update_gpu_full(DxgiGpuInfo {
            name: "AMD Radeon RX 9070 XT".into(),
            vendor_id: 0x1002,
            device_id: 0x7550,
            vram_mb: 16_384,
        });
        assert!(hw_9070.is_amd);
        assert_eq!(hw_9070.gpu_arch, GpuArch::AmdRdna4);
        assert!(hw_9070.supports_fsr4_ml());

        let mut hw_6800 = HardwareProfile::default();
        hw_6800.update_gpu_full(DxgiGpuInfo {
            name: "AMD Radeon RX 6800 XT".into(),
            vendor_id: 0x1002,
            device_id: 0x73BF,
            vram_mb: 16_384,
        });
        assert_eq!(hw_6800.gpu_arch, GpuArch::AmdRdna2);
        assert!(hw_6800.supports_fsr4_ml()); // SDK 2.4.0 brought FSR 4.1.2 ML to RDNA 2!

        let mut cfg = BoostConfig::for_hardware(&hw_9070);
        assert!(cfg.amd_antilag2); // Recommended ON by default on AMD
        cfg.upscaler_choice = UpscalerChoiceMode::Fsr;
        cfg.frame_generator_choice = FrameGeneratorChoiceMode::Fsr;
        cfg.fsr_fg_version = FsrFgVersionMode::V402;
        cfg.fsr_auto_exposure = false;
        cfg.amd_inline_small_copies = true;

        let plan = build_switch_plan(&cfg, &hw_9070);
        assert!(plan.contains(&("LARP_UPSCALER", "fsr".into())));
        assert!(plan.contains(&("LARP_FRAME_GENERATOR", "fsr".into())));
        assert!(plan.contains(&("LARP_FSR_FG_VERSION", "4.0.2".into())));
        assert!(plan.contains(&("LARP_FSR_AUTO_EXPOSURE", "0".into())));
        assert!(plan.contains(&("LARP_ANTILAG2", "1".into())));
        assert!(plan.contains(&("LARP_INLINE_SMALL_COPIES", "1".into())));
        assert!(!plan.iter().any(|(k, _)| *k == "LARP_DLSS_PRESET"));
        assert!(!plan.iter().any(|(k, _)| *k == "LARP_NVIDIA_SHADOW_REPLACE"));
        assert!(!plan.iter().any(|(k, _)| *k == "LARP_MFG_UNLOCKER"));
        assert!(!plan.iter().any(|(k, _)| *k == "LARP_REFLEX_SLEEP"));

        // V316 also emits cleanly
        cfg.fsr_fg_version = FsrFgVersionMode::V316;
        let plan_316 = build_switch_plan(&cfg, &hw_9070);
        assert!(plan_316.contains(&("LARP_FSR_FG_VERSION", "3.1.6".into())));

        // M0Config.ini round-trip preserves all AMD/FSR knobs
        let dir = std::env::temp_dir().join(format!("m0_amd_v150_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        cfg.save(&dir).unwrap();
        let reloaded = BoostConfig::load(&dir, &hw_9070);
        assert_eq!(reloaded.upscaler_choice, UpscalerChoiceMode::Fsr);
        assert_eq!(reloaded.frame_generator_choice, FrameGeneratorChoiceMode::Fsr);
        assert_eq!(reloaded.fsr_fg_version, FsrFgVersionMode::V316);
        assert!(!reloaded.fsr_auto_exposure);
        assert!(reloaded.amd_inline_small_copies);
        assert!(reloaded.amd_antilag2);

        // 1-click AMD NR-Safe & Pure FSR 4.1.2 F10 profiles
        let settings_path = dir.join("settings.ini");
        apply_amd_f10_profile_at(&settings_path, true).unwrap();
        let nr_ini = std::fs::read_to_string(&settings_path).unwrap();
        assert!(nr_ini.contains("upscaler = fsr"));
        assert!(nr_ini.contains("upscaler_mode = quality"));
        assert!(nr_ini.contains("upscaler_sharpening = off"));
        assert!(nr_ini.contains("frame_generation = off"));
        assert!(nr_ini.contains("frame_generator = fsr"));
        assert!(nr_ini.contains("antilag2 = on"));
        assert!(nr_ini.contains("reflex = off"));

        apply_amd_f10_profile_at(&settings_path, false).unwrap();
        let fsr_ini = std::fs::read_to_string(&settings_path).unwrap();
        assert!(fsr_ini.contains("frame_generation = 2x"));
        assert!(fsr_ini.contains("frame_generator = fsr"));

        // Live switch audit adapts to AMD (no NVIDIA-only audit rows)
        let audit_amd = audit_live_switches_for(&hw_9070);
        assert!(audit_amd.iter().any(|a| a.label == "AMD FSR Runtime"));
        assert!(audit_amd.iter().any(|a| a.label == "AMD Neural Backend"));
        assert!(audit_amd.iter().any(|a| a.label == "AMD Anti-Lag 2"));
        assert!(!audit_amd.iter().any(|a| a.label == "DLSS Preset"));
        assert!(!audit_amd.iter().any(|a| a.label == "NVIDIA Shadow Fix"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn cyberleek_strict_launch_ps1_on_off_booleans_coerce_and_repair_fg_hudless() {
        let dir = std::env::temp_dir().join(format!("m0_cyberleek_opt_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let bin_dir = dir.join("bin");
        std::fs::create_dir_all(&bin_dir).unwrap();

        // Reproduces CYBERLEEK / community launch.ps1 where fg_hudless & hdr require 'off' or 'on'
        let launch_ps1 = r#"
$opt = @{
    frame_rate    = '60'
    stream_budget = 'default'
    fg_hudless    = 'on'
    fg_pace_made  = 'on'
    hdr           = 'off'
}
foreach ($line in Get-Content $ini) {
    if ($null -eq $v -or -not $opt.ContainsKey($k)) { throw "${ini}: not an option: $line" }
    $opt[$k] = $v
}
if ($opt['frame_rate'] -notin '30', '40', '60') {
    throw "${ini}: frame_rate is 30, 40 or 60, not $($opt['frame_rate'])"
}
if ($opt['fg_hudless'] -notin 'off', 'on') {
    throw "${ini}: fg_hudless is off or on, not $($opt['fg_hudless'])"
}
if ($opt['fg_pace_made'] -notin 'off', 'on') {
    throw "${ini}: fg_pace_made is off or on, not $($opt['fg_pace_made'])"
}
if ($opt['hdr'] -notin 'off', 'on') {
    throw "${ini}: hdr is off or on, not $($opt['hdr'])"
}
"#;
        std::fs::write(bin_dir.join("launch.ps1"), launch_ps1).unwrap();

        // 1. Existing broken options.ini with `fg_hudless = default` and `hdr = 0` must auto-repair!
        let opt_path = dir.join("options.ini");
        std::fs::write(
            &opt_path,
            "frame_rate = 60\r\nstream_budget = default\r\nfg_hudless = default\r\nfg_pace_made = 0\r\nhdr = 0\r\n",
        )
        .unwrap();

        let repaired_cnt = repair_options_ini_at(&opt_path).unwrap();
        assert_eq!(repaired_cnt, 3);
        let repaired = std::fs::read_to_string(&opt_path).unwrap();
        assert!(repaired.contains("fg_hudless = on"), "repaired:\n{repaired}");
        assert!(repaired.contains("fg_pace_made = off"), "repaired:\n{repaired}");
        assert!(repaired.contains("hdr = off"), "repaired:\n{repaired}");

        // 2. sync_options_ini_at must emit 'on'/'off' (NEVER 'default' or '0'/'1') for these keys!
        let mut hw = HardwareProfile::default();
        hw.update_gpu("NVIDIA GeForce RTX 5080".into(), 16_384);
        let mut cfg = BoostConfig::for_hardware(&hw);
        cfg.fg_hudless = true;
        cfg.fg_pace_made = false;
        cfg.hdr_enabled = true;
        sync_options_ini_at(&opt_path, &cfg, &hw).unwrap();
        let synced = std::fs::read_to_string(&opt_path).unwrap();
        assert!(synced.contains("fg_hudless = on"), "synced:\n{synced}");
        assert!(synced.contains("fg_pace_made = off"), "synced:\n{synced}");
        assert!(synced.contains("hdr = on"), "synced:\n{synced}");
        assert!(!synced.contains("fg_hudless = default"));
        assert!(!synced.contains("fg_pace_made = 0"));
        assert!(!synced.contains("hdr = 1"));

        // Flipping fg_hudless = false emits 'off' cleanly
        cfg.fg_hudless = false;
        sync_options_ini_at(&opt_path, &cfg, &hw).unwrap();
        let synced_off = std::fs::read_to_string(&opt_path).unwrap();
        assert!(synced_off.contains("fg_hudless = off"), "synced_off:\n{synced_off}");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn larp_v126_rc2_dsp_reverb_bypass_switch_injects_and_resets_on_stock_clean() {
        let mut hw = HardwareProfile::default();
        hw.update_gpu("NVIDIA GeForce RTX 5060 Ti".into(), 16_384);
        let mut cfg = BoostConfig::for_hardware(&hw);

        // Off by default (stock convolution reverb enabled)
        assert!(!cfg.dsp_reverb_bypass);
        let plan_default = build_switch_plan(&cfg, &hw);
        assert!(
            !plan_default.iter().any(|(k, _)| *k == "LARP_DSP_REVERB"),
            "LARP_DSP_REVERB must stay unset by default"
        );

        // Enabling bypass emits LARP_DSP_REVERB=0
        cfg.dsp_reverb_bypass = true;
        let plan_on = build_switch_plan(&cfg, &hw);
        assert!(
            plan_on
                .iter()
                .any(|(k, v)| *k == "LARP_DSP_REVERB" && v == "0"),
            "dsp_reverb_bypass=true must emit LARP_DSP_REVERB=0"
        );

        // Preserved across non-stock presets, cleanly disabled on StockClean
        cfg.apply_preset(crate::config::SmartPreset::SeriesXBalanced, &hw);
        assert!(cfg.dsp_reverb_bypass);
        cfg.apply_preset(crate::config::SmartPreset::StockClean, &hw);
        assert!(!cfg.dsp_reverb_bypass);
    }

    #[test]
    fn nvidia_dlss_streamline_mfg_auto_optimize_syncs_larp_f10_settings_ini() {
        let dir = std::env::temp_dir().join(format!("m0_f10_nv_opt_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let dlss_dir = dir.join("bin").join("dlss");
        let fsr_dir = dir.join("bin").join("fsr");
        let set_path = dir.join("data").join("7952987A").join("settings.ini");
        std::fs::create_dir_all(&dlss_dir).unwrap();
        std::fs::create_dir_all(&fsr_dir).unwrap();
        std::fs::create_dir_all(set_path.parent().unwrap()).unwrap();
        std::fs::write(dlss_dir.join("nvngx_dlss.dll"), b"stub").unwrap();
        std::fs::write(dlss_dir.join("sl.interposer.dll"), b"stub").unwrap();
        std::fs::write(dlss_dir.join("nvngx_dlssg.dll"), b"stub").unwrap();

        let rt = detect_nvidia_dlss_runtime(&dir);
        assert!(rt.dlss_present && rt.streamline_present && rt.dlssg_present);
        assert_eq!(rt.short_badge(true), "DLSS + Streamline + MFG");

        // 1. RTX 4070 Ti (12 GB Ada, 1440p 144Hz) + DLSS + Streamline + MFG Unlocker:
        //    When running on Series X (`series-x.cmd`), MUST stay on Series X (never silently
        //    switch to Series S, which hits LarpCity's Combat Focus green artifact bug #3729!).
        let mut hw_ada = HardwareProfile {
            logical_cpus: 16,
            total_ram_mb: 32_768,
            display_w: 2560,
            display_h: 1440,
            display_hz: 144,
            ..HardwareProfile::default()
        };
        hw_ada.update_gpu("NVIDIA GeForce RTX 4070 Ti".into(), 12_288);
        let mut cfg_ada = BoostConfig::for_hardware(&hw_ada);
        cfg_ada.apply_hardware_auto_tune_with_f10(&hw_ada);
        assert!(cfg_ada.mfg_unlocker);
        assert_eq!(
            cfg_ada.f10_picture_target,
            F10PictureTarget::SeriesX1440Balanced3xFg
        );
        assert_eq!(cfg_ada.f10_picture_target.target_console(), Some("series-x"));
        // Verify an 8 GB GPU running Series X stays on Series X 1080p (avoiding Focus green blocks),
        // while an explicit `series-s` launch stays on Series S 1080p!
        let mut hw_8g = HardwareProfile {
            logical_cpus: 12,
            total_ram_mb: 16_384,
            display_w: 1920,
            display_h: 1080,
            display_hz: 144,
            ..HardwareProfile::default()
        };
        hw_8g.update_gpu("NVIDIA GeForce RTX 4060".into(), 8_192);
        let cfg_8g = BoostConfig::for_hardware(&hw_8g);
        assert_eq!(
            hw_8g.recommended_f10_target_for_console(&cfg_8g, "series-x"),
            F10PictureTarget::SeriesX1080Quality2xFg
        );
        assert_eq!(
            hw_8g.recommended_f10_target_for_console(&cfg_8g, "series-s"),
            F10PictureTarget::SeriesS1080Quality2xFg
        );
        sync_f10_settings_ini_at(&set_path, &cfg_ada, &hw_ada).unwrap();
        let ini_ada = std::fs::read_to_string(&set_path).unwrap();
        assert!(ini_ada.contains("resolution = 2560x1440"), "ini:\n{ini_ada}");
        assert!(ini_ada.contains("upscaler = dlss"), "ini:\n{ini_ada}");
        assert!(ini_ada.contains("frame_generator = dlss"), "ini:\n{ini_ada}");
        assert!(ini_ada.contains("frame_generation = 3x"), "ini:\n{ini_ada}");
        assert!(ini_ada.contains("reflex = boost"), "ini:\n{ini_ada}");
        assert!(ini_ada.contains("motion_blur = off"), "ini:\n{ini_ada}");

        // 2. RTX 5070 Ti (16 GB Blackwell, 1440p 165Hz, 16T) selects SeriesX1440Balanced3xFg
        let mut hw_bw = HardwareProfile {
            logical_cpus: 16,
            total_ram_mb: 32_768,
            display_w: 2560,
            display_h: 1440,
            display_hz: 165,
            ..HardwareProfile::default()
        };
        hw_bw.update_gpu("NVIDIA GeForce RTX 5070 Ti".into(), 16_384);
        let mut cfg_bw = BoostConfig::for_hardware(&hw_bw);
        cfg_bw.reflex_mode = ReflexMode::Reflex1;
        cfg_bw.apply_hardware_auto_tune_with_f10(&hw_bw);
        cfg_bw.reflex_mode = ReflexMode::Reflex1;
        assert_eq!(
            cfg_bw.f10_picture_target,
            F10PictureTarget::SeriesX1440Balanced3xFg
        );
        sync_f10_settings_ini_at(&set_path, &cfg_bw, &hw_bw).unwrap();
        let ini_bw = std::fs::read_to_string(&set_path).unwrap();
        assert!(ini_bw.contains("upscaler_mode = balanced"), "ini:\n{ini_bw}");
        assert!(ini_bw.contains("frame_generation = 3x"), "ini:\n{ini_bw}");

        // 3. Missing Streamline DLLs on NVIDIA safely falls back to FSR FG when bin\fsr\ is present!
        let _ = std::fs::remove_file(dlss_dir.join("sl.interposer.dll"));
        let _ = std::fs::remove_file(dlss_dir.join("nvngx_dlssg.dll"));
        std::fs::write(fsr_dir.join("amd_fidelityfx_loader_dx12.dll"), b"stub").unwrap();
        std::fs::write(fsr_dir.join("amd_fidelityfx_upscaler_dx12.dll"), b"stub").unwrap();
        std::fs::write(fsr_dir.join("amd_fidelityfx_framegeneration_dx12.dll"), b"stub").unwrap();
        sync_f10_settings_ini_at(&set_path, &cfg_ada, &hw_ada).unwrap();
        let ini_fb = std::fs::read_to_string(&set_path).unwrap();
        assert!(ini_fb.contains("upscaler = dlss"), "ini:\n{ini_fb}");
        assert!(ini_fb.contains("frame_generator = fsr"), "ini:\n{ini_fb}");
        assert!(ini_fb.contains("frame_generation = 2x"), "ini:\n{ini_fb}");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn larp_v131_perf_switches_dedup_settings_and_optiscaler_v10_tuner() {
        let dir = std::env::temp_dir().join(format!("m0_larp_v131_opti_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let bin_dir = dir.join("bin");
        let set_path = dir.join("data").join("7952987A").join("settings.ini");
        std::fs::create_dir_all(&bin_dir).unwrap();
        std::fs::create_dir_all(set_path.parent().unwrap()).unwrap();

        // 1. RTX 5060 Ti (Blackwell, 32 GB RAM) on Larp v1.3.1:
        //    - MUST NOT force LARP_NVIDIA_SHADOW_REPLACE=od (Auto keeps fast -O3 on 621.47+!)
        //    - MUST emit LARP_RESIDENCY_PRIORITY=1, LARP_RESIDENCY_ALIAS_POOL=1, LARP_WAIT_SPIN_US=50,
        //      LARP_WEATHER_FIX=1, LARP_DLSS_PRESET=k
        //    - MUST NOT auto-emit LARP_KEEP_GRAPHICS_PIPELINES=1 (64 GB+ RAM only!) or
        //      LARP_QUAD_PREWARM=1 / LARP_HOST_FLOAT=1 (opt-in only to prevent nvwgf2umx PSO crashes!)
        let mut hw_bw = HardwareProfile {
            logical_cpus: 12,
            total_ram_mb: 32_768,
            display_w: 2560,
            display_h: 1440,
            display_hz: 144,
            ..HardwareProfile::default()
        };
        hw_bw.update_gpu_full(crate::config::DxgiGpuInfo {
            name: "NVIDIA GeForce RTX 5060 Ti".into(),
            vendor_id: 0x10DE,
            device_id: 0x2D04,
            vram_mb: 16_300,
        });
        let mut cfg_bw = BoostConfig::for_hardware(&hw_bw);
        let plan = build_switch_plan(&cfg_bw, &hw_bw);
        assert!(plan.contains(&("LARP_RESIDENCY_PRIORITY", "1".into())));
        assert!(
            !plan.iter().any(|(k, _)| *k == "LARP_RESIDENCY_ALIAS_POOL"),
            "16 GB Dedicated alias must NOT force LARP_RESIDENCY_ALIAS_POOL=1 (causes high->low texture drops!)"
        );
        assert!(plan.contains(&("LARP_WAIT_SPIN_US", "10".into())));
        assert!(plan.contains(&("LARP_WEATHER_FIX", "1".into())));
        assert!(plan.contains(&("LARP_DLSS_PRESET", "m".into())));
        assert!(!plan.iter().any(|(k, _)| *k == "LARP_KEEP_GRAPHICS_PIPELINES"));
        assert!(!plan.iter().any(|(k, _)| *k == "LARP_QUAD_PREWARM"));
        assert!(!plan.iter().any(|(k, _)| *k == "LARP_HOST_FLOAT"));
        assert!(
            !plan.iter().any(|(k, _)| *k == "LARP_NVIDIA_SHADOW_REPLACE"),
            "Blackwell default must stay Auto so Larp uses fast -O3 on 621.47+"
        );

        // Even if a stale M0Config.ini sets keep_graphics_pipelines=1 on 32 GB RAM, the hard safety
        // guardrail MUST block LARP_KEEP_GRAPHICS_PIPELINES=1; on 64 GB RAM it IS allowed!
        cfg_bw.keep_graphics_pipelines = true;
        let plan_clamped_32g = build_switch_plan(&cfg_bw, &hw_bw);
        assert!(!plan_clamped_32g.iter().any(|(k, _)| *k == "LARP_KEEP_GRAPHICS_PIPELINES"));
        let mut hw_64g = hw_bw.clone();
        hw_64g.total_ram_mb = 65_536;
        let plan_64g = build_switch_plan(&cfg_bw, &hw_64g);
        assert!(plan_64g.contains(&("LARP_KEEP_GRAPHICS_PIPELINES", "1".into())));

        // Opt-in HOST_FLOAT and QUAD_PREWARM still emit when explicitly enabled by user on NVIDIA
        cfg_bw.host_float_fast = true;
        cfg_bw.quad_prewarm = true;
        let plan_optin = build_switch_plan(&cfg_bw, &hw_bw);
        assert!(plan_optin.contains(&("LARP_HOST_FLOAT", "1".into())));
        assert!(plan_optin.contains(&("LARP_QUAD_PREWARM", "1".into())));
        cfg_bw.host_float_fast = false;
        cfg_bw.quad_prewarm = false;
        cfg_bw.keep_graphics_pipelines = false;

        // Auto DLSS preset omits LARP_DLSS_PRESET (ideal for OptiScaler)
        cfg_bw.dlss_preset = crate::config::DlssPresetMode::Auto;
        let plan_auto = build_switch_plan(&cfg_bw, &hw_bw);
        assert!(!plan_auto.iter().any(|(k, _)| *k == "LARP_DLSS_PRESET"));

        // AMD GPU must NEVER emit NVIDIA-only LARP_HOST_FLOAT or LARP_CVV!
        let mut hw_amd = HardwareProfile::default();
        hw_amd.update_gpu_full(crate::config::DxgiGpuInfo {
            name: "AMD Radeon RX 9070 XT".into(),
            vendor_id: 0x1002,
            device_id: 0x7550,
            vram_mb: 16_384,
        });
        let mut cfg_amd = BoostConfig::for_hardware(&hw_amd);
        cfg_amd.host_float_fast = true;
        cfg_amd.nvapi_cvv = true;
        let plan_amd = build_switch_plan(&cfg_amd, &hw_amd);
        assert!(!plan_amd.iter().any(|(k, _)| *k == "LARP_HOST_FLOAT"));
        assert!(!plan_amd.iter().any(|(k, _)| *k == "LARP_CVV"));

        // 2. settings.ini boot sanitizer + deduplication + [layer] keep_graphics_pipelines + RS Anti-Blur
        std::fs::write(
            &set_path,
            "[picture]\ntaa = 0\nkeep_graphics_pipelines = on\nmotion_blur = on\nmotion_blur_limit = default\nmotion_blur_scale = default\n\n\
             [untested]\ndesired_fps = 40\ntexture_level_bias = -0.5\ntexture_level_bias = -0.5\ntexture_level_bias = default\nmanual_mip_bias = -0.5\nlod_scale = 0.75\n",
        )
        .unwrap();
        let boot_cleaned = sanitize_larp_settings_ini_at(&set_path).unwrap();
        assert_eq!(boot_cleaned, 3, "must scrub misplaced [picture] keep_graphics_pipelines + 2 dup lines");
        let after_san = std::fs::read_to_string(&set_path).unwrap();
        assert!(!after_san.contains("keep_graphics_pipelines"));
        assert_eq!(after_san.matches("texture_level_bias =").count(), 1);
        assert!(after_san.contains("texture_level_bias = default"));

        cfg_bw.apply_preset(SmartPreset::MaxRtDlss5CitySafe, &hw_bw);
        sync_f10_settings_ini_at(&set_path, &cfg_bw, &hw_bw).unwrap();
        let cleaned = std::fs::read_to_string(&set_path).unwrap();
        assert_eq!(
            cleaned.matches("texture_level_bias =").count(),
            1,
            "duplicate texture_level_bias lines must be deduplicated:\n{cleaned}"
        );
        assert!(!cleaned.contains("manual_mip_bias"));
        assert!(!cleaned.contains("lod_scale"));
        assert!(cleaned.contains("desired_fps = default"));
        // Larp v1.3.1 warns to leave taa=default under DLSS/FSR/DittoSR (FidelityFX path bypasses TAA2)
        assert!(cleaned.contains("taa = default"));
        assert!(!cleaned.contains("taa = 0"));
        assert!(cleaned.contains("motion_blur_limit = 4"));
        assert!(cleaned.contains("motion_blur_scale = 0.25"));
        assert!(cleaned.contains("vignette = off"));
        assert!(cleaned.contains("film_grain = off"));
        assert!(cleaned.contains("upscaler_sharpening = 0.3"));
        // keep_graphics_pipelines MUST live in [layer] and stay default on 32 GB RAM!
        let layer_idx = cleaned.find("[layer]").expect("must create [layer] section");
        let keep_idx = cleaned.find("keep_graphics_pipelines = default").expect("32 GB must keep_graphics_pipelines = default");
        assert!(keep_idx > layer_idx, "keep_graphics_pipelines must be under [layer], not [picture]:\n{cleaned}");
        assert!(cleaned.contains("weather_fix = on"));

        // On 64 GB RAM, [layer] keep_graphics_pipelines = on IS written
        let mut cfg_64g = BoostConfig::for_hardware(&hw_64g);
        cfg_64g.apply_preset(SmartPreset::MaxRtDlss5CitySafe, &hw_64g);
        sync_f10_settings_ini_at(&set_path, &cfg_64g, &hw_64g).unwrap();
        let cleaned_64 = std::fs::read_to_string(&set_path).unwrap();
        assert!(cleaned_64.contains("[layer]\nkeep_graphics_pipelines = on"));

        // 3. OptiScaler v10.0.0-pre1 Companion Optimizer (RTX 50 Blackwell & RTX 30 Ampere)
        let opti_ini = bin_dir.join("OptiScaler.ini");
        std::fs::write(
            &opti_ini,
            "[Sharpness]\nShader=cas\nOverrideSharpness=auto\n\n[CAS]\nMotionSharpnessEnabled=auto\n",
        )
        .unwrap();
        let msg = optimize_optiscaler_v10_ini_at(&opti_ini, &cfg_bw, &hw_bw).unwrap();
        assert!(msg.contains("OptiSharpen FP16"));
        let opti_txt = std::fs::read_to_string(&opti_ini).unwrap();
        assert!(opti_txt.contains("Shader=opti"));
        assert!(opti_txt.contains("OverrideSharpness=true"));
        assert!(opti_txt.contains("MotionSharpnessEnabled=true"));
        assert!(opti_txt.contains("OptiSharpenModel=2"));
        assert!(opti_txt.contains("FramePacingTuning=true"));
        assert!(opti_txt.contains("FPTSafetyMarginInMs=0.01"));
        assert!(opti_txt.contains("FPTVarianceFactor=0.3"));
        assert!(opti_txt.contains("RenderPresetOverride=auto"));
        assert!(opti_txt.contains("AnisotropyOverride=16"));
        assert!(opti_txt.contains("MipmapBiasOverride=-0.5"));
        assert!(opti_txt.contains("DisableOverlays=false"));

        // RTX 3080 (Ampere) routes DLSS-G to XeFG when libxell.dll is present!
        std::fs::write(bin_dir.join("libxell.dll"), b"stub").unwrap();
        let mut hw_3080 = HardwareProfile::default();
        hw_3080.update_gpu_full(crate::config::DxgiGpuInfo {
            name: "NVIDIA GeForce RTX 3080".into(),
            vendor_id: 0x10DE,
            device_id: 0x2206,
            vram_mb: 10_240,
        });
        let cfg_3080 = BoostConfig::for_hardware(&hw_3080);
        optimize_optiscaler_v10_ini_at(&opti_ini, &cfg_3080, &hw_3080).unwrap();
        let opti_3080 = std::fs::read_to_string(&opti_ini).unwrap();
        assert!(opti_3080.contains("FGInput=dlssg"));
        assert!(opti_3080.contains("FGOutput=xefg"));

        // 4. AMDNR 0.3.5.8.30 NR-Safe OptiScaler tuning (RDNA 4 XeFG 6x vs RDNA 2 FSRFG)
        std::fs::write(bin_dir.join("MochizukiNrRuntime.dll"), b"MZ").unwrap();
        std::fs::write(
            &opti_ini,
            "[NeuralHub]\nNeuralHubNrEnabled=true\nFoveatedNr=true\n\n[Sharpness]\nOverrideSharpness=true\n",
        )
        .unwrap();
        let amdnr_st = detect_optiscaler_v10(&dir);
        assert!(amdnr_st.is_amdnr);
        assert_eq!(amdnr_st.short_badge(), "AMDNR 0.3.5.8 Detected");

        let msg_rdna4 = optimize_optiscaler_v10_ini_at(&opti_ini, &cfg_amd, &hw_amd).unwrap();
        assert!(msg_rdna4.contains("AMDNR 0.3.5.8"));
        assert!(msg_rdna4.contains("XeFG 6x MFG"));
        let ini_rdna4 = std::fs::read_to_string(&opti_ini).unwrap();
        assert!(ini_rdna4.contains("OverrideSharpness=false"));
        assert!(ini_rdna4.contains("Enabled=false"));
        assert!(ini_rdna4.contains("Dxgi=auto"));
        assert!(ini_rdna4.contains("FGOutput=xefg"));
        assert!(ini_rdna4.contains("DisableOverlays=false"));
        // Must preserve existing AMDNR NR keys untouched!
        assert!(ini_rdna4.contains("NeuralHubNrEnabled=true"));
        assert!(ini_rdna4.contains("FoveatedNr=true"));

        // RDNA 2 (RX 6800 XT) stays safely on FSRFG even when XeFG DLL is present
        let mut hw_rdna2 = HardwareProfile::default();
        hw_rdna2.update_gpu_full(crate::config::DxgiGpuInfo {
            name: "AMD Radeon RX 6800 XT".into(),
            vendor_id: 0x1002,
            device_id: 0x73BF,
            vram_mb: 16_384,
        });
        let cfg_rdna2 = BoostConfig::for_hardware(&hw_rdna2);
        let msg_rdna2 = optimize_optiscaler_v10_ini_at(&opti_ini, &cfg_rdna2, &hw_rdna2).unwrap();
        assert!(msg_rdna2.contains("FSRFG Set B"));
        let ini_rdna2 = std::fs::read_to_string(&opti_ini).unwrap();
        assert!(ini_rdna2.contains("FGOutput=fsrfg"));

        // 5. OptiScaler-NR v0.8.93 PreSR-Multipass live INI detection & 200ms hot-reload bridge
        let opti_dll = bin_dir.join("OptiScaler.dll");
        std::fs::write(&opti_dll, b"MZ...OptiScaler...DLSS-NR live settings...RunBeforeSR...").unwrap();
        std::fs::write(
            &opti_ini,
            "[CAS]\r\nEnabled=true\r\n[DlssNr]\r\nEnvironmentDetail=1.25\r\n",
        )
        .unwrap();
        let st_live = detect_optiscaler_v10(&dir);
        assert!(st_live.is_dlssnr_live);
        assert!(st_live.is_dlssnr_presr);
        assert!(detect_dlssnr_live_settings_in_dir(&bin_dir).is_some());

        let wrote = sync_optiscaler_live_nr_ini_at(
            &opti_ini,
            true,
            2,
            100,
            115,
            155,
            100,
            3,
            60,
            125,
            90,
            true,
            true,
            crate::config::Dlss5NrPreset::OptimizedB,
            true,
        )
        .unwrap();
        assert!(wrote);
        let written = std::fs::read_to_string(&opti_ini).unwrap();
        assert!(written.contains("RunBeforeSR=true"));
        assert!(written.contains("SpatialCompression=true"));
        assert!(written.contains("ModelPreset=B"));
        assert!(written.contains("Pass2Preset=B"));
        assert!(written.contains("Pass3Preset=B"));
        assert!(written.contains("Passes=3"));
        assert!(written.contains("WorkingScale=0.60"));
        assert!(written.contains("TransferStrength=1.25"));
        assert!(written.contains("ColourStrength=0.90"));
        assert!(written.contains("SkinProtection=true"));
        assert!(written.contains("EnvironmentDetail=1.25"));
        // Idempotent second write returns false so file mtime isn't spammed every 200ms!
        assert!(
            !sync_optiscaler_live_nr_ini_at(
                &opti_ini,
                true,
                2,
                100,
                115,
                155,
                100,
                3,
                60,
                125,
                90,
                true,
                true,
                crate::config::Dlss5NrPreset::OptimizedB,
                true,
            )
            .unwrap()
        );
        // Live SpatialCompression toggle works even when `include_boot_keys == false`.
        assert!(
            sync_optiscaler_live_nr_ini_at(
                &opti_ini,
                true,
                2,
                100,
                115,
                155,
                100,
                3,
                60,
                125,
                90,
                true,
                false,
                crate::config::Dlss5NrPreset::OriginalA,
                false,
            )
            .unwrap()
        );
        let updated = std::fs::read_to_string(&opti_ini).unwrap();
        assert!(updated.contains("SpatialCompression=false"));
        assert!(updated.contains("ModelPreset=A"));
        assert!(updated.contains("Pass2Preset=A"));
        assert!(updated.contains("Pass3Preset=A"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn vodka_settings_ini_sync_writes_native_screen_effect_strips() {
        let dir = std::env::temp_dir().join(format!(
            "m0_vodka_settings_test_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let data_dir = dir.join("data").join("7952987A");
        std::fs::create_dir_all(&data_dir).unwrap();
        std::fs::write(dir.join("vodka.exe"), b"MZ").unwrap();
        std::fs::write(dir.join("nvngx_dlss.dll"), b"MZ").unwrap();
        std::fs::write(dir.join("sl.interposer.dll"), b"MZ").unwrap();
        std::fs::write(dir.join("nvngx_dlssg.dll"), b"MZ").unwrap();

        let nv_rt = detect_nvidia_dlss_runtime(&dir);
        assert!(nv_rt.dlss_present && nv_rt.has_streamline_fg());

        let mut hw = HardwareProfile {
            logical_cpus: 16,
            total_ram_mb: 32_768,
            display_w: 2560,
            display_h: 1440,
            display_hz: 144,
            ..HardwareProfile::default()
        };
        hw.update_gpu_full(crate::config::DxgiGpuInfo {
            name: "NVIDIA GeForce RTX 5070 Ti".into(),
            vendor_id: 0x10DE,
            device_id: 0x2C05,
            vram_mb: 16_384,
        });
        let mut cfg = BoostConfig::for_hardware(&hw);
        cfg.apply_preset(SmartPreset::MaxRtDlss5CitySafe, &hw);
        cfg.reflex_mode = ReflexMode::Reflex1;

        let set_path = data_dir.join("settings.ini");
        sync_vodka_settings_ini_at(&set_path, &cfg, &hw).unwrap();
        let txt = std::fs::read_to_string(&set_path).unwrap();
        assert!(txt.contains("upscaler = dlss"));
        assert!(txt.contains("frame_generator = dlss"));
        assert!(txt.contains("motion_blur = off"));
        assert!(txt.contains("depth_of_field = off"));
        assert!(txt.contains("aim_vignette = off"));
        assert!(txt.contains("dark_edges = off"));
        assert!(txt.contains("heat_haze = off"));
        assert!(txt.contains("upscaler_sharpener = rcas"));
        assert!(!txt.contains("\nsharpener ="), "legacy typo key must be stripped:\n{txt}");
        assert!(txt.contains("ray_reconstruction = on"));
        assert!(txt.contains("draw_scale = default"));
        assert!(txt.contains("crowd_density = default"));
        assert!(txt.contains("traffic_density = default"));
        assert!(!dir.join("options.ini").exists());

        // KeepUserCurrent mode preserves F10 upscaler/FG choices while still syncing VODKA-specific keys.
        cfg.f10_picture_target = F10PictureTarget::KeepUserCurrent;
        cfg.vodka_sharpener = crate::config::VodkaSharpenerMode::Cas;
        cfg.vodka_ray_reconstruction = false;
        cfg.vodka_draw_scale_pct = 80;
        cfg.vodka_crowd_density_pct = 65;
        cfg.vodka_traffic_density_pct = 75;
        sync_vodka_settings_ini_at(&set_path, &cfg, &hw).unwrap();
        let txt2 = std::fs::read_to_string(&set_path).unwrap();
        assert!(txt2.contains("upscaler = dlss"));
        assert!(txt2.contains("upscaler_sharpener = cas"));
        assert!(txt2.contains("ray_reconstruction = off"));
        assert!(txt2.contains("draw_scale = 80%"));
        assert!(txt2.contains("crowd_density = 65%"));
        assert!(txt2.contains("traffic_density = 75%"));

        // DLSS 5 + Pause Clarity pauses VODKA RCAS (`upscaler_sharpener = off`) to prevent
        // double-sharpening, and restores `rcas` once DLSS 5 turns off.
        cfg.vodka_sharpener = crate::config::VodkaSharpenerMode::Rcas;
        cfg.dlss5_enabled = true;
        cfg.dlss5_pause_clarity = true;
        sync_vodka_settings_ini_at(&set_path, &cfg, &hw).unwrap();
        let txt_paused = std::fs::read_to_string(&set_path).unwrap();
        assert!(txt_paused.contains("upscaler_sharpener = off"));

        cfg.dlss5_enabled = false;
        sync_vodka_settings_ini_at(&set_path, &cfg, &hw).unwrap();
        let txt_restored = std::fs::read_to_string(&set_path).unwrap();
        assert!(txt_restored.contains("upscaler_sharpener = rcas"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn vodka_dlss5_caps_rt_positions_and_xess_caps_non_intel_fg() {
        let mut hw = HardwareProfile {
            logical_cpus: 16,
            total_ram_mb: 32_768,
            display_w: 2560,
            display_h: 1440,
            display_hz: 144,
            ..HardwareProfile::default()
        };
        hw.update_gpu_full(crate::config::DxgiGpuInfo {
            name: "NVIDIA GeForce RTX 5060 Ti".into(),
            vendor_id: 0x10DE,
            device_id: 0x2D05,
            vram_mb: 16_384,
        });
        let mut cfg = BoostConfig::for_hardware(&hw);
        cfg.reflex_mode = ReflexMode::Reflex1;
        cfg.dlss5_enabled = true;
        cfg.auto_vram_tuning = false;
        cfg.rt_positions_mb = 2048;
        cfg.vodka_vsync = true;
        cfg.vodka_hide_pipeline_banner = true;
        cfg.vodka_async_compute = false;

        let mut plan = build_switch_plan(&cfg, &hw);
        apply_vodka_switch_plan_adjustments(&mut plan, &cfg, &hw);
        assert!(
            plan.iter().any(|(k, v)| *k == "LARP_RT_POSITIONS_MB" && v == "1024"),
            "expected RT positions capped at 1024 MiB under DLSS 5: {plan:?}"
        );
        assert!(plan.iter().any(|(k, v)| *k == "LARP_HIDE_PIPELINE_BANNER" && v == "1"));
        assert!(plan.iter().any(|(k, v)| *k == "LARP_VSYNC" && v == "1"));
        assert!(plan.iter().any(|(k, v)| *k == "LARP_ASYNC_COMPUTE" && v == "0"));

        // Non-Intel GPU with XeSS 3 FG must clamp F10 frame_generation to 2x max.
        let dir = std::env::temp_dir().join(format!("m0_xess_fg_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let set_path = dir.join("settings.ini");
        cfg.frame_generator_choice = crate::config::FrameGeneratorChoiceMode::Xess;
        cfg.f10_picture_target = F10PictureTarget::SeriesX1440MaxRtDlss5;
        assert_eq!(
            cfg.f10_picture_target.expected_larp_fg_mult(&cfg, &hw),
            Some(2)
        );
        sync_f10_settings_ini_at(&set_path, &cfg, &hw).unwrap();
        let ini_txt = std::fs::read_to_string(&set_path).unwrap();
        assert!(ini_txt.contains("frame_generator = xess"));
        assert!(ini_txt.contains("frame_generation = 2x"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn patch_vodka_launcher_config_syncs_and_respects_ultrawide() {
        let dir = std::env::temp_dir().join(format!("m0_vodka_lcfg_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let cfg_path = dir.join("launcher-config.json");
        let raw = r#"{
  "paths": { "gameDir": "D:\\GTA VI" },
  "launch": {
    "console": "series-s",
    "resolution": "3440x1440",
    "streamBudget": 2500,
    "keptMipsMb": 256,
    "dlssPreset": "default",
    "subrenderWorkers": 5,
    "ultrawide": true,
    "allowTearing": true,
    "vsync": false,
    "asyncCompute": true,
    "hidePipelineBanner": false,
    "weatherFix": false,
    "dsTriggers": true,
    "perfOverlay": false,
    "useMfgUnlocker": false,
    "dstorageCacheGb": 16
  },
  "theme": { "preset": "ember" },
  "language": "en"
}"#;
        std::fs::write(&cfg_path, raw).unwrap();

        let mut hw = HardwareProfile {
            logical_cpus: 16,
            total_ram_mb: 32_768,
            ..HardwareProfile::default()
        };
        hw.update_gpu_full(crate::config::DxgiGpuInfo {
            name: "NVIDIA GeForce RTX 4070".into(),
            vendor_id: 0x10DE,
            device_id: 0x2786,
            vram_mb: 12_288,
        });
        let mut cfg = BoostConfig::for_hardware(&hw);
        cfg.f10_picture_target = F10PictureTarget::SeriesX1440MaxRtDlss5;
        cfg.no_tearing = true;
        cfg.vodka_vsync = true;
        cfg.vodka_async_compute = false;
        cfg.vodka_hide_pipeline_banner = true;
        cfg.mfg_unlocker = true;

        let changed = patch_vodka_launcher_config_at(&cfg_path, &cfg, &hw).unwrap();
        assert!(changed > 0);
        let out = std::fs::read_to_string(&cfg_path).unwrap();
        assert!(out.contains("\"console\": \"series-x\""));
        assert!(out.contains("\"resolution\": \"3440x1440\""), "ultrawide resolution must be preserved:\n{out}");
        assert!(out.contains("\"allowTearing\": false"));
        assert!(out.contains("\"vsync\": true"));
        assert!(out.contains("\"asyncCompute\": false"));
        assert!(out.contains("\"hidePipelineBanner\": true"));
        assert!(out.contains("\"useMfgUnlocker\": true"));
        assert!(out.contains("\"preset\": \"ember\""));
        assert!(out.contains("\"language\": \"en\""));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn amd_vodka_anti_hang_env_sanitizer_and_launcher_config_work() {
        let dir = std::env::temp_dir().join(format!("m0_amd_vodka_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let vodka_root = dir.join("Vodka");
        let sibling_data = dir.join("app.skuza.vodka").join("data").join("7952987A");
        std::fs::create_dir_all(&vodka_root).unwrap();
        std::fs::create_dir_all(&sibling_data).unwrap();
        std::fs::write(vodka_root.join("vodka.exe"), b"MZ").unwrap();

        let sibling_lcfg = dir.join("app.skuza.vodka").join("launcher-config.json");
        let lcfg_raw = r#"{
  "paths": { "gameDir": "G:\\downloads\\Games\\Grand Theft Auto VI\\game" },
  "launch": {
    "console": "series-x",
    "resolution": "2560x1440",
    "dlssInt8": true,
    "asyncCompute": true
  },
  "language": "en"
}"#;
        std::fs::write(&sibling_lcfg, lcfg_raw).unwrap();
        assert_eq!(
            find_vodka_launcher_config_for_root(&vodka_root).as_deref(),
            Some(sibling_lcfg.as_path())
        );

        // Reproduce the 12-thread AMD Radeon hardware profile from the user's VODKA log.
        let mut hw = HardwareProfile {
            logical_cpus: 12,
            total_ram_mb: 32_768,
            is_ryzen_or_amd_cpu: true,
            display_w: 2560,
            display_h: 1440,
            display_hz: 144,
            ..HardwareProfile::default()
        };
        hw.update_gpu_full(crate::config::DxgiGpuInfo {
            name: "AMD Radeon RX 6700 XT".into(),
            vendor_id: 0x1002,
            device_id: 0x73DF,
            vram_mb: 12_288,
        });
        let mut cfg = BoostConfig::for_hardware(&hw);
        assert!(!cfg.vodka_ray_reconstruction);
        assert!(!cfg.vodka_async_compute);

        let mut plan = build_switch_plan(&cfg, &hw);
        apply_vodka_switch_plan_adjustments(&mut plan, &cfg, &hw);
        assert!(plan.iter().any(|(k, v)| *k == "LARP_WAIT_PIPELINES" && v == "0"));
        assert!(plan.iter().any(|(k, v)| *k == "LARP_PIPELINE_WORKERS" && v == "2"));
        assert!(plan.iter().any(|(k, v)| *k == "LARP_IN_WORLD_PIPELINE_WORKERS" && v == "1"));
        assert!(plan.iter().any(|(k, v)| *k == "LARP_DLSS_INT8" && v == "0"));
        assert!(plan.iter().any(|(k, v)| *k == "LARP_ONE_QUEUE" && v == "1"));
        assert!(plan.iter().any(|(k, v)| *k == "LARP_RT_WHOLE" && v == "1"));
        assert!(plan.iter().any(|(k, v)| *k == "LARP_ASYNC_COMPUTE" && v == "0"));
        assert!(plan.iter().any(|(k, v)| *k == "LARP_REFLEX" && v == "0"));

        // Sanitize stale NVIDIA-only & shader-recompiling keys in sibling VODKA settings.ini.
        let set_path = sibling_data.join("settings.ini");
        std::fs::write(
            &set_path,
            "[picture]\nupscaler = dlss\nframe_generator = dlss\nray_reconstruction = on\nreflex = boost\ndepth_of_field = off\nvignette = off\naim_vignette = off\ndark_edges = off\nheat_haze = off\n",
        )
        .unwrap();
        let fixed = sanitize_amd_vodka_settings_ini_at(&set_path, cfg.amd_antilag2).unwrap();
        assert!(fixed >= 8, "expected all stale AMD keys rewritten, got {fixed}");
        // Second call must be a zero-write no-op.
        assert_eq!(
            sanitize_amd_vodka_settings_ini_at(&set_path, cfg.amd_antilag2).unwrap(),
            0
        );

        // Passive KeepUserCurrent fixes broken AMD keys without overwriting user motion_blur,
        // while explicit AMD sync (ALL / ApplyAmdF10Profile) enforces antilag2 = on & motion_blur = off.
        sync_vodka_settings_ini_at(&set_path, &cfg, &hw).unwrap();
        let ini_passive = std::fs::read_to_string(&set_path).unwrap();
        assert!(ini_passive.contains("upscaler = fsr"), "expected fsr:\n{ini_passive}");
        assert!(ini_passive.contains("ray_reconstruction = off"), "expected rr off:\n{ini_passive}");
        assert!(ini_passive.contains("reflex = off"), "expected reflex off:\n{ini_passive}");
        assert!(!ini_passive.contains("motion_blur = off"), "passive KeepUserCurrent must not clobber motion_blur:\n{ini_passive}");

        cfg.mark_vodka_sync(crate::config::VodkaSyncMask::ALL);
        sync_vodka_settings_ini_at(&set_path, &cfg, &hw).unwrap();
        let ini = std::fs::read_to_string(&set_path).unwrap();
        assert!(ini.contains("upscaler = fsr"), "expected fsr:\n{ini}");
        assert!(ini.contains("frame_generator = fsr"), "expected fsr fg:\n{ini}");
        assert!(ini.contains("ray_reconstruction = off"), "expected rr off:\n{ini}");
        assert!(ini.contains("reflex = off"), "expected reflex off:\n{ini}");
        assert!(ini.contains("antilag2 = on"), "expected antilag2 on:\n{ini}");
        assert!(ini.contains("depth_of_field = default"), "expected dof default:\n{ini}");
        assert!(ini.contains("vignette = default"), "expected vignette default:\n{ini}");
        assert!(ini.contains("aim_vignette = default"), "expected aim_vignette default:\n{ini}");
        assert!(ini.contains("dark_edges = default"), "expected dark_edges default:\n{ini}");
        assert!(ini.contains("heat_haze = default"), "expected heat_haze default:\n{ini}");
        assert!(ini.contains("motion_blur = off"), "expected motion_blur off:\n{ini}");

        // launcher-config.json must disable dlssInt8 and asyncCompute on AMD.
        let lcfg_changed = patch_vodka_launcher_config_at(&sibling_lcfg, &cfg, &hw).unwrap();
        assert!(lcfg_changed >= 2);
        let lcfg_out = std::fs::read_to_string(&sibling_lcfg).unwrap();
        assert!(lcfg_out.contains("\"dlssInt8\": false"), "expected dlssInt8 false:\n{lcfg_out}");
        assert!(
            lcfg_out.contains("\"asyncCompute\": false"),
            "expected asyncCompute false:\n{lcfg_out}"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ryzen_5600x_rtx_5060ti_dlss5_safety_switches_prevent_starvation() {
        let mut hw = HardwareProfile {
            logical_cpus: 12,
            total_ram_mb: 32_768,
            is_ryzen_or_amd_cpu: true,
            display_w: 2560,
            display_h: 1440,
            display_hz: 300,
            ..HardwareProfile::default()
        };
        hw.update_gpu_full(crate::config::DxgiGpuInfo {
            name: "NVIDIA GeForce RTX 5060 Ti".into(),
            vendor_id: 0x10DE,
            device_id: 0x2D04,
            vram_mb: 16_300,
        });
        let mut cfg = BoostConfig::for_hardware(&hw);
        cfg.reflex_mode = ReflexMode::Reflex1;
        cfg.dlss5_enabled = true;
        cfg.vodka_async_compute = true;

        let mut plan = build_switch_plan(&cfg, &hw);
        apply_vodka_switch_plan_adjustments(&mut plan, &cfg, &hw);

        assert!(plan.iter().any(|(k, v)| *k == "LARP_ASYNC_COMPUTE" && v == "0"));
        assert!(!plan.iter().any(|(k, _)| *k == "LARP_ALIAS_SHARE"));
        assert!(!plan.iter().any(|(k, _)| *k == "LARP_FILLED_LEVELS"));
        assert!(plan.iter().any(|(k, v)| *k == "LARP_RT_POSITIONS_MB" && v == "1024"));
        assert!(plan.iter().any(|(k, v)| *k == "LARP_DSTORAGE_STAGING_MB" && v == "64"));
        assert!(plan.iter().any(|(k, v)| *k == "LARP_DSTORAGE_WORKERS" && v == "2"));
        assert!(plan.iter().any(|(k, v)| *k == "LARP_SUBRENDER_WORKERS" && v == "3"));
        assert!(plan.iter().any(|(k, v)| *k == "LARP_WAIT_SPIN_US" && v == "10"));
        assert!(plan.iter().any(|(k, v)| *k == "LARP_PIPELINE_WAIT_MS" && v == "3"));

        let dir = std::env::temp_dir().join(format!("m0_5600x_vodka_lcfg_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let cfg_path = dir.join("launcher-config.json");
        std::fs::write(
            &cfg_path,
            "{\n  \"launch\": {\n    \"subrenderWorkers\": 6,\n    \"asyncCompute\": true\n  }\n}\n",
        )
        .unwrap();
        // Passive KeepUserCurrent enforces asyncCompute = false (DLSS 5 safety) while preserving user subrenderWorkers: 6.
        let passive_changed = patch_vodka_launcher_config_at(&cfg_path, &cfg, &hw).unwrap();
        assert_eq!(passive_changed, 1);
        let lcfg_passive = std::fs::read_to_string(&cfg_path).unwrap();
        assert!(lcfg_passive.contains("\"asyncCompute\": false"), "{lcfg_passive}");
        assert!(lcfg_passive.contains("\"subrenderWorkers\": 6"), "{lcfg_passive}");

        // First-time auto-tune / preset apply clamps subrenderWorkers 6 -> 5 on 6C/12T.
        cfg.mark_vodka_sync(crate::config::VodkaSyncMask::FIRST_BOOT_OR_PRESET);
        let changed = patch_vodka_launcher_config_at(&cfg_path, &cfg, &hw).unwrap();
        assert!(changed >= 1);
        let lcfg_out = std::fs::read_to_string(&cfg_path).unwrap();
        assert!(lcfg_out.contains("\"asyncCompute\": false"), "{lcfg_out}");
        assert!(lcfg_out.contains("\"subrenderWorkers\": 5"), "{lcfg_out}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn vodka_launcher_config_dlss_preset_and_workers_match_vodka_validator() {
        use crate::config::DlssPresetMode;
        assert_eq!(vodka_launcher_dlss_preset_val(DlssPresetMode::ModelM), "M");
        assert_eq!(vodka_launcher_dlss_preset_val(DlssPresetMode::ModelL), "L");
        assert_eq!(vodka_launcher_dlss_preset_val(DlssPresetMode::ModelK), "K");
        assert_eq!(vodka_launcher_dlss_preset_val(DlssPresetMode::ModelJ), "J");
        assert_eq!(vodka_launcher_dlss_preset_val(DlssPresetMode::ModelE), "E");
        assert_eq!(vodka_launcher_dlss_preset_val(DlssPresetMode::ModelF), "default");
        assert_eq!(vodka_launcher_dlss_preset_val(DlssPresetMode::Auto), "default");

        let dir = std::env::temp_dir().join(format!("m0_vodka_val_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let cfg_path = dir.join("launcher-config.json");

        // 1. NVIDIA RTX 5060 Ti repairs stale lowercase `"m"` and out-of-range `subrenderWorkers: 3`
        let mut hw_nv = HardwareProfile {
            logical_cpus: 12,
            total_ram_mb: 32_768,
            ..HardwareProfile::default()
        };
        hw_nv.update_gpu_full(crate::config::DxgiGpuInfo {
            name: "NVIDIA GeForce RTX 5060 Ti".into(),
            vendor_id: 0x10DE,
            device_id: 0x2D04,
            vram_mb: 16_300,
        });
        let cfg_nv = BoostConfig::for_hardware(&hw_nv);
        std::fs::write(
            &cfg_path,
            "{\n  \"launch\": {\n    \"dlssPreset\": \"m\",\n    \"dlssInt8\": \"off\",\n    \"subrenderWorkers\": 3\n  }\n}\n",
        )
        .unwrap();
        let changed = patch_vodka_launcher_config_at(&cfg_path, &cfg_nv, &hw_nv).unwrap();
        assert!(changed >= 2);
        let out_nv = std::fs::read_to_string(&cfg_path).unwrap();
        assert!(out_nv.contains("\"dlssPreset\": \"M\""), "{out_nv}");
        assert!(out_nv.contains("\"subrenderWorkers\": 5"), "{out_nv}");

        // 2. AMD Radeon repairs stale `"m"` to `"default"` and keeps modern string `"dlssInt8": "off"`
        let mut hw_amd = HardwareProfile {
            logical_cpus: 12,
            total_ram_mb: 32_768,
            ..HardwareProfile::default()
        };
        hw_amd.update_gpu_full(crate::config::DxgiGpuInfo {
            name: "AMD Radeon RX 7900 XT".into(),
            vendor_id: 0x1002,
            device_id: 0x744C,
            vram_mb: 20_480,
        });
        let cfg_amd = BoostConfig::for_hardware(&hw_amd);
        std::fs::write(
            &cfg_path,
            "{\n  \"launch\": {\n    \"dlssPreset\": \"m\",\n    \"dlssInt8\": \"auto-precision\",\n    \"subrenderWorkers\": 3\n  }\n}\n",
        )
        .unwrap();
        let changed_amd = patch_vodka_launcher_config_at(&cfg_path, &cfg_amd, &hw_amd).unwrap();
        assert!(changed_amd >= 3);
        let out_amd = std::fs::read_to_string(&cfg_path).unwrap();
        assert!(out_amd.contains("\"dlssPreset\": \"default\""), "{out_amd}");
        assert!(out_amd.contains("\"dlssInt8\": \"off\""), "{out_amd}");
        assert!(out_amd.contains("\"subrenderWorkers\": 5"), "{out_amd}");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn reflex2_arbitration_and_latewarp_detection_work_for_larp_and_vodka() {
        let mut hw_rtx = HardwareProfile {
            logical_cpus: 12,
            total_ram_mb: 32_768,
            display_w: 2560,
            display_h: 1440,
            display_hz: 300,
            ..HardwareProfile::default()
        };
        hw_rtx.update_gpu_full(crate::config::DxgiGpuInfo {
            name: "NVIDIA GeForce RTX 5060 Ti".into(),
            vendor_id: 0x10DE,
            device_id: 0x2D04,
            vram_mb: 16_300,
        });

        let mut cfg = BoostConfig::for_hardware(&hw_rtx);
        cfg.reflex_mode = ReflexMode::Reflex2FrameWarp;
        cfg.reflex_sleep = false;
        cfg.frame_generator_choice = crate::config::FrameGeneratorChoiceMode::Dlss;
        cfg.mfg_unlocker = true;
        cfg.vodka_vsync = true;
        cfg.no_tearing = true;

        let mut plan = build_switch_plan(&cfg, &hw_rtx);
        apply_vodka_switch_plan_adjustments(&mut plan, &cfg, &hw_rtx);
        assert!(plan.iter().any(|(k, v)| *k == "LARP_FG_BACKEND" && v == "streamline"));
        assert!(plan.iter().any(|(k, v)| *k == "LARP_REFLEX2" && v == "1"));
        assert!(plan.iter().any(|(k, v)| *k == "LARP_LATEWARP" && v == "1"));
        assert!(plan.iter().any(|(k, v)| *k == "LARP_MFG_UNLOCKER" && v == "0"));
        assert!(!plan.iter().any(|(k, _)| *k == "LARP_FRAME_GENERATION"));
        assert!(plan.iter().any(|(k, v)| *k == "LARP_FRAME_WARP_ORBIT" && v == "0"));
        assert!(plan.iter().any(|(k, v)| *k == "LARP_FRAME_WARP_PITCH" && v == "0"));
        assert!(plan.iter().any(|(k, v)| *k == "LARP_FRAME_WARP_AHEAD" && v == "0.7"));
        assert!(plan.iter().any(|(k, v)| *k == "LARP_REFLEX_SLEEP" && v == "0"));
        assert!(plan.iter().any(|(k, v)| *k == "LARP_VSYNC" && v == "0"));
        assert!(!plan.iter().any(|(k, _)| *k == "LARP_FRAME_GENERATOR"));

        // Larp + VODKA settings.ini sync force frame_generation = off & desired_fps = default on KeepUserCurrent,
        // leaving user `reflex` untouched (LARP_REFLEX2=1 drives Latewarp without forcing `reflex = boost`).
        let dir = std::env::temp_dir().join(format!("m0_r2_ports_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let larp_root = dir.join("Larp");
        let vodka_root = dir.join("Vodka");
        std::fs::create_dir_all(larp_root.join("bin").join("streamline")).unwrap();
        std::fs::create_dir_all(larp_root.join("logs")).unwrap();
        std::fs::create_dir_all(vodka_root.join("streamline")).unwrap();
        std::fs::write(vodka_root.join("vodka.exe"), b"MZ").unwrap();

        assert_eq!(
            resolve_streamline_dir_for_root(&larp_root),
            larp_root.join("bin").join("streamline")
        );
        assert_eq!(
            resolve_streamline_dir_for_root(&vodka_root),
            vodka_root.join("streamline")
        );

        for name in ["sl.interposer.dll", "sl.reflex.dll", "sl.pcl.dll", "sl.latewarp.dll", "nvngx_latewarp.dll"] {
            std::fs::write(vodka_root.join("streamline").join(name), b"MZ").unwrap();
        }
        std::fs::write(
            vodka_root.join("vodka.log"),
            "[streamline] kFeatureLatewarp enabled via sl.latewarp.dll\n",
        )
        .unwrap();
        let vst = detect_nvidia_dlss_runtime(&vodka_root);
        assert!(vst.has_latewarp_dlls());
        assert!(vst.host_latewarp_advertised);
        assert_eq!(vst.reflex2_status_badge(), "READY (Latewarp + Host)");

        let larp_set = dir.join("larp_settings.ini");
        std::fs::write(&larp_set, "[picture]\nframe_generation = 4x\nreflex = on\n").unwrap();
        cfg.f10_picture_target = F10PictureTarget::KeepUserCurrent;
        sync_f10_settings_ini_at(&larp_set, &cfg, &hw_rtx).unwrap();
        let ltxt = std::fs::read_to_string(&larp_set).unwrap();
        assert!(ltxt.contains("frame_generation = off"), "{ltxt}");
        assert!(ltxt.contains("reflex = on"), "Reflex 2 must preserve user reflex:\n{ltxt}");
        assert!(!ltxt.contains("reflex = boost"), "Reflex 2 must not force reflex=boost:\n{ltxt}");

        // Switching Reflex -> Off explicitly syncs reflex = off in Larp KeepUserCurrent mode too.
        cfg.reflex_mode = ReflexMode::Off;
        cfg.mark_vodka_sync(crate::config::VodkaSyncMask::REFLEX);
        sync_f10_settings_ini_at(&larp_set, &cfg, &hw_rtx).unwrap();
        let loff = std::fs::read_to_string(&larp_set).unwrap();
        assert!(loff.contains("reflex = off"), "{loff}");
        cfg.clear_vodka_sync();
        cfg.reflex_mode = ReflexMode::Reflex2FrameWarp;

        let lcfg = vodka_root.join("launcher-config.json");
        std::fs::write(
            &lcfg,
            "{\n  \"launch\": {\n    \"allowTearing\": false,\n    \"vsync\": true,\n    \"useMfgUnlocker\": true\n  }\n}\n",
        )
        .unwrap();
        patch_vodka_launcher_config_at(&lcfg, &cfg, &hw_rtx).unwrap();
        let lcfg_txt = std::fs::read_to_string(&lcfg).unwrap();
        assert!(lcfg_txt.contains("\"allowTearing\": true"), "{lcfg_txt}");
        assert!(lcfg_txt.contains("\"vsync\": false"), "{lcfg_txt}");
        assert!(lcfg_txt.contains("\"useMfgUnlocker\": false"), "{lcfg_txt}");

        // Separate DLSS 5 Neural preset disables F10 Frame Generation in INI (never locking env) + MFG Unlocker off
        let mut dlss5_cfg = BoostConfig::for_hardware(&hw_rtx);
        dlss5_cfg.apply_preset(crate::config::SmartPreset::Dlss5Neural, &hw_rtx);
        let dlss5_plan = build_switch_plan(&dlss5_cfg, &hw_rtx);
        assert!(dlss5_plan.iter().any(|(k, v)| *k == "LARP_DLSS_PRESET" && v == "m"));
        assert!(dlss5_plan.iter().any(|(k, v)| *k == "LARP_MFG_UNLOCKER" && v == "0"));
        assert!(!dlss5_plan.iter().any(|(k, _)| *k == "LARP_FRAME_GENERATION"));
        assert!(!dlss5_plan.iter().any(|(k, _)| *k == "LARP_REFLEX2"));
        assert!(!dlss5_plan.iter().any(|(k, _)| *k == "LARP_FRAME_GENERATOR"));
        let dlss5_set = dir.join("dlss5_settings.ini");
        sync_vodka_settings_ini_at(&dlss5_set, &dlss5_cfg, &hw_rtx).unwrap();
        let dlss5_ini = std::fs::read_to_string(&dlss5_set).unwrap();
        assert!(dlss5_ini.contains("frame_generation = off"), "{dlss5_ini}");
        assert!(dlss5_ini.contains("ray_reconstruction = off"), "{dlss5_ini}");
        assert!(dlss5_ini.contains("upscaler = dlss"), "{dlss5_ini}");

        // VODKA direct NGX Frame Warp (`dlss\nvngx_latewarp.dll` only without `sl.latewarp.dll`),
        // `settings.ini` `frame_warp = on`/`off` sync, `frame_warp_ahead`, `frame_warp_truekeys`,
        // and `reflex2_allow_fg` for patched `vodka-fw` builds.
        let vfw_dir = dir.join("VodkaNgx");
        std::fs::create_dir_all(vfw_dir.join("dlss")).unwrap();
        std::fs::create_dir_all(vfw_dir.join("streamline")).unwrap();
        std::fs::write(vfw_dir.join("vodka.exe"), b"MZ").unwrap();
        std::fs::write(vfw_dir.join("dlss").join("nvngx_dlss.dll"), b"MZ").unwrap();
        std::fs::write(vfw_dir.join("dlss").join("nvngx_latewarp.dll"), b"MZ").unwrap();
        std::fs::write(vfw_dir.join("streamline").join("sl.interposer.dll"), b"MZ").unwrap();
        std::fs::write(vfw_dir.join("streamline").join("sl.reflex.dll"), b"MZ").unwrap();
        std::fs::write(vfw_dir.join("streamline").join("sl.pcl.dll"), b"MZ").unwrap();
        let ngx_st = detect_nvidia_dlss_runtime(&vfw_dir);
        assert!(ngx_st.has_latewarp_dlls(), "dlss/nvngx_latewarp.dll alone must count ready on VODKA");
        assert_eq!(ngx_st.reflex2_status_badge(), "READY (NGX Latewarp)");
        assert!(log_text_advertises_latewarp("Overlay: NVIDIA Reflex 2 (NGX) active"));

        std::fs::write(vfw_dir.join("vodka-stock.exe"), b"MZ").unwrap();
        assert_eq!(detect_nvidia_dlss_runtime(&vfw_dir).reflex2_status_badge(), "READY (Latewarp + Host)");

        let vfw_set = vfw_dir.join("settings.ini");
        std::fs::write(&vfw_set, "upscaler = dlss\nframe_generation = 4x\n").unwrap();
        cfg.reflex_mode = ReflexMode::Reflex2FrameWarp;
        cfg.reflex2_draw_ahead_pct = 100;
        cfg.reflex2_truekeys = true;
        cfg.reflex2_allow_fg = true;
        cfg.mfg_unlocker = true;
        cfg.mark_vodka_sync(crate::config::VodkaSyncMask::REFLEX);
        sync_vodka_settings_ini_at(&vfw_set, &cfg, &hw_rtx).unwrap();
        let vfw_ini = std::fs::read_to_string(&vfw_set).unwrap();
        assert!(vfw_ini.contains("frame_warp = on"), "{vfw_ini}");
        assert!(vfw_ini.contains("frame_warp_ahead = 1.0"), "{vfw_ini}");
        assert!(vfw_ini.contains("frame_warp_truekeys = on"), "{vfw_ini}");
        assert!(vfw_ini.contains("frame_generation = 4x"), "reflex2_allow_fg must keep 4x FG:\n{vfw_ini}");

        let mut hw_ada = HardwareProfile::default();
        hw_ada.update_gpu_full(crate::config::DxgiGpuInfo {
            name: "NVIDIA GeForce RTX 4080".into(),
            vendor_id: 0x10DE,
            device_id: 0x2704,
            vram_mb: 16_384,
        });
        patch_vodka_launcher_config_at(&lcfg, &cfg, &hw_ada).unwrap();
        let lcfg_fg = std::fs::read_to_string(&lcfg).unwrap();
        assert!(lcfg_fg.contains("\"useMfgUnlocker\": true"), "{lcfg_fg}");

        cfg.reflex_mode = ReflexMode::Reflex1;
        sync_vodka_settings_ini_at(&vfw_set, &cfg, &hw_rtx).unwrap();
        let vfw_off = std::fs::read_to_string(&vfw_set).unwrap();
        assert!(vfw_off.contains("frame_warp = off"), "{vfw_off}");

        // Stock VODKA (no `vodka-stock.exe`) writes `frame_warp = on` without unknown `frame_warp_ahead`.
        let stock_dir = dir.join("VodkaStock");
        std::fs::create_dir_all(&stock_dir).unwrap();
        std::fs::write(stock_dir.join("vodka.exe"), b"MZ").unwrap();
        let stock_set = stock_dir.join("settings.ini");
        std::fs::write(
            &stock_set,
            "upscaler = dlss\nframe_warp_ahead = 0.7\nframe_warp_truekeys = on\n",
        )
        .unwrap();
        cfg.reflex_mode = ReflexMode::Reflex2FrameWarp;
        sync_vodka_settings_ini_at(&stock_set, &cfg, &hw_rtx).unwrap();
        let stock_ini = std::fs::read_to_string(&stock_set).unwrap();
        assert!(stock_ini.contains("frame_warp = on"), "{stock_ini}");
        assert!(!stock_ini.contains("frame_warp_ahead"), "{stock_ini}");
        assert!(!stock_ini.contains("frame_warp_truekeys"), "{stock_ini}");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn dlss5_stutter_guards_disable_vodka_ray_reconstruction_and_clamp_spin_wait() {
        let mut hw = HardwareProfile {
            logical_cpus: 12,
            total_ram_mb: 32_768,
            is_ryzen_or_amd_cpu: true,
            display_w: 2560,
            display_h: 1440,
            display_hz: 300,
            ..HardwareProfile::default()
        };
        hw.update_gpu_full(crate::config::DxgiGpuInfo {
            name: "NVIDIA GeForce RTX 5060 Ti".into(),
            vendor_id: 0x10DE,
            device_id: 0x2D04,
            vram_mb: 16_050,
        });

        // Even with legacy MaxRT/manual INI values (auto_vram_tuning=false, wait_spin_us=50,
        // alias_share=Dedicated, vodka_ray_reconstruction=true), DLSS 5 enforces safe clamps.
        let mut cfg = BoostConfig::for_hardware(&hw);
        cfg.reflex_mode = ReflexMode::Reflex1;
        cfg.dlss5_enabled = true;
        cfg.auto_vram_tuning = false;
        cfg.wait_spin_us = 50;
        cfg.dstorage_staging_mb = 128;
        cfg.alias_share = crate::config::AliasShareMode::Dedicated;
        cfg.vodka_ray_reconstruction = true;

        let plan = build_switch_plan(&cfg, &hw);
        assert!(plan.iter().any(|(k, v)| *k == "LARP_WAIT_SPIN_US" && v == "10"));
        assert!(plan.iter().any(|(k, v)| *k == "LARP_DSTORAGE_STAGING_MB" && v == "64"));
        assert!(!plan.iter().any(|(k, _)| *k == "LARP_ALIAS_SHARE"));

        let dir = std::env::temp_dir().join(format!("m0_vodka_dlss5_rr_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let set_path = dir.join("settings.ini");
        std::fs::write(&set_path, "[picture]\nray_reconstruction = on\n").unwrap();
        sync_vodka_settings_ini_at(&set_path, &cfg, &hw).unwrap();
        let txt = std::fs::read_to_string(&set_path).unwrap();
        assert!(txt.contains("ray_reconstruction = off"), "{txt}");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn dlss5_fg_enforces_game_side_streamline_fg_and_reflex_exclusion() {
        let mut hw = HardwareProfile {
            logical_cpus: 16,
            total_ram_mb: 32_768,
            display_w: 2560,
            display_h: 1440,
            display_hz: 144,
            ..HardwareProfile::default()
        };
        hw.update_gpu_full(crate::config::DxgiGpuInfo {
            name: "NVIDIA GeForce RTX 5060 Ti".into(),
            vendor_id: 0x10DE,
            device_id: 0x2D04,
            vram_mb: 16_050,
        });
        let mut cfg = BoostConfig::for_hardware(&hw);
        cfg.reflex_mode = ReflexMode::Reflex1;
        cfg.dlss5_enabled = true;
        cfg.dlss5_fg_mult = 2;
        cfg.mfg_unlocker = true;
        cfg.frame_generator_choice = crate::config::FrameGeneratorChoiceMode::Dlss;
        cfg.f10_picture_target = F10PictureTarget::KeepUserCurrent;

        let mut plan = build_switch_plan(&cfg, &hw);
        assert!(!plan.iter().any(|(k, _)| *k == "LARP_FRAME_GENERATION"));
        assert!(plan.iter().any(|(k, v)| *k == "LARP_REFLEX" && v == "0"));
        assert!(plan.iter().any(|(k, v)| *k == "LARP_MFG_UNLOCKER" && v == "0"));
        assert!(!plan.iter().any(|(k, _)| *k == "LARP_FRAME_GENERATOR"));

        apply_vodka_switch_plan_adjustments(&mut plan, &cfg, &hw);
        assert!(!plan.iter().any(|(k, _)| *k == "LARP_FRAME_GENERATION"));
        assert!(plan.iter().any(|(k, v)| *k == "LARP_REFLEX" && v == "0"));
        assert!(!plan.iter().any(|(k, _)| *k == "LARP_FRAME_GENERATOR"));

        // Verify settings.ini still enforces `frame_generation = off` on both Larp and VODKA.
        let tmp = std::env::temp_dir().join(format!("m0_dlss5_fg_ini_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let larp_ini = tmp.join("larp_settings.ini");
        std::fs::write(&larp_ini, "[picture]\nframe_generation = 2x\n").unwrap();
        sync_f10_settings_ini_at(&larp_ini, &cfg, &hw).unwrap();
        let larp_txt = std::fs::read_to_string(&larp_ini).unwrap();
        assert!(larp_txt.contains("frame_generation = off"), "{larp_txt}");

        let vodka_ini = tmp.join("vodka_settings.ini");
        std::fs::write(&vodka_ini, "frame_generation = 4x\n").unwrap();
        sync_vodka_settings_ini_at(&vodka_ini, &cfg, &hw).unwrap();
        let vodka_txt = std::fs::read_to_string(&vodka_ini).unwrap();
        assert!(vodka_txt.contains("frame_generation = off"), "{vodka_txt}");
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn vodka_extended_log_launcher_and_settings_cleanup_work() {
        let mut hw = HardwareProfile {
            logical_cpus: 12,
            total_ram_mb: 32_768,
            is_ryzen_or_amd_cpu: true,
            display_w: 2560,
            display_h: 1440,
            display_hz: 300,
            ..HardwareProfile::default()
        };
        hw.update_gpu_full(crate::config::DxgiGpuInfo {
            name: "NVIDIA GeForce RTX 5060 Ti".into(),
            vendor_id: 0x10DE,
            device_id: 0x2D04,
            vram_mb: 16_050,
        });
        let mut cfg = BoostConfig::for_hardware(&hw);

        // 1. Switch plan emits contention, trim, resolution, LARP_REFLEX_SLEEP=0, and disables
        //    LARP_DEFER_LISTS / LARP_SEND_AS_PREPARED on NVIDIA to prevent nvwgf2umx heap crashes.
        let mut plan = build_switch_plan(&cfg, &hw);
        apply_vodka_switch_plan_adjustments(&mut plan, &cfg, &hw);
        assert!(plan.iter().any(|(k, v)| *k == "LARP_OPT_FEED_UNLOCKED" && v == "0"));
        assert!(plan.iter().any(|(k, v)| *k == "LARP_DEFER_LISTS" && v == "0"));
        assert!(!plan.iter().any(|(k, _)| *k == "LARP_DRIVER_CACHE_TRIM"));
        assert!(plan.iter().any(|(k, v)| *k == "LARP_REFLEX_SLEEP" && v == "0"));
        assert!(plan.iter().any(|(k, v)| *k == "LARP_SEND_AS_PREPARED" && v == "0"));
        assert!(!plan.iter().any(|(k, _)| *k == "LARP_THIN_THREADS"));
        assert!(plan.iter().any(|(k, v)| *k == "LARP_RESOLUTION" && v == "2560x1440"));

        // 2. VODKA helper discovery finds dlss\nvngx_dlss.dll and launcher resolution.
        let dir = std::env::temp_dir().join(format!("m0_vodka_ext_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("dlss")).unwrap();
        std::fs::write(dir.join("dlss").join("nvngx_dlss.dll"), b"MZ").unwrap();
        std::fs::write(
            dir.join("launcher-config.json"),
            "{\n  \"launch\": {\n    \"resolution\": \"2560x1440\"\n  }\n}\n",
        )
        .unwrap();
        assert_eq!(resolve_vodka_dlss_dir(&dir), Some(dir.join("dlss")));
        assert_eq!(
            resolve_vodka_resolution_from_launcher_config(&dir).as_deref(),
            Some("2560x1440")
        );

        // 3. Passive KeepUserCurrent strips the 7 unknown/Larp-only keys while preserving manual frame_generation = 4x.
        //    First-boot / preset sync clamps 4x -> 2x and resets cull/hair/fur defaults.
        cfg.reflex_mode = ReflexMode::Reflex1;
        let set_path = dir.join("settings.ini");
        std::fs::write(
            &set_path,
            "[picture]\nframe_generation = 4x\nresolution = 3840x2160\nweather_fix = on\nfilm_grain = off\n[untested]\ntexture_level_bias = -0.5\ntexture_upgrades_a_frame = 20\nobject_detail_distance = 0.75\n[layer]\nkeep_graphics_pipelines = default\n",
        )
        .unwrap();
        sync_vodka_settings_ini_at(&set_path, &cfg, &hw).unwrap();
        let out_passive = std::fs::read_to_string(&set_path).unwrap();
        assert!(out_passive.contains("frame_generation = 4x"), "passive KeepUserCurrent must preserve 4x FG:\n{out_passive}");
        for bad in [
            "resolution =",
            "weather_fix =",
            "film_grain =",
            "texture_level_bias =",
            "texture_upgrades_a_frame =",
            "object_detail_distance =",
            "keep_graphics_pipelines =",
        ] {
            assert!(!out_passive.contains(bad), "unexpected key {bad} in:\n{out_passive}");
        }

        cfg.mark_vodka_sync(crate::config::VodkaSyncMask::ALL);
        sync_vodka_settings_ini_at(&set_path, &cfg, &hw).unwrap();
        let out = std::fs::read_to_string(&set_path).unwrap();
        assert!(out.contains("frame_generation = 2x"), "{out}");
        assert!(out.contains("small_cull_threshold = default"), "{out}");

        // 4. VODKA v0.7.6+ scheduler detection keeps LARP_DEFER_LISTS=0 / LARP_SEND_AS_PREPARED=0
        //    and omits LARP_THIN_THREADS on NVIDIA while preserving inflate cache + DStorage priority.
        //    Non-NVIDIA 6C/12T systems continue unlocking LARP_DEFER_LISTS=1 + LARP_THIN_THREADS=4.
        std::fs::write(
            dir.join("CHANGELOG.md"),
            "## 0.7.6 - Driving texture streaming & freeze fix\neliminate `LARP_DEFER_LISTS=0` workarounds\n",
        )
        .unwrap();
        assert!(vodka_has_v076_scheduler(&dir));
        let mut plan_v076 = build_switch_plan(&cfg, &hw);
        apply_vodka_switch_plan_adjustments_at(&mut plan_v076, &cfg, &hw, &dir);
        assert!(plan_v076.iter().any(|(k, v)| *k == "LARP_DEFER_LISTS" && v == "0"));
        assert!(plan_v076.iter().any(|(k, v)| *k == "LARP_SEND_AS_PREPARED" && v == "0"));
        assert!(!plan_v076.iter().any(|(k, _)| *k == "LARP_THIN_THREADS"));
        assert!(plan_v076.iter().any(|(k, v)| *k == "LARP_OPT_FEED_UNLOCKED" && v == "0"));
        assert!(plan_v076.iter().any(|(k, v)| *k == "LARP_INFLATE_CACHE_MB" && v == "512"));
        assert!(plan_v076.iter().any(|(k, v)| *k == "LARP_DSTORAGE_PRIORITY" && v == "match"));

        let mut hw_amd = hw.clone();
        hw_amd.is_nvidia = false;
        hw_amd.is_amd = true;
        let amd_v076 = vodka_v076_scheduler_tuning(&hw_amd, false, true);
        assert!(amd_v076.iter().any(|(k, v)| *k == "LARP_DEFER_LISTS" && v == "1"));
        assert!(amd_v076.iter().any(|(k, v)| *k == "LARP_THIN_THREADS" && v == "4"));
        assert!(amd_v076.iter().any(|(k, v)| *k == "LARP_INFLATE_CACHE_MB" && v == "512"));

        // 5. VODKA v0.9.0+ / v1.x detection & v0.8.1 negative check.
        let v090_dir = dir.join("v090");
        std::fs::create_dir_all(&v090_dir).unwrap();
        std::fs::write(v090_dir.join("CHANGELOG.md"), "## 0.9.0 - Smooth frame pacing\n").unwrap();
        assert!(vodka_has_v076_scheduler(&v090_dir));
        assert!(vodka_has_v090_runtime(&v090_dir));

        let v100_dir = dir.join("v100");
        std::fs::create_dir_all(&v100_dir).unwrap();
        std::fs::write(v100_dir.join("CHANGELOG.md"), "## 1.0.0 - Stable\n").unwrap();
        assert!(vodka_has_v076_scheduler(&v100_dir));
        assert!(vodka_has_v090_runtime(&v100_dir));

        let v081_dir = dir.join("v081");
        std::fs::create_dir_all(&v081_dir).unwrap();
        std::fs::write(v081_dir.join("CHANGELOG.md"), "## 0.8.1 - Prior release\n").unwrap();
        assert!(vodka_has_v076_scheduler(&v081_dir));
        assert!(!vodka_has_v090_runtime(&v081_dir));

        // 6. VODKA ultra_rt_visuals scrubs stale anisotropy and preserves v0.9.0 live keys.
        let v090_ini = dir.join("v090_settings.ini");
        std::fs::write(
            &v090_ini,
            "upscaler = dlss\nanisotropy = 16x\nframe_pacing = on\ncolor_filter = 50%\nneural_rendering_style = photoreal\nrain_fix = on\n",
        )
        .unwrap();
        let mut ultra_cfg = crate::config::BoostConfig::for_hardware(&hw);
        ultra_cfg.ultra_rt_visuals = true;
        ultra_cfg.mark_vodka_sync(crate::config::VodkaSyncMask::ALL);
        sync_vodka_settings_ini_at(&v090_ini, &ultra_cfg, &hw).unwrap();
        let v090_out = std::fs::read_to_string(&v090_ini).unwrap();
        assert!(!v090_out.contains("anisotropy"), "stale anisotropy must be scrubbed: {v090_out}");
        assert!(v090_out.contains("frame_pacing = on"), "{v090_out}");
        assert!(v090_out.contains("color_filter = 50%"), "{v090_out}");
        assert!(v090_out.contains("neural_rendering_style = photoreal"), "{v090_out}");
        assert!(v090_out.contains("rain_fix = on"), "{v090_out}");
        assert!(amd_v076.iter().any(|(k, v)| *k == "LARP_DSTORAGE_PRIORITY" && v == "match"));
        assert!(out.contains("hair_simulation_quality = default"), "{out}");
        assert!(out.contains("fur_display_quality = default"), "{out}");
        assert!(!out.contains("[layer]"), "{out}");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn larp_auto_tune_preserves_high_res_texture_streaming_defaults() {
        let dir = std::env::temp_dir().join(format!("m0_larp_tex_stream_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let set_path = dir.join("data").join("7952987A").join("settings.ini");
        let opt_path = dir.join("options.ini");
        std::fs::create_dir_all(set_path.parent().unwrap()).unwrap();

        let gpus = [
            ("NVIDIA GeForce RTX 3060 Ti", 0x10DEu32, 0x2486u32, 8_192u32),
            ("NVIDIA GeForce RTX 4070", 0x10DE, 0x2786, 12_288),
            ("NVIDIA GeForce RTX 5060 Ti", 0x10DE, 0x2D04, 16_300),
            ("AMD Radeon RX 6700 XT", 0x1002, 0x73DF, 12_288),
            ("AMD Radeon RX 9070 XT", 0x1002, 0x7550, 16_384),
        ];
        for (name, vid, did, vram) in gpus {
            let mut hw = HardwareProfile {
                logical_cpus: 12,
                total_ram_mb: 32_768,
                display_w: 2560,
                display_h: 1440,
                display_hz: 144,
                ..HardwareProfile::default()
            };
            hw.update_gpu_full(crate::config::DxgiGpuInfo {
                name: name.into(),
                vendor_id: vid,
                device_id: did,
                vram_mb: vram,
            });
            // Simulate upgrading from an older M0Config.ini that had low stream_budget / kept_mips
            let mut cfg = BoostConfig::for_hardware(&hw);
            cfg.apply_preset(SmartPreset::SeriesXBalanced, &hw);
            cfg.auto_vram_tuning = true;
            cfg.stream_budget_mb = 2500;
            cfg.kept_mips_mb = 512;
            cfg.alias_share = crate::config::AliasShareMode::Shared;

            // Pre-populate stale low-budget Larp options.ini
            std::fs::write(
                &opt_path,
                "frame_rate = 60\r\nstream_budget = 2500\r\nkept_mips_mb = 512\r\nalias_share = 1\r\n",
            )
            .unwrap();
            sync_options_ini_at(&opt_path, &cfg, &hw).unwrap();
            let opt_out = std::fs::read_to_string(&opt_path).unwrap();
            assert!(
                opt_out.contains("stream_budget = default"),
                "{name} must heal stream_budget back to default:\n{opt_out}"
            );
            assert!(
                opt_out.contains("kept_mips_mb = default"),
                "{name} must heal kept_mips_mb back to default:\n{opt_out}"
            );
            assert!(
                !opt_out.contains("alias_share = 1"),
                "{name} must NOT force alias_share = 1:\n{opt_out}"
            );

            let plan = build_switch_plan(&cfg, &hw);
            assert!(
                !plan.iter().any(|(k, _)| *k == "LARP_KEPT_MIPS_MB"),
                "{name} must NOT cap LARP_KEPT_MIPS_MB"
            );
            assert!(
                !plan.iter().any(|(k, v)| *k == "LARP_ALIAS_SHARE" && v == "1"),
                "{name} must NOT force LARP_ALIAS_SHARE=1"
            );
            assert!(
                !plan.iter().any(|(k, _)| *k == "LARP_RESIDENCY_ALIAS_POOL"),
                "{name} must NOT force LARP_RESIDENCY_ALIAS_POOL=1"
            );

            sync_f10_settings_ini_at(&set_path, &cfg, &hw).unwrap();
            let set_out = std::fs::read_to_string(&set_path).unwrap();
            assert!(
                set_out.contains("texture_detail = full"),
                "{name} must keep texture_detail = full:\n{set_out}"
            );
            if vram < 14_500 || hw.is_amd {
                assert!(
                    set_out.contains("texture_level_bias = default"),
                    "{name} must NOT force negative mip bias on <=12GB or AMD:\n{set_out}"
                );
            }
        }

        // Entry (< 6 GB) GPUs still receive protective low-VRAM bounds.
        let mut hw_entry = HardwareProfile::default();
        hw_entry.update_gpu_full(crate::config::DxgiGpuInfo {
            name: "NVIDIA GeForce RTX 2060".into(),
            vendor_id: 0x10DE,
            device_id: 0x1F08,
            vram_mb: 6_144,
        });
        assert_eq!(hw_entry.recommended_stream_budget_mb(), 2000);
        assert_eq!(hw_entry.recommended_kept_mips_mb(), 512);
        assert_eq!(
            hw_entry.recommended_alias_share(),
            crate::config::AliasShareMode::Shared
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn launcher_processes_are_excluded_from_vodka_and_larp_detection() {
        assert!(is_launcher_exe_name("vodka-launcher.exe"));
        assert!(is_launcher_exe_name("VODKA-LAUNCHER.EXE"));
        assert!(is_launcher_exe_name("larp-launcher.exe"));
        assert!(is_launcher_exe_name("M0-Vodka-Booster.exe"));
        assert!(!is_launcher_exe_name("vodka.exe"));
        assert!(!is_launcher_exe_name("larp.exe"));
        assert!(!is_launcher_exe_name("game_scarlett_master.exe"));

        assert!(!is_vodka_exe_name("vodka-launcher.exe"));
        assert!(!is_larp_exe_name("vodka-launcher.exe"));
        assert!(!is_larp_exe_name("larp-launcher.exe"));
        assert!(is_vodka_exe_name("vodka.exe"));
        assert!(is_larp_exe_name("vodka.exe"));
        assert!(is_larp_exe_name("larp.exe"));

        // VODKA Continued, LarpCity launcher, and Mandy (leonida.exe)
        assert!(is_launcher_exe_name("vodka-continued-launcher.exe"));
        assert!(!is_vodka_exe_name("vodka-continued-launcher.exe"));
        assert!(!is_larp_exe_name("vodka-continued-launcher.exe"));
        assert!(is_vodka_exe_name("vodka-continued.exe"));
        assert!(is_larp_exe_name("vodka-continued.exe"));
        assert!(is_vodka_exe_name("vodka-native.exe"));
        assert!(is_launcher_exe_name("larpcity-launcher.exe"));
        assert!(!is_larp_exe_name("larpcity-launcher.exe"));
        assert!(is_mandy_exe_name("leonida.exe"));
        assert!(is_mandy_exe_name("leonida-native.exe"));
        assert!(is_larp_exe_name("leonida.exe"));
        assert!(is_launcher_exe_name("mandy-launcher.exe"));
        assert!(!is_mandy_exe_name("mandy-launcher.exe"));
    }

    #[test]
    fn vodka_flat_settings_ini_strips_section_headers_dedups_and_avoids_dlss5_reflex_boost() {
        let dir = std::env::temp_dir().join(format!("m0_vodka_flat_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let set_path = dir.join("settings.ini");

        let mut hw = HardwareProfile {
            logical_cpus: 12,
            total_ram_mb: 32_768,
            display_w: 2560,
            display_h: 1440,
            display_hz: 300,
            ..HardwareProfile::default()
        };
        hw.update_gpu_full(crate::config::DxgiGpuInfo {
            name: "NVIDIA GeForce RTX 5060 Ti".into(),
            vendor_id: 0x10DE,
            device_id: 0x2D04,
            vram_mb: 16_300,
        });

        let mut cfg = BoostConfig::for_hardware(&hw);
        cfg.apply_preset(SmartPreset::Dlss5Neural, &hw);

        // Pre-populate with legacy section headers + duplicate keys + reflex=boost.
        std::fs::write(
            &set_path,
            "upscaler_sharpening = 0\nreflex = boost\n[picture]\nframe_generation = 4x\nupscaler_sharpening = 0.3\n[untested]\ndesired_fps = default\n[picture]\nreflex = boost\n",
        )
        .unwrap();

        sync_vodka_settings_ini_at(&set_path, &cfg, &hw).unwrap();
        let out = std::fs::read_to_string(&set_path).unwrap();
        assert!(
            !out.lines().any(|l| l.trim().starts_with('[')),
            "VODKA settings.ini must contain zero [section] headers:\n{out}"
        );
        assert_eq!(
            out.lines()
                .filter(|l| l.trim_start().to_ascii_lowercase().starts_with("reflex"))
                .count(),
            1,
            "expected deduplicated single reflex line:\n{out}"
        );
        assert!(
            out.contains("reflex = off"),
            "DLSS 5 FG must avoid reflex=boost:\n{out}"
        );

        // DLSS 5 NR-only (dlss5_fg_mult = 0) demotes reflex=boost to reflex=on cleanly.
        cfg.dlss5_fg_mult = 0;
        sync_vodka_settings_ini_at(&set_path, &cfg, &hw).unwrap();
        let nr_out = std::fs::read_to_string(&set_path).unwrap();
        assert!(
            nr_out.contains("reflex = on"),
            "DLSS 5 NR-only must demote reflex=boost to reflex=on:\n{nr_out}"
        );

        // set_larp_f10_framegen_off_at must NOT inject [picture] into flat VODKA settings.ini!
        let flat_path = dir.join("settings_flat.ini");
        std::fs::write(&flat_path, "frame_generation = 2x\nreflex = on\n").unwrap();
        set_larp_f10_framegen_off_at(&flat_path).unwrap();
        let flat_out = std::fs::read_to_string(&flat_path).unwrap();
        assert!(!flat_out.contains("[picture]"), "{flat_out}");
        assert!(flat_out.contains("frame_generation = off"), "{flat_out}");

        // Turning rs_anti_blur=false & neural_clarity=Off clears sticky screen effects and
        // sticky upscaler_sharpening = 0 cleanly back to default!
        cfg.f10_picture_target = F10PictureTarget::KeepUserCurrent;
        cfg.rs_anti_blur = false;
        cfg.neural_clarity = crate::config::NeuralClarityMode::Off;
        cfg.dlss5_fg_mult = 0;
        let sticky_path = dir.join("settings_sticky.ini");
        std::fs::write(
            &sticky_path,
            "upscaler_sharpening = 0\nmotion_blur = off\nmotion_blur_limit = 4\nmotion_blur_scale = 0.25\ndepth_of_field = off\nvignette = off\naim_vignette = off\ndark_edges = off\nheat_haze = off\n",
        )
        .unwrap();
        sync_vodka_settings_ini_at(&sticky_path, &cfg, &hw).unwrap();
        let unstick = std::fs::read_to_string(&sticky_path).unwrap();
        for key in [
            "upscaler_sharpening = default",
            "motion_blur = default",
            "motion_blur_limit = default",
            "motion_blur_scale = default",
            "depth_of_field = default",
            "vignette = default",
            "aim_vignette = default",
            "dark_edges = default",
            "heat_haze = default",
        ] {
            assert!(unstick.contains(key), "missing {key} in:\n{unstick}");
        }

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn keep_user_current_preserves_vodka_f10_and_launcher_prefs_and_uses_valid_values() {
        let dir = std::env::temp_dir().join(format!("m0_vodka_noclobber_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let mut hw = HardwareProfile {
            logical_cpus: 12,
            total_ram_mb: 32_768,
            is_ryzen_or_amd_cpu: true,
            display_w: 2560,
            display_h: 1440,
            display_hz: 144,
            ..HardwareProfile::default()
        };
        hw.update_gpu_full(crate::config::DxgiGpuInfo {
            name: "NVIDIA GeForce RTX 5060 Ti".into(),
            vendor_id: 0x10DE,
            device_id: 0x2D04,
            vram_mb: 16_300,
        });

        let mut cfg = BoostConfig::for_hardware(&hw);
        cfg.rs_anti_blur = false;
        cfg.vodka_ray_reconstruction = false;
        cfg.dlss5_enabled = false;
        cfg.reflex_mode = ReflexMode::Reflex1;
        cfg.f10_picture_target = F10PictureTarget::KeepUserCurrent;
        cfg.clear_vodka_sync();

        // 1. Passive KeepUserCurrent (VodkaSyncMask::NONE) must leave all user F10 settings untouched.
        let set_path = dir.join("settings.ini");
        let user_ini = "\
upscaler = dlss
upscaler_sharpening = 0.4
upscaler_sharpener = nis
ray_reconstruction = on
frame_generation = 4x
reflex = boost
motion_blur = off
motion_blur_limit = 4
motion_blur_scale = 0.25
depth_of_field = off
vignette = off
aim_vignette = off
dark_edges = off
heat_haze = off
draw_scale = 70%
crowd_density = 65%
traffic_density = 75%
small_cull_threshold = 0.5
hair_simulation_quality = high
fur_display_quality = high
";
        std::fs::write(&set_path, user_ini).unwrap();
        sync_vodka_settings_ini_at(&set_path, &cfg, &hw).unwrap();
        let after_passive = std::fs::read_to_string(&set_path).unwrap();
        for expected in [
            "upscaler_sharpening = 0.4",
            "upscaler_sharpener = nis",
            "ray_reconstruction = on",
            "frame_generation = 4x",
            "reflex = boost",
            "motion_blur = off",
            "depth_of_field = off",
            "draw_scale = 70%",
            "crowd_density = 65%",
            "traffic_density = 75%",
            "small_cull_threshold = 0.5",
            "hair_simulation_quality = high",
            "fur_display_quality = high",
        ] {
            assert!(after_passive.contains(expected), "clobbered {expected}:\n{after_passive}");
        }

        // 2. Enabling neural_clarity writes valid `upscaler_sharpening = off` (NEVER `= 0`),
        //    and ReflexMode::Off writes `reflex = off` even when dlss5_enabled is false, without touching ray_reconstruction.
        cfg.neural_clarity = crate::config::NeuralClarityMode::Natural;
        cfg.reflex_mode = ReflexMode::Off;
        cfg.mark_vodka_sync(
            crate::config::VodkaSyncMask::SHARPENING
                .union(crate::config::VodkaSyncMask::REFLEX),
        );
        sync_vodka_settings_ini_at(&set_path, &cfg, &hw).unwrap();
        let after_toggle = std::fs::read_to_string(&set_path).unwrap();
        assert!(after_toggle.contains("upscaler_sharpening = off"), "{after_toggle}");
        assert!(!after_toggle.contains("upscaler_sharpening = 0"), "{after_toggle}");
        assert!(after_toggle.contains("reflex = off"), "{after_toggle}");
        assert!(after_toggle.contains("ray_reconstruction = on"), "{after_toggle}");
        assert!(after_toggle.contains("frame_generation = 4x"), "{after_toggle}");

        // 3. Passive KeepUserCurrent preserves valid user VODKA launcher-config.json preferences.
        cfg.clear_vodka_sync();
        let lcfg_path = dir.join("launcher-config.json");
        let user_lcfg = r#"{
  "launch": {
    "cardBudget": 10240,
    "keptMipsMb": 1024,
    "dlssPreset": "K",
    "subrenderWorkers": 7,
    "dstorageCacheGb": 256,
    "allowTearing": false,
    "vsync": true,
    "asyncCompute": true,
    "hidePipelineBanner": true,
    "weatherFix": false,
    "dsTriggers": false,
    "perfOverlay": true,
    "useMfgUnlocker": true
  }
}"#;
        std::fs::write(&lcfg_path, user_lcfg).unwrap();
        let passive_lcfg_changed = patch_vodka_launcher_config_at(&lcfg_path, &cfg, &hw).unwrap();
        assert_eq!(passive_lcfg_changed, 0);

        // 4. Toggling ONLY perfOverlay modifies only perfOverlay without touching vsync / dlssPreset / workers.
        cfg.larp_perf_overlay_boot = false;
        cfg.mark_vodka_sync(crate::config::VodkaSyncMask::LAUNCHER_PERF);
        let perf_changed = patch_vodka_launcher_config_at(&lcfg_path, &cfg, &hw).unwrap();
        assert_eq!(perf_changed, 1);
        let after_perf = std::fs::read_to_string(&lcfg_path).unwrap();
        assert!(after_perf.contains("\"perfOverlay\": false"), "{after_perf}");
        assert!(after_perf.contains("\"vsync\": true"), "{after_perf}");
        assert!(after_perf.contains("\"dlssPreset\": \"K\""), "{after_perf}");
        assert!(after_perf.contains("\"subrenderWorkers\": 7"), "{after_perf}");
        assert!(after_perf.contains("\"asyncCompute\": true"), "{after_perf}");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn phase_a_loader_safe_boot_flags_parse_and_resolve_cleanly() {
        let def = PhaseABootFlags::default();
        assert!(!def.mod_menu_only);
        assert!(def.inject_enabled);
        assert_eq!(def.display_mode, crate::config::DisplayModeOpt::Borderless);
        assert_eq!(def.display_mode.env_val(), "borderless");

        let custom = PhaseABootFlags::parse_ini(
            "[UI]\nmod_menu_only=1\n[LarpEngine]\ninject_enabled=1\n[VisualsAndQoL]\ndisplay_mode=fullscreen\nhdr_enabled=1\n",
        );
        assert!(custom.mod_menu_only);
        assert!(custom.inject_enabled);
        assert!(custom.hdr_enabled);
        assert_eq!(
            custom.display_mode,
            crate::config::DisplayModeOpt::Fullscreen
        );

        let dir = std::env::temp_dir().join(format!("m0_phase_a_stuff_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let bin_dir = dir.join("bin");
        std::fs::create_dir_all(&bin_dir).unwrap();
        assert_eq!(
            resolve_stuff_dir_for_dll_dir(Some(&bin_dir)),
            Some(dir.join("M0ModMenu"))
        );
        std::fs::write(bin_dir.join("M0Config.ini"), "mod_menu_only=0\r\n").unwrap();
        assert_eq!(
            resolve_stuff_dir_for_dll_dir(Some(&bin_dir)),
            Some(bin_dir.clone())
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn bogdy_nvidia_exe_detection_switch_translation_and_settings_sync() {
        assert!(is_bogdy_exe_name("victory-amd.exe"));
        assert!(is_larp_exe_name("victory-amd.exe"));
        assert!(!is_bogdy_exe_name("VIctory-Bogdy-Launcher.exe"));
        assert!(is_launcher_exe_name("VIctory-Bogdy-Launcher.exe"));
        assert!(is_launcher_exe_name("VIctory-Bogdy-nvidia-Launcher.exe"));
        assert!(is_launcher_exe_name("M0-VictoryBogdy-NVIDIA.exe"));

        assert_eq!(
            larp_key_to_bogdy_key("LARP_DSP_REVERB", "0", true),
            Some(("BOGDY_REVERB_BYPASS", "1".into()))
        );
        assert_eq!(
            larp_key_to_bogdy_key("LARP_STRETCH", "1", true),
            Some(("BOGDY_BORDERLESS_STRETCH", "1".into()))
        );
        assert_eq!(
            larp_key_to_bogdy_key("LARP_FRAME_GENERATOR", "dlss", true),
            Some(("BOGDY_FRAME_GENERATOR", "fsr".into()))
        );
        assert_eq!(
            larp_key_to_bogdy_key("LARP_FRAME_GENERATOR", "dlss", false),
            Some(("BOGDY_FRAME_GENERATOR", "dlss".into()))
        );
        assert_eq!(larp_key_to_bogdy_key("LARP_TRAINER", "1", true), None);

        let dir = std::env::temp_dir().join(format!("m0_bogdy_nv_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let ver_dir = dir.join("v2.5.0");
        std::fs::create_dir_all(ver_dir.join("dlss")).unwrap();
        std::fs::write(ver_dir.join("dlss").join("nvngx_dlss.dll"), b"MZ").unwrap();

        let mut hw = HardwareProfile::default();
        hw.update_gpu_full(crate::config::DxgiGpuInfo {
            name: "NVIDIA GeForce RTX 5060 Ti".into(),
            vendor_id: 0x10DE,
            device_id: 0x2D04,
            vram_mb: 16_311,
        });
        hw.logical_cpus = 12;
        hw.total_ram_mb = 32_768;

        let mut cfg = BoostConfig::for_hardware(&hw);
        // Default mode: VODKA-parity NVIDIA Streamline DLSS FG (clean 6-DLL `streamline-nv`)
        assert!(!cfg.bogdy_streamline_shield);
        let nv_sl = resolve_bogdy_vodka_streamline_dir(&ver_dir);
        std::fs::create_dir_all(&nv_sl).unwrap();
        std::fs::write(nv_sl.join("sl.interposer.dll"), b"MZ").unwrap();

        let base_nv = build_switch_plan(&cfg, &hw);
        let nv_plan = apply_bogdy_nvidia_switch_plan_adjustments_at(&base_nv, &cfg, &hw, &ver_dir);
        let get_nv = |k: &str| -> Option<&str> {
            nv_plan
                .iter()
                .find(|(ek, _)| *ek == k)
                .map(|(_, v)| v.as_str())
        };
        assert!(
            get_nv("BOGDY_STREAMLINE_DIR")
                .is_some_and(|p| p.to_ascii_lowercase().contains("streamline-nv")),
            "VODKA DLSS FG mode must point BOGDY_STREAMLINE_DIR to M0ModMenu\\streamline-nv"
        );
        assert_eq!(get_nv("BOGDY_NO_TEARING"), Some("0"));
        assert_eq!(get_nv("BOGDY_FG_PACE_MADE"), Some("1"));
        assert_eq!(get_nv("BOGDY_FG_EVEN_START"), Some("1"));
        assert_eq!(get_nv("BOGDY_MFG_STREAMLINE_MOST"), Some("1"));
        assert_eq!(get_nv("BOGDY_VSYNC"), Some("0"));

        let ini_nv_path = dir.join("settings_nv.ini");
        sync_bogdy_settings_ini_at(&ini_nv_path, &cfg, &hw).unwrap();
        let ini_nv_txt = std::fs::read_to_string(&ini_nv_path).unwrap();
        assert!(ini_nv_txt.contains("frame_generator = dlss"), "{ini_nv_txt}");
        assert!(ini_nv_txt.contains("frame_generation = 2x"), "{ini_nv_txt}");
        assert!(ini_nv_txt.contains("reflex = boost"), "{ini_nv_txt}");

        // Fallback mode: Streamline Shield ON redirects to no-streamline & fsr/off
        cfg.bogdy_streamline_shield = true;
        let base = build_switch_plan(&cfg, &hw);
        let bogdy_plan = apply_bogdy_nvidia_switch_plan_adjustments_at(&base, &cfg, &hw, &ver_dir);

        let get = |k: &str| -> Option<&str> {
            bogdy_plan
                .iter()
                .find(|(ek, _)| *ek == k)
                .map(|(_, v)| v.as_str())
        };
        assert_eq!(get("BOGDY_GPU_VENDOR"), Some("NVIDIA"));
        assert_eq!(get("BOGDY_SWAPCHAIN_WINDOW"), Some("0"));
        assert_eq!(get("BOGDY_NV_DLSSG_RELEASE_WHEN_OFF"), Some("1"));
        assert_eq!(get("BOGDY_NV_RESIDENCY_PRIORITY"), Some("1"));
        assert_eq!(get("BOGDY_SUBRENDER_WORKERS"), Some("5"));
        assert_eq!(get("BOGDY_KEPT_MIPS_MB"), Some("2048"));
        assert_eq!(get("BOGDY_FSR_FG_PROXY"), Some("0"));
        assert!(
            get("BOGDY_STREAMLINE_DIR")
                .is_some_and(|p| p.to_ascii_lowercase().contains("no-streamline")),
            "Streamline shield must redirect BOGDY_STREAMLINE_DIR to no-streamline"
        );
        assert!(bogdy_plan.iter().all(|(k, _)| k.starts_with("BOGDY_")));

        let ini_path = dir.join("settings.ini");
        sync_bogdy_settings_ini_at(&ini_path, &cfg, &hw).unwrap();
        let ini_txt = std::fs::read_to_string(&ini_path).unwrap();
        assert!(ini_txt.contains("display_mode = borderless"), "{ini_txt}");
        assert!(ini_txt.contains("upscaler = dlss"), "{ini_txt}");
        assert!(ini_txt.contains("frame_generator = fsr"), "{ini_txt}");
        assert!(ini_txt.contains("frame_generation = off"), "{ini_txt}");
        assert!(ini_txt.contains("scaling_mode = default"), "{ini_txt}");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn max_visuals_rt_syncs_vodka_and_bogdy_ultra_gi_reflections_mip_bias() {
        let dir = std::env::temp_dir().join(format!("m0_inj_ultra_rt_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let mut hw = HardwareProfile {
            logical_cpus: 12,
            total_ram_mb: 32_768,
            display_w: 2560,
            display_h: 1440,
            display_hz: 165,
            ..HardwareProfile::default()
        };
        hw.update_gpu_full(crate::config::DxgiGpuInfo {
            name: "NVIDIA GeForce RTX 5060 Ti".into(),
            vendor_id: 0x10DE,
            device_id: 0x2D04,
            vram_mb: 16_384,
        });

        let mut cfg = BoostConfig::for_hardware(&hw);
        cfg.apply_preset(crate::config::SmartPreset::MaxVisualsRt, &hw);
        cfg.bogdy_streamline_shield = false;

        let vodka_ini = dir.join("vodka_settings.ini");
        sync_vodka_settings_ini_at(&vodka_ini, &cfg, &hw).unwrap();
        let v_ini_txt = std::fs::read_to_string(&vodka_ini).unwrap();
        assert!(v_ini_txt.contains("global_illumination_quality = ultra"), "{v_ini_txt}");
        assert!(v_ini_txt.contains("reflection_quality = ultra"), "{v_ini_txt}");
        assert!(v_ini_txt.contains("neural_rendering = on"), "{v_ini_txt}");
        assert!(v_ini_txt.contains("ray_reconstruction = on"), "{v_ini_txt}");
        assert!(v_ini_txt.contains("texture_detail = full"), "{v_ini_txt}");
        assert!(v_ini_txt.contains("upscaler_sharpener = rcas"), "{v_ini_txt}");
        assert!(v_ini_txt.contains("upscaler_sharpening = 0.3"), "{v_ini_txt}");

        let lcfg = dir.join("launcher-config.json");
        std::fs::write(
            &lcfg,
            "{\"launch\":{\"console\":\"series-x\",\"resolution\":\"2560x1440\",\"rt\":\"off\",\"mipBias\":0,\"dlssPreset\":\"K\",\"allowTearing\":true,\"vsync\":false}}\n",
        )
        .unwrap();
        patch_vodka_launcher_config_at(&lcfg, &cfg, &hw).unwrap();
        let lcfg_txt = std::fs::read_to_string(&lcfg).unwrap();
        assert!(lcfg_txt.contains("\"rt\":\"hardware\""), "{lcfg_txt}");
        assert!(lcfg_txt.contains("\"mipBias\":-0.5"), "{lcfg_txt}");
        assert!(lcfg_txt.contains("\"dlssPreset\":\"M\""), "{lcfg_txt}");

        let bogdy_ini = dir.join("bogdy_settings.ini");
        // Seed legacy stray [picture] keys and 4x FG to test scrubbing and TDR 2x cap on 16 GB RTX.
        std::fs::write(
            &bogdy_ini,
            "[picture]\nframe_generation = 4x\nglobal_illumination_quality = ultra\nreflection_quality = ultra\nmanual_mip_bias = -0.5\n[untested]\nglobal_illumination_quality = default\nreflection_quality = default\nmanual_mip_bias = default\n",
        )
        .unwrap();
        sync_bogdy_settings_ini_at(&bogdy_ini, &cfg, &hw).unwrap();
        let b_ini_txt = std::fs::read_to_string(&bogdy_ini).unwrap();
        let (pic_sec, unt_sec) = b_ini_txt
            .split_once("[untested]")
            .expect("Bogdy settings.ini must contain [untested] section");
        assert!(!pic_sec.contains("global_illumination_quality"), "{pic_sec}");
        assert!(!pic_sec.contains("reflection_quality"), "{pic_sec}");
        assert!(!pic_sec.contains("manual_mip_bias"), "{pic_sec}");
        assert!(pic_sec.contains("neural_rendering = on"), "{pic_sec}");
        assert!(pic_sec.contains("texture_detail = full"), "{pic_sec}");
        assert!(pic_sec.contains("upscaler_sharpening = 0.3"), "{pic_sec}");
        assert!(pic_sec.contains("frame_generator = dlss"), "{pic_sec}");
        assert!(pic_sec.contains("frame_generation = 2x"), "16GB RTX must clamp Ultra RT FG to 2x: {pic_sec}");

        assert!(unt_sec.contains("global_illumination_quality = ultra"), "{unt_sec}");
        assert!(unt_sec.contains("reflection_quality = ultra"), "{unt_sec}");
        assert!(unt_sec.contains("lighting_quality = ultra"), "{unt_sec}");
        assert!(unt_sec.contains("volumetrics_quality = ultra"), "{unt_sec}");
        assert!(unt_sec.contains("pom_quality = ultra"), "{unt_sec}");
        assert!(unt_sec.contains("lod_scale = 1.5"), "{unt_sec}");
        assert!(unt_sec.contains("manual_mip_bias = -0.5"), "{unt_sec}");

        let base_plan = build_switch_plan(&cfg, &hw);
        assert!(base_plan.contains(&("LARP_MIP_BIAS", "-0.5".into())));
        let bogdy_plan = apply_bogdy_nvidia_switch_plan_adjustments_at(&base_plan, &cfg, &hw, &dir);
        assert!(bogdy_plan.contains(&("BOGDY_MIP_BIAS", "-0.5".into())));
        assert!(bogdy_plan.contains(&("BOGDY_HOST_NVIDIA", "1".into())));
        assert!(bogdy_plan.contains(&("BOGDY_F16_NATIVE", "1".into())));
        assert!(bogdy_plan.contains(&("BOGDY_GPU_UPLOAD", "1".into())));
        assert!(bogdy_plan.contains(&("BOGDY_NV_PRELOAD_L3", "1".into())));
        assert!(bogdy_plan.contains(&("BOGDY_NV_HOLD_FREED_VIEWS", "1".into())));
        assert!(bogdy_plan.contains(&("BOGDY_NV_ALIAS_SHARE_BY_NEED", "1".into())));
        assert!(bogdy_plan.contains(&("BOGDY_THROTTLE_NV_COMPILER", "1".into())));
        assert!(bogdy_plan.contains(&("BOGDY_SHARPENER", "rcas".into())));
        assert!(bogdy_plan.contains(&("BOGDY_SEND_AS_PREPARED", "0".into())));
        assert!(bogdy_plan.contains(&("BOGDY_DUALSENSE", "1".into())));
        assert!(bogdy_plan.contains(&("BOGDY_DS_HAPTICS", "1".into())));

        // AMD GPUs must NOT receive `neural_rendering = on` under Ultra RT Visuals, while keeping Ultra GI/Reflections/Textures.
        let mut hw_amd = HardwareProfile::default();
        hw_amd.is_amd = true;
        hw_amd.is_nvidia = false;
        let vodka_amd_ini = dir.join("vodka_amd_settings.ini");
        std::fs::write(&vodka_amd_ini, "neural_rendering = off\n").unwrap();
        sync_vodka_settings_ini_at(&vodka_amd_ini, &cfg, &hw_amd).unwrap();
        let v_amd_txt = std::fs::read_to_string(&vodka_amd_ini).unwrap();
        assert!(!v_amd_txt.contains("neural_rendering = on"), "{v_amd_txt}");
        assert!(v_amd_txt.contains("global_illumination_quality = ultra"), "{v_amd_txt}");
        assert!(v_amd_txt.contains("texture_detail = full"), "{v_amd_txt}");

        let bogdy_amd_ini = dir.join("bogdy_amd_settings.ini");
        std::fs::write(&bogdy_amd_ini, "[picture]\n[untested]\n").unwrap();
        sync_bogdy_settings_ini_at(&bogdy_amd_ini, &cfg, &hw_amd).unwrap();
        let b_amd_txt = std::fs::read_to_string(&bogdy_amd_ini).unwrap();
        assert!(!b_amd_txt.contains("neural_rendering = on"), "{b_amd_txt}");
        assert!(b_amd_txt.contains("texture_detail = full"), "{b_amd_txt}");
        assert!(b_amd_txt.contains("global_illumination_quality = ultra"), "{b_amd_txt}");
        assert!(b_amd_txt.contains("reflection_quality = ultra"), "{b_amd_txt}");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ps5_pro_preset_and_rx9000_fixes_and_bogdy_v3_switches_sync_cleanly() {
        let dir = std::env::temp_dir().join(format!("m0_ps5_pro_sync_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let mut hw_nv = HardwareProfile::default();
        hw_nv.is_nvidia = true;
        hw_nv.is_amd = false;
        hw_nv.vram_mb = 16_050;
        let mut cfg = crate::config::BoostConfig::for_hardware(&hw_nv);
        cfg.apply_preset(crate::config::SmartPreset::Ps5ProQuality, &hw_nv);

        let v_ini = dir.join("vodka_ps5.ini");
        std::fs::write(&v_ini, "upscaler = dlss\n").unwrap();
        sync_vodka_settings_ini_at(&v_ini, &cfg, &hw_nv).unwrap();
        let v_txt = std::fs::read_to_string(&v_ini).unwrap();
        assert!(v_txt.contains("bvh_quality = ultra"), "{v_txt}");
        assert!(v_txt.contains("vrs_enabled = off"), "{v_txt}");
        assert!(v_txt.contains("global_illumination_quality = high"), "{v_txt}");
        assert!(v_txt.contains("volumetrics_quality = high"), "{v_txt}");
        assert!(v_txt.contains("local_shadow_quality = medium"), "{v_txt}");
        assert!(v_txt.contains("texture_streaming_quality = high"), "{v_txt}");
        assert!(v_txt.contains("ped_max_texture_quality = ultra"), "{v_txt}");
        assert!(v_txt.contains("ped_prop_max_texture_quality = ultra"), "{v_txt}");
        assert!(v_txt.contains("weapon_max_texture_quality = high"), "{v_txt}");
        assert!(v_txt.contains("max_tex_upgrades_per_frame = 20"), "{v_txt}");
        assert!(!v_txt.contains("anisotropy"), "VODKA settings.ini must not write anisotropy: {v_txt}");

        let b_ini = dir.join("bogdy_ps5.ini");
        std::fs::write(&b_ini, "[picture]\n[untested]\n").unwrap();
        sync_bogdy_settings_ini_at(&b_ini, &cfg, &hw_nv).unwrap();
        let b_txt = std::fs::read_to_string(&b_ini).unwrap();
        assert!(b_txt.contains("anisotropy = 16x"), "{b_txt}");
        assert!(b_txt.contains("bvh_quality = ultra"), "{b_txt}");
        assert!(b_txt.contains("vrs_enabled = off"), "{b_txt}");

        let nv_plan = apply_bogdy_nvidia_switch_plan_adjustments_at(&[], &cfg, &hw_nv, &dir);
        assert!(nv_plan.contains(&("BOGDY_PRESET_PS5", "1".into())));
        assert!(nv_plan.contains(&("BOGDY_LIST_FENCE_EARLY_STALE", "2048".into())));
        assert!(nv_plan.contains(&("BOGDY_LIST_FENCE_RELEASE_BATCH", "4096".into())));
        assert!(nv_plan.contains(&("BOGDY_PIPELINE_PACK", "1".into())));
        assert!(nv_plan.contains(&("BOGDY_TEX_KEEP_HOT", "1".into())));
        assert!(nv_plan.contains(&("BOGDY_COPY_SLAB_REUSE", "1".into())));
        assert!(nv_plan.contains(&("BOGDY_FSR_FG_PROXY", "0".into())));

        // AMD RX 9000 gets rt_local_shadows=low + FSR FG proxy + night barrier
        let mut hw_rx9 = HardwareProfile::default();
        hw_rx9.is_amd = true;
        hw_rx9.is_nvidia = false;
        hw_rx9.gpu_name = "AMD Radeon RX 9070 XT".into();
        hw_rx9.vram_mb = 16_304;
        let rx_ini = dir.join("bogdy_rx9.ini");
        std::fs::write(&rx_ini, "[picture]\n[untested]\n").unwrap();
        sync_bogdy_settings_ini_at(&rx_ini, &cfg, &hw_rx9).unwrap();
        let rx_txt = std::fs::read_to_string(&rx_ini).unwrap();
        assert!(rx_txt.contains("rt_local_shadows = low"), "{rx_txt}");

        let rx_v_ini = dir.join("vodka_rx9.ini");
        std::fs::write(&rx_v_ini, "upscaler = fsr\n").unwrap();
        sync_vodka_settings_ini_at(&rx_v_ini, &cfg, &hw_rx9).unwrap();
        let rx_v_txt = std::fs::read_to_string(&rx_v_ini).unwrap();
        assert!(rx_v_txt.contains("rt_local_shadows = low"), "{rx_v_txt}");

        let rx_plan = apply_bogdy_nvidia_switch_plan_adjustments_at(&[], &cfg, &hw_rx9, &dir);
        assert!(rx_plan.contains(&("BOGDY_FSR_FG_PROXY", "1".into())));
        assert!(rx_plan.contains(&("BOGDY_FSR_FG_PROXY_HUDLESS", "1".into())));
        assert!(rx_plan.contains(&("BOGDY_AMD_NIGHT_BARRIER", "1".into())));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn lmb_root_detection_identifies_lmb_without_confusing_larpcity() {
        let root = std::env::temp_dir().join(format!("m0_lmb_detect_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let bin = root.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::write(bin.join("larp.exe"), b"stub").unwrap();
        assert!(!is_lmb_root(&root));

        std::fs::write(root.join("lmb.toml"), b"version = \"0.6.3\"\n").unwrap();
        assert!(is_lmb_root(&root));
        let _ = std::fs::remove_file(root.join("lmb.toml"));
        assert!(!is_lmb_root(&root));

        std::fs::write(root.join("larp-launcher.exe"), b"stub").unwrap();
        assert!(is_lmb_root(&root));
        let _ = std::fs::remove_file(root.join("larp-launcher.exe"));

        std::fs::write(bin.join("larp-znver5.exe"), b"stub").unwrap();
        assert!(is_lmb_root(&root));
        let _ = std::fs::remove_file(bin.join("larp-znver5.exe"));

        std::fs::write(root.join("env.ini"), b"[env]\n").unwrap();
        assert!(is_lmb_root(&root));

        assert!(is_larp_exe_name("larp-znver5.exe"));
        assert!(is_larp_exe_name("lmb.exe"));
        assert!(!is_larp_exe_name("larp-launcher.exe"));

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn vodka_v081_reflex_sleep_ultrawide_auto_and_rtx_fg_parity() {
        let dir = std::env::temp_dir().join(format!("m0_vodka_v081_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("vodka.exe"), b"MZ").unwrap();

        // 1. Reflex Sleep split: disabled when !reflex_sleep or dlss5_fg_active, omitted otherwise.
        let mut hw_50 = HardwareProfile {
            logical_cpus: 12,
            total_ram_mb: 32_768,
            display_w: 2560,
            display_h: 1440,
            ..HardwareProfile::default()
        };
        hw_50.update_gpu_full(crate::config::DxgiGpuInfo {
            name: "NVIDIA GeForce RTX 5060 Ti".into(),
            vendor_id: 0x10DE,
            device_id: 0x2D04,
            vram_mb: 16_050,
        });
        let mut cfg = BoostConfig::for_hardware(&hw_50);
        cfg.reflex_sleep = false;
        cfg.dlss5_enabled = false;
        cfg.dlss5_fg_mult = 0;
        let plan_off = build_switch_plan(&cfg, &hw_50);
        assert!(plan_off.iter().any(|(k, v)| *k == "LARP_SL_REFLEX_SLEEP" && v == "0"));
        assert!(plan_off.iter().any(|(k, v)| *k == "LARP_REFLEX_CPU_SLEEP" && v == "never"));

        cfg.reflex_sleep = true;
        cfg.dlss5_enabled = true;
        cfg.dlss5_fg_mult = 2;
        let plan_dlss5_fg = build_switch_plan(&cfg, &hw_50);
        assert!(plan_dlss5_fg.iter().any(|(k, v)| *k == "LARP_SL_REFLEX_SLEEP" && v == "0"));
        assert!(plan_dlss5_fg.iter().any(|(k, v)| *k == "LARP_REFLEX_CPU_SLEEP" && v == "never"));

        cfg.reflex_sleep = true;
        cfg.dlss5_enabled = false;
        cfg.dlss5_fg_mult = 0;
        let plan_on = build_switch_plan(&cfg, &hw_50);
        assert!(!plan_on.iter().any(|(k, _)| *k == "LARP_SL_REFLEX_SLEEP"));
        assert!(!plan_on.iter().any(|(k, _)| *k == "LARP_REFLEX_CPU_SLEEP"));

        // 2. Ultrawide + Auto omits LARP_RESOLUTION and forwards LARP_ULTRAWIDE=1.
        let lcfg = dir.join("launcher-config.json");
        std::fs::write(
            &lcfg,
            "{\n  \"launch\": {\n    \"ultrawide\": true,\n    \"resolution\": \"auto\"\n  }\n}\n",
        )
        .unwrap();
        let mut plan_uw_auto = Vec::new();
        apply_vodka_switch_plan_adjustments_at(&mut plan_uw_auto, &cfg, &hw_50, &dir);
        assert!(plan_uw_auto.iter().any(|(k, v)| *k == "LARP_ULTRAWIDE" && v == "1"));
        assert!(
            !plan_uw_auto.iter().any(|(k, _)| *k == "LARP_RESOLUTION"),
            "ultrawide + auto must omit LARP_RESOLUTION so uw-options.ini stays active: {plan_uw_auto:?}"
        );

        // Ultrawide + explicit resolution keeps both.
        std::fs::write(
            &lcfg,
            "{\n  \"launch\": {\n    \"ultrawide\": true,\n    \"resolution\": \"3440x1440\"\n  }\n}\n",
        )
        .unwrap();
        let mut plan_uw_fixed = Vec::new();
        apply_vodka_switch_plan_adjustments_at(&mut plan_uw_fixed, &cfg, &hw_50, &dir);
        assert!(plan_uw_fixed.iter().any(|(k, v)| *k == "LARP_ULTRAWIDE" && v == "1"));
        assert!(plan_uw_fixed.iter().any(|(k, v)| *k == "LARP_RESOLUTION" && v == "3440x1440"));

        // 3. RTX 3070 (Ampere) + dlssInt8: "auto-precision" emits LARP_DLSS_INT8_FG=1 & LARP_MFG_UNLOCKER=0.
        let mut hw_30 = HardwareProfile {
            logical_cpus: 12,
            total_ram_mb: 32_768,
            ..HardwareProfile::default()
        };
        hw_30.update_gpu_full(crate::config::DxgiGpuInfo {
            name: "NVIDIA GeForce RTX 3070".into(),
            vendor_id: 0x10DE,
            device_id: 0x2484,
            vram_mb: 8_192,
        });
        std::fs::write(
            &lcfg,
            "{\n  \"launch\": {\n    \"ultrawide\": false,\n    \"dlssInt8\": \"auto-precision\",\n    \"useMfgUnlocker\": false\n  }\n}\n",
        )
        .unwrap();
        let mut cfg_30 = BoostConfig::for_hardware(&hw_30);
        cfg_30.mfg_unlocker = true;
        cfg_30.dlss5_enabled = false;
        let mut plan_30 = build_switch_plan(&cfg_30, &hw_30);
        apply_vodka_switch_plan_adjustments_at(&mut plan_30, &cfg_30, &hw_30, &dir);
        assert!(plan_30.iter().any(|(k, v)| *k == "LARP_DLSS_INT8_FG" && v == "1"));
        assert!(plan_30.iter().any(|(k, v)| *k == "LARP_MFG_UNLOCKER" && v == "0"));

        // 4. RTX 4080 (Ada) + dlss5_enabled + mfg_unlocker keeps LARP_MFG_UNLOCKER=0 and patches useMfgUnlocker=false.
        let mut hw_40 = HardwareProfile {
            logical_cpus: 16,
            total_ram_mb: 32_768,
            ..HardwareProfile::default()
        };
        hw_40.update_gpu_full(crate::config::DxgiGpuInfo {
            name: "NVIDIA GeForce RTX 4080".into(),
            vendor_id: 0x10DE,
            device_id: 0x2704,
            vram_mb: 16_384,
        });
        let mut cfg_40 = BoostConfig::for_hardware(&hw_40);
        cfg_40.mfg_unlocker = true;
        cfg_40.dlss5_enabled = true;
        cfg_40.dlss5_fg_mult = 0;
        let plan_40 = build_switch_plan(&cfg_40, &hw_40);
        assert!(plan_40.iter().any(|(k, v)| *k == "LARP_MFG_UNLOCKER" && v == "0"));

        std::fs::write(&lcfg, "{\n  \"launch\": {\n    \"useMfgUnlocker\": true\n  }\n}\n").unwrap();
        patch_vodka_launcher_config_at(&lcfg, &cfg_40, &hw_40).unwrap();
        let patched_40 = std::fs::read_to_string(&lcfg).unwrap();
        assert!(
            patched_40.contains("\"useMfgUnlocker\": false"),
            "RTX 40 + openNR must keep useMfgUnlocker=false:\n{patched_40}"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn max_visuals_to_max_fps_resets_ultra_keys_on_all_ports() {
        let dir = std::env::temp_dir().join(format!("m0_round5_downgrade_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let mut hw = HardwareProfile {
            logical_cpus: 16,
            total_ram_mb: 32_768,
            display_w: 2560,
            display_h: 1440,
            display_hz: 144,
            ..HardwareProfile::default()
        };
        hw.update_gpu_full(crate::config::DxgiGpuInfo {
            name: "NVIDIA GeForce RTX 4080".into(),
            vendor_id: 0x10DE,
            device_id: 0x2704,
            vram_mb: 16_384,
        });

        let mut cfg = BoostConfig::for_hardware(&hw);

        // --- 1. Larp / Golden Hour settings.ini (including extended ultra keys from Top-Notch) ---
        let larp_ini = dir.join("larp_settings.ini");
        std::fs::write(
            &larp_ini,
            "[picture]\n[untested]\nwater_quality = ultra\nrt_directional_shadows = ultra\nobject_detail_distance = 1.5\ntexture_upgrades_a_frame = 20\nshadow_soft_shadows = ultra\n",
        )
        .unwrap();
        cfg.apply_preset(SmartPreset::MaxVisualsRt, &hw);
        sync_f10_settings_ini_at(&larp_ini, &cfg, &hw).unwrap();
        let larp_hi = std::fs::read_to_string(&larp_ini).unwrap();
        assert!(larp_hi.contains("upscaler_mode = quality"), "{larp_hi}");
        assert!(larp_hi.contains("vrs_enabled = off"), "{larp_hi}");
        assert!(larp_hi.contains("texture_detail = full"), "{larp_hi}");

        cfg.apply_preset(SmartPreset::MaxFpsSeriesS, &hw);
        sync_f10_settings_ini_at(&larp_ini, &cfg, &hw).unwrap();
        let larp_lo = std::fs::read_to_string(&larp_ini).unwrap();
        for expected in [
            "upscaler_mode = performance",
            "vrs_enabled = off",
            "texture_detail = 1 level down",
            "texture_level_bias = default",
            "global_illumination_quality = medium",
            "reflection_quality = low",
            "bvh_quality = low",
            "directional_shadow_quality = medium",
            "local_shadow_quality = low",
            "volumetrics_quality = low",
            "water_quality = low",
            "rt_directional_shadows = low",
            "shadow_soft_shadows = default",
            "object_detail_distance = 0.5",
            "texture_upgrades_a_frame = 5",
        ] {
            assert!(larp_lo.contains(expected), "Larp missing `{expected}`:\n{larp_lo}");
        }
        for forbidden in [
            "vrs_enabled = on",
            "rt_dynamic_shadows = off",
            "directional_shadow_quality = low",
            "shadow_soft_shadows = low",
            "global_illumination_quality = low",
        ] {
            assert!(!larp_lo.contains(forbidden), "Larp wrote flickering `{forbidden}`:\n{larp_lo}");
        }
        assert!(!larp_lo.contains("= ultra"), "Larp left stale ultra:\n{larp_lo}");

        // --- 2. VODKA flat settings.ini (including extended ultra keys from Top-Notch) ---
        let vodka_ini = dir.join("vodka_settings.ini");
        std::fs::write(
            &vodka_ini,
            "water_quality = ultra\nrt_directional_shadows = ultra\nshadow_soft_shadows = ultra\nmax_tex_upgrades_per_frame = 40\nlod_scale = 1.5\n",
        )
        .unwrap();
        cfg.apply_preset(SmartPreset::MaxVisualsRt, &hw);
        sync_vodka_settings_ini_at(&vodka_ini, &cfg, &hw).unwrap();
        let vodka_hi = std::fs::read_to_string(&vodka_ini).unwrap();
        assert!(vodka_hi.contains("global_illumination_quality = ultra"), "{vodka_hi}");
        assert!(vodka_hi.contains("reflection_quality = ultra"), "{vodka_hi}");
        assert!(vodka_hi.contains("bvh_quality = ultra"), "{vodka_hi}");

        cfg.apply_preset(SmartPreset::MaxFpsSeriesS, &hw);
        sync_vodka_settings_ini_at(&vodka_ini, &cfg, &hw).unwrap();
        let vodka_lo = std::fs::read_to_string(&vodka_ini).unwrap();
        for expected in [
            "global_illumination_quality = medium",
            "reflection_quality = low",
            "bvh_quality = low",
            "mirror_quality = low",
            "directional_shadow_quality = medium",
            "local_shadow_quality = low",
            "volumetrics_quality = low",
            "water_quality = low",
            "rt_directional_shadows = low",
            "shadow_soft_shadows = default",
            "max_tex_upgrades_per_frame = 5",
            "lod_scale = 0.5",
            "texture_detail = 1 level down",
            "vrs_enabled = off",
            "upscaler_mode = performance",
            "ray_reconstruction = off",
            "draw_scale = 70%",
            "crowd_density = 75%",
            "traffic_density = 75%",
        ] {
            assert!(vodka_lo.contains(expected), "VODKA missing `{expected}`:\n{vodka_lo}");
        }
        for forbidden in [
            "vrs_enabled = on",
            "rt_dynamic_shadows = off",
            "directional_shadow_quality = low",
            "shadow_soft_shadows = low",
            "global_illumination_quality = low",
        ] {
            assert!(!vodka_lo.contains(forbidden), "VODKA wrote flickering `{forbidden}`:\n{vodka_lo}");
        }
        assert!(!vodka_lo.contains("= ultra"), "VODKA left stale ultra:\n{vodka_lo}");

        // --- 3. Bogdy settings.ini ---
        let bogdy_ini = dir.join("bogdy_settings.ini");
        cfg.apply_preset(SmartPreset::MaxVisualsRt, &hw);
        sync_bogdy_settings_ini_at(&bogdy_ini, &cfg, &hw).unwrap();
        let bogdy_hi = std::fs::read_to_string(&bogdy_ini).unwrap();
        assert!(bogdy_hi.contains("global_illumination_quality = ultra"), "{bogdy_hi}");
        assert!(bogdy_hi.contains("lod_scale = 1.5"), "{bogdy_hi}");

        cfg.apply_preset(SmartPreset::MaxFpsSeriesS, &hw);
        sync_bogdy_settings_ini_at(&bogdy_ini, &cfg, &hw).unwrap();
        let bogdy_lo = std::fs::read_to_string(&bogdy_ini).unwrap();
        for expected in [
            "picture_mode = series-s",
            "upscaler_mode = performance",
            "vrs_enabled = off",
            "texture_detail = 1 level down",
            "global_illumination_quality = medium",
            "reflection_quality = low",
            "lighting_quality = medium",
            "bvh_quality = low",
            "rt_directional_shadows = low",
            "rt_local_shadows = low",
            "rt_dynamic_shadows = on",
            "directional_shadow_quality = medium",
            "local_shadow_quality = low",
            "shadow_soft_shadows = default",
            "directional_screen_space_shadow_quality = 0",
            "volumetrics_quality = low",
            "subsurface_scatter_quality = low",
            "pom_quality = low",
            "water_quality = low",
            "mirror_quality = low",
            "texture_streaming_quality = low",
            "ped_max_texture_quality = medium",
            "weapon_max_texture_quality = low",
            "max_tex_upgrades_per_frame = 5",
            "lod_scale = 0.5",
            "grass_lod = 0.25",
            "manual_mip_bias = 0",
        ] {
            assert!(bogdy_lo.contains(expected), "Bogdy missing `{expected}`:\n{bogdy_lo}");
        }
        for forbidden in [
            "vrs_enabled = on",
            "rt_dynamic_shadows = off",
            "directional_shadow_quality = low",
            "shadow_soft_shadows = low",
            "global_illumination_quality = low",
        ] {
            assert!(!bogdy_lo.contains(forbidden), "Bogdy wrote flickering `{forbidden}`:\n{bogdy_lo}");
        }
        assert!(!bogdy_lo.contains("= ultra"), "Bogdy left stale ultra:\n{bogdy_lo}");

        // --- 4. SeriesXBalanced resets stale ultra keys back to default ---
        cfg.apply_preset(SmartPreset::MaxVisualsRt, &hw);
        sync_bogdy_settings_ini_at(&bogdy_ini, &cfg, &hw).unwrap();
        cfg.apply_preset(SmartPreset::SeriesXBalanced, &hw);
        sync_bogdy_settings_ini_at(&bogdy_ini, &cfg, &hw).unwrap();
        let bogdy_bal = std::fs::read_to_string(&bogdy_ini).unwrap();
        assert!(bogdy_bal.contains("picture_mode = series-x"), "{bogdy_bal}");
        assert!(bogdy_bal.contains("upscaler_mode = balanced"), "{bogdy_bal}");
        assert!(bogdy_bal.contains("global_illumination_quality = default"), "{bogdy_bal}");
        assert!(bogdy_bal.contains("lod_scale = default"), "{bogdy_bal}");
        assert!(!bogdy_bal.contains("= ultra"), "Bogdy SeriesXBalanced left stale ultra:\n{bogdy_bal}");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn bogdy_v311_schema_rejects_dlss_and_normalizes_ray_tracing_on() {
        let dir = std::env::temp_dir().join(format!("m0_bogdy_v311_schema_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let mut hw = HardwareProfile {
            logical_cpus: 16,
            total_ram_mb: 32_768,
            display_w: 2560,
            display_h: 1440,
            display_hz: 144,
            ..HardwareProfile::default()
        };
        hw.update_gpu_full(crate::config::DxgiGpuInfo {
            name: "NVIDIA GeForce RTX 5060 Ti".into(),
            vendor_id: 0x10DE,
            device_id: 0x2D04,
            vram_mb: 16_311,
        });

        // Simulate Bogdy v3.1.1 AMD-only settings.ini with inline `; Values:` comments + stale invalid `ray_tracing = on`.
        let bogdy_v311 = dir.join("settings.ini");
        std::fs::write(
            &bogdy_v311,
            "[picture]\n\
             ; Values: default, off, fsr. Takes effect at once.\n\
             upscaler = fsr\n\
             ; Values: default, fsr, xess, bogdy (experimental: 3x/4x).\n\
             frame_generator = fsr\n\
             [untested]\n\
             [controls]\n\
             ray_tracing = on\n",
        )
        .unwrap();

        let mut cfg = BoostConfig::for_hardware(&hw);
        cfg.apply_preset(SmartPreset::MaxVisualsRt, &hw);
        sync_bogdy_settings_ini_at(&bogdy_v311, &cfg, &hw).unwrap();

        let out = std::fs::read_to_string(&bogdy_v311).unwrap();
        assert!(
            out.contains("upscaler = fsr") && !out.contains("upscaler = dlss"),
            "Bogdy v3.1.1 must NOT write rejected `upscaler = dlss`:\n{out}"
        );
        assert!(
            out.contains("frame_generator = fsr") && !out.contains("frame_generator = dlss"),
            "Bogdy v3.1.1 must NOT write rejected `frame_generator = dlss`:\n{out}"
        );
        assert!(
            out.contains("ray_tracing = full") && !out.contains("ray_tracing = on"),
            "Bogdy v3.1.1 must normalize invalid `ray_tracing = on` to `ray_tracing = full`:\n{out}"
        );
        assert!(
            out.contains("ray_reconstruction = off") && !out.contains("ray_reconstruction = on"),
            "Bogdy v3.1.1 AMD-only must keep `ray_reconstruction = off`:\n{out}"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn stock_clean_produces_zero_graphics_env_and_zero_ini_mutations() {
        let dir = std::env::temp_dir().join(format!("m0_stock_clean_zero_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let mut hw = HardwareProfile {
            logical_cpus: 16,
            total_ram_mb: 32_768,
            display_w: 2560,
            display_h: 1440,
            display_hz: 165,
            ..HardwareProfile::default()
        };
        hw.update_gpu_full(crate::config::DxgiGpuInfo {
            name: "NVIDIA GeForce RTX 5060 Ti".into(),
            vendor_id: 0x10DE,
            device_id: 0x2D04,
            vram_mb: 16_050,
        });

        let mut cfg = BoostConfig::for_hardware(&hw);
        cfg.apply_preset(SmartPreset::MaxVisualsRt, &hw);
        cfg.hdr_enabled = true;
        cfg.mfg_unlocker = true;
        cfg.apply_preset(SmartPreset::StockClean, &hw);
        assert!(cfg.is_stock_clean());
        assert!(!cfg.inject_enabled);
        assert!(!cfg.hdr_enabled);
        assert!(!cfg.vodka_ray_reconstruction);
        assert!(!cfg.mfg_unlocker);

        // 1. Switch plan + VODKA/Bogdy adjustments must all be completely empty!
        let mut plan = build_switch_plan(&cfg, &hw);
        assert!(plan.is_empty(), "StockClean switch plan must be empty: {plan:?}");
        apply_vodka_switch_plan_adjustments_at(&mut plan, &cfg, &hw, &dir);
        assert!(plan.is_empty(), "StockClean VODKA plan must be empty: {plan:?}");
        let bogdy_plan = apply_bogdy_nvidia_switch_plan_adjustments_at(&plan, &cfg, &hw, &dir);
        assert!(bogdy_plan.is_empty(), "StockClean Bogdy plan must be empty: {bogdy_plan:?}");

        // 2. Phase A env flags (including active_profile=stock_clean even if inject_enabled=1) emit zero vars.
        let mut phase_a_emitted = Vec::new();
        let flags_ini = PhaseABootFlags::parse_ini(
            "[Profile]\nactive_profile=stock_clean\n[LarpEngine]\ninject_enabled=1\n[VisualsAndQoL]\nhdr_enabled=1\ndisplay_mode=fullscreen\n",
        );
        assert!(flags_ini.stock_clean);
        apply_phase_a_flags_env(flags_ini, false, false, |k, v| {
            phase_a_emitted.push((k.to_owned(), v.to_owned()));
        });
        assert!(
            phase_a_emitted.is_empty(),
            "StockClean Phase A must emit zero env vars: {phase_a_emitted:?}"
        );

        // 3. settings.ini / OptiScaler.ini / launcher-config.json must stay byte-for-byte untouched.
        let orig_ini = "[picture]\nupscaler = dlss\nupscaler_mode = quality\nframe_generation = 3x\n";
        let larp_ini = dir.join("larp.ini");
        let vodka_ini = dir.join("vodka.ini");
        let bogdy_ini = dir.join("bogdy.ini");
        let opti_ini = dir.join("OptiScaler.ini");
        let vodka_json = dir.join("launcher-config.json");
        let orig_opti = "[Upscalers]\nDx12Upscaler=auto\n";
        let orig_json = r#"{"launch":{"console":"series-x","dlssPreset":"M"}}"#;
        std::fs::write(&larp_ini, orig_ini).unwrap();
        std::fs::write(&vodka_ini, orig_ini).unwrap();
        std::fs::write(&bogdy_ini, orig_ini).unwrap();
        std::fs::write(&opti_ini, orig_opti).unwrap();
        std::fs::write(&vodka_json, orig_json).unwrap();

        sync_f10_settings_ini_at(&larp_ini, &cfg, &hw).unwrap();
        sync_vodka_settings_ini_at(&vodka_ini, &cfg, &hw).unwrap();
        sync_bogdy_settings_ini_at(&bogdy_ini, &cfg, &hw).unwrap();
        optimize_optiscaler_v10_ini_at(&opti_ini, &cfg, &hw).unwrap();
        let json_changed = patch_vodka_launcher_config_at(&vodka_json, &cfg, &hw).unwrap();

        assert_eq!(std::fs::read_to_string(&larp_ini).unwrap(), orig_ini);
        assert_eq!(std::fs::read_to_string(&vodka_ini).unwrap(), orig_ini);
        assert_eq!(std::fs::read_to_string(&bogdy_ini).unwrap(), orig_ini);
        assert_eq!(std::fs::read_to_string(&opti_ini).unwrap(), orig_opti);
        assert_eq!(json_changed, 0);
        assert_eq!(std::fs::read_to_string(&vodka_json).unwrap(), orig_json);

        // 4. `cfg.active_profile = StockClean` with `inject_enabled = true` also triggers zero-intervention guard.
        let mut cfg_profile_only = BoostConfig::for_hardware(&hw);
        cfg_profile_only.active_profile = crate::config::ActiveProfile::Template(SmartPreset::StockClean);
        cfg_profile_only.inject_enabled = true;
        assert!(cfg_profile_only.is_stock_clean());
        assert!(build_switch_plan(&cfg_profile_only, &hw).is_empty());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn tequila_v101_detection_switches_settings_and_amd_rt_local_shadows_guard() {
        assert!(is_tequila_exe_name("tequila.exe"));
        assert!(is_tequila_exe_name("tequila-native.exe"));
        assert!(is_larp_exe_name("tequila.exe"));
        assert!(!is_tequila_exe_name("tequila-launcher.exe"));
        assert!(!is_larp_exe_name("tequila-launcher.exe"));

        let dir = std::env::temp_dir().join(format!("m0_tequila_v101_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let data_dir = dir.join("data").join("7952987A");
        std::fs::create_dir_all(&data_dir).unwrap();
        std::fs::create_dir_all(dir.join("dlss")).unwrap();
        std::fs::write(dir.join("tequila.exe"), b"MZ").unwrap();
        std::fs::write(dir.join("dlss").join("nvngx_dlss.dll"), b"MZ").unwrap();
        assert!(is_tequila_root(&dir));

        let mut hw_nv = HardwareProfile {
            logical_cpus: 16,
            total_ram_mb: 32_768,
            display_w: 2560,
            display_h: 1440,
            display_hz: 165,
            ..HardwareProfile::default()
        };
        hw_nv.update_gpu_full(crate::config::DxgiGpuInfo {
            name: "NVIDIA GeForce RTX 5080".into(),
            vendor_id: 0x10DE,
            device_id: 0x2C02,
            vram_mb: 16_303,
        });

        let mut cfg = BoostConfig::for_hardware(&hw_nv);
        cfg.apply_preset(SmartPreset::MaxVisualsRt, &hw_nv);
        cfg.vodka_async_compute = false;
        cfg.fps_cap = 120;

        let mut plan = build_switch_plan(&cfg, &hw_nv);
        apply_tequila_switch_plan_adjustments_at(&mut plan, &cfg, &hw_nv, &dir);
        assert!(plan.contains(&("LARP_MESH_PACK", "0".into())), "{plan:?}");
        assert!(plan.contains(&("LARP_LONG_NOISE", "1".into())), "{plan:?}");
        assert!(plan.contains(&("LARP_STREET_LAMPS", "1".into())), "{plan:?}");
        assert!(plan.contains(&("LARP_WATER_STEP", "clock".into())), "{plan:?}");
        assert!(plan.contains(&("LARP_SHADER_KIN", "1".into())), "{plan:?}");
        assert!(plan.contains(&("LARP_BUFFER_DEADLINE", "1".into())), "{plan:?}");
        assert!(plan.contains(&("LARP_FULL_REFLECTIONS", "1".into())), "{plan:?}");
        assert!(plan.contains(&("LARP_PRO_LEAF_SHADOWS", "1".into())), "{plan:?}");
        assert!(plan.contains(&("LARP_RR_RAW_TITLE", "beer".into())), "{plan:?}");
        assert!(plan.contains(&("LARP_SUBRENDER_WORKERS", "8".into())), "{plan:?}");

        let ini = data_dir.join("settings.ini");
        std::fs::write(
            &ini,
            "[picture]\nframe_rate = 60\nfull_reflections = default\nbeer_rr = default\n[untested]\nrt_local_shadows = high\n",
        )
        .unwrap();
        sync_f10_settings_ini_at(&ini, &cfg, &hw_nv).unwrap();
        let hi_txt = std::fs::read_to_string(&ini).unwrap();
        assert!(hi_txt.contains("full_reflections = on"), "{hi_txt}");
        assert!(hi_txt.contains("beer_rr = on"), "{hi_txt}");
        assert!(hi_txt.contains("frame_rate = 120"), "{hi_txt}");

        // MaxFps clears Tequila-specific heavy toggles cleanly.
        cfg.apply_preset(SmartPreset::MaxFpsSeriesS, &hw_nv);
        cfg.fps_cap = 0;
        sync_f10_settings_ini_at(&ini, &cfg, &hw_nv).unwrap();
        let lo_txt = std::fs::read_to_string(&ini).unwrap();
        assert!(lo_txt.contains("full_reflections = off"), "{lo_txt}");
        assert!(lo_txt.contains("beer_rr = off"), "{lo_txt}");
        assert!(lo_txt.contains("frame_rate = default"), "{lo_txt}");

        // AMD RX 7800 XT (RDNA 3) also gets `rt_local_shadows = low` and drops override env var.
        let mut hw_7800 = hw_nv.clone();
        hw_7800.update_gpu_full(crate::config::DxgiGpuInfo {
            name: "AMD Radeon RX 7800 XT".into(),
            vendor_id: 0x1002,
            device_id: 0x747E,
            vram_mb: 16_384,
        });
        assert!(hw_7800.needs_amd_rt_local_shadows_low());
        let mut amd_plan = vec![("LARP_RT_LOCAL_SHADOWS_ABOVE_RETAIL", "1".to_owned())];
        cfg.apply_preset(SmartPreset::Ps5ProQuality, &hw_7800);
        apply_tequila_switch_plan_adjustments_at(&mut amd_plan, &cfg, &hw_7800, &dir);
        assert!(
            !amd_plan.iter().any(|(k, _)| *k == "LARP_RT_LOCAL_SHADOWS_ABOVE_RETAIL"),
            "{amd_plan:?}"
        );
        sync_f10_settings_ini_at(&ini, &cfg, &hw_7800).unwrap();
        let amd_txt = std::fs::read_to_string(&ini).unwrap();
        assert!(amd_txt.contains("rt_local_shadows = low"), "{amd_txt}");

        // StockClean leaves Tequila plan empty.
        cfg.apply_preset(SmartPreset::StockClean, &hw_nv);
        let mut stock_plan = Vec::new();
        apply_tequila_switch_plan_adjustments_at(&mut stock_plan, &cfg, &hw_nv, &dir);
        assert!(stock_plan.is_empty());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn suspect_mandy_and_leila_exe_detection_isolation() {
        assert!(is_suspect_exe_name("suspect-classic.exe"));
        assert!(is_suspect_exe_name("Suspect-Native-3.2.2.exe"));
        assert!(!is_suspect_exe_name("Suspect-Launcher.exe"));
        assert!(!is_suspect_exe_name("VIctory-Suspect-Launcher.exe"));
        assert!(is_larp_exe_name("suspect-classic.exe"));

        assert!(is_mandy_exe_name("Mandy.exe"));
        assert!(is_mandy_exe_name("mandy-win64.exe"));
        assert!(!is_mandy_exe_name("mandy-launcher.exe"));
        assert!(is_larp_exe_name("Mandy.exe"));

        assert!(is_leila_exe_name("leila.exe"));
        assert!(is_leila_exe_name("Leila.V2.3.exe"));
        assert!(!is_leila_exe_name("leila-launcher.exe"));
        // Leila uses LEILA_* env vars and must NEVER match is_larp_exe_name.
        assert!(!is_larp_exe_name("leila.exe"));
        assert!(!is_larp_exe_name("Leila.V2.3.exe"));

        let tmp = std::env::temp_dir().join(format!("m0_leila_root_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        assert!(!is_leila_root(&tmp));
        std::fs::write(tmp.join("leila.exe"), b"MZ").unwrap();
        assert!(is_leila_root(&tmp));
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn is_lmb_root_recognizes_moonshot_and_rejects_plain_larpcity() {
        let tmp = std::env::temp_dir().join(format!("m0_lmb_root_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);

        // Fresh LMB v0.9.x Moonshot folder (no bin\larp.exe, no lmb.toml).
        let fresh = tmp.join("fresh_moonshot");
        std::fs::create_dir_all(fresh.join("tools")).unwrap();
        std::fs::write(fresh.join("larp-launcher.exe"), b"MZ").unwrap();
        std::fs::write(
            fresh.join("release-manifest.json"),
            r#"{"package_format":"moonshot-v1","version":"0.9.1"}"#,
        )
        .unwrap();
        std::fs::write(fresh.join("tools").join("larp_runtime.dll"), b"MZ").unwrap();
        assert!(is_lmb_root(&fresh));

        // Post-setup Moonshot folder (root larp.exe + tools\larp_runtime.dll, no bin\larp.exe).
        let post = tmp.join("post_moonshot");
        std::fs::create_dir_all(post.join("tools")).unwrap();
        std::fs::write(post.join("larp.exe"), b"MZ").unwrap();
        std::fs::write(post.join("tools").join("larp_runtime.dll"), b"MZ").unwrap();
        assert!(is_lmb_root(&post));

        // Future LMB folder identified only by release-manifest.json containing "larp-abi-1".
        let future = tmp.join("future_lmb");
        std::fs::create_dir_all(&future).unwrap();
        std::fs::write(
            future.join("release-manifest.json"),
            r#"{"abi":"larp-abi-1","version":"1.2.0"}"#,
        )
        .unwrap();
        assert!(is_lmb_root(&future));

        // Non-LMB LarpCity folder with an unrelated release-manifest.json must NOT match.
        let larpcity = tmp.join("larpcity");
        std::fs::create_dir_all(larpcity.join("bin")).unwrap();
        std::fs::write(larpcity.join("bin").join("larp.exe"), b"MZ").unwrap();
        std::fs::write(larpcity.join("options.ini"), b"preset=default\n").unwrap();
        std::fs::write(
            larpcity.join("release-manifest.json"),
            r#"{"version":"1.0.0"}"#,
        )
        .unwrap();
        assert!(!is_lmb_root(&larpcity));

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn cnf_v2_detection_isolation_and_top_notch_dlss5_opt_out() {
        assert!(is_cnf_exe_name("cnf.exe"));
        assert!(is_cnf_exe_name("cnf-ee424ca0e9.exe"));
        assert!(!is_cnf_exe_name("cnf-launcher.exe"));
        assert!(!is_larp_exe_name("cnf.exe"));

        let tmp = std::env::temp_dir().join(format!("m0_cnf_inj_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(tmp.join("bin")).unwrap();
        assert!(!is_cnf_root(&tmp));
        std::fs::write(tmp.join("bin").join("cnf.exe"), b"MZ").unwrap();
        assert!(is_cnf_root(&tmp));

        // Top-Notch with dlss5_neural_opt_out writes neural_rendering = off while keeping Ultra RT/Textures.
        let mut hw = HardwareProfile::default();
        hw.is_nvidia = true;
        hw.is_amd = false;
        hw.vram_mb = 16_384;
        let mut cfg = crate::config::BoostConfig::for_hardware(&hw);
        cfg.ultra_rt_visuals = true;
        cfg.dlss5_neural_opt_out = true;
        cfg.mark_vodka_sync(crate::config::VodkaSyncMask::ALL);

        let v_ini = tmp.join("vodka_settings.ini");
        std::fs::write(&v_ini, "[picture]\nneural_rendering = on\n").unwrap();
        sync_vodka_settings_ini_at(&v_ini, &cfg, &hw).unwrap();
        let v_txt = std::fs::read_to_string(&v_ini).unwrap();
        assert!(v_txt.contains("neural_rendering = off"), "{v_txt}");
        assert!(v_txt.contains("global_illumination_quality = ultra"), "{v_txt}");
        assert!(v_txt.contains("reflection_quality = ultra"), "{v_txt}");
        assert!(v_txt.contains("texture_detail = full"), "{v_txt}");

        let b_ini = tmp.join("bogdy_settings.ini");
        std::fs::write(&b_ini, "[picture]\nneural_rendering = on\n[untested]\n").unwrap();
        sync_bogdy_settings_ini_at(&b_ini, &cfg, &hw).unwrap();
        let b_txt = std::fs::read_to_string(&b_ini).unwrap();
        assert!(b_txt.contains("neural_rendering = off"), "{b_txt}");
        assert!(b_txt.contains("texture_detail = full"), "{b_txt}");

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
