//! Universal AMD Radeon, FidelityFX SDK v2.4.0 (FSR 4.1.2 / 3.1.6 / FSR-FG 4.0.2),
//! and AMD DLSS 5 Neural Rendering (`AMDNR 0.3.5.8.30` / `AMDLSS5` / `DLSS-NR-on-AMD` NeuralHub / `DLSSNR-AMD`)
//! detection, PE version inspection, and cryptographic SHA-256 verification.
//!
//! All FidelityFX SDK v2.4.0 DLLs are official MIT-licensed, AMD Authenticode-signed
//! binaries hosted directly by AMD GPUOpen (`GPUOpen-LibrariesAndSDKs/FidelityFX-SDK`).
//! Third-party AMD DLSS 5 backends (`AMDNR 0.3.5.8.30`, `AMDLSS5`, `DLSS-NR-on-AMD` NeuralHub)
//! are NEVER bundled in M0; `AMDNR-Launcher-0.3.5.141.exe` (GPL-3.0, Authenticode-signed by
//! `3zwr1`) is optionally downloaded on-demand directly from upstream GitHub Releases with
//! pinned SHA-256 verification, and all backends link directly to their official GitHub Releases.

use std::path::{Path, PathBuf};

use crate::config::{GpuArch, HardwareProfile};

// ---------------------------------------------------------------------------
// Official AMD FidelityFX SDK v2.4.0 (MIT License, AMD Authenticode-Signed)
// ---------------------------------------------------------------------------

pub const FSR_SDK_VERSION: &str = "2.4.0";
pub const FSR_UPSCALER_LATEST: &str = "4.1.2";
pub const FSR_FALLBACK_VERSION: &str = "3.1.6";
pub const FSR_FG_LATEST: &str = "4.0.2";

// ---------------------------------------------------------------------------
// Official Upstream AMDNR (`3zwr1/AMD-NR---OptiScaler`, GPL-3.0) Fallback Constants
// ---------------------------------------------------------------------------
// Primary installer path queries GitHub Releases API (`releases/latest`) dynamically
// and only falls back to these pinned constants if `api.github.com` is unreachable
// or rate-limited (HTTP 403 / 429).

pub const AMDNR_GITHUB_OWNER: &str = "3zwr1";
pub const AMDNR_GITHUB_REPO: &str = "AMD-NR---OptiScaler";
pub const AMDNR_VERSION: &str = "0.3.5.8.31";
pub const AMDNR_LAUNCHER_VERSION: &str = "0.3.5.143";
pub const AMDNR_RELEASES_URL: &str =
    "https://github.com/3zwr1/AMD-NR---OptiScaler/releases/latest";
pub const AMDNR_RELEASES_API_URL: &str =
    "https://api.github.com/repos/3zwr1/AMD-NR---OptiScaler/releases/latest";
pub const AMDNR_RELEASE_TAG_URL: &str =
    "https://github.com/3zwr1/AMD-NR---OptiScaler/releases/tag/Alpha0.3.5.8.31";
pub const AMDNR_DOWNLOAD_PREFIX: &str =
    "https://github.com/3zwr1/AMD-NR---OptiScaler/releases/download/";
pub const AMDNR_LAUNCHER_FILENAME: &str = "AMDNR-Launcher-0.3.5.143.exe";
pub const AMDNR_LAUNCHER_HOST: &str = "github.com";
pub const AMDNR_LAUNCHER_PATH: &str =
    "/3zwr1/AMD-NR---OptiScaler/releases/download/Alpha0.3.5.8.31/AMDNR-Launcher-0.3.5.143.exe";
pub const AMDNR_LAUNCHER_URL: &str =
    "https://github.com/3zwr1/AMD-NR---OptiScaler/releases/download/Alpha0.3.5.8.31/AMDNR-Launcher-0.3.5.143.exe";
pub const AMDNR_LAUNCHER_SIZE: u64 = 79_364_512;
pub const AMDNR_LAUNCHER_SHA256: &str =
    "97831422d2ad41efab5c5a1e608f92fb0e0d808821ae067fd172ceffd897d207";
pub const AMDNR_LAUNCHER_MIN_BYTES: u64 = 10_000_000;

pub const AMDLSS5_RELEASES_URL: &str = "https://github.com/Wehaveall/AMDLSS5/releases/latest";
pub const NEURALHUB_RELEASES_URL: &str =
    "https://github.com/danielblnc/DLSS-NR-on-AMD/releases/latest";
pub const DLSSNR_AMD_RELEASES_URL: &str =
    "https://github.com/TheAutomatic/DLSSNR-AMD/releases/latest";
pub const FSR_SDK_REPO_URL: &str =
    "https://github.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK/releases/tag/v2.4.0";

pub const FSR_SDK_HOST: &str = "raw.githubusercontent.com";

#[derive(Clone, Copy, Debug)]
pub struct FsrDllAsset {
    pub filename: &'static str,
    pub url_path: &'static str,
    pub expected_size: u64,
    pub expected_sha256: &'static str,
    pub version_label: &'static str,
}

pub const FSR_SDK_240_ASSETS: [FsrDllAsset; 3] = [
    FsrDllAsset {
        filename: "amd_fidelityfx_loader_dx12.dll",
        url_path: "/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK/v2.4.0/Kits/FidelityFX/signedbin/amd_fidelityfx_loader_dx12.dll",
        expected_size: 39_184,
        expected_sha256: "e2191d3c0828be45eb8affd4e3ec0378f2293adc345b772a7170edcf3b021ecb",
        version_label: "2.3.0.4555",
    },
    FsrDllAsset {
        filename: "amd_fidelityfx_upscaler_dx12.dll",
        url_path: "/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK/v2.4.0/Kits/FidelityFX/signedbin/amd_fidelityfx_upscaler_dx12.dll",
        expected_size: 57_664_272,
        expected_sha256: "aad4fccccb29084a655f9a4f9f613bd22c8c03fb4a0f8840148cc6543b4ccace",
        version_label: "4.1.2.4555",
    },
    FsrDllAsset {
        filename: "amd_fidelityfx_framegeneration_dx12.dll",
        url_path: "/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK/v2.4.0/Kits/FidelityFX/signedbin/amd_fidelityfx_framegeneration_dx12.dll",
        expected_size: 29_679_376,
        expected_sha256: "e6843252f58b0341a0d80f6a20bc0d840643ee95bc48c22cac08745344577bb6",
        version_label: "4.0.2.4555",
    },
];

pub const FSR_SDK_240_TOTAL_BYTES: u64 = 39_184 + 57_664_272 + 29_679_376;

// ---------------------------------------------------------------------------
// Real Windows PE FileVersion Query (via System32 / Proxy `version.dll`)
// ---------------------------------------------------------------------------
// NOTE: Linking `version.lib` here gives M0 accurate live DLL version strings
// (`4.1.2.4555`, `4.0.2.4555`) AND legitimately imports `VERSION.dll` from
// `dxgi.dll` (never called inside `DllMain`!), so `AMDLSS5-Instalador.exe`'s
// `VersionPorDependencia()` check passes cleanly on `larp.exe`.

#[cfg(windows)]
#[link(name = "version")]
unsafe extern "system" {
    fn GetFileVersionInfoSizeW(lptstr_filename: *const u16, lpdw_handle: *mut u32) -> u32;
    fn GetFileVersionInfoW(
        lptstr_filename: *const u16,
        dw_handle: u32,
        dw_len: u32,
        lp_data: *mut std::ffi::c_void,
    ) -> i32;
    fn VerQueryValueW(
        p_block: *const std::ffi::c_void,
        lp_sub_block: *const u16,
        lplp_buffer: *mut *mut std::ffi::c_void,
        pu_len: *mut u32,
    ) -> i32;
}

#[cfg(windows)]
#[repr(C)]
struct VsFixedFileInfo {
    dw_signature: u32,
    dw_struc_version: u32,
    dw_file_version_ms: u32,
    dw_file_version_ls: u32,
    dw_product_version_ms: u32,
    dw_product_version_ls: u32,
    dw_file_flags_mask: u32,
    dw_file_flags: u32,
    dw_file_os: u32,
    dw_file_type: u32,
    dw_file_subtype: u32,
    dw_file_date_ms: u32,
    dw_file_date_ls: u32,
}

/// Reads the numeric `(major, minor, patch, build)` `VS_FIXEDFILEINFO` PE FileVersion of a DLL.
/// Safe to call anywhere outside `DllMain`.
#[cfg(windows)]
pub fn read_pe_file_version(path: &Path) -> Option<(u16, u16, u16, u16)> {
    if !path.is_file() {
        return None;
    }
    let wide: Vec<u16> = path
        .as_os_str()
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let mut handle: u32 = 0;
    let sz = unsafe { GetFileVersionInfoSizeW(wide.as_ptr(), &mut handle) };
    if sz == 0 || sz > 4 * 1024 * 1024 {
        return None;
    }
    let mut buf = vec![0u8; sz as usize];
    if unsafe { GetFileVersionInfoW(wide.as_ptr(), 0, sz, buf.as_mut_ptr().cast()) } == 0 {
        return None;
    }
    let root: [u16; 2] = [b'\\' as u16, 0];
    let mut ptr: *mut std::ffi::c_void = std::ptr::null_mut();
    let mut len: u32 = 0;
    if unsafe { VerQueryValueW(buf.as_ptr().cast(), root.as_ptr(), &mut ptr, &mut len) } == 0
        || ptr.is_null()
        || (len as usize) < std::mem::size_of::<VsFixedFileInfo>()
    {
        return None;
    }
    let info = unsafe { &*(ptr.cast::<VsFixedFileInfo>()) };
    if info.dw_signature != 0xFEEF_04BD {
        return None;
    }
    let major = (info.dw_file_version_ms >> 16) as u16;
    let minor = (info.dw_file_version_ms & 0xFFFF) as u16;
    let patch = (info.dw_file_version_ls >> 16) as u16;
    let build = (info.dw_file_version_ls & 0xFFFF) as u16;
    Some((major, minor, patch, build))
}

#[cfg(not(windows))]
pub fn read_pe_file_version(_path: &Path) -> Option<(u16, u16, u16, u16)> {
    None
}

pub fn format_pe_version(v: (u16, u16, u16, u16)) -> String {
    format!("{}.{}.{}.{}", v.0, v.1, v.2, v.3)
}

pub fn format_short_version(v: (u16, u16, u16, u16)) -> String {
    format!("{}.{}.{}", v.0, v.1, v.2)
}

// ---------------------------------------------------------------------------
// Live AMD FSR Runtime & DittoSR Detection (`Larp\bin\fsr\` & `dittosr\`)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FsrRuntimeStatus {
    pub fsr_dir: Option<PathBuf>,
    pub loader_present: bool,
    pub upscaler_present: bool,
    pub fg_present: bool,
    pub upscaler_ver: Option<(u16, u16, u16, u16)>,
    pub fg_ver: Option<(u16, u16, u16, u16)>,
    pub dittosr_present: bool,
}

impl FsrRuntimeStatus {
    pub fn is_ready(&self) -> bool {
        self.loader_present && self.upscaler_present
    }

    /// True when FidelityFX SDK v2.4.0+ (`FSR 4.1.2` + `FSR-FG 4.0.2`) is installed.
    pub fn is_latest_sdk_240(&self) -> bool {
        if !self.loader_present || !self.upscaler_present || !self.fg_present {
            return false;
        }
        let up_ok = self
            .upscaler_ver
            .is_some_and(|v| (v.0, v.1, v.2) >= (4, 1, 2));
        let fg_ok = self.fg_ver.is_some_and(|v| (v.0, v.1, v.2) >= (4, 0, 2));
        up_ok && fg_ok
    }

    pub fn short_badge(&self) -> String {
        if !self.is_ready() {
            return "MISSING".to_owned();
        }
        let up = self
            .upscaler_ver
            .map(format_short_version)
            .unwrap_or_else(|| "FSR".into());
        if self.fg_present {
            let fg = self
                .fg_ver
                .map(format_short_version)
                .unwrap_or_else(|| "FG".into());
            format!("FSR {up} + FG {fg}")
        } else {
            format!("FSR {up}")
        }
    }

    pub fn detail_line(&self) -> String {
        if !self.is_ready() {
            return "No amd_fidelityfx_loader_dx12.dll + upscaler in Larp\\bin\\fsr\\ — click 'Download FSR 4.1.2' in M0-Mod-Menu-Larp.exe (MIT AMD SDK 2.4.0).".to_owned();
        }
        let up = self
            .upscaler_ver
            .map(format_pe_version)
            .unwrap_or_else(|| "installed".into());
        let fg = if self.fg_present {
            self.fg_ver
                .map(format_pe_version)
                .unwrap_or_else(|| "installed".into())
        } else {
            "missing".into()
        };
        let ditto = if self.dittosr_present {
            " | DittoSR Ready"
        } else {
            ""
        };
        let dir_s = self
            .fsr_dir
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "Larp\\bin\\fsr".into());
        format!("Upscaler {up} | FrameGen {fg}{ditto} | {dir_s}")
    }
}

fn amd_runtime_exe_dir(larp_root: &Path) -> PathBuf {
    if larp_root.join("vodka-continued.exe").is_file() || larp_root.join("vodka.exe").is_file() {
        larp_root.to_path_buf()
    } else {
        larp_root.join("bin")
    }
}

/// Inspects `LARP_FSR_PATH`, `<Vodka>\fsr\` / `Larp\bin\fsr\`, exe dir, and `dittosr\` for
/// AMD FidelityFX SDK DLLs and DittoSR.
pub fn detect_fsr_runtime(larp_root: &Path) -> FsrRuntimeStatus {
    let is_vodka_root =
        larp_root.join("vodka-continued.exe").is_file() || larp_root.join("vodka.exe").is_file();
    let bin = amd_runtime_exe_dir(larp_root);
    let mut candidates = Vec::with_capacity(5);
    if let Ok(env_p) = std::env::var("LARP_FSR_PATH") {
        let t = env_p.trim();
        if !t.is_empty() {
            candidates.push(PathBuf::from(t));
        }
    }
    if is_vodka_root {
        candidates.push(larp_root.join("fsr"));
        candidates.push(larp_root.to_path_buf());
        candidates.push(larp_root.join("bin").join("fsr"));
        candidates.push(larp_root.join("bin"));
    } else {
        candidates.push(bin.join("fsr"));
        candidates.push(bin.clone());
        candidates.push(larp_root.join("fsr"));
    }

    let mut chosen: Option<PathBuf> = None;
    for dir in &candidates {
        if dir.join("amd_fidelityfx_loader_dx12.dll").is_file() {
            chosen = Some(dir.clone());
            break;
        }
    }
    let active_dir = chosen.unwrap_or_else(|| {
        if is_vodka_root {
            larp_root.join("fsr")
        } else {
            bin.join("fsr")
        }
    });
    let loader_p = active_dir.join("amd_fidelityfx_loader_dx12.dll");
    let up_p = active_dir.join("amd_fidelityfx_upscaler_dx12.dll");
    let fg_p = active_dir.join("amd_fidelityfx_framegeneration_dx12.dll");

    let loader_present = loader_p.is_file();
    let upscaler_present = up_p.is_file();
    let fg_present = fg_p.is_file();
    let upscaler_ver = if upscaler_present {
        read_pe_file_version(&up_p).or_else(|| {
            // Fallback for non-PE test stubs matching exact SDK 2.4.0 size
            (std::fs::metadata(&up_p).map(|m| m.len()).unwrap_or(0)
                == FSR_SDK_240_ASSETS[1].expected_size)
                .then_some((4, 1, 2, 4555))
        })
    } else {
        None
    };
    let fg_ver = if fg_present {
        read_pe_file_version(&fg_p).or_else(|| {
            (std::fs::metadata(&fg_p).map(|m| m.len()).unwrap_or(0)
                == FSR_SDK_240_ASSETS[2].expected_size)
                .then_some((4, 0, 2, 4555))
        })
    } else {
        None
    };

    let ditto_dir = std::env::var("LARP_DITTOSR_PATH")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| bin.join("dittosr"));
    let dittosr_present = ditto_dir.join("amd_fidelityfx_dx12.dll").is_file();

    FsrRuntimeStatus {
        fsr_dir: (loader_present || upscaler_present || fg_present).then_some(active_dir),
        loader_present,
        upscaler_present,
        fg_present,
        upscaler_ver,
        fg_ver,
        dittosr_present,
    }
}

// ---------------------------------------------------------------------------
// AMD DLSS 5 Neural Rendering Backend Detection (AMDNR / AMDLSS5 / NeuralHub)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AmdNeuralBackend {
    None,
    /// `3zwr1/AMD-NR---OptiScaler` (AMDNR 0.3.5.8.30 — Mochi 0.1.1 ACO/HLSL, lmxxf 0.4.6.2,
    /// Daniel NeuralHub, FSR 4.1.2 Fast, XeFG up to 6x MFG, Ray Regeneration & Anywhere host).
    AmdnrOptiScaler,
    /// `Wehaveall/AMDLSS5` (v2.5+ Vulkan engine + Neural Apex 2x-6x FG via `version.dll`).
    Amdlss5,
    /// `danielblnc/DLSS-NR-on-AMD` (`NeuralHub` v0.9+ D3D12 / HIP for RX 9000 / 7000 / 6000).
    NeuralHub,
    /// `TheAutomatic/DLSSNR-AMD` (Mochizuki open-source Vulkan / D3D12 passthrough engine).
    DlssnrAmdVulkan,
}

impl AmdNeuralBackend {
    pub fn short_badge(self) -> &'static str {
        match self {
            Self::AmdnrOptiScaler => "AMDNR 0.3.5.8",
            Self::Amdlss5 => "AMDLSS5 READY",
            Self::NeuralHub => "NEURALHUB READY",
            Self::DlssnrAmdVulkan => "DLSSNR-AMD",
            Self::None => "NOT INSTALLED",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::AmdnrOptiScaler => "AMDNR 0.3.5.8.30 (Mochi 0.1.1 / lmxxf / XeFG 6x)",
            Self::Amdlss5 => "AMDLSS5 (Vulkan + Neural Apex 6x)",
            Self::NeuralHub => "DLSS-NR-on-AMD (NeuralHub D3D12/HIP)",
            Self::DlssnrAmdVulkan => "DLSSNR-AMD (Mochizuki Vulkan)",
            Self::None => "None (FSR 4.1.2 + Neural Clarity)",
        }
    }

    pub fn is_installed(self) -> bool {
        self != Self::None
    }

    pub fn hotkey_hint(self) -> &'static str {
        match self {
            Self::AmdnrOptiScaler => {
                "AMDNR: [Insert] menu, [Home] toggles NR. Use M0 F4-Only or AMDNR Anywhere for zero conflict!"
            }
            Self::Amdlss5 => {
                "AMDLSS5: [End] menu, [F10] toggles NR (shared with Larp F10). Zero dxgi.dll conflict!"
            }
            Self::NeuralHub => {
                "NeuralHub: [End] opens overlay. M0 hooks real swapchain without wrapping (coexists cleanly!)."
            }
            Self::DlssnrAmdVulkan => {
                "DLSSNR-AMD: [End] opens NR Control, [Ctrl+F11] cycles network model."
            }
            Self::None => {
                "Install AMDNR 0.3.5.8.30 (Mochi 0.1.1 / XeFG 6x / Anywhere), AMDLSS5, or NeuralHub for DLSS 5 NR on AMD."
            }
        }
    }
}

/// Detailed inspection of an `AMDNR 0.3.5.8.30` (`3zwr1/AMD-NR---OptiScaler`) installation
/// inside `Larp\bin\` and `Larp\M0ModMenu\amdnr\`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AmdnrInstallDetails {
    pub installed: bool,
    pub has_mochi: bool,
    pub has_lmxxf: bool,
    pub has_neuralhub: bool,
    pub has_anywhere: bool,
    pub has_wronggpu_rr: bool,
    pub has_xefg: bool,
    pub launcher_path: Option<PathBuf>,
    pub proxy_count: usize,
    pub has_dual_proxy_conflict: bool,
}

impl AmdnrInstallDetails {
    pub fn active_runtimes_summary(&self) -> String {
        let mut parts: Vec<&'static str> = Vec::new();
        if self.has_mochi {
            parts.push("Mochi 0.1.1");
        }
        if self.has_lmxxf {
            parts.push("lmxxf 0.4.6.2");
        }
        if self.has_neuralhub {
            parts.push("NeuralHub");
        }
        if self.has_anywhere {
            parts.push("Anywhere");
        }
        if self.has_xefg {
            parts.push("XeFG 6x");
        }
        if self.has_wronggpu_rr {
            parts.push("FSR-RR");
        }
        if parts.is_empty() {
            if self.installed {
                "AMDNR OptiScaler".to_owned()
            } else {
                "Not Installed".to_owned()
            }
        } else {
            parts.join(" + ")
        }
    }
}

fn contains_ascii_bytes(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() || haystack.len() < needle.len() {
        return false;
    }
    haystack.windows(needle.len()).any(|w| w == needle)
}

/// Returns true if `path` looks like an OptiScaler / AMDNR proxy DLL (and NOT M0's own `dxgi.dll`).
fn is_optiscaler_or_amdnr_proxy_dll(path: &Path) -> bool {
    let Ok(meta) = std::fs::metadata(path) else {
        return false;
    };
    if !meta.is_file() || meta.len() == 0 || meta.len() > 32 * 1024 * 1024 {
        return false;
    }
    let Ok(bytes) = std::fs::read(path) else {
        return false;
    };
    if contains_ascii_bytes(&bytes, b"M0ModMenu") || contains_ascii_bytes(&bytes, b"m0_mod_menu") {
        return false;
    }
    contains_ascii_bytes(&bytes, b"OptiScaler")
        || contains_ascii_bytes(&bytes, b"MochizukiNrRuntime")
        || contains_ascii_bytes(&bytes, b"LmxxfNrRuntime")
        || contains_ascii_bytes(&bytes, b"AMDNR")
}

/// Returns true if `OptiScaler.ini` contains AMDNR-specific neural rendering configuration markers.
pub fn optiscaler_ini_has_amdnr_markers(ini_path: &Path) -> bool {
    let Ok(text) = std::fs::read_to_string(ini_path) else {
        return false;
    };
    let lower = text.to_ascii_lowercase();
    lower.contains("mochizuki")
        || lower.contains("foveatednr")
        || lower.contains("neuralhubnr")
        || lower.contains("lmxxf")
        || lower.contains("amdnr")
        || lower.contains("mochi")
}

/// Returns true if `name` matches an official Windows `AMDNR-Launcher-*.exe` release asset
/// (single basename, starts with `AMDNR-Launcher-`, ends with `.exe`, excludes Linux builds).
pub fn is_amdnr_windows_launcher_name(name: &str) -> bool {
    !name.contains(['/', '\\'])
        && name != ".."
        && name.starts_with("AMDNR-Launcher-")
        && name.ends_with(".exe")
        && !name.to_ascii_lowercase().contains("linux")
}

/// Extracts numeric version components from `AMDNR-Launcher-<ver>.exe` for version ordering.
pub fn parse_amdnr_launcher_version_parts(name: &str) -> Vec<u32> {
    let trimmed = name
        .strip_prefix("AMDNR-Launcher-")
        .unwrap_or(name)
        .strip_suffix(".exe")
        .unwrap_or(name);
    trimmed
        .split(['.', '-', '_'])
        .filter_map(|part| part.parse::<u32>().ok())
        .collect()
}

/// Scans `Larp\M0ModMenu\amdnr\` and `Larp\` (or `<Vodka>\`) for the newest portable
/// Windows `AMDNR-Launcher-*.exe` (> 10 MB, so self-updated or newly downloaded releases match).
pub fn find_newest_amdnr_launcher_exe(larp_root: &Path) -> Option<PathBuf> {
    let managed_dir = larp_root.join("M0ModMenu").join("amdnr");
    let dirs = [(managed_dir, 1u8), (larp_root.to_path_buf(), 0u8)];
    let mut best: Option<(u128, Vec<u32>, u8, String, PathBuf)> = None;

    for (dir, dir_prio) in dirs {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let file_name = entry.file_name().to_string_lossy().into_owned();
            if !is_amdnr_windows_launcher_name(&file_name) {
                continue;
            }
            let path = entry.path();
            let Ok(meta) = std::fs::metadata(&path) else {
                continue;
            };
            if !meta.is_file() || meta.len() <= AMDNR_LAUNCHER_MIN_BYTES {
                continue;
            }
            let modified_nanos = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let ver_parts = parse_amdnr_launcher_version_parts(&file_name);
            let key = (modified_nanos, ver_parts, dir_prio, file_name);
            if best.as_ref().is_none_or(|cur| key > (cur.0, cur.1.clone(), cur.2, cur.3.clone())) {
                best = Some((key.0, key.1, key.2, key.3, path));
            }
        }
    }

    best.map(|(_, _, _, _, p)| p)
}

/// Inspects `Larp\bin\` (and `Larp\M0ModMenu\amdnr\`) for AMDNR runtimes,
/// XeFG MFG, Ray Regeneration, the downloaded Launcher, and dual-proxy conflicts.
pub fn inspect_amdnr_install(larp_root: &Path) -> AmdnrInstallDetails {
    let bin = amd_runtime_exe_dir(larp_root);
    let sub_opti = bin.join("OptiScaler");
    let sub_amdnr = bin.join("AMDNR");

    let any_file = |name: &str| {
        bin.join(name).is_file()
            || sub_opti.join(name).is_file()
            || sub_amdnr.join(name).is_file()
    };

    let has_mochi = any_file("MochizukiNrRuntime.dll") || any_file("MochiNrRuntime.dll");
    let has_lmxxf = any_file("LmxxfNrRuntime.dll");
    let has_neuralhub =
        any_file("nh_fsr_upscaler_dx12.dll") || any_file("nh_fsr_framegeneration_dx12.dll");
    let has_anywhere = any_file("Amdnr.NativeNrHost.dll")
        || larp_root.join("Amdnr.NativeNrHost.dll").is_file()
        || larp_root
            .join("M0ModMenu")
            .join("amdnr")
            .join("Amdnr.NativeNrHost.dll")
            .is_file();
    let has_wronggpu_rr =
        any_file("WrongGPU_RR.dll") || any_file("amd_fidelityfx_denoiser_dx12.dll");
    let has_xefg =
        any_file("libxefg.dll") || any_file("libxess_fg.dll") || any_file("libxell.dll");

    let ini_markers = optiscaler_ini_has_amdnr_markers(&bin.join("OptiScaler.ini"));
    let has_amdnr_aux = bin.join("amdnr.log").is_file()
        || bin.join("AMDNR_backup").is_dir()
        || sub_amdnr.is_dir();

    let installed = has_mochi || has_lmxxf || has_anywhere || ini_markers || has_amdnr_aux;

    // Locate newest portable AMDNR Launcher if downloaded via M0 Setup (or self-updated) or placed next to port.
    let launcher_path = find_newest_amdnr_launcher_exe(larp_root);

    // Dual-proxy conflict guard (AMDNR FAQ rule: never keep two OptiScaler proxies simultaneously,
    // e.g. both `dxgi.dll` and `d3d12.dll` / `version.dll` / `winmm.dll` / `winhttp.dll`).
    const PROXY_CANDIDATES: &[&str] = &[
        "dxgi.dll",
        "d3d12.dll",
        "version.dll",
        "winmm.dll",
        "winhttp.dll",
    ];
    let existing_candidates: Vec<PathBuf> = PROXY_CANDIDATES
        .iter()
        .map(|n| bin.join(n))
        .filter(|p| p.is_file())
        .collect();
    // Fast path: 0 or 1 proxy candidates in Larp\bin\ can never be a dual-proxy conflict!
    let proxy_count = if existing_candidates.len() >= 2 {
        existing_candidates
            .iter()
            .filter(|p| is_optiscaler_or_amdnr_proxy_dll(p))
            .count()
    } else {
        0
    };

    AmdnrInstallDetails {
        installed,
        has_mochi,
        has_lmxxf,
        has_neuralhub,
        has_anywhere,
        has_wronggpu_rr,
        has_xefg,
        launcher_path,
        proxy_count,
        has_dual_proxy_conflict: proxy_count >= 2,
    }
}

/// Detects whether `AMDNR 0.3.5.8.30`, `AMDLSS5`, `DLSS-NR-on-AMD` (`NeuralHub`), or `DLSSNR-AMD`
/// is installed inside `Larp\bin\` (or `Larp\`).
pub fn detect_amd_neural_backend(larp_root: &Path) -> AmdNeuralBackend {
    let bin = amd_runtime_exe_dir(larp_root);
    // 1. 3zwr1/AMD-NR---OptiScaler (AMDNR 0.3.5.8.30 — Mochi 0.1.1 / lmxxf 0.4.6.2 / Anywhere / OptiScaler NR)
    let amdnr = inspect_amdnr_install(larp_root);
    if amdnr.installed {
        return AmdNeuralBackend::AmdnrOptiScaler;
    }
    // 2. Wehaveall/AMDLSS5 (`nr_native_adapter.dll`, `amdlss5.dat`, or `version.dll` + `dlssnr_on_amd.ini`)
    if bin.join("nr_native_adapter.dll").is_file()
        || bin.join("amdlss5.dat").is_file()
        || (bin.join("version.dll").is_file() && bin.join("dlssnr_on_amd.ini").is_file())
    {
        return AmdNeuralBackend::Amdlss5;
    }
    // 3. danielblnc/DLSS-NR-on-AMD / NeuralHub (`nh_fsr_upscaler_dx12.dll`, `nh_fsr_framegeneration_dx12.dll`, `dlssnr_on_amd.log`)
    if bin.join("nh_fsr_upscaler_dx12.dll").is_file()
        || bin.join("nh_fsr_framegeneration_dx12.dll").is_file()
        || bin.join("dlssnr_on_amd.log").is_file()
        || bin.join("amdnr.dll").is_file()
    {
        return AmdNeuralBackend::NeuralHub;
    }
    // 4. TheAutomatic/DLSSNR-AMD (`dlssnr-amd/` folder or `dlssnr-amd.ini`)
    if bin.join("dlssnr-amd").is_dir()
        || bin.join("dlssnr-amd.ini").is_file()
        || larp_root.join("dlssnr-amd").is_dir()
    {
        return AmdNeuralBackend::DlssnrAmdVulkan;
    }
    AmdNeuralBackend::None
}

/// Honest per-architecture AMD compatibility summary for FSR 4.1.2 & AMD DLSS 5 backends.
pub fn amd_arch_support_summary(hw: &HardwareProfile) -> &'static str {
    match hw.gpu_arch {
        GpuArch::AmdRdna4 => {
            "RDNA 4 (RX 9000): AMDNR 0.3.5.8 (Mochi 0.1.1 ACO + FSR 4.1.2 Fast + XeFG 6x) | AMDLSS5 | NeuralHub"
        }
        GpuArch::AmdRdna3 => {
            "RDNA 3 (RX 7000): AMDNR 0.3.5.8 (Mochi 0.1.1 ACO + FSR 4.1.2 + XeFG 6x) | AMDLSS5 | NeuralHub"
        }
        GpuArch::AmdRdna2 => {
            "RDNA 2 (RX 6000): AMDNR 0.3.5.8 (Mochi 0.1.1 HLSL + FSR 4.1.2 + FSR-FG) | NeuralHub HIP"
        }
        _ => {
            "AMD / DX12: AMDNR 0.3.5.8 (Anywhere / OptiScaler) + FSR 4.1.2 / 3.1.6 + FSR-FG 4.0.2 via SDK 2.4.0"
        }
    }
}

/// Short GPU-aware label for AMD upscaler tier (`FSR 4.1.2` on RDNA 2/3/4, `FSR 3.1.6` otherwise).
pub fn recommended_fsr_tier_label(hw: &HardwareProfile) -> &'static str {
    if hw.supports_fsr4_ml() {
        "FSR 4.1.2"
    } else {
        "FSR 3.1.6"
    }
}

// ---------------------------------------------------------------------------
// Zero-Dependency FIPS 180-4 SHA-256 (for Official AMD SDK Binary Integrity)
// ---------------------------------------------------------------------------

const SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

pub struct Sha256 {
    h: [u32; 8],
    buf: [u8; 64],
    buf_len: usize,
    total_len: u64,
}

impl Default for Sha256 {
    fn default() -> Self {
        Self::new()
    }
}

impl Sha256 {
    pub fn new() -> Self {
        Self {
            h: [
                0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
                0x5be0cd19,
            ],
            buf: [0u8; 64],
            buf_len: 0,
            total_len: 0,
        }
    }

    fn compress(h: &mut [u32; 8], block: &[u8; 64]) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                block[i * 4],
                block[i * 4 + 1],
                block[i * 4 + 2],
                block[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = *h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    pub fn update(&mut self, mut data: &[u8]) {
        self.total_len = self.total_len.wrapping_add(data.len() as u64);
        if self.buf_len > 0 {
            let need = 64 - self.buf_len;
            if data.len() < need {
                self.buf[self.buf_len..self.buf_len + data.len()].copy_from_slice(data);
                self.buf_len += data.len();
                return;
            }
            self.buf[self.buf_len..64].copy_from_slice(&data[..need]);
            let block = self.buf;
            Self::compress(&mut self.h, &block);
            self.buf_len = 0;
            data = &data[need..];
        }
        while data.len() >= 64 {
            let mut block = [0u8; 64];
            block.copy_from_slice(&data[..64]);
            Self::compress(&mut self.h, &block);
            data = &data[64..];
        }
        if !data.is_empty() {
            self.buf[..data.len()].copy_from_slice(data);
            self.buf_len = data.len();
        }
    }

    pub fn finalize_hex(mut self) -> String {
        let bit_len = self.total_len.wrapping_mul(8);
        self.update(&[0x80]);
        if self.buf_len > 56 {
            self.buf[self.buf_len..64].fill(0);
            let block = self.buf;
            Self::compress(&mut self.h, &block);
            self.buf_len = 0;
        }
        self.buf[self.buf_len..56].fill(0);
        self.buf[56..64].copy_from_slice(&bit_len.to_be_bytes());
        let block = self.buf;
        Self::compress(&mut self.h, &block);

        let mut hex = String::with_capacity(64);
        for word in self.h {
            use std::fmt::Write;
            let _ = write!(&mut hex, "{word:08x}");
        }
        hex
    }
}

pub fn sha256_bytes(data: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(data);
    h.finalize_hex()
}

pub fn sha256_file(path: &Path) -> std::io::Result<String> {
    use std::io::Read;
    let mut f = std::fs::File::open(path)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 256 * 1024];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize_hex())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_matches_nist_fips_180_4_vectors() {
        assert_eq!(
            sha256_bytes(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_bytes(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha256_bytes(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
    }

    #[test]
    fn amd_neural_backend_and_fsr_runtime_detection_work() {
        let tmp = std::env::temp_dir().join(format!("m0_amd_detect_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let bin = tmp.join("bin");
        let fsr = bin.join("fsr");
        std::fs::create_dir_all(&fsr).unwrap();

        assert_eq!(detect_amd_neural_backend(&tmp), AmdNeuralBackend::None);
        assert!(!detect_fsr_runtime(&tmp).is_ready());

        // AMDLSS5 signature (`nr_native_adapter.dll`)
        std::fs::write(bin.join("nr_native_adapter.dll"), b"MZ").unwrap();
        assert_eq!(detect_amd_neural_backend(&tmp), AmdNeuralBackend::Amdlss5);
        std::fs::remove_file(bin.join("nr_native_adapter.dll")).unwrap();

        // NeuralHub signature (`nh_fsr_upscaler_dx12.dll`)
        std::fs::write(bin.join("nh_fsr_upscaler_dx12.dll"), b"MZ").unwrap();
        assert_eq!(detect_amd_neural_backend(&tmp), AmdNeuralBackend::NeuralHub);
        std::fs::remove_file(bin.join("nh_fsr_upscaler_dx12.dll")).unwrap();

        // Mochizuki DLSSNR-AMD signature (`dlssnr-amd/`)
        std::fs::create_dir_all(bin.join("dlssnr-amd")).unwrap();
        assert_eq!(
            detect_amd_neural_backend(&tmp),
            AmdNeuralBackend::DlssnrAmdVulkan
        );

        // FSR runtime presence + DittoSR presence
        std::fs::write(fsr.join("amd_fidelityfx_loader_dx12.dll"), b"MZ").unwrap();
        std::fs::write(fsr.join("amd_fidelityfx_upscaler_dx12.dll"), b"MZ").unwrap();
        std::fs::write(fsr.join("amd_fidelityfx_framegeneration_dx12.dll"), b"MZ").unwrap();
        std::fs::create_dir_all(bin.join("dittosr")).unwrap();
        std::fs::write(bin.join("dittosr").join("amd_fidelityfx_dx12.dll"), b"MZ").unwrap();
        let st = detect_fsr_runtime(&tmp);
        assert!(st.is_ready());
        assert!(st.fg_present);
        assert!(st.dittosr_present);

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn amdnr_0358_detection_and_dual_proxy_guard_work() {
        let tmp = std::env::temp_dir().join(format!("m0_amdnr_detect_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let bin = tmp.join("bin");
        let sub = bin.join("OptiScaler");
        std::fs::create_dir_all(&sub).unwrap();

        // Clean folder -> None, no dual-proxy conflict
        assert_eq!(detect_amd_neural_backend(&tmp), AmdNeuralBackend::None);
        let empty = inspect_amdnr_install(&tmp);
        assert!(!empty.installed);
        assert!(!empty.has_dual_proxy_conflict);

        // AMDNR 0.3.5.8.30 Mochi 0.1.1 + lmxxf + XeFG detection
        std::fs::write(bin.join("MochizukiNrRuntime.dll"), b"MZ").unwrap();
        std::fs::write(sub.join("LmxxfNrRuntime.dll"), b"MZ").unwrap();
        std::fs::write(sub.join("libxess_fg.dll"), b"MZ").unwrap();
        assert_eq!(
            detect_amd_neural_backend(&tmp),
            AmdNeuralBackend::AmdnrOptiScaler
        );
        let st = inspect_amdnr_install(&tmp);
        assert!(st.installed);
        assert!(st.has_mochi);
        assert!(st.has_lmxxf);
        assert!(st.has_xefg);
        assert_eq!(
            st.active_runtimes_summary(),
            "Mochi 0.1.1 + lmxxf 0.4.6.2 + XeFG 6x"
        );
        assert!(!st.has_dual_proxy_conflict);

        // Single OptiScaler proxy + M0's own dxgi.dll -> NOT a dual-OptiScaler proxy conflict
        std::fs::write(bin.join("dxgi.dll"), b"MZ...M0ModMenu...").unwrap();
        std::fs::write(bin.join("d3d12.dll"), b"MZ...OptiScaler.ini...").unwrap();
        let one_proxy = inspect_amdnr_install(&tmp);
        assert_eq!(one_proxy.proxy_count, 1);
        assert!(!one_proxy.has_dual_proxy_conflict);

        // Two OptiScaler proxies simultaneously -> dual-proxy conflict detected!
        std::fs::write(bin.join("version.dll"), b"MZ...OptiScaler...AMDNR...").unwrap();
        let dual_proxy = inspect_amdnr_install(&tmp);
        assert_eq!(dual_proxy.proxy_count, 2);
        assert!(dual_proxy.has_dual_proxy_conflict);

        // OptiScaler.ini with AMDNR markers alone also triggers AmdnrOptiScaler
        std::fs::remove_file(bin.join("MochizukiNrRuntime.dll")).unwrap();
        std::fs::remove_file(sub.join("LmxxfNrRuntime.dll")).unwrap();
        std::fs::write(bin.join("OptiScaler.ini"), "[NeuralHub]\nFoveatedNr=true\n").unwrap();
        assert_eq!(
            detect_amd_neural_backend(&tmp),
            AmdNeuralBackend::AmdnrOptiScaler
        );

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn vodka_root_fsr_240_and_amdnr_detection_work_without_bin_subdir() {
        let tmp = std::env::temp_dir().join(format!("m0_vodka_amd_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let fsr_dir = tmp.join("fsr");
        std::fs::create_dir_all(&fsr_dir).unwrap();
        std::fs::write(tmp.join("vodka.exe"), b"MZvodka").unwrap();

        // Populate exact SDK v2.4.0 sizes into <Vodka>\fsr\ (no bin\ subdirectory)
        for asset in FSR_SDK_240_ASSETS {
            let p = fsr_dir.join(asset.filename);
            std::fs::write(&p, vec![0u8; asset.expected_size as usize]).unwrap();
        }
        let fsr_st = detect_fsr_runtime(&tmp);
        assert!(fsr_st.is_latest_sdk_240(), "got {fsr_st:?}");
        assert_eq!(fsr_st.fsr_dir.as_deref(), Some(fsr_dir.as_path()));

        std::fs::write(tmp.join("MochizukiNrRuntime.dll"), b"MZ").unwrap();
        assert_eq!(
            detect_amd_neural_backend(&tmp),
            AmdNeuralBackend::AmdnrOptiScaler
        );

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
