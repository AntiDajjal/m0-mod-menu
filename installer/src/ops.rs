//! Self-contained M0 Mod Menu installation, uninstallation, payload verification,
//! hotkey configuration, and automatic Larp folder discovery (zero external scripts or dependencies).

use std::path::{Path, PathBuf};

use m0_mod_menu::config::{
    ActiveProfile, BoostConfig, HardwareProfile, Language, SmartPreset, vk_display_name,
};
use m0_mod_menu::injector;
use m0_mod_menu::neural_engine;

const DLSS5_RUNTIME_FILES: &[&str] = &[
    "nvngx.dll",
    "nvngx_dlssnr.dll",
    "nvngx_dlssg.dll",
    "Spout.dll",
    "SpoutDX.dll",
];

fn copy_dlss5_files(src_dir: &Path, dst_dir: &Path) -> Result<usize, String> {
    std::fs::create_dir_all(dst_dir)
        .map_err(|e| format!("Failed to create {}: {e}", dst_dir.display()))?;
    let mut copied = 0usize;
    for &name in DLSS5_RUNTIME_FILES {
        let src = src_dir.join(name);
        if src.is_file() {
            let dst = dst_dir.join(name);
            let need = !dst.is_file()
                || std::fs::metadata(&dst).map(|m| m.len()).unwrap_or(0)
                    != std::fs::metadata(&src).map(|m| m.len()).unwrap_or(0);
            if need {
                std::fs::copy(&src, &dst)
                    .map_err(|e| format!("Failed to copy {name}: {e}"))?;
                copied += 1;
            }
        }
    }
    Ok(copied)
}

/// Imports external NeuralScreen / DLSS 5 runtime DLLs (`nvngx.dll` + `nvngx_dlssnr.dll` + `Spout*.dll`)
/// from a user-selected folder (supports `native\`, `_internal\`, `neural\` subfolders) into `Larp\M0ModMenu\neural\`.
pub fn import_dlss5_runtime(larp_raw: &Path, src_raw: &Path) -> Result<Vec<String>, String> {
    let larp_dir = normalize_port_dir_any(larp_raw).ok_or_else(|| {
        format!(
            "Select a valid Larp / VODKA folder first (missing bin\\larp.exe or vodka.exe in {}).",
            larp_raw.display()
        )
    })?;
    let Some(found_src) = neural_engine::find_runtime_inside(src_raw) else {
        return Err(format!(
            "Could not find nvngx.dll + nvngx_dlssnr.dll inside:\r\n{}\r\n\r\nPlease select your extracted NeuralScreen folder (containing nvngx.dll and nvngx_dlssnr.dll).",
            src_raw.display()
        ));
    };
    let dst_neural = larp_dir.join("M0ModMenu").join("neural");
    let copied = copy_dlss5_files(&found_src, &dst_neural)?;
    let mut lines = vec![
        format!("Imported DLSS 5 Neural runtime from: {}", found_src.display()),
        format!("Installed ({copied} file(s) updated) -> {}", dst_neural.display()),
    ];
    match neural_engine::verify_runtime_dir_hashes(&dst_neural) {
        Ok(rep) if rep.all_match_pinned => {
            lines.push(format!(
                "SHA-256 VERIFIED: exact match with official perseval-BLR/NeuralScreen {} ({} DLL(s))!",
                neural_engine::NEURALSCREEN_RELEASE_VERSION,
                rep.files.len()
            ));
        }
        Ok(rep) => {
            let summary = rep
                .files
                .iter()
                .map(|f| format!("{}={}", f.name, &f.sha256[..12.min(f.sha256.len())]))
                .collect::<Vec<_>>()
                .join(", ");
            lines.push(format!(
                "SHA-256 Info: custom/different build from pinned NeuralScreen {} ({summary}).",
                neural_engine::NEURALSCREEN_RELEASE_VERSION
            ));
        }
        Err(e) => lines.push(format!("SHA-256 warning: {e}")),
    }
    lines.push("READY! In-game DLSS 5 Neural Engine is now unlocked.".into());
    Ok(lines)
}

/// Returns true if `Larp\M0ModMenu\neural\` already contains a ready DLSS 5 runtime.
pub fn is_dlss5_installed(larp_dir: &Path) -> bool {
    neural_engine::is_valid_runtime_dir(&larp_dir.join("M0ModMenu").join("neural"))
}

/// True when DLSS 5 Neural runtime is already installed, but its native DLL hashes do not
/// match the latest pinned upstream release (`NeuralScreen v2.7.1`, e.g., `v2.7.0` on disk).
pub fn is_dlss5_update_required(larp_dir: &Path) -> bool {
    if !is_dlss5_installed(larp_dir) {
        return false;
    }
    let neural_dir = larp_dir.join("M0ModMenu").join("neural");
    neural_engine::verify_runtime_dir_hashes(&neural_dir)
        .map(|r| !r.all_match_pinned)
        .unwrap_or(false)
}

/// Returns true if `Larp\bin\fsr\` already contains official AMD FidelityFX SDK v2.4.0+
/// (`FSR 4.1.2` + `FSR-FG 4.0.2`).
pub fn is_fsr_latest_installed(larp_dir: &Path) -> bool {
    m0_mod_menu::amd_support::detect_fsr_runtime(larp_dir).is_latest_sdk_240()
}

/// True when older FidelityFX FSR files are present in the install folder (`< SDK 2.4.0`).
pub fn is_fsr_update_required(larp_dir: &Path) -> bool {
    let fsr = m0_mod_menu::amd_support::detect_fsr_runtime(larp_dir);
    (fsr.loader_present || fsr.upscaler_present || fsr.fg_present) && !fsr.is_latest_sdk_240()
}

/// Returns the per-user fallback file storing the Setup launcher's selected UI language
/// (`%LOCALAPPDATA%\M0ModMenu\launcher_lang.txt`), used when no `M0Config.ini` exists yet.
fn launcher_lang_pref_path() -> Option<PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA").or_else(|| std::env::var_os("APPDATA"))?;
    Some(PathBuf::from(base).join("M0ModMenu").join("launcher_lang.txt"))
}

pub fn load_saved_launcher_language() -> Option<m0_mod_menu::config::Language> {
    let p = launcher_lang_pref_path()?;
    let txt = std::fs::read_to_string(p).ok()?;
    let trimmed = txt.trim();
    if trimmed.is_empty() {
        return None;
    }
    Some(m0_mod_menu::config::Language::from_name(trimmed))
}

pub fn save_launcher_language(lang: m0_mod_menu::config::Language) {
    if let Some(p) = launcher_lang_pref_path() {
        if let Some(parent) = p.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(p, lang.ini_val());
    }
}

fn launcher_theme_pref_path() -> Option<PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA").or_else(|| std::env::var_os("APPDATA"))?;
    Some(PathBuf::from(base).join("M0ModMenu").join("launcher_theme.txt"))
}

pub fn load_saved_launcher_theme() -> Option<crate::ui_state::LauncherTheme> {
    let p = launcher_theme_pref_path()?;
    let txt = std::fs::read_to_string(p).ok()?;
    let trimmed = txt.trim();
    if trimmed.is_empty() {
        return None;
    }
    Some(crate::ui_state::LauncherTheme::from_name(trimmed))
}

pub fn save_launcher_theme(theme: crate::ui_state::LauncherTheme) {
    if let Some(p) = launcher_theme_pref_path() {
        if let Some(parent) = p.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(p, theme.ini_val());
    }
}

fn launcher_close_on_play_pref_path() -> Option<PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA").or_else(|| std::env::var_os("APPDATA"))?;
    Some(
        PathBuf::from(base)
            .join("M0ModMenu")
            .join("launcher_close_on_play.txt"),
    )
}

pub fn load_saved_close_on_play() -> bool {
    let Some(p) = launcher_close_on_play_pref_path() else {
        return false;
    };
    let Ok(txt) = std::fs::read_to_string(p) else {
        return false;
    };
    matches!(txt.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes" | "on")
}

pub fn save_close_on_play(on: bool) {
    if let Some(p) = launcher_close_on_play_pref_path() {
        if let Some(parent) = p.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(p, if on { "1" } else { "0" });
    }
}

/// Checks recent `crashes.log` files (modified within the last 10 minutes) for the active edition.
/// Returns a short user-facing warning suggesting Safe Launch when a recent crash is found.
pub fn detect_recent_crash_log(raw_path: &Path, is_vodka: bool, is_bogdy: bool) -> Option<String> {
    let mut candidates = Vec::new();
    if is_bogdy {
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            let l = PathBuf::from(local).join("VIctoryBogdy");
            candidates.push(l.join("amd-preload-v1").join("logs").join("crashes.log"));
            candidates.push(l.join("logs").join("crashes.log"));
        }
        candidates.push(raw_path.join("logs").join("crashes.log"));
        candidates.push(raw_path.join("data").join("7952987A").join("temp").join("crashes.log"));
        candidates.push(raw_path.join("crashes.log"));
    } else if is_vodka {
        if let Some(vd) = normalize_vodka_dir(raw_path) {
            let dd = resolve_vodka_data_dir(&vd);
            candidates.push(dd.join("logs").join("crashes.log"));
            candidates.push(vd.join("logs").join("crashes.log"));
            candidates.push(vd.join("crashes.log"));
        }
    } else {
        candidates.push(raw_path.join("logs").join("crashes.log"));
        candidates.push(raw_path.join("data").join("7952987A").join("temp").join("crashes.log"));
        candidates.push(raw_path.join("crashes.log"));
    }

    let now = std::time::SystemTime::now();
    for p in candidates {
        let Ok(meta) = std::fs::metadata(&p) else {
            continue;
        };
        if !meta.is_file() || meta.len() == 0 {
            continue;
        }
        let Ok(mtime) = meta.modified() else {
            continue;
        };
        let Ok(age) = now.duration_since(mtime) else {
            continue;
        };
        if age.as_secs() <= 600 {
            let mins = age.as_secs() / 60;
            let age_str = if mins == 0 {
                format!("{}s ago", age.as_secs())
            } else {
                format!("{mins}m ago")
            };
            return Some(format!(
                "Recent crash detected ({age_str}) in crashes.log — try Safe Launch (No FG/RT)."
            ));
        }
    }
    None
}

/// Applies one-run Safe Launch recovery overrides to a launch environment vector without mutating
/// saved `settings.ini` or `M0Config.ini` (inspired by VIctory Bogdy Launcher 2.2.0 `safemode.rs`).
pub fn apply_safe_launch_env(envs: &mut Vec<(&'static str, String)>, is_bogdy: bool) {
    envs.retain(|(k, _)| {
        !matches!(
            *k,
            "BOGDY_PRESET_PS5"
                | "BOGDY_XESS_FG"
                | "BOGDY_RR_PREWARM_SR"
                | "LARP_PRESET_PS5"
                | "LARP_XESS_FG"
        )
    });
    let mut upsert = |k: &'static str, v: String| {
        if let Some(slot) = envs.iter_mut().find(|(ek, _)| *ek == k) {
            slot.1 = v;
        } else {
            envs.push((k, v));
        }
    };
    if is_bogdy {
        upsert("BOGDY_FRAME_GENERATION", "off".into());
        upsert("BOGDY_XESS_FG", "0".into());
        upsert("BOGDY_RR", "off".into());
        upsert("BOGDY_UPSCALER_SCALE", "0.5".into());
        upsert(
            "VICTORY_F10_START",
            "!frame_generation=off;!frame_generator=fsr;!upscaler=fsr;!fsr_version=3.1;!upscaler_mode=performance;!ray_tracing=off;!texture_detail=1 level down;!antilag2=off".into(),
        );
    } else {
        upsert("LARP_FRAME_GENERATION", "off".into());
        upsert("LARP_XESS_FG", "0".into());
        upsert("LARP_RT", "off".into());
        upsert("LARP_RR", "off".into());
        upsert("LARP_UPSCALER_SCALE", "0.5".into());
        upsert("LARP_MFG_UNLOCKER", "0".into());
    }
}

/// Launches the game once in Safe Launch recovery mode (FG=off, RT=off, RR=off, scale=0.5,
/// `BOGDY_PRESET_PS5` & `BOGDY_XESS_FG` stripped, stale `nr-session.lock` cleared) without
/// modifying any saved configuration file.
#[cfg(windows)]
pub fn safe_launch_game(
    raw_path: &Path,
    edition: crate::ui_state::AppEdition,
) -> Result<String, String> {
    use std::os::windows::process::CommandExt;
    use std::process::Stdio;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;

    if edition.is_bogdy() {
        let bogdy_dir = normalize_bogdy_dir(raw_path).ok_or_else(|| {
            format!(
                "Select a valid VIctory Bogdy folder first (missing victory-amd.exe in {}).",
                raw_path.display()
            )
        })?;
        if is_bogdy_running() {
            return Err(
                "victory-amd.exe is already running! Close the active game window before Safe Launch."
                    .into(),
            );
        }
        let bogdy_exe = bogdy_dir.join("victory-amd.exe");
        let game_dir = resolve_bogdy_game_dir(&bogdy_dir).ok_or_else(|| {
            "Could not locate game_scarlett_master.exe for VIctory Bogdy Safe Launch.".to_owned()
        })?;
        let data_dir = resolve_bogdy_data_dir();
        let cache_dir = resolve_bogdy_cache_dir();
        let _ = std::fs::create_dir_all(&data_dir);
        let _ = std::fs::create_dir_all(&cache_dir);
        let nr_lock = data_dir.join("7952987A").join("nr-session.lock");
        if nr_lock.is_file() {
            let _ = std::fs::remove_file(&nr_lock);
        }
        remove_zone_identifier(&bogdy_exe);
        let mut cmd = std::process::Command::new(&bogdy_exe);
        cmd.arg("run")
            .arg(game_dir.join("game_scarlett_master.exe"))
            .arg("--execute")
            .arg("--console")
            .arg("series-x")
            .arg("--")
            .arg("-skipToIIS")
            .current_dir(&bogdy_dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP);
        scrub_bogdy_env(&mut cmd);
        cmd.env("BOGDY_GAME_DIR", &game_dir);
        cmd.env("BOGDY_DATA_DIR", &data_dir);
        cmd.env("BOGDY_CACHE_DIR", &cache_dir);
        let mut hw = HardwareProfile::detect_basic();
        hw.probe_dxgi_now();
        let mut envs = bogdy_nvidia_direct_launch_env(&bogdy_dir, &hw);
        apply_safe_launch_env(&mut envs, true);
        for (k, v) in envs {
            cmd.env(k, v);
        }
        cmd.spawn()
            .map_err(|e| format!("Failed to start Safe Launch ({}): {e}", bogdy_exe.display()))?;
        return Ok(
            "Safe Launch started (VIctory Bogdy — FG/RT/RR OFF, scale 0.5; saved config untouched)."
                .into(),
        );
    }

    if edition.is_vodka() {
        let vodka_dir = normalize_vodka_dir(raw_path).ok_or_else(|| {
            format!(
                "Select a valid VODKA folder first (missing vodka-continued.exe / vodka.exe in {}).",
                raw_path.display()
            )
        })?;
        if is_vodka_running() {
            return Err(
                "vodka.exe / vodka-continued.exe is already running! Close the active game window before Safe Launch."
                    .into(),
            );
        }
        let _ = sync_vodka_continued_launcher_config(&vodka_dir);
        let vodka_exe = vodka_runtime_exe(&vodka_dir).ok_or_else(|| {
            format!(
                "Select a valid VODKA folder first (missing vodka-continued.exe / vodka.exe in {}).",
                vodka_dir.display()
            )
        })?;
        let exe_dir = vodka_exe
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| vodka_exe_dir(&vodka_dir));
        let cfg_txt = find_vodka_launcher_config(&vodka_dir)
            .and_then(|p| std::fs::read_to_string(p).ok())
            .unwrap_or_default();
        let game_dir = json_extract_string_field(&cfg_txt, "gameDir")
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
            .filter(|p| p.join("game_scarlett_master.exe").is_file())
            .or_else(|| {
                vodka_dir
                    .join("game_scarlett_master.exe")
                    .is_file()
                    .then(|| vodka_dir.clone())
            })
            .or_else(|| {
                vodka_dir
                    .parent()
                    .filter(|p| p.join("game_scarlett_master.exe").is_file())
                    .map(|p| p.to_path_buf())
            })
            .ok_or_else(|| {
                "Could not locate game_scarlett_master.exe for VODKA Safe Launch.".to_owned()
            })?;
        let data_dir = resolve_vodka_data_dir(&vodka_dir);
        let nr_lock = data_dir.join("7952987A").join("nr-session.lock");
        if nr_lock.is_file() {
            let _ = std::fs::remove_file(&nr_lock);
        }
        remove_zone_identifier(&vodka_exe);
        let mut cmd = std::process::Command::new(&vodka_exe);
        cmd.arg("run")
            .arg(game_dir.join("game_scarlett_master.exe"))
            .arg("--execute")
            .arg("--console")
            .arg("series-x")
            .arg("--")
            .arg("-skipToIIS")
            .current_dir(&exe_dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP);
        scrub_larp_env(&mut cmd);
        cmd.env("LARP_GAME_DIR", &game_dir);
        cmd.env("LARP_DATA_DIR", &data_dir);
        let mut hw = HardwareProfile::detect_basic();
        hw.probe_dxgi_now();
        let mut envs = vodka_direct_launch_env(&vodka_dir, &exe_dir, &cfg_txt, &hw);
        apply_safe_launch_env(&mut envs, false);
        for (k, v) in envs {
            cmd.env(k, v);
        }
        cmd.spawn()
            .map_err(|e| format!("Failed to start Safe Launch ({}): {e}", vodka_exe.display()))?;
        return Ok(
            "Safe Launch started (VODKA — FG/RT/RR OFF, scale 0.5; saved config untouched).".into(),
        );
    }

    // Larp / fallback
    let larp_dir = normalize_larp_dir(raw_path).ok_or_else(|| {
        format!(
            "Select a valid Larp folder first (missing bin\\larp.exe in {}).",
            raw_path.display()
        )
    })?;
    let nr_lock = larp_dir.join("data").join("7952987A").join("nr-session.lock");
    if nr_lock.is_file() && !is_larp_running() {
        let _ = std::fs::remove_file(&nr_lock);
    }
    let msg = launch_larp_game(&larp_dir, true)?;
    Ok(format!("Safe Launch (Series S): {msg}"))
}

#[cfg(not(windows))]
pub fn safe_launch_game(
    _raw_path: &Path,
    _edition: crate::ui_state::AppEdition,
) -> Result<String, String> {
    Err("Safe Launch is supported on Windows only.".into())
}

/// Detects any installed AMD DLSS 5 Neural Rendering backend (`AMDNR 0.3.5.8.30`, `AMDLSS5`,
/// `NeuralHub`, `DLSSNR-AMD`).
pub fn detect_amd_nr_backend(larp_dir: &Path) -> m0_mod_menu::amd_support::AmdNeuralBackend {
    m0_mod_menu::amd_support::detect_amd_neural_backend(larp_dir)
}

/// Returns the newest portable `AMDNR-Launcher-*.exe` (`> 10 MB`) inside
/// `Larp\M0ModMenu\amdnr\` or the port root (so dynamically resolved and self-updated builds match).
pub fn amdnr_launcher_path(larp_dir: &Path) -> Option<PathBuf> {
    m0_mod_menu::amd_support::find_newest_amdnr_launcher_exe(larp_dir)
}

/// True when an installed `AMDNR-Launcher-*.exe` is older than the pinned/latest fallback
/// (`AMDNR_LAUNCHER_VERSION`, e.g. `0.3.5.141` < `0.3.5.143`).
pub fn is_amdnr_update_required(larp_dir: &Path) -> bool {
    let Some(exe) = amdnr_launcher_path(larp_dir) else {
        return false;
    };
    let Some(file_name) = exe.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    let inst = m0_mod_menu::amd_support::parse_amdnr_launcher_version_parts(file_name);
    let latest = m0_mod_menu::amd_support::parse_amdnr_launcher_version_parts(
        m0_mod_menu::amd_support::AMDNR_LAUNCHER_VERSION,
    );
    !inst.is_empty() && !latest.is_empty() && inst < latest
}

/// Launches a SHA-256-verified local executable cleanly via Windows `ShellExecuteW`.
#[cfg(windows)]
pub fn launch_local_executable(exe_path: &Path) -> Result<String, String> {
    if !exe_path.is_file() {
        return Err(format!("Executable not found: {}", exe_path.display()));
    }
    let op: Vec<u16> = "open\0".encode_utf16().collect();
    let file_w: Vec<u16> = exe_path
        .as_os_str()
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let dir_w: Vec<u16> = exe_path
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .as_os_str()
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();

    #[link(name = "shell32")]
    unsafe extern "system" {
        fn ShellExecuteW(
            hwnd: *mut std::ffi::c_void,
            lp_operation: *const u16,
            lp_file: *const u16,
            lp_parameters: *const u16,
            lp_directory: *const u16,
            n_show_cmd: i32,
        ) -> isize;
    }

    let rc = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            op.as_ptr(),
            file_w.as_ptr(),
            std::ptr::null(),
            dir_w.as_ptr(),
            1, // SW_SHOWNORMAL
        )
    };
    if rc > 32 {
        Ok(format!("Launched {}", exe_path.display()))
    } else {
        Err(format!(
            "Failed to launch {} (ShellExecuteW code {rc})",
            exe_path.display()
        ))
    }
}

#[cfg(not(windows))]
pub fn launch_local_executable(_exe_path: &Path) -> Result<String, String> {
    Err("Launching Windows executables is supported on Windows only.".into())
}

/// Opens an HTTPS URL in the user's default browser via Windows `ShellExecuteW`.
#[cfg(windows)]
pub fn open_url_in_browser(url: &str) -> Result<String, String> {
    if !url.starts_with("https://") || url.bytes().any(|b| b < 0x20 || b == 0x7F) {
        return Err(format!("Refusing non-HTTPS or invalid URL: {url}"));
    }
    let op: Vec<u16> = "open".encode_utf16().chain(std::iter::once(0)).collect();
    let url_w: Vec<u16> = url.encode_utf16().chain(std::iter::once(0)).collect();
    let rc = unsafe {
        windows_sys::Win32::UI::Shell::ShellExecuteW(
            std::ptr::null_mut(),
            op.as_ptr(),
            url_w.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            1, // SW_SHOWNORMAL
        )
    } as isize;
    if rc > 32 {
        Ok(format!("Opened {url}"))
    } else {
        Err(format!("Failed opening URL {url} (code {rc})"))
    }
}

#[cfg(not(windows))]
pub fn open_url_in_browser(_url: &str) -> Result<String, String> {
    Err("Opening browser URLs is supported on Windows only.".into())
}

/// Opens a local folder in Windows Explorer via `ShellExecuteW`.
#[cfg(windows)]
pub fn open_folder_in_explorer(dir: &Path) -> Result<String, String> {
    let op: Vec<u16> = "open".encode_utf16().chain(std::iter::once(0)).collect();
    let dir_w: Vec<u16> = dir
        .as_os_str()
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let rc = unsafe {
        windows_sys::Win32::UI::Shell::ShellExecuteW(
            std::ptr::null_mut(),
            op.as_ptr(),
            dir_w.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            1, // SW_SHOWNORMAL
        )
    } as isize;
    if rc > 32 {
        Ok(format!("Opened {}", dir.display()))
    } else {
        Err(format!("Failed opening folder {} (code {rc})", dir.display()))
    }
}

#[cfg(not(windows))]
pub fn open_folder_in_explorer(_dir: &Path) -> Result<String, String> {
    Err("Opening folders is supported on Windows only.".into())
}

pub const DLSS5_RUNTIME_HOST: &str = neural_engine::NEURALSCREEN_ARCHIVE_HOST;
pub const DLSS5_RUNTIME_PATH: &str = neural_engine::NEURALSCREEN_ARCHIVE_PATH;
pub const DLSS5_RUNTIME_URL: &str = neural_engine::NEURALSCREEN_ARCHIVE_URL;
pub const DLSS5_RUNTIME_SHA256: &str = neural_engine::NEURALSCREEN_ARCHIVE_SHA256;
pub const DLSS5_RUNTIME_SIZE_BYTES: u64 = neural_engine::NEURALSCREEN_ARCHIVE_SIZE_BYTES;

pub(crate) fn crc32_ieee(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

pub(crate) fn is_unsafe_zip_entry_path(raw_name: &str) -> bool {
    if raw_name.starts_with('/') || raw_name.starts_with('\\') || raw_name.contains(':') {
        return true;
    }
    raw_name.split(['/', '\\']).any(|seg| seg == "..")
}

fn zip_entry_is_in_native_dir(raw_name: &str) -> bool {
    let norm = raw_name.replace('\\', "/").to_ascii_lowercase();
    let trimmed = norm.trim_start_matches("./");
    trimmed.starts_with("native/") || trimmed.contains("/native/")
}

/// Safely extracts ONLY the allowlisted DLSS 5 runtime DLLs (`nvngx.dll`, `nvngx_dlssnr.dll`,
/// `nvngx_dlssg.dll`, `Spout.dll`, `SpoutDX.dll`) from a standard ZIP archive with CRC-32 check.
#[cfg(test)]
pub fn extract_dlss5_zip(zip_path: &Path, dst_dir: &Path) -> Result<Vec<String>, String> {
    extract_dlss5_zip_verified(zip_path, dst_dir, false)
}

/// Safely extracts ONLY the 5 allowlisted native DLSS 5 DLLs from a ZIP archive (preferring
/// `native/` entries in official `perseval-BLR/NeuralScreen` releases, ignoring all `.py`/`.exe`/`.vbs`
/// files, and blocking zip-slip traversal). When `verify_pinned_sha256` is `true`, EVERY extracted
/// DLL is verified against its pinned NIST FIPS 180-4 SHA-256 BEFORE staging & atomic rename.
pub fn extract_dlss5_zip_verified(
    zip_path: &Path,
    dst_dir: &Path,
    verify_pinned_sha256: bool,
) -> Result<Vec<String>, String> {
    use std::io::{Read, Seek, SeekFrom};

    #[derive(Clone, Copy)]
    struct ZipCandidate {
        canon_name: &'static str,
        method: u16,
        expected_crc: u32,
        comp_size: usize,
        uncomp_size: usize,
        lfh_offset: u64,
        in_native_dir: bool,
    }

    let mut f = std::fs::File::open(zip_path)
        .map_err(|e| format!("Failed to open downloaded archive: {e}"))?;
    let file_len = f
        .metadata()
        .map_err(|e| format!("Failed to stat archive: {e}"))?
        .len();
    if file_len < 22 {
        return Err("Downloaded archive is truncated or empty.".into());
    }

    let tail_len = file_len.min(65_557) as usize;
    f.seek(SeekFrom::Start(file_len - tail_len as u64))
        .map_err(|e| format!("Seek failed: {e}"))?;
    let mut tail = vec![0u8; tail_len];
    f.read_exact(&mut tail)
        .map_err(|e| format!("Read EOCD tail failed: {e}"))?;

    let eocd_rel = (0..=tail_len.saturating_sub(22))
        .rev()
        .find(|&i| &tail[i..i + 4] == b"PK\x05\x06")
        .ok_or_else(|| "Downloaded file is not a valid ZIP archive (missing EOCD).".to_owned())?;

    let u16_le = |b: &[u8], o: usize| u16::from_le_bytes([b[o], b[o + 1]]);
    let u32_le = |b: &[u8], o: usize| u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);

    let cd_entries = u16_le(&tail, eocd_rel + 10) as usize;
    let cd_size = u32_le(&tail, eocd_rel + 12) as usize;
    let cd_offset = u64::from(u32_le(&tail, eocd_rel + 16));
    if cd_offset + cd_size as u64 > file_len || cd_size > 16 * 1024 * 1024 {
        return Err("ZIP central directory bounds are invalid.".into());
    }

    f.seek(SeekFrom::Start(cd_offset))
        .map_err(|e| format!("Seek central directory failed: {e}"))?;
    let mut cd = vec![0u8; cd_size];
    f.read_exact(&mut cd)
        .map_err(|e| format!("Read central directory failed: {e}"))?;

    // Pass 1: Scan central directory and select at most one safe entry per allowlisted DLL,
    // strictly preferring `native/` entries (from official perseval-BLR/NeuralScreen archives).
    let mut selected: [Option<ZipCandidate>; 5] = [None; 5];
    let mut pos = 0usize;
    for _ in 0..cd_entries {
        if pos + 46 > cd.len() || &cd[pos..pos + 4] != b"PK\x01\x02" {
            break;
        }
        let method = u16_le(&cd, pos + 10);
        let expected_crc = u32_le(&cd, pos + 16);
        let comp_size = u32_le(&cd, pos + 20) as usize;
        let uncomp_size = u32_le(&cd, pos + 24) as usize;
        let name_len = u16_le(&cd, pos + 28) as usize;
        let extra_len = u16_le(&cd, pos + 30) as usize;
        let comment_len = u16_le(&cd, pos + 32) as usize;
        let lfh_offset = u64::from(u32_le(&cd, pos + 42));
        let next_pos = pos + 46 + name_len + extra_len + comment_len;
        if next_pos > cd.len() {
            break;
        }
        let raw_name = String::from_utf8_lossy(&cd[pos + 46..pos + 46 + name_len]);
        pos = next_pos;

        if is_unsafe_zip_entry_path(&raw_name) || raw_name.ends_with(['/', '\\']) {
            continue;
        }
        let base = raw_name.rsplit(['/', '\\']).next().unwrap_or("");
        let Some((slot_idx, &canon_name)) = DLSS5_RUNTIME_FILES
            .iter()
            .enumerate()
            .find(|(_, allow)| allow.eq_ignore_ascii_case(base))
        else {
            continue;
        };
        if uncomp_size > 512 * 1024 * 1024 || comp_size > 512 * 1024 * 1024 {
            return Err(format!("Unexpectedly large ZIP entry: {canon_name}"));
        }
        let in_native = zip_entry_is_in_native_dir(&raw_name);
        let replace = match selected[slot_idx] {
            None => true,
            Some(prev) => !prev.in_native_dir && in_native,
        };
        if replace {
            selected[slot_idx] = Some(ZipCandidate {
                canon_name,
                method,
                expected_crc,
                comp_size,
                uncomp_size,
                lfh_offset,
                in_native_dir: in_native,
            });
        }
    }

    if selected[0].is_none() || selected[1].is_none() {
        return Err(
            "Archive is missing required native/nvngx.dll or native/nvngx_dlssnr.dll.".into(),
        );
    }

    std::fs::create_dir_all(dst_dir)
        .map_err(|e| format!("Failed to create {}: {e}", dst_dir.display()))?;

    // Pass 2: Extract, verify CRC-32 + optional pinned SHA-256, and stage into `.part` files.
    // Any error triggers full rollback of every staged file before touching live DLLs!
    let mut staged: Vec<(PathBuf, PathBuf, String)> = Vec::new();
    let stage_res: Result<(), String> = (|| {
        for cand in selected.into_iter().flatten() {
            let canon_name = cand.canon_name;
            let mut lfh = [0u8; 30];
            f.seek(SeekFrom::Start(cand.lfh_offset))
                .map_err(|e| format!("Seek LFH for {canon_name} failed: {e}"))?;
            f.read_exact(&mut lfh)
                .map_err(|e| format!("Read LFH for {canon_name} failed: {e}"))?;
            if &lfh[0..4] != b"PK\x03\x04" {
                return Err(format!("Invalid ZIP local header for {canon_name}"));
            }
            let lfh_name_len = u16_le(&lfh, 26) as u64;
            let lfh_extra_len = u16_le(&lfh, 28) as u64;
            let data_off = cand.lfh_offset + 30 + lfh_name_len + lfh_extra_len;
            f.seek(SeekFrom::Start(data_off))
                .map_err(|e| format!("Seek data for {canon_name} failed: {e}"))?;

            let mut comp_buf = vec![0u8; cand.comp_size];
            f.read_exact(&mut comp_buf)
                .map_err(|e| format!("Read compressed {canon_name} failed: {e}"))?;

            let raw_out = match cand.method {
                0 => comp_buf,
                8 => {
                    let mut out = vec![0u8; cand.uncomp_size];
                    let (decoded, rc) = zlib_rs::decompress_slice(
                        &mut out,
                        &comp_buf,
                        zlib_rs::InflateConfig { window_bits: -15 },
                    );
                    if rc != zlib_rs::ReturnCode::Ok || decoded.len() != cand.uncomp_size {
                        return Err(format!(
                            "Deflate failed for {canon_name} (rc={rc:?}, got {} / {} bytes)",
                            decoded.len(),
                            cand.uncomp_size
                        ));
                    }
                    out
                }
                other => {
                    return Err(format!(
                        "Unsupported ZIP compression method {other} for {canon_name}"
                    ));
                }
            };

            let actual_crc = crc32_ieee(&raw_out);
            if actual_crc != cand.expected_crc {
                return Err(format!(
                    "CRC-32 mismatch for {canon_name} (expected 0x{:08X}, got 0x{actual_crc:08X}) — please retry download.",
                    cand.expected_crc
                ));
            }

            let actual_sha = m0_mod_menu::amd_support::sha256_bytes(&raw_out);
            if verify_pinned_sha256 {
                let expected_sha = neural_engine::pinned_dll_sha256(canon_name)
                    .ok_or_else(|| format!("No pinned SHA-256 registered for {canon_name}"))?;
                if !actual_sha.eq_ignore_ascii_case(expected_sha) {
                    return Err(format!(
                        "SHA-256 mismatch for {canon_name}!\r\nExpected: {expected_sha}\r\nActual:   {actual_sha}\r\nAborted install — no files were written."
                    ));
                }
            }

            let part_file = dst_dir.join(format!(".{canon_name}.part"));
            let dst_file = dst_dir.join(canon_name);
            std::fs::write(&part_file, &raw_out)
                .map_err(|e| format!("Failed to stage {}: {e}", part_file.display()))?;
            let short_sha = &actual_sha[..12.min(actual_sha.len())];
            let summary = if verify_pinned_sha256 {
                format!(
                    "{canon_name} ({:.2} MB, SHA-256 {short_sha}... OK)",
                    raw_out.len() as f64 / (1024.0 * 1024.0)
                )
            } else {
                format!(
                    "{canon_name} ({:.2} MB)",
                    raw_out.len() as f64 / (1024.0 * 1024.0)
                )
            };
            staged.push((part_file, dst_file, summary));
        }
        Ok(())
    })();

    if let Err(err) = stage_res {
        for (part_file, _, _) in &staged {
            let _ = std::fs::remove_file(part_file);
        }
        return Err(err);
    }

    // Pass 3: Commit all verified staged DLLs cleanly into dst_dir.
    let mut extracted = Vec::with_capacity(staged.len());
    for (part_file, dst_file, summary) in staged {
        if dst_file.exists() {
            let _ = std::fs::remove_file(&dst_file);
        }
        std::fs::rename(&part_file, &dst_file).map_err(|e| {
            let _ = std::fs::remove_file(&part_file);
            format!("Failed to install {}: {e}", dst_file.display())
        })?;
        // Strip Mark-of-the-Web ADS if Windows attached one.
        let zone = PathBuf::from(format!("{}:Zone.Identifier", dst_file.display()));
        let _ = std::fs::remove_file(&zone);
        extracted.push(summary);
    }

    if !neural_engine::is_valid_runtime_dir(dst_dir) {
        return Err("Archive extracted, but required nvngx.dll + nvngx_dlssnr.dll were missing.".into());
    }
    Ok(extracted)
}

/// Downloads the official upstream `perseval-BLR/NeuralScreen v2.7.1` archive
/// (`neuralscreen-v2.7.1-full.zip`) directly from GitHub via native `winhttp.dll` (streaming to
/// disk with live byte progress), verifies exact archive size & NIST FIPS 180-4 SHA-256, and
/// extracts ONLY the 5 pinned, SHA-256-verified native DLLs directly into `Larp\M0ModMenu\neural\`.
#[cfg(windows)]
pub fn download_and_install_dlss5_runtime<F>(
    larp_raw: &Path,
    mut on_progress: F,
) -> Result<Vec<String>, String>
where
    F: FnMut(u64, u64, &str),
{
    use std::ffi::c_void;
    use std::io::{BufWriter, Write};

    let larp_dir = normalize_port_dir_any(larp_raw).ok_or_else(|| {
        format!(
            "Select a valid Larp / VODKA folder first (missing bin\\larp.exe or vodka.exe in {}).",
            larp_raw.display()
        )
    })?;
    if is_larp_running() || is_vodka_running() || is_bogdy_running() {
        return Err(
            "Game runtime (larp.exe / vodka.exe / victory-amd.exe) is currently running! Close the game first, then click Download DLSS 5 again."
                .into(),
        );
    }

    let dst_neural = larp_dir.join("M0ModMenu").join("neural");
    std::fs::create_dir_all(&dst_neural)
        .map_err(|e| format!("Failed to create {}: {e}", dst_neural.display()))?;
    let tmp_zip = dst_neural.join(".neuralscreen_v271.zip.part");

    type HInternet = *mut c_void;
    const WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY: u32 = 4;
    const WINHTTP_FLAG_SECURE: u32 = 0x0080_0000;
    const INTERNET_DEFAULT_HTTPS_PORT: u16 = 443;
    const WINHTTP_QUERY_STATUS_CODE: u32 = 19;
    const WINHTTP_QUERY_CONTENT_LENGTH: u32 = 5;
    const WINHTTP_QUERY_FLAG_NUMBER: u32 = 0x2000_0000;

    #[link(name = "winhttp")]
    unsafe extern "system" {
        fn WinHttpOpen(
            psz_agent_w: *const u16,
            dw_access_type: u32,
            psz_proxy_w: *const u16,
            psz_proxy_bypass_w: *const u16,
            dw_flags: u32,
        ) -> HInternet;
        fn WinHttpSetTimeouts(
            h_internet: HInternet,
            n_resolve_timeout: i32,
            n_connect_timeout: i32,
            n_send_timeout: i32,
            n_receive_timeout: i32,
        ) -> i32;
        fn WinHttpConnect(
            h_session: HInternet,
            pswz_server_name: *const u16,
            n_server_port: u16,
            dw_reserved: u32,
        ) -> HInternet;
        fn WinHttpOpenRequest(
            h_connect: HInternet,
            pwsz_verb: *const u16,
            pwsz_object_name: *const u16,
            pwsz_version: *const u16,
            pwsz_referrer: *const u16,
            ppwsz_accept_types: *const *const u16,
            dw_flags: u32,
        ) -> HInternet;
        fn WinHttpSendRequest(
            h_request: HInternet,
            lpsz_headers: *const u16,
            dw_headers_length: u32,
            lp_optional: *mut c_void,
            dw_optional_length: u32,
            dw_total_length: u32,
            dw_context: usize,
        ) -> i32;
        fn WinHttpReceiveResponse(h_request: HInternet, lp_reserved: *mut c_void) -> i32;
        fn WinHttpQueryHeaders(
            h_request: HInternet,
            dw_info_level: u32,
            pwsz_name: *const u16,
            lp_buffer: *mut c_void,
            lpdw_buffer_length: *mut u32,
            lpdw_index: *mut u32,
        ) -> i32;
        fn WinHttpQueryDataAvailable(h_request: HInternet, lpdw_number_of_bytes: *mut u32) -> i32;
        fn WinHttpReadData(
            h_request: HInternet,
            lp_buffer: *mut c_void,
            dw_number_of_bytes_to_read: u32,
            lpdw_number_of_bytes_read: *mut u32,
        ) -> i32;
        fn WinHttpCloseHandle(h_internet: HInternet) -> i32;
    }

    struct HandleGuard(HInternet);
    impl Drop for HandleGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    let _ = WinHttpCloseHandle(self.0);
                }
            }
        }
    }

    on_progress(0, 0, "Connecting to GitHub...");
    let w = |s: &str| -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() };
    let agent = w(&format!("M0-Mod-Menu-Larp/{}", env!("CARGO_PKG_VERSION")));
    let session = HandleGuard(unsafe {
        WinHttpOpen(
            agent.as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            std::ptr::null(),
            std::ptr::null(),
            0,
        )
    });
    if session.0.is_null() {
        return Err("WinHttpOpen failed — check Windows network settings.".into());
    }
    unsafe {
        let _ = WinHttpSetTimeouts(session.0, 10_000, 15_000, 15_000, 45_000);
    }

    let host = w(DLSS5_RUNTIME_HOST);
    let conn = HandleGuard(unsafe {
        WinHttpConnect(session.0, host.as_ptr(), INTERNET_DEFAULT_HTTPS_PORT, 0)
    });
    if conn.0.is_null() {
        return Err("Could not connect to github.com.".into());
    }

    let verb = w("GET");
    let path = w(DLSS5_RUNTIME_PATH);
    let req = HandleGuard(unsafe {
        WinHttpOpenRequest(
            conn.0,
            verb.as_ptr(),
            path.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        )
    });
    if req.0.is_null() {
        return Err("WinHttpOpenRequest failed.".into());
    }

    unsafe {
        if WinHttpSendRequest(req.0, std::ptr::null(), 0, std::ptr::null_mut(), 0, 0, 0) == 0 {
            return Err("Could not reach GitHub — check internet connection or firewall.".into());
        }
        if WinHttpReceiveResponse(req.0, std::ptr::null_mut()) == 0 {
            return Err("No response received from GitHub CDN.".into());
        }
    }

    let mut status_code: u32 = 0;
    let mut status_len: u32 = 4;
    unsafe {
        let _ = WinHttpQueryHeaders(
            req.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            std::ptr::null(),
            (&mut status_code as *mut u32).cast(),
            &mut status_len,
            std::ptr::null_mut(),
        );
    }
    if status_code != 200 {
        return Err(format!(
            "GitHub returned HTTP {status_code} for {DLSS5_RUNTIME_URL}."
        ));
    }

    let mut cl_buf = [0u16; 64];
    let mut cl_bytes = (cl_buf.len() * 2) as u32;
    let total_bytes: u64 = unsafe {
        if WinHttpQueryHeaders(
            req.0,
            WINHTTP_QUERY_CONTENT_LENGTH,
            std::ptr::null(),
            cl_buf.as_mut_ptr().cast(),
            &mut cl_bytes,
            std::ptr::null_mut(),
        ) != 0
        {
            let chars = (cl_bytes as usize / 2).min(cl_buf.len());
            String::from_utf16_lossy(&cl_buf[..chars])
                .trim_matches('\0')
                .trim()
                .parse::<u64>()
                .unwrap_or(0)
        } else {
            0
        }
    };

    let dl_res: Result<u64, String> = (|| {
        let file = std::fs::File::create(&tmp_zip)
            .map_err(|e| format!("Failed to create temp download file: {e}"))?;
        let mut writer = BufWriter::with_capacity(256 * 1024, file);
        let mut buf = vec![0u8; 65_536];
        let mut downloaded = 0u64;
        let mut last_reported = 0u64;
        on_progress(0, total_bytes, "Downloading");

        loop {
            let mut avail = 0u32;
            if unsafe { WinHttpQueryDataAvailable(req.0, &mut avail) } == 0 {
                return Err("Network connection interrupted during download.".into());
            }
            if avail == 0 {
                break;
            }
            let want = (avail as usize).min(buf.len()) as u32;
            let mut read = 0u32;
            if unsafe { WinHttpReadData(req.0, buf.as_mut_ptr().cast(), want, &mut read) } == 0 {
                return Err("Failed reading download stream from GitHub.".into());
            }
            if read == 0 {
                break;
            }
            writer
                .write_all(&buf[..read as usize])
                .map_err(|e| format!("Disk write error: {e}"))?;
            downloaded += u64::from(read);
            if downloaded.saturating_sub(last_reported) >= 262_144
                || (total_bytes > 0 && downloaded >= total_bytes)
            {
                last_reported = downloaded;
                on_progress(downloaded, total_bytes, "Downloading");
            }
        }
        writer
            .flush()
            .map_err(|e| format!("Failed flushing download file: {e}"))?;
        if total_bytes > 0 && downloaded < total_bytes {
            return Err(format!(
                "Incomplete download ({downloaded} / {total_bytes} bytes) — please retry."
            ));
        }
        Ok(downloaded)
    })();

    let downloaded = match dl_res {
        Ok(n) => n,
        Err(e) => {
            let _ = std::fs::remove_file(&tmp_zip);
            return Err(e);
        }
    };

    if downloaded != DLSS5_RUNTIME_SIZE_BYTES {
        let _ = std::fs::remove_file(&tmp_zip);
        return Err(format!(
            "Downloaded {} size mismatch (expected {DLSS5_RUNTIME_SIZE_BYTES} bytes, got {downloaded} bytes) — aborted before extraction.",
            neural_engine::NEURALSCREEN_ARCHIVE_NAME
        ));
    }

    on_progress(downloaded, total_bytes.max(downloaded), "Verifying");
    let actual_archive_sha = match m0_mod_menu::amd_support::sha256_file(&tmp_zip) {
        Ok(h) => h,
        Err(e) => {
            let _ = std::fs::remove_file(&tmp_zip);
            return Err(format!("Failed computing SHA-256 of downloaded archive: {e}"));
        }
    };
    if !actual_archive_sha.eq_ignore_ascii_case(DLSS5_RUNTIME_SHA256) {
        let _ = std::fs::remove_file(&tmp_zip);
        return Err(format!(
            "SHA-256 verification FAILED for {}!\r\nExpected: {DLSS5_RUNTIME_SHA256}\r\nActual:   {actual_archive_sha}\r\nDeleted downloaded file — nothing was extracted.",
            neural_engine::NEURALSCREEN_ARCHIVE_NAME
        ));
    }

    on_progress(downloaded, total_bytes.max(downloaded), "Extracting");
    let extracted = extract_dlss5_zip_verified(&tmp_zip, &dst_neural, true);
    let _ = std::fs::remove_file(&tmp_zip);
    let files = extracted?;

    let mut log = vec![
        format!(
            "Downloaded official {} ({:.2} MB) directly from perseval-BLR/NeuralScreen ({})!",
            neural_engine::NEURALSCREEN_ARCHIVE_NAME,
            downloaded as f64 / (1024.0 * 1024.0),
            neural_engine::NEURALSCREEN_RELEASE_VERSION
        ),
        format!("Archive SHA-256 VERIFIED: {actual_archive_sha}"),
        format!(
            "Open-source nvngx.dll host: {}",
            neural_engine::NEURALSCREEN_HOST_SOURCE_URL
        ),
        format!(
            "Extracted {} SHA-256-verified native DLL(s) -> {}",
            files.len(),
            dst_neural.display()
        ),
    ];
    for f in files {
        log.push(format!("  • {f}"));
    }
    log.push("READY! Launch Larp and enable DLSS 5 Neural Engine in-game ([Insert] -> DLSS 5 Neural Engine).".into());
    Ok(log)
}

#[cfg(not(windows))]
pub fn download_and_install_dlss5_runtime<F>(
    _larp_raw: &Path,
    _on_progress: F,
) -> Result<Vec<String>, String>
where
    F: FnMut(u64, u64, &str),
{
    Err("Direct download supported on Windows only.".into())
}

/// Downloads the 3 official MIT-licensed, AMD Authenticode-signed FidelityFX SDK v2.4.0 DLLs
/// (`amd_fidelityfx_loader_dx12.dll` 2.3.0, `amd_fidelityfx_upscaler_dx12.dll` **FSR 4.1.2** + 3.1.6,
/// `amd_fidelityfx_framegeneration_dx12.dll` **FSR-FG 4.0.2** + 3.1.6) directly from AMD GPUOpen
/// GitHub via native `winhttp.dll`, verifies exact SHA-256 checksums, and installs into `Larp\bin\fsr\`.
#[cfg(windows)]
pub fn download_and_install_fsr_runtime<F>(
    larp_raw: &Path,
    mut on_progress: F,
) -> Result<Vec<String>, String>
where
    F: FnMut(u64, u64, &str),
{
    use std::ffi::c_void;
    use std::io::{BufWriter, Write};

    use m0_mod_menu::amd_support::{
        FSR_SDK_240_ASSETS, FSR_SDK_240_TOTAL_BYTES, FSR_SDK_HOST, FSR_SDK_VERSION, sha256_file,
    };

    let larp_dir = normalize_port_dir_any(larp_raw).ok_or_else(|| {
        format!(
            "Select a valid Larp / VODKA folder first (missing bin\\larp.exe or vodka.exe in {}).",
            larp_raw.display()
        )
    })?;
    if is_larp_running() || is_vodka_running() || is_bogdy_running() {
        return Err(
            "Game runtime (larp.exe / vodka.exe / victory-amd.exe) is currently running! Close the game first, then click Download FSR 4.1.2 again."
                .into(),
        );
    }

    let dst_fsr = if larp_dir.join("vodka-continued.exe").is_file()
        || larp_dir.join("vodka.exe").is_file()
        || larp_dir.join("victory-amd.exe").is_file()
        || larp_dir.join("tequila.exe").is_file()
        || larp_dir.join("leonida.exe").is_file()
    {
        larp_dir.join("fsr")
    } else {
        larp_dir.join("bin").join("fsr")
    };
    std::fs::create_dir_all(&dst_fsr)
        .map_err(|e| format!("Failed to create {}: {e}", dst_fsr.display()))?;

    type HInternet = *mut c_void;
    const WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY: u32 = 4;
    const WINHTTP_FLAG_SECURE: u32 = 0x0080_0000;
    const INTERNET_DEFAULT_HTTPS_PORT: u16 = 443;
    const WINHTTP_QUERY_STATUS_CODE: u32 = 19;
    const WINHTTP_QUERY_FLAG_NUMBER: u32 = 0x2000_0000;

    #[link(name = "winhttp")]
    unsafe extern "system" {
        fn WinHttpOpen(
            psz_agent_w: *const u16,
            dw_access_type: u32,
            psz_proxy_w: *const u16,
            psz_proxy_bypass_w: *const u16,
            dw_flags: u32,
        ) -> HInternet;
        fn WinHttpSetTimeouts(
            h_internet: HInternet,
            n_resolve_timeout: i32,
            n_connect_timeout: i32,
            n_send_timeout: i32,
            n_receive_timeout: i32,
        ) -> i32;
        fn WinHttpConnect(
            h_session: HInternet,
            pswz_server_name: *const u16,
            n_server_port: u16,
            dw_reserved: u32,
        ) -> HInternet;
        fn WinHttpOpenRequest(
            h_connect: HInternet,
            pwsz_verb: *const u16,
            pwsz_object_name: *const u16,
            pwsz_version: *const u16,
            pwsz_referrer: *const u16,
            ppwsz_accept_types: *const *const u16,
            dw_flags: u32,
        ) -> HInternet;
        fn WinHttpSendRequest(
            h_request: HInternet,
            lpsz_headers: *const u16,
            dw_headers_length: u32,
            lp_optional: *mut c_void,
            dw_optional_length: u32,
            dw_total_length: u32,
            dw_context: usize,
        ) -> i32;
        fn WinHttpReceiveResponse(h_request: HInternet, lp_reserved: *mut c_void) -> i32;
        fn WinHttpQueryHeaders(
            h_request: HInternet,
            dw_info_level: u32,
            pwsz_name: *const u16,
            lp_buffer: *mut c_void,
            lpdw_buffer_length: *mut u32,
            lpdw_index: *mut u32,
        ) -> i32;
        fn WinHttpQueryDataAvailable(h_request: HInternet, lpdw_number_of_bytes: *mut u32) -> i32;
        fn WinHttpReadData(
            h_request: HInternet,
            lp_buffer: *mut c_void,
            dw_number_of_bytes_to_read: u32,
            lpdw_number_of_bytes_read: *mut u32,
        ) -> i32;
        fn WinHttpCloseHandle(h_internet: HInternet) -> i32;
    }

    struct HandleGuard(HInternet);
    impl Drop for HandleGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    let _ = WinHttpCloseHandle(self.0);
                }
            }
        }
    }

    on_progress(0, FSR_SDK_240_TOTAL_BYTES, "Connecting");
    let w = |s: &str| -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() };
    let agent = w(&format!("M0-Mod-Menu-Larp/{}", env!("CARGO_PKG_VERSION")));
    let session = HandleGuard(unsafe {
        WinHttpOpen(
            agent.as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            std::ptr::null(),
            std::ptr::null(),
            0,
        )
    });
    if session.0.is_null() {
        return Err("WinHttpOpen failed — check Windows network settings.".into());
    }
    unsafe {
        let _ = WinHttpSetTimeouts(session.0, 10_000, 15_000, 15_000, 60_000);
    }

    let host = w(FSR_SDK_HOST);
    let conn = HandleGuard(unsafe {
        WinHttpConnect(session.0, host.as_ptr(), INTERNET_DEFAULT_HTTPS_PORT, 0)
    });
    if conn.0.is_null() {
        return Err("Could not connect to raw.githubusercontent.com (AMD GPUOpen).".into());
    }

    let verb = w("GET");
    let mut overall_done = 0u64;
    let mut installed_lines = Vec::new();

    for asset in FSR_SDK_240_ASSETS {
        let dst_file = dst_fsr.join(asset.filename);
        // Skip re-downloading if already present with exact verified SHA-256!
        if dst_file.is_file()
            && std::fs::metadata(&dst_file).map(|m| m.len()).unwrap_or(0) == asset.expected_size
            && sha256_file(&dst_file).is_ok_and(|h| h.eq_ignore_ascii_case(asset.expected_sha256))
        {
            overall_done += asset.expected_size;
            on_progress(overall_done, FSR_SDK_240_TOTAL_BYTES, "Downloading");
            installed_lines.push(format!(
                "  • {} v{} (already verified — skipped)",
                asset.filename, asset.version_label
            ));
            continue;
        }

        let tmp_file = dst_fsr.join(format!(".{}.part", asset.filename));
        let path_w = w(asset.url_path);
        let req = HandleGuard(unsafe {
            WinHttpOpenRequest(
                conn.0,
                verb.as_ptr(),
                path_w.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                WINHTTP_FLAG_SECURE,
            )
        });
        if req.0.is_null() {
            return Err(format!("WinHttpOpenRequest failed for {}.", asset.filename));
        }

        unsafe {
            if WinHttpSendRequest(req.0, std::ptr::null(), 0, std::ptr::null_mut(), 0, 0, 0) == 0 {
                return Err(format!(
                    "Could not reach AMD GPUOpen GitHub for {} — check internet connection.",
                    asset.filename
                ));
            }
            if WinHttpReceiveResponse(req.0, std::ptr::null_mut()) == 0 {
                return Err(format!("No response from GitHub CDN for {}.", asset.filename));
            }
        }

        let mut status_code: u32 = 0;
        let mut status_len: u32 = 4;
        unsafe {
            let _ = WinHttpQueryHeaders(
                req.0,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                std::ptr::null(),
                (&mut status_code as *mut u32).cast(),
                &mut status_len,
                std::ptr::null_mut(),
            );
        }
        if status_code != 200 {
            return Err(format!(
                "GitHub returned HTTP {status_code} for official AMD FidelityFX SDK {FSR_SDK_VERSION} ({}).",
                asset.filename
            ));
        }

        let dl_res: Result<u64, String> = (|| {
            let file = std::fs::File::create(&tmp_file)
                .map_err(|e| format!("Failed creating temp file {}: {e}", asset.filename))?;
            let mut writer = BufWriter::with_capacity(256 * 1024, file);
            let mut buf = vec![0u8; 65_536];
            let mut file_done = 0u64;
            let mut last_rep = 0u64;
            on_progress(overall_done, FSR_SDK_240_TOTAL_BYTES, "Downloading");

            loop {
                let mut avail = 0u32;
                if unsafe { WinHttpQueryDataAvailable(req.0, &mut avail) } == 0 {
                    return Err(format!("Connection interrupted while downloading {}.", asset.filename));
                }
                if avail == 0 {
                    break;
                }
                let want = (avail as usize).min(buf.len()) as u32;
                let mut read = 0u32;
                if unsafe { WinHttpReadData(req.0, buf.as_mut_ptr().cast(), want, &mut read) } == 0
                {
                    return Err(format!("Failed reading stream for {}.", asset.filename));
                }
                if read == 0 {
                    break;
                }
                writer
                    .write_all(&buf[..read as usize])
                    .map_err(|e| format!("Disk write error ({}): {e}", asset.filename))?;
                file_done += u64::from(read);
                if file_done.saturating_sub(last_rep) >= 262_144
                    || file_done >= asset.expected_size
                {
                    last_rep = file_done;
                    on_progress(
                        (overall_done + file_done).min(FSR_SDK_240_TOTAL_BYTES),
                        FSR_SDK_240_TOTAL_BYTES,
                        "Downloading",
                    );
                }
            }
            writer
                .flush()
                .map_err(|e| format!("Failed flushing {}: {e}", asset.filename))?;
            if file_done != asset.expected_size {
                return Err(format!(
                    "Size mismatch for {} (got {file_done} bytes, expected {}) — please retry.",
                    asset.filename, asset.expected_size
                ));
            }
            Ok(file_done)
        })();

        if let Err(e) = dl_res {
            let _ = std::fs::remove_file(&tmp_file);
            return Err(e);
        }

        on_progress(
            (overall_done + asset.expected_size).min(FSR_SDK_240_TOTAL_BYTES),
            FSR_SDK_240_TOTAL_BYTES,
            "Verifying",
        );
        let actual_sha = match sha256_file(&tmp_file) {
            Ok(h) => h,
            Err(e) => {
                let _ = std::fs::remove_file(&tmp_file);
                return Err(format!("Failed hashing {}: {e}", asset.filename));
            }
        };
        if !actual_sha.eq_ignore_ascii_case(asset.expected_sha256) {
            let _ = std::fs::remove_file(&tmp_file);
            return Err(format!(
                "SHA-256 mismatch for {} (expected {}, got {actual_sha}) — please retry.",
                asset.filename, asset.expected_sha256
            ));
        }

        if let Err(e) = std::fs::rename(&tmp_file, &dst_file).or_else(|_| {
            std::fs::copy(&tmp_file, &dst_file).map(|_| ())
        }) {
            let _ = std::fs::remove_file(&tmp_file);
            return Err(format!("Failed placing {}: {e}", dst_file.display()));
        }
        let _ = std::fs::remove_file(&tmp_file);
        overall_done += asset.expected_size;
        installed_lines.push(format!(
            "  • {} v{} ({:.2} MB, SHA-256 verified)",
            asset.filename,
            asset.version_label,
            asset.expected_size as f64 / (1024.0 * 1024.0)
        ));
    }

    let mut log = vec![
        format!(
            "Installed official AMD FidelityFX SDK v{FSR_SDK_VERSION} (MIT, AMD-signed) -> {}",
            dst_fsr.display()
        ),
    ];
    log.extend(installed_lines);
    let amd_nr = detect_amd_nr_backend(&larp_dir);
    if amd_nr.is_installed() {
        log.push(format!(
            "Detected AMD DLSS 5 backend: {} — coexists cleanly with M0!",
            amd_nr.display_name()
        ));
    }
    log.push(
        "READY! FSR 4.1.2 ML (RX 9000/7000/6000) + FSR 3.1.6 + FSR-FG 4.0.2 active in Larp F10!"
            .into(),
    );
    Ok(log)
}

#[cfg(not(windows))]
pub fn download_and_install_fsr_runtime<F>(
    _larp_raw: &Path,
    _on_progress: F,
) -> Result<Vec<String>, String>
where
    F: FnMut(u64, u64, &str),
{
    Err("Direct download supported on Windows only.".into())
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct ParsedGitHubAsset {
    name: String,
    browser_download_url: String,
    digest: Option<String>,
    size: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct ResolvedAmdnrRelease {
    version_label: String,
    filename: String,
    download_url: String,
    expected_size: u64,
    expected_sha256: Option<String>,
    sha256sums_url: Option<String>,
    from_fallback: bool,
}

impl ResolvedAmdnrRelease {
    fn pinned_fallback() -> Self {
        use m0_mod_menu::amd_support::{
            AMDNR_LAUNCHER_FILENAME, AMDNR_LAUNCHER_SHA256, AMDNR_LAUNCHER_SIZE,
            AMDNR_LAUNCHER_URL, AMDNR_VERSION,
        };
        Self {
            version_label: AMDNR_VERSION.to_owned(),
            filename: AMDNR_LAUNCHER_FILENAME.to_owned(),
            download_url: AMDNR_LAUNCHER_URL.to_owned(),
            expected_size: AMDNR_LAUNCHER_SIZE,
            expected_sha256: Some(AMDNR_LAUNCHER_SHA256.to_owned()),
            sha256sums_url: None,
            from_fallback: true,
        }
    }
}

fn parse_json_string_literal(s: &str, start_quote: usize) -> Option<(String, usize)> {
    if !s.as_bytes().get(start_quote).is_some_and(|&b| b == b'"') {
        return None;
    }
    let mut out = String::new();
    let mut iter = s[start_quote + 1..].char_indices();
    while let Some((rel, c)) = iter.next() {
        if c == '\\' {
            let (_, esc) = iter.next()?;
            match esc {
                '"' | '\\' | '/' => out.push(esc),
                'b' => out.push('\x08'),
                'f' => out.push('\x0c'),
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                'u' => {
                    let mut hex = String::with_capacity(4);
                    for _ in 0..4 {
                        hex.push(iter.next()?.1);
                    }
                    if let Ok(code) = u32::from_str_radix(&hex, 16)
                        && let Some(ch) = char::from_u32(code)
                    {
                        out.push(ch);
                    }
                }
                other => out.push(other),
            }
        } else if c == '"' {
            return Some((out, start_quote + 1 + rel + c.len_utf8()));
        } else {
            out.push(c);
        }
    }
    None
}

fn skip_ascii_ws(b: &[u8], mut i: usize) -> usize {
    while i < b.len() && b[i].is_ascii_whitespace() {
        i += 1;
    }
    i
}

fn extract_root_json_string(json: &str, wanted_key: &str) -> Option<String> {
    let b = json.as_bytes();
    let mut i = 0usize;
    let mut brace_depth = 0i32;
    let mut bracket_depth = 0i32;
    while i < b.len() {
        match b[i] {
            b'"' => {
                let (s, next_i) = parse_json_string_literal(json, i)?;
                i = skip_ascii_ws(b, next_i);
                if brace_depth == 1 && bracket_depth == 0 && b.get(i) == Some(&b':') {
                    i = skip_ascii_ws(b, i + 1);
                    if b.get(i) == Some(&b'"') {
                        let (val, val_next) = parse_json_string_literal(json, i)?;
                        if s == wanted_key {
                            return Some(val);
                        }
                        i = val_next;
                        continue;
                    }
                }
                continue;
            }
            b'{' => brace_depth += 1,
            b'}' => brace_depth -= 1,
            b'[' => bracket_depth += 1,
            b']' => bracket_depth -= 1,
            _ => {}
        }
        i += 1;
    }
    None
}

fn split_json_assets_array(json: &str) -> Vec<&str> {
    let b = json.as_bytes();
    let mut i = 0usize;
    let mut brace_depth = 0i32;
    let mut bracket_depth = 0i32;
    while i < b.len() {
        match b[i] {
            b'"' => {
                let Some((key, next_i)) = parse_json_string_literal(json, i) else {
                    break;
                };
                i = skip_ascii_ws(b, next_i);
                if brace_depth == 1
                    && bracket_depth == 0
                    && key == "assets"
                    && b.get(i) == Some(&b':')
                {
                    let arr_start = skip_ascii_ws(b, i + 1);
                    if b.get(arr_start) == Some(&b'[') {
                        let mut out = Vec::new();
                        let mut j = arr_start + 1;
                        let mut arr_depth = 1i32;
                        let mut elem_brace = 0i32;
                        let mut elem_start = None;
                        while j < b.len() && arr_depth > 0 {
                            match b[j] {
                                b'"' => {
                                    let Some((_, next_j)) = parse_json_string_literal(json, j) else {
                                        break;
                                    };
                                    j = next_j;
                                    continue;
                                }
                                b'[' if elem_brace == 0 => arr_depth += 1,
                                b']' if elem_brace == 0 => arr_depth -= 1,
                                b'{' => {
                                    if elem_brace == 0 {
                                        elem_start = Some(j);
                                    }
                                    elem_brace += 1;
                                }
                                b'}' => {
                                    elem_brace -= 1;
                                    if elem_brace == 0
                                        && let Some(start) = elem_start.take()
                                    {
                                        out.push(&json[start..=j]);
                                    }
                                }
                                _ => {}
                            }
                            j += 1;
                        }
                        return out;
                    }
                }
                continue;
            }
            b'{' => brace_depth += 1,
            b'}' => brace_depth -= 1,
            b'[' => bracket_depth += 1,
            b']' => bracket_depth -= 1,
            _ => {}
        }
        i += 1;
    }
    Vec::new()
}

fn parse_github_asset_object(obj: &str) -> ParsedGitHubAsset {
    let b = obj.as_bytes();
    let mut i = 0usize;
    let mut brace_depth = 0i32;
    let mut bracket_depth = 0i32;
    let mut asset = ParsedGitHubAsset {
        name: String::new(),
        browser_download_url: String::new(),
        digest: None,
        size: 0,
    };

    while i < b.len() {
        match b[i] {
            b'"' => {
                let Some((key, next_i)) = parse_json_string_literal(obj, i) else {
                    break;
                };
                i = skip_ascii_ws(b, next_i);
                if brace_depth == 1 && bracket_depth == 0 && b.get(i) == Some(&b':') {
                    let val_i = skip_ascii_ws(b, i + 1);
                    if b.get(val_i) == Some(&b'"') {
                        if let Some((val, val_next)) = parse_json_string_literal(obj, val_i) {
                            match key.as_str() {
                                "name" => asset.name = val,
                                "browser_download_url" => asset.browser_download_url = val,
                                "digest" => asset.digest = Some(val),
                                _ => {}
                            }
                            i = val_next;
                            continue;
                        }
                    } else if key == "size" {
                        let mut end = val_i;
                        while end < b.len() && b[end].is_ascii_digit() {
                            end += 1;
                        }
                        if end > val_i
                            && let Ok(parsed) = obj[val_i..end].parse::<u64>()
                        {
                            asset.size = parsed;
                        }
                        i = end;
                        continue;
                    }
                }
                continue;
            }
            b'{' => brace_depth += 1,
            b'}' => brace_depth -= 1,
            b'[' => bracket_depth += 1,
            b']' => bracket_depth -= 1,
            _ => {}
        }
        i += 1;
    }
    asset
}

fn parse_github_asset_sha256_digest(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let hex = trimmed
        .strip_prefix("sha256:")
        .or_else(|| trimmed.strip_prefix("SHA256:"))
        .unwrap_or(trimmed)
        .trim();
    if hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        Some(hex.to_ascii_lowercase())
    } else {
        None
    }
}

fn format_amdnr_tag_label(tag_name: &str) -> String {
    let trimmed = tag_name.trim();
    let stripped = trimmed
        .strip_prefix("Alpha")
        .or_else(|| trimmed.strip_prefix("alpha"))
        .or_else(|| trimmed.strip_prefix('v'))
        .or_else(|| trimmed.strip_prefix('V'))
        .unwrap_or(trimmed)
        .trim();
    if stripped.is_empty() {
        trimmed.to_owned()
    } else {
        stripped.to_owned()
    }
}

fn validate_amdnr_release_download_url(url: &str) -> Result<(), String> {
    use m0_mod_menu::amd_support::{
        AMDNR_DOWNLOAD_PREFIX, AMDNR_GITHUB_OWNER, AMDNR_GITHUB_REPO,
    };
    if !url.starts_with(AMDNR_DOWNLOAD_PREFIX) {
        return Err(format!(
            "Refusing untrusted AMDNR release asset URL (expected {AMDNR_DOWNLOAD_PREFIX}*): {url}"
        ));
    }
    m0_mod_menu::updater::parse_trusted_github_repo_https_url(
        url,
        AMDNR_GITHUB_OWNER,
        AMDNR_GITHUB_REPO,
    )?;
    Ok(())
}

fn resolve_amdnr_from_release_json(json: &str) -> Result<ResolvedAmdnrRelease, String> {
    let tag_name = extract_root_json_string(json, "tag_name")
        .ok_or_else(|| "GitHub Releases API response did not contain tag_name.".to_owned())?;
    let assets: Vec<ParsedGitHubAsset> = split_json_assets_array(json)
        .into_iter()
        .map(parse_github_asset_object)
        .collect();

    let mut sha256sums_url = None;
    for asset in &assets {
        if asset.name.eq_ignore_ascii_case("SHA256SUMS.txt")
            && validate_amdnr_release_download_url(&asset.browser_download_url).is_ok()
        {
            sha256sums_url = Some(asset.browser_download_url.clone());
            break;
        }
    }

    let best_launcher = assets
        .into_iter()
        .filter(|a| m0_mod_menu::amd_support::is_amdnr_windows_launcher_name(&a.name))
        .max_by_key(|a| {
            (
                m0_mod_menu::amd_support::parse_amdnr_launcher_version_parts(&a.name),
                a.name.clone(),
            )
        })
        .ok_or_else(|| {
            format!(
                "Latest AMDNR release ({tag_name}) had no Windows AMDNR-Launcher-*.exe asset."
            )
        })?;

    validate_amdnr_release_download_url(&best_launcher.browser_download_url)?;
    let expected_sha256 = best_launcher
        .digest
        .as_deref()
        .and_then(parse_github_asset_sha256_digest);
    if expected_sha256.is_none() && sha256sums_url.is_none() {
        return Err(format!(
            "Latest AMDNR release ({tag_name}) provided neither asset digest nor SHA256SUMS.txt for {}.",
            best_launcher.name
        ));
    }

    Ok(ResolvedAmdnrRelease {
        version_label: format_amdnr_tag_label(&tag_name),
        filename: best_launcher.name,
        download_url: best_launcher.browser_download_url,
        expected_size: best_launcher.size,
        expected_sha256,
        sha256sums_url,
        from_fallback: false,
    })
}

fn is_github_api_fallback_error(err: &str) -> bool {
    err.contains("HTTP 403") || err.contains("HTTP 429") || !err.contains("HTTP ")
}

#[cfg(windows)]
fn resolve_latest_amdnr_release(log: &mut Vec<String>) -> Result<ResolvedAmdnrRelease, String> {
    use m0_mod_menu::amd_support::{
        AMDNR_GITHUB_OWNER, AMDNR_GITHUB_REPO, AMDNR_LAUNCHER_FILENAME, AMDNR_RELEASES_API_URL,
        AMDNR_VERSION,
    };

    match m0_mod_menu::updater::fetch_github_repo_https_text(
        AMDNR_RELEASES_API_URL,
        AMDNR_GITHUB_OWNER,
        AMDNR_GITHUB_REPO,
        true,
        1024 * 1024,
    ) {
        Ok(json) => {
            let mut resolved = resolve_amdnr_from_release_json(&json)?;
            if resolved.expected_sha256.is_none()
                && let Some(ref sums_url) = resolved.sha256sums_url
            {
                let sums_txt = m0_mod_menu::updater::fetch_github_repo_https_text(
                    sums_url,
                    AMDNR_GITHUB_OWNER,
                    AMDNR_GITHUB_REPO,
                    false,
                    128 * 1024,
                )
                .map_err(|e| format!("Failed downloading AMDNR SHA256SUMS.txt: {e}"))?;
                let parsed =
                    m0_mod_menu::updater::parse_sha256_for_asset(&sums_txt, &resolved.filename)
                        .ok_or_else(|| {
                            format!(
                                "AMDNR SHA256SUMS.txt did not contain an entry for {}.",
                                resolved.filename
                            )
                        })?;
                resolved.expected_sha256 = Some(parsed);
            }
            if resolved.expected_sha256.is_none() {
                return Err(format!(
                    "No valid SHA-256 digest found for {} in AMDNR release {}.",
                    resolved.filename, resolved.version_label
                ));
            }
            Ok(resolved)
        }
        Err(err) if is_github_api_fallback_error(&err) => {
            log.push(format!(
                "GitHub Releases API unavailable ({err}) — falling back to pinned AMDNR {AMDNR_VERSION} ({AMDNR_LAUNCHER_FILENAME})."
            ));
            Ok(ResolvedAmdnrRelease::pinned_fallback())
        }
        Err(err) => Err(format!(
            "Failed resolving latest AMDNR release from GitHub API: {err}"
        )),
    }
}

/// Resolves the latest official Windows `AMDNR-Launcher-*.exe` from
/// `3zwr1/AMD-NR---OptiScaler` (`releases/latest`), falling back to pinned constants in
/// `src/amd_support.rs` (`Alpha0.3.5.8.31` / `0.3.5.143`) only if `api.github.com` is
/// unreachable or rate-limited (`403`/`429`). Verifies SHA-256 via GitHub's native
/// asset `"digest"` (or same-release `SHA256SUMS.txt` backup) BEFORE atomic placement into
/// `Larp\M0ModMenu\amdnr\`, and optionally launches it when `auto_launch` is true.
#[cfg(windows)]
pub fn download_and_verify_amdnr_launcher<F>(
    larp_raw: &Path,
    auto_launch: bool,
    mut on_progress: F,
) -> Result<Vec<String>, String>
where
    F: FnMut(u64, u64, &str),
{
    use m0_mod_menu::amd_support::{
        AMDNR_GITHUB_OWNER, AMDNR_GITHUB_REPO, AMDNR_LAUNCHER_MIN_BYTES, AMDNR_LAUNCHER_SIZE,
        sha256_file,
    };

    const MAX_AMDNR_LAUNCHER_BYTES: u64 = 256 * 1024 * 1024;

    let larp_dir = normalize_port_dir_any(larp_raw).ok_or_else(|| {
        format!(
            "Select a valid Larp / VODKA folder first (missing bin\\larp.exe or vodka.exe in {}).",
            larp_raw.display()
        )
    })?;

    let dst_dir = larp_dir.join("M0ModMenu").join("amdnr");
    std::fs::create_dir_all(&dst_dir)
        .map_err(|e| format!("Failed to create {}: {e}", dst_dir.display()))?;

    let mut log = Vec::new();
    on_progress(0, AMDNR_LAUNCHER_SIZE, "Connecting");
    let resolved = resolve_latest_amdnr_release(&mut log)?;
    let expected_sha = resolved
        .expected_sha256
        .as_deref()
        .ok_or_else(|| "Missing expected SHA-256 checksum for AMDNR Launcher.".to_owned())?;
    let expected_size_hint = if resolved.expected_size > AMDNR_LAUNCHER_MIN_BYTES {
        resolved.expected_size
    } else {
        AMDNR_LAUNCHER_SIZE
    };
    let dst_exe = dst_dir.join(&resolved.filename);

    // Fast path: latest version already downloaded AND passes SHA-256 verification!
    if dst_exe.is_file() {
        on_progress(expected_size_hint, expected_size_hint, "Verifying");
        if let Ok(actual) = sha256_file(&dst_exe)
            && actual.eq_ignore_ascii_case(expected_sha)
        {
            log.push(format!(
                "Verified existing {} (AMDNR {}, SHA-256 {}... OK).",
                resolved.filename,
                resolved.version_label,
                &actual[..12]
            ));
            if auto_launch {
                log.push(launch_local_executable(&dst_exe)?);
            }
            log.push(
                "Tip: Choose AMDNR 'Anywhere' for zero-injection coexistence with M0 [Insert]+[F4], or OptiScaler mode with M0 F4-Only."
                    .into(),
            );
            return Ok(log);
        }
    }

    let tmp_part = dst_dir.join(format!(".{}.part", resolved.filename));
    let _ = std::fs::remove_file(&tmp_part);
    on_progress(0, expected_size_hint, "Downloading");
    let downloaded = m0_mod_menu::updater::download_github_repo_https_file(
        &resolved.download_url,
        AMDNR_GITHUB_OWNER,
        AMDNR_GITHUB_REPO,
        &tmp_part,
        MAX_AMDNR_LAUNCHER_BYTES,
        |done, total| on_progress(done, total.max(expected_size_hint), "Downloading"),
    )
    .map_err(|e| {
        let _ = std::fs::remove_file(&tmp_part);
        format!("{e} for {}.", resolved.download_url)
    })?;

    if resolved.expected_size > 0 && downloaded != resolved.expected_size {
        let _ = std::fs::remove_file(&tmp_part);
        return Err(format!(
            "Size mismatch for {} (expected {} bytes, got {downloaded}) — aborted!",
            resolved.filename, resolved.expected_size
        ));
    }

    on_progress(downloaded, downloaded.max(expected_size_hint), "Verifying");
    let actual_sha = match sha256_file(&tmp_part) {
        Ok(h) => h,
        Err(e) => {
            let _ = std::fs::remove_file(&tmp_part);
            return Err(format!("Failed hashing AMDNR Launcher: {e}"));
        }
    };
    if !actual_sha.eq_ignore_ascii_case(expected_sha) {
        let _ = std::fs::remove_file(&tmp_part);
        return Err(format!(
            "SHA-256 mismatch for {} (expected {expected_sha}, got {actual_sha}) — aborted!",
            resolved.filename
        ));
    }

    let _ = std::fs::remove_file(&dst_exe);
    if let Err(e) = std::fs::rename(&tmp_part, &dst_exe) {
        let _ = std::fs::remove_file(&tmp_part);
        return Err(format!("Failed placing {}: {e}", dst_exe.display()));
    }

    log.push(format!(
        "Downloaded & verified official AMDNR {} ({}, {:.1} MB, SHA-256 {}... OK).",
        resolved.version_label,
        resolved.filename,
        downloaded as f64 / (1024.0 * 1024.0),
        &actual_sha[..12]
    ));
    log.push(format!("Saved -> {}", dst_exe.display()));
    if auto_launch {
        log.push(launch_local_executable(&dst_exe)?);
    }
    log.push(
        "READY! In AMDNR choose 'Anywhere' (zero injection, coexists with M0 [Insert]+[F4]) or OptiScaler mode (M0 auto-uses F4-Only!)."
            .into(),
    );
    Ok(log)
}

#[cfg(not(windows))]
pub fn download_and_verify_amdnr_launcher<F>(
    _larp_raw: &Path,
    _auto_launch: bool,
    _on_progress: F,
) -> Result<Vec<String>, String>
where
    F: FnMut(u64, u64, &str),
{
    Err("Direct download supported on Windows only.".into())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PresetChoice {
    KeepCurrent = 0,
    SmartBalanced = 1,
    MaxFpsSeriesS = 2,
    SeriesXBalanced = 3,
    MaxRtSeriesX2k = 4,
    MaxRtSeriesS2k = 5,
    MaxRtSeriesX4k = 6,
    MaxRtSeriesS4k = 7,
    MaxVisualsRt = 8,
    LowVramSafe = 9,
    Dlss5Neural = 10,
    StockClean = 11,
    Ps5ProQuality = 12,
}

impl PresetChoice {
    pub const ALL: [PresetChoice; 13] = [
        PresetChoice::KeepCurrent,
        PresetChoice::SmartBalanced,
        PresetChoice::MaxFpsSeriesS,
        PresetChoice::SeriesXBalanced,
        PresetChoice::MaxRtSeriesX2k,
        PresetChoice::MaxRtSeriesS2k,
        PresetChoice::MaxRtSeriesX4k,
        PresetChoice::MaxRtSeriesS4k,
        PresetChoice::MaxVisualsRt,
        PresetChoice::Ps5ProQuality,
        PresetChoice::LowVramSafe,
        PresetChoice::Dlss5Neural,
        PresetChoice::StockClean,
    ];

    pub fn step(self, delta: i32) -> Self {
        let len = Self::ALL.len() as i32;
        let next = (self as i32 + delta).rem_euclid(len) as usize;
        Self::ALL[next]
    }

    pub fn is_visible_for_hw(self, hw: &HardwareProfile) -> bool {
        match self {
            Self::Dlss5Neural => hw.is_nvidia,
            Self::MaxRtSeriesX4k | Self::MaxRtSeriesS4k => hw.display_res_tier() >= 2160,
            _ => true,
        }
    }

    pub fn clamp_for_hw(self, hw: &HardwareProfile) -> Self {
        if !hw.is_nvidia && self == Self::Dlss5Neural {
            Self::SmartBalanced
        } else if hw.display_res_tier() < 2160 && self == Self::MaxRtSeriesX4k {
            Self::MaxRtSeriesX2k
        } else if hw.display_res_tier() < 2160 && self == Self::MaxRtSeriesS4k {
            Self::MaxRtSeriesS2k
        } else {
            self
        }
    }

    /// Ordered preset cards for the Presets UI grid, filtered to the user's GPU & monitor tier.
    pub fn visible_grid_for_hw(hw: &HardwareProfile) -> Vec<PresetChoice> {
        let mut presets = vec![
            PresetChoice::SmartBalanced,
            PresetChoice::MaxVisualsRt,
            PresetChoice::Ps5ProQuality,
        ];
        if hw.is_nvidia {
            presets.push(PresetChoice::Dlss5Neural);
        }
        presets.push(PresetChoice::SeriesXBalanced);
        presets.push(PresetChoice::MaxFpsSeriesS);
        presets.push(PresetChoice::MaxRtSeriesX2k);
        presets.push(PresetChoice::MaxRtSeriesS2k);
        if hw.display_res_tier() >= 2160 {
            presets.push(PresetChoice::MaxRtSeriesX4k);
            presets.push(PresetChoice::MaxRtSeriesS4k);
        }
        presets.extend([
            PresetChoice::LowVramSafe,
            PresetChoice::StockClean,
            PresetChoice::KeepCurrent,
        ]);
        presets
    }

    /// Effective F10 target resolution tier (`1080`, `1440`, or `2160`) applied for `hw`.
    pub fn effective_res_tier(self, hw: &HardwareProfile) -> u32 {
        let r = hw.display_res_tier();
        match self {
            Self::SeriesXBalanced => {
                if r == 1080 || (hw.vram_mb > 0 && hw.vram_mb < 10_500) {
                    1080
                } else if r == 2160 && (hw.vram_mb == 0 || hw.vram_mb >= 14_500) {
                    2160
                } else {
                    1440
                }
            }
            Self::MaxFpsSeriesS => {
                if r == 1080 || (hw.vram_mb > 0 && hw.vram_mb < 11_500) {
                    1080
                } else {
                    1440
                }
            }
            Self::MaxRtSeriesX2k | Self::MaxRtSeriesS2k => {
                if r == 1080 {
                    1080
                } else {
                    1440
                }
            }
            Self::MaxVisualsRt | Self::Ps5ProQuality => {
                if hw.vram_mb > 0 && hw.vram_mb < 10_500 {
                    1080
                } else if r == 1080 {
                    1080
                } else if r == 2160 && (hw.vram_mb == 0 || hw.vram_mb >= 14_500) {
                    2160
                } else {
                    1440
                }
            }
            Self::LowVramSafe => 1080,
            Self::Dlss5Neural => {
                if r == 2160 && hw.vram_mb > 0 && hw.vram_mb < 20_000 {
                    1440
                } else {
                    r
                }
            }
            Self::SmartBalanced
            | Self::MaxRtSeriesX4k
            | Self::MaxRtSeriesS4k
            | Self::StockClean
            | Self::KeepCurrent => r,
        }
    }

    pub fn display_name(self, hw: &HardwareProfile) -> &'static str {
        let res = self.effective_res_tier(hw);
        match (self, res) {
            (Self::MaxFpsSeriesS, 1080) => "Max FPS (Series S 1080p)",
            (Self::MaxFpsSeriesS, _) => "Max FPS (Series S 1440p)",
            (Self::SeriesXBalanced, 1080) => "Series X Balanced (1080p)",
            (Self::SeriesXBalanced, 2160) => "Series X Balanced (4K 2160p)",
            (Self::SeriesXBalanced, _) => "Series X Balanced (1440p)",
            (Self::MaxRtSeriesX2k, 1080) => "Max RT Series X — Max (1080p)",
            (Self::MaxRtSeriesX2k, _) => "Max RT Series X — 2K (1440p)",
            (Self::MaxRtSeriesS2k, 1080) => "Max RT Series S — Max (1080p)",
            (Self::MaxRtSeriesS2k, _) => "Max RT Series S — 2K (1440p)",
            (Self::MaxRtSeriesX4k, 1080) => "Max RT Series X — Max (1080p)",
            (Self::MaxRtSeriesX4k, 1440) => "Max RT Series X — Max (1440p)",
            (Self::MaxRtSeriesX4k, _) => "Max RT Series X — 4K (2160p)",
            (Self::MaxRtSeriesS4k, 1080) => "Max RT Series S — Max (1080p)",
            (Self::MaxRtSeriesS4k, 1440) => "Max RT Series S — Max (1440p)",
            (Self::MaxRtSeriesS4k, _) => "Max RT Series S — 4K (2160p)",
            (Self::MaxVisualsRt, 1080) => "Top-Notch Visuals (Ultra RT 1080p)",
            (Self::MaxVisualsRt, 1440) => "Top-Notch Visuals (Ultra RT 1440p)",
            (Self::MaxVisualsRt, _) => "Top-Notch Visuals (Ultra RT 4K)",
            (Self::Ps5ProQuality, 1080) => "PS5 Pro Quality (1080p RT)",
            (Self::Ps5ProQuality, 1440) => "PS5 Pro Quality (1440p RT)",
            (Self::Ps5ProQuality, _) => "PS5 Pro Quality (4K RT)",
            _ => self.name(),
        }
    }

    pub fn display_summary(self, hw: &HardwareProfile) -> &'static str {
        let res = self.effective_res_tier(hw);
        match (self, res) {
            (Self::MaxFpsSeriesS, 1080) => {
                if hw.is_low_refresh_panel() {
                    "Highest FPS & lowest VRAM — Series S 1080p + Performance + No FG"
                } else {
                    "Highest FPS & lowest VRAM — Series S 1080p + Performance + 2x FG"
                }
            }
            (Self::MaxFpsSeriesS, _) => {
                if hw.is_low_refresh_panel() {
                    "Highest FPS & lowest VRAM — Series S 1440p + Performance + No FG"
                } else {
                    "Highest FPS & lowest VRAM — Series S 1440p + Performance + 2x FG"
                }
            }
            (Self::SeriesXBalanced, 1080) => "Crisp 1080p Series X RT + Quality + 2x FG + Neural Clarity",
            (Self::SeriesXBalanced, 2160) => "Crisp 4K 2160p Series X RT + Quality + 3x FG + Neural Clarity",
            (Self::SeriesXBalanced, _) => "Crisp 1440p Series X RT + Quality + 2x FG + Neural Clarity",
            (Self::MaxRtSeriesX2k, 1080) => "1080p Series X Full RT + 2x FG (Max quality at your display res)",
            (Self::MaxRtSeriesX2k, _) => "1440p Series X Full RT + 4x FG (Shader-hash-safe City RT)",
            (Self::MaxRtSeriesS2k, 1080) => "1080p Series S Max RT + 2x FG (Lower VRAM & CPU draw calls)",
            (Self::MaxRtSeriesS2k, _) => "1440p Series S Max RT + 3x FG (Lower VRAM & CPU draw calls)",
            (Self::MaxVisualsRt, 1080) => "Ultra GI & Reflections • Ray Recon • Mip -0.5 • Auto Day/Night • 2x FG",
            (Self::MaxVisualsRt, 1440) => "Ultra GI & Reflections • Ray Recon • Mip -0.5 • Auto Day/Night • 2x FG",
            (Self::MaxVisualsRt, _) => "Ultra GI & Reflections • Ray Recon • Mip -0.5 • Auto Day/Night • 3x FG",
            (Self::Ps5ProQuality, 1080) => "PS5 Pro RT parity • Full textures • Crisp AA • 2x FG (12 GB+ rec.)",
            (Self::Ps5ProQuality, 1440) => "PS5 Pro RT parity • Full textures • High LOD/Vol • 2x FG (12 GB+ rec.)",
            (Self::Ps5ProQuality, _) => "PS5 Pro RT parity • Full textures • High LOD/Vol • 3x FG (12 GB+ rec.)",
            _ => self.summary(),
        }
    }

    pub fn step_for_hw(self, delta: i32, hw: &HardwareProfile) -> Self {
        let mut next = self.step(delta);
        for _ in 0..Self::ALL.len() {
            if next.is_visible_for_hw(hw) {
                return next;
            }
            let dir = if delta >= 0 { 1 } else { -1 };
            next = next.step(dir);
        }
        next.clamp_for_hw(hw)
    }

    pub fn to_smart_preset(self) -> Option<SmartPreset> {
        match self {
            Self::KeepCurrent => None,
            Self::SmartBalanced => Some(SmartPreset::SmartBalanced),
            Self::MaxFpsSeriesS => Some(SmartPreset::MaxFpsSeriesS),
            Self::SeriesXBalanced => Some(SmartPreset::SeriesXBalanced),
            Self::MaxRtSeriesX2k => Some(SmartPreset::MaxRtDlss5CitySafe),
            Self::MaxRtSeriesS2k => Some(SmartPreset::MaxRtSeriesS2k),
            Self::MaxRtSeriesX4k => Some(SmartPreset::MaxRtSeriesX4k),
            Self::MaxRtSeriesS4k => Some(SmartPreset::MaxRtSeriesS4k),
            Self::MaxVisualsRt => Some(SmartPreset::MaxVisualsRt),
            Self::Ps5ProQuality => Some(SmartPreset::Ps5ProQuality),
            Self::LowVramSafe => Some(SmartPreset::LowVramSafe),
            Self::Dlss5Neural => Some(SmartPreset::Dlss5Neural),
            Self::StockClean => Some(SmartPreset::StockClean),
        }
    }

    pub fn from_active_profile(p: ActiveProfile) -> Self {
        match p {
            ActiveProfile::Template(SmartPreset::SmartBalanced) => Self::SmartBalanced,
            ActiveProfile::Template(SmartPreset::MaxFpsSeriesS) => Self::MaxFpsSeriesS,
            ActiveProfile::Template(SmartPreset::SeriesXBalanced) => Self::SeriesXBalanced,
            ActiveProfile::Template(SmartPreset::MaxRtDlss5CitySafe) => Self::MaxRtSeriesX2k,
            ActiveProfile::Template(SmartPreset::MaxRtSeriesS2k) => Self::MaxRtSeriesS2k,
            ActiveProfile::Template(SmartPreset::MaxRtSeriesX4k) => Self::MaxRtSeriesX4k,
            ActiveProfile::Template(SmartPreset::MaxRtSeriesS4k) => Self::MaxRtSeriesS4k,
            ActiveProfile::Template(SmartPreset::MaxVisualsRt) => Self::MaxVisualsRt,
            ActiveProfile::Template(SmartPreset::Ps5ProQuality) => Self::Ps5ProQuality,
            ActiveProfile::Template(SmartPreset::LowVramSafe) => Self::LowVramSafe,
            ActiveProfile::Template(SmartPreset::Dlss5Neural) => Self::Dlss5Neural,
            ActiveProfile::Template(SmartPreset::StockClean) => Self::StockClean,
            ActiveProfile::Custom | ActiveProfile::CustomSlot(_) => Self::KeepCurrent,
        }
    }

    pub fn from_cli(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "keep" | "current" => Some(Self::KeepCurrent),
            "auto" | "smart" | "balanced" | "smart-balanced" => Some(Self::SmartBalanced),
            "fps" | "max-fps" | "series-s" | "seriess" => Some(Self::MaxFpsSeriesS),
            "series-x" | "seriesx" | "series-x-balanced" => Some(Self::SeriesXBalanced),
            "max-rt-x-2k" | "max-rt-2k" | "maxrt" | "city-safe" => Some(Self::MaxRtSeriesX2k),
            "max-rt-s-2k" => Some(Self::MaxRtSeriesS2k),
            "max-rt-x-4k" | "max-rt-4k" | "4k" => Some(Self::MaxRtSeriesX4k),
            "max-rt-s-4k" => Some(Self::MaxRtSeriesS4k),
            "max-visuals" | "visuals" | "cinema" | "top-visuals" | "top-notch" | "ultra-rt" => {
                Some(Self::MaxVisualsRt)
            }
            "ps5" | "ps5-pro" | "ps5_pro" | "ps5-pro-quality" => Some(Self::Ps5ProQuality),
            "low-vram" | "lowvram" | "8gb" | "safe" => Some(Self::LowVramSafe),
            "dlss5" | "dlss-5" | "dlss5-neural" => Some(Self::Dlss5Neural),
            "stock" | "clean" | "stock-clean" => Some(Self::StockClean),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::KeepCurrent => "Keep Current / Custom Config",
            Self::SmartBalanced => "Auto-Tune (Smart Balanced)",
            Self::MaxFpsSeriesS => "Max FPS (Series S 1440p)",
            Self::SeriesXBalanced => "Series X Balanced (1440p)",
            Self::MaxRtSeriesX2k => "Max RT Series X — 2K (1440p)",
            Self::MaxRtSeriesS2k => "Max RT Series S — 2K (1440p)",
            Self::MaxRtSeriesX4k => "Max RT Series X — 4K (2160p)",
            Self::MaxRtSeriesS4k => "Max RT Series S — 4K (2160p)",
            Self::MaxVisualsRt => "Top-Notch Visuals (Ultra RT 4K)",
            Self::Ps5ProQuality => "PS5 Pro Quality (12 GB+ RT)",
            Self::LowVramSafe => "Low-VRAM Safe (8-12 GB)",
            Self::Dlss5Neural => "DLSS 5 Neural (No F10 FG)",
            Self::StockClean => "Stock Clean (A/B Compare)",
        }
    }

    pub fn summary(self) -> &'static str {
        match self {
            Self::KeepCurrent => "Preserves your saved custom tweaks & F10 settings untouched",
            Self::SmartBalanced => "Auto-tuned for your exact GPU, VRAM, CPU & RAM (Recommended)",
            Self::MaxFpsSeriesS => "Highest FPS & lowest VRAM — Series S + Performance + 2x FG",
            Self::SeriesXBalanced => "Crisp 1440p Series X RT + Quality + 2x FG + Neural Clarity",
            Self::MaxRtSeriesX2k => "1440p Series X Full RT + 4x FG (Shader-hash-safe City RT)",
            Self::MaxRtSeriesS2k => "1440p Series S Max RT + 3x FG (Lower VRAM & CPU draw calls)",
            Self::MaxRtSeriesX4k => "4K 2160p Series X Max RT + 4x FG (RTX 4090 / 5090 / 24-32G)",
            Self::MaxRtSeriesS4k => "4K 2160p Series S Max RT + 3x FG (Smooth 4K RT w/ headroom)",
            Self::MaxVisualsRt => "Ultra GI & Reflections • Ray Recon • Mip -0.5 • Auto Day/Night • 3x FG",
            Self::Ps5ProQuality => "PS5 Pro RT parity • Full textures • High LOD/Vol • 12 GB+ VRAM rec.",
            Self::LowVramSafe => "Safe 8-12 GB VRAM cap + shared alias + 512M mips (Series S)",
            Self::Dlss5Neural => "NVIDIA DLSS 5 NeuralScreen (F10 FG, Reflex 2 & extra tweaks OFF)",
            Self::StockClean => "100% vanilla Larp defaults — zero M0 engine overrides",
        }
    }

    pub fn preferred_launcher_hint(self) -> &'static str {
        match self {
            Self::MaxFpsSeriesS
            | Self::MaxRtSeriesS2k
            | Self::MaxRtSeriesS4k
            | Self::LowVramSafe => "Series S",
            Self::SeriesXBalanced
            | Self::MaxRtSeriesX2k
            | Self::MaxRtSeriesX4k
            | Self::MaxVisualsRt
            | Self::Ps5ProQuality
            | Self::Dlss5Neural => "Series X",
            _ => "Series X or Series S",
        }
    }
}

/// Loads the currently active preset from `Larp\M0ModMenu\M0Config.ini` (defaults to `SmartBalanced`
/// on fresh installs where no config file exists yet).
pub fn load_preset_from_larp(larp_dir: &Path, hw: &HardwareProfile) -> PresetChoice {
    let ini = larp_dir.join("M0ModMenu").join("M0Config.ini");
    if !ini.is_file() {
        return PresetChoice::SmartBalanced;
    }
    let cfg = BoostConfig::load_from_file(&ini, hw);
    let choice = PresetChoice::from_active_profile(cfg.active_profile);
    choice.clamp_for_hw(hw)
}

/// Applies the chosen preset to `M0Config.ini`, syncs `Larp\options.ini` (strict `options.ps1`-safe)
/// and `Larp\data\7952987A\settings.ini` (F10 picture & city-safe RT knobs), preserving hotkeys.
pub fn apply_preset_to_larp(
    raw_path: &Path,
    hw: &HardwareProfile,
    hk: HotkeySettings,
    preset: PresetChoice,
) -> Result<Vec<String>, String> {
    let larp_dir = normalize_larp_dir(raw_path).ok_or_else(|| {
        format!(
            "Could not find bin\\larp.exe inside:\r\n{}",
            raw_path.display()
        )
    })?;
    let m0_dir = larp_dir.join("M0ModMenu");
    let mut cfg = BoostConfig::load(&m0_dir, hw);
    if let Some(sp) = preset.to_smart_preset() {
        cfg.apply_preset(sp, hw);
    }
    cfg.open_vk = hk.open_vk;
    cfg.trainer_vk = hk.trainer_vk;
    cfg.waypoint_vk = hk.waypoint_vk;
    cfg.auto_check_updates = hk.auto_check_updates;
    cfg.auto_install_updates = hk.auto_install_updates;
    cfg.sanitize_guardrails();
    let saved_path = cfg
        .save(&m0_dir)
        .map_err(|e| format!("Failed to save {}: {e}", m0_dir.join("M0Config.ini").display()))?;

    let mut log = vec![format!(
        "Applied preset: {} -> {}",
        preset.name(),
        saved_path.display()
    )];

    // Sync options.ini (strict options.ps1-safe) + F10 settings.ini if preset sets a picture target.
    // Under StockClean (0 M0 Gfx), skip touching settings.ini/OptiScaler.ini completely.
    let opt_ini = larp_dir.join("options.ini");
    if opt_ini.is_file() {
        if let Err(e) = injector::sync_options_ini_at(&opt_ini, &cfg, hw) {
            log.push(format!("Note: options.ini sync skipped ({e})"));
        } else {
            log.push(if cfg.is_stock_clean() {
                "Reset Larp\\options.ini back to stock defaults (0 M0 Gfx)".into()
            } else {
                "Synced Larp\\options.ini (strict options.ps1-safe)".into()
            });
        }
    }
    if !cfg.is_stock_clean() {
        let f10_ini = larp_dir.join("data").join("7952987A").join("settings.ini");
        if cfg.f10_picture_target != m0_mod_menu::config::F10PictureTarget::KeepUserCurrent
            || (preset != PresetChoice::KeepCurrent && f10_ini.is_file())
        {
            if let Some(parent) = f10_ini.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            if let Err(e) = injector::sync_f10_settings_ini_at(&f10_ini, &cfg, hw) {
                log.push(format!("Note: F10 settings.ini sync skipped ({e})"));
            } else {
                log.push(format!(
                    "Synced F10 picture profile ({}) + RS Anti-Blur -> data\\7952987A\\settings.ini",
                    cfg.f10_picture_target.name()
                ));
            }
        }
        let opti_ini = larp_dir.join("bin").join("OptiScaler.ini");
        if opti_ini.is_file() {
            match injector::optimize_optiscaler_v10_ini_at(&opti_ini, &cfg, hw) {
                Ok(msg) => log.push(msg),
                Err(e) => log.push(format!("Note: OptiScaler.ini tune skipped ({e})")),
            }
        }
    }
    if cfg.ultra_rt_visuals {
        log.extend(ensure_or_warn_dlssnr_for_ultra_visuals(&larp_dir, hw, false, false));
    }
    if cfg.ps5_pro_quality && hw.is_under_12gb_vram() {
        log.push(
            "Advisory: PS5 Pro Quality recommends 12 GB+ VRAM; lower textures or switch to Smart Balanced if VRAM spills."
                .into(),
        );
    }
    if hw.needs_amd_rt_local_shadows_low() && !cfg.f10_picture_target.is_series_s() {
        log.push("Applied RX 7000/9000 workaround: rt_local_shadows=low for clean RT shadows.".into());
    }
    log.push(format!(
        "READY! Click 'LAUNCH {}' below, or run your normal series-x.cmd / series-s.cmd launcher anytime.",
        preset.preferred_launcher_hint().to_ascii_uppercase()
    ));
    Ok(log)
}

/// Resolved Larp game launcher target inside a validated `larp_dir`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LarpLauncher {
    BatchScript(PathBuf),
    PowerShellScript { script: PathBuf, series_s: bool },
}

impl LarpLauncher {
    pub fn display_file_name(&self) -> String {
        let p = match self {
            Self::BatchScript(p) => p,
            Self::PowerShellScript { script, .. } => script,
        };
        p.file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    }
}

/// Resolves the normal Larp launcher (`series-x.cmd` / `series-s.cmd`, `.bat` / title-case variants,
/// or `bin\launch.ps1` / `launch.ps1` fallback) inside a validated `larp_dir`.
pub fn resolve_larp_launcher(larp_dir: &Path, series_s: bool) -> Result<LarpLauncher, String> {
    let candidates: &[&str] = if series_s {
        &[
            "series-s.cmd",
            "series-s.bat",
            "Series S.cmd",
            "Series S.bat",
            "play-series-s.cmd",
            "launch-series-s.cmd",
        ]
    } else {
        &[
            "series-x.cmd",
            "series-x.bat",
            "Series X.cmd",
            "Series X.bat",
            "play-series-x.cmd",
            "launch-series-x.cmd",
            "series.cmd",
            "play.cmd",
            "launch.cmd",
        ]
    };
    for name in candidates {
        let p = larp_dir.join(name);
        if p.is_file() {
            return Ok(LarpLauncher::BatchScript(p));
        }
    }
    let ps1_bin = larp_dir.join("bin").join("launch.ps1");
    if ps1_bin.is_file() {
        return Ok(LarpLauncher::PowerShellScript {
            script: ps1_bin,
            series_s,
        });
    }
    let ps1_root = larp_dir.join("launch.ps1");
    if ps1_root.is_file() {
        return Ok(LarpLauncher::PowerShellScript {
            script: ps1_root,
            series_s,
        });
    }
    let expected = if series_s { "series-s.cmd" } else { "series-x.cmd" };
    Err(format!(
        "Could not find {expected} or bin\\launch.ps1 inside:\r\n{}",
        larp_dir.display()
    ))
}

/// Reads a text file cleanly handling UTF-8 BOM (`EF BB BF`), UTF-16 LE (`FF FE`), and UTF-16 BE
/// (`FE FF`) encodings written by Windows PowerShell 5.1 `Set-Content -Encoding utf8` / `Out-File`.
pub fn read_text_strip_bom(path: &Path) -> std::io::Result<String> {
    let bytes = std::fs::read(path)?;
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        Ok(String::from_utf8_lossy(&bytes[3..]).into_owned())
    } else if bytes.starts_with(&[0xFF, 0xFE]) && bytes.len() >= 2 {
        let u16s: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        Ok(String::from_utf16_lossy(&u16s))
    } else if bytes.starts_with(&[0xFE, 0xFF]) && bytes.len() >= 2 {
        let u16s: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_be_bytes([c[0], c[1]]))
            .collect();
        Ok(String::from_utf16_lossy(&u16s))
    } else {
        Ok(String::from_utf8_lossy(&bytes)
            .trim_start_matches('\u{FEFF}')
            .to_owned())
    }
}

/// Advisory check for `Larp\game-dir.txt` when `bin\launch.ps1` (or `launch.ps1`) references it.
/// Handles PowerShell 5.1 UTF-8 BOM (`EF BB BF`), UTF-16 LE/BE, quotes, and relative paths.
/// Used as a non-blocking warning — NEVER blocks launching an existing `series-x.cmd` / `series-s.cmd`.
pub fn validate_larp_game_dir_if_needed(larp_dir: &Path) -> Result<(), String> {
    let ps1 = [larp_dir.join("bin").join("launch.ps1"), larp_dir.join("launch.ps1")]
        .into_iter()
        .find(|p| p.is_file());
    let Some(ps1_path) = ps1 else {
        return Ok(());
    };
    let Ok(src) = read_text_strip_bom(&ps1_path) else {
        return Ok(());
    };
    if !src.to_ascii_lowercase().contains("game-dir.txt") {
        return Ok(());
    }
    let game_file = larp_dir.join("game-dir.txt");
    if !game_file.is_file() {
        return Err(format!(
            "Note: {} not found — if Larp asks for the game folder, run configure.cmd once.",
            game_file.display()
        ));
    }
    let text = read_text_strip_bom(&game_file).unwrap_or_default();
    let first_line = text
        .lines()
        .map(|l| l.trim_start_matches('\u{FEFF}').trim())
        .find(|l| !l.is_empty())
        .unwrap_or("")
        .trim_matches('"')
        .to_owned();
    if first_line.is_empty() {
        return Err(format!(
            "Note: {} is empty — if Larp asks for the game folder, run configure.cmd once.",
            game_file.display()
        ));
    }
    let raw_dir = PathBuf::from(&first_line);
    let resolved_dir = if raw_dir.is_absolute() {
        raw_dir
    } else {
        larp_dir.join(raw_dir)
    };
    let title_exe = resolved_dir.join("game_scarlett_master.exe");
    if !title_exe.is_file() {
        return Err(format!(
            "Note: game-dir.txt points to {} (game_scarlett_master.exe not seen directly there — run configure.cmd if Larp fails to start).",
            resolved_dir.display()
        ));
    }
    Ok(())
}

/// Builds the safe `cmd.exe /D /C` raw argument string that handles spaces, `&`, `(`, `)`, and
/// Unicode characters in batch script paths reliably.
pub fn format_cmd_raw_arg(script: &Path) -> String {
    format!("/D /C \"\"{}\"{}\"", script.display(), "")
}

#[cfg(windows)]
fn remove_zone_identifier(path: &Path) {
    let ads = format!("{}:Zone.Identifier", path.display());
    let _ = std::fs::remove_file(ads);
}

#[cfg(windows)]
fn ensure_windows_system_path() -> String {
    let sys = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    let sys32 = format!(r"{sys}\System32");
    let ps_dir = format!(r"{sys}\System32\WindowsPowerShell\v1.0");
    let cur = std::env::var("PATH").unwrap_or_default();
    let mut parts: Vec<String> = Vec::new();
    let has_dir = |needle: &str| {
        cur.split(';')
            .any(|seg| seg.trim().trim_end_matches('\\').eq_ignore_ascii_case(needle))
    };
    if !has_dir(&sys32) {
        parts.push(sys32);
    }
    if !has_dir(&ps_dir) {
        parts.push(ps_dir);
    }
    if !cur.is_empty() {
        parts.push(cur);
    }
    parts.join(";")
}

#[cfg(windows)]
fn scrub_larp_env(cmd: &mut std::process::Command) {
    for (k, _) in std::env::vars_os() {
        let up = k.to_string_lossy().to_ascii_uppercase();
        if up.starts_with("LARP_") || up == "DARNER_HDR" {
            cmd.env_remove(&k);
        }
    }
    cmd.env("PATH", ensure_windows_system_path());
}

#[cfg(windows)]
pub fn spawn_batch_script(script: &Path, work_dir: &Path, new_console: bool) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    remove_zone_identifier(script);
    let sys = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    let cmd_exe = PathBuf::from(&sys).join("System32").join("cmd.exe");
    let exe = if cmd_exe.is_file() {
        cmd_exe
    } else {
        PathBuf::from("cmd.exe")
    };
    let flags = if new_console {
        CREATE_NEW_CONSOLE | CREATE_NEW_PROCESS_GROUP
    } else {
        CREATE_NO_WINDOW
    };
    let mut cmd = std::process::Command::new(&exe);
    cmd.raw_arg(format_cmd_raw_arg(script))
        .current_dir(work_dir)
        .creation_flags(flags);
    scrub_larp_env(&mut cmd);
    cmd.spawn()
        .map(|_| ())
        .map_err(|e| format!("Failed starting {} via cmd.exe: {e}", script.display()))
}

#[cfg(windows)]
fn spawn_powershell_launcher(script: &Path, work_dir: &Path, series_s: bool) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;

    remove_zone_identifier(script);
    let sys = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    let ps_exe = PathBuf::from(&sys)
        .join("System32")
        .join("WindowsPowerShell")
        .join("v1.0")
        .join("powershell.exe");
    let exe = if ps_exe.is_file() {
        ps_exe
    } else {
        PathBuf::from("powershell.exe")
    };
    let ps_cmd = if series_s {
        "try { & $env:M0_LAUNCH_PS1 -SeriesS } catch { Write-Host $_ -ForegroundColor Red; Read-Host 'Press Enter to close'; exit 1 }"
    } else {
        "try { & $env:M0_LAUNCH_PS1 } catch { Write-Host $_ -ForegroundColor Red; Read-Host 'Press Enter to close'; exit 1 }"
    };
    let mut cmd = std::process::Command::new(&exe);
    cmd.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", ps_cmd])
        .current_dir(work_dir)
        .creation_flags(CREATE_NEW_CONSOLE | CREATE_NEW_PROCESS_GROUP);
    scrub_larp_env(&mut cmd);
    cmd.env("M0_LAUNCH_PS1", script);
    cmd.spawn()
        .map(|_| ())
        .map_err(|e| format!("Failed starting {} via powershell.exe: {e}", script.display()))
}

/// Launches GTA 6 (Larp) reliably via direct `cmd.exe` / `powershell.exe` `CreateProcessW`
/// (`CREATE_NEW_CONSOLE`), immune to broken `.cmd` file associations, SmartScreen `Zone.Identifier`
/// ShellExecute blocks, missing `WindowsPowerShell` in `PATH`, and paths with spaces/`&`/parentheses.
#[cfg(windows)]
pub fn launch_larp_game(raw_path: &Path, series_s: bool) -> Result<String, String> {
    let larp_dir = normalize_larp_dir(raw_path).ok_or_else(|| {
        format!(
            "Select a valid Larp folder first (missing bin\\larp.exe in {}).",
            raw_path.display()
        )
    })?;
    if is_larp_running() {
        return Err("larp.exe is already running! Close the active game window before launching again.".into());
    }
    // Non-blocking advisory only: never prevent a working series-x.cmd / series-s.cmd from launching!
    let advisory = validate_larp_game_dir_if_needed(&larp_dir).err();
    // Auto-repair options.ini against strict LarpCity v1.2.4+ launch.ps1 / options.ps1 before launching!
    let _ = m0_mod_menu::injector::repair_options_ini_at(&larp_dir.join("options.ini"));
    remove_zone_identifier(&larp_dir.join("bin").join("launch.ps1"));

    let launcher = resolve_larp_launcher(&larp_dir, series_s)?;
    let launched_name = launcher.display_file_name();
    let direct_res = match &launcher {
        LarpLauncher::BatchScript(script) => spawn_batch_script(script, &larp_dir, true),
        LarpLauncher::PowerShellScript { script, series_s } => {
            spawn_powershell_launcher(script, &larp_dir, *series_s)
        }
    };

    if let Err(primary_err) = direct_res {
        // Fallback: if batch script failed, try bin\launch.ps1 directly before ShellExecuteW.
        let ps1_fallback = larp_dir.join("bin").join("launch.ps1");
        if matches!(launcher, LarpLauncher::BatchScript(_)) && ps1_fallback.is_file() {
            if spawn_powershell_launcher(&ps1_fallback, &larp_dir, series_s).is_ok() {
                let mode = if series_s { "Series S" } else { "Series X" };
                return Ok(format!(
                    "Launched GTA 6 (Larp — {mode}) via bin\\launch.ps1!"
                ));
            }
        }
        // Final fallback: COM-initialized ShellExecuteW
        let target = match &launcher {
            LarpLauncher::BatchScript(p) => p.clone(),
            LarpLauncher::PowerShellScript { script, .. } => script.clone(),
        };
        let verb: Vec<u16> = "open\0".encode_utf16().collect();
        let file_w: Vec<u16> = target
            .to_string_lossy()
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let dir_w: Vec<u16> = larp_dir
            .to_string_lossy()
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let rc = unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(
                None,
                windows::Win32::System::Com::COINIT_APARTMENTTHREADED,
            );
            let r = windows_sys::Win32::UI::Shell::ShellExecuteW(
                std::ptr::null_mut(),
                verb.as_ptr(),
                file_w.as_ptr(),
                std::ptr::null(),
                dir_w.as_ptr(),
                windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL,
            ) as isize;
            windows::Win32::System::Com::CoUninitialize();
            r
        };
        if rc <= 32 {
            return Err(format!(
                "{primary_err} (ShellExecute fallback also failed: code {rc})."
            ));
        }
    }

    let mode = if series_s { "Series S" } else { "Series X" };
    if let Some(note) = advisory {
        Ok(format!(
            "Launched GTA 6 (Larp — {mode}) via {launched_name}! ({note})"
        ))
    } else {
        Ok(format!(
            "Launched GTA 6 (Larp — {mode}) via {launched_name}!"
        ))
    }
}

#[cfg(not(windows))]
pub fn launch_larp_game(_raw_path: &Path, _series_s: bool) -> Result<String, String> {
    Err("Direct game launch is supported on Windows only.".into())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HotkeySettings {
    pub open_vk: u32,
    pub trainer_vk: u32,
    pub waypoint_vk: u32,
    pub open_pad: u32,
    pub trainer_pad: u32,
    pub waypoint_pad: u32,
    pub auto_check_updates: bool,
    pub auto_install_updates: bool,
    pub mod_menu_only: bool,
    pub language: Language,
}

impl Default for HotkeySettings {
    fn default() -> Self {
        Self {
            open_vk: 0x2D,     // Insert
            trainer_vk: 0x73,  // F4
            waypoint_vk: 0x75, // F6
            open_pad: m0_mod_menu::gamepad::DEFAULT_OPEN_PAD,
            trainer_pad: m0_mod_menu::gamepad::DEFAULT_TRAINER_PAD,
            waypoint_pad: m0_mod_menu::gamepad::DEFAULT_WAYPOINT_PAD,
            auto_check_updates: true,
            auto_install_updates: true,
            mod_menu_only: false,
            language: Language::English,
        }
    }
}

/// Loads saved hotkeys, language & auto-update preference from `Larp\M0ModMenu\M0Config.ini` if present.
pub fn load_hotkeys_from_larp(larp_dir: &Path, hw: &HardwareProfile) -> HotkeySettings {
    let ini = larp_dir.join("M0ModMenu").join("M0Config.ini");
    if !ini.is_file() {
        return HotkeySettings::default();
    }
    let cfg = BoostConfig::load_from_file(&ini, hw);
    HotkeySettings {
        open_vk: cfg.open_vk,
        trainer_vk: cfg.trainer_vk,
        waypoint_vk: cfg.waypoint_vk,
        open_pad: cfg.open_pad,
        trainer_pad: cfg.trainer_pad,
        waypoint_pad: cfg.waypoint_pad,
        auto_check_updates: cfg.auto_check_updates,
        auto_install_updates: cfg.auto_install_updates,
        mod_menu_only: cfg.mod_menu_only,
        language: cfg.language,
    }
}

/// Saves hotkeys, language & auto-update toggle into `Larp\M0ModMenu\M0Config.ini` (preserving all existing
/// tuned settings, or creating a hardware-auto-tuned config if none exists yet).
pub fn save_hotkeys_to_larp(
    raw_path: &Path,
    hw: &HardwareProfile,
    hk: HotkeySettings,
) -> Result<(HotkeySettings, String), String> {
    let larp_dir = normalize_larp_dir(raw_path).ok_or_else(|| {
        format!(
            "Could not find bin\\larp.exe inside:\r\n{}",
            raw_path.display()
        )
    })?;
    let m0_dir = larp_dir.join("M0ModMenu");
    let mut cfg = BoostConfig::load(&m0_dir, hw);
    cfg.open_vk = hk.open_vk;
    cfg.trainer_vk = hk.trainer_vk;
    cfg.waypoint_vk = hk.waypoint_vk;
    cfg.open_pad = hk.open_pad;
    cfg.trainer_pad = hk.trainer_pad;
    cfg.waypoint_pad = hk.waypoint_pad;
    cfg.auto_check_updates = hk.auto_check_updates;
    cfg.auto_install_updates = hk.auto_install_updates;
    cfg.mod_menu_only = hk.mod_menu_only;
    cfg.language = hk.language;
    cfg.sanitize_guardrails();
    let saved_path = cfg
        .save(&m0_dir)
        .map_err(|e| format!("Failed to save {}: {e}", m0_dir.join("M0Config.ini").display()))?;
    let sanitized = HotkeySettings {
        open_vk: cfg.open_vk,
        trainer_vk: cfg.trainer_vk,
        waypoint_vk: cfg.waypoint_vk,
        open_pad: cfg.open_pad,
        trainer_pad: cfg.trainer_pad,
        waypoint_pad: cfg.waypoint_pad,
        auto_check_updates: cfg.auto_check_updates,
        auto_install_updates: cfg.auto_install_updates,
        mod_menu_only: cfg.mod_menu_only,
        language: cfg.language,
    };
    let mode_tag = if sanitized.mod_menu_only {
        "F4-Only"
    } else {
        "Full"
    };
    let summary = format!(
        "Saved settings -> {}  (Mode={} | Lang={} | Menu=[{}] | Trainer=[{}] | Waypoint=[{}] | Auto-Check={} | Auto-Install={})",
        saved_path.display(),
        mode_tag,
        sanitized.language.ini_val(),
        vk_display_name(sanitized.open_vk),
        vk_display_name(sanitized.trainer_vk),
        vk_display_name(sanitized.waypoint_vk),
        if sanitized.auto_check_updates { "ON" } else { "OFF" },
        if sanitized.auto_install_updates { "ON" } else { "OFF" }
    );
    Ok((sanitized, summary))
}

mod meta {
    include!(concat!(env!("OUT_DIR"), "/payload_meta.rs"));
}

const PAYLOAD_DXGI: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/payload_dxgi.bin"));
const PAYLOAD_RVAS: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/payload_rvas.json"));
const PAYLOAD_NAMES: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/payload_names.json"));

fn verify_payload<'a>(bytes: &'a [u8], expected_len: usize, label: &str) -> Result<&'a [u8], String> {
    if bytes.len() != expected_len {
        return Err(format!(
            "Embedded {label} payload size mismatch (got {} / {expected_len} bytes)",
            bytes.len()
        ));
    }
    Ok(bytes)
}

/// Returns `true` when `dll_path` exists as a regular file and its contents exactly match the
/// embedded `dxgi.dll` payload compiled into this launcher (fast length check + streaming compare).
pub fn is_embedded_m0_dll_current(dll_path: &Path) -> bool {
    use std::io::Read;

    if PAYLOAD_DXGI.len() != meta::DXGI_RAW_LEN {
        return false;
    }
    let Ok(md) = std::fs::metadata(dll_path) else {
        return false;
    };
    if !md.is_file() || md.len() != PAYLOAD_DXGI.len() as u64 {
        return false;
    }
    let Ok(mut file) = std::fs::File::open(dll_path) else {
        return false;
    };
    let mut buf = [0u8; 64 * 1024];
    let mut offset = 0usize;
    loop {
        match file.read(&mut buf) {
            Ok(0) => return offset == PAYLOAD_DXGI.len(),
            Ok(n) => {
                let end = offset + n;
                if end > PAYLOAD_DXGI.len() || buf[..n] != PAYLOAD_DXGI[offset..end] {
                    return false;
                }
                offset = end;
            }
            Err(_) => return false,
        }
    }
}

#[cfg(test)]
pub(crate) fn embedded_dxgi_bytes() -> &'static [u8] {
    PAYLOAD_DXGI
}

/// Normalizes a user-supplied path (accepts either `Larp\`, `Larp\bin\`, or a GTA VI parent folder containing `Larp\`).
pub fn normalize_larp_dir(raw: &Path) -> Option<PathBuf> {
    let trimmed = raw
        .to_string_lossy()
        .trim()
        .trim_matches('"')
        .trim_end_matches(['\\', '/'])
        .to_owned();
    if trimmed.is_empty() {
        return None;
    }
    let p = PathBuf::from(trimmed);
    if p.join("bin").join("larp.exe").is_file()
        || p.join("bin").join("larp-znver5.exe").is_file()
    {
        return Some(p);
    }
    if p.join("Larp").join("bin").join("larp.exe").is_file()
        || p.join("Larp").join("bin").join("larp-znver5.exe").is_file()
    {
        return Some(p.join("Larp"));
    }
    if (p.join("larp.exe").is_file() || p.join("larp-znver5.exe").is_file())
        && p.file_name()
            .is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case("bin"))
        && let Some(parent) = p.parent()
    {
        return Some(parent.to_path_buf());
    }
    None
}

/// Checks whether a DLL file contains our M0 (or legacy Larp Boost) proxy sentinel marker.
pub fn is_m0_proxy_dll(path: &Path) -> bool {
    let Ok(bytes) = std::fs::read(path) else {
        return false;
    };
    contains_bytes(&bytes, b"M0ModMenuProxyMarker")
        || contains_bytes(&bytes, b"LarpBoostProxyMarker")
}

/// Checks whether a DLL file on disk is OptiScaler (renamed to `dxgi.dll`, `dxgi_chain.dll`,
/// `winmm.dll`, `version.dll`, `d3d12.dll`, `dbghelp.dll`, etc.).
pub fn is_optiscaler_dll(path: &Path) -> bool {
    let Ok(bytes) = std::fs::read(path) else {
        return false;
    };
    const UTF16_OPTISCALER: &[u8] = b"O\0p\0t\0i\0S\0c\0a\0l\0e\0r\0.\0d\0l\0l\0";
    contains_bytes(&bytes, b"OptiScaler.dll")
        || contains_bytes(&bytes, b"OptiScaler.ini")
        || contains_bytes(&bytes, UTF16_OPTISCALER)
}

/// Detects whether OptiScaler or `AMDNR 0.3.5.8.30` is installed inside `bin_dir` (`Larp\bin\`),
/// returning a short label describing what was found (e.g. `"AMDNR OptiScaler (bin\\dxgi.dll)"`,
/// `"bin\\dxgi.dll"`, `"bin\\OptiScaler.ini"`).
pub fn detect_optiscaler_in_bin(bin_dir: &Path) -> Option<String> {
    let has_amdnr_dll = bin_dir.join("MochizukiNrRuntime.dll").is_file()
        || bin_dir.join("LmxxfNrRuntime.dll").is_file()
        || bin_dir.join("OptiScaler").join("MochizukiNrRuntime.dll").is_file()
        || bin_dir.join("OptiScaler").join("LmxxfNrRuntime.dll").is_file();
    let has_amdnr = has_amdnr_dll
        || bin_dir.join("AMDNR_backup").is_dir()
        || bin_dir.join("amdnr.log").is_file()
        || m0_mod_menu::amd_support::optiscaler_ini_has_amdnr_markers(&bin_dir.join("OptiScaler.ini"));
    let has_dlssnr_live = [
        "OptiScaler.dll",
        "dxgi.dll",
        "dxgi_chain.dll",
        "version.dll",
        "winmm.dll",
        "d3d12.dll",
        "dbghelp.dll",
    ]
    .iter()
    .any(|name| {
        let p = bin_dir.join(name);
        p.is_file()
            && !is_m0_proxy_dll(&p)
            && std::fs::read(&p)
                .map(|b| contains_bytes(&b, b"DLSS-NR live settings"))
                .unwrap_or(false)
    });
    let tag = |base: String| {
        if has_amdnr {
            format!("AMDNR OptiScaler ({base})")
        } else if has_dlssnr_live {
            format!("OptiScaler PreSR v0.8.93 ({base})")
        } else {
            base
        }
    };
    for name in [
        "dxgi.dll",
        "dxgi_chain.dll",
        "OptiScaler.dll",
        "winmm.dll",
        "version.dll",
        "d3d12.dll",
        "dbghelp.dll",
        "wininet.dll",
        "winhttp.dll",
    ] {
        let p = bin_dir.join(name);
        if p.is_file() && !is_m0_proxy_dll(&p) && is_optiscaler_dll(&p) {
            return Some(tag(format!("bin\\{name}")));
        }
    }
    let nested_opti = bin_dir.join("OptiScaler").join("OptiScaler.dll");
    if nested_opti.is_file() && is_optiscaler_dll(&nested_opti) {
        return Some(tag("bin\\OptiScaler\\OptiScaler.dll".into()));
    }
    if has_amdnr_dll {
        return Some("AMDNR 0.3.5.8 (bin\\)".into());
    }
    None
}

/// Detects whether OptiScaler is installed in `larp_dir\bin\`.
pub fn detect_optiscaler_in_larp(larp_dir: &Path) -> Option<String> {
    detect_optiscaler_in_bin(&larp_dir.join("bin"))
}

fn contains_bytes(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() || haystack.len() < needle.len() {
        return false;
    }
    haystack.windows(needle.len()).any(|w| w == needle)
}

/// Automatically searches nearby folders and shallow drive roots for an existing `Larp\bin\larp.exe`.
pub fn auto_detect_larp_dir() -> Option<PathBuf> {
    let mut direct_cands = Vec::new();
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        direct_cands.push(dir.to_path_buf());
        if let Some(p1) = dir.parent() {
            direct_cands.push(p1.to_path_buf());
            if let Some(p2) = p1.parent() {
                direct_cands.push(p2.to_path_buf());
            }
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        direct_cands.push(cwd);
    }
    if let Ok(game_env) = std::env::var("LARP_GAME_DIR") {
        direct_cands.push(PathBuf::from(game_env));
    }
    for c in direct_cands {
        if let Some(found) = normalize_larp_dir(&c) {
            return Some(found);
        }
    }

    // Fast shallow scan of drive roots (e.g., C:\Larp, D:\GTA VI*\Larp, E:\Games\*\Larp)
    for letter in b'C'..=b'Z' {
        let root = PathBuf::from(format!("{}:\\", letter as char));
        if !root.is_dir() {
            continue;
        }
        if let Some(found) = normalize_larp_dir(&root) {
            return Some(found);
        }
        let Ok(entries) = std::fs::read_dir(&root) else {
            continue;
        };
        for entry in entries.flatten().take(96) {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            if let Some(found) = normalize_larp_dir(&path) {
                return Some(found);
            }
            // Also check one level inside common game folders (e.g., D:\Games\GTA VI\Larp)
            let name_low = entry.file_name().to_string_lossy().to_ascii_lowercase();
            if matches!(
                name_low.as_str(),
                "games" | "game" | "gta" | "gta6" | "larp" | "program files" | "users"
            ) && let Ok(sub) = std::fs::read_dir(&path)
            {
                for se in sub.flatten().take(64) {
                    let sp = se.path();
                    if sp.is_dir()
                        && let Some(found) = normalize_larp_dir(&sp)
                    {
                        return Some(found);
                    }
                }
            }
        }
    }
    None
}

enum RemoveFileOutcome {
    Removed,
    Retired(PathBuf),
}

fn clear_readonly_attr(path: &Path) {
    if let Ok(md) = std::fs::metadata(path) {
        let mut perm = md.permissions();
        if perm.readonly() {
            perm.set_readonly(false);
            let _ = std::fs::set_permissions(path, perm);
        }
    }
}

fn schedule_hide_and_delete_on_reboot(path: &Path) {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Storage::FileSystem::{
            FILE_ATTRIBUTE_HIDDEN, MOVEFILE_DELAY_UNTIL_REBOOT, MoveFileExW, SetFileAttributesW,
        };
        let wide: Vec<u16> = path
            .as_os_str()
            .to_string_lossy()
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        unsafe {
            let _ = SetFileAttributesW(wide.as_ptr(), FILE_ATTRIBUTE_HIDDEN);
            let _ = MoveFileExW(
                wide.as_ptr(),
                std::ptr::null(),
                MOVEFILE_DELAY_UNTIL_REBOOT,
            );
        }
    }
    #[cfg(not(windows))]
    let _ = path;
}

#[cfg(all(windows, not(test)))]
fn find_running_process_matching<F: Fn(&str) -> bool>(pred: F) -> Option<String> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
        TH32CS_SNAPPROCESS,
    };
    let h = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if h == INVALID_HANDLE_VALUE || h.is_null() {
        return None;
    }
    let mut pe = PROCESSENTRY32W {
        dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
        ..unsafe { std::mem::zeroed() }
    };
    let mut matched = None;
    let mut ok = unsafe { Process32FirstW(h, &mut pe) != 0 };
    while ok {
        let len = pe
            .szExeFile
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(pe.szExeFile.len());
        let proc_name = String::from_utf16_lossy(&pe.szExeFile[..len]);
        if pred(&proc_name) {
            matched = Some(proc_name);
            break;
        }
        pe.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        ok = unsafe { Process32NextW(h, &mut pe) != 0 };
    }
    unsafe {
        let _ = CloseHandle(h);
    }
    matched
}

#[cfg(any(not(windows), test))]
fn find_running_process_matching<F: Fn(&str) -> bool>(_pred: F) -> Option<String> {
    None
}

#[cfg(all(windows, not(test)))]
fn find_running_process(names: &[&str]) -> Option<String> {
    find_running_process_matching(|proc_name| {
        names
            .iter()
            .any(|target| proc_name.eq_ignore_ascii_case(target))
    })
}

#[cfg(any(not(windows), test))]
fn find_running_process(_names: &[&str]) -> Option<String> {
    None
}

fn lock_blocker_hint() -> String {
    if let Some(proc_name) = find_running_process(&[
        "vodka-continued-launcher.exe",
        "vodka-continued.exe",
        "vodka-native.exe",
        "vodka-launcher.exe",
        "vodka.exe",
        "larpcity-launcher.exe",
        "larp.exe",
        "tequila-launcher.exe",
        "tequila.exe",
        "mandy-launcher.exe",
        "leonida.exe",
        "game_scarlett_master.exe",
        "OneDrive.exe",
    ]) {
        format!(
            " ({proc_name} is open or locking this folder — close it, pause OneDrive sync, or run M0 as Administrator and try again)"
        )
    } else {
        " (close VODKA / Larp Launcher, pause OneDrive sync, or run M0 as Administrator and try again)"
            .to_owned()
    }
}

/// Deletes `path` cleanly, clearing any ReadOnly attribute and retrying briefly across transient
/// AV/OneDrive locks. If Windows denies in-place deletion because another process (e.g.
/// `vodka-launcher.exe`) still holds the DLL mapped via `LoadLibrary`, moves the file aside to a
/// hidden sibling `.old*` name on the same volume (which NTFS allows even on loaded DLLs!) and
/// schedules delayed OS cleanup — freeing the active path immediately.
fn remove_or_retire_locked_file(path: &Path, label: &str) -> Result<RemoveFileOutcome, String> {
    if !path.is_file() {
        return Ok(RemoveFileOutcome::Removed);
    }
    clear_readonly_attr(path);
    remove_zone_identifier(path);

    let mut last_err: Option<std::io::Error> = None;
    for attempt in 0..4 {
        match std::fs::remove_file(path) {
            Ok(()) => return Ok(RemoveFileOutcome::Removed),
            Err(e) => {
                last_err = Some(e);
                if attempt < 3 {
                    std::thread::sleep(std::time::Duration::from_millis(35));
                }
            }
        }
    }

    let err = last_err.expect("at least one attempt recorded");
    if (err.kind() == std::io::ErrorKind::PermissionDenied
        || matches!(err.raw_os_error(), Some(5 | 32)))
        && let Some(parent) = path.parent()
    {
        let base_name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_owned();
        let pid = std::process::id();
        for idx in 0..8usize {
            let cand = if idx == 0 {
                parent.join(format!("{base_name}.old"))
            } else {
                parent.join(format!("{base_name}.old.{pid}.{idx}"))
            };
            if cand.exists() {
                clear_readonly_attr(&cand);
                if std::fs::remove_file(&cand).is_err() {
                    continue;
                }
            }
            if std::fs::rename(path, &cand).is_ok() {
                clear_readonly_attr(&cand);
                if std::fs::remove_file(&cand).is_ok() {
                    return Ok(RemoveFileOutcome::Removed);
                }
                schedule_hide_and_delete_on_reboot(&cand);
                return Ok(RemoveFileOutcome::Retired(cand));
            }
        }
    }

    Err(format!(
        "Failed to remove {label}: {err}{}",
        lock_blocker_hint()
    ))
}

fn write_file_replacing_locked(path: &Path, bytes: &[u8], label: &str) -> Result<(), String> {
    if path.exists() {
        clear_readonly_attr(path);
    }
    match std::fs::write(path, bytes) {
        Ok(()) => Ok(()),
        Err(err)
            if path.is_file()
                && (err.kind() == std::io::ErrorKind::PermissionDenied
                    || matches!(err.raw_os_error(), Some(5 | 32))) =>
        {
            let _ = remove_or_retire_locked_file(path, label)?;
            std::fs::write(path, bytes)
                .map_err(|e| format!("Failed to write {}: {e}", path.display()))
        }
        Err(err) => Err(format!("Failed to write {}: {err}", path.display())),
    }
}

fn clear_readonly_recursive(dir: &Path) {
    clear_readonly_attr(dir);
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in rd.flatten() {
        let p = entry.path();
        clear_readonly_attr(&p);
        if p.is_dir() {
            clear_readonly_recursive(&p);
        }
    }
}

fn remove_dir_all_safe(dir: &Path, label: &str) -> Result<(), String> {
    if !dir.is_dir() {
        return Ok(());
    }
    clear_readonly_recursive(dir);
    match std::fs::remove_dir_all(dir) {
        Ok(()) => Ok(()),
        Err(err)
            if err.kind() == std::io::ErrorKind::PermissionDenied
                || matches!(err.raw_os_error(), Some(5 | 32)) =>
        {
            if let Some(parent) = dir.parent()
                && let Some(name) = dir.file_name().map(|n| n.to_string_lossy().into_owned())
            {
                let pid = std::process::id();
                for idx in 0..8usize {
                    let retired = parent.join(format!(".{name}.old.{pid}.{idx}"));
                    if !retired.exists() && std::fs::rename(dir, &retired).is_ok() {
                        schedule_hide_and_delete_on_reboot(&retired);
                        return Ok(());
                    }
                }
            }
            Err(format!(
                "Failed to remove {label}: {err}{}",
                lock_blocker_hint()
            ))
        }
        Err(err) => Err(format!("Failed to remove {label}: {err}")),
    }
}

/// Returns true if `larp.exe`, `larp-znver5.exe`, `lmb.exe`, or `game_scarlett_master.exe` is currently running.
pub fn is_larp_running() -> bool {
    find_running_process(&[
        "larp.exe",
        "larp-znver5.exe",
        "lmb.exe",
        "game_scarlett_master.exe",
    ])
    .is_some()
}

/// Checks if M0 Mod Menu is already installed in `larp_dir` (either as `bin\dxgi.dll` proxy or
/// as OptiScaler-safe Standalone `mods\M0ModMenu.dll`).
pub fn is_m0_installed(larp_dir: &Path) -> bool {
    let dll = larp_dir.join("bin").join("dxgi.dll");
    let mods_dll = larp_dir.join("mods").join("M0ModMenu.dll");
    (dll.is_file() && is_m0_proxy_dll(&dll)) || (mods_dll.is_file() && is_m0_proxy_dll(&mods_dll))
}

/// Installs or updates M0 Mod Menu cleanly into `larp_dir` and saves configured hotkeys/updater.
pub fn install_m0(
    raw_path: &Path,
    hw: &HardwareProfile,
    hk: HotkeySettings,
) -> Result<Vec<String>, String> {
    let larp_dir = normalize_larp_dir(raw_path).ok_or_else(|| {
        format!(
            "Could not find bin\\larp.exe inside:\r\n{}\r\n\r\nPlease select your Larp folder (or the GTA VI folder containing Larp\\).",
            raw_path.display()
        )
    })?;

    if is_larp_running() {
        return Err(
            "larp.exe is currently running! Please close the game first, then click Install again."
                .into(),
        );
    }

    let mut log = Vec::new();
    let bin_dir = larp_dir.join("bin");
    let m0_dir = larp_dir.join("M0ModMenu");
    let trainer_dir = m0_dir.join("trainer");
    let mods_dir = larp_dir.join("mods");

    let dxgi_bytes = verify_payload(PAYLOAD_DXGI, meta::DXGI_RAW_LEN, "dxgi.dll")?;
    let rvas_bytes = verify_payload(PAYLOAD_RVAS, meta::RVAS_RAW_LEN, "rvas.json")?;
    let names_bytes = verify_payload(PAYLOAD_NAMES, meta::NAMES_RAW_LEN, "names.json")?;

    // Detect OptiScaler / AMDNR in Larp\bin\: OptiScaler checks its own DLL filename (`dxgi.dll` /
    // `winmm.dll` / etc.) and Detours DXGI/D3D12 internally, so renaming OptiScaler to
    // `dxgi_chain.dll` causes `exit -1073741571` / `exit -1073741819`!
    // When OptiScaler / AMDNR is present, auto-repair any broken chain and install M0 cleanly at
    // `Larp\mods\M0ModMenu.dll` while KEEPING the full Booster + AMD Hub + Picture Settings active
    // (auto-shifting M0's Booster key from [Insert] -> [Home] so OptiScaler/AMDNR keeps [Insert]!).
    let dst_dll = bin_dir.join("dxgi.dll");
    let chain_dll = bin_dir.join("dxgi_chain.dll");
    let mods_m0_dll = mods_dir.join("M0ModMenu.dll");
    let is_lmb = m0_mod_menu::injector::is_lmb_root(&larp_dir);
    let optiscaler_hit = detect_optiscaler_in_bin(&bin_dir);
    let mut hk = hk;

    if is_lmb {
        log.push(
            "larp-more-better (LMB) detected — installing crash-free mods\\M0ModMenu.dll in [F4] Trainer + Live Picture Studio mode!".into(),
        );
        if dst_dll.is_file() && is_m0_proxy_dll(&dst_dll) {
            if chain_dll.is_file() {
                let _ = remove_or_retire_locked_file(&dst_dll, "conflicting M0 bin\\dxgi.dll");
                let _ = std::fs::rename(&chain_dll, &dst_dll);
                log.push("Restored bin\\dxgi_chain.dll -> bin\\dxgi.dll".into());
            } else {
                let _ = remove_or_retire_locked_file(&dst_dll, "conflicting M0 bin\\dxgi.dll")?;
                log.push(
                    "Removed conflicting M0 bin\\dxgi.dll (LMB owns bin\\dxgi.dll + mods\\ loader)"
                        .into(),
                );
            }
        }
        let _ = m0_mod_menu::updater::cleanup_stale_old_files(&bin_dir, "dxgi.dll");

        std::fs::create_dir_all(&mods_dir)
            .map_err(|e| format!("Failed to create {}: {e}", mods_dir.display()))?;
        write_file_replacing_locked(&mods_m0_dll, &dxgi_bytes, "mods\\M0ModMenu.dll").map_err(|e| {
            format!("{e} (make sure LMB / larp.exe is closed and folder is writable)")
        })?;
        hk.mod_menu_only = true;
        log.push(format!(
            "Installed LMB-native M0 Mod Menu ({:.2} MB) -> {}",
            dxgi_bytes.len() as f64 / (1024.0 * 1024.0),
            mods_m0_dll.display()
        ));
    } else if let Some(ref opti_where) = optiscaler_hit {
        log.push(format!(
            "OptiScaler / AMDNR detected ({opti_where}) — using crash-free Larp\\mods\\M0ModMenu.dll coexistence!"
        ));
        // Auto-repair any previous install that renamed OptiScaler's dxgi.dll -> dxgi_chain.dll
        if chain_dll.is_file() && is_optiscaler_dll(&chain_dll) {
            if dst_dll.is_file() && is_m0_proxy_dll(&dst_dll) {
                let _ = remove_or_retire_locked_file(&dst_dll, "bin\\dxgi.dll");
            }
            if !dst_dll.is_file() {
                std::fs::rename(&chain_dll, &dst_dll).map_err(|e| {
                    format!("Failed to restore OptiScaler from dxgi_chain.dll -> dxgi.dll: {e}")
                })?;
                log.push("Auto-repaired OptiScaler: restored bin\\dxgi_chain.dll -> bin\\dxgi.dll".into());
            }
        } else if dst_dll.is_file() && is_m0_proxy_dll(&dst_dll) {
            let _ = remove_or_retire_locked_file(&dst_dll, "conflicting M0 bin\\dxgi.dll")?;
            log.push("Removed conflicting M0 bin\\dxgi.dll (OptiScaler / AMDNR owns DXGI hook)".into());
        }
        let _ = m0_mod_menu::updater::cleanup_stale_old_files(&bin_dir, "dxgi.dll");

        std::fs::create_dir_all(&mods_dir)
            .map_err(|e| format!("Failed to create {}: {e}", mods_dir.display()))?;
        write_file_replacing_locked(&mods_m0_dll, &dxgi_bytes, "mods\\M0ModMenu.dll").map_err(|e| {
            format!(
                "{e} (make sure larp.exe is closed and folder is writable)"
            )
        })?;
        // Keep FULL Booster + AMD Hub + Picture Settings enabled (do NOT force Trainer-Only!),
        // and shift M0's Booster hotkey off [Insert] -> [Home] so OptiScaler/AMDNR keeps [Insert]!
        if !hk.mod_menu_only && hk.open_vk == 0x2D {
            hk.open_vk = if hk.trainer_vk != 0x24 && hk.waypoint_vk != 0x24 {
                0x24 // VK_HOME
            } else {
                0x21 // VK_PRIOR (PgUp)
            };
            log.push(format!(
                "Auto-shifted M0 Booster key to [{}] so OptiScaler / AMDNR keeps [Insert] free!",
                vk_display_name(hk.open_vk)
            ));
        }
        log.push(format!(
            "Installed OptiScaler-safe M0 Mod Menu ({:.2} MB) -> {}",
            dxgi_bytes.len() as f64 / (1024.0 * 1024.0),
            mods_m0_dll.display()
        ));
    } else {
        // Standard proxy install: clean any old Standalone mods\M0ModMenu.dll so M0 never double-loads!
        if mods_m0_dll.is_file() && is_m0_proxy_dll(&mods_m0_dll) {
            let _ = remove_or_retire_locked_file(&mods_m0_dll, "mods\\M0ModMenu.dll");
            log.push("Cleaned previous standalone mods\\M0ModMenu.dll (switching to bin\\dxgi.dll)".into());
            if !hk.mod_menu_only && hk.open_vk == 0x24 && hk.trainer_vk != 0x2D && hk.waypoint_vk != 0x2D {
                hk.open_vk = 0x2D; // VK_INSERT
                log.push("Restored M0 Booster key to [Insert] (standard dxgi.dll mode).".into());
            }
        }
        // Preserve any third-party dxgi.dll (ReShade / SpecialK / etc.) as dxgi_chain.dll
        if dst_dll.is_file() && !is_m0_proxy_dll(&dst_dll) && !chain_dll.is_file() {
            std::fs::rename(&dst_dll, &chain_dll).map_err(|e| {
                format!("Failed to preserve existing third-party dxgi.dll as dxgi_chain.dll: {e}")
            })?;
            log.push("Preserved existing third-party dxgi.dll -> bin\\dxgi_chain.dll".into());
        }

        write_file_replacing_locked(&dst_dll, &dxgi_bytes, "bin\\dxgi.dll").map_err(|e| {
            format!(
                "{e} (make sure larp.exe is closed and folder is writable)"
            )
        })?;
        let _ = m0_mod_menu::updater::cleanup_stale_old_files(&bin_dir, "dxgi.dll");
        log.push(format!(
            "Installed dxgi.dll ({:.2} MB) -> {}",
            dxgi_bytes.len() as f64 / (1024.0 * 1024.0),
            dst_dll.display()
        ));
    }

    std::fs::create_dir_all(&trainer_dir)
        .map_err(|e| format!("Failed to create {}: {e}", trainer_dir.display()))?;
    std::fs::write(trainer_dir.join("rvas.json"), &rvas_bytes)
        .map_err(|e| format!("Failed to write rvas.json: {e}"))?;
    std::fs::write(trainer_dir.join("names.json"), &names_bytes)
        .map_err(|e| format!("Failed to write names.json: {e}"))?;
    log.push(format!(
        "Installed trainer database (rvas.json + names.json) -> {}",
        trainer_dir.display()
    ));

    // Migrate standalone protagonist-swap.ini and disable duplicate standalone DLL (already merged into M0!)
    let old_ps_ini = mods_dir.join("protagonist-swap.ini");
    let new_ps_ini = trainer_dir.join("protagonist-swap.ini");
    if old_ps_ini.is_file() && !new_ps_ini.is_file() {
        let _ = std::fs::copy(&old_ps_ini, &new_ps_ini);
        log.push("Migrated mods\\protagonist-swap.ini -> M0ModMenu\\trainer\\protagonist-swap.ini".into());
    }
    let old_ps_dll = mods_dir.join("protagonist-swap.dll");
    let disabled_ps_dll = mods_dir.join("protagonist-swap.dll.disabled-by-m0");
    if old_ps_dll.is_file() {
        let _ = std::fs::rename(&old_ps_dll, &disabled_ps_dll);
        log.push("Disabled standalone mods\\protagonist-swap.dll (merged natively into M0)".into());
    }

    if !hk.mod_menu_only {
        // Auto-discover & migrate optional DLSS 5 neural runtime (larpBoost\neural, Downloads\NeuralScreen*, etc.)
        let dst_neural = m0_dir.join("neural");
        if !neural_engine::is_valid_runtime_dir(&dst_neural) {
            if let Some(found_src) = neural_engine::resolve_runtime_dir_from(&m0_dir, &larp_dir)
                && found_src != dst_neural
                && let Ok(copied) = copy_dlss5_files(&found_src, &dst_neural)
                && copied > 0
            {
                log.push(format!(
                    "Auto-imported {copied} DLSS 5 Neural runtime file(s) from {} -> M0ModMenu\\neural\\",
                    found_src.display()
                ));
            } else {
                log.push("Tip: Click 'DOWNLOAD DLSS 5' above to stream official perseval-BLR/NeuralScreen v2.7.1 (~219 MB, SHA-256 verified) directly from upstream GitHub!".into());
            }
        } else {
            log.push("DLSS 5 Neural runtime already ready in M0ModMenu\\neural\\".into());
        }

        let legacy_presets = larp_dir.join("larpBoost").join("presets");
        if legacy_presets.is_dir() {
            let dst_presets = m0_dir.join("presets");
            if std::fs::create_dir_all(&dst_presets).is_ok()
                && let Ok(entries) = std::fs::read_dir(&legacy_presets)
            {
                let mut copied = 0usize;
                for entry in entries.flatten() {
                    let src = entry.path();
                    if src.is_file()
                        && let Some(name) = src.file_name()
                    {
                        let dst = dst_presets.join(name);
                        if !dst.is_file() && std::fs::copy(&src, &dst).is_ok() {
                            copied += 1;
                        }
                    }
                }
                if copied > 0 {
                    log.push(format!(
                        "Migrated {copied} saved custom preset slot(s) -> M0ModMenu\\presets\\"
                    ));
                }
            }
        }

        // Auto-repair options.ini if this Larp build uses strict bin\options.ps1 (cleans card_budget etc.)
        if let Ok(cleaned) = m0_mod_menu::injector::repair_options_ini_at(&larp_dir.join("options.ini"))
            && cleaned > 0
        {
            log.push(format!(
                "Auto-repaired options.ini: cleaned {cleaned} unsupported key(s) for this Larp version"
            ));
        }
    } else {
        log.push(
            "F4 Mod Menu Only mode active — skipped options.ini, Boost tweaks, HUD, Governor & DLSS 5."
                .into(),
        );
    }

    // Write configured hotkeys + mode into M0Config.ini (preserving any existing user config!)
    let (saved_hk, hk_msg) = save_hotkeys_to_larp(&larp_dir, hw, hk)?;
    log.push(hk_msg);

    log.push("READY! Click 'LAUNCH SERIES X' / 'LAUNCH SERIES S' below, or launch via your normal series-x.cmd / series-s.cmd anytime.".into());
    if saved_hk.mod_menu_only {
        log.push(format!(
            "Hotkeys (F4-Only): [{}] GTA VI Mod Menu  |  [{}] Waypoint  ([{}] left free for OptiScaler/ReShade)",
            vk_display_name(saved_hk.trainer_vk),
            vk_display_name(saved_hk.waypoint_vk),
            vk_display_name(saved_hk.open_vk),
        ));
    } else {
        log.push(format!(
            "Hotkeys: [{}] M0 Menu  |  [{}] GTA VI Trainer  |  [Tab] Switch  |  [{}] Waypoint",
            vk_display_name(saved_hk.open_vk),
            vk_display_name(saved_hk.trainer_vk),
            vk_display_name(saved_hk.waypoint_vk),
        ));
    }
    Ok(log)
}

fn uninstall_m0_common(
    root_dir: &Path,
    exe_dir: &Path,
    is_vodka: bool,
    purge_config: bool,
) -> Result<Vec<String>, String> {
    let mut log = Vec::new();
    let mods_dir = root_dir.join("mods");
    let m0_dir = root_dir.join("M0ModMenu");

    let dst_dll = exe_dir.join("dxgi.dll");
    let chain_dll = exe_dir.join("dxgi_chain.dll");
    let proxy_label = if is_vodka {
        "VODKA dxgi.dll"
    } else {
        "bin\\dxgi.dll"
    };

    if dst_dll.is_file() {
        if is_m0_proxy_dll(&dst_dll) {
            match remove_or_retire_locked_file(&dst_dll, "dxgi.dll")? {
                RemoveFileOutcome::Removed => {
                    log.push(format!("Removed M0 Mod Menu proxy ({proxy_label})"));
                }
                RemoveFileOutcome::Retired(old) => {
                    log.push(format!(
                        "Removed active M0 Mod Menu proxy ({proxy_label} — moved locked handle to {} for cleanup)",
                        old.file_name().unwrap_or_default().to_string_lossy()
                    ));
                }
            }
        } else {
            log.push(format!(
                "Skipped {proxy_label} (belongs to another overlay, not M0)"
            ));
        }
    } else {
        log.push(format!("{proxy_label} was already absent"));
    }

    if is_vodka && root_dir != exe_dir {
        let root_dll = root_dir.join("dxgi.dll");
        if root_dll.is_file() && is_m0_proxy_dll(&root_dll) {
            let _ = remove_or_retire_locked_file(&root_dll, "root dxgi.dll")?;
            log.push("Removed duplicate M0 proxy (root dxgi.dll)".into());
        }
    }

    let _ = m0_mod_menu::updater::cleanup_stale_old_files(exe_dir, "dxgi.dll");
    if mods_dir.is_dir() {
        let _ = m0_mod_menu::updater::cleanup_stale_old_files(&mods_dir, "M0ModMenu.dll");
    }

    let mods_m0_dll = mods_dir.join("M0ModMenu.dll");
    if mods_m0_dll.is_file() && is_m0_proxy_dll(&mods_m0_dll) {
        let _ = remove_or_retire_locked_file(&mods_m0_dll, "mods\\M0ModMenu.dll")?;
        log.push("Removed OptiScaler-safe M0 Mod Menu (mods\\M0ModMenu.dll)".into());
    }

    if chain_dll.is_file() && !dst_dll.is_file() {
        clear_readonly_attr(&chain_dll);
        std::fs::rename(&chain_dll, &dst_dll)
            .map_err(|e| format!("Failed to restore dxgi_chain.dll: {e}"))?;
        log.push("Restored previous third-party overlay: dxgi_chain.dll -> dxgi.dll".into());
    }

    let disabled_ps_dll = mods_dir.join("protagonist-swap.dll.disabled-by-m0");
    let old_ps_dll = mods_dir.join("protagonist-swap.dll");
    if disabled_ps_dll.is_file() && !old_ps_dll.is_file() {
        clear_readonly_attr(&disabled_ps_dll);
        let _ = std::fs::rename(&disabled_ps_dll, &old_ps_dll);
        log.push("Restored standalone mods\\protagonist-swap.dll".into());
    }

    let root_name = if is_vodka { "VODKA" } else { "Larp" };
    if purge_config && m0_dir.is_dir() {
        remove_dir_all_safe(&m0_dir, "M0ModMenu folder")?;
        log.push("Deleted saved M0ModMenu settings & cache folder".into());
    } else if m0_dir.is_dir() {
        log.push(format!(
            "Kept your saved settings in {root_name}\\M0ModMenu (safe for reinstall)"
        ));
    }

    log.push(if is_vodka {
        "VODKA uninstall complete.".into()
    } else {
        "Uninstall complete.".into()
    });
    Ok(log)
}

/// Cleanly uninstalls M0 Mod Menu and restores any chained overlay or standalone mod DLL.
pub fn uninstall_m0(raw_path: &Path, purge_config: bool) -> Result<Vec<String>, String> {
    let larp_dir = normalize_larp_dir(raw_path).ok_or_else(|| {
        format!(
            "Could not find bin\\larp.exe inside:\r\n{}",
            raw_path.display()
        )
    })?;

    if is_larp_running() {
        return Err(
            "Larp / game_scarlett_master.exe is currently running! Close the game first, then click Uninstall again."
                .into(),
        );
    }

    let bin_dir = larp_dir.join("bin");
    uninstall_m0_common(&larp_dir, &bin_dir, false, purge_config)
}

// ============================================================================
// Native VODKA Booster Engine (skuza-oss/vodka — root vodka.exe, mods\, launcher-config.json)
// ============================================================================

/// Accepts a valid Larp folder (`bin\larp.exe`), LMB folder (`larp-launcher.exe` / `lmb.toml`),
/// VODKA folder (`vodka.exe`), Tequila folder (`tequila.exe`), Bogdy folder (`victory-amd.exe`),
/// Suspect folder, Mandy folder, or Leila folder (`leila.exe`).
pub fn normalize_port_dir_any(raw: &Path) -> Option<PathBuf> {
    normalize_lmb_dir(raw)
        .or_else(|| normalize_tequila_dir(raw))
        .or_else(|| normalize_suspect_dir(raw))
        .or_else(|| normalize_mandy_dir(raw))
        .or_else(|| normalize_leila_dir(raw))
        .or_else(|| normalize_larp_dir(raw))
        .or_else(|| normalize_vodka_dir(raw))
        .or_else(|| normalize_bogdy_dir(raw))
}

/// Normalizes a user-supplied VODKA / VODKA Continued folder path:
/// accepts `<Vodka>\` (`vodka-continued.exe` or `vodka.exe` at root OR `bin\`),
/// `<Vodka>\bin\`, or a parent folder containing `Vodka\`, `VODKA\`, `vodka-win64\`,
/// or `vodka-continued*\`.
pub fn normalize_vodka_dir(raw: &Path) -> Option<PathBuf> {
    let trimmed = raw
        .to_string_lossy()
        .trim()
        .trim_matches('"')
        .trim_end_matches(['\\', '/'])
        .to_owned();
    if trimmed.is_empty() {
        return None;
    }
    let has_vodka_exe = |dir: &Path| -> bool {
        dir.join("vodka-continued.exe").is_file() || dir.join("vodka.exe").is_file()
    };
    let p = PathBuf::from(trimmed);
    if has_vodka_exe(&p) {
        if p.file_name()
            .is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case("bin"))
            && let Some(parent) = p.parent()
        {
            return Some(parent.to_path_buf());
        }
        return Some(p);
    }
    if has_vodka_exe(&p.join("bin")) {
        return Some(p);
    }
    for sub in [
        "Vodka",
        "VODKA",
        "vodka",
        "vodka-win64",
        "Vodka-win64",
        "vodka-continued",
        "vodka-continued-win64",
    ] {
        let child = p.join(sub);
        if has_vodka_exe(&child) || has_vodka_exe(&child.join("bin")) {
            return Some(child);
        }
    }
    None
}

/// Resolves the preferred VODKA CLI runtime executable, preferring VODKA Continued
/// (`vodka-continued.exe`) over legacy `vodka.exe` when both are present.
pub fn vodka_runtime_exe(vodka_dir: &Path) -> Option<PathBuf> {
    [
        vodka_dir.join("vodka-continued.exe"),
        vodka_dir.join("bin").join("vodka-continued.exe"),
        vodka_dir.join("vodka.exe"),
        vodka_dir.join("bin").join("vodka.exe"),
    ]
    .into_iter()
    .find(|p| p.is_file())
}

/// Resolves the preferred VODKA desktop launcher executable, preferring VODKA Continued
/// (`vodka-continued-launcher.exe`) over legacy `vodka-launcher.exe` when both are present.
pub fn vodka_launcher_exe(vodka_dir: &Path) -> Option<PathBuf> {
    [
        vodka_dir.join("vodka-continued-launcher.exe"),
        vodka_dir.join("bin").join("vodka-continued-launcher.exe"),
        vodka_dir.join("vodka-launcher.exe"),
        vodka_dir.join("bin").join("vodka-launcher.exe"),
    ]
    .into_iter()
    .find(|p| p.is_file())
}

/// Returns the folder holding the active VODKA runtime (`vodka-continued.exe` or `vodka.exe`).
pub fn vodka_exe_dir(vodka_dir: &Path) -> PathBuf {
    vodka_runtime_exe(vodka_dir)
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| vodka_dir.to_path_buf())
}

/// Replaces the JSON string literal assigned to `"larpExe"` in `json` while preserving
/// all surrounding formatting and other keys.
fn replace_json_string_field_value(json: &str, key: &str, new_val: &str) -> Option<String> {
    let bytes = json.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'"' {
            i += 1;
            let mut parsed = String::new();
            while i < bytes.len() {
                if bytes[i] == b'\\' && i + 1 < bytes.len() {
                    i += 1;
                    match bytes[i] {
                        b'"' => parsed.push('"'),
                        b'\\' => parsed.push('\\'),
                        b'/' => parsed.push('/'),
                        b'n' => parsed.push('\n'),
                        b'r' => parsed.push('\r'),
                        b't' => parsed.push('\t'),
                        other => parsed.push(other as char),
                    }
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
            if j < bytes.len() && bytes[j] == b':' {
                j += 1;
                while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                    j += 1;
                }
                if parsed == key && j < bytes.len() && bytes[j] == b'"' {
                    let val_start = j;
                    j += 1;
                    while j < bytes.len() {
                        if bytes[j] == b'\\' && j + 1 < bytes.len() {
                            j += 2;
                        } else if bytes[j] == b'"' {
                            let val_end = j + 1;
                            let escaped = new_val
                                .replace('\\', "\\\\")
                                .replace('"', "\\\"");
                            let mut out = String::with_capacity(json.len() + escaped.len());
                            out.push_str(&json[..val_start]);
                            out.push('"');
                            out.push_str(&escaped);
                            out.push('"');
                            out.push_str(&json[val_end..]);
                            return Some(out);
                        } else {
                            let ch = json[j..].chars().next()?;
                            j += ch.len_utf8();
                        }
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

/// When `vodka-continued.exe` is installed inside `vodka_dir`, updates `launcher-config.json`'s
/// `"larpExe"` field if it still points at legacy `vodka.exe` inside the same VODKA folder.
pub fn sync_vodka_continued_launcher_config(vodka_dir: &Path) -> Option<PathBuf> {
    let runtime = vodka_runtime_exe(vodka_dir)?;
    let rt_name = runtime.file_name()?.to_string_lossy();
    if !rt_name.eq_ignore_ascii_case("vodka-continued.exe") {
        return None;
    }
    let cfg_path = find_vodka_launcher_config(vodka_dir)?;
    let txt = std::fs::read_to_string(&cfg_path).ok()?;
    let cur_exe = json_extract_string_field(&txt, "larpExe")?;
    let cur_path = PathBuf::from(cur_exe.trim());
    let cur_is_legacy_vodka = cur_path
        .file_name()
        .is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case("vodka.exe"));
    if !cur_is_legacy_vodka {
        return None;
    }
    let exe_dir = runtime.parent().unwrap_or(vodka_dir);
    let same_folder = cur_path.parent().is_some_and(|cp| {
        let cps = cp.to_string_lossy().trim_end_matches(['\\', '/']).to_owned();
        let vds = vodka_dir.to_string_lossy().trim_end_matches(['\\', '/']).to_owned();
        let eds = exe_dir.to_string_lossy().trim_end_matches(['\\', '/']).to_owned();
        cps.eq_ignore_ascii_case(&vds)
            || cps.eq_ignore_ascii_case(&eds)
            || (!cur_path.is_file() && cps.to_ascii_lowercase().starts_with(&vds.to_ascii_lowercase()))
    });
    if !same_folder {
        return None;
    }
    let new_exe_str = runtime.to_string_lossy();
    let updated = replace_json_string_field_value(&txt, "larpExe", &new_exe_str)?;
    let tmp = cfg_path.with_extension("json.m0_tmp");
    if std::fs::write(&tmp, updated.as_bytes()).is_err() {
        return None;
    }
    if std::fs::rename(&tmp, &cfg_path).is_err() {
        let ok = std::fs::copy(&tmp, &cfg_path).is_ok();
        let _ = std::fs::remove_file(&tmp);
        if !ok {
            return None;
        }
    }
    Some(cfg_path)
}

/// Extracts a JSON string value for `key` (skipping string contents properly so nested text never collides).
fn json_extract_string_field(json: &str, key: &str) -> Option<String> {
    let bytes = json.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'"' {
            let key_start = i + 1;
            i += 1;
            let mut parsed = String::new();
            while i < bytes.len() {
                if bytes[i] == b'\\' && i + 1 < bytes.len() {
                    i += 1;
                    match bytes[i] {
                        b'"' => parsed.push('"'),
                        b'\\' => parsed.push('\\'),
                        b'/' => parsed.push('/'),
                        b'n' => parsed.push('\n'),
                        b'r' => parsed.push('\r'),
                        b't' => parsed.push('\t'),
                        other => parsed.push(other as char),
                    }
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
            let _ = key_start;
            let mut j = i;
            while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            if j < bytes.len() && bytes[j] == b':' {
                j += 1;
                while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                    j += 1;
                }
                if parsed == key && j < bytes.len() && bytes[j] == b'"' {
                    j += 1;
                    let mut val = String::new();
                    while j < bytes.len() {
                        if bytes[j] == b'\\' && j + 1 < bytes.len() {
                            j += 1;
                            match bytes[j] {
                                b'"' => val.push('"'),
                                b'\\' => val.push('\\'),
                                b'/' => val.push('/'),
                                b'n' => val.push('\n'),
                                b'r' => val.push('\r'),
                                b't' => val.push('\t'),
                                other => val.push(other as char),
                            }
                            j += 1;
                        } else if bytes[j] == b'"' {
                            return Some(val);
                        } else {
                            let ch = json[j..].chars().next()?;
                            val.push(ch);
                            j += ch.len_utf8();
                        }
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

/// Extracts an unsigned integer JSON field value for `key` (ignoring strings/null).
fn json_extract_u32_field(json: &str, key: &str) -> Option<u32> {
    let bytes = json.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'"' {
            i += 1;
            let mut parsed = String::new();
            while i < bytes.len() {
                if bytes[i] == b'\\' && i + 1 < bytes.len() {
                    i += 2;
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
                let start = j;
                while j < bytes.len() && bytes[j].is_ascii_digit() {
                    j += 1;
                }
                if j > start {
                    return json[start..j].parse::<u32>().ok();
                }
            }
        } else {
            i += 1;
        }
    }
    None
}

/// Locates VODKA's `launcher-config.json` following `skuza-oss/vodka`'s exact lookup priority:
/// 1. Portable `<Vodka>\launcher-config.json`
/// 2. `F:\UserData\larp-launcher\launcher-config.json`
/// 3. `%APPDATA%\app.skuza.vodka\launcher-config.json`
pub fn find_vodka_launcher_config(vodka_dir: &Path) -> Option<PathBuf> {
    let portable = vodka_dir.join("launcher-config.json");
    if portable.is_file() {
        return Some(portable);
    }
    let exe_portable = vodka_exe_dir(vodka_dir).join("launcher-config.json");
    if exe_portable.is_file() {
        return Some(exe_portable);
    }
    if let Some(parent) = vodka_dir.parent() {
        let sibling = parent.join("app.skuza.vodka").join("launcher-config.json");
        if sibling.is_file() {
            return Some(sibling);
        }
    }
    let f_drive = PathBuf::from(r"F:\UserData\larp-launcher\launcher-config.json");
    if f_drive.is_file() {
        return Some(f_drive);
    }
    if let Some(appdata) = std::env::var_os("APPDATA") {
        let std_cfg = PathBuf::from(appdata)
            .join("app.skuza.vodka")
            .join("launcher-config.json");
        if std_cfg.is_file() {
            return Some(std_cfg);
        }
    }
    None
}

/// Resolves VODKA's active `data` directory (`<dataDir>\7952987A\settings.ini`).
pub fn resolve_vodka_data_dir(vodka_dir: &Path) -> PathBuf {
    if let Some(cfg_path) = find_vodka_launcher_config(vodka_dir)
        && let Ok(txt) = std::fs::read_to_string(&cfg_path)
        && let Some(data_dir) = json_extract_string_field(&txt, "dataDir")
    {
        let t = data_dir.trim();
        if !t.is_empty() {
            let p = PathBuf::from(t);
            return if p.is_absolute() { p } else { vodka_dir.join(p) };
        }
    }
    let local_data = vodka_dir.join("data");
    if local_data.is_dir() {
        return local_data;
    }
    if let Some(parent) = vodka_dir.parent() {
        let sibling_data = parent.join("app.skuza.vodka").join("data");
        if sibling_data.is_dir() {
            return sibling_data;
        }
    }
    if let Some(appdata) = std::env::var_os("APPDATA") {
        let app_data = PathBuf::from(appdata).join("app.skuza.vodka").join("data");
        if app_data.is_dir() {
            return app_data;
        }
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        return PathBuf::from(local).join("larp").join("data");
    }
    local_data
}

/// Automatically discovers an existing VODKA installation (`vodka.exe`):
/// 1. Reads `%APPDATA%\app.skuza.vodka\launcher-config.json` (`larpExe` path) for instant discovery.
/// 2. Scans current EXE folder, Desktop, Downloads, and shallow drive roots.
pub fn auto_detect_vodka_dir() -> Option<PathBuf> {
    // 1. Instant hit from VODKA Launcher's saved launcher-config.json (`larpExe`)
    let mut cfg_cands = Vec::new();
    if let Some(appdata) = std::env::var_os("APPDATA") {
        cfg_cands.push(
            PathBuf::from(appdata)
                .join("app.skuza.vodka")
                .join("launcher-config.json"),
        );
    }
    cfg_cands.push(PathBuf::from(r"F:\UserData\larp-launcher\launcher-config.json"));
    for cfg_p in cfg_cands {
        if let Ok(txt) = std::fs::read_to_string(&cfg_p)
            && let Some(exe_str) = json_extract_string_field(&txt, "larpExe")
        {
            let exe_p = PathBuf::from(exe_str.trim());
            if let Some(parent) = exe_p.parent()
                && let Some(found) = normalize_vodka_dir(parent)
            {
                return Some(found);
            }
        }
    }

    // 2. Nearby folders, Desktop, Downloads
    let mut direct_cands = Vec::new();
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        direct_cands.push(dir.to_path_buf());
        if let Some(p1) = dir.parent() {
            direct_cands.push(p1.to_path_buf());
            if let Some(p2) = p1.parent() {
                direct_cands.push(p2.to_path_buf());
            }
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        direct_cands.push(cwd);
    }
    if let Some(profile) = std::env::var_os("USERPROFILE") {
        let up = PathBuf::from(profile);
        direct_cands.push(up.join("Desktop"));
        direct_cands.push(up.join("Downloads"));
    }
    for c in direct_cands {
        if let Some(found) = normalize_vodka_dir(&c) {
            return Some(found);
        }
        if let Ok(rd) = std::fs::read_dir(&c) {
            for e in rd.flatten().take(48) {
                let ep = e.path();
                if ep.is_dir()
                    && let Some(found) = normalize_vodka_dir(&ep)
                {
                    return Some(found);
                }
            }
        }
    }

    // 3. Fast shallow scan of drive roots (C:\..Z:\)
    for letter in b'C'..=b'Z' {
        let root = PathBuf::from(format!("{}:\\", letter as char));
        if !root.is_dir() {
            continue;
        }
        if let Some(found) = normalize_vodka_dir(&root) {
            return Some(found);
        }
        let Ok(entries) = std::fs::read_dir(&root) else {
            continue;
        };
        for entry in entries.flatten().take(96) {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            if let Some(found) = normalize_vodka_dir(&path) {
                return Some(found);
            }
            let name_low = entry.file_name().to_string_lossy().to_ascii_lowercase();
            if matches!(
                name_low.as_str(),
                "games" | "game" | "gta" | "gta6" | "vodka" | "larp" | "program files"
            ) && let Ok(sub) = std::fs::read_dir(&path)
            {
                for se in sub.flatten().take(64) {
                    let sp = se.path();
                    if sp.is_dir()
                        && let Some(found) = normalize_vodka_dir(&sp)
                    {
                        return Some(found);
                    }
                }
            }
        }
    }
    None
}

/// Returns true if `vodka-continued.exe`, `vodka-native.exe`, `vodka.exe`, or `game_scarlett_master.exe` is currently running.
pub fn is_vodka_running() -> bool {
    find_running_process(&[
        "vodka-continued.exe",
        "vodka-native.exe",
        "vodka.exe",
        "game_scarlett_master.exe",
    ])
    .is_some()
}

/// Checks if M0 Mod Menu is already installed in `vodka_dir` (either as `<exe_dir>\dxgi.dll`
/// proxy or as OptiScaler-safe `<Vodka>\mods\M0ModMenu.dll`).
pub fn is_m0_installed_vodka(vodka_dir: &Path) -> bool {
    let dll = vodka_exe_dir(vodka_dir).join("dxgi.dll");
    let mods_dll = vodka_dir.join("mods").join("M0ModMenu.dll");
    (dll.is_file() && is_m0_proxy_dll(&dll)) || (mods_dll.is_file() && is_m0_proxy_dll(&mods_dll))
}

/// Detects whether OptiScaler / AMDNR is installed inside `vodka_dir`.
pub fn detect_optiscaler_in_vodka(vodka_dir: &Path) -> Option<String> {
    let exe_dir = vodka_exe_dir(vodka_dir);
    let raw = detect_optiscaler_in_bin(&exe_dir)?;
    if exe_dir == vodka_dir {
        Some(raw.replace("bin\\", ""))
    } else {
        Some(raw)
    }
}

/// Saves hotkeys, language & auto-update toggle into `<Vodka>\M0ModMenu\M0Config.ini`.
pub fn save_hotkeys_to_vodka(
    raw_path: &Path,
    hw: &HardwareProfile,
    hk: HotkeySettings,
) -> Result<(HotkeySettings, String), String> {
    let vodka_dir = normalize_vodka_dir(raw_path).ok_or_else(|| {
        format!(
            "Could not find vodka.exe inside:\r\n{}",
            raw_path.display()
        )
    })?;
    let m0_dir = vodka_dir.join("M0ModMenu");
    let mut cfg = BoostConfig::load(&m0_dir, hw);
    cfg.open_vk = hk.open_vk;
    cfg.trainer_vk = hk.trainer_vk;
    cfg.waypoint_vk = hk.waypoint_vk;
    cfg.open_pad = hk.open_pad;
    cfg.trainer_pad = hk.trainer_pad;
    cfg.waypoint_pad = hk.waypoint_pad;
    cfg.auto_check_updates = hk.auto_check_updates;
    cfg.auto_install_updates = hk.auto_install_updates;
    cfg.mod_menu_only = hk.mod_menu_only;
    cfg.language = hk.language;
    cfg.sanitize_guardrails();
    let saved_path = cfg.save(&m0_dir).map_err(|e| {
        format!(
            "Failed to save {}: {e}",
            m0_dir.join("M0Config.ini").display()
        )
    })?;
    let sanitized = HotkeySettings {
        open_vk: cfg.open_vk,
        trainer_vk: cfg.trainer_vk,
        waypoint_vk: cfg.waypoint_vk,
        open_pad: cfg.open_pad,
        trainer_pad: cfg.trainer_pad,
        waypoint_pad: cfg.waypoint_pad,
        auto_check_updates: cfg.auto_check_updates,
        auto_install_updates: cfg.auto_install_updates,
        mod_menu_only: cfg.mod_menu_only,
        language: cfg.language,
    };
    let mode_tag = if sanitized.mod_menu_only {
        "F4-Only"
    } else {
        "Full"
    };
    let summary = format!(
        "Saved VODKA settings -> {}  (Mode={} | Lang={} | Menu=[{}] | Trainer=[{}] | Waypoint=[{}] | Auto-Check={} | Auto-Install={})",
        saved_path.display(),
        mode_tag,
        sanitized.language.ini_val(),
        vk_display_name(sanitized.open_vk),
        vk_display_name(sanitized.trainer_vk),
        vk_display_name(sanitized.waypoint_vk),
        if sanitized.auto_check_updates { "ON" } else { "OFF" },
        if sanitized.auto_install_updates { "ON" } else { "OFF" }
    );
    Ok((sanitized, summary))
}

/// Installs or updates M0 Mod Menu cleanly into a VODKA folder (`vodka.exe` at root or `bin\`).
/// Never writes `options.ini` (VODKA uses `launcher-config.json` + `<dataDir>\7952987A\settings.ini`).
pub fn install_m0_vodka(
    raw_path: &Path,
    hw: &HardwareProfile,
    hk: HotkeySettings,
) -> Result<Vec<String>, String> {
    let vodka_dir = normalize_vodka_dir(raw_path).ok_or_else(|| {
        format!(
            "Could not find vodka.exe inside:\r\n{}\r\n\r\nPlease select your extracted VODKA folder (containing vodka.exe).",
            raw_path.display()
        )
    })?;

    if is_vodka_running() {
        return Err(
            "vodka.exe is currently running! Please close the game first, then click Install again."
                .into(),
        );
    }

    let mut log = Vec::new();
    let exe_dir = vodka_exe_dir(&vodka_dir);
    let m0_dir = vodka_dir.join("M0ModMenu");
    let trainer_dir = m0_dir.join("trainer");
    let mods_dir = vodka_dir.join("mods");

    let dxgi_bytes = verify_payload(PAYLOAD_DXGI, meta::DXGI_RAW_LEN, "dxgi.dll")?;
    let rvas_bytes = verify_payload(PAYLOAD_RVAS, meta::RVAS_RAW_LEN, "rvas.json")?;
    let names_bytes = verify_payload(PAYLOAD_NAMES, meta::NAMES_RAW_LEN, "names.json")?;

    let dst_dll = exe_dir.join("dxgi.dll");
    let chain_dll = exe_dir.join("dxgi_chain.dll");
    let mods_m0_dll = mods_dir.join("M0ModMenu.dll");
    let optiscaler_hit = detect_optiscaler_in_vodka(&vodka_dir);
    let mut hk = hk;

    if let Some(ref opti_where) = optiscaler_hit {
        log.push(format!(
            "OptiScaler / AMDNR detected ({opti_where}) — using crash-free VODKA mods\\M0ModMenu.dll coexistence!"
        ));
        if chain_dll.is_file() && is_optiscaler_dll(&chain_dll) {
            if dst_dll.is_file() && is_m0_proxy_dll(&dst_dll) {
                let _ = remove_or_retire_locked_file(&dst_dll, "dxgi.dll");
            }
            if !dst_dll.is_file() {
                std::fs::rename(&chain_dll, &dst_dll).map_err(|e| {
                    format!("Failed to restore OptiScaler from dxgi_chain.dll -> dxgi.dll: {e}")
                })?;
                log.push("Auto-repaired OptiScaler: restored dxgi_chain.dll -> dxgi.dll".into());
            }
        } else if dst_dll.is_file() && is_m0_proxy_dll(&dst_dll) {
            let _ = remove_or_retire_locked_file(&dst_dll, "conflicting M0 dxgi.dll")?;
            log.push("Removed conflicting M0 dxgi.dll (OptiScaler / AMDNR owns DXGI hook)".into());
        }
        let _ = m0_mod_menu::updater::cleanup_stale_old_files(&exe_dir, "dxgi.dll");

        std::fs::create_dir_all(&mods_dir)
            .map_err(|e| format!("Failed to create {}: {e}", mods_dir.display()))?;
        write_file_replacing_locked(&mods_m0_dll, &dxgi_bytes, "mods\\M0ModMenu.dll").map_err(|e| {
            format!(
                "{e} (make sure vodka.exe is closed and folder is writable)"
            )
        })?;
        if !hk.mod_menu_only && hk.open_vk == 0x2D {
            hk.open_vk = if hk.trainer_vk != 0x24 && hk.waypoint_vk != 0x24 {
                0x24 // VK_HOME
            } else {
                0x21 // VK_PRIOR
            };
            log.push(format!(
                "Auto-shifted M0 Booster key to [{}] so OptiScaler / AMDNR keeps [Insert] free!",
                vk_display_name(hk.open_vk)
            ));
        }
        log.push(format!(
            "Installed OptiScaler-safe M0 Mod Menu ({:.2} MB) -> {}",
            dxgi_bytes.len() as f64 / (1024.0 * 1024.0),
            mods_m0_dll.display()
        ));
    } else {
        if mods_m0_dll.is_file() && is_m0_proxy_dll(&mods_m0_dll) {
            let _ = remove_or_retire_locked_file(&mods_m0_dll, "mods\\M0ModMenu.dll");
            log.push("Cleaned previous mods\\M0ModMenu.dll (switching to VODKA dxgi.dll proxy)".into());
            if !hk.mod_menu_only && hk.open_vk == 0x24 && hk.trainer_vk != 0x2D && hk.waypoint_vk != 0x2D {
                hk.open_vk = 0x2D; // VK_INSERT
                log.push("Restored M0 Booster key to [Insert] (standard dxgi.dll mode).".into());
            }
        }
        if dst_dll.is_file() && !is_m0_proxy_dll(&dst_dll) && !chain_dll.is_file() {
            std::fs::rename(&dst_dll, &chain_dll).map_err(|e| {
                format!("Failed to preserve existing third-party dxgi.dll as dxgi_chain.dll: {e}")
            })?;
            log.push("Preserved existing third-party dxgi.dll -> dxgi_chain.dll".into());
        }

        write_file_replacing_locked(&dst_dll, &dxgi_bytes, "dxgi.dll").map_err(|e| {
            format!(
                "{e} (make sure vodka.exe is closed and folder is writable)"
            )
        })?;
        let _ = m0_mod_menu::updater::cleanup_stale_old_files(&exe_dir, "dxgi.dll");
        log.push(format!(
            "Installed VODKA dxgi.dll ({:.2} MB) -> {}",
            dxgi_bytes.len() as f64 / (1024.0 * 1024.0),
            dst_dll.display()
        ));
    }

    std::fs::create_dir_all(&trainer_dir)
        .map_err(|e| format!("Failed to create {}: {e}", trainer_dir.display()))?;
    std::fs::write(trainer_dir.join("rvas.json"), &rvas_bytes)
        .map_err(|e| format!("Failed to write rvas.json: {e}"))?;
    std::fs::write(trainer_dir.join("names.json"), &names_bytes)
        .map_err(|e| format!("Failed to write names.json: {e}"))?;
    log.push(format!(
        "Installed trainer database (rvas.json + names.json) -> {}",
        trainer_dir.display()
    ));

    let old_ps_ini = mods_dir.join("protagonist-swap.ini");
    let new_ps_ini = trainer_dir.join("protagonist-swap.ini");
    if old_ps_ini.is_file() && !new_ps_ini.is_file() {
        let _ = std::fs::copy(&old_ps_ini, &new_ps_ini);
        log.push("Migrated mods\\protagonist-swap.ini -> M0ModMenu\\trainer\\protagonist-swap.ini".into());
    }
    let old_ps_dll = mods_dir.join("protagonist-swap.dll");
    let disabled_ps_dll = mods_dir.join("protagonist-swap.dll.disabled-by-m0");
    if old_ps_dll.is_file() {
        let _ = std::fs::rename(&old_ps_dll, &disabled_ps_dll);
        log.push("Disabled standalone mods\\protagonist-swap.dll (merged natively into M0)".into());
    }

    if !hk.mod_menu_only {
        let dst_neural = m0_dir.join("neural");
        if !neural_engine::is_valid_runtime_dir(&dst_neural) {
            if let Some(found_src) = neural_engine::resolve_runtime_dir_from(&m0_dir, &vodka_dir)
                && found_src != dst_neural
                && let Ok(copied) = copy_dlss5_files(&found_src, &dst_neural)
                && copied > 0
            {
                log.push(format!(
                    "Auto-imported {copied} DLSS 5 Neural runtime file(s) -> M0ModMenu\\neural\\"
                ));
            } else {
                log.push("Tip: Click 'DOWNLOAD DLSS 5' above to install official perseval-BLR/NeuralScreen v2.7.1 (SHA-256 verified)!".into());
            }
        } else {
            log.push("DLSS 5 Neural runtime already ready in M0ModMenu\\neural\\".into());
        }
    } else {
        log.push("F4 Mod Menu Only mode active — skipped Boost tweaks, HUD, Governor & DLSS 5.".into());
    }

    if !hk.mod_menu_only {
        let install_cfg = BoostConfig::load(&m0_dir, hw);
        let data_dir = resolve_vodka_data_dir(&vodka_dir);
    // Clear stale NR session lock after a prior crash when no vodka.exe instance is running.
    let nr_lock = data_dir.join("7952987A").join("nr-session.lock");
    if nr_lock.is_file() && !is_vodka_running() {
        let _ = std::fs::remove_file(&nr_lock);
    }
        let f10_ini = data_dir.join("7952987A").join("settings.ini");
        if install_cfg.f10_picture_target != m0_mod_menu::config::F10PictureTarget::KeepUserCurrent
            || f10_ini.is_file()
        {
            if let Some(parent) = f10_ini.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            match injector::sync_vodka_settings_ini_at(&f10_ini, &install_cfg, hw) {
                Ok(()) => log.push(format!("Synced VODKA settings.ini -> {}", f10_ini.display())),
                Err(e) => log.push(format!("Note: VODKA settings.ini sync skipped ({e})")),
            }
        }
        if let Some(lcfg) = find_vodka_launcher_config(&vodka_dir) {
            if let Ok(n) = patch_vodka_launcher_config_at(&lcfg, &install_cfg, hw)
                && n > 0
            {
                log.push(format!("Synced {n} VODKA setting(s) -> {}", lcfg.display()));
            }
        }
    }

    let (saved_hk, hk_msg) = save_hotkeys_to_vodka(&vodka_dir, hw, hk)?;
    log.push(hk_msg);

    log.push("READY! Click 'VODKA Launcher' or 'Direct Play' below — VODKA's launcher-config.json & paths are preserved cleanly.".into());
    if saved_hk.mod_menu_only {
        log.push(format!(
            "Hotkeys (F4-Only): [{}] GTA VI Trainer & Picture Studio  |  [{}] Waypoint",
            vk_display_name(saved_hk.trainer_vk),
            vk_display_name(saved_hk.waypoint_vk),
        ));
    } else {
        log.push(format!(
            "Hotkeys: [{}] M0 Booster & Picture Studio  |  [{}] GTA VI Trainer  |  [Tab] Switch  |  [{}] Waypoint",
            vk_display_name(saved_hk.open_vk),
            vk_display_name(saved_hk.trainer_vk),
            vk_display_name(saved_hk.waypoint_vk),
        ));
    }
    Ok(log)
}

/// Safely patches existing tuning keys inside VODKA's `launcher-config.json` while leaving
/// `paths`, `theme`, `language`, and all user overrides 100% untouched.
pub fn patch_vodka_launcher_config_at(
    cfg_path: &Path,
    cfg: &BoostConfig,
    hw: &HardwareProfile,
) -> Result<usize, String> {
    injector::patch_vodka_launcher_config_at(cfg_path, cfg, hw)
}

/// Applies the chosen preset to VODKA: updates `<Vodka>\M0ModMenu\M0Config.ini`, syncs VODKA's
/// `<dataDir>\7952987A\settings.ini` (including VODKA-native anti-blur screen-effect strips),
/// and safely patches `launcher-config.json` tuning knobs when present (never creates `options.ini`).
pub fn apply_preset_to_vodka(
    raw_path: &Path,
    hw: &HardwareProfile,
    hk: HotkeySettings,
    preset: PresetChoice,
) -> Result<Vec<String>, String> {
    let vodka_dir = normalize_vodka_dir(raw_path).ok_or_else(|| {
        format!(
            "Could not find vodka.exe inside:\r\n{}",
            raw_path.display()
        )
    })?;
    let m0_dir = vodka_dir.join("M0ModMenu");
    let mut cfg = BoostConfig::load(&m0_dir, hw);
    if let Some(sp) = preset.to_smart_preset() {
        cfg.apply_preset(sp, hw);
    }
    cfg.open_vk = hk.open_vk;
    cfg.trainer_vk = hk.trainer_vk;
    cfg.waypoint_vk = hk.waypoint_vk;
    cfg.auto_check_updates = hk.auto_check_updates;
    cfg.auto_install_updates = hk.auto_install_updates;
    cfg.language = hk.language;
    cfg.sanitize_guardrails();
    let saved_path = cfg.save(&m0_dir).map_err(|e| {
        format!(
            "Failed to save {}: {e}",
            m0_dir.join("M0Config.ini").display()
        )
    })?;

    let mut log = vec![format!(
        "Applied VODKA preset: {} -> {}",
        preset.name(),
        saved_path.display()
    )];

    // Sync VODKA's <dataDir>\7952987A\settings.ini (never touches options.ini!)
    let data_dir = resolve_vodka_data_dir(&vodka_dir);
    // Clear stale NR session lock after a prior crash when no vodka.exe instance is running.
    let nr_lock = data_dir.join("7952987A").join("nr-session.lock");
    if nr_lock.is_file() && !is_vodka_running() {
        let _ = std::fs::remove_file(&nr_lock);
    }
    let f10_ini = data_dir.join("7952987A").join("settings.ini");
    if !cfg.is_stock_clean() {
        if cfg.f10_picture_target != m0_mod_menu::config::F10PictureTarget::KeepUserCurrent
            || (preset != PresetChoice::KeepCurrent && f10_ini.is_file())
        {
            if let Some(parent) = f10_ini.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            if let Err(e) = injector::sync_vodka_settings_ini_at(&f10_ini, &cfg, hw) {
                log.push(format!("Note: VODKA settings.ini sync skipped ({e})"));
            } else {
                log.push(format!(
                    "Synced VODKA picture profile ({}) + Anti-Blur strips -> {}",
                    cfg.f10_picture_target.name(),
                    f10_ini.display()
                ));
            }
        }

        // Safely sync existing tuning keys inside VODKA's launcher-config.json if present
        if let Some(lcfg) = find_vodka_launcher_config(&vodka_dir) {
            match patch_vodka_launcher_config_at(&lcfg, &cfg, hw) {
                Ok(n) if n > 0 => log.push(format!(
                    "Updated {n} tuning knob(s) in {} (paths & theme untouched)",
                    lcfg.display()
                )),
                Ok(_) => log.push(format!(
                    "VODKA {} already aligned with preset",
                    lcfg.display()
                )),
                Err(e) => log.push(format!("Note: launcher-config.json sync skipped ({e})")),
            }
        }

        let opti_ini = vodka_exe_dir(&vodka_dir).join("OptiScaler.ini");
        if opti_ini.is_file() {
            match injector::optimize_optiscaler_v10_ini_at(&opti_ini, &cfg, hw) {
                Ok(msg) => log.push(msg),
                Err(e) => log.push(format!("Note: OptiScaler.ini tune skipped ({e})")),
            }
        }
    } else {
        log.push("Stock Clean (0 M0 Gfx): left VODKA settings.ini, launcher-config.json & OptiScaler.ini untouched.".into());
    }
    if cfg.ultra_rt_visuals {
        log.extend(ensure_or_warn_dlssnr_for_ultra_visuals(&vodka_dir, hw, false, true));
    }
    if cfg.ps5_pro_quality && hw.is_under_12gb_vram() {
        log.push(
            "Advisory: PS5 Pro Quality recommends 12 GB+ VRAM; lower textures or switch to Smart Balanced if VRAM spills."
                .into(),
        );
    }
    if hw.needs_amd_rt_local_shadows_low() && !cfg.f10_picture_target.is_series_s() {
        log.push("Applied RX 7000/9000 workaround: rt_local_shadows=low for clean RT shadows.".into());
    }

    log.push("READY! Click 'VODKA Launcher' or 'Direct Play' below to run VODKA with M0 Booster!".into());
    Ok(log)
}

/// Cleanly uninstalls M0 Mod Menu from a VODKA folder and restores any chained overlay or swap DLL.
pub fn uninstall_m0_vodka(raw_path: &Path, purge_config: bool) -> Result<Vec<String>, String> {
    let vodka_dir = normalize_vodka_dir(raw_path).ok_or_else(|| {
        format!(
            "Could not find vodka.exe inside:\r\n{}",
            raw_path.display()
        )
    })?;

    if is_vodka_running() {
        return Err(
            "VODKA / game_scarlett_master.exe is currently running! Close the game first, then click Uninstall again."
                .into(),
        );
    }

    let exe_dir = vodka_exe_dir(&vodka_dir);
    uninstall_m0_common(&vodka_dir, &exe_dir, true, purge_config)
}

/// Builds VODKA Direct Play runtime env overrides (`LARP_RESOLUTION`, `LARP_DLSS_PATH`,
/// `LARP_STREAMLINE_DIR`, `LARP_FSR_PATH`, `LARP_XESS_PATH`, and Ryzen 6C/12T contention guards).
fn vodka_json_dlss_int8_enabled(cfg_txt: &str) -> bool {
    if json_extract_bool_field(cfg_txt, "dlssInt8") == Some(true) {
        return true;
    }
    json_extract_string_field(cfg_txt, "dlssInt8").is_some_and(|raw| {
        let t = raw.trim();
        !t.is_empty()
            && !t.eq_ignore_ascii_case("off")
            && !t.eq_ignore_ascii_case("false")
            && t != "0"
    })
}

pub fn vodka_direct_launch_env(
    vodka_dir: &Path,
    exe_dir: &Path,
    cfg_txt: &str,
    hw: &HardwareProfile,
) -> Vec<(&'static str, String)> {
    let mut envs = Vec::new();
    envs.push(("NO_COLOR", "1".into()));
    let m0_cfg = BoostConfig::load(&vodka_dir.join("M0ModMenu"), hw);
    let rt_val = json_extract_string_field(cfg_txt, "rt")
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty());
    if !m0_cfg.is_stock_clean() {
        envs.push(("LARP_RT", rt_val.unwrap_or_else(|| "hardware".to_owned())));
        let ultrawide_on = json_extract_bool_field(cfg_txt, "ultrawide").unwrap_or(false);
        if ultrawide_on {
            envs.push(("LARP_ULTRAWIDE", "1".into()));
        }
        let res = json_extract_string_field(cfg_txt, "resolution")
            .and_then(|raw| {
                let trimmed = raw.trim();
                let (w_s, h_s) = trimmed.split_once('x').or_else(|| trimmed.split_once('X'))?;
                let w = w_s.trim().parse::<u32>().ok()?;
                let h = h_s.trim().parse::<u32>().ok()?;
                (w >= 1280 && h >= 720).then(|| format!("{w}x{h}"))
            })
            .or_else(|| {
                (!ultrawide_on && hw.display_w >= 1280 && hw.display_h >= 720)
                    .then(|| format!("{}x{}", hw.display_w, hw.display_h))
            });
        if let Some(r) = res {
            envs.push(("LARP_RESOLUTION", r));
        }
    }
    if let Some(dlss_dir) = [exe_dir.join("dlss"), vodka_dir.join("dlss"), exe_dir.to_path_buf()]
        .into_iter()
        .find(|d| d.join("nvngx_dlss.dll").is_file())
    {
        envs.push(("LARP_DLSS_PATH", dlss_dir.to_string_lossy().into_owned()));
    }
    if let Some(sl_dir) = [exe_dir.join("streamline"), vodka_dir.join("streamline")]
        .into_iter()
        .find(|d| d.join("sl.interposer.dll").is_file())
    {
        envs.push(("LARP_STREAMLINE_DIR", sl_dir.to_string_lossy().into_owned()));
    }
    if let Some(fsr_dir) = [exe_dir.join("fsr"), vodka_dir.join("fsr")]
        .into_iter()
        .find(|d| d.join("amd_fidelityfx_upscaler_dx12.dll").is_file() || d.is_dir())
    {
        envs.push(("LARP_FSR_PATH", fsr_dir.to_string_lossy().into_owned()));
    }
    if let Some(xess_dir) = [exe_dir.join("xess"), vodka_dir.join("xess")]
        .into_iter()
        .find(|d| d.join("libxess.dll").is_file() || d.is_dir())
    {
        envs.push(("LARP_XESS_PATH", xess_dir.to_string_lossy().into_owned()));
    }
    if let Some((sp_mods, non_mp_count)) = stage_singleplayer_mods_dir(vodka_dir) {
        envs.push(("LARP_MODS_DIR", sp_mods.to_string_lossy().into_owned()));
        envs.push(("LARP_MODS_DIR_ONLY", "1".into()));
        if non_mp_count == 0 {
            envs.push(("LARP_NO_MODS", "1".into()));
        }
    } else if vodka_dir.join("mods").is_dir() {
        envs.push((
            "LARP_MODS_DIR",
            vodka_dir.join("mods").to_string_lossy().into_owned(),
        ));
    }
    if !m0_cfg.is_stock_clean() {
        if let Some(rain_fix) = json_extract_bool_field(cfg_txt, "rainFix") {
            envs.push(("LARP_RAIN_FIX", if rain_fix { "1" } else { "0" }.into()));
        }
        if json_extract_bool_field(cfg_txt, "noLetterbox") == Some(true) {
            envs.push(("LARP_NO_LETTERBOX", "1".into()));
        }
    }
    if vodka_dir.join("bindings.ini").is_file() {
        envs.push((
            "LARP_MNK_BINDINGS",
            vodka_dir.join("bindings.ini").to_string_lossy().into_owned(),
        ));
    }
    if m0_cfg.is_stock_clean() {
        // Strict 0-M0-Graphics-Intervention: keep ONLY host asset paths & bindings vars
        // (zero M0 display, RT, resolution, Reflex, DLSS, MFG, or scheduler env overrides!).
        return envs;
    }
    if !m0_cfg.mod_menu_only && m0_cfg.inject_enabled {
        envs.push((
            "LARP_DISPLAY_MODE",
            m0_cfg.display_mode.env_val().to_owned(),
        ));
        envs.push((
            "LARP_NO_TEARING",
            if m0_cfg.no_tearing { "1" } else { "0" }.into(),
        ));
        envs.push((
            "LARP_VSYNC",
            if m0_cfg.vodka_vsync { "1" } else { "0" }.into(),
        ));
        envs.push((
            "LARP_ASYNC_COMPUTE",
            if m0_cfg.vodka_async_compute { "1" } else { "0" }.into(),
        ));
        envs.push((
            "LARP_WEATHER_FIX",
            if m0_cfg.weather_fix { "1" } else { "0" }.into(),
        ));
        envs.push((
            "LARP_HIDE_PIPELINE_BANNER",
            if m0_cfg.vodka_hide_pipeline_banner {
                "1"
            } else {
                "0"
            }
            .into(),
        ));
        if let Some(ds_gb) = (m0_cfg.dstorage_cache_gb > 0)
            .then_some(m0_cfg.dstorage_cache_gb)
            .or_else(|| json_extract_u32_field(cfg_txt, "dstorageCacheGb").filter(|&v| v > 0))
        {
            envs.push(("LARP_DSTORAGE_CACHE_GB", ds_gb.to_string()));
        }
        if let Some(kept_mb) = (m0_cfg.kept_mips_mb > 0)
            .then_some(m0_cfg.kept_mips_mb)
            .or_else(|| json_extract_u32_field(cfg_txt, "keptMipsMb").filter(|&v| v > 0))
        {
            envs.push(("LARP_KEPT_MIPS_MB", kept_mb.to_string()));
        }
        if hw.is_nvidia {
            if let Some(preset) = m0_cfg.dlss_preset.env_val_opt() {
                envs.push(("LARP_DLSS_PRESET", preset.to_owned()));
            } else if let Some(json_preset) = json_extract_string_field(cfg_txt, "dlssPreset")
                .map(|s| s.trim().to_ascii_lowercase())
                .filter(|s| !s.is_empty())
            {
                envs.push(("LARP_DLSS_PRESET", json_preset));
            }
        }
        if m0_cfg.hdr_enabled {
            envs.push(("LARP_HDR", "1".into()));
            envs.push(("DARNER_HDR", "1".into()));
        }
        if m0_cfg.stretch_aspect {
            envs.push(("LARP_STRETCH", "1".into()));
        }
        match m0_cfg.borderless_flip {
            m0_mod_menu::config::BorderlessFlipMode::Auto => {}
            m0_mod_menu::config::BorderlessFlipMode::ComposedDsc => {
                envs.push(("LARP_BORDERLESS_COMPOSED", "1".into()));
            }
            m0_mod_menu::config::BorderlessFlipMode::ExactVrr => {
                envs.push(("LARP_BORDERLESS_EXACT", "1".into()));
            }
        }
        envs.push(("LARP_CORES", m0_cfg.cores_mode.env_val().to_owned()));
        if m0_cfg.trainer_compat {
            envs.push(("LARP_TRAINER", "1".into()));
        }
        if m0_cfg.dsp_reverb_bypass {
            envs.push(("LARP_DSP_REVERB", "0".into()));
        }
        if m0_cfg.ultra_rt_visuals {
            if let Some((_, rt_slot)) = envs.iter_mut().find(|(k, _)| *k == "LARP_RT") {
                *rt_slot = "hardware".into();
            } else {
                envs.push(("LARP_RT", "hardware".into()));
            }
            envs.push(("LARP_MIP_BIAS", "-0.5".into()));
        } else if m0_cfg.ps5_pro_quality {
            if let Some((_, rt_slot)) = envs.iter_mut().find(|(k, _)| *k == "LARP_RT") {
                *rt_slot = "hardware".into();
            } else {
                envs.push(("LARP_RT", "hardware".into()));
            }
        }
    }
    let dlss5_fg_active = hw.is_nvidia && m0_cfg.dlss5_enabled && m0_cfg.dlss5_fg_mult >= 2;
    if hw.is_nvidia {
        if !m0_cfg.reflex_sleep || dlss5_fg_active {
            envs.push(("LARP_REFLEX_SLEEP", "0".into()));
            envs.push(("LARP_SL_REFLEX_SLEEP", "0".into()));
            envs.push(("LARP_REFLEX_CPU_SLEEP", "never".into()));
        }
        let reflex2_on = hw.supports_reflex2()
            && m0_cfg.reflex_mode == m0_mod_menu::config::ReflexMode::Reflex2FrameWarp;
        match m0_cfg.reflex_mode {
            m0_mod_menu::config::ReflexMode::Off => {
                envs.push(("LARP_REFLEX", "off".into()));
            }
            m0_mod_menu::config::ReflexMode::Reflex2FrameWarp if reflex2_on => {
                envs.push(("LARP_FG_BACKEND", "streamline".into()));
                envs.push(("LARP_REFLEX2", "1".into()));
                envs.push(("LARP_LATEWARP", "1".into()));
                if m0_cfg.reflex2_anti_smear {
                    envs.push(("LARP_FRAME_WARP_ORBIT", "0".into()));
                    envs.push(("LARP_FRAME_WARP_PITCH", "0".into()));
                }
                let ahead_env = if m0_cfg.reflex2_draw_ahead_pct == 0 {
                    "0".to_owned()
                } else {
                    format!(
                        "{:.1}",
                        (m0_cfg.reflex2_draw_ahead_pct.min(200) as f32) / 100.0
                    )
                };
                envs.push(("LARP_FRAME_WARP_AHEAD", ahead_env));
            }
            _ if dlss5_fg_active => {
                envs.push(("LARP_REFLEX", "0".into()));
            }
            _ => {}
        }
        let is_blackwell = hw.gpu_arch == m0_mod_menu::config::GpuArch::NvidiaBlackwell;
        let is_ada = hw.gpu_arch == m0_mod_menu::config::GpuArch::NvidiaAda;
        let is_rtx20_30 = matches!(
            hw.gpu_arch,
            m0_mod_menu::config::GpuArch::NvidiaTuring | m0_mod_menu::config::GpuArch::NvidiaAmpere
        );
        let int8_fg_on = is_rtx20_30 && vodka_json_dlss_int8_enabled(cfg_txt);
        let fg_blocked = dlss5_fg_active || (reflex2_on && !m0_cfg.reflex2_allow_fg);
        if fg_blocked {
            // Leave `LARP_FRAME_GENERATION` unset so F10 stays live-editable (`settings.ini` sets off).
            envs.push(("LARP_MFG_UNLOCKER", "0".into()));
        } else if int8_fg_on {
            envs.push(("LARP_DLSS_INT8_FG", "1".into()));
            envs.push(("LARP_MFG_UNLOCKER", "0".into()));
        } else if is_ada && m0_cfg.dlss5_enabled {
            envs.push(("LARP_MFG_UNLOCKER", "0".into()));
        } else if !is_blackwell
            && (m0_cfg.mfg_unlocker
                || json_extract_bool_field(cfg_txt, "useMfgUnlocker") == Some(true))
        {
            envs.push(("LARP_MFG_UNLOCKER", "1".into()));
        }
    }
    let has_v076 = m0_mod_menu::injector::vodka_has_v076_scheduler(vodka_dir)
        || m0_mod_menu::injector::vodka_has_v076_scheduler(exe_dir);
    for (k, v) in m0_mod_menu::injector::vodka_v076_scheduler_tuning(
        hw,
        m0_cfg.dstorage_thread_priority < 0,
        has_v076,
    ) {
        if !envs.iter().any(|(ek, _)| *ek == k) {
            envs.push((k, v));
        }
    }
    envs
}

/// Launches VODKA / VODKA Continued either via `vodka-continued-launcher.exe` / `vodka-launcher.exe`
/// (`direct_series_s == None`) or directly via `<vodka-continued.exe|vodka.exe> run <gameDir>\game_scarlett_master.exe --execute --console <series-x|series-s>`.
#[cfg(windows)]
pub fn launch_vodka_game(raw_path: &Path, direct_series_s: Option<bool>) -> Result<String, String> {
    let vodka_dir = normalize_vodka_dir(raw_path).ok_or_else(|| {
        format!(
            "Select a valid VODKA folder first (missing vodka-continued.exe / vodka.exe in {}).",
            raw_path.display()
        )
    })?;
    if is_vodka_running() {
        return Err(
            "vodka.exe / vodka-continued.exe is already running! Close the active game window before launching again."
                .into(),
        );
    }

    let _ = sync_vodka_continued_launcher_config(&vodka_dir);
    let launcher_exe = vodka_launcher_exe(&vodka_dir);

    // Primary launcher mode: prefer VODKA Continued's desktop launcher over legacy vodka-launcher.exe
    if direct_series_s.is_none() {
        if let Some(ref l_exe) = launcher_exe {
            let l_name = l_exe
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            remove_zone_identifier(l_exe);
            launch_local_executable(l_exe)?;
            let label = if l_name.eq_ignore_ascii_case("vodka-continued-launcher.exe") {
                "VODKA Continued Launcher"
            } else {
                "VODKA Launcher"
            };
            return Ok(format!("Launched {label} ({})!", l_exe.display()));
        }
    }

    // Direct CLI launch: prefer vodka-continued.exe over legacy vodka.exe
    let vodka_exe = vodka_runtime_exe(&vodka_dir).ok_or_else(|| {
        format!(
            "Select a valid VODKA folder first (missing vodka-continued.exe / vodka.exe in {}).",
            vodka_dir.display()
        )
    })?;
    let exe_dir = vodka_exe
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| vodka_exe_dir(&vodka_dir));
    let exe_label = vodka_exe
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "vodka.exe".into());
    let cfg_txt = find_vodka_launcher_config(&vodka_dir)
        .and_then(|p| std::fs::read_to_string(p).ok())
        .unwrap_or_default();
    let mut game_dir_opt: Option<PathBuf> = json_extract_string_field(&cfg_txt, "gameDir")
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .filter(|p| p.join("game_scarlett_master.exe").is_file());

    // Fallback: check parent folder of VODKA in case user extracted VODKA beside game_scarlett_master.exe
    if game_dir_opt.is_none() {
        if vodka_dir.join("game_scarlett_master.exe").is_file() {
            game_dir_opt = Some(vodka_dir.clone());
        } else if let Some(parent) = vodka_dir.parent()
            && parent.join("game_scarlett_master.exe").is_file()
        {
            game_dir_opt = Some(parent.to_path_buf());
        }
    }

    let Some(game_dir) = game_dir_opt else {
        if let Some(ref l_exe) = launcher_exe {
            remove_zone_identifier(l_exe);
            launch_local_executable(l_exe)?;
            return Ok("Opened VODKA Launcher (configure your GTA VI Game Dir once inside VODKA Launcher for Direct Play!).".into());
        }
        return Err(
            "Could not locate game_scarlett_master.exe (not set in launcher-config.json and vodka-launcher.exe not found). Open VODKA Launcher once to set your Game folder."
                .into(),
        );
    };

    let console = match direct_series_s {
        Some(true) => "series-s",
        Some(false) => "series-x",
        None => {
            if json_extract_string_field(&cfg_txt, "console")
                .is_some_and(|c| c.eq_ignore_ascii_case("series-s"))
            {
                "series-s"
            } else {
                "series-x"
            }
        }
    };
    let data_dir = resolve_vodka_data_dir(&vodka_dir);
    // Clear stale NR session lock after a prior crash when no vodka.exe instance is running.
    let nr_lock = data_dir.join("7952987A").join("nr-session.lock");
    if nr_lock.is_file() && !is_vodka_running() {
        let _ = std::fs::remove_file(&nr_lock);
    }

    use std::os::windows::process::CommandExt;
    use std::process::Stdio;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;

    let logs_dir = vodka_dir.join("logs");
    let _ = std::fs::create_dir_all(&logs_dir);
    let log_path = logs_dir.join("direct-play.log");
    let (stdout_io, stderr_io, logged_to_file) = match std::fs::File::create(&log_path) {
        Ok(out_f) => match out_f.try_clone() {
            Ok(err_f) => (Stdio::from(out_f), Stdio::from(err_f), true),
            Err(_) => (Stdio::from(out_f), Stdio::null(), true),
        },
        Err(_) => (Stdio::null(), Stdio::null(), false),
    };

    remove_zone_identifier(&vodka_exe);
    let mut cmd = std::process::Command::new(&vodka_exe);
    cmd.arg("run")
        .arg(game_dir.join("game_scarlett_master.exe"))
        .arg("--execute")
        .arg("--console")
        .arg(console)
        .arg("--")
        .arg("-skipToIIS")
        .current_dir(&exe_dir)
        .stdin(Stdio::null())
        .stdout(stdout_io)
        .stderr(stderr_io)
        .creation_flags(CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP);
    scrub_larp_env(&mut cmd);
    cmd.env("LARP_GAME_DIR", &game_dir);
    cmd.env("LARP_DATA_DIR", &data_dir);
    if let Some(cache_dir) = json_extract_string_field(&cfg_txt, "cacheDir")
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
    {
        cmd.env("LARP_CACHE_DIR", cache_dir);
    }
    if let Some(sr) = json_extract_string_field(&cfg_txt, "shaderReplace")
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
    {
        cmd.env("LARP_SHADER_REPLACE", sr);
    }
    let mut hw = HardwareProfile::detect_basic();
    hw.probe_dxgi_now();
    for (k, v) in vodka_direct_launch_env(&vodka_dir, &exe_dir, &cfg_txt, &hw) {
        cmd.env(k, v);
    }

    cmd.spawn()
        .map_err(|e| format!("Failed to launch {}: {e}", vodka_exe.display()))?;
    let label = if console == "series-s" { "Series S" } else { "Series X" };
    if logged_to_file {
        Ok(format!(
            "Launched GTA 6 directly via VODKA ({exe_label}, {label}) — logging to logs\\direct-play.log!"
        ))
    } else {
        Ok(format!(
            "Launched GTA 6 directly via VODKA ({exe_label}, {label})!"
        ))
    }
}

#[cfg(not(windows))]
pub fn launch_vodka_game(
    _raw_path: &Path,
    _direct_series_s: Option<bool>,
) -> Result<String, String> {
    Err("Direct VODKA launch is supported on Windows only.".into())
}

// ============================================================================
// Native VIctory Bogdy NVIDIA Engine (`victory-amd.exe`, Streamline Shield, Direct Play)
// ============================================================================

fn parse_bogdy_semver_dir_name(name: &str) -> Option<(u32, u32, u32)> {
    let trimmed = name
        .trim()
        .strip_prefix('v')
        .or_else(|| name.trim().strip_prefix('V'))
        .unwrap_or(name.trim());
    let mut parts = trimmed.split('.');
    let maj = parts.next()?.parse::<u32>().ok()?;
    let min = parts.next().and_then(|s| s.parse::<u32>().ok()).unwrap_or(0);
    let pat = parts.next().and_then(|s| s.parse::<u32>().ok()).unwrap_or(0);
    Some((maj, min, pat))
}

fn find_newest_bogdy_version_in(parent: &Path) -> Option<PathBuf> {
    let Ok(rd) = std::fs::read_dir(parent) else {
        return None;
    };
    let mut best: Option<((u32, u32, u32), PathBuf)> = None;
    for entry in rd.flatten().take(48) {
        let p = entry.path();
        if !p.is_dir() || !p.join("victory-amd.exe").is_file() {
            continue;
        }
        let ver = parse_bogdy_semver_dir_name(&entry.file_name().to_string_lossy())
            .unwrap_or((0, 0, 0));
        if best.as_ref().is_none_or(|(bver, _)| ver > *bver) {
            best = Some((ver, p));
        }
    }
    best.map(|(_, p)| p)
}

/// Normalizes a user-supplied VIctory Bogdy path:
/// accepts a version folder containing `victory-amd.exe` (e.g. `D:\VIctoryBogdy\v3.1.1`),
/// a parent root containing `v3.1.1\victory-amd.exe` / `versions\v*\victory-amd.exe`,
/// or a drive/folder containing `VIctoryBogdy\`.
pub fn normalize_bogdy_dir(raw: &Path) -> Option<PathBuf> {
    let trimmed = raw
        .to_string_lossy()
        .trim()
        .trim_matches('"')
        .trim_end_matches(['\\', '/'])
        .to_owned();
    if trimmed.is_empty() {
        return None;
    }
    let p = PathBuf::from(trimmed);
    if p.join("victory-amd.exe").is_file() {
        return Some(p);
    }
    if let Some(newest) = find_newest_bogdy_version_in(&p) {
        return Some(newest);
    }
    let versions_sub = p.join("versions");
    if versions_sub.is_dir()
        && let Some(newest) = find_newest_bogdy_version_in(&versions_sub)
    {
        return Some(newest);
    }
    for sub in ["VIctoryBogdy", "VictoryBogdy", "victory-bogdy", "Bogdy"] {
        let child = p.join(sub);
        if child.join("victory-amd.exe").is_file() {
            return Some(child);
        }
        if let Some(newest) = find_newest_bogdy_version_in(&child) {
            return Some(newest);
        }
        let cv = child.join("versions");
        if cv.is_dir()
            && let Some(newest) = find_newest_bogdy_version_in(&cv)
        {
            return Some(newest);
        }
    }
    None
}

/// Locates VIctory Bogdy Launcher's config (`%LOCALAPPDATA%\VIctoryBogdy\launcher\config.json`).
pub fn find_bogdy_launcher_config() -> Option<PathBuf> {
    let local = std::env::var_os("LOCALAPPDATA")?;
    let p = PathBuf::from(local)
        .join("VIctoryBogdy")
        .join("launcher")
        .join("config.json");
    p.is_file().then_some(p)
}

/// Locates the official `VIctory-Bogdy-Launcher.exe` beside `bogdy_dir` or its parent.
pub fn find_bogdy_launcher_exe(bogdy_dir: &Path) -> Option<PathBuf> {
    let mut cands = vec![bogdy_dir.join("VIctory-Bogdy-Launcher.exe")];
    if let Some(parent) = bogdy_dir.parent() {
        cands.push(parent.join("VIctory-Bogdy-Launcher.exe"));
        if let Some(grand) = parent.parent() {
            cands.push(grand.join("VIctory-Bogdy-Launcher.exe"));
        }
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        cands.push(
            PathBuf::from(local)
                .join("VIctoryBogdy")
                .join("launcher")
                .join("VIctory-Bogdy-Launcher.exe"),
        );
    }
    cands.into_iter().find(|p| p.is_file())
}

/// Resolves VIctory Bogdy's shared saves & F10 `settings.ini` data directory (`%LOCALAPPDATA%\VIctoryBogdy\data`).
pub fn resolve_bogdy_data_dir() -> PathBuf {
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        return PathBuf::from(local).join("VIctoryBogdy").join("data");
    }
    PathBuf::from("data")
}

/// Resolves VIctory Bogdy's active shader cache directory:
/// respects `%LOCALAPPDATA%\VIctoryBogdy\launcher-cache-dir.txt` (e.g. `D:\VIctoryBogdy\bogdy-cache`)
/// so D:-drive shader caches are preserved automatically without re-scanning.
pub fn resolve_bogdy_cache_dir() -> PathBuf {
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        let home = PathBuf::from(local).join("VIctoryBogdy");
        let note = home.join("launcher-cache-dir.txt");
        if let Ok(raw) = std::fs::read_to_string(&note) {
            let trimmed = raw.trim().trim_matches('"');
            if !trimmed.is_empty() {
                let chosen = PathBuf::from(trimmed);
                if chosen.is_dir() || chosen.parent().is_some_and(Path::is_dir) {
                    return chosen;
                }
            }
        }
        return home.join("bogdy-cache");
    }
    PathBuf::from("bogdy-cache")
}

/// Resolves the GTA VI base game folder (`game_scarlett_master.exe`) for VIctory Bogdy.
pub fn resolve_bogdy_game_dir(bogdy_dir: &Path) -> Option<PathBuf> {
    if let Some(cfg_p) = find_bogdy_launcher_config()
        && let Ok(txt) = std::fs::read_to_string(&cfg_p)
        && let Some(gd) = json_extract_string_field(&txt, "game_dir")
    {
        let p = PathBuf::from(gd.trim());
        if p.join("game_scarlett_master.exe").is_file() {
            return Some(p);
        }
    }
    for note in [
        bogdy_dir.join("game-folder.txt"),
        bogdy_dir
            .parent()
            .map(|p| p.join("game-folder.txt"))
            .unwrap_or_default(),
    ] {
        if let Ok(raw) = std::fs::read_to_string(&note) {
            let p = PathBuf::from(raw.trim().trim_matches('"'));
            if p.join("game_scarlett_master.exe").is_file() {
                return Some(p);
            }
        }
    }
    for cand in [
        Some(bogdy_dir.to_path_buf()),
        bogdy_dir.parent().map(Path::to_path_buf),
        bogdy_dir.parent().and_then(Path::parent).map(Path::to_path_buf),
    ]
    .into_iter()
    .flatten()
    {
        if cand.join("game_scarlett_master.exe").is_file() {
            return Some(cand);
        }
    }
    None
}

/// Auto-detects an existing VIctory Bogdy installation (`victory-amd.exe`):
/// 1. Reads `%LOCALAPPDATA%\VIctoryBogdy\launcher\config.json` (`install_dir` + `selected`).
/// 2. Checks `%LOCALAPPDATA%\VIctoryBogdy\launcher\versions\`, nearby folders, Desktop, Downloads,
///    and shallow drive roots (e.g. `D:\VIctoryBogdy\v3.1.1`).
pub fn auto_detect_bogdy_dir() -> Option<PathBuf> {
    if let Some(cfg_p) = find_bogdy_launcher_config()
        && let Ok(txt) = std::fs::read_to_string(&cfg_p)
    {
        let install_dir = json_extract_string_field(&txt, "install_dir")
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty());
        let selected = json_extract_string_field(&txt, "selected")
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty());
        if let (Some(inst), Some(sel)) = (&install_dir, &selected) {
            let exact = PathBuf::from(inst).join(sel);
            if let Some(found) = normalize_bogdy_dir(&exact) {
                return Some(found);
            }
        }
        if let Some(inst) = &install_dir
            && let Some(found) = normalize_bogdy_dir(&PathBuf::from(inst))
        {
            return Some(found);
        }
    }

    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        let versions = PathBuf::from(local)
            .join("VIctoryBogdy")
            .join("launcher")
            .join("versions");
        if let Some(found) = normalize_bogdy_dir(&versions) {
            return Some(found);
        }
    }

    let mut direct_cands = Vec::new();
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        direct_cands.push(dir.to_path_buf());
        if let Some(p1) = dir.parent() {
            direct_cands.push(p1.to_path_buf());
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        direct_cands.push(cwd);
    }
    if let Some(profile) = std::env::var_os("USERPROFILE") {
        let up = PathBuf::from(profile);
        direct_cands.push(up.join("Desktop"));
        direct_cands.push(up.join("Downloads"));
    }
    for c in direct_cands {
        if let Some(found) = normalize_bogdy_dir(&c) {
            return Some(found);
        }
    }

    for letter in b'C'..=b'Z' {
        let root = PathBuf::from(format!("{}:\\", letter as char));
        if !root.is_dir() {
            continue;
        }
        if let Some(found) = normalize_bogdy_dir(&root) {
            return Some(found);
        }
        let Ok(entries) = std::fs::read_dir(&root) else {
            continue;
        };
        for entry in entries.flatten().take(96) {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let name_low = entry.file_name().to_string_lossy().to_ascii_lowercase();
            if name_low.contains("bogdy") || name_low.contains("victory") {
                if let Some(found) = normalize_bogdy_dir(&path) {
                    return Some(found);
                }
            }
        }
    }
    None
}

/// Returns true if `victory-amd.exe` or `game_scarlett_master.exe` is currently running.
pub fn is_bogdy_running() -> bool {
    find_running_process(&["victory-amd.exe", "game_scarlett_master.exe"]).is_some()
}

/// Checks if M0 Mod Menu is already installed in `bogdy_dir`.
pub fn is_m0_installed_bogdy(bogdy_dir: &Path) -> bool {
    let dll = bogdy_dir.join("dxgi.dll");
    let mods_dll = bogdy_dir.join("mods").join("M0ModMenu.dll");
    (dll.is_file() && is_m0_proxy_dll(&dll)) || (mods_dll.is_file() && is_m0_proxy_dll(&mods_dll))
}

/// Detects whether OptiScaler / AMDNR is installed inside `bogdy_dir`.
pub fn detect_optiscaler_in_bogdy(bogdy_dir: &Path) -> Option<String> {
    detect_optiscaler_in_bin(bogdy_dir).map(|raw| raw.replace("bin\\", ""))
}

/// Returns true if `<bogdy_dir>\scripts\ENV_AMD.ps1` already contains an NVIDIA tuning block.
pub fn is_bogdy_env_amd_nvidia_patched(bogdy_dir: &Path) -> bool {
    let env_ps1 = bogdy_dir.join("scripts").join("ENV_AMD.ps1");
    std::fs::read_to_string(&env_ps1).is_ok_and(|txt| {
        txt.contains("BOGDY_NV_DLSSG_RELEASE_WHEN_OFF") && txt.contains("if ($vendor -eq 'NVIDIA')")
    })
}

/// Probes `victory-amd.exe nvprofile` (exit 0 or 3 = profile set; exit 2 = needs elevated fix).
pub fn probe_bogdy_nvprofile_status(bogdy_dir: &Path) -> Option<bool> {
    let exe = bogdy_dir.join("victory-amd.exe");
    if !exe.is_file() {
        return None;
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let out = std::process::Command::new(&exe)
            .arg("nvprofile")
            .current_dir(bogdy_dir)
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .ok()?;
        match out.status.code() {
            Some(0) | Some(3) => Some(true),
            Some(2) => Some(false),
            _ => None,
        }
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Ensures `Fix-NVIDIA-Profile-RunAsAdmin.cmd` exists beside `bogdy_dir` (or its parent).
pub fn ensure_bogdy_nvprofile_cmd(bogdy_dir: &Path) -> Result<PathBuf, String> {
    let cmd_dir = bogdy_dir
        .parent()
        .filter(|p| p.join("VIctory-Bogdy-Launcher.exe").is_file() || p.join("Fix-NVIDIA-Profile-RunAsAdmin.cmd").is_file())
        .unwrap_or(bogdy_dir);
    let cmd_path = cmd_dir.join("Fix-NVIDIA-Profile-RunAsAdmin.cmd");
    let exe_path = bogdy_dir.join("victory-amd.exe");
    let content = format!(
        "@echo off\r\n\
         title VIctory Bogdy - NVIDIA Shader Heap Profile Setup (M0)\r\n\
         echo Configuring NVIDIA shader heap setting (0x001ABC0F -> 0x40000000) for victory-amd.exe...\r\n\
         echo Only victory-amd.exe is modified; larp.exe and vodka.exe are untouched.\r\n\
         echo.\r\n\
         \"{}\" nvprofile\r\n\
         set EC=%ERRORLEVEL%\r\n\
         echo.\r\n\
         if \"%EC%\"==\"0\" echo [OK] NVIDIA shader heap profile was set successfully (exit 0).\r\n\
         if \"%EC%\"==\"3\" echo [OK] NVIDIA shader heap profile was already set (exit 3).\r\n\
         if \"%EC%\"==\"2\" echo [ERR] Needs Administrator privileges (right-click -^> Run as administrator).\r\n\
         if \"%EC%\"==\"1\" echo [ERR] Failed to update NVIDIA profile (exit 1).\r\n\
         pause\r\n",
        exe_path.display()
    );
    m0_mod_menu::config::atomic_write_text(&cmd_path, &content)
        .map_err(|e| format!("Failed writing {}: {e}", cmd_path.display()))?;
    Ok(cmd_path)
}

/// Runs `victory-amd.exe nvprofile` elevated via UAC (`Fix-NVIDIA-Profile-RunAsAdmin.cmd`).
pub fn run_bogdy_nvprofile_fix_elevated(bogdy_dir: &Path) -> Result<String, String> {
    let cmd_path = ensure_bogdy_nvprofile_cmd(bogdy_dir)?;
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        use std::process::Stdio;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let dir = cmd_path.parent().unwrap_or(bogdy_dir);
        let ps = format!(
            "Start-Process -FilePath '{}' -WorkingDirectory '{}' -Verb RunAs",
            cmd_path.display().to_string().replace('\'', "''"),
            dir.display().to_string().replace('\'', "''")
        );
        std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &ps])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("Failed launching elevated NVIDIA profile fix: {e}"))?;
        Ok(format!(
            "Launched elevated NVIDIA Shader Heap fix ({}) — accept UAC prompt!",
            cmd_path.display()
        ))
    }
    #[cfg(not(windows))]
    {
        let _ = cmd_path;
        Err("Elevated nvprofile fix is supported on Windows only.".into())
    }
}

#[derive(Clone, Debug)]
pub struct BogdyNvProfileOutcome {
    pub status: Option<bool>,
    pub ok: bool,
    pub message: String,
}

/// Verifies `victory-amd.exe nvprofile` and, if not already set, launches `victory-amd.exe nvprofile`
/// elevated via UAC (`Start-Process -Verb RunAs -Wait -PassThru`), then re-probes the live NVIDIA DRS state.
/// Safe to run on a background worker thread so the Win32 UI never blocks.
pub fn run_bogdy_nvprofile_fix_elevated_and_wait(bogdy_dir: &Path) -> BogdyNvProfileOutcome {
    let _ = ensure_bogdy_nvprofile_cmd(bogdy_dir);
    if probe_bogdy_nvprofile_status(bogdy_dir) == Some(true) {
        return BogdyNvProfileOutcome {
            status: Some(true),
            ok: true,
            message: "NVIDIA Shader Heap profile is verified OK (0x001ABC0F = 0x40000000).".into(),
        };
    }

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        use std::process::Stdio;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;

        let exe = bogdy_dir.join("victory-amd.exe");
        if !exe.is_file() {
            return BogdyNvProfileOutcome {
                status: None,
                ok: false,
                message: format!("victory-amd.exe not found inside {}", bogdy_dir.display()),
            };
        }

        let ps = format!(
            "$p = Start-Process -FilePath '{}' -ArgumentList 'nvprofile' -WorkingDirectory '{}' -Verb RunAs -Wait -PassThru; exit $p.ExitCode",
            exe.display().to_string().replace('\'', "''"),
            bogdy_dir.display().to_string().replace('\'', "''"),
        );

        let out = match std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &ps])
            .stdin(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .output()
        {
            Ok(o) => o,
            Err(e) => {
                return BogdyNvProfileOutcome {
                    status: probe_bogdy_nvprofile_status(bogdy_dir),
                    ok: false,
                    message: format!("Failed launching elevated NVIDIA Shader Heap fix: {e}"),
                };
            }
        };

        let live_status = probe_bogdy_nvprofile_status(bogdy_dir);
        if live_status == Some(true) {
            return BogdyNvProfileOutcome {
                status: Some(true),
                ok: true,
                message: "NVIDIA Shader Heap profile applied & verified OK (0x001ABC0F = 0x40000000)!".into(),
            };
        }

        let stderr = String::from_utf8_lossy(&out.stderr);
        if stderr.to_ascii_lowercase().contains("cancel") {
            return BogdyNvProfileOutcome {
                status: live_status,
                ok: false,
                message: "UAC prompt was cancelled — click Fix NV Heap again and click Yes (or right-click Fix-NVIDIA-Profile-RunAsAdmin.cmd -> Run as administrator).".into(),
            };
        }

        let ec = out
            .status
            .code()
            .map(|c| c.to_string())
            .unwrap_or_else(|| "unknown".into());
        BogdyNvProfileOutcome {
            status: live_status,
            ok: false,
            message: format!(
                "NVIDIA Shader Heap still reports not set (exit {ec}). Close victory-amd.exe / NVIDIA App / Profile Inspector and run Fix-NVIDIA-Profile-RunAsAdmin.cmd as Administrator."
            ),
        }
    }

    #[cfg(not(windows))]
    {
        BogdyNvProfileOutcome {
            status: None,
            ok: false,
            message: "Elevated nvprofile fix is supported on Windows only.".into(),
        }
    }
}

/// Exact 6 Streamline / DLSS-G DLLs used by VODKA (`<Vodka>\streamline\`).
/// Crucially omits `sl.dlss.dll` so NVIDIA DLSS Super Resolution runs via NGX directly without
/// Streamline SR interposer conflicts.
pub const BOGDY_VODKA_STREAMLINE_FILES: [&str; 6] = [
    "sl.interposer.dll",
    "sl.common.dll",
    "sl.dlss_g.dll",
    "sl.reflex.dll",
    "sl.pcl.dll",
    "nvngx_dlssg.dll",
];

/// Stages a clean 6-DLL VODKA-parity Streamline runtime into `<bogdy_dir>\M0ModMenu\streamline-nv\`,
/// copying read-only from `<bogdy_dir>\streamline`, `<Vodka>\streamline`, or `<Larp>\bin\streamline`
/// and explicitly removing `sl.dlss.dll` if present. Never modifies VODKA, Larp, or Bogdy's stock folder.
pub fn stage_bogdy_vodka_dlss_fg_runtime(
    bogdy_dir: &Path,
) -> Result<(PathBuf, Vec<String>), String> {
    let dst = injector::resolve_bogdy_vodka_streamline_dir(bogdy_dir);
    std::fs::create_dir_all(&dst)
        .map_err(|e| format!("Failed creating {}: {e}", dst.display()))?;

    let conflict_sr = dst.join("sl.dlss.dll");
    if conflict_sr.exists() {
        let _ = remove_or_retire_locked_file(&conflict_sr, "conflicting sl.dlss.dll");
    }

    let mut candidate_dirs: Vec<PathBuf> = vec![bogdy_dir.join("streamline")];
    if let Some(vodka) = auto_detect_vodka_dir() {
        candidate_dirs.push(vodka.join("streamline"));
    }
    if let Some(larp) = auto_detect_larp_dir() {
        candidate_dirs.push(larp.join("bin").join("streamline"));
    }

    let mut copied = 0usize;
    let mut verified = 0usize;
    let mut missing = Vec::new();

    for name in BOGDY_VODKA_STREAMLINE_FILES {
        let dst_file = dst.join(name);
        let src_file = candidate_dirs
            .iter()
            .map(|d| d.join(name))
            .find(|p| p.is_file() && validate_pe64_dll(p).is_ok());

        if let Some(src) = src_file {
            let src_len = std::fs::metadata(&src).map(|m| m.len()).unwrap_or(0);
            let dst_ok = dst_file.is_file()
                && std::fs::metadata(&dst_file).map(|m| m.len()).unwrap_or(0) == src_len
                && validate_pe64_dll(&dst_file).is_ok();
            if dst_ok {
                verified += 1;
            } else {
                std::fs::copy(&src, &dst_file).map_err(|e| {
                    format!("Failed copying {} -> {}: {e}", src.display(), dst_file.display())
                })?;
                validate_pe64_dll(&dst_file)?;
                copied += 1;
            }
        } else if dst_file.is_file() && validate_pe64_dll(&dst_file).is_ok() {
            verified += 1;
        } else {
            missing.push(name);
        }
    }

    if !missing.is_empty() {
        return Err(format!(
            "Missing clean x64 Streamline DLSS-G DLL(s) for {}: {}",
            dst.display(),
            missing.join(", ")
        ));
    }

    let log = vec![format!(
        "VODKA 6-DLL Streamline runtime ready (sl.dlss.dll excluded: {copied} copied, {verified} verified) -> {}",
        dst.display()
    )];
    Ok((dst, log))
}

/// Returns the detected VIctory Bogdy engine version string (e.g. `"3.1.1"` or `"v2.5.0"`)
/// by reading `<bogdy_dir>\scripts\settings.schema.json` (`"engine": "..."`) or the folder name.
pub fn detect_bogdy_engine_version(bogdy_dir: &Path) -> Option<String> {
    let schema = bogdy_dir.join("scripts").join("settings.schema.json");
    if let Ok(txt) = std::fs::read_to_string(&schema)
        && let Some(ver) = json_extract_string_field(&txt, "engine")
    {
        let t = ver.trim();
        if !t.is_empty() {
            return Some(t.to_owned());
        }
    }
    bogdy_dir
        .file_name()
        .and_then(|n| n.to_str())
        .map(str::trim)
        .filter(|s| s.starts_with('v') || s.starts_with('V'))
        .map(str::to_owned)
}

/// Returns `true` when the installed VIctory Bogdy engine is v3.0+ AMD-only (`victory-amd.exe`
/// refuses non-AMD GPUs with `VICTORY BOGDY IS AMD ONLY`, directing NVIDIA users to VIctory Suspect / VODKA).
pub fn is_bogdy_v3_amd_only(bogdy_dir: &Path) -> bool {
    let Some(ver) = detect_bogdy_engine_version(bogdy_dir) else {
        return false;
    };
    let clean = ver.trim().trim_start_matches(['v', 'V']);
    let major = clean
        .split('.')
        .next()
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(0);
    if major < 3 {
        return false;
    }
    let build_info = bogdy_dir.join("build-info.json");
    if let Ok(txt) = std::fs::read_to_string(&build_info)
        && let Some(prof) = json_extract_string_field(&txt, "profile")
    {
        return prof.trim().eq_ignore_ascii_case("amd");
    }
    true
}

/// Patches `<bogdy_dir>\scripts\ENV_AMD.ps1` with M0's NVIDIA anti-crash & CPU/streaming block
/// (creating `ENV_AMD.ps1.orig.bak` on first patch). Safe and idempotent on stock V2.5–V3.1.1
/// `ENV_AMD.ps1` and already-patched files.
pub fn patch_bogdy_env_amd_nvidia(
    bogdy_dir: &Path,
    hw: &HardwareProfile,
    streamline_shield: bool,
) -> Result<String, String> {
    let env_ps1 = bogdy_dir.join("scripts").join("ENV_AMD.ps1");
    if !env_ps1.is_file() {
        return Err(format!("ENV_AMD.ps1 not found at {}", env_ps1.display()));
    }
    let orig_bak = bogdy_dir.join("scripts").join("ENV_AMD.ps1.orig.bak");
    if !orig_bak.is_file() {
        std::fs::copy(&env_ps1, &orig_bak)
            .map_err(|e| format!("Failed creating ENV_AMD.ps1 backup: {e}"))?;
    }
    let text = std::fs::read_to_string(&env_ps1)
        .map_err(|e| format!("Failed reading ENV_AMD.ps1: {e}"))?;

    let is_v3_amd = is_bogdy_v3_amd_only(bogdy_dir);
    let no_sl = injector::resolve_bogdy_no_streamline_dir(bogdy_dir);
    let _ = std::fs::create_dir_all(&no_sl);
    let no_sl_escaped = no_sl.display().to_string().replace('\'', "''");
    let subrender = if hw.logical_cpus > 0 && hw.logical_cpus <= 12 {
        "5"
    } else if hw.logical_cpus <= 16 {
        "6"
    } else {
        "8"
    };
    let kept_mips = if hw.vram_mb >= 15_000 || hw.vram_mb == 0 {
        "2048"
    } else if hw.vram_mb >= 10_000 {
        "1024"
    } else {
        "512"
    };
    let streamline_block = if is_v3_amd {
        "            'BOGDY_SETTINGS_SINGLE_SOURCE'    = '1'\r\n\
         \x20           'BOGDY_CORE_V3'                   = '1'\r\n\
         \x20           'BOGDY_NO_TEARING'                = '0'\r\n\
         \x20           'BOGDY_FG_PACE_MADE'              = '1'\r\n\
         \x20           'BOGDY_FG_EVEN_START'             = '1'\r\n\
         \x20           'BOGDY_VSYNC'                     = '0'\r\n"
            .to_owned()
    } else if streamline_shield {
        format!("            'BOGDY_STREAMLINE_DIR'            = '{no_sl_escaped}'\r\n")
    } else {
        let (nv_sl, _) = stage_bogdy_vodka_dlss_fg_runtime(bogdy_dir)?;
        let nv_sl_escaped = nv_sl.display().to_string().replace('\'', "''");
        format!(
            "            'BOGDY_STREAMLINE_DIR'            = '{nv_sl_escaped}'\r\n\
             \x20           'BOGDY_NO_TEARING'                = '0'\r\n\
             \x20           'BOGDY_FG_PACE_MADE'              = '1'\r\n\
             \x20           'BOGDY_FG_EVEN_START'             = '1'\r\n\
             \x20           'BOGDY_MFG_STREAMLINE_MOST'       = '1'\r\n\
             \x20           'BOGDY_VSYNC'                     = '0'\r\n"
        )
    };

    let sharpener_block = if is_v3_amd {
        ""
    } else {
        "            'BOGDY_SHARPENER'                 = 'rcas'\r\n"
    };

    let tdr_guard_block = if hw.vram_mb > 0 && hw.vram_mb <= 18_432 {
        "            'BOGDY_SEND_AS_PREPARED'          = '0'\r\n"
    } else {
        ""
    };

    let nv_block = format!(
        "    # 4. NVIDIA anti-crash & CPU/VRAM tuning (managed by M0-VictoryBogdy-NVIDIA; backup: ENV_AMD.ps1.orig.bak).\r\n\
         \x20   # Caller-provided BOGDY_* values always win.\r\n\
         \x20   if ($vendor -eq 'NVIDIA') {{\r\n\
         \x20       $nv = [ordered]@{{\r\n\
         {streamline_block}\
         \x20           'BOGDY_SWAPCHAIN_WINDOW'          = '0'\r\n\
         \x20           'BOGDY_HOST_NVIDIA'               = '1'\r\n\
         \x20           'BOGDY_F16_NATIVE'                = '1'\r\n\
         \x20           'BOGDY_GPU_UPLOAD'                = '1'\r\n\
         \x20           'BOGDY_NV_DLSSG_RELEASE_WHEN_OFF' = '1'\r\n\
         \x20           'BOGDY_NV_RESIDENCY_PRIORITY'     = '1'\r\n\
         \x20           'BOGDY_NV_PRELOAD_L3'             = '1'\r\n\
         \x20           'BOGDY_NV_HOLD_FREED_VIEWS'       = '1'\r\n\
         \x20           'BOGDY_NV_ALIAS_SHARE_BY_NEED'    = '1'\r\n\
         \x20           'BOGDY_THROTTLE_NV_COMPILER'      = '1'\r\n\
         {sharpener_block}\
         {tdr_guard_block}\
         \x20           'BOGDY_DSTORAGE_STAGING_MB'       = '256'\r\n\
         \x20           'BOGDY_DSTORAGE_PRIORITY'         = 'above'\r\n\
         \x20           'BOGDY_DSTORAGE_YIELD_MS'         = '4'\r\n\
         \x20           'BOGDY_THIN_BOOST'                = 'highest'\r\n\
         \x20           'BOGDY_THIN_REWRITE_BOOST'        = '1'\r\n\
         \x20           'BOGDY_OPT_VIEW_MIRROR'           = '1'\r\n\
         \x20           'BOGDY_OPT_RELEASE_HELD'          = '1'\r\n\
         \x20           'BOGDY_FEED_QUEUES'               = '1'\r\n\
         \x20           'BOGDY_CORE_THREADS'              = 'main'\r\n\
         \x20           'BOGDY_COLD_SKIP'                 = '1'\r\n\
         \x20           'BOGDY_SUBRENDER_WORKERS'         = '{subrender}'\r\n\
         \x20           'BOGDY_KEEP_DRAWN_PIPELINES'      = '1'\r\n\
         \x20           'BOGDY_KEEP_WORLD_LOAD'           = '1'\r\n\
         \x20           'BOGDY_PIPELINE_WAIT_MS'          = '3'\r\n\
         \x20           'BOGDY_KEPT_MIPS_MB'              = '{kept_mips}'\r\n\
         \x20           'BOGDY_FSR_FG_PROXY'              = '0'\r\n\
         \x20           'BOGDY_FSR_FG_PACING_TUNING'      = '1'\r\n\
         \x20       }}\r\n\
         \x20       foreach ($name in $nv.Keys) {{\r\n\
         \x20           if ([string]::IsNullOrWhiteSpace([Environment]::GetEnvironmentVariable($name))) {{ Set-Item \"env:$name\" $nv[$name] }}\r\n\
         \x20       }}\r\n\
         \x20       Write-Host \"Card: NVIDIA (M0 Tuned); Mode={} SwapchainWindow=$($env:BOGDY_SWAPCHAIN_WINDOW) SubrenderWorkers=$($env:BOGDY_SUBRENDER_WORKERS)\"\r\n\
         \x20       return $vendor\r\n\
         \x20   }}\r\n\
         \x20   # 4b. AMD only.",
        if streamline_shield { "Shield-ON" } else { "VODKA-DLSS-FG" }
    );

    let updated = if let (Some(nv_start), Some(amd_start)) = (
        text.find("    # 4. NVIDIA"),
        text.find("    # 4b. AMD only."),
    ) && nv_start < amd_start
    {
        format!(
            "{}{}{}",
            &text[..nv_start],
            nv_block,
            &text[amd_start + "    # 4b. AMD only.".len()..]
        )
    } else if let Some(amd_pos) = text.find("    # 4. AMD only.") {
        format!(
            "{}{}{}",
            &text[..amd_pos],
            nv_block,
            &text[amd_pos + "    # 4. AMD only.".len()..]
        )
    } else {
        return Err("Unrecognized ENV_AMD.ps1 format (missing '# 4. AMD only.' anchor).".into());
    };

    m0_mod_menu::config::atomic_write_text(&env_ps1, &updated)
        .map_err(|e| format!("Failed writing {}: {e}", env_ps1.display()))?;
    Ok(format!(
        "Patched ENV_AMD.ps1 with NVIDIA tuning (Mode={}, Workers={subrender}, KeptMips={kept_mips} MiB)",
        if streamline_shield { "Streamline Shield ON" } else { "VODKA DLSS FG" }
    ))
}

pub fn load_bogdy_streamline_shield(bogdy_dir: &Path, hw: &HardwareProfile) -> bool {
    let m0_dir = bogdy_dir.join("M0ModMenu");
    BoostConfig::load(&m0_dir, hw).bogdy_streamline_shield
}

pub fn set_bogdy_streamline_shield(
    raw_path: &Path,
    hw: &HardwareProfile,
    enabled: bool,
) -> Result<Vec<String>, String> {
    let bogdy_dir = normalize_bogdy_dir(raw_path).ok_or_else(|| {
        format!("Could not find victory-amd.exe inside:\r\n{}", raw_path.display())
    })?;
    let m0_dir = bogdy_dir.join("M0ModMenu");
    let mut cfg = BoostConfig::load(&m0_dir, hw);
    cfg.bogdy_streamline_shield = enabled;
    let mut log = Vec::new();
    if !enabled {
        let (_, stage_logs) = stage_bogdy_vodka_dlss_fg_runtime(&bogdy_dir)?;
        log.extend(stage_logs);
        // Prevent double frame generation when switching to native VODKA DLSS FG
        cfg.dlss5_fg_mult = 0;
        cfg.frame_generator_choice = m0_mod_menu::config::FrameGeneratorChoiceMode::Dlss;
    }
    cfg.sanitize_guardrails();
    let saved = cfg
        .save(&m0_dir)
        .map_err(|e| format!("Failed saving {}: {e}", m0_dir.join("M0Config.ini").display()))?;
    log.push(format!(
        "NVIDIA DLSS FG mode set to {} -> {}",
        if enabled { "Streamline Shield ON (No FG fallback)" } else { "VODKA DLSS FG ON (6-DLL Streamline)" },
        saved.display()
    ));
    if bogdy_dir.join("scripts").join("ENV_AMD.ps1").is_file() {
        match patch_bogdy_env_amd_nvidia(&bogdy_dir, hw, enabled) {
            Ok(msg) => log.push(msg),
            Err(e) => log.push(format!("Note: ENV_AMD.ps1 update skipped ({e})")),
        }
    }
    let f10_ini = resolve_bogdy_data_dir().join("7952987A").join("settings.ini");
    if f10_ini.is_file() {
        if !enabled
            && let Ok(txt) = std::fs::read_to_string(&f10_ini)
            && txt.lines().any(|l| l.trim().eq_ignore_ascii_case("frame_generation = off"))
        {
            let promoted = txt.replace("frame_generation = off", "frame_generation = 2x");
            let _ = m0_mod_menu::config::atomic_write_text(&f10_ini, &promoted);
        }
        match injector::sync_bogdy_settings_ini_at(&f10_ini, &cfg, hw) {
            Ok(()) => log.push(format!(
                "Synced frame_generator ({}) -> {}",
                if enabled { "fsr / off" } else { "dlss / 2x" },
                f10_ini.display()
            )),
            Err(e) => log.push(format!("Note: settings.ini sync skipped ({e})")),
        }
    }
    Ok(log)
}

/// Saves hotkeys, language & auto-update toggle into `<Bogdy>\M0ModMenu\M0Config.ini`.
pub fn save_hotkeys_to_bogdy(
    raw_path: &Path,
    hw: &HardwareProfile,
    hk: HotkeySettings,
) -> Result<(HotkeySettings, String), String> {
    let bogdy_dir = normalize_bogdy_dir(raw_path).ok_or_else(|| {
        format!(
            "Could not find victory-amd.exe inside:\r\n{}",
            raw_path.display()
        )
    })?;
    let m0_dir = bogdy_dir.join("M0ModMenu");
    let mut cfg = BoostConfig::load(&m0_dir, hw);
    cfg.open_vk = hk.open_vk;
    cfg.trainer_vk = hk.trainer_vk;
    cfg.waypoint_vk = hk.waypoint_vk;
    cfg.open_pad = hk.open_pad;
    cfg.trainer_pad = hk.trainer_pad;
    cfg.waypoint_pad = hk.waypoint_pad;
    cfg.auto_check_updates = hk.auto_check_updates;
    cfg.auto_install_updates = hk.auto_install_updates;
    cfg.mod_menu_only = hk.mod_menu_only;
    cfg.language = hk.language;
    cfg.sanitize_guardrails();
    let saved_path = cfg.save(&m0_dir).map_err(|e| {
        format!(
            "Failed to save {}: {e}",
            m0_dir.join("M0Config.ini").display()
        )
    })?;
    let sanitized = HotkeySettings {
        open_vk: cfg.open_vk,
        trainer_vk: cfg.trainer_vk,
        waypoint_vk: cfg.waypoint_vk,
        open_pad: cfg.open_pad,
        trainer_pad: cfg.trainer_pad,
        waypoint_pad: cfg.waypoint_pad,
        auto_check_updates: cfg.auto_check_updates,
        auto_install_updates: cfg.auto_install_updates,
        mod_menu_only: cfg.mod_menu_only,
        language: cfg.language,
    };
    let mode_tag = if sanitized.mod_menu_only {
        "F4-Only"
    } else {
        "Full NV"
    };
    let summary = format!(
        "Saved VIctory Bogdy settings -> {}  (Mode={} | Lang={} | Menu=[{}] | Trainer=[{}] | Waypoint=[{}])",
        saved_path.display(),
        mode_tag,
        sanitized.language.ini_val(),
        vk_display_name(sanitized.open_vk),
        vk_display_name(sanitized.trainer_vk),
        vk_display_name(sanitized.waypoint_vk),
    );
    Ok((sanitized, summary))
}

/// Installs or updates M0 Mod Menu cleanly into a VIctory Bogdy folder (`victory-amd.exe`)
/// with NVIDIA Streamline Crash Shield, `ENV_AMD.ps1` NVIDIA tuning, and `settings.ini` sync.
/// Preserves `%LOCALAPPDATA%\VIctoryBogdy\launcher\config.json` & D:-drive shader cache untouched!
pub fn install_m0_bogdy(
    raw_path: &Path,
    hw: &HardwareProfile,
    hk: HotkeySettings,
) -> Result<Vec<String>, String> {
    let bogdy_dir = normalize_bogdy_dir(raw_path).ok_or_else(|| {
        format!(
            "Could not find victory-amd.exe inside:\r\n{}\r\n\r\nPlease select your VIctory Bogdy folder (e.g. D:\\VIctoryBogdy\\v3.1.1).",
            raw_path.display()
        )
    })?;

    if is_bogdy_running() {
        return Err(
            "victory-amd.exe is currently running! Please close the game first, then click Install again."
                .into(),
        );
    }

    let mut log = Vec::new();
    let m0_dir = bogdy_dir.join("M0ModMenu");
    let trainer_dir = m0_dir.join("trainer");
    let mods_dir = bogdy_dir.join("mods");

    let dxgi_bytes = verify_payload(PAYLOAD_DXGI, meta::DXGI_RAW_LEN, "dxgi.dll")?;
    let rvas_bytes = verify_payload(PAYLOAD_RVAS, meta::RVAS_RAW_LEN, "rvas.json")?;
    let names_bytes = verify_payload(PAYLOAD_NAMES, meta::NAMES_RAW_LEN, "names.json")?;

    let dst_dll = bogdy_dir.join("dxgi.dll");
    let chain_dll = bogdy_dir.join("dxgi_chain.dll");
    let mods_m0_dll = mods_dir.join("M0ModMenu.dll");
    let optiscaler_hit = detect_optiscaler_in_bogdy(&bogdy_dir);
    let mut hk = hk;

    if let Some(ref opti_where) = optiscaler_hit {
        log.push(format!(
            "OptiScaler detected ({opti_where}) — using crash-free mods\\M0ModMenu.dll coexistence!"
        ));
        if chain_dll.is_file() && is_optiscaler_dll(&chain_dll) {
            if dst_dll.is_file() && is_m0_proxy_dll(&dst_dll) {
                let _ = remove_or_retire_locked_file(&dst_dll, "dxgi.dll");
            }
            if !dst_dll.is_file() {
                std::fs::rename(&chain_dll, &dst_dll).map_err(|e| {
                    format!("Failed to restore OptiScaler from dxgi_chain.dll -> dxgi.dll: {e}")
                })?;
                log.push("Auto-repaired OptiScaler: restored dxgi_chain.dll -> dxgi.dll".into());
            }
        } else if dst_dll.is_file() && is_m0_proxy_dll(&dst_dll) {
            let _ = remove_or_retire_locked_file(&dst_dll, "conflicting M0 dxgi.dll")?;
            log.push("Removed conflicting M0 dxgi.dll (OptiScaler owns DXGI hook)".into());
        }
        let _ = m0_mod_menu::updater::cleanup_stale_old_files(&bogdy_dir, "dxgi.dll");

        std::fs::create_dir_all(&mods_dir)
            .map_err(|e| format!("Failed to create {}: {e}", mods_dir.display()))?;
        write_file_replacing_locked(&mods_m0_dll, &dxgi_bytes, "mods\\M0ModMenu.dll").map_err(|e| {
            format!("{e} (make sure victory-amd.exe is closed and folder is writable)")
        })?;
        if !hk.mod_menu_only && hk.open_vk == 0x2D {
            hk.open_vk = if hk.trainer_vk != 0x24 && hk.waypoint_vk != 0x24 {
                0x24
            } else {
                0x21
            };
            log.push(format!(
                "Auto-shifted M0 Booster key to [{}] so OptiScaler keeps [Insert] free!",
                vk_display_name(hk.open_vk)
            ));
        }
        log.push(format!(
            "Installed OptiScaler-safe M0 Mod Menu ({:.2} MB) -> {}",
            dxgi_bytes.len() as f64 / (1024.0 * 1024.0),
            mods_m0_dll.display()
        ));
    } else {
        if mods_m0_dll.is_file() && is_m0_proxy_dll(&mods_m0_dll) {
            let _ = remove_or_retire_locked_file(&mods_m0_dll, "mods\\M0ModMenu.dll");
            log.push("Cleaned previous mods\\M0ModMenu.dll (switching to Bogdy dxgi.dll proxy)".into());
        }
        if dst_dll.is_file() && !is_m0_proxy_dll(&dst_dll) && !chain_dll.is_file() {
            std::fs::rename(&dst_dll, &chain_dll).map_err(|e| {
                format!("Failed to preserve existing third-party dxgi.dll as dxgi_chain.dll: {e}")
            })?;
            log.push("Preserved existing third-party dxgi.dll -> dxgi_chain.dll".into());
        }

        write_file_replacing_locked(&dst_dll, &dxgi_bytes, "dxgi.dll").map_err(|e| {
            format!("{e} (make sure victory-amd.exe is closed and folder is writable)")
        })?;
        let _ = m0_mod_menu::updater::cleanup_stale_old_files(&bogdy_dir, "dxgi.dll");
        log.push(format!(
            "Installed VIctory Bogdy dxgi.dll ({:.2} MB) -> {}",
            dxgi_bytes.len() as f64 / (1024.0 * 1024.0),
            dst_dll.display()
        ));
    }

    std::fs::create_dir_all(&trainer_dir)
        .map_err(|e| format!("Failed to create {}: {e}", trainer_dir.display()))?;
    std::fs::write(trainer_dir.join("rvas.json"), &rvas_bytes)
        .map_err(|e| format!("Failed to write rvas.json: {e}"))?;
    std::fs::write(trainer_dir.join("names.json"), &names_bytes)
        .map_err(|e| format!("Failed to write names.json: {e}"))?;
    log.push(format!(
        "Installed trainer database (rvas.json + names.json) -> {}",
        trainer_dir.display()
    ));

    // Create Streamline Crash Shield directory + NVIDIA profile helper script
    let no_sl = injector::resolve_bogdy_no_streamline_dir(&bogdy_dir);
    let _ = std::fs::create_dir_all(&no_sl);
    if let Ok(cmd_p) = ensure_bogdy_nvprofile_cmd(&bogdy_dir) {
        log.push(format!("Verified NVIDIA Shader Heap helper -> {}", cmd_p.display()));
    }

    if !hk.mod_menu_only {
        let dst_neural = m0_dir.join("neural");
        if !neural_engine::is_valid_runtime_dir(&dst_neural) {
            if let Some(found_src) = neural_engine::resolve_runtime_dir_from(&m0_dir, &bogdy_dir)
                && found_src != dst_neural
                && let Ok(copied) = copy_dlss5_files(&found_src, &dst_neural)
                && copied > 0
            {
                log.push(format!(
                    "Auto-imported {copied} DLSS 5 Neural runtime file(s) -> M0ModMenu\\neural\\"
                ));
            } else {
                log.push("Tip: Click 'Download DLSS 5' below to install official NeuralScreen v2.7.1 (SHA-256 verified)!".into());
            }
        } else {
            log.push("DLSS 5 Neural runtime already ready in M0ModMenu\\neural\\".into());
        }

        let mut install_cfg = BoostConfig::load(&m0_dir, hw);
        let is_v3_amd = is_bogdy_v3_amd_only(&bogdy_dir);
        if !is_v3_amd && hw.is_nvidia && !install_cfg.bogdy_streamline_shield {
            match stage_bogdy_vodka_dlss_fg_runtime(&bogdy_dir) {
                Ok((_, stage_logs)) => log.extend(stage_logs),
                Err(e) => log.push(format!("Note: VODKA Streamline runtime staging skipped ({e})")),
            }
            if install_cfg.dlss5_enabled && install_cfg.dlss5_fg_mult >= 2 {
                install_cfg.dlss5_fg_mult = 0;
                install_cfg.frame_generator_choice = m0_mod_menu::config::FrameGeneratorChoiceMode::Dlss;
                let _ = install_cfg.save(&m0_dir);
                log.push("Cleared DLSS 5 frame_mult -> 0 so native VODKA DLSS FG runs cleanly (no double FG).".into());
            }
        }
        let f10_ini = resolve_bogdy_data_dir().join("7952987A").join("settings.ini");
        if install_cfg.f10_picture_target != m0_mod_menu::config::F10PictureTarget::KeepUserCurrent
            || f10_ini.is_file()
        {
            if let Some(parent) = f10_ini.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            if hw.is_nvidia
                && !install_cfg.bogdy_streamline_shield
                && !(install_cfg.dlss5_enabled && install_cfg.dlss5_fg_mult >= 2)
                && let Ok(txt) = std::fs::read_to_string(&f10_ini)
                && txt.lines().any(|l| l.trim().eq_ignore_ascii_case("frame_generation = off"))
            {
                let promoted = txt.replace("frame_generation = off", "frame_generation = 2x");
                let _ = m0_mod_menu::config::atomic_write_text(&f10_ini, &promoted);
            }
            match injector::sync_bogdy_settings_ini_at(&f10_ini, &install_cfg, hw) {
                Ok(()) => log.push(format!("Synced VIctory Bogdy settings.ini -> {}", f10_ini.display())),
                Err(e) => log.push(format!("Note: settings.ini sync skipped ({e})")),
            }
        }
        if bogdy_dir.join("scripts").join("ENV_AMD.ps1").is_file() {
            match patch_bogdy_env_amd_nvidia(&bogdy_dir, hw, install_cfg.bogdy_streamline_shield) {
                Ok(msg) => log.push(msg),
                Err(e) => log.push(format!("Note: ENV_AMD.ps1 patch skipped ({e})")),
            }
        }
        if hw.is_nvidia && !is_bogdy_dlssnr_present(&bogdy_dir) {
            if let Ok(msg) = bridge_bogdy_dlssnr_from_vodka(&bogdy_dir) {
                log.push(msg);
            }
        }
    } else {
        log.push("F4 Mod Menu Only mode active — skipped Boost tweaks, ENV_AMD.ps1 & settings.ini edits.".into());
    }

    let (saved_hk, hk_msg) = save_hotkeys_to_bogdy(&bogdy_dir, hw, hk)?;
    log.push(hk_msg);

    if hw.is_nvidia && is_bogdy_v3_amd_only(&bogdy_dir) {
        let ver = detect_bogdy_engine_version(&bogdy_dir).unwrap_or_else(|| "3.x".into());
        log.push(format!(
            "WARN: VIctory Bogdy v{ver} is AMD Radeon-only (victory-amd.exe refuses NVIDIA GPUs). Use VODKA / Larp / LMB or VIctory Suspect for NVIDIA!"
        ));
    }

    let cache_dir = resolve_bogdy_cache_dir();
    log.push(format!(
        "Shader Cache preserved intact -> {} (zero shader re-scan!).",
        cache_dir.display()
    ));
    log.push("READY! Click '▶ Direct Play (NV)' to launch instantly with NVIDIA tuning, or '▶ Bogdy App' for official launcher.".into());
    if saved_hk.mod_menu_only {
        log.push(format!(
            "Hotkeys (F4-Only): [{}] GTA VI Trainer & Picture Studio  |  [{}] Waypoint",
            vk_display_name(saved_hk.trainer_vk),
            vk_display_name(saved_hk.waypoint_vk),
        ));
    } else {
        log.push(format!(
            "Hotkeys: [{}] M0 Booster & Picture Studio  |  [{}] GTA VI Trainer  |  [Tab] Switch  |  [{}] Waypoint",
            vk_display_name(saved_hk.open_vk),
            vk_display_name(saved_hk.trainer_vk),
            vk_display_name(saved_hk.waypoint_vk),
        ));
    }
    Ok(log)
}

/// Applies the chosen preset to VIctory Bogdy: updates `<Bogdy>\M0ModMenu\M0Config.ini`, syncs
/// `%LOCALAPPDATA%\VIctoryBogdy\data\7952987A\settings.ini`, and keeps `ENV_AMD.ps1` synced
/// (never touches `options.ini` or invalidates `launcher-prepared.json`).
pub fn apply_preset_to_bogdy(
    raw_path: &Path,
    hw: &HardwareProfile,
    hk: HotkeySettings,
    preset: PresetChoice,
) -> Result<Vec<String>, String> {
    let bogdy_dir = normalize_bogdy_dir(raw_path).ok_or_else(|| {
        format!(
            "Could not find victory-amd.exe inside:\r\n{}",
            raw_path.display()
        )
    })?;
    let is_v3_amd = is_bogdy_v3_amd_only(&bogdy_dir);
    let m0_dir = bogdy_dir.join("M0ModMenu");
    let mut cfg = BoostConfig::load(&m0_dir, hw);
    let keep_shield = cfg.bogdy_streamline_shield;
    if let Some(sp) = preset.to_smart_preset() {
        cfg.apply_preset(sp, hw);
    }
    cfg.bogdy_streamline_shield = keep_shield;
    if is_v3_amd {
        if cfg.upscaler_choice == m0_mod_menu::config::UpscalerChoiceMode::Dlss {
            cfg.upscaler_choice = m0_mod_menu::config::UpscalerChoiceMode::Fsr;
        }
        if cfg.frame_generator_choice == m0_mod_menu::config::FrameGeneratorChoiceMode::Dlss {
            cfg.frame_generator_choice = m0_mod_menu::config::FrameGeneratorChoiceMode::Fsr;
        }
    } else if hw.is_nvidia && !cfg.bogdy_streamline_shield {
        cfg.frame_generator_choice = m0_mod_menu::config::FrameGeneratorChoiceMode::Dlss;
    }
    cfg.open_vk = hk.open_vk;
    cfg.trainer_vk = hk.trainer_vk;
    cfg.waypoint_vk = hk.waypoint_vk;
    cfg.auto_check_updates = hk.auto_check_updates;
    cfg.auto_install_updates = hk.auto_install_updates;
    cfg.language = hk.language;
    cfg.sanitize_guardrails();
    let saved_path = cfg.save(&m0_dir).map_err(|e| {
        format!(
            "Failed to save {}: {e}",
            m0_dir.join("M0Config.ini").display()
        )
    })?;

    let bogdy_flavor = if is_v3_amd { "AMD" } else { "NVIDIA" };
    let mut log = vec![format!(
        "Applied VIctory Bogdy {bogdy_flavor} preset: {} -> {}",
        preset.name(),
        saved_path.display()
    )];

    if preset == PresetChoice::StockClean {
        // Strict 0-M0-Graphics-Intervention: leave Bogdy settings.ini, ENV_AMD.ps1, and OptiScaler.ini untouched!
        log.push("Stock Clean (0 M0 Gfx): left Bogdy settings.ini, ENV_AMD.ps1 & OptiScaler.ini untouched.".into());
        log.push("READY! Click '▶ Direct Play' below to launch with zero M0 graphics overrides.".into());
        return Ok(log);
    }

    let f10_ini = resolve_bogdy_data_dir().join("7952987A").join("settings.ini");
    if cfg.f10_picture_target != m0_mod_menu::config::F10PictureTarget::KeepUserCurrent
        || (preset != PresetChoice::KeepCurrent && f10_ini.is_file())
    {
        if let Some(parent) = f10_ini.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        match injector::sync_bogdy_settings_ini_at(&f10_ini, &cfg, hw) {
            Ok(()) => log.push(format!(
                "Synced VIctory Bogdy {bogdy_flavor} profile ({}) -> {}",
                cfg.f10_picture_target.name(),
                f10_ini.display()
            )),
            Err(e) => log.push(format!("Note: settings.ini sync skipped ({e})")),
        }
    }

    if !is_v3_amd && hw.is_nvidia && !cfg.bogdy_streamline_shield {
        if let Ok((_, stage_logs)) = stage_bogdy_vodka_dlss_fg_runtime(&bogdy_dir) {
            for l in stage_logs {
                log.push(l);
            }
        }
    }
    if hw.is_nvidia && is_v3_amd {
        let ver = detect_bogdy_engine_version(&bogdy_dir).unwrap_or_else(|| "3.x".into());
        log.push(format!(
            "WARN: VIctory Bogdy v{ver} is AMD Radeon-only — NVIDIA GPUs require VODKA / Larp / LMB or VIctory Suspect."
        ));
    }
    if cfg.ultra_rt_visuals {
        log.extend(ensure_or_warn_dlssnr_for_ultra_visuals(&bogdy_dir, hw, true, false));
        let rt_off = find_bogdy_launcher_config()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|txt| json_extract_bool_field(&txt, "ray_tracing"))
            == Some(false);
        if rt_off {
            log.push(
                "Tip: Enable RAY TRACING once in VIctory-Bogdy-Launcher.exe (rebuilds RT shaders) to unlock Hardware RT + Ray Reconstruction on Bogdy."
                    .into(),
            );
        }
    }
    if cfg.ps5_pro_quality && hw.is_under_12gb_vram() {
        log.push(
            "Advisory: PS5 Pro Quality recommends 12 GB+ VRAM; lower textures or switch to Smart Balanced if VRAM spills."
                .into(),
        );
    }
    if hw.needs_amd_rt_local_shadows_low() && !cfg.f10_picture_target.is_series_s() {
        log.push("Applied RX 7000/9000 workaround: rt_local_shadows=low + FSR FG proxy enabled.".into());
    }
    if bogdy_dir.join("scripts").join("ENV_AMD.ps1").is_file() {
        if let Ok(msg) = patch_bogdy_env_amd_nvidia(&bogdy_dir, hw, cfg.bogdy_streamline_shield) {
            log.push(msg);
        }
    }

    let opti_ini = bogdy_dir.join("OptiScaler.ini");
    if opti_ini.is_file() {
        match injector::optimize_optiscaler_v10_ini_at(&opti_ini, &cfg, hw) {
            Ok(msg) => log.push(msg),
            Err(e) => log.push(format!("Note: OptiScaler.ini tune skipped ({e})")),
        }
    }

    log.push("READY! Click '▶ Direct Play (NV)' below to launch immediately with zero shader re-scan.".into());
    Ok(log)
}

/// Cleanly uninstalls M0 Mod Menu from a VIctory Bogdy folder without touching saves or shader cache.
pub fn uninstall_m0_bogdy(raw_path: &Path, purge_config: bool) -> Result<Vec<String>, String> {
    let bogdy_dir = normalize_bogdy_dir(raw_path).ok_or_else(|| {
        format!(
            "Could not find victory-amd.exe inside:\r\n{}",
            raw_path.display()
        )
    })?;

    if is_bogdy_running() {
        return Err(
            "victory-amd.exe / game_scarlett_master.exe is currently running! Close the game first, then click Uninstall again."
                .into(),
        );
    }

    let mut log = uninstall_m0_common(&bogdy_dir, &bogdy_dir, true, purge_config)?;
    if let Some(last) = log.last_mut() {
        *last = "VIctory Bogdy M0 uninstall complete (saves & D: shader cache untouched).".into();
    }
    Ok(log)
}

fn scrub_bogdy_env(cmd: &mut std::process::Command) {
    for (k, _) in std::env::vars_os() {
        let up = k.to_string_lossy().to_ascii_uppercase();
        if up.starts_with("LARP_")
            || up.starts_with("BOGDY_")
            || up.starts_with("VICTORY_")
            || up == "DARNER_HDR"
        {
            cmd.env_remove(&k);
        }
    }
    cmd.env("PATH", ensure_windows_system_path());
}

fn json_extract_bool_field(json: &str, key: &str) -> Option<bool> {
    let needle = format!("\"{key}\"");
    let pos = json.find(&needle)?;
    let rest = &json[pos + needle.len()..];
    let colon = rest.find(':')?;
    let val = rest[colon + 1..].trim_start();
    if val.starts_with("true") {
        Some(true)
    } else if val.starts_with("false") {
        Some(false)
    } else {
        None
    }
}

pub fn json_patch_bool_field(json: &mut String, key: &str, value: bool) -> bool {
    let needle = format!("\"{key}\"");
    let Some(pos) = json.find(&needle) else {
        return false;
    };
    let rest_offset = pos + needle.len();
    let Some(colon_rel) = json[rest_offset..].find(':') else {
        return false;
    };
    let after_colon = rest_offset + colon_rel + 1;
    let ws = json[after_colon..]
        .bytes()
        .take_while(|b| b.is_ascii_whitespace())
        .count();
    let val_start = after_colon + ws;
    let tok = if json[val_start..].starts_with("true") {
        "true"
    } else if json[val_start..].starts_with("false") {
        "false"
    } else {
        return false;
    };
    let replacement = if value { "true" } else { "false" };
    if tok == replacement {
        return false;
    }
    json.replace_range(val_start..val_start + tok.len(), replacement);
    true
}

pub fn is_bogdy_rt_shaders_prepared_in_json(json: &str) -> bool {
    let Some(pos) = json.find("\"rt_prepared\"") else {
        return false;
    };
    let rest = &json[pos + "\"rt_prepared\"".len()..];
    let Some(open_rel) = rest.find('{') else {
        return false;
    };
    let obj = &rest[open_rel + 1..];
    let mut depth = 1usize;
    let mut end_rel = None;
    for (idx, b) in obj.bytes().enumerate() {
        match b {
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    end_rel = Some(idx);
                    break;
                }
            }
            _ => {}
        }
    }
    end_rel.is_some_and(|e| !obj[..e].trim().is_empty())
}

/// Probes `%LOCALAPPDATA%\VIctoryBogdy\launcher\config.json` for `(ray_tracing_on, rt_shaders_prepared)`.
pub fn probe_bogdy_rt_status() -> (bool, bool) {
    let Some(cfg_p) = find_bogdy_launcher_config() else {
        return (false, false);
    };
    let Ok(txt) = std::fs::read_to_string(&cfg_p) else {
        return (false, false);
    };
    let rt_on = json_extract_bool_field(&txt, "ray_tracing").unwrap_or(false);
    let prepared = is_bogdy_rt_shaders_prepared_in_json(&txt);
    (rt_on, prepared)
}

/// Toggles Hardware Ray Tracing in `%LOCALAPPDATA%\VIctoryBogdy\launcher\config.json` and
/// re-syncs `%LOCALAPPDATA%\VIctoryBogdy\data\7952987A\settings.ini` (`ray_tracing`, `ray_reconstruction`,
/// and `[untested]` RT keys).
pub fn set_bogdy_ray_tracing(
    raw_path: &Path,
    hw: &HardwareProfile,
    enabled: bool,
) -> Result<Vec<String>, String> {
    let bogdy_dir = normalize_bogdy_dir(raw_path).ok_or_else(|| {
        format!(
            "Could not find victory-amd.exe inside:\r\n{}",
            raw_path.display()
        )
    })?;
    let mut log = Vec::new();
    let mut prepared = false;
    if let Some(cfg_p) = find_bogdy_launcher_config()
        && let Ok(mut txt) = std::fs::read_to_string(&cfg_p)
    {
        prepared = is_bogdy_rt_shaders_prepared_in_json(&txt);
        let changed = json_patch_bool_field(&mut txt, "ray_tracing", enabled)
            | json_patch_bool_field(&mut txt, "rt_chosen", true);
        if changed {
            m0_mod_menu::config::atomic_write_text(&cfg_p, &txt)
                .map_err(|e| format!("Failed updating {}: {e}", cfg_p.display()))?;
        }
        log.push(format!(
            "Set Bogdy Hardware RT -> {} in {}",
            if enabled { "ON (hardware)" } else { "OFF (fast raster)" },
            cfg_p.display()
        ));
    }

    let f10_ini = resolve_bogdy_data_dir().join("7952987A").join("settings.ini");
    if let Some(parent) = f10_ini.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(existing) = std::fs::read_to_string(&f10_ini) {
        let mut lines: Vec<String> = existing.lines().map(str::to_owned).collect();
        injector::upsert_ini_key(&mut lines, None, "ray_tracing", if enabled { "full" } else { "off" });
        let mut out = lines.join("\n");
        out.push('\n');
        let _ = m0_mod_menu::config::atomic_write_text(&f10_ini, &out);
    }
    let m0_cfg = BoostConfig::load(&bogdy_dir.join("M0ModMenu"), hw);
    let _ = injector::sync_bogdy_settings_ini_at(&f10_ini, &m0_cfg, hw);
    if enabled && !prepared {
        log.push(
            "Note: First launch with Hardware RT ON will build RT shaders in bogdy-cache."
                .into(),
        );
    }
    Ok(log)
}

pub fn probe_bogdy_skip_intro() -> bool {
    find_bogdy_launcher_config()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|txt| json_extract_bool_field(&txt, "skip_intro"))
        .unwrap_or(false)
}

pub fn set_bogdy_skip_intro(enabled: bool) -> Result<String, String> {
    if let Some(cfg_p) = find_bogdy_launcher_config()
        && let Ok(mut txt) = std::fs::read_to_string(&cfg_p)
        && json_patch_bool_field(&mut txt, "skip_intro", enabled)
    {
        m0_mod_menu::config::atomic_write_text(&cfg_p, &txt)
            .map_err(|e| format!("Failed updating {}: {e}", cfg_p.display()))?;
    }
    let f10_ini = resolve_bogdy_data_dir().join("7952987A").join("settings.ini");
    if f10_ini.is_file()
        && let Ok(existing) = std::fs::read_to_string(&f10_ini)
    {
        let mut lines: Vec<String> = existing.lines().map(str::to_owned).collect();
        injector::upsert_ini_key(
            &mut lines,
            Some("picture"),
            "skip_intro",
            if enabled { "on" } else { "off" },
        );
        let mut out = lines.join("\n");
        out.push('\n');
        m0_mod_menu::config::atomic_write_text(&f10_ini, &out)
            .map_err(|e| format!("Failed updating {}: {e}", f10_ini.display()))?;
    }
    Ok(format!(
        "VIctory Bogdy Skip Intro set -> {}",
        if enabled { "ON (VICTORY_SKIP_INTRO=1)" } else { "OFF" }
    ))
}

pub fn load_bogdy_dualsense(bogdy_dir: &Path, hw: &HardwareProfile) -> bool {
    BoostConfig::load(&bogdy_dir.join("M0ModMenu"), hw).ds_triggers
}

pub fn set_bogdy_dualsense(
    raw_path: &Path,
    hw: &HardwareProfile,
    enabled: bool,
) -> Result<String, String> {
    let bogdy_dir = normalize_bogdy_dir(raw_path).ok_or_else(|| {
        format!(
            "Could not find victory-amd.exe inside:\r\n{}",
            raw_path.display()
        )
    })?;
    let m0_dir = bogdy_dir.join("M0ModMenu");
    let mut cfg = BoostConfig::load(&m0_dir, hw);
    cfg.ds_triggers = enabled;
    cfg.save(&m0_dir)
        .map_err(|e| format!("Failed saving {}: {e}", m0_dir.join("M0Config.ini").display()))?;
    Ok(format!(
        "VIctory Bogdy Native DualSense (Haptics/Triggers/Lightbar) -> {}",
        if enabled { "ON" } else { "OFF" }
    ))
}

fn is_multiplayer_mod_entry(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "eagle-eye.dll"
            | "eagle-eye.dll.bak"
            | "eagle-eye"
            | "kerosene"
            | "vimp.asi"
            | "vimp.asi.bak"
            | "vimp.ini"
            | "vimp.ini.bak"
            | "vimp_stream.dll"
            | "vimp_stream.dll.bak"
    ) || lower.starts_with("vimp-")
}

fn mods_dir_contains_multiplayer_mods(mods_dir: &Path) -> bool {
    let Ok(entries) = std::fs::read_dir(mods_dir) else {
        return false;
    };
    entries
        .flatten()
        .any(|e| is_multiplayer_mod_entry(&e.file_name().to_string_lossy()))
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let name = entry.file_name();
        let src_p = entry.path();
        let dst_p = dst.join(name);
        if src_p.is_dir() {
            copy_dir_recursive(&src_p, &dst_p)?;
        } else if src_p.is_file() {
            std::fs::copy(&src_p, &dst_p)?;
        }
    }
    Ok(())
}

/// When `<port_dir>\mods` contains LeonidaMP or VI:MP multiplayer files (`eagle-eye.dll`,
/// `eagle-eye\`, `Kerosene\`, `vimp.asi`, `vimp.ini`, `vimp_stream.dll`, `vimp-*`), mirrors
/// non-multiplayer mods (such as `BogdyMenu.asi` and its `ViceHook.dll`) into
/// `<port_dir>\M0ModMenu\mods-sp` while omitting multiplayer mods and leaving `<port_dir>\mods`
/// untouched so multiplayer launchers continue to work when launched explicitly.
pub fn stage_singleplayer_mods_dir(port_dir: &Path) -> Option<(PathBuf, usize)> {
    let mods_dir = port_dir.join("mods");
    if !mods_dir.is_dir() || !mods_dir_contains_multiplayer_mods(&mods_dir) {
        return None;
    }
    let sp_dir = port_dir.join("M0ModMenu").join("mods-sp");
    let _ = std::fs::remove_dir_all(&sp_dir);
    let _ = std::fs::create_dir_all(&sp_dir);
    let mut kept: Vec<PathBuf> = Vec::new();
    if let Ok(entries) = std::fs::read_dir(&mods_dir) {
        for entry in entries.flatten() {
            let fname = entry.file_name();
            let name = fname.to_string_lossy();
            if is_multiplayer_mod_entry(&name) {
                continue;
            }
            let src_p = entry.path();
            if src_p.is_file()
                && src_p
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("log"))
            {
                continue;
            }
            kept.push(src_p);
        }
    }
    let has_non_mp_asi = kept.iter().any(|p| {
        p.is_file()
            && p.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("asi"))
    });
    let mut non_mp_count = 0usize;
    for src_p in kept {
        let Some(fname) = src_p.file_name() else {
            continue;
        };
        if !has_non_mp_asi && fname.to_string_lossy().eq_ignore_ascii_case("vicehook.dll") {
            continue;
        }
        let dst_p = sp_dir.join(fname);
        if src_p.is_dir() {
            if copy_dir_recursive(&src_p, &dst_p).is_ok() {
                non_mp_count += 1;
            }
        } else if src_p.is_file() && std::fs::copy(&src_p, &dst_p).is_ok() {
            non_mp_count += 1;
        }
    }
    Some((sp_dir, non_mp_count))
}

pub fn is_bogdy_dlssnr_present(bogdy_dir: &Path) -> bool {
    let p = bogdy_dir.join("dlss").join("nvngx_dlssnr.dll");
    p.is_file() && validate_pe64_dll(&p).is_ok()
}

pub fn bridge_bogdy_dlssnr_from_vodka(raw_path: &Path) -> Result<String, String> {
    bridge_bogdy_dlssnr_from_vodka_inner(raw_path, true)
}

fn bridge_bogdy_dlssnr_from_vodka_inner(
    raw_path: &Path,
    allow_host_scan: bool,
) -> Result<String, String> {
    let bogdy_dir = normalize_bogdy_dir(raw_path).ok_or_else(|| {
        format!(
            "Could not find victory-amd.exe inside:\r\n{}",
            raw_path.display()
        )
    })?;
    let dst = bogdy_dir.join("dlss").join("nvngx_dlssnr.dll");
    if dst.is_file() && validate_pe64_dll(&dst).is_ok() {
        return Ok(format!(
            "VODKA nvngx_dlssnr.dll already active -> {}",
            dst.display()
        ));
    }
    let mut candidates: Vec<PathBuf> = vec![bogdy_dir
        .join("M0ModMenu")
        .join("neural")
        .join("nvngx_dlssnr.dll")];
    if allow_host_scan {
        if let Some(nr_dir) =
            neural_engine::resolve_runtime_dir_from(&bogdy_dir.join("M0ModMenu"), &bogdy_dir)
        {
            candidates.push(nr_dir.join("nvngx_dlssnr.dll"));
        }
        if let Some(vodka_dir) = auto_detect_vodka_dir() {
            candidates.push(vodka_dir.join("dlss").join("nvngx_dlssnr.dll"));
            candidates.push(vodka_dir.join("nvngx_dlssnr.dll"));
        }
        if let Some(cfg_p) = find_bogdy_launcher_config()
            && let Ok(txt) = std::fs::read_to_string(&cfg_p)
            && let Some(gd) = json_extract_string_field(&txt, "game_dir")
        {
            let gdp = PathBuf::from(gd.trim());
            candidates.push(gdp.join("Vodka").join("dlss").join("nvngx_dlssnr.dll"));
            candidates.push(gdp.join("vodka").join("dlss").join("nvngx_dlssnr.dll"));
        }
    }
    let Some(src) = candidates
        .into_iter()
        .find(|p| p.is_file() && validate_pe64_dll(p).is_ok())
    else {
        return Err(
            "Could not locate nvngx_dlssnr.dll automatically. Click 'DOWNLOAD DLSS 5' in M0, place nvngx_dlssnr.dll in your Bogdy dlss\\ folder, or install VODKA beside GTA VI."
                .into(),
        );
    };
    if let Some(parent) = dst.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Failed creating {}: {e}", parent.display()))?;
    }
    std::fs::copy(&src, &dst).map_err(|e| {
        format!(
            "Failed copying {} -> {}: {e}",
            src.display(),
            dst.display()
        )
    })?;
    Ok(format!(
        "Bridged VODKA DLSS Neural Rendering ({}) -> {}",
        src.display(),
        dst.display()
    ))
}

pub fn is_dlss5_nr_available_for_mode(raw_path: &Path, is_bogdy: bool, is_vodka: bool) -> bool {
    if is_bogdy {
        let Some(dir) = normalize_bogdy_dir(raw_path) else {
            return false;
        };
        return is_bogdy_dlssnr_present(&dir)
            || dir
                .join("M0ModMenu")
                .join("neural")
                .join("nvngx_dlssnr.dll")
                .is_file()
            || neural_engine::resolve_runtime_dir_from(&dir.join("M0ModMenu"), &dir).is_some();
    }
    if is_vodka {
        let Some(dir) = normalize_vodka_dir(raw_path) else {
            return false;
        };
        return vodka_exe_dir(&dir)
            .join("dlss")
            .join("nvngx_dlssnr.dll")
            .is_file()
            || dir.join("dlss").join("nvngx_dlssnr.dll").is_file()
            || dir
                .join("M0ModMenu")
                .join("neural")
                .join("nvngx_dlssnr.dll")
                .is_file()
            || neural_engine::resolve_runtime_dir_from(&dir.join("M0ModMenu"), &dir).is_some();
    }
    let Some(dir) = normalize_larp_dir(raw_path) else {
        return false;
    };
    neural_engine::resolve_runtime_dir_from(&dir.join("M0ModMenu"), &dir).is_some()
}

pub fn ensure_or_warn_dlssnr_for_ultra_visuals(
    root_dir: &Path,
    hw: &HardwareProfile,
    is_bogdy: bool,
    is_vodka: bool,
) -> Vec<String> {
    ensure_or_warn_dlssnr_for_ultra_visuals_inner(root_dir, hw, is_bogdy, is_vodka, true)
}

fn ensure_or_warn_dlssnr_for_ultra_visuals_inner(
    root_dir: &Path,
    hw: &HardwareProfile,
    is_bogdy: bool,
    is_vodka: bool,
    allow_host_scan: bool,
) -> Vec<String> {
    if !hw.is_nvidia {
        return Vec::new();
    }
    if is_bogdy {
        if is_bogdy_dlssnr_present(root_dir) {
            return Vec::new();
        }
        return match bridge_bogdy_dlssnr_from_vodka_inner(root_dir, allow_host_scan) {
            Ok(msg) => vec![msg],
            Err(_) => vec![
                "WARN: Top-Notch Visuals active (Ultra GI/RT/Mip/HDR), but dlss\\nvngx_dlssnr.dll (DLSS 5 Neural Rendering) is missing — click 'DOWNLOAD DLSS 5' or Settings -> 'Bridge DLSS NR' for the full neural look."
                    .into(),
            ],
        };
    }
    if is_vodka {
        let dst = vodka_exe_dir(root_dir).join("dlss").join("nvngx_dlssnr.dll");
        if dst.is_file() && validate_pe64_dll(&dst).is_ok() {
            return Vec::new();
        }
        let mut cands = vec![root_dir
            .join("M0ModMenu")
            .join("neural")
            .join("nvngx_dlssnr.dll")];
        if allow_host_scan
            && let Some(nr_dir) =
                neural_engine::resolve_runtime_dir_from(&root_dir.join("M0ModMenu"), root_dir)
        {
            cands.push(nr_dir.join("nvngx_dlssnr.dll"));
        }
        if let Some(src) = cands
            .into_iter()
            .find(|p| p.is_file() && validate_pe64_dll(p).is_ok())
        {
            if let Some(parent) = dst.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            if std::fs::copy(&src, &dst).is_ok() {
                return vec![format!("Auto-bridged DLSS 5 Neural Rendering -> {}", dst.display())];
            }
        }
        return vec![
            "WARN: Top-Notch Visuals active (Ultra GI/RT/Mip/HDR), but dlss\\nvngx_dlssnr.dll (DLSS 5 Neural Rendering) is missing — click 'DOWNLOAD DLSS 5' in M0 or VODKA's DLSS downloader for full Neural Rendering."
                .into(),
        ];
    }
    if neural_engine::resolve_runtime_dir_from(&root_dir.join("M0ModMenu"), root_dir).is_some() {
        Vec::new()
    } else {
        vec![
            "WARN: Top-Notch Visuals applied (Ultra RT/Mip/Cinema HDR) — optional DLSS 5 runtime not installed yet; click 'DOWNLOAD DLSS 5' anytime to enable DLSS 5 Neural Rendering."
                .into(),
        ]
    }
}

/// Builds the complete NVIDIA-oriented `BOGDY_*` Direct Play environment for `victory-amd.exe`.
/// Keeps shader cache manifest identity aligned with `launcher\config.json` (`ray_tracing`) so
/// pre-built shaders in `D:\VIctoryBogdy\bogdy-cache` load immediately with zero recompile.
pub fn bogdy_nvidia_direct_launch_env(
    bogdy_dir: &Path,
    hw: &HardwareProfile,
) -> Vec<(&'static str, String)> {
    let is_v3_amd = is_bogdy_v3_amd_only(bogdy_dir);
    let m0_cfg = BoostConfig::load(&bogdy_dir.join("M0ModMenu"), hw);
    let mut envs: Vec<(&'static str, String)> = Vec::new();
    let mut upsert = |k: &'static str, v: String| {
        if let Some(slot) = envs.iter_mut().find(|(ek, _)| *ek == k) {
            slot.1 = v;
        } else {
            envs.push((k, v));
        }
    };
    if m0_cfg.is_stock_clean() {
        // Strict 0-M0-Graphics-Intervention: keep ONLY host runtime/asset paths and bindings.
        upsert("NO_COLOR", "1".into());
        if bogdy_dir.join("fsr").is_dir() {
            upsert("BOGDY_FSR_PATH", bogdy_dir.join("fsr").to_string_lossy().into_owned());
        }
        if !is_v3_amd && bogdy_dir.join("dlss").is_dir() {
            upsert("BOGDY_DLSS_PATH", bogdy_dir.join("dlss").to_string_lossy().into_owned());
        }
        if bogdy_dir.join("xess").is_dir() {
            upsert("BOGDY_XESS_PATH", bogdy_dir.join("xess").to_string_lossy().into_owned());
        }
        if let Some((sp_mods, non_mp_count)) = stage_singleplayer_mods_dir(bogdy_dir) {
            upsert("BOGDY_MODS_DIR", sp_mods.to_string_lossy().into_owned());
            if non_mp_count == 0 {
                upsert("BOGDY_NO_MODS", "1".into());
            }
        } else if bogdy_dir.join("mods").is_dir() {
            upsert("BOGDY_MODS_DIR", bogdy_dir.join("mods").to_string_lossy().into_owned());
        }
        if bogdy_dir.join("bindings.ini").is_file() {
            upsert(
                "BOGDY_MNK_BINDINGS",
                bogdy_dir.join("bindings.ini").to_string_lossy().into_owned(),
            );
        }
        return envs;
    }
    if !is_v3_amd && hw.is_nvidia && !m0_cfg.bogdy_streamline_shield {
        let _ = stage_bogdy_vodka_dlss_fg_runtime(bogdy_dir);
    }
    let base_plan = injector::build_switch_plan(&m0_cfg, hw);
    envs =
        injector::apply_bogdy_nvidia_switch_plan_adjustments_at(&base_plan, &m0_cfg, hw, bogdy_dir);

    let mut upsert = |k: &'static str, v: String| {
        if let Some(slot) = envs.iter_mut().find(|(ek, _)| *ek == k) {
            slot.1 = v;
        } else {
            envs.push((k, v));
        }
    };

    upsert("NO_COLOR", "1".into());
    upsert("BOGDY_PROMPTS", "auto".into());
    upsert("BOGDY_PRELOAD_THREADS", "max".into());
    upsert("BOGDY_LIST_FENCE_EARLY_STALE", "2048".into());
    upsert("BOGDY_LIST_FENCE_RELEASE_BATCH", "4096".into());
    if m0_cfg.ps5_pro_quality {
        upsert("BOGDY_PRESET_PS5", "1".into());
    }

    // Match launcher config.json's `ray_tracing` flag so the built shader cache matches 100%
    let lcfg_txt = find_bogdy_launcher_config()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .unwrap_or_default();
    let rt_on = json_extract_bool_field(&lcfg_txt, "ray_tracing").unwrap_or(false);
    upsert("BOGDY_RT", if rt_on { "hardware" } else { "off" }.into());
    if !rt_on && !is_v3_amd {
        upsert("BOGDY_RR", "off".into());
    }
    if json_extract_bool_field(&lcfg_txt, "skip_intro").unwrap_or(false) {
        upsert("VICTORY_SKIP_INTRO", "1".into());
    }

    // Resolve output resolution from settings.ini or primary display
    let f10_ini = resolve_bogdy_data_dir().join("7952987A").join("settings.ini");
    let ini_res = std::fs::read_to_string(&f10_ini).ok().and_then(|txt| {
        txt.lines().find_map(|line| {
            let t = line.trim();
            if t.starts_with(';') || t.starts_with('#') {
                return None;
            }
            let (k, v) = t.split_once('=')?;
            if !k.trim().eq_ignore_ascii_case("resolution") {
                return None;
            }
            let val = v.split([';', '#']).next()?.trim();
            let (w_s, h_s) = val.split_once('x').or_else(|| val.split_once('X'))?;
            let w = w_s.trim().parse::<u32>().ok()?;
            let h = h_s.trim().parse::<u32>().ok()?;
            (w >= 1280 && h >= 720).then(|| format!("{w}x{h}"))
        })
    });
    let res = ini_res.or_else(|| {
        (hw.display_w >= 1280 && hw.display_h >= 720)
            .then(|| format!("{}x{}", hw.display_w, hw.display_h))
    });
    if let Some(r) = res {
        upsert("BOGDY_RESOLUTION", r);
    }

    if bogdy_dir.join("fsr").is_dir() {
        upsert("BOGDY_FSR_PATH", bogdy_dir.join("fsr").to_string_lossy().into_owned());
    }
    if !is_v3_amd && bogdy_dir.join("dlss").is_dir() {
        upsert("BOGDY_DLSS_PATH", bogdy_dir.join("dlss").to_string_lossy().into_owned());
    }
    if bogdy_dir.join("xess").is_dir() {
        upsert("BOGDY_XESS_PATH", bogdy_dir.join("xess").to_string_lossy().into_owned());
    }
    if let Some((sp_mods, non_mp_count)) = stage_singleplayer_mods_dir(bogdy_dir) {
        upsert("BOGDY_MODS_DIR", sp_mods.to_string_lossy().into_owned());
        if non_mp_count == 0 {
            upsert("BOGDY_NO_MODS", "1".into());
        }
    } else if bogdy_dir.join("mods").is_dir() {
        upsert("BOGDY_MODS_DIR", bogdy_dir.join("mods").to_string_lossy().into_owned());
    }
    if bogdy_dir.join("bindings.ini").is_file() {
        upsert(
            "BOGDY_MNK_BINDINGS",
            bogdy_dir.join("bindings.ini").to_string_lossy().into_owned(),
        );
    }
    if is_v3_amd {
        // v3.1.1 Deluxe: emit verified new switches and strip switches removed from engine-switches.txt
        upsert("BOGDY_SETTINGS_SINGLE_SOURCE", "1".into());
        upsert("BOGDY_CORE_V3", "1".into());
        let fps_mode = match m0_cfg.fps_cap {
            0 => "unlimited",
            1..=30 => "30",
            31..=40 => "40",
            41..=60 => "60",
            _ => "120",
        };
        upsert("BOGDY_FPS_MODE", fps_mode.into());
        upsert(
            "BOGDY_FG_VRAM_RESERVE_MB",
            if hw.vram_mb > 0 && hw.vram_mb <= 10_240 { "512" } else { "1024" }.into(),
        );
        upsert(
            "BOGDY_TEXTURE_DETAIL",
            if hw.is_under_12gb_vram() { "1 level down" } else { "max" }.into(),
        );
        envs.retain(|(k, _)| {
            !matches!(
                *k,
                "BOGDY_STREAMLINE_DIR"
                    | "BOGDY_DLSS_PATH"
                    | "BOGDY_RR"
                    | "BOGDY_SHARPENER"
                    | "BOGDY_MFG_STREAMLINE_MOST"
            )
        });
    }
    if !rt_on {
        envs.retain(|(k, _)| *k != "BOGDY_RR_PREWARM_SR");
    }
    envs
}

/// Launches VIctory Bogdy either via **Direct Play (NV)** (`victory-amd.exe run ... --execute --console ...`,
/// bypassing the official launcher's shader re-scan check) or via **VIctory-Bogdy-Launcher.exe**.
#[cfg(windows)]
pub fn launch_bogdy_game(
    raw_path: &Path,
    open_official_launcher: bool,
    series_s: bool,
) -> Result<String, String> {
    let bogdy_dir = normalize_bogdy_dir(raw_path).ok_or_else(|| {
        format!(
            "Select a valid VIctory Bogdy folder first (missing victory-amd.exe in {}).",
            raw_path.display()
        )
    })?;
    if is_bogdy_running() {
        return Err(
            "victory-amd.exe is already running! Close the active game window before launching again."
                .into(),
        );
    }

    let launcher_exe = find_bogdy_launcher_exe(&bogdy_dir);
    if open_official_launcher {
        if let Some(ref l_exe) = launcher_exe {
            remove_zone_identifier(l_exe);
            launch_local_executable(l_exe)?;
            return Ok(format!(
                "Launched VIctory Bogdy Official Launcher ({})!",
                l_exe.display()
            ));
        }
        return Err(format!(
            "VIctory-Bogdy-Launcher.exe not found near {}. Use '▶ Direct Play (NV)' instead!",
            bogdy_dir.display()
        ));
    }

    let bogdy_exe = bogdy_dir.join("victory-amd.exe");
    let Some(game_dir) = resolve_bogdy_game_dir(&bogdy_dir) else {
        if let Some(ref l_exe) = launcher_exe {
            remove_zone_identifier(l_exe);
            launch_local_executable(l_exe)?;
            return Ok("Opened VIctory Bogdy Launcher (set your GTA VI game folder once for Direct Play!).".into());
        }
        return Err(
            "Could not locate game_scarlett_master.exe (check %LOCALAPPDATA%\\VIctoryBogdy\\launcher\\config.json)."
                .into(),
        );
    };

    let data_dir = resolve_bogdy_data_dir();
    let cache_dir = resolve_bogdy_cache_dir();
    let _ = std::fs::create_dir_all(&data_dir);
    let _ = std::fs::create_dir_all(&cache_dir);

    let console = if series_s { "series-s" } else { "series-x" };

    use std::os::windows::process::CommandExt;
    use std::process::Stdio;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;

    let logs_dir = std::env::var_os("LOCALAPPDATA")
        .map(|l| PathBuf::from(l).join("VIctoryBogdy").join("amd-preload-v1").join("logs"))
        .unwrap_or_else(|| bogdy_dir.join("logs"));
    let _ = std::fs::create_dir_all(&logs_dir);
    let log_path = logs_dir.join("m0-direct-play.log");
    let (stdout_io, stderr_io, logged_to_file) = match std::fs::File::create(&log_path) {
        Ok(out_f) => match out_f.try_clone() {
            Ok(err_f) => (Stdio::from(out_f), Stdio::from(err_f), true),
            Err(_) => (Stdio::from(out_f), Stdio::null(), true),
        },
        Err(_) => (Stdio::null(), Stdio::null(), false),
    };

    remove_zone_identifier(&bogdy_exe);
    let mut cmd = std::process::Command::new(&bogdy_exe);
    cmd.arg("run")
        .arg(game_dir.join("game_scarlett_master.exe"))
        .arg("--execute")
        .arg("--console")
        .arg(console)
        .arg("--")
        .arg("-skipToIIS")
        .current_dir(&bogdy_dir)
        .stdin(Stdio::null())
        .stdout(stdout_io)
        .stderr(stderr_io)
        .creation_flags(CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP);

    scrub_bogdy_env(&mut cmd);
    cmd.env("BOGDY_GAME_DIR", &game_dir);
    cmd.env("BOGDY_DATA_DIR", &data_dir);
    cmd.env("BOGDY_CACHE_DIR", &cache_dir);

    let mut hw = HardwareProfile::detect_basic();
    hw.probe_dxgi_now();
    if hw.is_nvidia && is_bogdy_v3_amd_only(&bogdy_dir) {
        let ver = detect_bogdy_engine_version(&bogdy_dir).unwrap_or_else(|| "3.x".into());
        return Err(format!(
            "VIctory Bogdy v{ver} is AMD Radeon-only — victory-amd.exe refuses NVIDIA GPUs. Switch to VODKA, Larp, LMB, or VIctory Suspect on NVIDIA!"
        ));
    }
    for (k, v) in bogdy_nvidia_direct_launch_env(&bogdy_dir, &hw) {
        cmd.env(k, v);
    }

    cmd.spawn()
        .map_err(|e| format!("Failed to launch {}: {e}", bogdy_exe.display()))?;
    let label = if series_s { "Series S" } else { "Series X" };
    let shield_tag = if load_bogdy_streamline_shield(&bogdy_dir, &hw) {
        "Streamline Shield ON"
    } else {
        "VODKA DLSS FG"
    };
    if logged_to_file {
        Ok(format!(
            "Launched VIctory Bogdy Direct Play ({label}, {shield_tag}) — log: {}",
            log_path.display()
        ))
    } else {
        Ok(format!(
            "Launched VIctory Bogdy Direct Play ({label}, {shield_tag})!"
        ))
    }
}

#[cfg(not(windows))]
pub fn launch_bogdy_game(
    _raw_path: &Path,
    _open_official_launcher: bool,
    _series_s: bool,
) -> Result<String, String> {
    Err("Direct VIctory Bogdy launch is supported on Windows only.".into())
}

// ============================================================================
// Native larp-more-better (LMB v0.8.1) Launcher Engine
// (`larp-launcher.exe`, `lmb.toml`, `bin\larp.exe` / `bin\larp-znver5.exe`, `mods\M0ModMenu.dll`)
// ============================================================================

#[derive(Clone, Debug)]
pub struct LmbStatus {
    pub profile: String,
    pub rr_raw: bool,
    pub rt_crisp: bool,
    pub fg_mult: String,
    pub cache_dir: String,
    pub nvprofile_ok: Option<bool>,
}

impl Default for LmbStatus {
    fn default() -> Self {
        Self {
            profile: "ps5_pro".into(),
            rr_raw: false,
            rt_crisp: false,
            fg_mult: "off".into(),
            cache_dir: String::new(),
            nvprofile_ok: None,
        }
    }
}

/// Returns `true` when `lmb_dir` uses the LMB v0.9+ ("Moonshot" / native runtime) layout
/// (or any future LMB root that omits legacy `bin\larp.exe` / `bin\larp-znver5.exe`).
pub fn is_lmb_moonshot(lmb_dir: &Path) -> bool {
    if lmb_dir.join("tools").join("larp_runtime.dll").is_file()
        || lmb_dir
            .join("tools")
            .join("larp_runtime_znver5.dll")
            .is_file()
        || lmb_dir.join("tools").join("larp_hal.dll").is_file()
    {
        return true;
    }
    let manifest_path = lmb_dir.join("release-manifest.json");
    if let Ok(meta) = std::fs::metadata(&manifest_path)
        && meta.is_file()
        && meta.len() <= 256 * 1024
        && let Ok(txt) = std::fs::read_to_string(&manifest_path)
    {
        let low = txt.to_ascii_lowercase();
        if low.contains("moonshot") || low.contains("larp_runtime") || low.contains("larp-abi-") {
            return true;
        }
    }
    m0_mod_menu::injector::is_lmb_root(lmb_dir)
        && !lmb_dir.join("bin").join("larp.exe").is_file()
        && !lmb_dir.join("bin").join("larp-znver5.exe").is_file()
}

/// Returns `true` only for legacy LMB v0.8.x installs that still ship `bin\larp.exe nv-profile`.
/// In-place v0.8->v0.9 upgraded folders with `tools\larp_runtime.dll` return `false`.
pub fn lmb_supports_legacy_nvprofile(lmb_dir: &Path) -> bool {
    !is_lmb_moonshot(lmb_dir) && lmb_dir.join("bin").join("larp.exe").is_file()
}

fn cache_dir_sort_key(name: &str) -> (u32, String) {
    let low = name.to_ascii_lowercase();
    let suffix = low.strip_prefix("cache-").unwrap_or(&low);
    let mut num = 0u32;
    let mut cur = 0u32;
    let mut in_digits = false;
    for ch in suffix.chars() {
        if let Some(d) = ch.to_digit(10) {
            cur = cur.saturating_mul(10).saturating_add(d);
            in_digits = true;
        } else if in_digits {
            num = cur;
            break;
        }
    }
    if in_digits && num == 0 {
        num = cur;
    }
    (num, low)
}

/// Dynamically resolves the active LMB shader cache directory (`[meta] cache_dir`, newest
/// `cache-*` dir like `cache-v09`/`cache-v10`/`cache-v08`, `cache`, or Moonshot `packs`).
pub fn resolve_lmb_cache_dir(lmb_dir: &Path, toml_txt: &str) -> PathBuf {
    if let Some(val) = read_lmb_toml_val(toml_txt, "meta", "cache_dir") {
        let trimmed = val.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }
    if let Ok(rd) = std::fs::read_dir(lmb_dir) {
        let mut best: Option<((u32, String), PathBuf)> = None;
        for entry in rd.flatten().take(64) {
            let p = entry.path();
            if !p.is_dir() {
                continue;
            }
            let Some(name) = p.file_name().and_then(|s| s.to_str()) else {
                continue;
            };
            if name.to_ascii_lowercase().starts_with("cache-") {
                let key = cache_dir_sort_key(name);
                if best.as_ref().is_none_or(|(bk, _)| key > *bk) {
                    best = Some((key, p));
                }
            }
        }
        if let Some((_, best_dir)) = best {
            return best_dir;
        }
    }
    let plain_cache = lmb_dir.join("cache");
    if plain_cache.is_dir() {
        return plain_cache;
    }
    let moonshot = is_lmb_moonshot(lmb_dir);
    let packs = lmb_dir.join("packs");
    if moonshot && packs.is_dir() {
        return packs;
    }
    if moonshot {
        plain_cache
    } else {
        lmb_dir.join("cache-v08")
    }
}

/// Validates and normalizes a `larp-more-better` (LMB) folder path.
/// Accepts legacy v0.8 (`bin\larp*.exe`), v0.9+ Moonshot (`larp-launcher.exe`, `tools\larp_runtime.dll`,
/// root `larp.exe`), subdirs (`bin\`, `bin\streamline\`, `tools\`, `mods\`), or a parent folder
/// containing `LarpMoreBetter\`, `larp-more-better\`, or `LMB\`.
pub fn normalize_lmb_dir(raw: &Path) -> Option<PathBuf> {
    let trimmed = raw
        .to_string_lossy()
        .trim()
        .trim_matches('"')
        .trim_end_matches(['\\', '/'])
        .to_owned();
    if trimmed.is_empty() {
        return None;
    }
    let p = PathBuf::from(trimmed);
    let mut cands = vec![p.clone()];
    if let Some(parent) = p.parent() {
        cands.push(parent.to_path_buf());
        if let Some(grandparent) = parent.parent() {
            cands.push(grandparent.to_path_buf());
        }
    }
    cands.push(p.join("LarpMoreBetter"));
    cands.push(p.join("larp-more-better"));
    cands.push(p.join("LMB"));
    for cand in cands {
        let has_marker = cand.join("bin").join("larp.exe").is_file()
            || cand.join("bin").join("larp-znver5.exe").is_file()
            || cand.join("larp.exe").is_file()
            || cand.join("larp-launcher.exe").is_file()
            || is_lmb_moonshot(&cand);
        if has_marker && m0_mod_menu::injector::is_lmb_root(&cand) {
            return Some(cand);
        }
    }
    // Handle double-extracted release ZIP wrapper folders (e.g. Desktop\larp-more-better\LarpMoreBetter-v0.9.1\).
    if let Ok(rd) = std::fs::read_dir(&p) {
        for entry in rd.flatten().take(32) {
            let child = entry.path();
            if !child.is_dir() {
                continue;
            }
            let low = entry.file_name().to_string_lossy().to_ascii_lowercase();
            if low.contains("larpmorebetter")
                || low.contains("larp-more-better")
                || low.contains("lmb")
                || low.contains("larp")
            {
                let has_marker = child.join("bin").join("larp.exe").is_file()
                    || child.join("bin").join("larp-znver5.exe").is_file()
                    || child.join("larp.exe").is_file()
                    || child.join("larp-launcher.exe").is_file()
                    || is_lmb_moonshot(&child);
                if has_marker && m0_mod_menu::injector::is_lmb_root(&child) {
                    return Some(child);
                }
            }
        }
    }
    None
}

/// Auto-detects an existing `larp-more-better` installation on disk.
pub fn auto_detect_lmb_dir() -> Option<PathBuf> {
    let mut cands = Vec::new();
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        cands.push(dir.to_path_buf());
        if let Some(p1) = dir.parent() {
            cands.push(p1.to_path_buf());
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        cands.push(cwd.clone());
        cands.push(cwd.join("LarpMoreBetter"));
        cands.push(cwd.join("larp-more-better"));
    }
    cands.push(PathBuf::from(r"D:\GTA VI v1.0.2.1\LarpMoreBetter"));
    if let Some(vd) = auto_detect_vodka_dir()
        && let Some(parent) = vd.parent()
    {
        cands.push(parent.join("LarpMoreBetter"));
        cands.push(parent.join("larp-more-better"));
    }
    if let Some(ld) = auto_detect_larp_dir()
        && let Some(parent) = ld.parent()
    {
        cands.push(parent.join("LarpMoreBetter"));
        cands.push(parent.join("larp-more-better"));
    }
    if let Some(profile) = std::env::var_os("USERPROFILE") {
        let up = PathBuf::from(profile);
        for base in [up.join("Desktop"), up.join("Downloads")] {
            cands.push(base.join("LarpMoreBetter"));
            cands.push(base.join("larp-more-better"));
            cands.push(base.join("LMB"));
            if let Ok(entries) = std::fs::read_dir(&base) {
                for entry in entries.flatten().take(48) {
                    let p = entry.path();
                    if !p.is_dir() {
                        continue;
                    }
                    let low = entry.file_name().to_string_lossy().to_ascii_lowercase();
                    if low.contains("larpmorebetter")
                        || low.contains("larp-more-better")
                        || low.starts_with("lmb")
                    {
                        cands.push(p);
                    }
                }
            }
        }
    }
    for c in cands {
        if let Some(found) = normalize_lmb_dir(&c) {
            return Some(found);
        }
    }
    for drive in ['C', 'D', 'E', 'F'] {
        let root = PathBuf::from(format!("{drive}:\\"));
        let Ok(entries) = std::fs::read_dir(&root) else {
            continue;
        };
        for entry in entries.flatten().take(48) {
            let p = entry.path();
            if !p.is_dir() {
                continue;
            }
            let name = p
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_ascii_lowercase();
            if name.contains("larpmorebetter") || name.contains("larp-more-better") || name == "lmb"
            {
                if let Some(found) = normalize_lmb_dir(&p) {
                    return Some(found);
                }
            }
            if let Ok(sub) = std::fs::read_dir(&p) {
                for se in sub.flatten().take(32) {
                    let sp = se.path();
                    if !sp.is_dir() {
                        continue;
                    }
                    let sname = sp
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_ascii_lowercase();
                    if (sname.contains("larpmorebetter")
                        || sname.contains("larp-more-better")
                        || sname == "lmb")
                        && let Some(found) = normalize_lmb_dir(&sp)
                    {
                        return Some(found);
                    }
                }
            }
        }
    }
    None
}

/// Returns true if an LMB game process (`larp.exe`, `larp-znver5.exe`, `lmb.exe`, `game_scarlett_master.exe`) is running.
#[inline]
pub fn is_lmb_running() -> bool {
    is_larp_running()
}

/// Returns true when M0 Mod Menu is installed inside `<LMB>\mods\M0ModMenu.dll`.
#[inline]
pub fn is_m0_installed_lmb(lmb_dir: &Path) -> bool {
    lmb_dir.join("mods").join("M0ModMenu.dll").is_file()
}

fn strip_toml_comment(raw: &str) -> &str {
    let mut in_sq = false;
    let mut in_dq = false;
    for (i, ch) in raw.char_indices() {
        match ch {
            '\'' if !in_dq => in_sq = !in_sq,
            '"' if !in_sq => in_dq = !in_dq,
            '#' if !in_sq && !in_dq => return &raw[..i],
            _ => {}
        }
    }
    raw
}

/// Reads a scalar value from `[section] key = ...` in `lmb.toml`, trimming quotes and comments.
pub fn read_lmb_toml_val(txt: &str, section: &str, key: &str) -> Option<String> {
    let mut cur_sec = String::new();
    for line in txt.lines() {
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        if t.starts_with('[') && t.ends_with(']') && !t.starts_with("[[") {
            cur_sec = t[1..t.len() - 1].trim().to_ascii_lowercase();
            continue;
        }
        if cur_sec == section.to_ascii_lowercase()
            && let Some((k, v)) = t.split_once('=')
            && k.trim().eq_ignore_ascii_case(key)
        {
            let clean = strip_toml_comment(v).trim();
            let unq = if (clean.starts_with('"') && clean.ends_with('"') && clean.len() >= 2)
                || (clean.starts_with('\'') && clean.ends_with('\'') && clean.len() >= 2)
            {
                &clean[1..clean.len() - 1]
            } else {
                clean
            };
            return Some(unq.to_owned());
        }
    }
    None
}

/// Losslessly updates or inserts `(section, key, toml_value_literal)` entries inside `lmb.toml`,
/// preserving existing comments, `[controls]`, `[overrides]`, `game_dir`, `cache_dir`, and `card_budget`.
pub fn upsert_lmb_toml_entries(txt: &str, updates: &[(&str, &str, String)]) -> String {
    let mut lines: Vec<String> = if txt.is_empty() {
        Vec::new()
    } else {
        txt.lines().map(|l| l.to_owned()).collect()
    };
    let mut applied = vec![false; updates.len()];

    // Pass 1: replace existing keys in place within their matching section.
    let mut cur_sec = String::new();
    for line in &mut lines {
        let t = line.trim();
        if t.starts_with('[') && t.ends_with(']') && !t.starts_with("[[") {
            cur_sec = t[1..t.len() - 1].trim().to_ascii_lowercase();
            continue;
        }
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        let mut replacement: Option<String> = None;
        if let Some((k, _)) = t.split_once('=') {
            let kt = k.trim();
            for (idx, &(sec, key, ref val)) in updates.iter().enumerate() {
                if !applied[idx]
                    && cur_sec == sec.to_ascii_lowercase()
                    && kt.eq_ignore_ascii_case(key)
                {
                    replacement = Some(format!("{key} = {val}"));
                    applied[idx] = true;
                    break;
                }
            }
        }
        if let Some(new_line) = replacement {
            *line = new_line;
        }
    }

    // Pass 2: insert missing keys at the end of their section (or append new section).
    let mut section_order: Vec<String> = Vec::new();
    for (idx, &(sec, _, _)) in updates.iter().enumerate() {
        if !applied[idx] {
            let low = sec.to_ascii_lowercase();
            if !section_order.contains(&low) {
                section_order.push(low);
            }
        }
    }
    for sec_low in section_order {
        let mut to_insert = Vec::new();
        let mut sec_header = sec_low.clone();
        for (idx, &(sec, key, ref val)) in updates.iter().enumerate() {
            if !applied[idx] && sec.to_ascii_lowercase() == sec_low {
                sec_header = sec.to_owned();
                to_insert.push(format!("{key} = {val}"));
                applied[idx] = true;
            }
        }
        if to_insert.is_empty() {
            continue;
        }
        // Locate header for sec_low
        let mut header_idx = None;
        for (i, l) in lines.iter().enumerate() {
            let t = l.trim();
            if t.starts_with('[')
                && t.ends_with(']')
                && !t.starts_with("[[")
                && t[1..t.len() - 1].trim().eq_ignore_ascii_case(&sec_low)
            {
                header_idx = Some(i);
                break;
            }
        }
        if let Some(hi) = header_idx {
            let mut ins_at = lines.len();
            for (i, l) in lines.iter().enumerate().skip(hi + 1) {
                let t = l.trim();
                if t.starts_with('[') && t.ends_with(']') && !t.starts_with("[[") {
                    ins_at = i;
                    while ins_at > hi + 1 && lines[ins_at - 1].trim().is_empty() {
                        ins_at -= 1;
                    }
                    break;
                }
            }
            for (offset, row) in to_insert.into_iter().enumerate() {
                lines.insert(ins_at + offset, row);
            }
        } else {
            if !lines.is_empty() && !lines.last().is_some_and(|l| l.trim().is_empty()) {
                lines.push(String::new());
            }
            lines.push(format!("[{sec_header}]"));
            lines.extend(to_insert);
        }
    }

    let mut out = lines.join("\n");
    if !out.ends_with('\n') {
        out.push('\n');
    }
    out
}

fn toml_single_quoted_path(p: &Path) -> String {
    format!("'{}'", p.display().to_string().replace('\'', "''"))
}

fn lmb_choose_exe(lmb_dir: &Path) -> PathBuf {
    let root_exe = lmb_dir.join("larp.exe");
    if is_lmb_moonshot(lmb_dir) && root_exe.is_file() {
        return root_exe;
    }
    let default_exe = lmb_dir.join("bin").join("larp.exe");
    let zen5_exe = lmb_dir.join("bin").join("larp-znver5.exe");
    if !zen5_exe.is_file() || !default_exe.is_file() {
        return if default_exe.is_file() {
            default_exe
        } else if zen5_exe.is_file() {
            zen5_exe
        } else {
            root_exe
        };
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        if let Ok(out) = std::process::Command::new(&default_exe)
            .arg("cpu-variant")
            .current_dir(lmb_dir)
            .creation_flags(CREATE_NO_WINDOW)
            .output()
        {
            let txt = String::from_utf8_lossy(&out.stdout).to_ascii_lowercase();
            if txt.contains("znver5") {
                return zen5_exe;
            }
        }
    }
    default_exe
}

/// Probes `bin\larp.exe nv-profile` (read-only, hidden window) for NVIDIA shader heap size.
/// Returns `None` on LMB v0.9+ (Moonshot/Native) where the launcher owns NVIDIA cache setup.
pub fn probe_lmb_nvprofile_status(lmb_dir: &Path) -> Option<bool> {
    if !lmb_supports_legacy_nvprofile(lmb_dir) {
        return None;
    }
    let exe = lmb_dir.join("bin").join("larp.exe");
    if !exe.is_file() {
        return None;
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let out = std::process::Command::new(&exe)
            .arg("nv-profile")
            .current_dir(lmb_dir)
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .ok()?;
        let combined = format!(
            "{}\n{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        if combined.contains("2048 MiB")
            || combined.contains("1024 MiB")
            || combined.contains("0x80000000")
            || combined.contains("0x40000000")
        {
            Some(true)
        } else if out.status.success() {
            Some(false)
        } else {
            None
        }
    }
    #[cfg(not(windows))]
    {
        let _ = exe;
        None
    }
}

/// Reads current `lmb.toml` settings and (optionally) probes NVIDIA shader heap status.
pub fn read_lmb_status(lmb_dir: &Path, check_nv: bool) -> LmbStatus {
    let toml_path = lmb_dir.join("lmb.toml");
    let txt = std::fs::read_to_string(&toml_path).unwrap_or_default();
    let profile = read_lmb_toml_val(&txt, "meta", "profile").unwrap_or_else(|| "ps5_pro".into());
    let rr_raw = read_lmb_toml_val(&txt, "graphics", "rr_raw")
        .is_some_and(|v| matches!(v.to_ascii_lowercase().as_str(), "true" | "1" | "on" | "yes"));
    let rt_crisp = read_lmb_toml_val(&txt, "graphics", "rt_ultra")
        .is_some_and(|v| v.eq_ignore_ascii_case("crisp"));
    let fg_mult =
        read_lmb_toml_val(&txt, "graphics", "fg_multiplier").unwrap_or_else(|| "off".into());
    let cache_dir = resolve_lmb_cache_dir(lmb_dir, &txt)
        .display()
        .to_string();
    let nvprofile_ok = if check_nv {
        probe_lmb_nvprofile_status(lmb_dir)
    } else {
        None
    };
    LmbStatus {
        profile,
        rr_raw,
        rt_crisp,
        fg_mult,
        cache_dir,
        nvprofile_ok,
    }
}

/// Loads saved preset from `<LMB>\M0ModMenu\M0Config.ini`, falling back to `[meta] profile` in `lmb.toml`.
pub fn load_preset_from_lmb(lmb_dir: &Path, hw: &HardwareProfile) -> PresetChoice {
    let m0_dir = lmb_dir.join("M0ModMenu");
    if m0_dir.join("M0Config.ini").is_file() {
        let cfg = BoostConfig::load(&m0_dir, hw);
        let mapped = PresetChoice::from_active_profile(cfg.active_profile);
        if mapped != PresetChoice::KeepCurrent {
            return mapped.clamp_for_hw(hw);
        }
    }
    let txt = std::fs::read_to_string(lmb_dir.join("lmb.toml")).unwrap_or_default();
    let prof = read_lmb_toml_val(&txt, "meta", "profile").unwrap_or_default();
    match prof.trim().to_ascii_lowercase().as_str() {
        "ps5_pro" => PresetChoice::Ps5ProQuality,
        "high_end_pc" => PresetChoice::MaxVisualsRt,
        "series_s" => PresetChoice::MaxFpsSeriesS,
        "low_spec_8gb" => PresetChoice::LowVramSafe,
        "series_x" => PresetChoice::SeriesXBalanced,
        _ => PresetChoice::SmartBalanced,
    }
    .clamp_for_hw(hw)
}

const LMB_V081_PS5_PRO_RAW: &[(&str, &str)] = &[
    ("lighting_quality", "high"),
    ("particle_quality", "high"),
    ("subsurface_scatter_quality", "high"),
    ("tessellation", "high"),
    ("texture_quality", "high"),
    ("async_compute_enabled", "off"),
    ("damage_models_enabled", "on"),
    ("decal_quality", "high"),
    ("decoration_resolution_shift", "0"),
    ("deepsurface_quality", "high"),
    ("fur_display_quality", "high"),
    ("hair_gpu_memory_budget", "high"),
    ("hair_simulation_quality", "high"),
    ("max_tex_upgrades_per_frame", "20"),
    ("texture_streaming_quality", "high"),
    ("ped_max_texture_quality", "ultra"),
    ("ped_prop_max_texture_quality", "ultra"),
    ("pom_quality", "high"),
    ("shadow_alpha_shadow_quality", "high"),
    ("shadow_alpha_tinted_shadows", "on"),
    ("shadow_grass_shadows", "high"),
    ("shadow_long_shadows", "on"),
    ("shadow_particle_shadows", "on"),
    ("vehicle_max_texture_quality", "ultra"),
    ("vehicle_hd_count", "2"),
    ("volumetrics_lighting_quality", "medium"),
    ("volumetrics_raymarch_resolution_unclamped", "on"),
    ("water_lighting_quality", "high"),
    ("water_simulation_quality", "high"),
    ("water_surface_wave_sim_quality", "high"),
    ("weapon_max_texture_quality", "high"),
    ("map_msaa", "on"),
    ("vrs_enabled", "off"),
    ("timecycle_quality", "medium"),
    ("bvh_quality", "ultra"),
    ("rt_directional_shadows", "low"),
    ("rt_lod_light_shadows", "on"),
    ("rt_dynamic_shadows", "on"),
    ("global_illumination_quality", "high"),
    ("mirror_quality", "high"),
    ("directional_screen_space_shadow_quality", "2"),
];

const LMB_V081_HIGH_END_RAW: &[(&str, &str)] = &[
    ("lighting_quality", "ultra"),
    ("particle_quality", "ultra"),
    ("subsurface_scatter_quality", "ultra"),
    ("tessellation", "ultra"),
    ("texture_quality", "ultra"),
    ("async_compute_enabled", "off"),
    ("damage_models_enabled", "on"),
    ("decal_quality", "ultra"),
    ("decoration_resolution_shift", "0"),
    ("deepsurface_quality", "high"),
    ("fur_display_quality", "ultra"),
    ("hair_gpu_memory_budget", "ultra"),
    ("hair_simulation_quality", "ultra"),
    ("tex_lod_scale_global", "4"),
    ("tex_lod_scale_mat_high", "1"),
    ("tex_lod_scale_mat_med", "2"),
    ("tex_lod_scale_mat_low", "2"),
    ("tex_lod_scale_buildings", "2"),
    ("tex_lod_scale_objects", "2"),
    ("tex_lod_scale_hd", "4"),
    ("tex_lod_scale_orphan_hd", "4"),
    ("tex_lod_scale_lod", "8"),
    ("tex_lod_scale_slod1", "16"),
    ("tex_lod_scale_slod2", "32"),
    ("tex_lod_scale_slod3", "64"),
    ("tex_lod_scale_slod4", "128"),
    ("small_cull_threshold", "4"),
    ("max_tex_upgrades_per_frame", "40"),
    ("texture_streaming_quality", "ultra"),
    ("ped_max_texture_quality", "ultra"),
    ("ped_prop_max_texture_quality", "ultra"),
    ("pom_quality", "ultra"),
    ("shadow_alpha_shadow_quality", "high"),
    ("shadow_alpha_tinted_shadows", "on"),
    ("shadow_grass_shadows", "ultra"),
    ("shadow_long_shadows", "on"),
    ("shadow_particle_shadows", "on"),
    ("ssro_sample_count", "8"),
    ("vehicle_lod_bias", "-0.5"),
    ("vehicle_max_texture_quality", "ultra"),
    ("vehicle_hd_count", "8"),
    ("volumetrics_lighting_quality", "ultra"),
    ("volumetrics_raymarch_resolution_unclamped", "on"),
    ("water_lighting_quality", "ultra"),
    ("water_simulation_quality", "ultra"),
    ("water_surface_wave_sim_quality", "ultra"),
    ("water_tessellation_quality", "ultra"),
    ("weapon_max_texture_quality", "ultra"),
    ("map_msaa", "on"),
    ("vrs_enabled", "off"),
    ("timecycle_quality", "ultra"),
    ("manual_mip_bias", "0"),
    ("bvh_quality", "ultra+"),
    ("rt_directional_shadows", "low"),
    ("rt_lod_light_shadows", "on"),
    ("rt_dynamic_shadows", "on"),
    ("global_illumination_quality", "high"),
    ("mirror_quality", "ultra"),
    ("directional_screen_space_shadow_quality", "3"),
];

/// Applies a preset to `<LMB>\M0ModMenu\M0Config.ini` and losslessly updates `<LMB>\lmb.toml`
/// matching `larp-more-better v0.8.1` (never creates `options.ini`, preserves user paths & overrides).
/// Primary quality keys (`directional_shadow_quality`, `local_shadow_quality`, `soft_shadows`,
/// `reflection_quality`, `volumetrics_quality`, `water_quality`, `lod_scale`) live strictly in
/// `[graphics]` so LMB's shared-layout parser never moves keys or drops `[raw_block]` duplicates.
/// Shadow/GI/lighting tiers are kept at Xbox Series S retail (`"default"`) to eliminate
/// sun-facing surface flickering observed when forcing below-retail `low` shadow/GI tiers.
const LMB_V081_MAX_FPS_RAW: &[(&str, &str)] = &[
    ("particle_quality", "low"),
    ("subsurface_scatter_quality", "low"),
    ("tessellation", "low"),
    ("texture_quality", "medium"),
    ("decal_quality", "low"),
    ("deepsurface_quality", "low"),
    ("fur_display_quality", "low"),
    ("hair_gpu_memory_budget", "low"),
    ("hair_simulation_quality", "low"),
    ("max_tex_upgrades_per_frame", "5"),
    ("texture_streaming_quality", "low"),
    ("ped_max_texture_quality", "medium"),
    ("ped_prop_max_texture_quality", "low"),
    ("pom_quality", "low"),
    ("vehicle_max_texture_quality", "medium"),
    ("vehicle_hd_count", "0"),
    ("vehicle_lod_bias", "0.5"),
    ("grass_lod", "0.25"),
    ("small_cull_threshold", "4"),
    ("tree_quality", "low"),
    ("imposter_quality", "low"),
    ("volumetrics_raymarch_resolution_unclamped", "off"),
    ("water_simulation_quality", "low"),
    ("water_surface_wave_sim_quality", "low"),
    ("water_tessellation_quality", "low"),
    ("water_reflection_ssr", "off"),
    ("weapon_max_texture_quality", "low"),
    ("map_msaa", "off"),
    ("vrs_enabled", "off"),
    ("mirror_quality", "low"),
    ("directional_screen_space_shadow_quality", "0"),
];

/// Removes an entire `[section]` (header + body until the next `[...]`) from a TOML string.
fn strip_lmb_toml_section(txt: &str, section: &str) -> String {
    let sec_low = section.to_ascii_lowercase();
    let mut out: Vec<&str> = Vec::new();
    let mut skipping = false;
    for line in txt.lines() {
        let t = line.trim();
        if t.starts_with('[') && t.ends_with(']') && !t.starts_with("[[") {
            let name = t[1..t.len() - 1].trim().to_ascii_lowercase();
            skipping = name == sec_low;
            if skipping {
                continue;
            }
        }
        if !skipping {
            out.push(line);
        }
    }
    let mut joined = out.join("\n");
    if !joined.is_empty() && !joined.ends_with('\n') {
        joined.push('\n');
    }
    joined
}

pub fn apply_preset_to_lmb(
    raw_path: &Path,
    hw: &HardwareProfile,
    hk: HotkeySettings,
    preset: PresetChoice,
) -> Result<Vec<String>, String> {
    let lmb_dir = normalize_lmb_dir(raw_path).ok_or_else(|| {
        format!(
            "Could not find a valid larp-more-better install inside:\r\n{}",
            raw_path.display()
        )
    })?;
    let m0_dir = lmb_dir.join("M0ModMenu");
    let mut cfg = BoostConfig::load(&m0_dir, hw);
    if let Some(sp) = preset.to_smart_preset() {
        cfg.apply_preset(sp, hw);
    }
    cfg.open_vk = hk.open_vk;
    cfg.trainer_vk = hk.trainer_vk;
    cfg.waypoint_vk = hk.waypoint_vk;
    cfg.open_pad = hk.open_pad;
    cfg.trainer_pad = hk.trainer_pad;
    cfg.waypoint_pad = hk.waypoint_pad;
    cfg.auto_check_updates = hk.auto_check_updates;
    cfg.auto_install_updates = hk.auto_install_updates;
    cfg.mod_menu_only = true;
    cfg.language = hk.language;
    cfg.sanitize_guardrails();
    let saved_cfg = cfg
        .save(&m0_dir)
        .map_err(|e| format!("Failed to save {}: {e}", m0_dir.join("M0Config.ini").display()))?;

    if preset == PresetChoice::KeepCurrent {
        return Ok(vec![
            format!("Kept current LMB preset -> {}", saved_cfg.display()),
            "Preserved existing lmb.toml & [overrides] untouched.".into(),
        ]);
    }

    let toml_path = lmb_dir.join("lmb.toml");
    let existing = std::fs::read_to_string(&toml_path).unwrap_or_default();

    if preset == PresetChoice::StockClean {
        // Strict 0-M0-Graphics-Intervention on LMB: remove M0's [raw_block] overrides and reset
        // meta/graphics to neutral stock values without deleting user paths or [overrides].
        let base_toml = strip_lmb_toml_section(&existing, "raw_block");
        let stock_updates: Vec<(&str, &str, String)> = vec![
            ("meta", "console", "\"series-x\"".into()),
            ("meta", "profile", "\"series_x\"".into()),
            ("graphics", "upscaler_mode", "\"default\"".into()),
            ("graphics", "dlss_preset", "\"default\"".into()),
            ("graphics", "ray_reconstruction", "false".into()),
            ("graphics", "rr_mode", "\"default\"".into()),
            ("graphics", "rr_raw", "false".into()),
            ("graphics", "rr_rt_blend", "\"off\"".into()),
            ("graphics", "rt_ultra", "\"off\"".into()),
            ("graphics", "rt_gi_ultra", "false".into()),
            ("graphics", "fg_multiplier", "\"off\"".into()),
            ("graphics", "latency_mode", "\"off\"".into()),
            ("graphics", "low_memory", "\"auto\"".into()),
            ("graphics", "vram_limit", "\"off\"".into()),
            ("graphics", "stream_budget", "0".into()),
            ("graphics", "directional_shadow_quality", "\"default\"".into()),
            ("graphics", "local_shadow_quality", "\"default\"".into()),
            ("graphics", "soft_shadows", "\"default\"".into()),
            ("graphics", "reflection_quality", "\"default\"".into()),
            ("graphics", "volumetrics_quality", "\"default\"".into()),
            ("graphics", "water_quality", "\"default\"".into()),
            ("graphics", "view_distance", "1.0".into()),
            ("graphics", "lod_scale", "\"default\"".into()),
        ];
        let mut updates = stock_updates;
        if read_lmb_toml_val(&base_toml, "meta", "launcher_preset").is_some() {
            updates.push(("meta", "launcher_preset", "\"series_x\"".into()));
        }
        let updated = upsert_lmb_toml_entries(&base_toml, &updates);
        m0_mod_menu::config::atomic_write_text(&toml_path, &updated)
            .map_err(|e| format!("Failed to write {}: {e}", toml_path.display()))?;
        return Ok(vec![
            format!("Reset to Stock Clean (0 M0 Gfx) -> {}", saved_cfg.display()),
            "Stripped [raw_block] overrides & reset lmb.toml graphics to defaults (paths & [overrides] preserved).".into(),
        ]);
    }

    let upscaler = if hw.is_nvidia { "\"dlss\"" } else { "\"fsr\"" };
    let max_fps_mode = if hw.display_res_tier() >= 2160 {
        "ultra performance"
    } else {
        "performance"
    };
    let is_rtx50 = hw.supports_dlss_mfg() || hw.gpu_name.to_ascii_lowercase().contains("rtx 50");
    let max_fps_fg = if hw.is_low_refresh_panel() {
        "off"
    } else if is_rtx50 && hw.display_hz >= 144 && hw.vram_mb >= 10_000 {
        "3x"
    } else {
        "2x"
    };
    let (profile, console, mode, rr, rr_raw, rt_ultra, fg_mult, latency, low_mem, vram_lim, stream_bud, raw_table): (
        &str, &str, &str, bool, bool, &str, &str, &str, &str, &str, i64, &[(&str, &str)],
    ) = match preset {
        PresetChoice::Ps5ProQuality => (
            "ps5_pro",
            "series-x",
            "balanced",
            hw.is_nvidia,
            hw.is_nvidia,
            "crisp",
            "2x",
            if hw.is_nvidia { "reflex_boost" } else { "off" },
            "auto",
            "off",
            0,
            LMB_V081_PS5_PRO_RAW,
        ),
        PresetChoice::MaxVisualsRt | PresetChoice::MaxRtSeriesX2k => (
            "high_end_pc",
            "series-x",
            "quality",
            hw.is_nvidia,
            hw.is_nvidia,
            "crisp",
            "2x",
            if hw.is_nvidia { "reflex_boost" } else { "off" },
            "auto",
            "off",
            0,
            LMB_V081_HIGH_END_RAW,
        ),
        PresetChoice::MaxRtSeriesX4k => (
            "high_end_pc",
            "series-x",
            "balanced",
            hw.is_nvidia,
            hw.is_nvidia,
            "crisp",
            "3x",
            if hw.is_nvidia { "reflex_boost" } else { "off" },
            "auto",
            "off",
            0,
            LMB_V081_HIGH_END_RAW,
        ),
        PresetChoice::SmartBalanced => {
            if hw.vram_mb >= 11_500 {
                (
                    "ps5_pro",
                    "series-x",
                    "balanced",
                    hw.is_nvidia,
                    hw.is_nvidia,
                    "crisp",
                    "2x",
                    if hw.is_nvidia { "reflex_boost" } else { "off" },
                    "auto",
                    "off",
                    0,
                    LMB_V081_PS5_PRO_RAW,
                )
            } else {
                (
                    "series_x",
                    "series-x",
                    "quality",
                    false,
                    false,
                    "off",
                    "2x",
                    if hw.is_nvidia { "reflex_boost" } else { "off" },
                    "auto",
                    "off",
                    0,
                    &[],
                )
            }
        }
        PresetChoice::SeriesXBalanced => (
            "series_x",
            "series-x",
            "balanced",
            false,
            false,
            "off",
            "2x",
            if hw.is_nvidia { "reflex_boost" } else { "off" },
            "auto",
            "off",
            0,
            &[],
        ),
        PresetChoice::MaxRtSeriesS2k => (
            "series_s",
            "series-s",
            "quality",
            hw.is_nvidia,
            hw.is_nvidia,
            "crisp",
            "2x",
            if hw.is_nvidia { "reflex_boost" } else { "off" },
            "auto",
            "off",
            0,
            LMB_V081_PS5_PRO_RAW,
        ),
        PresetChoice::MaxRtSeriesS4k => (
            "series_s",
            "series-s",
            "balanced",
            hw.is_nvidia,
            hw.is_nvidia,
            "crisp",
            "3x",
            if hw.is_nvidia { "reflex_boost" } else { "off" },
            "auto",
            "off",
            0,
            LMB_V081_PS5_PRO_RAW,
        ),
        PresetChoice::MaxFpsSeriesS => (
            "series_s",
            "series-s",
            max_fps_mode,
            false,
            false,
            "off",
            max_fps_fg,
            if hw.is_nvidia { "reflex_boost" } else { "off" },
            "auto",
            "off",
            0,
            LMB_V081_MAX_FPS_RAW,
        ),
        PresetChoice::LowVramSafe => (
            "low_spec_8gb",
            "series-s",
            max_fps_mode,
            false,
            false,
            "off",
            "2x",
            if hw.is_nvidia { "reflex_boost" } else { "off" },
            "on",
            "85",
            3600,
            LMB_V081_MAX_FPS_RAW,
        ),
        PresetChoice::Dlss5Neural => (
            "ps5_pro",
            "series-x",
            "balanced",
            hw.is_nvidia,
            hw.is_nvidia,
            "crisp",
            "off",
            if hw.is_nvidia { "reflex" } else { "off" },
            "auto",
            "off",
            0,
            LMB_V081_PS5_PRO_RAW,
        ),
        PresetChoice::StockClean | PresetChoice::KeepCurrent => (
            "series_x",
            "series-x",
            "quality",
            false,
            false,
            "off",
            "off",
            "off",
            "auto",
            "off",
            0,
            &[],
        ),
    };

    let (dir_sh, loc_sh, soft_sh, refl_q, vol_q, water_q, hair_tile_sh, view_dist, lod_sc, dlss_pre): (
        &str, &str, &str, &str, &str, &str, bool, &str, &str, &str,
    ) = match preset {
        // Keep Xbox Series S retail shadow/GI/volumetrics/water floor ("default") so sun-facing
        // surfaces never flicker, while aggressively slashing CPU draw calls via view_distance + lod_scale.
        PresetChoice::MaxFpsSeriesS | PresetChoice::LowVramSafe => (
            "default", "default", "default", "default", "default", "default", true, "0.65", "0.5", "k",
        ),
        PresetChoice::SeriesXBalanced => (
            "medium", "medium", "medium", "medium", "medium", "medium", true, "1.0", "default", "default",
        ),
        PresetChoice::SmartBalanced if hw.vram_mb < 11_500 => (
            "medium", "medium", "medium", "medium", "medium", "medium", true, "1.0", "default", "default",
        ),
        PresetChoice::Ps5ProQuality
        | PresetChoice::SmartBalanced
        | PresetChoice::MaxRtSeriesS2k
        | PresetChoice::MaxRtSeriesS4k
        | PresetChoice::Dlss5Neural => (
            "high", "medium", "high", "high", "high", "high", true, "1.0", "default", "default",
        ),
        PresetChoice::MaxVisualsRt | PresetChoice::MaxRtSeriesX2k | PresetChoice::MaxRtSeriesX4k => (
            "ultra", "ultra", "ultra", "ultra", "ultra", "high", true, "1.0", "default", "default",
        ),
        PresetChoice::StockClean | PresetChoice::KeepCurrent => (
            "default", "default", "default", "default", "default", "default", true, "1.0", "default", "default",
        ),
    };

    let mut updates: Vec<(&str, &str, String)> = vec![
        ("meta", "schema_version", "1".into()),
        ("meta", "console", format!("\"{console}\"")),
        ("meta", "profile", format!("\"{profile}\"")),
        ("graphics", "upscaler", upscaler.into()),
        ("graphics", "upscaler_mode", format!("\"{mode}\"")),
        ("graphics", "dlss_preset", format!("\"{dlss_pre}\"")),
        ("graphics", "ray_reconstruction", rr.to_string()),
        ("graphics", "rr_mode", "\"default\"".into()),
        ("graphics", "rr_raw", rr_raw.to_string()),
        ("graphics", "rr_rt_blend", "\"off\"".into()),
        ("graphics", "rt_ultra", format!("\"{rt_ultra}\"")),
        ("graphics", "rt_gi_ultra", "false".into()),
        ("graphics", "directional_shadow_quality", format!("\"{dir_sh}\"")),
        ("graphics", "local_shadow_quality", format!("\"{loc_sh}\"")),
        ("graphics", "soft_shadows", format!("\"{soft_sh}\"")),
        ("graphics", "reflection_quality", format!("\"{refl_q}\"")),
        ("graphics", "volumetrics_quality", format!("\"{vol_q}\"")),
        ("graphics", "water_quality", format!("\"{water_q}\"")),
        ("graphics", "tree_tessellation", "false".into()),
        ("graphics", "hair_tile_shadows", hair_tile_sh.to_string()),
        ("graphics", "view_distance", view_dist.into()),
        ("graphics", "lod_scale", format!("\"{lod_sc}\"")),
        ("graphics", "aniso_16", "true".into()),
        ("graphics", "weather_fix", "true".into()),
        ("graphics", "rain_fix", "true".into()),
        ("graphics", "water_disturber_order", "true".into()),
        ("graphics", "fg_backend", "\"auto\"".into()),
        ("graphics", "fg_multiplier", format!("\"{fg_mult}\"")),
        ("graphics", "fg_camera", "\"projection\"".into()),
        ("graphics", "latency_mode", format!("\"{latency}\"")),
        ("graphics", "low_memory", format!("\"{low_mem}\"")),
        ("graphics", "ui_half", "\"default\"".into()),
        ("graphics", "vram_limit", format!("\"{vram_lim}\"")),
        ("graphics", "stream_budget", stream_bud.to_string()),
    ];
    if read_lmb_toml_val(&existing, "meta", "launcher_preset").is_some() {
        updates.push(("meta", "launcher_preset", format!("\"{profile}\"")));
    }

    if read_lmb_toml_val(&existing, "meta", "game_dir").is_none_or(|s| s.trim().is_empty())
        && let Some(parent) = lmb_dir.parent()
        && parent.join("game_scarlett_master.exe").is_file()
    {
        updates.push(("meta", "game_dir", toml_single_quoted_path(parent)));
    }
    if !is_lmb_moonshot(&lmb_dir)
        && read_lmb_toml_val(&existing, "meta", "cache_dir").is_none_or(|s| s.trim().is_empty())
    {
        let resolved_cache = resolve_lmb_cache_dir(&lmb_dir, &existing);
        updates.push((
            "meta",
            "cache_dir",
            toml_single_quoted_path(&resolved_cache),
        ));
    }
    for &(k, v) in raw_table {
        updates.push(("raw_block", k, format!("\"{v}\"")));
    }

    // Strip any stale [raw_block] from an earlier heavier preset (e.g. tex_lod_scale_global = "4"
    // or bvh_quality = "ultra+") before writing the new preset's raw_block cleanly!
    let base_toml = strip_lmb_toml_section(&existing, "raw_block");
    let updated = upsert_lmb_toml_entries(&base_toml, &updates);
    m0_mod_menu::config::atomic_write_text(&toml_path, &updated)
        .map_err(|e| format!("Failed to write {}: {e}", toml_path.display()))?;

    Ok(vec![
        format!("Applied preset: {} -> {}", preset.name(), saved_cfg.display()),
        format!(
            "Synced lmb.toml (profile={profile}, rr_raw={rr_raw}, rt_ultra={rt_ultra}, fg={fg_mult}) — user paths & [overrides] preserved!"
        ),
        "READY! Click '▶ Direct Play' to boot immediately, or '▶ LMB App' to open larp-launcher.exe."
            .into(),
    ])
}

/// Saves hotkeys, language & update settings into `<LMB>\M0ModMenu\M0Config.ini` (keeps `mod_menu_only = true`).
pub fn save_hotkeys_to_lmb(
    raw_path: &Path,
    hw: &HardwareProfile,
    mut hk: HotkeySettings,
) -> Result<(HotkeySettings, String), String> {
    let lmb_dir = normalize_lmb_dir(raw_path).ok_or_else(|| {
        format!(
            "Could not find a valid larp-more-better install inside:\r\n{}",
            raw_path.display()
        )
    })?;
    hk.mod_menu_only = true;
    let m0_dir = lmb_dir.join("M0ModMenu");
    let mut cfg = BoostConfig::load(&m0_dir, hw);
    cfg.open_vk = hk.open_vk;
    cfg.trainer_vk = hk.trainer_vk;
    cfg.waypoint_vk = hk.waypoint_vk;
    cfg.open_pad = hk.open_pad;
    cfg.trainer_pad = hk.trainer_pad;
    cfg.waypoint_pad = hk.waypoint_pad;
    cfg.auto_check_updates = hk.auto_check_updates;
    cfg.auto_install_updates = hk.auto_install_updates;
    cfg.mod_menu_only = true;
    cfg.language = hk.language;
    cfg.sanitize_guardrails();
    let saved_path = cfg.save(&m0_dir).map_err(|e| {
        format!("Failed to save {}: {e}", m0_dir.join("M0Config.ini").display())
    })?;
    let sanitized = HotkeySettings {
        open_vk: cfg.open_vk,
        trainer_vk: cfg.trainer_vk,
        waypoint_vk: cfg.waypoint_vk,
        open_pad: cfg.open_pad,
        trainer_pad: cfg.trainer_pad,
        waypoint_pad: cfg.waypoint_pad,
        auto_check_updates: cfg.auto_check_updates,
        auto_install_updates: cfg.auto_install_updates,
        mod_menu_only: true,
        language: cfg.language,
    };
    let summary = format!(
        "Saved LMB settings -> {}  (Mode=LMB F4-Only | Lang={} | Trainer=[{}] | Waypoint=[{}])",
        saved_path.display(),
        sanitized.language.ini_val(),
        vk_display_name(sanitized.trainer_vk),
        vk_display_name(sanitized.waypoint_vk),
    );
    Ok((sanitized, summary))
}

/// Installs LMB-native M0 Mod Menu (`mods\M0ModMenu.dll` + `M0ModMenu\trainer\`) without touching
/// `bin\dxgi.dll`, root `dxgi.dll`, or creating `options.ini`, then optionally syncs `lmb.toml` for the chosen preset.
/// Self-contained so fresh LMB v0.9+ (Moonshot) and future layouts without `bin\larp.exe` install cleanly.
pub fn install_m0_lmb(
    raw_path: &Path,
    hw: &HardwareProfile,
    mut hk: HotkeySettings,
    preset: PresetChoice,
) -> Result<Vec<String>, String> {
    let lmb_dir = normalize_lmb_dir(raw_path).ok_or_else(|| {
        format!(
            "Could not find a valid larp-more-better install inside:\r\n{}\r\n(expected larp-launcher.exe, tools\\larp_runtime.dll, larp.exe, or bin\\larp.exe)",
            raw_path.display()
        )
    })?;
    if is_lmb_running() {
        return Err(
            "larp.exe / game_scarlett_master.exe is currently running! Close the game first, then click Install again."
                .into(),
        );
    }

    let moonshot = is_lmb_moonshot(&lmb_dir);
    let mut log = vec![if moonshot {
        "larp-more-better (LMB Moonshot/Native v0.9+) detected — installing crash-free mods\\M0ModMenu.dll in [F4] Trainer + Live Picture Studio mode!".into()
    } else {
        "larp-more-better (LMB) detected — installing crash-free mods\\M0ModMenu.dll in [F4] Trainer + Live Picture Studio mode!".into()
    }];

    // Clean any conflicting M0 proxy dxgi.dll left in bin\ or root (restoring dxgi_chain.dll if present).
    for (label, dir) in [("bin\\", lmb_dir.join("bin")), ("", lmb_dir.clone())] {
        let dst_dll = dir.join("dxgi.dll");
        let chain_dll = dir.join("dxgi_chain.dll");
        if dst_dll.is_file() && is_m0_proxy_dll(&dst_dll) {
            if chain_dll.is_file() {
                let _ = remove_or_retire_locked_file(&dst_dll, &format!("conflicting M0 {label}dxgi.dll"));
                let _ = std::fs::rename(&chain_dll, &dst_dll);
                log.push(format!("Restored {label}dxgi_chain.dll -> {label}dxgi.dll"));
            } else {
                let _ = remove_or_retire_locked_file(&dst_dll, &format!("conflicting M0 {label}dxgi.dll"))?;
                log.push(format!(
                    "Removed conflicting M0 {label}dxgi.dll (LMB owns dxgi.dll + mods\\ loader)"
                ));
            }
        }
        let _ = m0_mod_menu::updater::cleanup_stale_old_files(&dir, "dxgi.dll");
    }

    hk.mod_menu_only = true;
    log.extend(install_m0_mods_only_port(&lmb_dir, "LMB", hw, hk, true)?);

    // Migrate standalone protagonist-swap.ini and disable duplicate standalone DLL (already merged into M0!).
    let mods_dir = lmb_dir.join("mods");
    let trainer_dir = lmb_dir.join("M0ModMenu").join("trainer");
    let old_ps_ini = mods_dir.join("protagonist-swap.ini");
    let new_ps_ini = trainer_dir.join("protagonist-swap.ini");
    if old_ps_ini.is_file() && !new_ps_ini.is_file() {
        let _ = std::fs::copy(&old_ps_ini, &new_ps_ini);
        log.push(
            "Migrated mods\\protagonist-swap.ini -> M0ModMenu\\trainer\\protagonist-swap.ini"
                .into(),
        );
    }
    let old_ps_dll = mods_dir.join("protagonist-swap.dll");
    let disabled_ps_dll = mods_dir.join("protagonist-swap.dll.disabled-by-m0");
    if old_ps_dll.is_file() {
        let _ = std::fs::rename(&old_ps_dll, &disabled_ps_dll);
        log.push(
            "Disabled standalone mods\\protagonist-swap.dll (merged natively into M0)".into(),
        );
    }

    if preset != PresetChoice::KeepCurrent {
        log.extend(apply_preset_to_lmb(&lmb_dir, hw, hk, preset)?);
    }
    Ok(log)
}

/// Cleanly removes `mods\M0ModMenu.dll` (and `M0ModMenu\` if `purge_config`), leaving LMB files intact.
pub fn uninstall_m0_lmb(raw_path: &Path, purge_config: bool) -> Result<Vec<String>, String> {
    let lmb_dir = normalize_lmb_dir(raw_path).ok_or_else(|| {
        format!(
            "Could not find a valid larp-more-better install inside:\r\n{}",
            raw_path.display()
        )
    })?;
    if is_lmb_running() {
        return Err(
            "larp.exe / game_scarlett_master.exe is currently running! Close the game first, then click Uninstall again."
                .into(),
        );
    }
    let mut log = uninstall_m0_common(&lmb_dir, &lmb_dir.join("bin"), false, purge_config)?;
    let root_dxgi = lmb_dir.join("dxgi.dll");
    let root_chain = lmb_dir.join("dxgi_chain.dll");
    if root_dxgi.is_file() && is_m0_proxy_dll(&root_dxgi) {
        if root_chain.is_file() {
            let _ = remove_or_retire_locked_file(&root_dxgi, "root M0 dxgi.dll");
            let _ = std::fs::rename(&root_chain, &root_dxgi);
            log.push("Restored root dxgi_chain.dll -> dxgi.dll".into());
        } else {
            let _ = remove_or_retire_locked_file(&root_dxgi, "root M0 dxgi.dll")?;
            log.push("Removed root M0 dxgi.dll".into());
        }
    }
    if let Some(last) = log.last_mut() {
        *last = "LMB M0 uninstall complete (lmb.toml, saves & shader cache untouched).".into();
    }
    Ok(log)
}

/// Toggles Beer RR (Raw Reflections) `[graphics] rr_raw` in `lmb.toml` (enabling Crisp RT + RR when ON).
pub fn toggle_lmb_rr_raw(raw_path: &Path) -> Result<(bool, String), String> {
    let lmb_dir = normalize_lmb_dir(raw_path)
        .ok_or_else(|| "Select a valid LarpMoreBetter folder on Dashboard first.".to_owned())?;
    let toml_path = lmb_dir.join("lmb.toml");
    let txt = std::fs::read_to_string(&toml_path).unwrap_or_default();
    let cur = read_lmb_toml_val(&txt, "graphics", "rr_raw")
        .is_some_and(|v| matches!(v.to_ascii_lowercase().as_str(), "true" | "1" | "on" | "yes"));
    let next = !cur;
    let mut updates = vec![("graphics", "rr_raw", next.to_string())];
    if next {
        updates.push(("graphics", "rt_ultra", "\"crisp\"".into()));
        updates.push(("graphics", "ray_reconstruction", "true".into()));
    }
    let updated = upsert_lmb_toml_entries(&txt, &updates);
    m0_mod_menu::config::atomic_write_text(&toml_path, &updated)
        .map_err(|e| format!("Failed to update {}: {e}", toml_path.display()))?;
    let msg = if next {
        "Beer RR (Raw Reflections) ON + Crisp RT + DLSS RR enabled in lmb.toml.".into()
    } else {
        "Beer RR (Raw Reflections) OFF in lmb.toml.".into()
    };
    Ok((next, msg))
}

/// Cycles Frame Generation multiplier (`off` -> `2x` -> `3x` -> `4x` -> `off`) in `lmb.toml`.
pub fn cycle_lmb_fg_mult(raw_path: &Path) -> Result<(String, String), String> {
    let lmb_dir = normalize_lmb_dir(raw_path)
        .ok_or_else(|| "Select a valid LarpMoreBetter folder on Dashboard first.".to_owned())?;
    let toml_path = lmb_dir.join("lmb.toml");
    let txt = std::fs::read_to_string(&toml_path).unwrap_or_default();
    let cur = read_lmb_toml_val(&txt, "graphics", "fg_multiplier")
        .unwrap_or_else(|| "off".into())
        .to_ascii_lowercase();
    let next = match cur.as_str() {
        "off" | "1x" | "" => "2x",
        "2x" => "3x",
        "3x" => "4x",
        _ => "off",
    };
    let updated = upsert_lmb_toml_entries(
        &txt,
        &[("graphics", "fg_multiplier", format!("\"{next}\""))],
    );
    m0_mod_menu::config::atomic_write_text(&toml_path, &updated)
        .map_err(|e| format!("Failed to update {}: {e}", toml_path.display()))?;
    Ok((
        next.into(),
        format!("LMB Frame Generation multiplier set to {next} in lmb.toml."),
    ))
}

/// Launches `bin\larp.exe nv-profile --mb <2048|1024>` elevated via UAC on legacy LMB v0.8.x.
/// On LMB v0.9+ (Moonshot/Native), returns a clean informational `Ok(...)` since the launcher manages it.
pub fn run_lmb_nv_profile_fix(raw_path: &Path, hw: &HardwareProfile) -> Result<String, String> {
    let lmb_dir = normalize_lmb_dir(raw_path)
        .ok_or_else(|| "Select a valid LarpMoreBetter folder on Dashboard first.".to_owned())?;
    if !lmb_supports_legacy_nvprofile(&lmb_dir) {
        return Ok(
            "LMB v0.9+ (Moonshot/Native) manages NVIDIA shader cache natively via larp-launcher.exe — legacy bin\\larp.exe nv-profile is no longer required."
                .into(),
        );
    }
    let exe = lmb_dir.join("bin").join("larp.exe");
    if !exe.is_file() {
        return Err(format!("Missing {}", exe.display()));
    }
    let mb = if hw.vram_mb >= 11_500 || hw.vram_mb == 0 {
        2048
    } else {
        1024
    };
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        use std::process::Stdio;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let ps = format!(
            "Start-Process -FilePath '{}' -ArgumentList 'nv-profile','--mb','{mb}' -WorkingDirectory '{}' -Verb RunAs",
            exe.display().to_string().replace('\'', "''"),
            lmb_dir.display().to_string().replace('\'', "''"),
        );
        std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &ps])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("Failed launching elevated LMB nv-profile: {e}"))?;
        Ok(format!(
            "Launched elevated NVIDIA Shader Heap fix (bin\\larp.exe nv-profile --mb {mb}) — accept UAC prompt!"
        ))
    }
    #[cfg(not(windows))]
    {
        let _ = mb;
        Err("Elevated nv-profile fix is supported on Windows only.".into())
    }
}

/// Opens the configured LMB shader cache directory (`cache-v08`) in Windows Explorer.
pub fn open_lmb_cache_dir(raw_path: &Path) -> Result<String, String> {
    let lmb_dir = normalize_lmb_dir(raw_path)
        .ok_or_else(|| "Select a valid LarpMoreBetter folder on Dashboard first.".to_owned())?;
    let status = read_lmb_status(&lmb_dir, false);
    let dir = PathBuf::from(&status.cache_dir);
    let _ = std::fs::create_dir_all(&dir);
    launch_local_executable(&dir)
}

/// Launches `larp-more-better` (v0.9+ Moonshot via `larp-launcher.exe --play` / root `larp.exe`,
/// or legacy v0.8.x via `bin\larp.exe run ... --execute --config lmb.toml`) or opens `larp-launcher.exe`.
#[cfg(windows)]
pub fn launch_lmb_game(raw_path: &Path, direct_play: bool) -> Result<String, String> {
    let lmb_dir = normalize_lmb_dir(raw_path).ok_or_else(|| {
        format!(
            "Select a valid LarpMoreBetter folder first (expected larp-launcher.exe, tools\\larp_runtime.dll, larp.exe, or bin\\larp.exe in {}).",
            raw_path.display()
        )
    })?;
    if is_lmb_running() {
        return Err(
            "larp.exe / game_scarlett_master.exe is already running! Close the active game window before launching again."
                .into(),
        );
    }
    if !direct_play {
        let launcher = lmb_dir.join("larp-launcher.exe");
        if !launcher.is_file() {
            return Err(format!(
                "larp-launcher.exe not found inside {}. Use '▶ Direct Play' instead.",
                lmb_dir.display()
            ));
        }
        remove_zone_identifier(&launcher);
        launch_local_executable(&launcher)?;
        return Ok(format!(
            "Launched official larp-more-better launcher ({})!",
            launcher.display()
        ));
    }

    if is_lmb_moonshot(&lmb_dir) {
        use std::os::windows::process::CommandExt;
        use std::process::Stdio;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;

        let launcher = lmb_dir.join("larp-launcher.exe");
        let root_exe = lmb_dir.join("larp.exe");
        if launcher.is_file() && root_exe.is_file() {
            remove_zone_identifier(&launcher);
            remove_zone_identifier(&root_exe);
            let mut cmd = std::process::Command::new(&launcher);
            cmd.arg("--play")
                .current_dir(&lmb_dir)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .creation_flags(CREATE_NEW_PROCESS_GROUP);
            scrub_larp_env(&mut cmd);
            cmd.spawn()
                .map_err(|e| format!("Failed to launch {}: {e}", launcher.display()))?;
            return Ok(
                "Launched larp-more-better Moonshot Direct Play (larp-launcher.exe --play)!".into(),
            );
        } else if root_exe.is_file() {
            remove_zone_identifier(&root_exe);
            let mut cmd = std::process::Command::new(&root_exe);
            cmd.current_dir(&lmb_dir)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .creation_flags(CREATE_NEW_PROCESS_GROUP);
            scrub_larp_env(&mut cmd);
            cmd.spawn()
                .map_err(|e| format!("Failed to launch {}: {e}", root_exe.display()))?;
            return Ok(format!(
                "Launched larp-more-better Moonshot runtime ({})!",
                root_exe.display()
            ));
        } else if launcher.is_file() {
            remove_zone_identifier(&launcher);
            launch_local_executable(&launcher)?;
            return Ok(
                "Opened larp-launcher.exe — run Native Setup once to build larp.exe, then press Play!"
                    .into(),
            );
        }
        return Err(format!(
            "Neither larp-launcher.exe nor larp.exe found inside {}.",
            lmb_dir.display()
        ));
    }

    let toml_path = lmb_dir.join("lmb.toml");
    let txt = std::fs::read_to_string(&toml_path).unwrap_or_default();
    let game_dir = read_lmb_toml_val(&txt, "meta", "game_dir")
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            lmb_dir
                .parent()
                .filter(|p| p.join("game_scarlett_master.exe").is_file())
                .map(|p| p.to_path_buf())
        })
        .ok_or_else(|| {
            "Could not locate game_dir in lmb.toml. Open '▶ LMB App' once to select your GTA VI folder."
                .to_owned()
        })?;
    let game_exe = game_dir.join("game_scarlett_master.exe");
    if !game_exe.is_file() {
        return Err(format!("game_scarlett_master.exe not found in {}", game_dir.display()));
    }
    let cache_dir = resolve_lmb_cache_dir(&lmb_dir, &txt);
    let data_dir = lmb_dir.join("data");
    let _ = std::fs::create_dir_all(&cache_dir);
    let _ = std::fs::create_dir_all(&data_dir);
    let console = match read_lmb_toml_val(&txt, "meta", "console")
        .unwrap_or_default()
        .to_ascii_lowercase()
        .as_str()
    {
        "series-s" => "series-s",
        _ => "series-x",
    };

    let larp_exe = lmb_choose_exe(&lmb_dir);
    if !larp_exe.is_file() {
        let launcher = lmb_dir.join("larp-launcher.exe");
        if launcher.is_file() {
            remove_zone_identifier(&launcher);
            launch_local_executable(&launcher)?;
            return Ok(format!(
                "Opened larp-launcher.exe ({}) — runtime bin\\larp.exe is not built yet.",
                launcher.display()
            ));
        }
        return Err(format!(
            "Neither bin\\larp.exe nor larp-launcher.exe found inside {}.",
            lmb_dir.display()
        ));
    }
    remove_zone_identifier(&larp_exe);
    use std::os::windows::process::CommandExt;
    use std::process::Stdio;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;

    let logs_dir = lmb_dir.join("logs");
    let _ = std::fs::create_dir_all(&logs_dir);
    let log_path = logs_dir.join("m0-direct-play.log");
    let (stdout_io, stderr_io, logged_to_file) = match std::fs::File::create(&log_path) {
        Ok(out_f) => match out_f.try_clone() {
            Ok(err_f) => (Stdio::from(out_f), Stdio::from(err_f), true),
            Err(_) => (Stdio::from(out_f), Stdio::null(), true),
        },
        Err(_) => (Stdio::null(), Stdio::null(), false),
    };

    let mut cmd = std::process::Command::new(&larp_exe);
    cmd.arg("run")
        .arg(&game_exe)
        .arg("--execute")
        .arg("--config")
        .arg(&toml_path)
        .arg("--console")
        .arg(console)
        .current_dir(&lmb_dir)
        .stdin(Stdio::null())
        .stdout(stdout_io)
        .stderr(stderr_io)
        .creation_flags(CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP);
    // Scrub inherited LARP_*/BOGDY_*/DARNER_* env vars so stale launcher state never corrupts LMB.
    scrub_larp_env(&mut cmd);
    cmd.env("LARP_GAME_DIR", &game_dir)
        .env("LARP_DATA_DIR", &data_dir)
        .env("LARP_CACHE_DIR", &cache_dir)
        .env("LARP_CONFIG", &toml_path);

    cmd.spawn()
        .map_err(|e| format!("Failed to launch {}: {e}", larp_exe.display()))?;
    let exe_name = larp_exe
        .file_name()
        .unwrap_or_default()
        .to_string_lossy();
    if logged_to_file {
        Ok(format!(
            "Launched larp-more-better Direct Play ({exe_name}, {console}) — log: logs\\m0-direct-play.log!"
        ))
    } else {
        Ok(format!(
            "Launched larp-more-better Direct Play ({exe_name}, {console})!"
        ))
    }
}

#[cfg(not(windows))]
pub fn launch_lmb_game(_raw_path: &Path, _direct_play: bool) -> Result<String, String> {
    Err("Direct larp-more-better launch is supported on Windows only.".into())
}

// ============================================================================
// Universal Standalone Mod Injection Engine (All Ports: Larp, Darner, Clancy, Victory, etc.)
// ============================================================================

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TargetProcess {
    pub pid: u32,
    pub exe_name: String,
    pub port_tag: &'static str,
    pub already_injected: bool,
    pub is_known_port: bool,
    pub has_dx12: bool,
    pub access_denied: bool,
}

/// Classifies known GTA VI PC port host executables (`victory.exe`, `foxhunter.exe`, `darner.exe`,
/// `vodka.exe`, `larp.exe`, `clancy.exe`, `game_scarlett_master.exe`, etc.) into short display badges.
pub fn classify_port_exe(lower_exe: &str) -> Option<&'static str> {
    if lower_exe.contains("launcher") {
        return None;
    }
    if lower_exe == "victory.exe"
        || lower_exe.starts_with("victory-")
        || lower_exe.starts_with("victory_")
        || lower_exe.contains("sweetvictory")
    {
        return Some("VICTORY");
    }
    if lower_exe == "foxhunter.exe"
        || lower_exe.starts_with("foxhunter-")
        || lower_exe.starts_with("foxhunter_")
        || lower_exe.starts_with("foxhunt")
    {
        return Some("FOXHUNTER");
    }
    if lower_exe == "darner.exe"
        || lower_exe.starts_with("darner-")
        || lower_exe.starts_with("darner_")
    {
        return Some("DARNER");
    }
    if lower_exe == "vodka.exe"
        || lower_exe.starts_with("vodka-")
        || lower_exe.starts_with("vodka_")
    {
        return Some("VODKA");
    }
    if lower_exe == "lmb.exe"
        || lower_exe.starts_with("lmb-")
        || lower_exe.starts_with("lmb_")
        || lower_exe.starts_with("larp-more-better")
        || lower_exe.starts_with("larp-znver5")
    {
        return Some("LMB");
    }
    if lower_exe == "larp.exe"
        || lower_exe.starts_with("larp-")
        || lower_exe.starts_with("larp_")
        || lower_exe.starts_with("larpcity")
    {
        return Some("LARP");
    }
    if lower_exe == "clancy.exe"
        || lower_exe.starts_with("clancy-")
        || lower_exe.starts_with("clancy_")
    {
        return Some("CLANCY");
    }
    if lower_exe == "mandy.exe"
        || lower_exe.starts_with("mandy-")
        || lower_exe.starts_with("mandy_")
        || lower_exe == "leonida.exe"
        || lower_exe.starts_with("leonida-")
    {
        return Some("MANDY");
    }
    if lower_exe == "cnf.exe" || lower_exe.starts_with("cnf-") || lower_exe.starts_with("cnf_") {
        return Some("CNF");
    }
    if lower_exe.contains("game_scarlett")
        || lower_exe.contains("scarlett")
        || lower_exe.contains("gta6")
        || lower_exe.contains("gtavi")
        || lower_exe.contains("gta_vi")
        || lower_exe.contains("leonida")
    {
        return Some("GTA VI");
    }
    None
}

fn is_noisy_system_exe(lower_exe: &str) -> bool {
    matches!(
        lower_exe,
        "system"
            | "registry"
            | "smss.exe"
            | "csrss.exe"
            | "wininit.exe"
            | "services.exe"
            | "lsass.exe"
            | "svchost.exe"
            | "fontdrvhost.exe"
            | "winlogon.exe"
            | "dwm.exe"
            | "conhost.exe"
            | "explorer.exe"
            | "sihost.exe"
            | "taskhostw.exe"
            | "ctfmon.exe"
            | "runtimebroker.exe"
            | "searchhost.exe"
            | "startmenuexperiencehost.exe"
            | "shellexperiencehost.exe"
            | "textinputhost.exe"
            | "applicationframehost.exe"
            | "dllhost.exe"
            | "spoolsv.exe"
            | "audiodg.exe"
            | "memory compression"
            | "msmpeng.exe"
            | "nissrv.exe"
            | "securityhealthservice.exe"
            | "wmiprvse.exe"
            | "cmd.exe"
            | "powershell.exe"
            | "pwsh.exe"
            | "windowsterminal.exe"
            | "m0-universal-launcher.exe"
            | "m0-mod-menu-larp.exe"
            | "m0-mod-menu-setup.exe"
            | "m0-vodka-booster.exe"
            | "m0-victorybogdy-nvidia.exe"
            | "victory-bogdy-nvidia-launcher.exe"
            | "victory-bogdy-launcher.exe"
            | "victory-suspect-launcher.exe"
            | "suspect-launcher.exe"
            | "larpcity-launcher.exe"
            | "larp-launcher.exe"
            | "vodka-continued-launcher.exe"
            | "vodka-launcher.exe"
            | "tequila-launcher.exe"
            | "mandy-launcher.exe"
            | "m0-mod-menu-standalone.exe"
            | "m0-trainer-only.exe"
    )
}

#[cfg(windows)]
fn inspect_process_modules(pid: u32) -> (bool, bool, bool, bool) {
    use windows_sys::Win32::Foundation::{
        CloseHandle, ERROR_ACCESS_DENIED, GetLastError, INVALID_HANDLE_VALUE,
    };
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, MODULEENTRY32W, Module32FirstW, Module32NextW,
        TH32CS_SNAPMODULE, TH32CS_SNAPMODULE32,
    };

    let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPMODULE | TH32CS_SNAPMODULE32, pid) };
    if snap == INVALID_HANDLE_VALUE || snap.is_null() {
        let denied = unsafe { GetLastError() } == ERROR_ACCESS_DENIED;
        return (false, false, false, denied);
    }
    let mut entry: MODULEENTRY32W = unsafe { std::mem::zeroed() };
    entry.dwSize = std::mem::size_of::<MODULEENTRY32W>() as u32;
    let mut has_title_image = false;
    let mut has_m0_loaded = false;
    let mut has_dx12 = false;

    if unsafe { Module32FirstW(snap, &mut entry) } != 0 {
        loop {
            let end = entry
                .szModule
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(entry.szModule.len());
            let name = String::from_utf16_lossy(&entry.szModule[..end]).to_ascii_lowercase();
            if name.starts_with("larp-image-")
                || name.starts_with("lmb-image-")
                || name.starts_with("darner-image-")
                || name.starts_with("clancy-image-")
                || name.starts_with("victory-image-")
                || name.starts_with("bogdy-image-")
                || name.starts_with("vodka-image-")
                || name.starts_with("suspect-image-")
                || name.starts_with("foxhunter-image-")
                || name.contains("game_scarlett")
            {
                has_title_image = true;
            }
            if name.starts_with("m0modmenu") || name.starts_with("m0standalone") {
                has_m0_loaded = true;
            }
            if name == "dxgi.dll" {
                let pend = entry
                    .szExePath
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(entry.szExePath.len());
                let full_p = PathBuf::from(String::from_utf16_lossy(&entry.szExePath[..pend]));
                if is_m0_proxy_dll(&full_p) {
                    has_m0_loaded = true;
                }
            }
            if name == "d3d12.dll" || name == "d3d12core.dll" {
                has_dx12 = true;
            }
            if unsafe { Module32NextW(snap, &mut entry) } == 0 {
                break;
            }
        }
    }
    unsafe {
        let _ = CloseHandle(snap);
    }
    (has_title_image, has_m0_loaded, has_dx12, false)
}

/// Returns the full paths of any M0 DLLs (`M0ModMenu*.dll`, `M0Standalone*.dll`, or M0 `dxgi.dll`
/// exporting `M0ModMenuProxyMarker`) currently loaded inside `pid`.
#[cfg(windows)]
pub fn find_loaded_m0_module_paths(pid: u32) -> Vec<PathBuf> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, MODULEENTRY32W, Module32FirstW, Module32NextW,
        TH32CS_SNAPMODULE, TH32CS_SNAPMODULE32,
    };

    let mut out = Vec::new();
    let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPMODULE | TH32CS_SNAPMODULE32, pid) };
    if snap == INVALID_HANDLE_VALUE || snap.is_null() {
        return out;
    }
    let mut entry: MODULEENTRY32W = unsafe { std::mem::zeroed() };
    entry.dwSize = std::mem::size_of::<MODULEENTRY32W>() as u32;
    if unsafe { Module32FirstW(snap, &mut entry) } != 0 {
        loop {
            let mend = entry
                .szModule
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(entry.szModule.len());
            let name = String::from_utf16_lossy(&entry.szModule[..mend]).to_ascii_lowercase();
            let pend = entry
                .szExePath
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(entry.szExePath.len());
            let full_p = PathBuf::from(String::from_utf16_lossy(&entry.szExePath[..pend]));
            if name.starts_with("m0modmenu")
                || name.starts_with("m0standalone")
                || (name == "dxgi.dll" && is_m0_proxy_dll(&full_p))
            {
                if !out.iter().any(|p| p == &full_p) {
                    out.push(full_p);
                }
            }
            if unsafe { Module32NextW(snap, &mut entry) } == 0 {
                break;
            }
        }
    }
    unsafe {
        let _ = CloseHandle(snap);
    }
    out
}

#[cfg(not(windows))]
pub fn find_loaded_m0_module_paths(_pid: u32) -> Vec<PathBuf> {
    Vec::new()
}

/// Resolves the `M0Config.ini` folder used by a loaded `dxgi.dll` or `M0ModMenu.dll` at `dll_path`,
/// matching `m0_mod_menu::config::resolve_stuff_dir()`.
pub fn resolve_config_dir_for_loaded_dll(dll_path: &Path) -> PathBuf {
    let bin = dll_path.parent().unwrap_or_else(|| Path::new("."));
    if bin.join("trainer").join("rvas.json").is_file() || bin.join("M0Config.ini").is_file() {
        return bin.to_path_buf();
    }
    let dir_name_lower = bin
        .file_name()
        .and_then(|s| s.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    if dir_name_lower == "bin"
        && let Some(root) = bin.parent()
    {
        return root.join("M0ModMenu");
    }
    if dir_name_lower == "mods"
        && let Some(root) = bin.parent()
    {
        let root_m0 = root.join("M0ModMenu");
        if root_m0.is_dir() {
            return root_m0;
        }
    }
    if bin.join("M0ModMenu").is_dir()
        || bin.join("vodka-continued.exe").is_file()
        || bin.join("vodka.exe").is_file()
        || bin.join("larp.exe").is_file()
        || bin.join("victory-amd.exe").is_file()
        || bin.join("tequila.exe").is_file()
        || bin.join("leonida.exe").is_file()
        || bin.join("Mandy.exe").is_file()
        || bin.join("leila.exe").is_file()
    {
        return bin.join("M0ModMenu");
    }
    bin.to_path_buf()
}

/// Writes `hk` cleanly into each loaded M0 instance's active `M0Config.ini` so a running game
/// picks up rebound hotkeys live via `poll_live_m0_config_ini()`. Preserves `mod_menu_only` on
/// full Boost installs unless the target directory itself is the standalone stage directory.
pub fn sync_hotkeys_to_loaded_m0_paths(
    loaded_dlls: &[PathBuf],
    hw: &HardwareProfile,
    hk: HotkeySettings,
) -> Vec<String> {
    let standalone_dir = standalone_stage_dir();
    let mut seen_cfg_dirs: Vec<PathBuf> = Vec::new();
    let mut lines = Vec::new();

    for dll in loaded_dlls {
        let cfg_dir = resolve_config_dir_for_loaded_dll(dll);
        if seen_cfg_dirs.iter().any(|d| d == &cfg_dir) {
            continue;
        }
        seen_cfg_dirs.push(cfg_dir.clone());

        let is_standalone_dir = cfg_dir == standalone_dir;
        let mut cfg = BoostConfig::load(&cfg_dir, hw);
        if is_standalone_dir || !hk.mod_menu_only {
            cfg.open_vk = hk.open_vk;
            cfg.open_pad = hk.open_pad;
        }
        cfg.trainer_vk = hk.trainer_vk;
        cfg.waypoint_vk = hk.waypoint_vk;
        cfg.trainer_pad = hk.trainer_pad;
        cfg.waypoint_pad = hk.waypoint_pad;
        cfg.auto_check_updates = hk.auto_check_updates;
        cfg.auto_install_updates = hk.auto_install_updates;
        if is_standalone_dir {
            cfg.mod_menu_only = hk.mod_menu_only;
        }
        cfg.language = hk.language;
        cfg.sanitize_guardrails();

        let dll_name = dll
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("M0ModMenu.dll");
        match cfg.save(&cfg_dir) {
            Ok(saved_ini) => {
                if cfg.mod_menu_only {
                    lines.push(format!(
                        "Synced {dll_name} live config -> {} (Trainer [{}], Waypoint [{}])",
                        saved_ini.display(),
                        vk_display_name(cfg.trainer_vk),
                        vk_display_name(cfg.waypoint_vk),
                    ));
                } else {
                    lines.push(format!(
                        "Synced {dll_name} live config -> {} (Boost [{}], Trainer [{}], Waypoint [{}])",
                        saved_ini.display(),
                        vk_display_name(cfg.open_vk),
                        vk_display_name(cfg.trainer_vk),
                        vk_display_name(cfg.waypoint_vk),
                    ));
                }
            }
            Err(e) => {
                lines.push(format!(
                    "Warning: could not sync {} config in {}: {e}",
                    dll_name,
                    cfg_dir.display()
                ));
            }
        }
    }
    lines
}

/// Scans running target processes and live-syncs `hk` into any running M0-loaded instance's
/// `M0Config.ini`.
pub fn sync_hotkeys_to_all_running_m0(hw: &HardwareProfile, hk: HotkeySettings) -> Vec<String> {
    let mut out = Vec::new();
    for proc_info in scan_injectable_processes(false) {
        let loaded = find_loaded_m0_module_paths(proc_info.pid);
        if loaded.is_empty() {
            continue;
        }
        let synced = sync_hotkeys_to_loaded_m0_paths(&loaded, hw, hk);
        for line in synced {
            out.push(format!("{} (PID {}): {line}", proc_info.exe_name, proc_info.pid));
        }
    }
    out
}

#[cfg(windows)]
fn is_module_loaded_in_pid(pid: u32, module_basename_lower: &str) -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, MODULEENTRY32W, Module32FirstW, Module32NextW,
        TH32CS_SNAPMODULE, TH32CS_SNAPMODULE32,
    };

    let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPMODULE | TH32CS_SNAPMODULE32, pid) };
    if snap == INVALID_HANDLE_VALUE || snap.is_null() {
        return false;
    }
    let mut entry: MODULEENTRY32W = unsafe { std::mem::zeroed() };
    entry.dwSize = std::mem::size_of::<MODULEENTRY32W>() as u32;
    let mut found = false;
    if unsafe { Module32FirstW(snap, &mut entry) } != 0 {
        loop {
            let end = entry
                .szModule
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(entry.szModule.len());
            let name = String::from_utf16_lossy(&entry.szModule[..end]).to_ascii_lowercase();
            if name == module_basename_lower {
                found = true;
                break;
            }
            if unsafe { Module32NextW(snap, &mut entry) } == 0 {
                break;
            }
        }
    }
    unsafe {
        let _ = CloseHandle(snap);
    }
    found
}

/// Scans running Windows processes for GTA VI PC ports (`larp.exe`, `darner.exe`, `clancy.exe`,
/// `victory.exe`, `game_scarlett_master.exe`, OR any process with a loaded Scarlett title image).
/// When `show_all` is `true`, also lists other user x64 DX12 / application processes so future
/// or renamed ports can be targeted manually.
#[cfg(windows)]
pub fn scan_injectable_processes(show_all: bool) -> Vec<TargetProcess> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
        TH32CS_SNAPPROCESS,
    };

    let my_pid = std::process::id();
    let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snap == INVALID_HANDLE_VALUE || snap.is_null() {
        return Vec::new();
    }
    let mut entry: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
    entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
    let mut out = Vec::new();

    if unsafe { Process32FirstW(snap, &mut entry) } != 0 {
        loop {
            let pid = entry.th32ProcessID;
            if pid > 4 && pid != my_pid {
                let end = entry
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(entry.szExeFile.len());
                let exe_name = String::from_utf16_lossy(&entry.szExeFile[..end]);
                let lower = exe_name.to_ascii_lowercase();

                if let Some(tag) = classify_port_exe(&lower) {
                    let (_, already_injected, has_dx12, access_denied) = inspect_process_modules(pid);
                    out.push(TargetProcess {
                        pid,
                        exe_name,
                        port_tag: tag,
                        already_injected,
                        is_known_port: true,
                        has_dx12,
                        access_denied,
                    });
                } else if !is_noisy_system_exe(&lower) && lower.ends_with(".exe") {
                    let (has_title_img, already_injected, has_dx12, access_denied) =
                        inspect_process_modules(pid);
                    if has_title_img {
                        out.push(TargetProcess {
                            pid,
                            exe_name,
                            port_tag: "GTA VI PORT",
                            already_injected,
                            is_known_port: true,
                            has_dx12,
                            access_denied,
                        });
                    } else if show_all && has_dx12 {
                        out.push(TargetProcess {
                            pid,
                            exe_name,
                            port_tag: "DX12 APP",
                            already_injected,
                            is_known_port: false,
                            has_dx12,
                            access_denied,
                        });
                    }
                }
            }
            if unsafe { Process32NextW(snap, &mut entry) } == 0 {
                break;
            }
        }
    }
    unsafe {
        let _ = CloseHandle(snap);
    }

    out.sort_by(|a, b| {
        b.is_known_port
            .cmp(&a.is_known_port)
            .then_with(|| a.already_injected.cmp(&b.already_injected))
            .then_with(|| a.exe_name.to_ascii_lowercase().cmp(&b.exe_name.to_ascii_lowercase()))
            .then_with(|| a.pid.cmp(&b.pid))
    });
    out
}

#[cfg(not(windows))]
pub fn scan_injectable_processes(_show_all: bool) -> Vec<TargetProcess> {
    Vec::new()
}

/// Core NVIDIA Streamline runtime DLLs required by Larp (`LARP_STREAMLINE_DIR`) and VODKA (`<Vodka>\streamline\`).
pub const STREAMLINE_CORE_FILES: &[&str] = &[
    "sl.interposer.dll",
    "sl.common.dll",
    "sl.reflex.dll",
    "sl.pcl.dll",
];

/// Optional Reflex 2 Frame Warp (`kFeatureLatewarp`) DLLs staged alongside Streamline core DLLs.
pub const STREAMLINE_LATEWARP_FILES: &[&str] = &["sl.latewarp.dll", "nvngx_latewarp.dll"];

pub fn detect_streamline_status(port_dir: &Path) -> injector::NvidiaDlssRuntimeStatus {
    injector::detect_nvidia_dlss_runtime(port_dir)
}

fn parse_sha256_manifest_file(path: &Path) -> Result<Vec<(String, String)>, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("Failed to read SHA-256 manifest {}: {e}", path.display()))?;
    let mut out = Vec::new();
    for line in text.lines() {
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') || t.starts_with(';') {
            continue;
        }
        if let Some((k, v)) = t.split_once('=') {
            let hash = v.trim();
            let base = k.trim().rsplit(['/', '\\']).next().unwrap_or("");
            if hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()) && !base.is_empty() {
                out.push((base.to_ascii_lowercase(), hash.to_ascii_lowercase()));
            }
            continue;
        }
        let mut parts = t.split_whitespace();
        let Some(hash) = parts.next() else { continue };
        let Some(raw_name) = parts.next() else { continue };
        let clean = raw_name.trim_start_matches('*');
        let base = clean.rsplit(['/', '\\']).next().unwrap_or("");
        if hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()) && !base.is_empty() {
            out.push((base.to_ascii_lowercase(), hash.to_ascii_lowercase()));
        }
    }
    if out.is_empty() {
        return Err(format!("No valid SHA-256 entries found in {}", path.display()));
    }
    Ok(out)
}

fn extract_streamline_zip_to_temp(zip_path: &Path, dst_dir: &Path) -> Result<usize, String> {
    use std::io::{Read, Seek, SeekFrom};

    let allowlist: Vec<&str> = STREAMLINE_CORE_FILES
        .iter()
        .chain(STREAMLINE_LATEWARP_FILES.iter())
        .chain(["sl.dlss_g.dll", "nvngx_dlssg.dll"].iter())
        .copied()
        .collect();

    let mut f = std::fs::File::open(zip_path)
        .map_err(|e| format!("Failed to open Streamline archive {}: {e}", zip_path.display()))?;
    let file_len = f
        .metadata()
        .map_err(|e| format!("Failed to stat archive: {e}"))?
        .len();
    if file_len < 22 {
        return Err("Streamline ZIP archive is truncated or empty.".into());
    }
    let tail_len = file_len.min(65_557) as usize;
    f.seek(SeekFrom::Start(file_len - tail_len as u64))
        .map_err(|e| format!("Seek ZIP EOCD failed: {e}"))?;
    let mut tail = vec![0u8; tail_len];
    f.read_exact(&mut tail)
        .map_err(|e| format!("Read ZIP EOCD failed: {e}"))?;

    let eocd_rel = (0..=tail_len.saturating_sub(22))
        .rev()
        .find(|&i| &tail[i..i + 4] == b"PK\x05\x06")
        .ok_or_else(|| "File is not a valid ZIP archive (missing EOCD).".to_owned())?;
    let u16_le = |b: &[u8], o: usize| u16::from_le_bytes([b[o], b[o + 1]]);
    let u32_le = |b: &[u8], o: usize| u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);

    let cd_entries = u16_le(&tail, eocd_rel + 10) as usize;
    let cd_size = u32_le(&tail, eocd_rel + 12) as usize;
    let cd_offset = u64::from(u32_le(&tail, eocd_rel + 16));
    if cd_offset + cd_size as u64 > file_len || cd_size > 16 * 1024 * 1024 {
        return Err("Streamline ZIP central directory bounds are invalid.".into());
    }
    f.seek(SeekFrom::Start(cd_offset))
        .map_err(|e| format!("Seek CD failed: {e}"))?;
    let mut cd = vec![0u8; cd_size];
    f.read_exact(&mut cd)
        .map_err(|e| format!("Read CD failed: {e}"))?;

    std::fs::create_dir_all(dst_dir)
        .map_err(|e| format!("Create temp stage dir {} failed: {e}", dst_dir.display()))?;

    let mut extracted = 0usize;
    let mut pos = 0usize;
    for _ in 0..cd_entries {
        if pos + 46 > cd.len() || &cd[pos..pos + 4] != b"PK\x01\x02" {
            break;
        }
        let method = u16_le(&cd, pos + 10);
        let expected_crc = u32_le(&cd, pos + 16);
        let comp_size = u32_le(&cd, pos + 20) as usize;
        let uncomp_size = u32_le(&cd, pos + 24) as usize;
        let name_len = u16_le(&cd, pos + 28) as usize;
        let extra_len = u16_le(&cd, pos + 30) as usize;
        let comment_len = u16_le(&cd, pos + 32) as usize;
        let lfh_offset = u64::from(u32_le(&cd, pos + 42));
        let next_pos = pos + 46 + name_len + extra_len + comment_len;
        if next_pos > cd.len() {
            break;
        }
        let raw_name = String::from_utf8_lossy(&cd[pos + 46..pos + 46 + name_len]).into_owned();
        pos = next_pos;

        if is_unsafe_zip_entry_path(&raw_name) || raw_name.ends_with(['/', '\\']) {
            continue;
        }
        let base = raw_name.rsplit(['/', '\\']).next().unwrap_or("");
        let Some(&canon_name) = allowlist.iter().find(|allow| allow.eq_ignore_ascii_case(base))
        else {
            continue;
        };
        if uncomp_size > 256 * 1024 * 1024 || comp_size > 256 * 1024 * 1024 {
            return Err(format!("Unexpectedly large ZIP entry: {canon_name}"));
        }

        let mut lfh = [0u8; 30];
        f.seek(SeekFrom::Start(lfh_offset))
            .map_err(|e| format!("Seek LFH for {canon_name} failed: {e}"))?;
        f.read_exact(&mut lfh)
            .map_err(|e| format!("Read LFH for {canon_name} failed: {e}"))?;
        if &lfh[0..4] != b"PK\x03\x04" {
            return Err(format!("Invalid ZIP local header for {canon_name}"));
        }
        let data_off = lfh_offset + 30 + u16_le(&lfh, 26) as u64 + u16_le(&lfh, 28) as u64;
        f.seek(SeekFrom::Start(data_off))
            .map_err(|e| format!("Seek ZIP data for {canon_name} failed: {e}"))?;
        let mut comp_buf = vec![0u8; comp_size];
        f.read_exact(&mut comp_buf)
            .map_err(|e| format!("Read compressed {canon_name} failed: {e}"))?;
        let raw_out = match method {
            0 => comp_buf,
            8 => {
                let mut out = vec![0u8; uncomp_size];
                let (decoded, rc) = zlib_rs::decompress_slice(
                    &mut out,
                    &comp_buf,
                    zlib_rs::InflateConfig { window_bits: -15 },
                );
                if rc != zlib_rs::ReturnCode::Ok || decoded.len() != uncomp_size {
                    return Err(format!("Deflate failed for {canon_name} (rc={rc:?})"));
                }
                out
            }
            m => return Err(format!("Unsupported ZIP method {m} for {canon_name}")),
        };
        let actual_crc = crc32_ieee(&raw_out);
        if actual_crc != expected_crc {
            return Err(format!("CRC-32 mismatch for {canon_name}"));
        }
        let dst_path = dst_dir.join(canon_name);
        if !dst_path.exists() {
            std::fs::write(&dst_path, &raw_out)
                .map_err(|e| format!("Write temp {canon_name} failed: {e}"))?;
            extracted += 1;
        }
    }
    Ok(extracted)
}

fn find_dll_in_sdk_dir(src_root: &Path, filename: &str) -> Option<PathBuf> {
    for sub in [
        src_root.to_path_buf(),
        src_root.join("streamline"),
        src_root.join("bin").join("streamline"),
        src_root.join("bin").join("x64"),
        src_root.join("lib").join("x64"),
        src_root.join("x64"),
    ] {
        let cand = sub.join(filename);
        if cand.is_file() {
            return Some(cand);
        }
    }
    None
}

/// Resolves the canonical NVIDIA NGX / DLSS directory for Larp (`<Larp>\bin\dlss`), VODKA (`<Vodka>\dlss`),
/// or VIctory Bogdy (`<Bogdy>\dlss`).
pub fn resolve_dlss_dir_for_root(root: &Path) -> PathBuf {
    if normalize_vodka_dir(root).is_some() || normalize_bogdy_dir(root).is_some() {
        root.join("dlss")
    } else {
        root.join("bin").join("dlss")
    }
}

/// Checks PE64 validity and verifies via Windows Authenticode that `path` has a valid signature
/// issued to NVIDIA (used for local Steam / user-supplied `nvngx_latewarp.dll`).
pub fn verify_pe64_nvidia_signature(path: &Path) -> Result<bool, String> {
    validate_pe64_dll(path)?;
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let escaped = path.to_string_lossy().replace('\'', "''");
        let ps_cmd = format!(
            "$s = Get-AuthenticodeSignature -LiteralPath '{escaped}'; \
             if ($s.Status -eq 'Valid' -and $s.SignerCertificate -and $s.SignerCertificate.Subject -match 'NVIDIA') {{ 'NVIDIA_VALID' }} else {{ $s.Status }}"
        );
        let out = std::process::Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", &ps_cmd])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| format!("Failed verifying Authenticode signature: {e}"))?;
        let stdout = String::from_utf8_lossy(&out.stdout);
        return Ok(stdout.trim() == "NVIDIA_VALID");
    }
    #[cfg(not(windows))]
    {
        Ok(false)
    }
}

/// Scans Steam library folders (`libraryfolders.vdf` + common Steam install roots) for a
/// user-installed copy of *THE FINALS* containing `nvngx_latewarp.dll`.
pub fn find_local_steam_latewarp_dll() -> Option<PathBuf> {
    let mut roots = Vec::new();
    for env_key in ["ProgramFiles(x86)", "ProgramFiles", "LOCALAPPDATA"] {
        if let Some(base) = std::env::var_os(env_key) {
            roots.push(PathBuf::from(base).join("Steam"));
        }
    }
    for drive in ["C:", "D:", "E:", "F:", "G:"] {
        roots.push(PathBuf::from(format!("{drive}\\Steam")));
        roots.push(PathBuf::from(format!("{drive}\\SteamLibrary")));
        roots.push(PathBuf::from(format!("{drive}\\Games\\SteamLibrary")));
    }

    let mut libraries: Vec<PathBuf> = Vec::new();
    for root in &roots {
        if root.join("steamapps").is_dir() && !libraries.contains(root) {
            libraries.push(root.clone());
        }
        let vdf = root.join("steamapps").join("libraryfolders.vdf");
        if let Ok(text) = std::fs::read_to_string(&vdf) {
            for line in text.lines() {
                let t = line.trim();
                if let Some(rest) = t.strip_prefix("\"path\"") {
                    let trimmed = rest.trim().trim_start_matches('"').trim_end_matches('"');
                    if !trimmed.is_empty() {
                        let p = PathBuf::from(trimmed.replace("\\\\", "\\"));
                        if p.join("steamapps").is_dir() && !libraries.contains(&p) {
                            libraries.push(p);
                        }
                    }
                }
            }
        }
    }

    for lib in libraries {
        let finals_root = lib.join("steamapps").join("common").join("The Finals");
        if !finals_root.is_dir() {
            continue;
        }
        for rel in [
            "Engine\\Plugins\\Runtime\\Nvidia\\Streamline\\Binaries\\ThirdParty\\Win64\\nvngx_latewarp.dll",
            "Discovery\\Binaries\\Win64\\nvngx_latewarp.dll",
            "nvngx_latewarp.dll",
        ] {
            let candidate = finals_root.join(rel);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
        if let Some(found) = find_dll_in_sdk_dir(&finals_root, "nvngx_latewarp.dll") {
            return Some(found);
        }
    }
    None
}

/// Stages a user-supplied (or locally installed Steam) `nvngx_latewarp.dll` into `<Port>\dlss\`
/// so VODKA's native NGX Feature 15 Frame Warp runs cleanly even without `sl.latewarp.dll`.
pub fn stage_latewarp_ngx_dll(
    port_raw: &Path,
    src_dll: Option<&Path>,
    require_nvidia_sig: bool,
) -> Result<Vec<String>, String> {
    let port_dir = normalize_port_dir_any(port_raw).ok_or_else(|| {
        format!(
            "Select a valid Larp or VODKA folder first (missing bin\\larp.exe or vodka.exe in {}).",
            port_raw.display()
        )
    })?;
    let src = match src_dll {
        Some(p) => {
            if p.is_dir() {
                find_dll_in_sdk_dir(p, "nvngx_latewarp.dll").ok_or_else(|| {
                    format!("Could not find nvngx_latewarp.dll inside {}", p.display())
                })?
            } else {
                p.to_path_buf()
            }
        }
        None => find_local_steam_latewarp_dll().ok_or_else(|| {
            "Could not auto-locate nvngx_latewarp.dll in local Steam libraries (The Finals). \
             Provide a path to your own NVIDIA-signed nvngx_latewarp.dll."
                .to_owned()
        })?,
    };
    if !src.is_file() {
        return Err(format!("Source file does not exist: {}", src.display()));
    }
    if require_nvidia_sig {
        if !verify_pe64_nvidia_signature(&src)? {
            return Err(format!(
                "Rejected {}: missing valid NVIDIA Authenticode signature.",
                src.display()
            ));
        }
    } else {
        validate_pe64_dll(&src)?;
    }

    let sha = m0_mod_menu::amd_support::sha256_file(&src)
        .map_err(|e| format!("Failed hashing nvngx_latewarp.dll: {e}"))?;
    let dlss_dir = resolve_dlss_dir_for_root(&port_dir);
    std::fs::create_dir_all(&dlss_dir)
        .map_err(|e| format!("Failed creating {}: {e}", dlss_dir.display()))?;
    let dst = dlss_dir.join("nvngx_latewarp.dll");
    let part = dlss_dir.join(".nvngx_latewarp.dll.part");
    std::fs::copy(&src, &part).map_err(|e| format!("Failed copying nvngx_latewarp.dll: {e}"))?;
    if dst.exists() {
        let _ = std::fs::remove_file(&dst);
    }
    if let Err(e) = std::fs::rename(&part, &dst) {
        let _ = std::fs::remove_file(&part);
        return Err(format!("Failed installing {}: {e}", dst.display()));
    }
    let _ = std::fs::remove_file(PathBuf::from(format!("{}:Zone.Identifier", dst.display())));
    let st = detect_streamline_status(&port_dir);
    Ok(vec![
        format!("Staged PE64 nvngx_latewarp.dll -> {}", dst.display()),
        format!("  SHA-256: {}...", &sha[..16]),
        format!("  Reflex 2 Status: {}", st.reflex2_status_badge()),
    ])
}

/// Stages & SHA-256 verifies NVIDIA Streamline + Reflex 2 Latewarp DLLs into
/// `<Larp>\bin\streamline\` or `<Vodka>\streamline\` (works cleanly for BOTH ports).
/// Preserves Streamline Authenticode signatures untouched and aborts before writing if any
/// PE64 check or optional `sha256_manifest` (`SHA256SUMS.txt`) digest fails.
pub fn stage_streamline_runtime(
    port_raw: &Path,
    src_raw: &Path,
    sha256_manifest: Option<&Path>,
) -> Result<Vec<String>, String> {
    let port_dir = normalize_port_dir_any(port_raw).ok_or_else(|| {
        format!(
            "Select a valid Larp or VODKA folder first (missing bin\\larp.exe or vodka.exe in {}).",
            port_raw.display()
        )
    })?;
    let dst_streamline = injector::resolve_streamline_dir_for_root(&port_dir);
    let expected_hashes = match sha256_manifest {
        Some(m) => Some(parse_sha256_manifest_file(m)?),
        None => None,
    };

    let tmp_extract_dir = if src_raw.is_file()
        && src_raw
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("zip"))
    {
        let tmp = std::env::temp_dir().join(format!(
            "m0_sl_stage_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or(0)
        ));
        let _ = std::fs::remove_dir_all(&tmp);
        extract_streamline_zip_to_temp(src_raw, &tmp)?;
        Some(tmp)
    } else if src_raw.is_dir() {
        None
    } else {
        return Err(format!(
            "Streamline source must be an extracted SDK folder or .zip archive: {}",
            src_raw.display()
        ));
    };

    let stage_result = (|| -> Result<Vec<String>, String> {
        let search_root = tmp_extract_dir.as_deref().unwrap_or(src_raw);
        let mut to_copy: Vec<(&'static str, PathBuf, String)> = Vec::new();

        for &name in STREAMLINE_CORE_FILES {
            let Some(p) = find_dll_in_sdk_dir(search_root, name) else {
                return Err(format!(
                    "Streamline source is missing required core DLL {name} inside {}",
                    search_root.display()
                ));
            };
            validate_pe64_dll(&p)?;
            let sha = m0_mod_menu::amd_support::sha256_file(&p)
                .map_err(|e| format!("Failed hashing {name}: {e}"))?;
            to_copy.push((name, p, sha));
        }

        let mut has_all_latewarp = true;
        for &name in STREAMLINE_LATEWARP_FILES {
            if let Some(p) = find_dll_in_sdk_dir(search_root, name) {
                validate_pe64_dll(&p)?;
                let sha = m0_mod_menu::amd_support::sha256_file(&p)
                    .map_err(|e| format!("Failed hashing {name}: {e}"))?;
                to_copy.push((name, p, sha));
            } else {
                has_all_latewarp = false;
            }
        }
        for &opt_name in &["sl.dlss_g.dll", "nvngx_dlssg.dll"] {
            if let Some(p) = find_dll_in_sdk_dir(search_root, opt_name) {
                validate_pe64_dll(&p)?;
                let sha = m0_mod_menu::amd_support::sha256_file(&p)
                    .map_err(|e| format!("Failed hashing {opt_name}: {e}"))?;
                to_copy.push((opt_name, p, sha));
            }
        }

        if let Some(ref manifest) = expected_hashes {
            for (name, _src, actual_sha) in &to_copy {
                let expected = manifest
                    .iter()
                    .find(|(f, _)| f.eq_ignore_ascii_case(name))
                    .map(|(_, h)| h.as_str())
                    .ok_or_else(|| {
                        format!("SHA-256 manifest does not list staged DLL {name}")
                    })?;
                if !actual_sha.eq_ignore_ascii_case(expected) {
                    return Err(format!(
                        "SHA-256 mismatch for {name}: expected {expected}, got {actual_sha}"
                    ));
                }
            }
        }

        std::fs::create_dir_all(&dst_streamline).map_err(|e| {
            format!(
                "Failed to create Streamline folder {}: {e}",
                dst_streamline.display()
            )
        })?;

        let mut receipt_lines = Vec::new();
        let mut out = vec![format!(
            "Staged Streamline runtime -> {}",
            dst_streamline.display()
        )];
        for (name, src, sha) in &to_copy {
            let dst = dst_streamline.join(name);
            let part = dst_streamline.join(format!(".{name}.part"));
            std::fs::copy(src, &part)
                .map_err(|e| format!("Failed staging {name}: {e}"))?;
            if dst.exists() {
                let _ = std::fs::remove_file(&dst);
            }
            if let Err(e) = std::fs::rename(&part, &dst) {
                let _ = std::fs::remove_file(&part);
                return Err(format!("Failed installing {}: {e}", dst.display()));
            }
            let zone = PathBuf::from(format!("{}:Zone.Identifier", dst.display()));
            let _ = std::fs::remove_file(&zone);
            if name.eq_ignore_ascii_case("nvngx_latewarp.dll") {
                let dlss_dir = resolve_dlss_dir_for_root(&port_dir);
                let _ = std::fs::create_dir_all(&dlss_dir);
                let dlss_dst = dlss_dir.join("nvngx_latewarp.dll");
                let dlss_part = dlss_dir.join(".nvngx_latewarp.dll.part");
                if std::fs::copy(src, &dlss_part).is_ok() {
                    let _ = std::fs::remove_file(&dlss_dst);
                    if std::fs::rename(&dlss_part, &dlss_dst).is_ok() {
                        let _ = std::fs::remove_file(PathBuf::from(format!(
                            "{}:Zone.Identifier",
                            dlss_dst.display()
                        )));
                        out.push(format!("  Mirrored nvngx_latewarp.dll -> {}", dlss_dst.display()));
                    } else {
                        let _ = std::fs::remove_file(&dlss_part);
                    }
                }
            }
            receipt_lines.push(format!("{sha}  {name}"));
            out.push(format!("  {name} (PE64 + SHA-256 {}...)", &sha[..12]));
        }

        let m0_dir = port_dir.join("M0ModMenu");
        let _ = std::fs::create_dir_all(&m0_dir);
        let receipt_path = m0_dir.join("streamline_sha256.txt");
        let _ = m0_mod_menu::config::atomic_write_text(
            &receipt_path,
            &format!("{}\r\n", receipt_lines.join("\r\n")),
        );

        let st = detect_streamline_status(&port_dir);
        out.push(if has_all_latewarp {
            format!(
                "Latewarp DLLs verified ({} DLLs staged) — Status: {}",
                to_copy.len(),
                st.reflex2_status_badge()
            )
        } else {
            format!(
                "Streamline core staged ({} DLLs; sl.latewarp.dll/nvngx_latewarp.dll pending SDK drop) — Status: {}",
                to_copy.len(),
                st.reflex2_status_badge()
            )
        });
        Ok(out)
    })();

    if let Some(ref tmp) = tmp_extract_dir {
        let _ = std::fs::remove_dir_all(tmp);
    }
    stage_result
}

/// Applies NVIDIA Reflex mode (`Off` / `Reflex 1` / `Reflex 2 Frame Warp`) cleanly for EITHER
/// Larp or VODKA, enforcing RTX gating, FG/MFG mutual exclusion, and port config sync.
pub fn apply_reflex_mode_to_port(
    port_raw: &Path,
    mode: m0_mod_menu::config::ReflexMode,
    reflex_sleep: Option<bool>,
    hw: &HardwareProfile,
) -> Result<Vec<String>, String> {
    let port_dir = normalize_port_dir_any(port_raw).ok_or_else(|| {
        format!(
            "Could not find bin\\larp.exe or vodka.exe inside:\r\n{}",
            port_raw.display()
        )
    })?;
    if !hw.is_nvidia {
        return Err("NVIDIA Reflex 1/2 is only supported on NVIDIA GPUs (use Anti-Lag 2 on AMD).".into());
    }
    if mode == m0_mod_menu::config::ReflexMode::Reflex2FrameWarp && !hw.supports_reflex2() {
        return Err("Reflex 2 (Frame Warp) requires an NVIDIA RTX GPU.".into());
    }

    let is_vodka = normalize_vodka_dir(&port_dir).is_some();
    let is_bogdy = !is_vodka && normalize_bogdy_dir(&port_dir).is_some();
    let m0_dir = port_dir.join("M0ModMenu");
    let mut cfg = BoostConfig::load(&m0_dir, hw);
    cfg.reflex_mode = mode;
    if let Some(sleep) = reflex_sleep {
        cfg.reflex_sleep = sleep;
    }
    cfg.enforce_reflex2_mutual_exclusion(hw);
    cfg.sanitize_guardrails();
    cfg.mark_vodka_sync(m0_mod_menu::config::VodkaSyncMask::REFLEX);
    let saved = cfg
        .save(&m0_dir)
        .map_err(|e| format!("Failed saving {}: {e}", m0_dir.join("M0Config.ini").display()))?;

    let mut log = vec![format!(
        "Saved {} (reflex2_mode={}, reflex_sleep={})",
        saved.display(),
        cfg.reflex_mode.ini_val(),
        u8::from(cfg.reflex_sleep)
    )];

    if is_bogdy {
        let data_dir = resolve_bogdy_data_dir();
        let f10_ini = data_dir.join("7952987A").join("settings.ini");
        if f10_ini.is_file()
            || cfg.f10_picture_target != m0_mod_menu::config::F10PictureTarget::KeepUserCurrent
        {
            if let Some(parent) = f10_ini.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            injector::sync_bogdy_settings_ini_at(&f10_ini, &cfg, hw)?;
            log.push(format!("Synced VIctory Bogdy {}", f10_ini.display()));
        }
    } else if is_vodka {
        let data_dir = resolve_vodka_data_dir(&port_dir);
        let f10_ini = data_dir.join("7952987A").join("settings.ini");
        if f10_ini.is_file()
            || cfg.f10_picture_target != m0_mod_menu::config::F10PictureTarget::KeepUserCurrent
        {
            if let Some(parent) = f10_ini.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            injector::sync_vodka_settings_ini_at(&f10_ini, &cfg, hw)?;
            log.push(format!("Synced VODKA {}", f10_ini.display()));
        }
        if let Some(lcfg) = find_vodka_launcher_config(&port_dir) {
            let n = patch_vodka_launcher_config_at(&lcfg, &cfg, hw)?;
            log.push(format!("Synced VODKA {} ({n} field(s))", lcfg.display()));
        }
    } else {
        let opt_ini = port_dir.join("options.ini");
        if opt_ini.is_file() {
            injector::sync_options_ini_at(&opt_ini, &cfg, hw)?;
            log.push(format!("Synced Larp {}", opt_ini.display()));
        }
        let f10_ini = port_dir.join("data").join("7952987A").join("settings.ini");
        if f10_ini.is_file()
            || cfg.f10_picture_target != m0_mod_menu::config::F10PictureTarget::KeepUserCurrent
        {
            if let Some(parent) = f10_ini.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            injector::sync_f10_settings_ini_at(&f10_ini, &cfg, hw)?;
            log.push(format!("Synced Larp {}", f10_ini.display()));
        }
    }

    let st = detect_streamline_status(&port_dir);
    log.push(format!("Streamline status: {}", st.reflex2_status_badge()));
    Ok(log)
}

/// Validates that `path` is a real 64-bit (`PE32+`) Windows DLL before attempting injection.
pub fn validate_pe64_dll(path: &Path) -> Result<(), String> {
    let bytes = std::fs::read(path)
        .map_err(|e| format!("Could not read DLL {}: {e}", path.display()))?;
    if bytes.len() < 0x100 || &bytes[0..2] != b"MZ" {
        return Err(format!("{} is not a valid Windows PE DLL (missing MZ header).", path.display()));
    }
    let e_lfanew = u32::from_le_bytes([bytes[0x3C], bytes[0x3D], bytes[0x3E], bytes[0x3F]]) as usize;
    if e_lfanew + 26 > bytes.len() || &bytes[e_lfanew..e_lfanew + 4] != b"PE\0\0" {
        return Err(format!("{} has an invalid PE signature.", path.display()));
    }
    let characteristics = u16::from_le_bytes([bytes[e_lfanew + 22], bytes[e_lfanew + 23]]);
    if (characteristics & 0x2000) == 0 {
        return Err(format!("{} is not a DLL (IMAGE_FILE_DLL flag absent).", path.display()));
    }
    let opt_magic = u16::from_le_bytes([bytes[e_lfanew + 24], bytes[e_lfanew + 25]]);
    if opt_magic != 0x020B {
        return Err(format!(
            "{} is not a 64-bit (x64) DLL — GTA VI ports require x64 DLLs.",
            path.display()
        ));
    }
    Ok(())
}

/// Returns the self-contained staging folder for standalone M0 injection (`%LOCALAPPDATA%\M0ModMenu\standalone`).
pub fn standalone_stage_dir() -> PathBuf {
    if let Ok(local) = std::env::var("LOCALAPPDATA")
        && !local.trim().is_empty()
    {
        return PathBuf::from(local).join("M0ModMenu").join("standalone");
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        return dir.join("M0Standalone");
    }
    std::env::temp_dir().join("M0ModMenu").join("standalone")
}

/// Loads saved hotkeys, language, and update preferences from the standalone staging directory
/// (`%LOCALAPPDATA%\M0ModMenu\standalone\M0Config.ini`) so `M0-Mod-Menu-Standalone.exe` works
/// seamlessly for Victory, Foxhunter, Darner, Vodka, Larp & all PC ports with zero Larp folder needed.
pub fn load_standalone_settings(hw: &HardwareProfile) -> HotkeySettings {
    let dir = standalone_stage_dir();
    let cfg = BoostConfig::load(&dir, hw);
    let mut hk = HotkeySettings {
        open_vk: cfg.open_vk,
        trainer_vk: cfg.trainer_vk,
        waypoint_vk: cfg.waypoint_vk,
        open_pad: cfg.open_pad,
        trainer_pad: cfg.trainer_pad,
        waypoint_pad: cfg.waypoint_pad,
        auto_check_updates: cfg.auto_check_updates,
        auto_install_updates: cfg.auto_install_updates,
        mod_menu_only: true,
        language: cfg.language,
    };
    if !dir.join("M0Config.ini").is_file()
        && let Some(saved_lang) = load_saved_launcher_language()
    {
        hk.language = saved_lang;
    }
    hk
}

/// Saves hotkeys, language, and update preferences into `%LOCALAPPDATA%\M0ModMenu\standalone\M0Config.ini`.
pub fn save_standalone_settings(
    hw: &HardwareProfile,
    mut hk: HotkeySettings,
) -> Result<(HotkeySettings, String), String> {
    hk.mod_menu_only = true;
    let dir = standalone_stage_dir();
    std::fs::create_dir_all(&dir)
        .map_err(|e| format!("Failed to create {}: {e}", dir.display()))?;
    let is_fresh = !dir.join("M0Config.ini").is_file();
    let mut cfg = BoostConfig::load(&dir, hw);
    if is_fresh {
        cfg.rs_anti_blur = false;
    }
    cfg.open_vk = hk.open_vk;
    cfg.trainer_vk = hk.trainer_vk;
    cfg.waypoint_vk = hk.waypoint_vk;
    cfg.open_pad = hk.open_pad;
    cfg.trainer_pad = hk.trainer_pad;
    cfg.waypoint_pad = hk.waypoint_pad;
    cfg.auto_check_updates = hk.auto_check_updates;
    cfg.auto_install_updates = hk.auto_install_updates;
    cfg.mod_menu_only = true;
    cfg.language = hk.language;
    cfg.sanitize_guardrails();
    let saved_path = cfg
        .save(&dir)
        .map_err(|e| format!("Failed to save standalone M0Config.ini: {e}"))?;
    save_launcher_language(cfg.language);
    let sanitized = HotkeySettings {
        open_vk: cfg.open_vk,
        trainer_vk: cfg.trainer_vk,
        waypoint_vk: cfg.waypoint_vk,
        open_pad: cfg.open_pad,
        trainer_pad: cfg.trainer_pad,
        waypoint_pad: cfg.waypoint_pad,
        auto_check_updates: cfg.auto_check_updates,
        auto_install_updates: cfg.auto_install_updates,
        mod_menu_only: true,
        language: cfg.language,
    };
    let summary = format!(
        "Saved standalone settings -> {}  (Lang={} | Trainer=[{}] | Waypoint=[{}])",
        saved_path.display(),
        sanitized.language.ini_val(),
        vk_display_name(sanitized.trainer_vk),
        vk_display_name(sanitized.waypoint_vk),
    );
    Ok((sanitized, summary))
}

/// Removes staged `M0ModMenu*.dll` and `trainer\` files from `%LOCALAPPDATA%\M0ModMenu\standalone`
/// (optionally keeping or deleting `M0Config.ini` based on `purge`).
pub fn clean_standalone_stage_cache(purge: bool) -> Result<String, String> {
    let dir = standalone_stage_dir();
    if !dir.exists() {
        return Ok("Standalone cache is already clean.".into());
    }
    if purge {
        std::fs::remove_dir_all(&dir)
            .map_err(|e| format!("Could not remove {} (close any running game first): {e}", dir.display()))?;
        return Ok(format!("Removed standalone bundle & config -> {}", dir.display()));
    }
    let mut removed = 0usize;
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            if name == "m0config.ini" {
                continue;
            }
            if p.is_dir() {
                if std::fs::remove_dir_all(&p).is_ok() {
                    removed += 1;
                }
            } else if std::fs::remove_file(&p).is_ok() {
                removed += 1;
            }
        }
    }
    Ok(format!(
        "Cleaned {removed} staged standalone file(s) in {} (kept M0Config.ini).",
        dir.display()
    ))
}

/// Stages `M0ModMenu.dll` + `trainer\rvas.json` + `trainer\names.json` + `M0Config.ini`
/// (`mod_menu_only=1`) inside `dst_dir` without modifying any port's `dxgi.dll` or `options.ini`.
pub fn stage_standalone_bundle_at(
    dst_dir: &Path,
    hw: &HardwareProfile,
    mut hk: HotkeySettings,
) -> Result<(PathBuf, Vec<String>), String> {
    hk.mod_menu_only = true;
    let dxgi_bytes = verify_payload(PAYLOAD_DXGI, meta::DXGI_RAW_LEN, "dxgi.dll")?;
    let rvas_bytes = verify_payload(PAYLOAD_RVAS, meta::RVAS_RAW_LEN, "rvas.json")?;
    let names_bytes = verify_payload(PAYLOAD_NAMES, meta::NAMES_RAW_LEN, "names.json")?;

    let trainer_dir = dst_dir.join("trainer");
    std::fs::create_dir_all(&trainer_dir)
        .map_err(|e| format!("Failed to create {}: {e}", trainer_dir.display()))?;

    let mut log = Vec::new();
    let mut dll_path = dst_dir.join("M0ModMenu.dll");
    let already_same = std::fs::read(&dll_path)
        .ok()
        .is_some_and(|existing| existing.len() == dxgi_bytes.len() && existing == dxgi_bytes);
    if !already_same {
        if let Err(first_err) = std::fs::write(&dll_path, &dxgi_bytes) {
            // If M0ModMenu.dll is currently locked by another running game, write versioned copy.
            let alt = dst_dir.join(format!(
                "M0ModMenu_v{}.dll",
                env!("CARGO_PKG_VERSION").replace('.', "_")
            ));
            let alt_same = std::fs::read(&alt)
                .ok()
                .is_some_and(|existing| existing == dxgi_bytes);
            if !alt_same {
                std::fs::write(&alt, &dxgi_bytes).map_err(|e2| {
                    format!(
                        "Failed to stage M0ModMenu.dll ({first_err}) and fallback {} ({e2})",
                        alt.display()
                    )
                })?;
            }
            dll_path = alt;
        }
    }

    std::fs::write(trainer_dir.join("rvas.json"), &rvas_bytes)
        .map_err(|e| format!("Failed to write standalone rvas.json: {e}"))?;
    std::fs::write(trainer_dir.join("names.json"), &names_bytes)
        .map_err(|e| format!("Failed to write standalone names.json: {e}"))?;

    let is_fresh = !dst_dir.join("M0Config.ini").is_file();
    let mut cfg = BoostConfig::load(dst_dir, hw);
    if is_fresh {
        cfg.rs_anti_blur = false;
    }
    cfg.open_vk = hk.open_vk;
    cfg.trainer_vk = hk.trainer_vk;
    cfg.waypoint_vk = hk.waypoint_vk;
    cfg.auto_check_updates = hk.auto_check_updates;
    cfg.auto_install_updates = hk.auto_install_updates;
    cfg.mod_menu_only = true;
    cfg.language = hk.language;
    cfg.sanitize_guardrails();
    cfg.save(dst_dir)
        .map_err(|e| format!("Failed to save standalone M0Config.ini: {e}"))?;

    log.push(format!(
        "Staged standalone bundle -> {} ({:.2} MB, F4-Only)",
        dll_path.display(),
        dxgi_bytes.len() as f64 / (1024.0 * 1024.0)
    ));
    Ok((dll_path, log))
}

/// Exports a self-contained standalone `M0ModMenu.dll` + `trainer\` bundle into any user-selected
/// folder (such as `Darner\mods\`, `Larp\mods\`, or a portable folder).
pub fn export_standalone_to_folder(
    dst_dir: &Path,
    hw: &HardwareProfile,
    hk: HotkeySettings,
) -> Result<Vec<String>, String> {
    let (dll_path, mut log) = stage_standalone_bundle_at(dst_dir, hw, hk)?;
    log.push(format!(
        "Ready! Any xinput1_4 / ASI mods loader in {} will auto-load {} (zero dxgi.dll edits, [{}] Mod Menu).",
        dst_dir.display(),
        dll_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("M0ModMenu.dll"),
        vk_display_name(hk.trainer_vk),
    ));
    Ok(log)
}

/// Injects an x64 DLL into target `pid` using standard Win32 `LoadLibraryW` via `CreateRemoteThread`,
/// with strict PE64 validation, WOW64 bitness check, RAII cleanup, and 64-bit module verification.
#[cfg(windows)]
pub fn inject_dll_into_pid(pid: u32, dll_path: &Path) -> Result<String, String> {
    use windows_sys::Win32::Foundation::{CloseHandle, ERROR_ACCESS_DENIED, GetLastError, HANDLE};
    use windows_sys::Win32::System::Diagnostics::Debug::WriteProcessMemory;
    use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleA, GetProcAddress};
    use windows_sys::Win32::System::Memory::{
        MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_READWRITE, VirtualAllocEx, VirtualFreeEx,
    };
    use windows_sys::Win32::System::Threading::{
        CreateRemoteThread, IsWow64Process, OpenProcess, PROCESS_CREATE_THREAD,
        PROCESS_QUERY_INFORMATION, PROCESS_VM_OPERATION, PROCESS_VM_READ, PROCESS_VM_WRITE,
        WaitForSingleObject,
    };

    validate_pe64_dll(dll_path)?;
    let abs_path = std::fs::canonicalize(dll_path).unwrap_or_else(|_| dll_path.to_path_buf());
    // Strip extended-length `\\?\` prefix so LoadLibraryW & downstream path parsing stay clean.
    let path_str = abs_path.to_string_lossy();
    let clean_path = path_str.strip_prefix(r"\\?\").unwrap_or(&path_str);
    let dll_name = Path::new(clean_path)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("mod.dll");
    let dll_name_lower = dll_name.to_ascii_lowercase();

    if is_module_loaded_in_pid(pid, &dll_name_lower) {
        return Ok(format!("{dll_name} is already loaded in PID {pid}!"));
    }

    struct HandleGuard(HANDLE);
    impl Drop for HandleGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    let _ = CloseHandle(self.0);
                }
            }
        }
    }

    let access = PROCESS_CREATE_THREAD
        | PROCESS_QUERY_INFORMATION
        | PROCESS_VM_OPERATION
        | PROCESS_VM_WRITE
        | PROCESS_VM_READ;
    let proc_raw = unsafe { OpenProcess(access, 0, pid) };
    if proc_raw.is_null() {
        let err = unsafe { GetLastError() };
        if err == ERROR_ACCESS_DENIED {
            return Err(format!(
                "Access denied opening PID {pid} — game is running as Administrator. Right-click M0-Mod-Menu-Larp.exe → Run as Administrator."
            ));
        }
        if err == 87 {
            return Err(format!(
                "Target PID {pid} exited before injection completed (check Larp\\logs\\play.log — if using OptiScaler, click Install M0 to auto-repair OptiScaler and use Standalone Larp\\mods\\M0ModMenu.dll)."
            ));
        }
        return Err(format!(
            "Failed to open target process PID {pid} (Win32 error {err}). Ensure the game is still running."
        ));
    }
    let proc_guard = HandleGuard(proc_raw);

    let mut is_wow64: i32 = 0;
    if unsafe { IsWow64Process(proc_guard.0, &mut is_wow64) } != 0 && is_wow64 != 0 {
        return Err(format!(
            "Target PID {pid} is a 32-bit (WOW64) process — cannot inject x64 {dll_name}."
        ));
    }

    let wide: Vec<u16> = clean_path.encode_utf16().chain(std::iter::once(0)).collect();
    let byte_len = wide.len() * std::mem::size_of::<u16>();

    let remote_mem = unsafe {
        VirtualAllocEx(
            proc_guard.0,
            std::ptr::null(),
            byte_len,
            MEM_COMMIT | MEM_RESERVE,
            PAGE_READWRITE,
        )
    };
    if remote_mem.is_null() {
        let err = unsafe { GetLastError() };
        return Err(format!(
            "VirtualAllocEx failed in PID {pid} (Win32 error {err})."
        ));
    }

    struct RemoteMemGuard {
        proc: HANDLE,
        mem: *mut std::ffi::c_void,
    }
    impl Drop for RemoteMemGuard {
        fn drop(&mut self) {
            if !self.mem.is_null() {
                unsafe {
                    let _ = VirtualFreeEx(self.proc, self.mem, 0, MEM_RELEASE);
                }
            }
        }
    }
    let _mem_guard = RemoteMemGuard {
        proc: proc_guard.0,
        mem: remote_mem,
    };

    let mut written = 0usize;
    let ok_write = unsafe {
        WriteProcessMemory(
            proc_guard.0,
            remote_mem,
            wide.as_ptr().cast(),
            byte_len,
            &mut written,
        )
    };
    if ok_write == 0 || written != byte_len {
        let err = unsafe { GetLastError() };
        return Err(format!(
            "WriteProcessMemory failed in PID {pid} (Win32 error {err})."
        ));
    }

    let k32 = unsafe { GetModuleHandleA(b"kernel32.dll\0".as_ptr()) };
    let Some(load_lib_proc) = (unsafe { GetProcAddress(k32, b"LoadLibraryW\0".as_ptr()) }) else {
        return Err("Could not resolve kernel32!LoadLibraryW.".into());
    };
    let start_fn: unsafe extern "system" fn(*mut std::ffi::c_void) -> u32 =
        unsafe { std::mem::transmute(load_lib_proc) };

    let th_raw = unsafe {
        CreateRemoteThread(
            proc_guard.0,
            std::ptr::null(),
            0,
            Some(start_fn),
            remote_mem,
            0,
            std::ptr::null_mut(),
        )
    };
    if th_raw.is_null() {
        let err = unsafe { GetLastError() };
        return Err(format!(
            "CreateRemoteThread failed in PID {pid} (Win32 error {err}). Antivirus or elevation may be blocking injection."
        ));
    }
    let th_guard = HandleGuard(th_raw);
    let wait_rc = unsafe { WaitForSingleObject(th_guard.0, 8_000) };
    if wait_rc != 0 {
        return Err(format!(
            "Injection thread timed out in PID {pid} (wait=0x{wait_rc:X}). Check M0_mod_menu.log."
        ));
    }

    if !is_module_loaded_in_pid(pid, &dll_name_lower) {
        return Err(format!(
            "LoadLibraryW returned NULL for {dll_name} inside PID {pid} (missing dependency or blocked by AV)."
        ));
    }
    Ok(format!("Injected {dll_name} into PID {pid} cleanly!"))
}

#[cfg(not(windows))]
pub fn inject_dll_into_pid(_pid: u32, _dll_path: &Path) -> Result<String, String> {
    Err("Live DLL injection is supported on Windows only.".into())
}

/// High-level 1-click standalone injection: stages built-in `M0ModMenu.dll` (or uses `custom_dll`)
/// and live-injects it into `pid` without touching any port's `dxgi.dll` or `options.ini`.
pub fn inject_standalone_m0(
    pid: u32,
    exe_name: &str,
    hw: &HardwareProfile,
    hk: HotkeySettings,
    custom_dll: Option<&Path>,
) -> Result<Vec<String>, String> {
    if custom_dll.is_none() {
        let loaded = find_loaded_m0_module_paths(pid);
        if !loaded.is_empty() {
            let (sanitized, _) = save_standalone_settings(hw, hk)?;
            let mut lines = vec![format!(
                "M0 is already loaded inside {exe_name} (PID {pid}) — syncing hotkeys live without duplicate injection."
            )];
            lines.extend(sync_hotkeys_to_loaded_m0_paths(&loaded, hw, sanitized));
            return Ok(lines);
        }
    }
    let mut log = Vec::new();
    let target_dll = if let Some(custom) = custom_dll {
        log.push(format!("Using custom standalone DLL: {}", custom.display()));
        custom.to_path_buf()
    } else {
        let stage_dir = standalone_stage_dir();
        let (staged, slines) = stage_standalone_bundle_at(&stage_dir, hw, hk)?;
        log.extend(slines);
        staged
    };
    let res = inject_dll_into_pid(pid, &target_dll)?;
    log.push(format!("{res} ({exe_name})"));
    if custom_dll.is_none() {
        log.push(format!(
            "UNIVERSAL STANDALONE READY! Press [{}] in {exe_name} to open GTA VI Mod Menu (zero dxgi.dll edits, [Insert] free).",
            vk_display_name(hk.trainer_vk),
        ));
    }
    Ok(log)
}

// ============================================================================
// Tequila, Suspect, Mandy & Leila Port Detection & M0 Install/Uninstall Helpers
// ============================================================================

fn clean_dir_input(raw: &Path) -> Option<PathBuf> {
    let trimmed = raw
        .to_string_lossy()
        .trim()
        .trim_matches('"')
        .trim_end_matches(['\\', '/'])
        .to_owned();
    if trimmed.is_empty() {
        return None;
    }
    Some(PathBuf::from(trimmed))
}

fn auto_detect_named_port<F>(
    folder_names: &[&str],
    local_app_names: &[&str],
    normalize: F,
) -> Option<PathBuf>
where
    F: Fn(&Path) -> Option<PathBuf>,
{
    let mut cands = Vec::new();
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        cands.push(dir.to_path_buf());
        if let Some(p1) = dir.parent() {
            cands.push(p1.to_path_buf());
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        cands.push(cwd.clone());
        for name in folder_names {
            cands.push(cwd.join(name));
        }
    }
    for name in folder_names {
        cands.push(PathBuf::from(r"D:\GTA VI v1.0.2.1").join(name));
        cands.push(PathBuf::from(r"D:\GTA VI").join(name));
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        let la = PathBuf::from(local);
        for name in local_app_names {
            cands.push(la.join(name));
        }
    }
    if let Some(profile) = std::env::var_os("USERPROFILE") {
        let up = PathBuf::from(profile);
        for name in folder_names {
            cands.push(up.join("Desktop").join(name));
            cands.push(up.join("Downloads").join(name));
        }
    }
    for c in cands {
        if let Some(found) = normalize(&c) {
            return Some(found);
        }
    }
    None
}

fn install_m0_mods_only_port(
    port_dir: &Path,
    port_label: &str,
    hw: &HardwareProfile,
    mut hk: HotkeySettings,
    preserve_mod_menu_only: bool,
) -> Result<Vec<String>, String> {
    let mods_dir = port_dir.join("mods");
    let m0_dir = port_dir.join("M0ModMenu");
    let trainer_dir = m0_dir.join("trainer");
    let dxgi_bytes = verify_payload(PAYLOAD_DXGI, meta::DXGI_RAW_LEN, "dxgi.dll")?;
    let rvas_bytes = verify_payload(PAYLOAD_RVAS, meta::RVAS_RAW_LEN, "rvas.json")?;
    let names_bytes = verify_payload(PAYLOAD_NAMES, meta::NAMES_RAW_LEN, "names.json")?;

    std::fs::create_dir_all(&mods_dir)
        .map_err(|e| format!("Failed creating {}: {e}", mods_dir.display()))?;
    std::fs::create_dir_all(&trainer_dir)
        .map_err(|e| format!("Failed creating {}: {e}", trainer_dir.display()))?;

    let dll_dst = mods_dir.join("M0ModMenu.dll");
    write_file_replacing_locked(&dll_dst, &dxgi_bytes, "mods\\M0ModMenu.dll")
        .map_err(|e| format!("{e} (close {port_label} before installing)"))?;
    write_file_replacing_locked(&trainer_dir.join("rvas.json"), &rvas_bytes, "rvas.json")?;
    write_file_replacing_locked(&trainer_dir.join("names.json"), &names_bytes, "names.json")?;

    if preserve_mod_menu_only {
        hk.mod_menu_only = true;
    }
    let mut cfg = if m0_dir.join("M0Config.ini").is_file() {
        BoostConfig::load(&m0_dir, hw)
    } else {
        BoostConfig::for_hardware(hw)
    };
    cfg.open_vk = hk.open_vk;
    cfg.trainer_vk = hk.trainer_vk;
    cfg.waypoint_vk = hk.waypoint_vk;
    cfg.open_pad = hk.open_pad;
    cfg.trainer_pad = hk.trainer_pad;
    cfg.waypoint_pad = hk.waypoint_pad;
    cfg.auto_check_updates = hk.auto_check_updates;
    cfg.auto_install_updates = hk.auto_install_updates;
    cfg.mod_menu_only = hk.mod_menu_only;
    cfg.language = hk.language;
    cfg.sanitize_guardrails();
    let saved_cfg = cfg
        .save(&m0_dir)
        .map_err(|e| format!("Failed saving M0Config.ini: {e}"))?;

    Ok(vec![
        format!("Installed {port_label} M0 Mod Menu -> {}", dll_dst.display()),
        format!("Deployed trainer RVAs & names -> {}", trainer_dir.display()),
        format!("Saved config -> {}", saved_cfg.display()),
    ])
}

/// Normalizes a Tequila install folder (`tequila.exe`, `tequila-portable.txt`, or `native\tequila-native.exe`).
pub fn normalize_tequila_dir(raw: &Path) -> Option<PathBuf> {
    let p = clean_dir_input(raw)?;
    if injector::is_tequila_root(&p) {
        return Some(p);
    }
    if let Some(parent) = p.parent()
        && injector::is_tequila_root(parent)
    {
        return Some(parent.to_path_buf());
    }
    for sub in ["Tequila", "tequila", "tequila-n", "tequila-win64"] {
        let c = p.join(sub);
        if injector::is_tequila_root(&c) {
            return Some(c);
        }
    }
    if let Ok(rd) = std::fs::read_dir(&p) {
        for entry in rd.flatten().take(32) {
            let child = entry.path();
            if child.is_dir()
                && entry
                    .file_name()
                    .to_string_lossy()
                    .to_ascii_lowercase()
                    .contains("tequila")
                && injector::is_tequila_root(&child)
            {
                return Some(child);
            }
        }
    }
    None
}

pub fn auto_detect_tequila_dir() -> Option<PathBuf> {
    auto_detect_named_port(
        &["Tequila", "tequila-win64"],
        &["tequila-n", "Tequila"],
        normalize_tequila_dir,
    )
}

pub fn is_m0_installed_tequila(dir: &Path) -> bool {
    is_m0_proxy_dll(&dir.join("dxgi.dll")) || dir.join("mods").join("M0ModMenu.dll").is_file()
}

pub fn install_m0_tequila(
    raw_path: &Path,
    hw: &HardwareProfile,
    hk: HotkeySettings,
) -> Result<Vec<String>, String> {
    let teq_dir = normalize_tequila_dir(raw_path).ok_or_else(|| {
        format!(
            "Could not find tequila.exe inside:\r\n{}",
            raw_path.display()
        )
    })?;
    if is_tequila_running() || is_larp_running() {
        return Err("Tequila / game process is running! Close the game first.".into());
    }
    // Tequila loads mods\*.dll natively and avoids clobbering any custom dxgi.dll / OptiScaler hook.
    let mut log = install_m0_mods_only_port(&teq_dir, "Tequila", hw, hk, false)?;
    log.push("Tequila ready: zero options.ini writes (uses LARP_* + data\\7952987A\\settings.ini).".into());
    Ok(log)
}

pub fn apply_preset_to_tequila(
    raw_path: &Path,
    hw: &HardwareProfile,
    hk: HotkeySettings,
    preset: PresetChoice,
) -> Result<Vec<String>, String> {
    let teq_dir = normalize_tequila_dir(raw_path)
        .ok_or_else(|| format!("Invalid Tequila folder: {}", raw_path.display()))?;
    let m0_dir = teq_dir.join("M0ModMenu");
    std::fs::create_dir_all(&m0_dir)
        .map_err(|e| format!("Failed creating {}: {e}", m0_dir.display()))?;
    let mut cfg = if m0_dir.join("M0Config.ini").is_file() {
        BoostConfig::load(&m0_dir, hw)
    } else {
        BoostConfig::for_hardware(hw)
    };
    cfg.language = hk.language;
    if preset == PresetChoice::StockClean {
        cfg.apply_preset(SmartPreset::StockClean, hw);
        cfg.save(&m0_dir)
            .map_err(|e| format!("Failed saving M0Config.ini: {e}"))?;
        return Ok(vec!["Tequila set to Stock Clean (0 M0 graphics intervention).".into()]);
    }
    if preset != PresetChoice::KeepCurrent {
        let sp = match preset {
            PresetChoice::MaxFpsSeriesS | PresetChoice::LowVramSafe => SmartPreset::MaxFpsSeriesS,
            PresetChoice::SeriesXBalanced => SmartPreset::SeriesXBalanced,
            PresetChoice::SmartBalanced => SmartPreset::SmartBalanced,
            PresetChoice::Ps5ProQuality => SmartPreset::Ps5ProQuality,
            PresetChoice::MaxVisualsRt
            | PresetChoice::MaxRtSeriesX2k
            | PresetChoice::MaxRtSeriesS2k
            | PresetChoice::MaxRtSeriesX4k
            | PresetChoice::MaxRtSeriesS4k
            | PresetChoice::Dlss5Neural => SmartPreset::MaxVisualsRt,
            PresetChoice::KeepCurrent | PresetChoice::StockClean => SmartPreset::SmartBalanced,
        };
        cfg.apply_preset(sp, hw);
    }
    cfg.sanitize_guardrails();
    cfg.save(&m0_dir)
        .map_err(|e| format!("Failed saving M0Config.ini: {e}"))?;
    let settings_ini = teq_dir.join("data").join("7952987A").join("settings.ini");
    let mut log = vec![format!(
        "Saved Tequila preset {:?} -> {}",
        preset,
        m0_dir.join("M0Config.ini").display()
    )];
    if settings_ini.is_file() {
        injector::sync_f10_settings_ini_at(&settings_ini, &cfg, hw)?;
        log.push(format!("Synced Tequila settings -> {}", settings_ini.display()));
    }
    Ok(log)
}

pub fn uninstall_m0_tequila(raw_path: &Path, purge_config: bool) -> Result<Vec<String>, String> {
    let teq_dir = normalize_tequila_dir(raw_path)
        .ok_or_else(|| format!("Invalid Tequila folder: {}", raw_path.display()))?;
    uninstall_m0_common(&teq_dir, &teq_dir, false, purge_config)
}

/// Extracts a numeric `(major, minor, patch)` version tuple from an EXE filename
/// (e.g. `Suspect-Native-3.3.0.exe` -> `(3, 3, 0)`, `Leila.V2.5.exe` -> `(2, 5, 0)`).
fn parse_exe_version_tuple(name: &str) -> (u32, u32, u32) {
    let lower = name.to_ascii_lowercase();
    let stem = lower.strip_suffix(".exe").unwrap_or(&lower);
    let mut nums = [0u32; 3];
    let mut idx = 0usize;
    let bytes = stem.as_bytes();
    let mut pos = 0usize;
    while pos < bytes.len() && idx < 3 {
        if bytes[pos].is_ascii_digit() {
            let start = pos;
            while pos < bytes.len() && bytes[pos].is_ascii_digit() {
                pos += 1;
            }
            if let Ok(v) = stem[start..pos].parse::<u32>() {
                nums[idx] = v;
                idx += 1;
            }
            if pos < bytes.len() && bytes[pos] == b'.' {
                pos += 1;
                continue;
            }
            if idx >= 1 {
                // Keep scanning only if we haven't seen a real dot-separated version yet.
                if idx == 1 && !stem[start..].contains('.') {
                    idx = 0;
                    nums = [0; 3];
                } else {
                    break;
                }
            }
        } else {
            pos += 1;
        }
    }
    (nums[0], nums[1], nums[2])
}

/// Finds the newest versioned `Suspect-Native-*.exe` in `native\` or root, falling back
/// to unversioned `suspect-native.exe`.
pub fn find_latest_suspect_native_exe(dir: &Path) -> Option<PathBuf> {
    let mut candidates: Vec<((u32, u32, u32), PathBuf)> = Vec::new();
    for scan_dir in [dir.join("native"), dir.to_path_buf()] {
        let Ok(rd) = std::fs::read_dir(&scan_dir) else {
            continue;
        };
        for entry in rd.flatten().take(48) {
            let p = entry.path();
            if !p.is_file() {
                continue;
            }
            let Some(n) = p.file_name().and_then(|s| s.to_str()) else {
                continue;
            };
            let low = n.to_ascii_lowercase();
            if low.starts_with("suspect-native-") && low.ends_with(".exe") {
                candidates.push((parse_exe_version_tuple(n), p));
            }
        }
    }
    if let Some((_, best)) = candidates
        .into_iter()
        .max_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)))
    {
        return Some(best);
    }
    [
        dir.join("native").join("suspect-native.exe"),
        dir.join("suspect-native.exe"),
    ]
    .into_iter()
    .find(|p| p.is_file())
}

/// Picks the preferred Suspect executable: official launcher -> newest `Suspect-Native-*.exe` -> classic.
pub fn suspect_launch_exe(dir: &Path) -> Option<PathBuf> {
    for p in [
        dir.join("Suspect-Launcher.exe"),
        dir.join("VIctory-Suspect-Launcher.exe"),
    ] {
        if p.is_file() {
            return Some(p);
        }
    }
    if let Some(native) = find_latest_suspect_native_exe(dir) {
        return Some(native);
    }
    [
        dir.join("classic").join("suspect-classic.exe"),
        dir.join("suspect-classic.exe"),
    ]
    .into_iter()
    .find(|p| p.is_file())
}

/// Checks whether a directory looks like a Suspect install (`Suspect-Launcher.exe`, `classic\suspect-classic.exe`, or `native\suspect-native*.exe`).
pub fn is_suspect_root(root: &Path) -> bool {
    if root.join("Suspect-Launcher.exe").is_file()
        || root.join("VIctory-Suspect-Launcher.exe").is_file()
        || root.join("classic").join("suspect-classic.exe").is_file()
        || root.join("native").join("suspect-native.exe").is_file()
        || root.join("suspect-classic.exe").is_file()
        || root.join("suspect-native.exe").is_file()
    {
        return true;
    }
    find_latest_suspect_native_exe(root).is_some()
}

pub fn normalize_suspect_dir(raw: &Path) -> Option<PathBuf> {
    let p = clean_dir_input(raw)?;
    if is_suspect_root(&p) {
        return Some(p);
    }
    if let Some(parent) = p.parent()
        && is_suspect_root(parent)
    {
        return Some(parent.to_path_buf());
    }
    for sub in ["Suspect", "suspect", "VIctory-Suspect"] {
        let c = p.join(sub);
        if is_suspect_root(&c) {
            return Some(c);
        }
    }
    if let Ok(rd) = std::fs::read_dir(&p) {
        for entry in rd.flatten().take(32) {
            let child = entry.path();
            if child.is_dir()
                && entry
                    .file_name()
                    .to_string_lossy()
                    .to_ascii_lowercase()
                    .contains("suspect")
                && is_suspect_root(&child)
            {
                return Some(child);
            }
        }
    }
    None
}

pub fn auto_detect_suspect_dir() -> Option<PathBuf> {
    auto_detect_named_port(
        &["Suspect", "VIctory-Suspect"],
        &["Suspect"],
        normalize_suspect_dir,
    )
}

pub fn is_m0_installed_suspect(dir: &Path) -> bool {
    dir.join("mods").join("M0ModMenu.dll").is_file()
        || is_m0_proxy_dll(&dir.join("dxgi.dll"))
        || is_m0_proxy_dll(&dir.join("classic").join("dxgi.dll"))
        || is_m0_proxy_dll(&dir.join("native").join("dxgi.dll"))
}

pub fn install_m0_suspect(
    raw_path: &Path,
    hw: &HardwareProfile,
    hk: HotkeySettings,
) -> Result<Vec<String>, String> {
    let dir = normalize_suspect_dir(raw_path)
        .ok_or_else(|| format!("Could not find Suspect install inside:\r\n{}", raw_path.display()))?;
    install_m0_mods_only_port(&dir, "Suspect", hw, hk, false)
}

pub fn uninstall_m0_suspect(raw_path: &Path, purge_config: bool) -> Result<Vec<String>, String> {
    let dir = normalize_suspect_dir(raw_path)
        .ok_or_else(|| format!("Invalid Suspect folder: {}", raw_path.display()))?;
    uninstall_m0_common(&dir, &dir, false, purge_config)
}

/// Checks whether a directory looks like a Mandy install (`mandy-launcher.exe`, `leonida.exe`, `Mandy.exe`, or `scripts\native\leonida-native.exe`).
pub fn is_mandy_root(root: &Path) -> bool {
    root.join("mandy-launcher.exe").is_file()
        || root.join("leonida.exe").is_file()
        || root.join("Mandy.exe").is_file()
        || root.join("mandy.exe").is_file()
        || root
            .join("scripts")
            .join("native")
            .join("leonida-native.exe")
            .is_file()
}

/// Picks the preferred Mandy executable (`mandy-launcher.exe` -> `leonida.exe` -> `Mandy.exe` -> `mandy.exe`).
pub fn mandy_launch_exe(dir: &Path) -> Option<PathBuf> {
    [
        dir.join("mandy-launcher.exe"),
        dir.join("leonida.exe"),
        dir.join("Mandy.exe"),
        dir.join("mandy.exe"),
    ]
    .into_iter()
    .find(|p| p.is_file())
}

pub fn normalize_mandy_dir(raw: &Path) -> Option<PathBuf> {
    let p = clean_dir_input(raw)?;
    if is_mandy_root(&p) {
        return Some(p);
    }
    if let Some(parent) = p.parent() {
        if is_mandy_root(parent) {
            return Some(parent.to_path_buf());
        }
        if let Some(grandparent) = parent.parent()
            && is_mandy_root(grandparent)
        {
            return Some(grandparent.to_path_buf());
        }
    }
    for sub in ["Mandy", "mandy", "mandy-win64"] {
        let c = p.join(sub);
        if is_mandy_root(&c) {
            return Some(c);
        }
    }
    if let Ok(rd) = std::fs::read_dir(&p) {
        for entry in rd.flatten().take(32) {
            let child = entry.path();
            if child.is_dir()
                && entry
                    .file_name()
                    .to_string_lossy()
                    .to_ascii_lowercase()
                    .contains("mandy")
                && is_mandy_root(&child)
            {
                return Some(child);
            }
        }
    }
    None
}

pub fn auto_detect_mandy_dir() -> Option<PathBuf> {
    auto_detect_named_port(&["Mandy", "mandy-win64"], &["Mandy", "mandy"], normalize_mandy_dir)
}

pub fn is_m0_installed_mandy(dir: &Path) -> bool {
    dir.join("mods").join("M0ModMenu.dll").is_file() || is_m0_proxy_dll(&dir.join("dxgi.dll"))
}

pub fn install_m0_mandy(
    raw_path: &Path,
    hw: &HardwareProfile,
    hk: HotkeySettings,
) -> Result<Vec<String>, String> {
    let dir = normalize_mandy_dir(raw_path)
        .ok_or_else(|| format!("Could not find Mandy.exe inside:\r\n{}", raw_path.display()))?;
    install_m0_mods_only_port(&dir, "Mandy", hw, hk, false)
}

pub fn uninstall_m0_mandy(raw_path: &Path, purge_config: bool) -> Result<Vec<String>, String> {
    let dir = normalize_mandy_dir(raw_path)
        .ok_or_else(|| format!("Invalid Mandy folder: {}", raw_path.display()))?;
    uninstall_m0_common(&dir, &dir, false, purge_config)
}

/// Normalizes a Leila portable install folder (`leila.exe` or `Leila.V*.exe`).
pub fn normalize_leila_dir(raw: &Path) -> Option<PathBuf> {
    let p = clean_dir_input(raw)?;
    if injector::is_leila_root(&p) {
        return Some(p);
    }
    if let Some(parent) = p.parent()
        && injector::is_leila_root(parent)
    {
        return Some(parent.to_path_buf());
    }
    for sub in ["Leila", "leila"] {
        let c = p.join(sub);
        if injector::is_leila_root(&c) {
            return Some(c);
        }
    }
    if let Ok(rd) = std::fs::read_dir(&p) {
        for entry in rd.flatten().take(32) {
            let child = entry.path();
            if child.is_dir()
                && entry
                    .file_name()
                    .to_string_lossy()
                    .to_ascii_lowercase()
                    .contains("leila")
                && injector::is_leila_root(&child)
            {
                return Some(child);
            }
        }
    }
    None
}

pub fn auto_detect_leila_dir() -> Option<PathBuf> {
    auto_detect_named_port(&["Leila", "leila"], &["Leila", "leila"], normalize_leila_dir)
}

pub fn is_m0_installed_leila(dir: &Path) -> bool {
    dir.join("mods").join("M0ModMenu.dll").is_file()
}

pub fn install_m0_leila(
    raw_path: &Path,
    hw: &HardwareProfile,
    hk: HotkeySettings,
) -> Result<Vec<String>, String> {
    let dir = normalize_leila_dir(raw_path)
        .ok_or_else(|| format!("Could not find leila.exe inside:\r\n{}", raw_path.display()))?;
    // Leila auto-loads mods\ and uses LEILA_* env vars, so keep M0 strictly in F4 Trainer-only mode.
    let mut log = install_m0_mods_only_port(&dir, "Leila", hw, hk, true)?;
    log.push("Leila isolation ON: mod_menu_only=1 (zero LARP_* env leakage into leila.exe).".into());
    Ok(log)
}

pub fn uninstall_m0_leila(raw_path: &Path, purge_config: bool) -> Result<Vec<String>, String> {
    let dir = normalize_leila_dir(raw_path)
        .ok_or_else(|| format!("Invalid Leila folder: {}", raw_path.display()))?;
    uninstall_m0_common(&dir, &dir, false, purge_config)
}

pub fn is_tequila_running() -> bool {
    find_running_process(&["tequila.exe", "tequila-native.exe", "game_scarlett_master.exe"])
        .is_some()
}

pub fn is_suspect_running() -> bool {
    find_running_process_matching(|p| {
        injector::is_suspect_exe_name(p) || p.eq_ignore_ascii_case("game_scarlett_master.exe")
    })
    .is_some()
}

pub fn is_mandy_running() -> bool {
    find_running_process(&[
        "leonida.exe",
        "leonida-native.exe",
        "Mandy.exe",
        "mandy.exe",
        "game_scarlett_master.exe",
    ])
    .is_some()
}

pub fn is_leila_running() -> bool {
    find_running_process_matching(|p| {
        injector::is_leila_exe_name(p) || p.eq_ignore_ascii_case("game_scarlett_master.exe")
    })
    .is_some()
}

/// Returns the executable path for `recklessfish/cnf-v2` (`bin\cnf.exe` or root `cnf.exe`).
pub fn cnf_exe_path(dir: &Path) -> Option<PathBuf> {
    let in_bin = dir.join("bin").join("cnf.exe");
    if in_bin.is_file() {
        return Some(in_bin);
    }
    let at_root = dir.join("cnf.exe");
    if at_root.is_file() {
        return Some(at_root);
    }
    None
}

/// Returns `%LOCALAPPDATA%\cnf`, where CNF v2 stores `game.txt`, `settings.ini`, `texture_cache`, and `zlib_cache`.
pub fn cnf_local_appdata_dir() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|l| PathBuf::from(l).join("cnf"))
}

/// Normalizes a CNF v2 install folder (`bin\cnf.exe` or root `cnf.exe`, including extracted `cnf-<hash>\` wrappers).
pub fn normalize_cnf_dir(raw: &Path) -> Option<PathBuf> {
    let p = clean_dir_input(raw)?;
    if p.file_name()
        .is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case("bin"))
        && let Some(parent) = p.parent()
        && parent.join("bin").join("cnf.exe").is_file()
    {
        return Some(parent.to_path_buf());
    }
    if injector::is_cnf_root(&p) {
        return Some(p);
    }
    if let Some(parent) = p.parent() {
        if injector::is_cnf_root(parent) {
            return Some(parent.to_path_buf());
        }
        if let Some(grandparent) = parent.parent()
            && injector::is_cnf_root(grandparent)
        {
            return Some(grandparent.to_path_buf());
        }
    }
    for sub in ["cnf", "CNF", "cnf-v2", "CNF-v2"] {
        let c = p.join(sub);
        if injector::is_cnf_root(&c) {
            return Some(c);
        }
    }
    if let Ok(rd) = std::fs::read_dir(&p) {
        for entry in rd.flatten().take(48) {
            let child = entry.path();
            if child.is_dir()
                && entry
                    .file_name()
                    .to_string_lossy()
                    .to_ascii_lowercase()
                    .starts_with("cnf")
                && injector::is_cnf_root(&child)
            {
                return Some(child);
            }
        }
    }
    None
}

/// Auto-detects an installed CNF v2 folder (including commit-named folders like `cnf-ee424ca0e9`).
pub fn auto_detect_cnf_dir() -> Option<PathBuf> {
    if let Some(found) = auto_detect_named_port(
        &["CNF", "cnf-v2", "cnf"],
        &["cnf", "cnf-v2"],
        normalize_cnf_dir,
    ) {
        return Some(found);
    }
    let mut bases = vec![
        PathBuf::from(r"D:\GTA VI v1.0.2.1"),
        PathBuf::from(r"D:\GTA VI"),
    ];
    if let Some(profile) = std::env::var_os("USERPROFILE") {
        let up = PathBuf::from(profile);
        bases.push(up.join("Desktop"));
        bases.push(up.join("Downloads"));
    }
    for base in bases {
        let Ok(rd) = std::fs::read_dir(&base) else {
            continue;
        };
        for entry in rd.flatten().take(48) {
            let p = entry.path();
            if !p.is_dir() {
                continue;
            }
            let low = entry.file_name().to_string_lossy().to_ascii_lowercase();
            if low.starts_with("cnf")
                && let Some(found) = normalize_cnf_dir(&p)
            {
                return Some(found);
            }
        }
    }
    None
}

pub fn is_cnf_running() -> bool {
    find_running_process(&["cnf.exe", "game_scarlett_master.exe"]).is_some()
}

pub fn is_m0_installed_cnf(dir: &Path) -> bool {
    is_m0_proxy_dll(&dir.join("bin").join("dxgi.dll"))
        || is_m0_proxy_dll(&dir.join("dxgi.dll"))
        || dir.join("mods").join("M0ModMenu.dll").is_file()
}

/// Ensures `%LOCALAPPDATA%\cnf\game.txt` points to an existing `game_scarlett_master.exe`.
/// Returns `Ok(Some(exe_path))` when already valid or auto-linked, `Ok(None)` if not found.
pub fn ensure_cnf_game_txt(
    cnf_dir: &Path,
    fallback_game_dirs: &[PathBuf],
) -> Result<Option<PathBuf>, String> {
    let Some(data_dir) = cnf_local_appdata_dir() else {
        return Ok(None);
    };
    let game_txt = data_dir.join("game.txt");
    if let Ok(existing) = std::fs::read_to_string(&game_txt) {
        let trimmed = existing.trim().trim_matches('"');
        if !trimmed.is_empty() {
            let ep = PathBuf::from(trimmed);
            if ep.is_file() {
                return Ok(Some(ep));
            }
        }
    }
    let mut cands: Vec<PathBuf> = Vec::new();
    if let Some(parent) = cnf_dir.parent() {
        cands.push(parent.join("game_scarlett_master.exe"));
    }
    for d in fallback_game_dirs {
        cands.push(d.join("game_scarlett_master.exe"));
        if let Some(parent) = d.parent() {
            cands.push(parent.join("game_scarlett_master.exe"));
        }
    }
    cands.push(PathBuf::from(r"D:\GTA VI v1.0.2.1\game_scarlett_master.exe"));
    cands.push(PathBuf::from(r"D:\GTA VI\game_scarlett_master.exe"));
    if let Some(found) = cands.into_iter().find(|p| p.is_file()) {
        std::fs::create_dir_all(&data_dir)
            .map_err(|e| format!("Failed creating {}: {e}", data_dir.display()))?;
        let text = format!("{}\n", found.display());
        m0_mod_menu::config::atomic_write_text(&game_txt, &text)
            .map_err(|e| format!("Failed writing {}: {e}", game_txt.display()))?;
        return Ok(Some(found));
    }
    Ok(None)
}

/// Installs M0 Mod Menu as a safe `dxgi.dll` proxy beside `cnf.exe` (chaining any existing
/// third-party `dxgi.dll` -> `dxgi_chain.dll`) without touching signed `sl.*.dll` or `options.ini`.
pub fn install_m0_cnf(
    raw_path: &Path,
    hw: &HardwareProfile,
    mut hk: HotkeySettings,
) -> Result<Vec<String>, String> {
    let cnf_dir = normalize_cnf_dir(raw_path).ok_or_else(|| {
        format!(
            "Could not find bin\\cnf.exe or cnf.exe inside:\r\n{}",
            raw_path.display()
        )
    })?;
    if is_cnf_running() {
        return Err("CNF / game_scarlett_master.exe is running! Close the game first.".into());
    }
    let exe_path = cnf_exe_path(&cnf_dir)
        .ok_or_else(|| format!("Missing cnf.exe inside {}", cnf_dir.display()))?;
    let exe_dir = exe_path.parent().unwrap_or(&cnf_dir).to_path_buf();
    let m0_dir = cnf_dir.join("M0ModMenu");
    let trainer_dir = m0_dir.join("trainer");

    let dxgi_bytes = verify_payload(PAYLOAD_DXGI, meta::DXGI_RAW_LEN, "dxgi.dll")?;
    let rvas_bytes = verify_payload(PAYLOAD_RVAS, meta::RVAS_RAW_LEN, "rvas.json")?;
    let names_bytes = verify_payload(PAYLOAD_NAMES, meta::NAMES_RAW_LEN, "names.json")?;

    std::fs::create_dir_all(&trainer_dir)
        .map_err(|e| format!("Failed creating {}: {e}", trainer_dir.display()))?;

    let mut log = Vec::new();
    let dst_dll = exe_dir.join("dxgi.dll");
    let chain_dll = exe_dir.join("dxgi_chain.dll");
    if dst_dll.is_file() && !is_m0_proxy_dll(&dst_dll) {
        if chain_dll.is_file() {
            let _ = remove_or_retire_locked_file(&chain_dll, "old dxgi_chain.dll");
        }
        std::fs::rename(&dst_dll, &chain_dll)
            .map_err(|e| format!("Failed chaining existing dxgi.dll -> dxgi_chain.dll: {e}"))?;
        log.push("Chained existing third-party dxgi.dll -> dxgi_chain.dll.".into());
    }
    write_file_replacing_locked(&dst_dll, &dxgi_bytes, "dxgi.dll")
        .map_err(|e| format!("{e} (close CNF before installing)"))?;
    write_file_replacing_locked(&trainer_dir.join("rvas.json"), &rvas_bytes, "rvas.json")?;
    write_file_replacing_locked(&trainer_dir.join("names.json"), &names_bytes, "names.json")?;

    hk.mod_menu_only = true;
    let mut cfg = if m0_dir.join("M0Config.ini").is_file() {
        BoostConfig::load(&m0_dir, hw)
    } else {
        BoostConfig::for_hardware(hw)
    };
    cfg.open_vk = hk.open_vk;
    cfg.trainer_vk = hk.trainer_vk;
    cfg.waypoint_vk = hk.waypoint_vk;
    cfg.open_pad = hk.open_pad;
    cfg.trainer_pad = hk.trainer_pad;
    cfg.waypoint_pad = hk.waypoint_pad;
    cfg.auto_check_updates = hk.auto_check_updates;
    cfg.auto_install_updates = hk.auto_install_updates;
    cfg.mod_menu_only = true;
    cfg.disable_eco_qos = true;
    cfg.high_res_timer_1ms = true;
    cfg.keep_awake = true;
    cfg.language = hk.language;
    cfg.sanitize_guardrails();
    let saved_cfg = cfg
        .save(&m0_dir)
        .map_err(|e| format!("Failed saving M0Config.ini: {e}"))?;

    log.push(format!("Installed CNF v2 M0 DXGI proxy -> {}", dst_dll.display()));
    log.push(format!("Deployed trainer RVAs & names -> {}", trainer_dir.display()));
    log.push(format!(
        "Saved CNF config (Picture Studio + F4 Trainer + OS Governor, zero LARP_* leakage) -> {}",
        saved_cfg.display()
    ));
    if let Ok(Some(game_exe)) = ensure_cnf_game_txt(&cnf_dir, &[]) {
        log.push(format!("CNF game.txt linked -> {}", game_exe.display()));
    }
    log.push("Signed Streamline DLLs (sl.*.dll) & CNF caches left untouched.".into());
    Ok(log)
}

pub fn uninstall_m0_cnf(raw_path: &Path, purge_config: bool) -> Result<Vec<String>, String> {
    let cnf_dir = normalize_cnf_dir(raw_path)
        .ok_or_else(|| format!("Invalid CNF folder: {}", raw_path.display()))?;
    if is_cnf_running() {
        return Err("CNF / game_scarlett_master.exe is running! Close the game first.".into());
    }
    let exe_dir = cnf_exe_path(&cnf_dir)
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| cnf_dir.clone());
    let mut log = uninstall_m0_common(&cnf_dir, &exe_dir, true, purge_config)?;
    if let Some(last) = log.last_mut() {
        *last = "CNF v2 M0 uninstall complete (%LOCALAPPDATA%\\cnf caches & signed Streamline DLLs untouched).".into();
    }
    Ok(log)
}

pub fn apply_preset_to_cnf(
    raw_path: &Path,
    hw: &HardwareProfile,
    mut hk: HotkeySettings,
    preset: PresetChoice,
) -> Result<Vec<String>, String> {
    let cnf_dir = normalize_cnf_dir(raw_path)
        .ok_or_else(|| format!("Invalid CNF folder: {}", raw_path.display()))?;
    let m0_dir = cnf_dir.join("M0ModMenu");
    std::fs::create_dir_all(&m0_dir)
        .map_err(|e| format!("Failed creating {}: {e}", m0_dir.display()))?;
    let mut cfg = if m0_dir.join("M0Config.ini").is_file() {
        BoostConfig::load(&m0_dir, hw)
    } else {
        BoostConfig::for_hardware(hw)
    };
    hk.mod_menu_only = true;
    cfg.mod_menu_only = true;
    cfg.language = hk.language;
    cfg.disable_eco_qos = true;
    cfg.high_res_timer_1ms = true;
    cfg.keep_awake = true;
    if preset == PresetChoice::StockClean {
        cfg.apply_preset(SmartPreset::StockClean, hw);
        cfg.mod_menu_only = true;
    } else if preset != PresetChoice::KeepCurrent {
        let sp = match preset {
            PresetChoice::MaxFpsSeriesS | PresetChoice::LowVramSafe => SmartPreset::MaxFpsSeriesS,
            PresetChoice::SeriesXBalanced => SmartPreset::SeriesXBalanced,
            PresetChoice::SmartBalanced => SmartPreset::SmartBalanced,
            PresetChoice::Ps5ProQuality => SmartPreset::Ps5ProQuality,
            _ => SmartPreset::MaxVisualsRt,
        };
        cfg.apply_preset(sp, hw);
        cfg.mod_menu_only = true;
    }
    cfg.sanitize_guardrails();
    cfg.save(&m0_dir)
        .map_err(|e| format!("Failed saving M0Config.ini: {e}"))?;
    Ok(vec![format!(
        "Saved CNF v2 preset {:?} (OS Governor + Picture Studio, zero options.ini/LARP_* writes) -> {}",
        preset,
        m0_dir.join("M0Config.ini").display()
    )])
}

#[cfg(windows)]
pub fn launch_cnf_game(raw_path: &Path, safe_launch: bool) -> Result<String, String> {
    let cnf_dir = normalize_cnf_dir(raw_path).ok_or_else(|| {
        format!(
            "Select a valid CNF v2 folder first (expected bin\\cnf.exe or cnf.exe in {}).",
            raw_path.display()
        )
    })?;
    if is_cnf_running() {
        return Err("CNF / game_scarlett_master.exe is already running!".into());
    }
    let game_exe = ensure_cnf_game_txt(&cnf_dir, &[])?;
    let exe_path = cnf_exe_path(&cnf_dir)
        .ok_or_else(|| format!("Missing cnf.exe inside {}", cnf_dir.display()))?;
    let exe_dir = exe_path.parent().unwrap_or(&cnf_dir);
    remove_zone_identifier(&exe_path);
    remove_zone_identifier(&exe_dir.join("dxgi.dll"));
    if let Ok(rd) = std::fs::read_dir(exe_dir) {
        for entry in rd.flatten().take(96) {
            let n = entry.file_name().to_string_lossy().to_ascii_lowercase();
            if n.starts_with("sl.") && n.ends_with(".dll") {
                remove_zone_identifier(&entry.path());
            }
        }
    }
    let launch_cmd = cnf_dir.join("launch.cmd");
    if (safe_launch || game_exe.is_none()) && launch_cmd.is_file() {
        remove_zone_identifier(&launch_cmd);
        use std::os::windows::process::CommandExt;
        use std::process::Stdio;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        let mut cmd = std::process::Command::new("cmd.exe");
        cmd.args(["/c", &launch_cmd.display().to_string()])
            .current_dir(&cnf_dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NEW_PROCESS_GROUP);
        scrub_larp_env(&mut cmd);
        cmd.env("CNF_LOG_DIR", cnf_dir.join("logs"))
            .env_remove("CNF_NO_TEXTURE_CACHE")
            .env_remove("CNF_NO_ZLIB_CACHE");
        cmd.spawn()
            .map_err(|e| format!("Failed launching {}: {e}", launch_cmd.display()))?;
        return Ok("Launched CNF v2 via launch.cmd (texture & zlib caches enabled)!".into());
    }
    let game_exe = game_exe.ok_or_else(|| {
        "CNF game.txt is not configured and game_scarlett_master.exe was not found. Click LINK GAME or run configure.cmd first.".to_owned()
    })?;
    use std::os::windows::process::CommandExt;
    use std::process::Stdio;
    const ABOVE_NORMAL_PRIORITY_CLASS: u32 = 0x0000_8000;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
    let mut cmd = std::process::Command::new(&exe_path);
    cmd.arg(&game_exe)
        .current_dir(&cnf_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(ABOVE_NORMAL_PRIORITY_CLASS | CREATE_NEW_PROCESS_GROUP);
    scrub_larp_env(&mut cmd);
    cmd.env("CNF_LOG_DIR", cnf_dir.join("logs"))
        .env_remove("CNF_NO_TEXTURE_CACHE")
        .env_remove("CNF_NO_ZLIB_CACHE");
    cmd.spawn()
        .map_err(|e| format!("Failed launching {}: {e}", exe_path.display()))?;
    Ok(format!(
        "Launched CNF v2 Direct Play ({} -> {}) with Above-Normal priority & caches ON!",
        exe_path.display(),
        game_exe.display()
    ))
}

#[cfg(not(windows))]
pub fn launch_cnf_game(_raw_path: &Path, _safe_launch: bool) -> Result<String, String> {
    Err("Direct CNF launch is supported on Windows only.".into())
}

fn find_tequila_game_dir(teq_dir: &Path, cfg_txt: &str) -> Option<PathBuf> {
    json_extract_string_field(cfg_txt, "gameDir")
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .filter(|p| p.join("game_scarlett_master.exe").is_file())
        .or_else(|| {
            teq_dir
                .parent()
                .filter(|p| p.join("game_scarlett_master.exe").is_file())
                .map(Path::to_path_buf)
        })
        .or_else(|| {
            teq_dir
                .join("game_scarlett_master.exe")
                .is_file()
                .then(|| teq_dir.to_path_buf())
        })
}

fn find_leila_exe(dir: &Path) -> Option<PathBuf> {
    let primary = dir.join("leila.exe");
    if primary.is_file() {
        return Some(primary);
    }
    let rd = std::fs::read_dir(dir).ok()?;
    let mut best: Option<((u32, u32, u32), PathBuf)> = None;
    for entry in rd.flatten().take(48) {
        let p = entry.path();
        if p.is_file()
            && let Some(n) = p.file_name().and_then(|s| s.to_str())
            && injector::is_leila_exe_name(n)
            && n.to_ascii_lowercase().ends_with(".exe")
        {
            let ver = parse_exe_version_tuple(n);
            let replace = match &best {
                None => true,
                Some((bv, bp)) => ver > *bv || (ver == *bv && p > *bp),
            };
            if replace {
                best = Some((ver, p));
            }
        }
    }
    best.map(|(_, p)| p)
}

/// Launches Tequila cleanly as a **single** process (`tequila.exe run ... --execute`),
/// falling back to `tequila-launcher.exe` ONLY if `game_scarlett_master.exe` cannot be located.
#[cfg(windows)]
pub fn launch_tequila_game(raw_path: &Path, series_s: bool) -> Result<String, String> {
    let teq_dir = normalize_tequila_dir(raw_path)
        .ok_or_else(|| format!("Select a valid Tequila folder first ({}).", raw_path.display()))?;
    if is_tequila_running() || is_larp_running() {
        return Err("Tequila / game process is already running! Close it first.".into());
    }
    let teq_exe = teq_dir.join("tequila.exe");
    let cfg_txt = std::fs::read_to_string(teq_dir.join("launcher-config.json")).unwrap_or_default();
    let Some(game_dir) = find_tequila_game_dir(&teq_dir, &cfg_txt) else {
        let launcher = teq_dir.join("tequila-launcher.exe");
        if launcher.is_file() {
            remove_zone_identifier(&launcher);
            launch_local_executable(&launcher)?;
            return Ok(format!("Opened Tequila Launcher ({}).", launcher.display()));
        }
        return Err("Could not locate game_scarlett_master.exe for Tequila (set gameDir in launcher-config.json).".into());
    };
    if !teq_exe.is_file() {
        return Err(format!("tequila.exe not found inside {}.", teq_dir.display()));
    }
    let data_dir = json_extract_string_field(&cfg_txt, "dataDir")
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| teq_dir.join("data"));
    let cache_dir = json_extract_string_field(&cfg_txt, "cacheDir")
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| teq_dir.join("cache"));
    let shader_replace = json_extract_string_field(&cfg_txt, "shaderReplace")
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| teq_dir.join("shader-replace"));
    let console = if series_s { "series-s" } else { "series-x" };
    let _ = std::fs::create_dir_all(&data_dir);
    let _ = std::fs::create_dir_all(&cache_dir);

    use std::os::windows::process::CommandExt;
    use std::process::Stdio;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;

    let logs_dir = teq_dir.join("logs");
    let _ = std::fs::create_dir_all(&logs_dir);
    let (stdout_io, stderr_io) = match std::fs::File::create(logs_dir.join("m0-direct-play.log")) {
        Ok(out_f) => match out_f.try_clone() {
            Ok(err_f) => (Stdio::from(out_f), Stdio::from(err_f)),
            Err(_) => (Stdio::from(out_f), Stdio::null()),
        },
        Err(_) => (Stdio::null(), Stdio::null()),
    };

    remove_zone_identifier(&teq_exe);
    let mut cmd = std::process::Command::new(&teq_exe);
    cmd.arg("run")
        .arg(game_dir.join("game_scarlett_master.exe"))
        .arg("--execute")
        .arg("--console")
        .arg(console)
        .current_dir(&teq_dir)
        .stdin(Stdio::null())
        .stdout(stdout_io)
        .stderr(stderr_io)
        .creation_flags(CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP);
    scrub_larp_env(&mut cmd);
    cmd.env("LARP_GAME_DIR", &game_dir)
        .env("LARP_DATA_DIR", &data_dir)
        .env("LARP_CACHE_DIR", &cache_dir);
    if shader_replace.is_dir() {
        cmd.env("LARP_SHADER_REPLACE", &shader_replace);
    }
    cmd.spawn()
        .map_err(|e| format!("Failed launching {}: {e}", teq_exe.display()))?;
    Ok(format!("Launched Tequila Direct Play ({console}) — log: logs\\m0-direct-play.log!"))
}

#[cfg(not(windows))]
pub fn launch_tequila_game(_raw_path: &Path, _series_s: bool) -> Result<String, String> {
    Err("Tequila launch is supported on Windows only.".into())
}

/// Launches Suspect cleanly (single process: official launcher or direct engine exe).
#[cfg(windows)]
pub fn launch_suspect_game(raw_path: &Path, _series_s: bool) -> Result<String, String> {
    let dir = normalize_suspect_dir(raw_path)
        .ok_or_else(|| format!("Select a valid Suspect folder first ({}).", raw_path.display()))?;
    if is_suspect_running() {
        return Err("Suspect / game process is already running! Close it first.".into());
    }
    let exe = suspect_launch_exe(&dir)
        .ok_or_else(|| format!("No Suspect executable found inside {}.", dir.display()))?;
    remove_zone_identifier(&exe);
    let mut cmd = std::process::Command::new(&exe);
    cmd.current_dir(&dir);
    scrub_larp_env(&mut cmd);
    cmd.spawn()
        .map_err(|e| format!("Failed launching {}: {e}", exe.display()))?;
    Ok(format!("Launched Suspect ({})!", exe.display()))
}

#[cfg(not(windows))]
pub fn launch_suspect_game(_raw_path: &Path, _series_s: bool) -> Result<String, String> {
    Err("Suspect launch is supported on Windows only.".into())
}

/// Launches Mandy cleanly (single process with scrubbed `LARP_*` env).
#[cfg(windows)]
pub fn launch_mandy_game(raw_path: &Path, _series_s: bool) -> Result<String, String> {
    let dir = normalize_mandy_dir(raw_path)
        .ok_or_else(|| format!("Select a valid Mandy folder first ({}).", raw_path.display()))?;
    if is_mandy_running() {
        return Err("Mandy / game process is already running! Close it first.".into());
    }
    let exe = mandy_launch_exe(&dir)
        .ok_or_else(|| format!("mandy-launcher.exe / leonida.exe / Mandy.exe not found inside {}.", dir.display()))?;
    remove_zone_identifier(&exe);
    let mut cmd = std::process::Command::new(&exe);
    cmd.current_dir(&dir);
    scrub_larp_env(&mut cmd);
    cmd.spawn()
        .map_err(|e| format!("Failed launching {}: {e}", exe.display()))?;
    Ok(format!("Launched Mandy ({})!", exe.display()))
}

#[cfg(not(windows))]
pub fn launch_mandy_game(_raw_path: &Path, _series_s: bool) -> Result<String, String> {
    Err("Mandy launch is supported on Windows only.".into())
}

/// Launches Leila cleanly (single portable process with scrubbed `LARP_*` env so `LEILA_*` stays isolated).
#[cfg(windows)]
pub fn launch_leila_game(raw_path: &Path, _series_s: bool) -> Result<String, String> {
    let dir = normalize_leila_dir(raw_path)
        .ok_or_else(|| format!("Select a valid Leila folder first ({}).", raw_path.display()))?;
    if is_leila_running() {
        return Err("Leila / game process is already running! Close it first.".into());
    }
    let exe = find_leila_exe(&dir)
        .ok_or_else(|| format!("leila.exe not found inside {}.", dir.display()))?;
    remove_zone_identifier(&exe);
    let mut cmd = std::process::Command::new(&exe);
    cmd.current_dir(&dir);
    scrub_larp_env(&mut cmd);
    cmd.spawn()
        .map_err(|e| format!("Failed launching {}: {e}", exe.display()))?;
    Ok(format!("Launched Leila ({}, isolated LEILA_* env)!", exe.display()))
}

#[cfg(not(windows))]
pub fn launch_leila_game(_raw_path: &Path, _series_s: bool) -> Result<String, String> {
    Err("Leila launch is supported on Windows only.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_payload_integrity_and_full_install_uninstall_roundtrip() {
        // 1. Verify embedded uncompressed dxgi.dll is a valid PE with M0ModMenuProxyMarker
        let dll = verify_payload(PAYLOAD_DXGI, meta::DXGI_RAW_LEN, "dxgi.dll").unwrap();
        assert_eq!(&dll[0..2], b"MZ");
        assert!(contains_bytes(dll, b"M0ModMenuProxyMarker"));

        // 2. Verify full install + third-party chaining + protagonist-swap migration + clean uninstall
        let tmp = std::env::temp_dir().join(format!("m0_setup_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let larp = tmp.join("Larp");
        std::fs::create_dir_all(larp.join("bin")).unwrap();
        std::fs::create_dir_all(larp.join("mods")).unwrap();
        std::fs::write(larp.join("bin").join("larp.exe"), b"MZdummy").unwrap();
        std::fs::write(larp.join("bin").join("dxgi.dll"), b"MZthirdparty-reshade").unwrap();
        std::fs::write(larp.join("mods").join("protagonist-swap.dll"), b"MZoldswap").unwrap();
        std::fs::write(larp.join("mods").join("protagonist-swap.ini"), b"lucia=vicki\n").unwrap();
        std::fs::create_dir_all(larp.join("larpBoost").join("neural")).unwrap();
        std::fs::write(larp.join("larpBoost").join("neural").join("nvngx.dll"), b"MZnr").unwrap();
        std::fs::write(larp.join("larpBoost").join("neural").join("nvngx_dlssnr.dll"), b"MZnr2").unwrap();

        // Normalize works from parent folder too!
        assert_eq!(normalize_larp_dir(&tmp), Some(larp.clone()));

        let hw = HardwareProfile::default();
        let custom_hk = HotkeySettings {
            open_vk: 0x24,     // Home
            trainer_vk: 0x7A,  // F11
            waypoint_vk: 0x7B, // F12
            open_pad: m0_mod_menu::gamepad::PAD_LB | m0_mod_menu::gamepad::PAD_RB,
            trainer_pad: m0_mod_menu::gamepad::PAD_TOUCHPAD,
            waypoint_pad: m0_mod_menu::gamepad::PAD_L3 | m0_mod_menu::gamepad::PAD_R3,
            auto_check_updates: false,
            auto_install_updates: false,
            mod_menu_only: false,
            language: Language::Chinese,
        };
        let ilog = install_m0(&tmp, &hw, custom_hk).expect("install M0");
        assert!(!ilog.is_empty());
        assert!(is_m0_installed(&larp));
        assert_eq!(load_hotkeys_from_larp(&larp, &hw), custom_hk);

        // Standalone hotkey & language update persists cleanly without reinstalling
        let updated_hk = HotkeySettings {
            open_vk: 0x2D,    // Insert
            trainer_vk: 0x72, // F3
            waypoint_vk: 0x00, // Off
            open_pad: m0_mod_menu::gamepad::DEFAULT_OPEN_PAD,
            trainer_pad: m0_mod_menu::gamepad::DEFAULT_TRAINER_PAD,
            waypoint_pad: 0,
            auto_check_updates: true,
            auto_install_updates: true,
            mod_menu_only: false,
            language: Language::Turkish,
        };
        let (saved_hk, _) = save_hotkeys_to_larp(&larp, &hw, updated_hk).expect("save hotkeys");
        assert_eq!(saved_hk, updated_hk);
        assert_eq!(load_hotkeys_from_larp(&larp, &hw), updated_hk);
        assert_eq!(
            std::fs::read(larp.join("bin").join("dxgi_chain.dll")).unwrap(),
            b"MZthirdparty-reshade"
        );
        assert!(larp.join("M0ModMenu").join("trainer").join("rvas.json").is_file());
        assert!(larp.join("M0ModMenu").join("trainer").join("names.json").is_file());
        assert!(larp.join("M0ModMenu").join("trainer").join("protagonist-swap.ini").is_file());
        assert!(larp.join("M0ModMenu").join("neural").join("nvngx.dll").is_file());
        assert!(larp.join("M0ModMenu").join("neural").join("nvngx_dlssnr.dll").is_file());
        assert!(!larp.join("mods").join("protagonist-swap.dll").exists());
        assert!(larp.join("mods").join("protagonist-swap.dll.disabled-by-m0").is_file());

        // Verify Setup Preset Apply + Series X / Series S launcher resolution
        std::fs::write(larp.join("series-x.cmd"), b"@echo off\r\n").unwrap();
        std::fs::write(larp.join("series-s.cmd"), b"@echo off\r\n").unwrap();
        let lx = resolve_larp_launcher(&larp, false).expect("resolve series-x.cmd");
        let ls = resolve_larp_launcher(&larp, true).expect("resolve series-s.cmd");
        assert_eq!(lx, LarpLauncher::BatchScript(larp.join("series-x.cmd")));
        assert_eq!(ls, LarpLauncher::BatchScript(larp.join("series-s.cmd")));

        let mut hw_4k = hw.clone();
        hw_4k.display_w = 3840;
        hw_4k.display_h = 2160;
        hw_4k.display_hz = 144;
        let plog = apply_preset_to_larp(&larp, &hw_4k, updated_hk, PresetChoice::MaxRtSeriesX4k)
            .expect("apply MaxRtSeriesX4k preset");
        assert!(!plog.is_empty());
        assert_eq!(
            load_preset_from_larp(&larp, &hw_4k),
            PresetChoice::MaxRtSeriesX4k
        );
        let f10_txt = std::fs::read_to_string(
            larp.join("data").join("7952987A").join("settings.ini"),
        )
        .expect("synced settings.ini");
        assert!(f10_txt.contains("resolution = 3840x2160"));

        // Uninstall restores third-party dxgi.dll & protagonist-swap.dll cleanly
        let ulog = uninstall_m0(&larp, true).expect("uninstall M0");
        assert!(!ulog.is_empty());
        assert!(!is_m0_installed(&larp));
        assert_eq!(
            std::fs::read(larp.join("bin").join("dxgi.dll")).unwrap(),
            b"MZthirdparty-reshade"
        );
        assert!(larp.join("mods").join("protagonist-swap.dll").is_file());
        assert!(!larp.join("M0ModMenu").exists());

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn dlss5_zip_extractor_verifies_crc32_and_blocks_zip_slip() {
        let tmp = std::env::temp_dir().join(format!("m0_zip_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        let entries: &[(&str, &[u8], bool)] = &[
            ("nvngx.dll", b"MZ-fake-dlss5-host-payload-0123456789", true),
            ("nested/nvngx_dlssnr.dll", b"MZ-fake-dlssnr-weights-abcdef", false),
            ("../evil.dll", b"should-never-extract", false),
        ];

        let mut zip = Vec::<u8>::new();
        let mut cd = Vec::<u8>::new();
        for &(name, raw, deflate) in entries {
            let lfh_off = zip.len() as u32;
            let crc = crc32_ieee(raw);
            let (method, comp): (u16, Vec<u8>) = if deflate {
                let mut out = vec![0u8; raw.len() + 64];
                let mut cfg = zlib_rs::DeflateConfig::new(6);
                cfg.window_bits = -15;
                let (sl, rc) = zlib_rs::compress_slice(&mut out, raw, cfg);
                assert_eq!(rc, zlib_rs::ReturnCode::Ok);
                (8, sl.to_vec())
            } else {
                (0, raw.to_vec())
            };
            let nb = name.as_bytes();
            // Local file header
            zip.extend_from_slice(b"PK\x03\x04");
            zip.extend_from_slice(&20u16.to_le_bytes());
            zip.extend_from_slice(&0u16.to_le_bytes());
            zip.extend_from_slice(&method.to_le_bytes());
            zip.extend_from_slice(&0u32.to_le_bytes());
            zip.extend_from_slice(&crc.to_le_bytes());
            zip.extend_from_slice(&(comp.len() as u32).to_le_bytes());
            zip.extend_from_slice(&(raw.len() as u32).to_le_bytes());
            zip.extend_from_slice(&(nb.len() as u16).to_le_bytes());
            zip.extend_from_slice(&0u16.to_le_bytes());
            zip.extend_from_slice(nb);
            zip.extend_from_slice(&comp);

            // Central directory header
            cd.extend_from_slice(b"PK\x01\x02");
            cd.extend_from_slice(&20u16.to_le_bytes());
            cd.extend_from_slice(&20u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&method.to_le_bytes());
            cd.extend_from_slice(&0u32.to_le_bytes());
            cd.extend_from_slice(&crc.to_le_bytes());
            cd.extend_from_slice(&(comp.len() as u32).to_le_bytes());
            cd.extend_from_slice(&(raw.len() as u32).to_le_bytes());
            cd.extend_from_slice(&(nb.len() as u16).to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u32.to_le_bytes());
            cd.extend_from_slice(&lfh_off.to_le_bytes());
            cd.extend_from_slice(nb);
        }
        let cd_off = zip.len() as u32;
        let cd_len = cd.len() as u32;
        zip.extend_from_slice(&cd);
        // EOCD
        zip.extend_from_slice(b"PK\x05\x06");
        zip.extend_from_slice(&0u16.to_le_bytes());
        zip.extend_from_slice(&0u16.to_le_bytes());
        zip.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        zip.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        zip.extend_from_slice(&cd_len.to_le_bytes());
        zip.extend_from_slice(&cd_off.to_le_bytes());
        zip.extend_from_slice(&0u16.to_le_bytes());

        let zip_path = tmp.join("test.zip");
        std::fs::write(&zip_path, &zip).unwrap();
        let out_dir = tmp.join("neural");
        let extracted = extract_dlss5_zip(&zip_path, &out_dir).expect("extract zip");
        assert_eq!(extracted.len(), 2);
        assert_eq!(
            std::fs::read(out_dir.join("nvngx.dll")).unwrap(),
            b"MZ-fake-dlss5-host-payload-0123456789"
        );
        assert_eq!(
            std::fs::read(out_dir.join("nvngx_dlssnr.dll")).unwrap(),
            b"MZ-fake-dlssnr-weights-abcdef"
        );
        assert!(!tmp.join("evil.dll").exists());
        assert!(!out_dir.join("evil.dll").exists());

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn direct_larp_launcher_handles_variants_validates_game_dir_and_executes_special_char_cmd() {
        let tmp = std::env::temp_dir().join(format!(
            "m0_launch_test (4K & spaces)_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&tmp);
        let larp = tmp.join("Larp");
        let game = tmp.join("GTA VI");
        std::fs::create_dir_all(larp.join("bin")).unwrap();
        std::fs::create_dir_all(&game).unwrap();
        std::fs::write(larp.join("bin").join("larp.exe"), b"MZ").unwrap();

        // 1. launch.ps1 fallback when no .cmd exists + game-dir.txt preflight validation
        std::fs::write(
            larp.join("bin").join("launch.ps1"),
            "$gameFile = Join-Path $here 'game-dir.txt'\r\n",
        )
        .unwrap();
        assert_eq!(
            resolve_larp_launcher(&larp, true).unwrap(),
            LarpLauncher::PowerShellScript {
                script: larp.join("bin").join("launch.ps1"),
                series_s: true,
            }
        );
        // Missing game-dir.txt must produce actionable configure.cmd diagnostic
        assert!(validate_larp_game_dir_if_needed(&larp).is_err());
        // Invalid path in game-dir.txt must also fail cleanly
        std::fs::write(larp.join("game-dir.txt"), game.to_string_lossy().as_bytes()).unwrap();
        assert!(validate_larp_game_dir_if_needed(&larp).is_err());
        // Valid game_scarlett_master.exe passes validation — including UTF-8 BOM written by PowerShell 5.1 configure.ps1!
        std::fs::write(game.join("game_scarlett_master.exe"), b"MZ").unwrap();
        let mut bom_utf8 = vec![0xEFu8, 0xBB, 0xBF];
        bom_utf8.extend_from_slice(game.to_string_lossy().as_bytes());
        bom_utf8.extend_from_slice(b"\r\n");
        std::fs::write(larp.join("game-dir.txt"), &bom_utf8).unwrap();
        assert!(validate_larp_game_dir_if_needed(&larp).is_ok());

        // UTF-16 LE BOM written by PowerShell Out-File also parses cleanly
        let mut bom_u16 = vec![0xFFu8, 0xFE];
        for cu in game.to_string_lossy().encode_utf16() {
            bom_u16.extend_from_slice(&cu.to_le_bytes());
        }
        std::fs::write(larp.join("game-dir.txt"), &bom_u16).unwrap();
        assert!(validate_larp_game_dir_if_needed(&larp).is_ok());

        // Relative path in game-dir.txt resolves cleanly against larp_dir
        std::fs::write(larp.join("game-dir.txt"), b"..\\GTA VI\r\n").unwrap();
        assert!(validate_larp_game_dir_if_needed(&larp).is_ok());

        // 2. Alternate .bat launcher variant resolves cleanly
        std::fs::write(larp.join("series-s.bat"), b"@echo off\r\n").unwrap();
        assert_eq!(
            resolve_larp_launcher(&larp, true).unwrap(),
            LarpLauncher::BatchScript(larp.join("series-s.bat"))
        );

        // 3. Real cmd.exe spawn executes a .cmd inside a path containing spaces, '&', and '()'
        #[cfg(windows)]
        {
            let marker = larp.join("launched_ok.txt");
            let script = larp.join("series-x.cmd");
            std::fs::write(&script, b"@echo off\r\necho OK>\"%~dp0launched_ok.txt\"\r\n").unwrap();
            spawn_batch_script(&script, &larp, false).expect("spawn_batch_script must succeed");
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
            while !marker.is_file() && std::time::Instant::now() < deadline {
                std::thread::sleep(std::time::Duration::from_millis(25));
            }
            assert!(
                marker.is_file(),
                "cmd.exe did not execute batch script at {}",
                script.display()
            );
        }

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn install_m0_f4_only_persists_flag_and_leaves_options_ini_untouched() {
        let tmp = std::env::temp_dir().join(format!("m0_f4only_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let larp = tmp.join("Larp");
        std::fs::create_dir_all(larp.join("bin")).unwrap();
        std::fs::write(larp.join("bin").join("larp.exe"), b"MZ").unwrap();
        let original_opts = "frames = 60\r\ncard_budget = 9999\r\n";
        std::fs::write(larp.join("options.ini"), original_opts).unwrap();

        let hw = HardwareProfile::default();
        let hk = HotkeySettings {
            mod_menu_only: true,
            ..HotkeySettings::default()
        };
        let log = install_m0(&larp, &hw, hk).expect("install F4-only");
        assert!(log.iter().any(|l| l.contains("F4 Mod Menu Only")));
        assert!(is_m0_installed(&larp));
        assert!(larp.join("M0ModMenu").join("trainer").join("rvas.json").is_file());
        assert!(larp.join("M0ModMenu").join("trainer").join("names.json").is_file());
        // options.ini must be 100% untouched!
        assert_eq!(
            std::fs::read_to_string(larp.join("options.ini")).unwrap(),
            original_opts
        );
        let loaded = load_hotkeys_from_larp(&larp, &hw);
        assert!(loaded.mod_menu_only);

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn standalone_port_classifier_and_bundle_stage_verify_pe64_f4_only() {
        assert_eq!(classify_port_exe("victory.exe"), Some("VICTORY"));
        assert_eq!(classify_port_exe("sweetvictory_x64.exe"), Some("VICTORY"));
        assert_eq!(classify_port_exe("foxhunter.exe"), Some("FOXHUNTER"));
        assert_eq!(classify_port_exe("foxhunter_dx12.exe"), Some("FOXHUNTER"));
        assert_eq!(classify_port_exe("darner.exe"), Some("DARNER"));
        assert_eq!(classify_port_exe("darner_x64.exe"), Some("DARNER"));
        assert_eq!(classify_port_exe("vodka.exe"), Some("VODKA"));
        assert_eq!(classify_port_exe("vodka_port.exe"), Some("VODKA"));
        assert_eq!(classify_port_exe("larp.exe"), Some("LARP"));
        assert_eq!(classify_port_exe("larpcity.exe"), Some("LARP"));
        assert_eq!(classify_port_exe("larp-znver5.exe"), Some("LMB"));
        assert_eq!(classify_port_exe("lmb.exe"), Some("LMB"));
        assert_eq!(classify_port_exe("larp-more-better.exe"), Some("LMB"));
        assert_eq!(classify_port_exe("clancy.exe"), Some("CLANCY"));
        assert_eq!(classify_port_exe("game_scarlett_master.exe"), Some("GTA VI"));
        assert_eq!(classify_port_exe("gta6_pc.exe"), Some("GTA VI"));
        assert_eq!(classify_port_exe("leonida_client.exe"), Some("GTA VI"));
        assert_eq!(classify_port_exe("notepad.exe"), None);
        assert!(is_noisy_system_exe("m0-mod-menu-larp.exe"));
        assert!(is_noisy_system_exe("m0-mod-menu-setup.exe"));
        assert!(is_noisy_system_exe("m0-mod-menu-standalone.exe"));
        assert!(is_noisy_system_exe("larp-launcher.exe"));
        assert!(is_noisy_system_exe("victory-suspect-launcher.exe"));

        // LMB root should install cleanly into mods\M0ModMenu.dll with mod_menu_only=true and full names.json!
        let lmb_tmp = std::env::temp_dir().join(format!("m0_lmb_install_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&lmb_tmp);
        std::fs::create_dir_all(lmb_tmp.join("bin")).unwrap();
        std::fs::write(lmb_tmp.join("bin").join("larp-znver5.exe"), b"stub").unwrap();
        std::fs::write(lmb_tmp.join("lmb.toml"), b"version = \"0.6.3\"\n").unwrap();
        std::fs::write(lmb_tmp.join("bin").join("dxgi.dll"), b"M0ModMenuProxyMarker").unwrap();
        let norm = normalize_larp_dir(&lmb_tmp).expect("normalize LMB dir");
        assert_eq!(norm, lmb_tmp);
        let lmb_log = install_m0(&lmb_tmp, &HardwareProfile::default(), HotkeySettings::default())
            .expect("install M0 into LMB root");
        assert!(lmb_log.iter().any(|l| l.contains("larp-more-better (LMB) detected")), "{lmb_log:?}");
        assert!(lmb_tmp.join("mods").join("M0ModMenu.dll").is_file());
        assert!(!lmb_tmp.join("bin").join("dxgi.dll").exists());
        assert!(lmb_tmp.join("M0ModMenu").join("trainer").join("names.json").is_file());
        assert!(lmb_tmp.join("M0ModMenu").join("trainer").join("rvas.json").is_file());
        let lmb_cfg = BoostConfig::load_from_file(&lmb_tmp.join("M0ModMenu").join("M0Config.ini"), &HardwareProfile::default());
        assert!(lmb_cfg.mod_menu_only);
        let _ = std::fs::remove_dir_all(&lmb_tmp);

        let tmp = std::env::temp_dir().join(format!("m0_standalone_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let hw = HardwareProfile::default();
        let hk = HotkeySettings {
            trainer_vk: 0x73,
            waypoint_vk: 0x75,
            mod_menu_only: false, // standalone MUST force mod_menu_only=true!
            ..HotkeySettings::default()
        };
        let (dll_path, log) = stage_standalone_bundle_at(&tmp, &hw, hk).expect("stage standalone");
        assert!(!log.is_empty());
        assert!(dll_path.is_file());
        validate_pe64_dll(&dll_path).expect("staged M0ModMenu.dll must be valid x64 PE32+ DLL");
        assert!(tmp.join("trainer").join("rvas.json").is_file());
        assert!(tmp.join("trainer").join("names.json").is_file());
        let cfg = BoostConfig::load_from_file(&tmp.join("M0Config.ini"), &hw);
        assert!(cfg.mod_menu_only);

        // Non-PE file must be rejected cleanly by validate_pe64_dll
        let bad = tmp.join("fake.dll");
        std::fs::write(&bad, b"not a dll").unwrap();
        assert!(validate_pe64_dll(&bad).is_err());

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn optiscaler_auto_switches_to_standalone_mods_and_repairs_broken_chain() {
        let tmp = std::env::temp_dir().join(format!("m0_opti_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let larp = tmp.join("Larp");
        let bin = larp.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::write(bin.join("larp.exe"), b"MZlarp").unwrap();

        // 1. Fresh OptiScaler install as bin\dxgi.dll
        let fake_opti = b"MZfake-optiscaler-OptiScaler.dll-OptiScaler.ini";
        std::fs::write(bin.join("dxgi.dll"), fake_opti).unwrap();
        std::fs::write(bin.join("OptiScaler.ini"), b"[Upscalers]\r\n").unwrap();
        assert!(is_optiscaler_dll(&bin.join("dxgi.dll")));
        assert!(detect_optiscaler_in_larp(&larp).is_some());

        let hw = HardwareProfile::default();
        let hk = HotkeySettings::default();
        let ilog = install_m0(&larp, &hw, hk).expect("install M0 alongside OptiScaler");
        assert!(ilog.iter().any(|l| l.contains("Larp\\mods\\M0ModMenu.dll coexistence")));
        // OptiScaler's dxgi.dll MUST remain completely untouched and NEVER renamed to dxgi_chain.dll!
        assert_eq!(std::fs::read(bin.join("dxgi.dll")).unwrap(), fake_opti);
        assert!(!bin.join("dxgi_chain.dll").exists());
        // M0 MUST be installed as Larp\mods\M0ModMenu.dll while KEEPING Full Booster + AMD Hub
        // enabled on [Home] (auto-shifted off [Insert] so OptiScaler/AMDNR keeps [Insert] free)!
        assert!(larp.join("mods").join("M0ModMenu.dll").is_file());
        assert!(is_m0_proxy_dll(&larp.join("mods").join("M0ModMenu.dll")));
        assert!(is_m0_installed(&larp));
        let loaded_hk = load_hotkeys_from_larp(&larp, &hw);
        assert!(!loaded_hk.mod_menu_only, "OptiScaler/AMDNR coexistence must keep Booster unlocked!");
        assert_eq!(loaded_hk.open_vk, 0x24, "Booster key must auto-shift to [Home] so OptiScaler keeps [Insert]");

        // 2. Broken legacy install: OptiScaler was previously renamed to dxgi_chain.dll + M0 owns dxgi.dll
        let m0_bytes = verify_payload(PAYLOAD_DXGI, meta::DXGI_RAW_LEN, "dxgi.dll").unwrap();
        std::fs::write(bin.join("dxgi_chain.dll"), fake_opti).unwrap();
        std::fs::write(bin.join("dxgi.dll"), m0_bytes).unwrap();
        let rlog = install_m0(&larp, &hw, hk).expect("auto-repair broken OptiScaler chain");
        assert!(rlog.iter().any(|l| l.contains("Auto-repaired OptiScaler")));
        assert_eq!(std::fs::read(bin.join("dxgi.dll")).unwrap(), fake_opti);
        assert!(!bin.join("dxgi_chain.dll").exists());
        assert!(larp.join("mods").join("M0ModMenu.dll").is_file());

        // 3. Uninstall removes mods\M0ModMenu.dll while keeping OptiScaler's bin\dxgi.dll untouched!
        let _ = uninstall_m0(&larp, false).expect("uninstall M0");
        assert!(!larp.join("mods").join("M0ModMenu.dll").exists());
        assert_eq!(std::fs::read(bin.join("dxgi.dll")).unwrap(), fake_opti);
        assert!(!is_m0_installed(&larp));

        let _ = std::fs::remove_dir_all(&tmp);
    }

    fn build_store_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut cd = Vec::new();
        for &(name, data) in entries {
            let lfh_off = out.len() as u32;
            let crc = crc32_ieee(data);
            let len = data.len() as u32;
            let nbytes = name.as_bytes();
            let nlen = nbytes.len() as u16;
            // Local file header
            out.extend_from_slice(b"PK\x03\x04");
            out.extend_from_slice(&20u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes()); // store
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&crc.to_le_bytes());
            out.extend_from_slice(&len.to_le_bytes());
            out.extend_from_slice(&len.to_le_bytes());
            out.extend_from_slice(&nlen.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(nbytes);
            out.extend_from_slice(data);
            // Central directory header
            cd.extend_from_slice(b"PK\x01\x02");
            cd.extend_from_slice(&20u16.to_le_bytes());
            cd.extend_from_slice(&20u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes()); // store
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&crc.to_le_bytes());
            cd.extend_from_slice(&len.to_le_bytes());
            cd.extend_from_slice(&len.to_le_bytes());
            cd.extend_from_slice(&nlen.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u32.to_le_bytes());
            cd.extend_from_slice(&lfh_off.to_le_bytes());
            cd.extend_from_slice(nbytes);
        }
        let cd_off = out.len() as u32;
        let cd_size = cd.len() as u32;
        out.extend_from_slice(&cd);
        // EOCD
        let count = entries.len() as u16;
        out.extend_from_slice(b"PK\x05\x06");
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&count.to_le_bytes());
        out.extend_from_slice(&count.to_le_bytes());
        out.extend_from_slice(&cd_size.to_le_bytes());
        out.extend_from_slice(&cd_off.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out
    }

    #[test]
    fn dlss5_upstream_url_sha256_and_verified_extractor_reject_tampered_dlls() {
        assert_eq!(
            DLSS5_RUNTIME_URL,
            "https://github.com/perseval-BLR/NeuralScreen/releases/download/v2.7.1/neuralscreen-v2.7.1-full.zip"
        );
        assert_eq!(DLSS5_RUNTIME_SHA256.len(), 64);
        assert_eq!(DLSS5_RUNTIME_SIZE_BYTES, 229_282_925);

        let tmp = std::env::temp_dir().join(format!("m0_dlss5_zip_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let zip_path = tmp.join("neuralscreen.zip");
        let dst_verified = tmp.join("out_verified");
        let dst_unverified = tmp.join("out_unverified");

        let zip_bytes = build_store_zip(&[
            ("other/nvngx.dll", b"decoy-non-native-nvngx"),
            ("native/nvngx.dll", b"tampered-native-nvngx"),
            ("native/nvngx_dlssnr.dll", b"tampered-native-dlssnr"),
            ("scripts/launch.py", b"print('must be ignored')"),
            ("../escape/Spout.dll", b"zip-slip-must-be-ignored"),
        ]);
        std::fs::write(&zip_path, zip_bytes).unwrap();

        // 1. Strict SHA-256 verification MUST reject tampered DLLs and leave ZERO files written!
        let err = extract_dlss5_zip_verified(&zip_path, &dst_verified, true)
            .expect_err("tampered DLL must fail pinned SHA-256 verification");
        assert!(err.contains("SHA-256 mismatch"), "unexpected error: {err}");
        assert!(!dst_verified.join("nvngx.dll").exists());
        assert!(!dst_verified.join("nvngx_dlssnr.dll").exists());
        assert!(!dst_verified.join(".nvngx.dll.part").exists());

        // 2. Unverified mode extracts ONLY safe allowlisted DLLs, preferring `native/` and ignoring scripts & zip-slip!
        let extracted = extract_dlss5_zip(&zip_path, &dst_unverified).expect("unverified extract");
        assert_eq!(extracted.len(), 2);
        assert_eq!(
            std::fs::read(dst_unverified.join("nvngx.dll")).unwrap(),
            b"tampered-native-nvngx"
        );
        assert!(!dst_unverified.join("launch.py").exists());
        assert!(!dst_unverified.join("Spout.dll").exists());

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn amdnr_launcher_constants_and_optiscaler_coexistence_detection() {
        use m0_mod_menu::amd_support::{
            AMDNR_LAUNCHER_FILENAME, AMDNR_LAUNCHER_SHA256, AMDNR_LAUNCHER_SIZE,
            AMDNR_LAUNCHER_URL, AMDNR_VERSION,
        };
        assert_eq!(AMDNR_VERSION, "0.3.5.8.31");
        assert_eq!(AMDNR_LAUNCHER_FILENAME, "AMDNR-Launcher-0.3.5.143.exe");
        assert_eq!(
            AMDNR_LAUNCHER_URL,
            "https://github.com/3zwr1/AMD-NR---OptiScaler/releases/download/Alpha0.3.5.8.31/AMDNR-Launcher-0.3.5.143.exe"
        );
        assert_eq!(
            AMDNR_LAUNCHER_SHA256,
            "97831422d2ad41efab5c5a1e608f92fb0e0d808821ae067fd172ceffd897d207"
        );
        assert_eq!(AMDNR_LAUNCHER_SIZE, 79_364_512);

        let tmp = std::env::temp_dir().join(format!("m0_amdnr_ops_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let bin = tmp.join("bin");
        let amdnr_dir = tmp.join("M0ModMenu").join("amdnr");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::create_dir_all(&amdnr_dir).unwrap();
        assert!(detect_optiscaler_in_larp(&tmp).is_none());
        assert!(amdnr_launcher_path(&tmp).is_none());

        // Ignore Linux builds, tiny/truncated files, and detect newest self-updated Windows .exe > 10 MB
        let small = amdnr_dir.join("AMDNR-Launcher-0.3.5.999.exe");
        std::fs::write(&small, b"MZ-too-small").unwrap();
        assert!(amdnr_launcher_path(&tmp).is_none());

        let linux_f = amdnr_dir.join("AMDNR-Launcher-0.3.5.999-Linux.exe");
        let f_linux = std::fs::File::create(&linux_f).unwrap();
        f_linux.set_len(11_000_000).unwrap();
        assert!(amdnr_launcher_path(&tmp).is_none());

        let old_exe = amdnr_dir.join("AMDNR-Launcher-0.3.5.141.exe");
        let f_old = std::fs::File::create(&old_exe).unwrap();
        f_old.set_len(11_000_000).unwrap();
        assert_eq!(amdnr_launcher_path(&tmp), Some(old_exe));

        let newer_exe = amdnr_dir.join("AMDNR-Launcher-0.3.5.143.exe");
        let f_new = std::fs::File::create(&newer_exe).unwrap();
        f_new.set_len(11_000_000).unwrap();
        assert_eq!(amdnr_launcher_path(&tmp), Some(newer_exe));

        // AMDNR Mochi + OptiScaler proxy triggers AMDNR-specific standalone coexistence tag
        std::fs::write(bin.join("MochizukiNrRuntime.dll"), b"MZ").unwrap();
        std::fs::write(bin.join("dxgi.dll"), b"MZ...OptiScaler.dll...").unwrap();
        let hit = detect_optiscaler_in_larp(&tmp).expect("must detect AMDNR OptiScaler");
        assert!(hit.contains("AMDNR OptiScaler"), "unexpected tag: {hit}");

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn amdnr_dynamic_release_json_resolver_validates_assets_and_digests() {
        let sample_with_digest = r#"{
          "tag_name": "Alpha0.3.5.8.31",
          "name": "AMDNR Alpha 0.3.5.8.31 Final — Launcher 0.3.5.143",
          "assets": [
            {
              "name": "AMDNR-Launcher-0.3.5.143-Linux.tar.gz",
              "uploader": { "login": "3zwr1" },
              "size": 70000000,
              "digest": "sha256:0000000000000000000000000000000000000000000000000000000000000000",
              "browser_download_url": "https://github.com/3zwr1/AMD-NR---OptiScaler/releases/download/Alpha0.3.5.8.31/AMDNR-Launcher-0.3.5.143-Linux.tar.gz"
            },
            {
              "name": "AMDNR-Launcher-0.3.5.143.exe",
              "uploader": { "login": "3zwr1" },
              "size": 79364512,
              "digest": "sha256:97831422D2AD41EFAB5C5A1E608F92FB0E0D808821AE067FD172CEFFD897D207",
              "browser_download_url": "https://github.com/3zwr1/AMD-NR---OptiScaler/releases/download/Alpha0.3.5.8.31/AMDNR-Launcher-0.3.5.143.exe"
            },
            {
              "name": "SHA256SUMS.txt",
              "size": 281,
              "browser_download_url": "https://github.com/3zwr1/AMD-NR---OptiScaler/releases/download/Alpha0.3.5.8.31/SHA256SUMS.txt"
            }
          ]
        }"#;
        let r = resolve_amdnr_from_release_json(sample_with_digest).unwrap();
        assert_eq!(r.version_label, "0.3.5.8.31");
        assert_eq!(r.filename, "AMDNR-Launcher-0.3.5.143.exe");
        assert_eq!(r.expected_size, 79_364_512);
        assert_eq!(
            r.expected_sha256.as_deref(),
            Some("97831422d2ad41efab5c5a1e608f92fb0e0d808821ae067fd172ceffd897d207")
        );
        assert_eq!(
            r.sha256sums_url.as_deref(),
            Some("https://github.com/3zwr1/AMD-NR---OptiScaler/releases/download/Alpha0.3.5.8.31/SHA256SUMS.txt")
        );

        // Fallback to SHA256SUMS.txt when native asset digest is absent
        let sample_sums_backup = r#"{
          "tag_name": "Alpha0.3.5.9",
          "assets": [
            {
              "name": "AMDNR-Launcher-0.3.5.150.exe",
              "size": 80100200,
              "digest": null,
              "browser_download_url": "https://github.com/3zwr1/AMD-NR---OptiScaler/releases/download/Alpha0.3.5.9/AMDNR-Launcher-0.3.5.150.exe"
            },
            {
              "name": "SHA256SUMS.txt",
              "size": 120,
              "browser_download_url": "https://github.com/3zwr1/AMD-NR---OptiScaler/releases/download/Alpha0.3.5.9/SHA256SUMS.txt"
            }
          ]
        }"#;
        let r2 = resolve_amdnr_from_release_json(sample_sums_backup).unwrap();
        assert_eq!(r2.filename, "AMDNR-Launcher-0.3.5.150.exe");
        assert!(r2.expected_sha256.is_none());
        assert!(r2.sha256sums_url.is_some());

        // Must reject Linux .exe variant and untrusted third-party download host
        let sample_untrusted = r#"{
          "tag_name": "Alpha0.3.5.9",
          "assets": [
            {
              "name": "AMDNR-Launcher-0.3.5.150-Linux.exe",
              "size": 80000000,
              "digest": "sha256:97831422d2ad41efab5c5a1e608f92fb0e0d808821ae067fd172ceffd897d207",
              "browser_download_url": "https://github.com/3zwr1/AMD-NR---OptiScaler/releases/download/Alpha0.3.5.9/AMDNR-Launcher-0.3.5.150-Linux.exe"
            },
            {
              "name": "AMDNR-Launcher-0.3.5.150.exe",
              "size": 80000000,
              "digest": "sha256:97831422d2ad41efab5c5a1e608f92fb0e0d808821ae067fd172ceffd897d207",
              "browser_download_url": "https://evil.example.com/AMDNR-Launcher-0.3.5.150.exe"
            }
          ]
        }"#;
        assert!(resolve_amdnr_from_release_json(sample_untrusted).is_err());

        // Fallback gate matches only 403/429 or transport failures
        assert!(is_github_api_fallback_error("Offline or GitHub unreachable"));
        assert!(is_github_api_fallback_error("GitHub returned HTTP 403"));
        assert!(is_github_api_fallback_error("GitHub returned HTTP 429"));
        assert!(!is_github_api_fallback_error("GitHub returned HTTP 404"));
    }

    #[test]
    fn vodka_install_optiscaler_coexistence_preset_sync_and_uninstall_roundtrip() {
        let tmp = std::env::temp_dir().join(format!("m0_vodka_ops_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let vodka = tmp.join("vodka-win64");
        let data_dir = tmp.join("vodka_data");
        std::fs::create_dir_all(&vodka).unwrap();
        std::fs::create_dir_all(&data_dir).unwrap();
        std::fs::write(vodka.join("vodka.exe"), b"MZvodka").unwrap();
        std::fs::write(vodka.join("dxgi.dll"), b"MZthirdparty-reshade").unwrap();

        // Portable launcher-config.json mimicking real skuza-oss/vodka schema
        let data_escaped = data_dir.to_string_lossy().replace('\\', "\\\\");
        let launcher_json = format!(
            "{{\n  \"paths\": {{\n    \"gameDir\": \"D:\\\\GTA VI\",\n    \"dataDir\": \"{data_escaped}\"\n  }},\n  \"launch\": {{\n    \"console\": \"series-s\",\n    \"streamBudget\": 2500,\n    \"keptMipsMb\": 256,\n    \"dlssPreset\": \"default\",\n    \"subrenderWorkers\": 5,\n    \"dstorageCacheGb\": 16,\n    \"weatherFix\": false\n  }},\n  \"theme\": \"dark\"\n}}\n"
        );
        std::fs::write(vodka.join("launcher-config.json"), &launcher_json).unwrap();

        // 1. Folder normalization works from parent folder AND root folder
        assert_eq!(normalize_vodka_dir(&tmp), Some(vodka.clone()));
        assert_eq!(normalize_vodka_dir(&vodka), Some(vodka.clone()));
        assert_eq!(vodka_exe_dir(&vodka), vodka);
        assert_eq!(resolve_vodka_data_dir(&vodka), data_dir);

        // 2. Standard VODKA install places root dxgi.dll + chains third-party dxgi_chain.dll, never writes options.ini
        let mut hw = HardwareProfile {
            logical_cpus: 16,
            total_ram_mb: 32_768,
            display_w: 2560,
            display_h: 1440,
            display_hz: 144,
            ..HardwareProfile::default()
        };
        hw.update_gpu_full(m0_mod_menu::config::DxgiGpuInfo {
            name: "NVIDIA GeForce RTX 5070 Ti".into(),
            vendor_id: 0x10DE,
            device_id: 0x2C05,
            vram_mb: 16_384,
        });
        let hk = HotkeySettings::default();
        let ilog = install_m0_vodka(&tmp, &hw, hk).expect("install M0 for VODKA");
        assert!(!ilog.is_empty());
        assert!(is_m0_installed_vodka(&vodka));
        assert!(is_m0_proxy_dll(&vodka.join("dxgi.dll")));
        assert_eq!(
            std::fs::read(vodka.join("dxgi_chain.dll")).unwrap(),
            b"MZthirdparty-reshade"
        );
        assert!(vodka.join("M0ModMenu").join("trainer").join("rvas.json").is_file());
        assert!(!vodka.join("options.ini").exists(), "VODKA must NEVER create options.ini");

        // 3. Apply VODKA preset syncs <dataDir>\7952987A\settings.ini + patches launcher-config.json safely
        let plog = apply_preset_to_vodka(&vodka, &hw, hk, PresetChoice::MaxRtSeriesX2k)
            .expect("apply VODKA preset");
        assert!(!plog.is_empty());
        assert!(!vodka.join("options.ini").exists(), "VODKA preset must NEVER create options.ini");
        let set_txt = std::fs::read_to_string(data_dir.join("7952987A").join("settings.ini"))
            .expect("VODKA settings.ini written");
        assert!(!set_txt.contains("resolution ="));
        assert!(set_txt.contains("depth_of_field = off"));
        assert!(set_txt.contains("aim_vignette = off"));
        assert!(set_txt.contains("dark_edges = off"));
        assert!(set_txt.contains("heat_haze = off"));
        assert!(set_txt.contains("upscaler_sharpener = rcas"));
        assert!(!set_txt.contains("\nsharpener ="));

        let patched_json = std::fs::read_to_string(vodka.join("launcher-config.json")).unwrap();
        assert!(patched_json.contains("\"console\": \"series-x\""), "got:\n{patched_json}");
        assert!(patched_json.contains("\"weatherFix\": true"), "got:\n{patched_json}");
        assert!(patched_json.contains("\"theme\": \"dark\""), "theme must stay preserved");
        assert!(patched_json.contains("\"gameDir\": \"D:\\\\GTA VI\""), "paths must stay preserved");

        // 4. Uninstall cleanly restores dxgi_chain.dll -> dxgi.dll
        let _ = uninstall_m0_vodka(&vodka, true).expect("uninstall VODKA");
        assert!(!is_m0_installed_vodka(&vodka));
        assert_eq!(std::fs::read(vodka.join("dxgi.dll")).unwrap(), b"MZthirdparty-reshade");

        // 4b. Uninstall MUST STILL SUCCEED when dxgi.dll, mods\M0ModMenu.dll & M0ModMenu\* are
        //     ReadOnly AND even while dxgi.dll is locked in-process (simulating vodka-launcher.exe /
        //     OneDrive holding dxgi.dll so raw DeleteFile returns `Access is denied. (os error 5)`)!
        let _ = install_m0_vodka(&vodka, &hw, hk).expect("reinstall VODKA for lock test");
        let locked_dll = vodka.join("dxgi.dll");
        let mods_dll = vodka.join("mods").join("M0ModMenu.dll");
        std::fs::create_dir_all(mods_dll.parent().unwrap()).unwrap();
        std::fs::copy(&locked_dll, &mods_dll).unwrap();
        for p in [
            &locked_dll,
            &mods_dll,
            &vodka.join("M0ModMenu").join("trainer").join("rvas.json"),
        ] {
            if let Ok(md) = std::fs::metadata(p) {
                let mut perm = md.permissions();
                perm.set_readonly(true);
                std::fs::set_permissions(p, perm).unwrap();
            }
        }
        #[cfg(windows)]
        let mapped_handle = {
            use windows_sys::Win32::System::LibraryLoader::{
                LOAD_LIBRARY_AS_DATAFILE, LOAD_LIBRARY_AS_IMAGE_RESOURCE, LoadLibraryExW,
            };
            let wpath: Vec<u16> = locked_dll
                .as_os_str()
                .to_string_lossy()
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect();
            let h = unsafe {
                LoadLibraryExW(
                    wpath.as_ptr(),
                    std::ptr::null_mut(),
                    LOAD_LIBRARY_AS_IMAGE_RESOURCE | LOAD_LIBRARY_AS_DATAFILE,
                )
            };
            assert!(!h.is_null(), "LoadLibraryExW should map dxgi.dll to lock DeleteFile");
            h
        };
        let ulog_locked = uninstall_m0_vodka(&vodka, true)
            .expect("uninstall MUST succeed even with ReadOnly + mapped os error 5 lock");
        assert!(!ulog_locked.is_empty());
        assert!(!is_m0_installed_vodka(&vodka));
        assert_eq!(std::fs::read(vodka.join("dxgi.dll")).unwrap(), b"MZthirdparty-reshade");
        assert!(!mods_dll.exists());
        assert!(!vodka.join("M0ModMenu").exists());
        #[cfg(windows)]
        {
            unsafe {
                let _ = windows_sys::Win32::Foundation::FreeLibrary(mapped_handle);
            }
            let _ = m0_mod_menu::updater::cleanup_stale_old_files(&vodka, "dxgi.dll");
        }

        // 5. OptiScaler coexistence in VODKA root installs mods\M0ModMenu.dll with Full Booster on [Home]!
        let fake_opti = b"MZfake-optiscaler-OptiScaler.dll-OptiScaler.ini";
        std::fs::write(vodka.join("dxgi.dll"), fake_opti).unwrap();
        let olog = install_m0_vodka(&vodka, &hw, hk).expect("VODKA OptiScaler coexistence");
        assert!(olog.iter().any(|l| l.contains("mods\\M0ModMenu.dll coexistence")));
        assert_eq!(std::fs::read(vodka.join("dxgi.dll")).unwrap(), fake_opti);
        assert!(vodka.join("mods").join("M0ModMenu.dll").is_file());
        let loaded = load_hotkeys_from_larp(&vodka, &hw);
        assert!(!loaded.mod_menu_only);
        assert_eq!(loaded.open_vk, 0x24);

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn streamline_latewarp_staging_verifies_pe64_and_sha256_for_larp_and_vodka() {
        fn fake_pe64_dll(tag: &[u8]) -> Vec<u8> {
            let mut buf = vec![0u8; 0x200];
            buf[0..2].copy_from_slice(b"MZ");
            buf[0x3C..0x40].copy_from_slice(&0x80u32.to_le_bytes());
            buf[0x80..0x84].copy_from_slice(b"PE\0\0");
            buf[0x80 + 22..0x80 + 24].copy_from_slice(&0x2000u16.to_le_bytes());
            buf[0x80 + 24..0x80 + 26].copy_from_slice(&0x020Bu16.to_le_bytes());
            let copy_len = tag.len().min(64);
            buf[0x140..0x140 + copy_len].copy_from_slice(&tag[..copy_len]);
            buf
        }

        let tmp = std::env::temp_dir().join(format!("m0_sl_stage_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let larp = tmp.join("Larp");
        let vodka = tmp.join("Vodka");
        let sdk = tmp.join("sdk_drop").join("bin").join("x64");
        std::fs::create_dir_all(larp.join("bin")).unwrap();
        std::fs::create_dir_all(larp.join("data").join("7952987A")).unwrap();
        std::fs::write(larp.join("bin").join("larp.exe"), b"MZ").unwrap();
        std::fs::write(larp.join("options.ini"), "frame_rate = 60\n").unwrap();
        std::fs::write(
            larp.join("data").join("7952987A").join("settings.ini"),
            "[picture]\nframe_generation = 4x\n",
        )
        .unwrap();

        std::fs::create_dir_all(&vodka).unwrap();
        std::fs::create_dir_all(vodka.join("data").join("7952987A")).unwrap();
        std::fs::write(vodka.join("vodka.exe"), b"MZ").unwrap();
        std::fs::write(
            vodka.join("data").join("7952987A").join("settings.ini"),
            "[picture]\nframe_generation = 3x\n",
        )
        .unwrap();
        std::fs::write(
            vodka.join("launcher-config.json"),
            "{\n  \"paths\": { \"dataDir\": \"data\" },\n  \"launch\": {}\n}\n",
        )
        .unwrap();

        std::fs::create_dir_all(&sdk).unwrap();
        let mut manifest = String::new();
        for &name in STREAMLINE_CORE_FILES
            .iter()
            .chain(STREAMLINE_LATEWARP_FILES.iter())
        {
            let bytes = fake_pe64_dll(name.as_bytes());
            let sha = m0_mod_menu::amd_support::sha256_bytes(&bytes);
            std::fs::write(sdk.join(name), &bytes).unwrap();
            manifest.push_str(&format!("{sha}  {name}\n"));
        }
        let manifest_path = tmp.join("SHA256SUMS.txt");
        std::fs::write(&manifest_path, &manifest).unwrap();

        // Stages cleanly into Larp\bin\streamline AND Vodka\streamline!
        let llog = stage_streamline_runtime(&larp, &tmp.join("sdk_drop"), Some(&manifest_path))
            .expect("stage Larp streamline");
        assert!(llog.iter().any(|l| l.contains("Latewarp DLLs verified")));
        assert!(larp.join("bin").join("streamline").join("sl.latewarp.dll").is_file());
        assert!(larp.join("bin").join("streamline").join("nvngx_latewarp.dll").is_file());
        assert!(larp.join("M0ModMenu").join("streamline_sha256.txt").is_file());

        let vlog = stage_streamline_runtime(&vodka, &tmp.join("sdk_drop"), Some(&manifest_path))
            .expect("stage VODKA streamline");
        assert!(vlog.iter().any(|l| l.contains("Latewarp DLLs verified")));
        assert!(vodka.join("streamline").join("sl.latewarp.dll").is_file());
        assert!(vodka.join("streamline").join("nvngx_latewarp.dll").is_file());
        assert!(vodka.join("dlss").join("nvngx_latewarp.dll").is_file());

        // Standalone NGX Latewarp staging works directly into <Vodka>\dlss\ without sl.latewarp.dll.
        let vodka_ngx = tmp.join("VodkaNgx");
        std::fs::create_dir_all(vodka_ngx.join("dlss")).unwrap();
        std::fs::write(vodka_ngx.join("vodka.exe"), b"MZ").unwrap();
        std::fs::write(vodka_ngx.join("dlss").join("nvngx_dlss.dll"), b"MZ").unwrap();
        let ngx_log = stage_latewarp_ngx_dll(
            &vodka_ngx,
            Some(&sdk.join("nvngx_latewarp.dll")),
            false,
        )
        .expect("stage standalone nvngx_latewarp.dll");
        assert!(vodka_ngx.join("dlss").join("nvngx_latewarp.dll").is_file());
        assert!(ngx_log.iter().any(|l| l.contains("READY (NGX Latewarp)")));

        // Reject tampered SHA-256 manifest before writing.
        let bad_manifest = tmp.join("BAD_SUMS.txt");
        std::fs::write(
            &bad_manifest,
            format!("{}  sl.interposer.dll\n", "0".repeat(64)),
        )
        .unwrap();
        assert!(stage_streamline_runtime(&vodka, &tmp.join("sdk_drop"), Some(&bad_manifest)).is_err());

        // Reject non-PE64 payload.
        let bad_sdk = tmp.join("bad_sdk");
        std::fs::create_dir_all(&bad_sdk).unwrap();
        std::fs::write(bad_sdk.join("sl.interposer.dll"), b"not-a-pe64-dll").unwrap();
        assert!(stage_streamline_runtime(&larp, &bad_sdk, None).is_err());

        // CLI reflex2 setter works on both Larp and VODKA.
        let mut hw = HardwareProfile::default();
        hw.update_gpu_full(m0_mod_menu::config::DxgiGpuInfo {
            name: "NVIDIA GeForce RTX 5060 Ti".into(),
            vendor_id: 0x10DE,
            device_id: 0x2D04,
            vram_mb: 16_300,
        });
        apply_reflex_mode_to_port(
            &larp,
            m0_mod_menu::config::ReflexMode::Reflex2FrameWarp,
            Some(false),
            &hw,
        )
        .expect("apply reflex2 to larp");
        assert!(
            std::fs::read_to_string(larp.join("data").join("7952987A").join("settings.ini"))
                .unwrap()
                .contains("frame_generation = off")
        );
        apply_reflex_mode_to_port(
            &vodka,
            m0_mod_menu::config::ReflexMode::Reflex2FrameWarp,
            Some(false),
            &hw,
        )
        .expect("apply reflex2 to vodka");
        assert!(
            std::fs::read_to_string(vodka.join("data").join("7952987A").join("settings.ini"))
                .unwrap()
                .contains("frame_generation = off")
        );

        // Direct Play launcher env emits DLSS/Streamline/resolution + 5600X contention guards.
        std::fs::create_dir_all(vodka.join("dlss")).unwrap();
        std::fs::write(vodka.join("dlss").join("nvngx_dlss.dll"), b"MZ").unwrap();
        std::fs::create_dir_all(vodka.join("fsr")).unwrap();
        std::fs::create_dir_all(vodka.join("xess")).unwrap();
        let mut hw_5600x = HardwareProfile {
            logical_cpus: 12,
            total_ram_mb: 32_768,
            display_w: 2560,
            display_h: 1440,
            ..HardwareProfile::default()
        };
        hw_5600x.update_gpu_full(m0_mod_menu::config::DxgiGpuInfo {
            name: "NVIDIA GeForce RTX 5060 Ti".into(),
            vendor_id: 0x10DE,
            device_id: 0x2D04,
            vram_mb: 16_050,
        });
        let direct_env = vodka_direct_launch_env(
            &vodka,
            &vodka,
            "{\n  \"launch\": {\n    \"resolution\": \"2560x1440\"\n  }\n}\n",
            &hw_5600x,
        );
        assert!(direct_env.iter().any(|(k, v)| *k == "NO_COLOR" && v == "1"));
        assert!(direct_env.iter().any(|(k, v)| *k == "LARP_RT" && v == "hardware"));
        assert!(direct_env.iter().any(|(k, v)| *k == "LARP_RESOLUTION" && v == "2560x1440"));
        let expected_cores = BoostConfig::load(&vodka.join("M0ModMenu"), &hw_5600x)
            .cores_mode
            .env_val();
        assert!(direct_env.iter().any(|(k, v)| *k == "LARP_DISPLAY_MODE" && v == "borderless"));
        assert!(direct_env.iter().any(|(k, v)| *k == "LARP_CORES" && v == expected_cores));
        assert!(direct_env.iter().any(|(k, _)| *k == "LARP_VSYNC"));
        assert!(direct_env.iter().any(|(k, _)| *k == "LARP_ASYNC_COMPUTE"));
        assert!(direct_env.iter().any(|(k, _)| *k == "LARP_NO_TEARING"));
        assert!(direct_env.iter().any(|(k, _)| *k == "LARP_HIDE_PIPELINE_BANNER"));
        assert!(direct_env.iter().any(|(k, v)| *k == "LARP_DLSS_PATH" && v.ends_with("dlss")));
        assert!(direct_env.iter().any(|(k, v)| *k == "LARP_STREAMLINE_DIR" && v.ends_with("streamline")));
        assert!(direct_env.iter().any(|(k, _)| *k == "LARP_FSR_PATH"));
        assert!(direct_env.iter().any(|(k, _)| *k == "LARP_XESS_PATH"));
        assert!(direct_env.iter().any(|(k, v)| *k == "LARP_OPT_FEED_UNLOCKED" && v == "0"));
        assert!(direct_env.iter().any(|(k, v)| *k == "LARP_DEFER_LISTS" && v == "0"));
        assert!(!direct_env.iter().any(|(k, _)| *k == "LARP_DRIVER_CACHE_TRIM"));
        assert!(direct_env.iter().any(|(k, v)| *k == "LARP_REFLEX_SLEEP" && v == "0"));
        assert!(direct_env.iter().any(|(k, v)| *k == "LARP_SEND_AS_PREPARED" && v == "0"));
        assert!(!direct_env.iter().any(|(k, _)| *k == "LARP_THIN_THREADS"));
        assert!(direct_env.iter().any(|(k, v)| *k == "LARP_FRAME_WARP_ORBIT" && v == "0"));
        assert!(direct_env.iter().any(|(k, v)| *k == "LARP_FRAME_WARP_PITCH" && v == "0"));

        // Verify VODKA v0.7.6+ scheduler detection keeps LARP_DEFER_LISTS=0 / LARP_SEND_AS_PREPARED=0
        // and omits LARP_THIN_THREADS on NVIDIA while emitting inflate cache + DStorage priority.
        std::fs::write(
            vodka.join("CHANGELOG.md"),
            "## 0.7.6 - Driving texture streaming\nLARP_THIN_STREAM_YIELD\n",
        )
        .unwrap();
        let env_076 = vodka_direct_launch_env(&vodka, &vodka, "", &hw_5600x);
        assert!(env_076.iter().any(|(k, v)| *k == "LARP_DEFER_LISTS" && v == "0"));
        assert!(env_076.iter().any(|(k, v)| *k == "LARP_SEND_AS_PREPARED" && v == "0"));
        assert!(!env_076.iter().any(|(k, _)| *k == "LARP_THIN_THREADS"));
        assert!(env_076.iter().any(|(k, v)| *k == "LARP_OPT_FEED_UNLOCKED" && v == "0"));
        assert!(env_076.iter().any(|(k, v)| *k == "LARP_INFLATE_CACHE_MB" && v == "512"));
        assert!(env_076.iter().any(|(k, v)| *k == "LARP_DSTORAGE_PRIORITY" && v == "match"));
        assert!(direct_env.iter().any(|(k, v)| *k == "LARP_FRAME_WARP_AHEAD" && v == "0.7"));

        // Verify VODKA v0.9.0+ changelog also triggers scheduler tuning + rainFix/noLetterbox env sync.
        std::fs::write(vodka.join("CHANGELOG.md"), "## 0.9.0 - Smooth frame pacing\n").unwrap();
        let env_090 = vodka_direct_launch_env(
            &vodka,
            &vodka,
            "{\"launch\":{\"rainFix\":true,\"noLetterbox\":true}}",
            &hw_5600x,
        );
        assert!(env_090.iter().any(|(k, v)| *k == "LARP_INFLATE_CACHE_MB" && v == "512"));
        assert!(env_090.iter().any(|(k, v)| *k == "LARP_DSTORAGE_PRIORITY" && v == "match"));
        assert!(env_090.iter().any(|(k, v)| *k == "LARP_RAIN_FIX" && v == "1"));
        assert!(env_090.iter().any(|(k, v)| *k == "LARP_NO_LETTERBOX" && v == "1"));

        let env_090_off = vodka_direct_launch_env(
            &vodka,
            &vodka,
            "{\"launch\":{\"rainFix\":false}}",
            &hw_5600x,
        );
        assert!(env_090_off.iter().any(|(k, v)| *k == "LARP_RAIN_FIX" && v == "0"));
        assert!(!env_090_off.iter().any(|(k, _)| *k == "LARP_NO_LETTERBOX"));

        let env_090_default = vodka_direct_launch_env(&vodka, &vodka, "{}", &hw_5600x);
        assert!(!env_090_default.iter().any(|(k, _)| *k == "LARP_RAIN_FIX"));

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn resolve_loaded_m0_config_and_sync_preserves_boost_mode_while_updating_hotkeys() {
        let tmp = std::env::temp_dir().join(format!("m0_loaded_m0_sync_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let larp_bin = tmp.join("Larp").join("bin");
        let larp_m0 = tmp.join("Larp").join("M0ModMenu");
        let vodka_dir = tmp.join("Vodka");
        let mods_dir = tmp.join("Darner").join("mods");
        std::fs::create_dir_all(&larp_bin).unwrap();
        std::fs::create_dir_all(&larp_m0).unwrap();
        std::fs::create_dir_all(&vodka_dir).unwrap();
        std::fs::create_dir_all(&mods_dir).unwrap();
        std::fs::write(vodka_dir.join("vodka.exe"), b"MZ").unwrap();
        std::fs::write(mods_dir.join("M0Config.ini"), b"trainer_vk=0x73\r\n").unwrap();

        assert_eq!(
            resolve_config_dir_for_loaded_dll(&larp_bin.join("dxgi.dll")),
            larp_m0
        );
        assert_eq!(
            resolve_config_dir_for_loaded_dll(&vodka_dir.join("dxgi.dll")),
            vodka_dir.join("M0ModMenu")
        );
        assert_eq!(
            resolve_config_dir_for_loaded_dll(&mods_dir.join("M0ModMenu.dll")),
            mods_dir
        );

        let hw = HardwareProfile::default();
        let mut boost_cfg = BoostConfig::for_hardware(&hw);
        boost_cfg.mod_menu_only = false;
        boost_cfg.open_vk = 0x24; // Home
        boost_cfg.trainer_vk = 0x73; // F4
        boost_cfg.save(&larp_m0).unwrap();

        let hk = HotkeySettings {
            open_vk: 0x2D,
            trainer_vk: 0x60, // Num 0
            waypoint_vk: 0x75,
            mod_menu_only: true,
            ..HotkeySettings::default()
        };
        let lines = sync_hotkeys_to_loaded_m0_paths(&[larp_bin.join("dxgi.dll")], &hw, hk);
        assert_eq!(lines.len(), 1);
        assert!(lines[0].contains("Num 0"), "expected Num 0 in {lines:?}");

        let reloaded = BoostConfig::load(&larp_m0, &hw);
        assert_eq!(reloaded.trainer_vk, 0x60);
        assert_eq!(reloaded.open_vk, 0x24, "Full Boost open_vk preserved");
        assert!(!reloaded.mod_menu_only, "Full Boost mode preserved");

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn runtime_update_required_detection_for_dlss5_fsr_and_amdnr() {
        let tmp = std::env::temp_dir().join(format!("m0_upd_req_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let neural = tmp.join("M0ModMenu").join("neural");
        let amdnr_dir = tmp.join("M0ModMenu").join("amdnr");
        std::fs::create_dir_all(&neural).unwrap();
        std::fs::create_dir_all(&amdnr_dir).unwrap();

        // Not installed -> Update Required must be false across all 3 runtimes.
        assert!(!is_dlss5_installed(&tmp));
        assert!(!is_dlss5_update_required(&tmp));
        assert!(!is_fsr_update_required(&tmp));
        assert!(!is_amdnr_update_required(&tmp));

        // Simulate older DLSS 5 (e.g. v2.7.0 bytes -> hash != v2.7.1 pinned SHA-256).
        std::fs::write(neural.join("nvngx.dll"), b"old_v270_nvngx").unwrap();
        std::fs::write(neural.join("nvngx_dlssnr.dll"), b"old_v270_nr").unwrap();
        assert!(is_dlss5_installed(&tmp));
        assert!(is_dlss5_update_required(&tmp));

        // Simulate older FSR SDK (< 2.4.0) DLLs present inside bin\fsr\.
        let fsr_dir = tmp.join("bin").join("fsr");
        std::fs::create_dir_all(&fsr_dir).unwrap();
        std::fs::write(fsr_dir.join("amd_fidelityfx_loader_dx12.dll"), b"old_fsr_loader").unwrap();
        assert!(!is_fsr_latest_installed(&tmp));
        assert!(is_fsr_update_required(&tmp));

        // Simulate older AMDNR Launcher (0.3.5.141 < 0.3.5.143) vs latest (0.3.5.143).
        let old_amdnr = amdnr_dir.join("AMDNR-Launcher-0.3.5.141.exe");
        std::fs::File::create(&old_amdnr)
            .unwrap()
            .set_len(11 * 1024 * 1024)
            .unwrap();
        assert!(is_amdnr_update_required(&tmp));

        let latest_amdnr = amdnr_dir.join(m0_mod_menu::amd_support::AMDNR_LAUNCHER_FILENAME);
        std::fs::File::create(&latest_amdnr)
            .unwrap()
            .set_len(11 * 1024 * 1024)
            .unwrap();
        assert!(!is_amdnr_update_required(&tmp));

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn visible_grid_hides_4k_cards_below_2160p_and_clamps_preset_labels() {
        let mut hw_1080 = HardwareProfile {
            display_w: 1920,
            display_h: 1080,
            display_hz: 144,
            ..HardwareProfile::default()
        };
        hw_1080.update_gpu_full(m0_mod_menu::config::DxgiGpuInfo {
            name: "NVIDIA GeForce RTX 5060 Ti".into(),
            vendor_id: 0x10DE,
            device_id: 0x2D04,
            vram_mb: 16_384,
        });
        let grid_1080 = PresetChoice::visible_grid_for_hw(&hw_1080);
        assert_eq!(grid_1080.len(), 11);
        assert!(!grid_1080.contains(&PresetChoice::MaxRtSeriesX4k));
        assert!(!grid_1080.contains(&PresetChoice::MaxRtSeriesS4k));
        assert_eq!(
            PresetChoice::MaxVisualsRt.display_name(&hw_1080),
            "Top-Notch Visuals (Ultra RT 1080p)"
        );
        assert_eq!(
            PresetChoice::MaxRtSeriesX2k.display_name(&hw_1080),
            "Max RT Series X — Max (1080p)"
        );

        let mut hw_4k = hw_1080.clone();
        hw_4k.display_w = 3840;
        hw_4k.display_h = 2160;
        let grid_4k = PresetChoice::visible_grid_for_hw(&hw_4k);
        assert_eq!(grid_4k.len(), 13);
        assert!(grid_4k.contains(&PresetChoice::MaxRtSeriesX4k));
        assert!(grid_4k.contains(&PresetChoice::MaxRtSeriesS4k));
        assert_eq!(
            PresetChoice::MaxVisualsRt.display_name(&hw_4k),
            "Top-Notch Visuals (Ultra RT 4K)"
        );
    }

    #[test]
    fn bare_optiscaler_ini_does_not_trigger_safe_mode_and_migrates_back_to_dxgi_insert() {
        let tmp = std::env::temp_dir().join(format!("m0_bare_opti_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let mods_dir = tmp.join("mods");
        std::fs::create_dir_all(&mods_dir).unwrap();
        std::fs::write(tmp.join("vodka.exe"), b"MZ").unwrap();
        std::fs::write(
            tmp.join("OptiScaler.ini"),
            "[Sharpness]\r\nOverrideSharpness=true\r\n",
        )
        .unwrap();

        // Bare OptiScaler.ini with zero OptiScaler/AMDNR DLLs must NOT trigger OptiScaler Safe mode!
        assert!(detect_optiscaler_in_vodka(&tmp).is_none());
        assert!(detect_optiscaler_in_larp(&tmp).is_none());

        // Simulate prior accidental OptiScaler-Safe install (`mods\M0ModMenu.dll` + `[Home]` 0x24)
        std::fs::write(
            mods_dir.join("M0ModMenu.dll"),
            b"MZ...M0ModMenuProxyMarker",
        )
        .unwrap();
        let hw = HardwareProfile::default();
        let old_hk = HotkeySettings {
            open_vk: 0x24, // Home
            ..HotkeySettings::default()
        };
        let log = install_m0_vodka(&tmp, &hw, old_hk).expect("migrate back to VODKA dxgi.dll");
        assert!(log.iter().any(|l| l.contains("Restored M0 Booster key to [Insert]")));
        assert!(tmp.join("dxgi.dll").is_file());
        assert!(!mods_dir.join("M0ModMenu.dll").exists());
        assert_eq!(load_hotkeys_from_larp(&tmp, &hw).open_vk, 0x2D);

        // With actual OptiScaler.dll present, detection MUST still activate cleanly!
        std::fs::write(tmp.join("OptiScaler.dll"), b"MZ...OptiScaler.dll...").unwrap();
        assert!(detect_optiscaler_in_vodka(&tmp).is_some());

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn vodka_direct_launch_env_never_locks_f10_frame_generation() {
        let mut hw = HardwareProfile::default();
        hw.update_gpu_full(m0_mod_menu::config::DxgiGpuInfo {
            name: "NVIDIA GeForce RTX 5060 Ti".into(),
            vendor_id: 0x10DE,
            device_id: 0x2D04,
            vram_mb: 16_050,
        });
        let tmp = std::env::temp_dir().join(format!("m0_direct_env_fg_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(tmp.join("M0ModMenu")).unwrap();
        std::fs::write(tmp.join("vodka.exe"), b"MZ").unwrap();
        let ini_dir = tmp.join("M0ModMenu");

        // 1. Reflex 2 (`reflex2_allow_fg = false`)
        let mut cfg = BoostConfig::for_hardware(&hw);
        cfg.reflex_mode = m0_mod_menu::config::ReflexMode::Reflex2FrameWarp;
        cfg.reflex2_allow_fg = false;
        cfg.dlss5_enabled = false;
        cfg.save(&ini_dir).unwrap();
        let r2_env = vodka_direct_launch_env(&tmp, &tmp, "", &hw);
        assert!(
            !r2_env.iter().any(|(k, _)| *k == "LARP_FRAME_GENERATION"),
            "Reflex 2 must not lock F10 Frame Generation via env: {r2_env:?}"
        );

        // 2. DLSS 5 FG (`dlss5_enabled = true`, `dlss5_fg_mult = 2`)
        cfg.reflex_mode = m0_mod_menu::config::ReflexMode::Reflex1;
        cfg.dlss5_enabled = true;
        cfg.dlss5_fg_mult = 2;
        cfg.save(&ini_dir).unwrap();
        let dlss5_env = vodka_direct_launch_env(&tmp, &tmp, "", &hw);
        assert!(
            !dlss5_env.iter().any(|(k, _)| *k == "LARP_FRAME_GENERATION"),
            "DLSS 5 FG must not lock F10 Frame Generation via env: {dlss5_env:?}"
        );

        // 3. Reflex 1 + DLSS 5 OFF
        cfg.dlss5_enabled = false;
        cfg.dlss5_fg_mult = 0;
        cfg.save(&ini_dir).unwrap();
        let clean_env = vodka_direct_launch_env(&tmp, &tmp, "", &hw);
        assert!(
            !clean_env.iter().any(|(k, _)| *k == "LARP_FRAME_GENERATION"),
            "Stock Reflex 1 must not lock F10 Frame Generation via env: {clean_env:?}"
        );

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn bogdy_normalize_env_patch_and_nvidia_direct_launch_env() {
        let tmp = std::env::temp_dir().join(format!("m0_bogdy_ops_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let v24 = tmp.join("v2.4.0");
        let v25 = tmp.join("v2.5.0");
        std::fs::create_dir_all(&v24).unwrap();
        std::fs::create_dir_all(v25.join("scripts")).unwrap();
        std::fs::create_dir_all(v25.join("dlss")).unwrap();
        std::fs::create_dir_all(v25.join("fsr")).unwrap();
        std::fs::write(v24.join("victory-amd.exe"), b"MZ").unwrap();
        std::fs::write(v25.join("victory-amd.exe"), b"MZ").unwrap();
        std::fs::write(v25.join("dlss").join("nvngx_dlss.dll"), b"MZ").unwrap();

        // Parent root automatically picks newest version (v2.5.0 over v2.4.0)
        assert_eq!(normalize_bogdy_dir(&tmp), Some(v25.clone()));
        assert_eq!(normalize_bogdy_dir(&v25), Some(v25.clone()));
        assert_eq!(normalize_port_dir_any(&tmp), Some(v25.clone()));

        let mut hw = HardwareProfile::default();
        hw.update_gpu_full(m0_mod_menu::config::DxgiGpuInfo {
            name: "NVIDIA GeForce RTX 5060 Ti".into(),
            vendor_id: 0x10DE,
            device_id: 0x2D04,
            vram_mb: 16_311,
        });
        hw.logical_cpus = 12;
        hw.total_ram_mb = 32_768;

        // Seed valid PE64 stubs in v2.5.0\streamline PLUS conflicting sl.dlss.dll to verify exclusion
        let bogdy_sl = v25.join("streamline");
        std::fs::create_dir_all(&bogdy_sl).unwrap();
        let mut pe64_stub = vec![0u8; 0x100];
        pe64_stub[0..2].copy_from_slice(b"MZ");
        pe64_stub[0x3C..0x40].copy_from_slice(&0x80u32.to_le_bytes());
        pe64_stub[0x80..0x84].copy_from_slice(b"PE\0\0");
        pe64_stub[0x80 + 22..0x80 + 24].copy_from_slice(&0x2000u16.to_le_bytes());
        pe64_stub[0x80 + 24..0x80 + 26].copy_from_slice(&0x020Bu16.to_le_bytes());
        for dll in BOGDY_VODKA_STREAMLINE_FILES {
            std::fs::write(bogdy_sl.join(dll), &pe64_stub).unwrap();
        }
        std::fs::write(bogdy_sl.join("sl.dlss.dll"), &pe64_stub).unwrap();

        // Patch stock ENV_AMD.ps1 and re-patch idempotently with Shield vs VODKA DLSS FG toggling
        let stock_ps1 = "function Set-BogdyEngineEnvironment {\r\n    # 4. AMD only.\r\n    if ($vendor -ne 'AMD') { return $vendor }\r\n}\r\n";
        std::fs::write(v25.join("scripts").join("ENV_AMD.ps1"), stock_ps1).unwrap();
        assert!(!is_bogdy_env_amd_nvidia_patched(&v25));
        patch_bogdy_env_amd_nvidia(&v25, &hw, true).unwrap();
        assert!(is_bogdy_env_amd_nvidia_patched(&v25));
        assert!(v25.join("scripts").join("ENV_AMD.ps1.orig.bak").is_file());
        let patched_on = std::fs::read_to_string(v25.join("scripts").join("ENV_AMD.ps1")).unwrap();
        assert!(patched_on.contains("no-streamline"), "{patched_on}");
        assert!(patched_on.contains("Mode=Shield-ON"), "{patched_on}");
        assert!(patched_on.contains("BOGDY_SWAPCHAIN_WINDOW"), "{patched_on}");

        patch_bogdy_env_amd_nvidia(&v25, &hw, false).unwrap();
        let patched_vodka = std::fs::read_to_string(v25.join("scripts").join("ENV_AMD.ps1")).unwrap();
        assert!(patched_vodka.contains("streamline-nv"), "{patched_vodka}");
        assert!(patched_vodka.contains("Mode=VODKA-DLSS-FG"), "{patched_vodka}");
        assert!(patched_vodka.contains("BOGDY_FG_PACE_MADE"), "{patched_vodka}");
        assert!(patched_vodka.contains("BOGDY_MFG_STREAMLINE_MOST"), "{patched_vodka}");
        assert!(patched_vodka.contains("BOGDY_HOST_NVIDIA"), "{patched_vodka}");
        assert!(patched_vodka.contains("BOGDY_NV_PRELOAD_L3"), "{patched_vodka}");
        assert!(patched_vodka.contains("BOGDY_NV_HOLD_FREED_VIEWS"), "{patched_vodka}");
        assert!(patched_vodka.contains("BOGDY_NV_ALIAS_SHARE_BY_NEED"), "{patched_vodka}");
        assert!(patched_vodka.contains("BOGDY_THROTTLE_NV_COMPILER"), "{patched_vodka}");
        assert!(patched_vodka.contains("BOGDY_GPU_UPLOAD"), "{patched_vodka}");
        assert!(patched_vodka.contains("BOGDY_SHARPENER"), "{patched_vodka}");
        assert!(patched_vodka.contains("BOGDY_SEND_AS_PREPARED"), "{patched_vodka}");

        let mut sample_json = "{\n  \"ray_tracing\": false,\n  \"rt_chosen\": false,\n  \"skip_intro\": false,\n  \"rt_prepared\": {\n  }\n}\n".to_owned();
        assert!(!is_bogdy_rt_shaders_prepared_in_json(&sample_json));
        assert!(json_patch_bool_field(&mut sample_json, "ray_tracing", true));
        assert!(json_patch_bool_field(&mut sample_json, "skip_intro", true));
        assert_eq!(json_extract_bool_field(&sample_json, "ray_tracing"), Some(true));
        assert_eq!(json_extract_bool_field(&sample_json, "skip_intro"), Some(true));
        let prep_json = "{\"rt_prepared\": {\"v2.5.0\": true}}";
        assert!(is_bogdy_rt_shaders_prepared_in_json(prep_json));

        let staged_nv = v25.join("M0ModMenu").join("streamline-nv");
        for dll in BOGDY_VODKA_STREAMLINE_FILES {
            assert!(staged_nv.join(dll).is_file(), "missing staged {dll}");
        }
        assert!(!staged_nv.join("sl.dlss.dll").exists(), "sl.dlss.dll must never be copied into streamline-nv");

        // Direct Play NVIDIA env defaults to VODKA DLSS FG (bogdy_streamline_shield=false)
        let env = bogdy_nvidia_direct_launch_env(&v25, &hw);
        assert!(env.iter().any(|(k, v)| *k == "BOGDY_GPU_VENDOR" && v == "NVIDIA"));
        assert!(env.iter().any(|(k, v)| *k == "BOGDY_SWAPCHAIN_WINDOW" && v == "0"));
        assert!(env.iter().any(|(k, v)| *k == "BOGDY_STREAMLINE_DIR" && v.to_ascii_lowercase().contains("streamline-nv")));
        assert!(env.iter().any(|(k, v)| *k == "BOGDY_NO_TEARING" && v == "0"));
        assert!(env.iter().any(|(k, v)| *k == "BOGDY_FG_PACE_MADE" && v == "1"));
        assert!(env.iter().any(|(k, v)| *k == "BOGDY_MFG_STREAMLINE_MOST" && v == "1"));
        assert!(env.iter().any(|(k, _)| *k == "BOGDY_RT"));

        // Streamline Shield ON falls back cleanly to no-streamline (isolated from host %LOCALAPPDATA%)
        let mut shield_cfg = BoostConfig::for_hardware(&hw);
        shield_cfg.bogdy_streamline_shield = true;
        shield_cfg.save(&v25.join("M0ModMenu")).unwrap();
        let env_shield = bogdy_nvidia_direct_launch_env(&v25, &hw);
        assert!(env_shield.iter().any(|(k, v)| *k == "BOGDY_STREAMLINE_DIR" && v.to_ascii_lowercase().contains("no-streamline")));

        // Verify v3.1.1 Deluxe AMD-only detection, ENV_AMD.ps1 patch, and dead-switch stripping
        assert!(!is_bogdy_v3_amd_only(&v25));
        let v311 = tmp.join("v3.1.1");
        std::fs::create_dir_all(v311.join("scripts")).unwrap();
        std::fs::create_dir_all(v311.join("fsr")).unwrap();
        std::fs::create_dir_all(v311.join("dlss")).unwrap();
        std::fs::write(v311.join("victory-amd.exe"), b"MZ").unwrap();
        std::fs::write(v311.join("build-info.json"), r#"{"profile":"amd","cpuTarget":"x86-64-v3"}"#).unwrap();
        std::fs::write(v311.join("scripts").join("settings.schema.json"), r#"{"schema":1,"engine":"3.1.1"}"#).unwrap();
        std::fs::write(v311.join("scripts").join("ENV_AMD.ps1"), stock_ps1).unwrap();
        assert_eq!(detect_bogdy_engine_version(&v311).as_deref(), Some("3.1.1"));
        assert!(is_bogdy_v3_amd_only(&v311));
        assert_eq!(normalize_bogdy_dir(&tmp), Some(v311.clone()));

        patch_bogdy_env_amd_nvidia(&v311, &hw, false).unwrap();
        let patched_v311 = std::fs::read_to_string(v311.join("scripts").join("ENV_AMD.ps1")).unwrap();
        assert!(patched_v311.contains("BOGDY_SETTINGS_SINGLE_SOURCE"), "{patched_v311}");
        assert!(patched_v311.contains("BOGDY_CORE_V3"), "{patched_v311}");
        assert!(!patched_v311.contains("BOGDY_STREAMLINE_DIR"), "{patched_v311}");
        assert!(!patched_v311.contains("BOGDY_SHARPENER"), "{patched_v311}");
        assert!(!patched_v311.contains("BOGDY_MFG_STREAMLINE_MOST"), "{patched_v311}");

        let env_v311 = bogdy_nvidia_direct_launch_env(&v311, &hw);
        assert!(env_v311.iter().any(|(k, v)| *k == "BOGDY_SETTINGS_SINGLE_SOURCE" && v == "1"));
        assert!(env_v311.iter().any(|(k, v)| *k == "BOGDY_CORE_V3" && v == "1"));
        assert!(env_v311.iter().any(|(k, _)| *k == "BOGDY_FPS_MODE"));
        assert!(env_v311.iter().any(|(k, _)| *k == "BOGDY_FG_VRAM_RESERVE_MB"));
        assert!(env_v311.iter().any(|(k, _)| *k == "BOGDY_TEXTURE_DETAIL"));
        for dead in [
            "BOGDY_STREAMLINE_DIR",
            "BOGDY_DLSS_PATH",
            "BOGDY_RR",
            "BOGDY_SHARPENER",
            "BOGDY_MFG_STREAMLINE_MOST",
        ] {
            assert!(!env_v311.iter().any(|(k, _)| *k == dead), "dead v3.1.1 switch {dead} must be omitted");
        }

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn max_visuals_rt_placed_second_in_grid_and_sets_vodka_direct_launch_env() {
        let mut hw = HardwareProfile {
            logical_cpus: 12,
            total_ram_mb: 32_768,
            display_w: 2560,
            display_h: 1440,
            display_hz: 165,
            ..HardwareProfile::default()
        };
        hw.update_gpu_full(m0_mod_menu::config::DxgiGpuInfo {
            name: "NVIDIA GeForce RTX 5060 Ti".into(),
            vendor_id: 0x10DE,
            device_id: 0x2D04,
            vram_mb: 16_384,
        });
        let grid = PresetChoice::visible_grid_for_hw(&hw);
        assert_eq!(grid[0], PresetChoice::SmartBalanced);
        assert_eq!(grid[1], PresetChoice::MaxVisualsRt);

        let tmp = std::env::temp_dir().join(format!("m0_vodka_ultra_env_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(tmp.join("M0ModMenu")).unwrap();

        let mut cfg = BoostConfig::for_hardware(&hw);
        cfg.apply_preset(SmartPreset::MaxVisualsRt, &hw);
        cfg.save(&tmp.join("M0ModMenu")).unwrap();

        let envs = vodka_direct_launch_env(&tmp, &tmp, "{\"launch\":{\"rt\":\"off\"}}", &hw);
        assert!(envs.iter().any(|(k, v)| *k == "LARP_RT" && v == "hardware"), "{envs:?}");
        assert!(envs.iter().any(|(k, v)| *k == "LARP_MIP_BIAS" && v == "-0.5"), "{envs:?}");

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn singleplayer_direct_launch_isolates_leonidamp_mods_while_preserving_original() {
        let hw = HardwareProfile::default();
        let base = std::env::temp_dir().join(format!("m0_sp_mp_iso_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);

        // 1. VODKA with only LeonidaMP mods -> staged empty mods-sp + LARP_NO_MODS=1, original intact
        let vodka = base.join("vodka");
        std::fs::create_dir_all(vodka.join("mods").join("eagle-eye")).unwrap();
        std::fs::create_dir_all(vodka.join("mods").join("Kerosene")).unwrap();
        std::fs::write(vodka.join("mods").join("eagle-eye.dll"), b"MZ").unwrap();
        std::fs::write(vodka.join("mods").join("eagle-eye").join("hud.ini"), b"hud").unwrap();
        std::fs::write(vodka.join("mods").join("Kerosene").join("k.txt"), b"k").unwrap();

        let v_env = vodka_direct_launch_env(&vodka, &vodka, "{}", &hw);
        assert!(
            v_env
                .iter()
                .any(|(k, v)| *k == "LARP_MODS_DIR" && v.ends_with("M0ModMenu\\mods-sp")),
            "{v_env:?}"
        );
        assert!(
            v_env.iter().any(|(k, v)| *k == "LARP_MODS_DIR_ONLY" && v == "1"),
            "{v_env:?}"
        );
        assert!(v_env.iter().any(|(k, v)| *k == "LARP_NO_MODS" && v == "1"), "{v_env:?}");
        assert!(vodka.join("mods").join("eagle-eye.dll").is_file());
        assert!(!vodka.join("M0ModMenu").join("mods-sp").join("eagle-eye.dll").exists());
        assert!(!vodka.join("M0ModMenu").join("mods-sp").join("Kerosene").exists());

        // 1b. VODKA with LeonidaMP + non-MP mod -> LARP_MODS_DIR_ONLY=1 still set without LARP_NO_MODS
        std::fs::write(vodka.join("mods").join("SpTrainer.asi"), b"asi").unwrap();
        let v_env_mixed = vodka_direct_launch_env(&vodka, &vodka, "{}", &hw);
        assert!(
            v_env_mixed
                .iter()
                .any(|(k, v)| *k == "LARP_MODS_DIR" && v.ends_with("M0ModMenu\\mods-sp")),
            "{v_env_mixed:?}"
        );
        assert!(
            v_env_mixed.iter().any(|(k, v)| *k == "LARP_MODS_DIR_ONLY" && v == "1"),
            "{v_env_mixed:?}"
        );
        assert!(!v_env_mixed.iter().any(|(k, _)| *k == "LARP_NO_MODS"), "{v_env_mixed:?}");

        // 2. Bogdy with LeonidaMP + SP trainer (BogdyMenu.asi, ViceHook.dll) -> mirrors SP mods only
        let bogdy = base.join("bogdy");
        std::fs::create_dir_all(bogdy.join("mods").join("Kerosene")).unwrap();
        std::fs::create_dir_all(bogdy.join("mods").join("BogdyMenu")).unwrap();
        std::fs::write(bogdy.join("mods").join("eagle-eye.dll"), b"MZ").unwrap();
        std::fs::write(bogdy.join("mods").join("Kerosene").join("k.txt"), b"k").unwrap();
        std::fs::write(bogdy.join("mods").join("BogdyMenu.asi"), b"asi").unwrap();
        std::fs::write(bogdy.join("mods").join("ViceHook.dll"), b"hook").unwrap();
        std::fs::write(bogdy.join("mods").join("ViceHook.log"), b"log").unwrap();
        std::fs::write(bogdy.join("mods").join("BogdyMenu").join("cfg.ini"), b"cfg").unwrap();

        let b_env = bogdy_nvidia_direct_launch_env(&bogdy, &hw);
        assert!(
            b_env
                .iter()
                .any(|(k, v)| *k == "BOGDY_MODS_DIR" && v.ends_with("M0ModMenu\\mods-sp")),
            "{b_env:?}"
        );
        assert!(!b_env.iter().any(|(k, _)| *k == "BOGDY_NO_MODS"), "{b_env:?}");
        let sp = bogdy.join("M0ModMenu").join("mods-sp");
        assert!(sp.join("BogdyMenu.asi").is_file());
        assert!(sp.join("ViceHook.dll").is_file());
        assert!(sp.join("BogdyMenu").join("cfg.ini").is_file());
        assert!(!sp.join("ViceHook.log").exists());
        assert!(!sp.join("eagle-eye.dll").exists());
        assert!(!sp.join("Kerosene").exists());
        assert!(bogdy.join("mods").join("eagle-eye.dll").is_file());

        // 3. VODKA with only VI:MP mods -> isolates vimp* + ViceHook.dll, sets LARP_NO_MODS=1, keeps original intact
        let vodka_vimp = base.join("vodka_vimp");
        std::fs::create_dir_all(vodka_vimp.join("mods")).unwrap();
        std::fs::write(vodka_vimp.join("mods").join("vimp.asi"), b"asi").unwrap();
        std::fs::write(vodka_vimp.join("mods").join("vimp.ini"), b"ini").unwrap();
        std::fs::write(vodka_vimp.join("mods").join("vimp_stream.dll"), b"MZ").unwrap();
        std::fs::write(vodka_vimp.join("mods").join("ViceHook.dll"), b"hook").unwrap();
        std::fs::write(vodka_vimp.join("mods").join("vimp-catz.log"), b"log").unwrap();
        std::fs::write(vodka_vimp.join("mods").join("vimp-sesion.txt"), b"sess").unwrap();

        let vimp_env = vodka_direct_launch_env(&vodka_vimp, &vodka_vimp, "{}", &hw);
        assert!(
            vimp_env
                .iter()
                .any(|(k, v)| *k == "LARP_MODS_DIR" && v.ends_with("M0ModMenu\\mods-sp")),
            "{vimp_env:?}"
        );
        assert!(
            vimp_env.iter().any(|(k, v)| *k == "LARP_MODS_DIR_ONLY" && v == "1"),
            "{vimp_env:?}"
        );
        assert!(
            vimp_env.iter().any(|(k, v)| *k == "LARP_NO_MODS" && v == "1"),
            "{vimp_env:?}"
        );
        let vimp_sp = vodka_vimp.join("M0ModMenu").join("mods-sp");
        assert!(!vimp_sp.join("vimp.asi").exists());
        assert!(!vimp_sp.join("vimp.ini").exists());
        assert!(!vimp_sp.join("vimp_stream.dll").exists());
        assert!(!vimp_sp.join("ViceHook.dll").exists());
        assert!(!vimp_sp.join("vimp-catz.log").exists());
        assert!(!vimp_sp.join("vimp-sesion.txt").exists());
        assert!(vodka_vimp.join("mods").join("vimp.asi").is_file());
        assert!(vodka_vimp.join("mods").join("vimp.ini").is_file());
        assert!(vodka_vimp.join("mods").join("vimp_stream.dll").is_file());
        assert!(vodka_vimp.join("mods").join("ViceHook.dll").is_file());

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn ultra_visuals_dlssnr_auto_bridge_and_amber_warning() {
        let base = std::env::temp_dir().join(format!("m0_dlssnr_warn_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);

        let mut hw_nv = HardwareProfile::default();
        hw_nv.is_nvidia = true;
        hw_nv.is_amd = false;

        let mut hw_amd = HardwareProfile::default();
        hw_amd.is_nvidia = false;
        hw_amd.is_amd = true;

        // 1. AMD emits NO DLSS 5 warning even without nvngx_dlssnr.dll
        let bogdy = base.join("bogdy");
        std::fs::create_dir_all(bogdy.join("M0ModMenu").join("neural")).unwrap();
        std::fs::write(bogdy.join("victory-amd.exe"), b"MZ").unwrap();
        assert!(ensure_or_warn_dlssnr_for_ultra_visuals(&bogdy, &hw_amd, true, false).is_empty());

        // 2. Missing nvngx_dlssnr.dll on NVIDIA emits non-blocking WARN lines for Bogdy and VODKA
        let bogdy_warn =
            ensure_or_warn_dlssnr_for_ultra_visuals_inner(&bogdy, &hw_nv, true, false, false);
        assert!(
            bogdy_warn.iter().any(|l| l.starts_with("WARN:")),
            "Bogdy NVIDIA missing DLSS NR must warn: {bogdy_warn:?}"
        );

        let vodka = base.join("vodka");
        std::fs::create_dir_all(vodka.join("M0ModMenu").join("neural")).unwrap();
        std::fs::write(vodka.join("vodka.exe"), b"MZ").unwrap();
        let vodka_warn =
            ensure_or_warn_dlssnr_for_ultra_visuals_inner(&vodka, &hw_nv, false, true, false);
        assert!(
            vodka_warn.iter().any(|l| l.starts_with("WARN:")),
            "VODKA NVIDIA missing DLSS NR must warn: {vodka_warn:?}"
        );

        // 3. Valid PE64 DLL in M0ModMenu\neural\nvngx_dlssnr.dll auto-bridges into dlss\ with zero warning
        let pe64_stub = verify_payload(PAYLOAD_DXGI, meta::DXGI_RAW_LEN, "dxgi.dll").unwrap();
        std::fs::write(
            vodka.join("M0ModMenu").join("neural").join("nvngx.dll"),
            &pe64_stub,
        )
        .unwrap();
        std::fs::write(
            vodka.join("M0ModMenu").join("neural").join("nvngx_dlssnr.dll"),
            &pe64_stub,
        )
        .unwrap();
        assert!(is_dlss5_nr_available_for_mode(&vodka, false, true));
        let vodka_ok =
            ensure_or_warn_dlssnr_for_ultra_visuals_inner(&vodka, &hw_nv, false, true, false);
        assert!(
            !vodka_ok.iter().any(|l| l.starts_with("WARN:")),
            "VODKA with M0ModMenu\\neural should auto-bridge without warning: {vodka_ok:?}"
        );
        assert!(vodka.join("dlss").join("nvngx_dlssnr.dll").is_file());

        std::fs::write(
            bogdy.join("M0ModMenu").join("neural").join("nvngx_dlssnr.dll"),
            &pe64_stub,
        )
        .unwrap();
        let bogdy_ok =
            ensure_or_warn_dlssnr_for_ultra_visuals_inner(&bogdy, &hw_nv, true, false, false);
        assert!(
            !bogdy_ok.iter().any(|l| l.starts_with("WARN:")),
            "Bogdy with M0ModMenu\\neural should auto-bridge without warning: {bogdy_ok:?}"
        );
        assert!(bogdy.join("dlss").join("nvngx_dlssnr.dll").is_file());

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn vodka_v081_direct_launch_env_reflex_ultrawide_and_int8_fg() {
        let tmp = std::env::temp_dir().join(format!("m0_vodka_v081_ops_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(tmp.join("M0ModMenu")).unwrap();
        std::fs::write(tmp.join("vodka.exe"), b"MZ").unwrap();
        let ini_dir = tmp.join("M0ModMenu");

        // 1. RTX 5060 Ti: Reflex Sleep split + Ultrawide Auto + no MFGUnlocker
        let mut hw_50 = HardwareProfile {
            logical_cpus: 12,
            total_ram_mb: 32_768,
            display_w: 3840,
            display_h: 1600,
            ..HardwareProfile::default()
        };
        hw_50.update_gpu_full(m0_mod_menu::config::DxgiGpuInfo {
            name: "NVIDIA GeForce RTX 5060 Ti".into(),
            vendor_id: 0x10DE,
            device_id: 0x2D04,
            vram_mb: 16_050,
        });
        let mut cfg_50 = BoostConfig::for_hardware(&hw_50);
        cfg_50.reflex_sleep = false;
        cfg_50.mfg_unlocker = true;
        cfg_50.save(&ini_dir).unwrap();
        let env_50 = vodka_direct_launch_env(
            &tmp,
            &tmp,
            r#"{"launch":{"ultrawide":true,"resolution":"auto","useMfgUnlocker":true}}"#,
            &hw_50,
        );
        assert!(env_50.iter().any(|(k, v)| *k == "LARP_SL_REFLEX_SLEEP" && v == "0"));
        assert!(env_50.iter().any(|(k, v)| *k == "LARP_REFLEX_CPU_SLEEP" && v == "never"));
        assert!(env_50.iter().any(|(k, v)| *k == "LARP_ULTRAWIDE" && v == "1"));
        assert!(!env_50.iter().any(|(k, _)| *k == "LARP_RESOLUTION"));
        assert!(!env_50.iter().any(|(k, v)| *k == "LARP_MFG_UNLOCKER" && v == "1"));

        // 2. RTX 3070 (Ampere) + dlssInt8: "auto-precision" -> LARP_DLSS_INT8_FG=1 & LARP_MFG_UNLOCKER=0
        let mut hw_30 = HardwareProfile {
            logical_cpus: 12,
            total_ram_mb: 32_768,
            ..HardwareProfile::default()
        };
        hw_30.update_gpu_full(m0_mod_menu::config::DxgiGpuInfo {
            name: "NVIDIA GeForce RTX 3070".into(),
            vendor_id: 0x10DE,
            device_id: 0x2484,
            vram_mb: 8_192,
        });
        let mut cfg_30 = BoostConfig::for_hardware(&hw_30);
        cfg_30.mfg_unlocker = true;
        cfg_30.dlss5_enabled = false;
        cfg_30.save(&ini_dir).unwrap();
        let env_30 = vodka_direct_launch_env(
            &tmp,
            &tmp,
            r#"{"launch":{"ultrawide":false,"dlssInt8":"auto-precision","useMfgUnlocker":true}}"#,
            &hw_30,
        );
        assert!(env_30.iter().any(|(k, v)| *k == "LARP_DLSS_INT8_FG" && v == "1"));
        assert!(env_30.iter().any(|(k, v)| *k == "LARP_MFG_UNLOCKER" && v == "0"));
        assert_eq!(env_30.iter().filter(|(k, _)| *k == "LARP_MFG_UNLOCKER").count(), 1);

        // 3. RTX 4080 (Ada) + DLSS 5 (openNR) -> LARP_MFG_UNLOCKER=0
        let mut hw_40 = HardwareProfile {
            logical_cpus: 16,
            total_ram_mb: 32_768,
            ..HardwareProfile::default()
        };
        hw_40.update_gpu_full(m0_mod_menu::config::DxgiGpuInfo {
            name: "NVIDIA GeForce RTX 4080".into(),
            vendor_id: 0x10DE,
            device_id: 0x2704,
            vram_mb: 16_384,
        });
        let mut cfg_40 = BoostConfig::for_hardware(&hw_40);
        cfg_40.mfg_unlocker = true;
        cfg_40.dlss5_enabled = true;
        cfg_40.dlss5_fg_mult = 0;
        cfg_40.save(&ini_dir).unwrap();
        let env_40 = vodka_direct_launch_env(
            &tmp,
            &tmp,
            r#"{"launch":{"ultrawide":false,"dlssInt8":"off","useMfgUnlocker":true}}"#,
            &hw_40,
        );
        assert!(env_40.iter().any(|(k, v)| *k == "LARP_MFG_UNLOCKER" && v == "0"));
        assert!(!env_40.iter().any(|(k, _)| *k == "LARP_DLSS_INT8_FG"));

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn ps5_pro_cli_grid_and_safe_launch_env_strip() {
        for alias in ["ps5", "ps5-pro", "ps5_pro", "ps5-pro-quality"] {
            assert_eq!(PresetChoice::from_cli(alias), Some(PresetChoice::Ps5ProQuality));
        }
        assert_eq!(
            PresetChoice::from_active_profile(ActiveProfile::Template(SmartPreset::Ps5ProQuality)),
            PresetChoice::Ps5ProQuality
        );
        assert_eq!(
            PresetChoice::Ps5ProQuality.to_smart_preset(),
            Some(SmartPreset::Ps5ProQuality)
        );
        assert_eq!(PresetChoice::Ps5ProQuality.preferred_launcher_hint(), "Series X");

        let mut hw = HardwareProfile {
            logical_cpus: 12,
            total_ram_mb: 32_768,
            display_w: 3840,
            display_h: 2160,
            display_hz: 120,
            ..HardwareProfile::default()
        };
        hw.update_gpu_full(m0_mod_menu::config::DxgiGpuInfo {
            name: "NVIDIA GeForce RTX 4090".into(),
            vendor_id: 0x10DE,
            device_id: 0x2684,
            vram_mb: 24_576,
        });
        let grid = PresetChoice::visible_grid_for_hw(&hw);
        assert_eq!(grid[0], PresetChoice::SmartBalanced);
        assert_eq!(grid[1], PresetChoice::MaxVisualsRt);
        assert_eq!(grid[2], PresetChoice::Ps5ProQuality);
        assert_eq!(grid.len(), 13);

        // Safe Launch env strip for Bogdy (preserves BOGDY_RT to keep pre-built RT shader cache valid)
        let mut bogdy_envs = vec![
            ("BOGDY_PRESET_PS5", "1".to_owned()),
            ("BOGDY_XESS_FG", "1".to_owned()),
            ("BOGDY_RR_PREWARM_SR", "1".to_owned()),
            ("BOGDY_FRAME_GENERATION", "2x".to_owned()),
            ("BOGDY_RT", "hardware".to_owned()),
            ("BOGDY_UPSCALER_SCALE", "0.67".to_owned()),
        ];
        apply_safe_launch_env(&mut bogdy_envs, true);
        assert!(!bogdy_envs.iter().any(|(k, _)| *k == "BOGDY_PRESET_PS5"));
        assert!(!bogdy_envs.iter().any(|(k, _)| *k == "BOGDY_RR_PREWARM_SR"));
        assert!(bogdy_envs.iter().any(|(k, v)| *k == "BOGDY_FRAME_GENERATION" && v == "off"));
        assert!(bogdy_envs.iter().any(|(k, v)| *k == "BOGDY_XESS_FG" && v == "0"));
        assert_eq!(bogdy_envs.iter().filter(|(k, _)| *k == "BOGDY_XESS_FG").count(), 1);
        assert!(bogdy_envs.iter().any(|(k, v)| *k == "BOGDY_RT" && v == "hardware"));
        assert!(bogdy_envs.iter().any(|(k, v)| *k == "BOGDY_RR" && v == "off"));
        assert!(bogdy_envs.iter().any(|(k, v)| *k == "BOGDY_UPSCALER_SCALE" && v == "0.5"));
        assert!(bogdy_envs.iter().any(|(k, v)| {
            *k == "VICTORY_F10_START"
                && v.contains("!ray_tracing=off")
                && v.contains("!frame_generation=off")
        }));

        // Safe Launch env strip for VODKA
        let mut vodka_envs = vec![
            ("LARP_RT", "hardware".to_owned()),
            ("LARP_XESS_FG", "3".to_owned()),
            ("LARP_MFG_UNLOCKER", "1".to_owned()),
        ];
        apply_safe_launch_env(&mut vodka_envs, false);
        assert!(vodka_envs.iter().any(|(k, v)| *k == "LARP_FRAME_GENERATION" && v == "off"));
        assert!(vodka_envs.iter().any(|(k, v)| *k == "LARP_XESS_FG" && v == "0"));
        assert!(vodka_envs.iter().any(|(k, v)| *k == "LARP_RT" && v == "off"));
        assert!(vodka_envs.iter().any(|(k, v)| *k == "LARP_RR" && v == "off"));
        assert!(vodka_envs.iter().any(|(k, v)| *k == "LARP_UPSCALER_SCALE" && v == "0.5"));
        assert!(vodka_envs.iter().any(|(k, v)| *k == "LARP_MFG_UNLOCKER" && v == "0"));
        assert_eq!(vodka_envs.iter().filter(|(k, _)| *k == "LARP_XESS_FG").count(), 1);

        // VODKA Direct Play PS5 Pro forces LARP_RT=hardware without LARP_MIP_BIAS=-0.5
        let tmp_vodka = std::env::temp_dir().join(format!("m0_vodka_ps5_env_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp_vodka);
        std::fs::create_dir_all(tmp_vodka.join("M0ModMenu")).unwrap();
        let mut cfg_ps5 = BoostConfig::for_hardware(&hw);
        cfg_ps5.apply_preset(SmartPreset::Ps5ProQuality, &hw);
        cfg_ps5.save(&tmp_vodka.join("M0ModMenu")).unwrap();
        let ps5_envs = vodka_direct_launch_env(
            &tmp_vodka,
            &tmp_vodka,
            "{\"launch\":{\"rt\":\"off\"}}",
            &hw,
        );
        assert!(ps5_envs.iter().any(|(k, v)| *k == "LARP_RT" && v == "hardware"), "{ps5_envs:?}");
        assert!(!ps5_envs.iter().any(|(k, _)| *k == "LARP_MIP_BIAS"), "{ps5_envs:?}");
        let _ = std::fs::remove_dir_all(&tmp_vodka);

        // Recent crash log detection
        let tmp = std::env::temp_dir().join(format!("m0_crash_detect_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(tmp.join("logs")).unwrap();
        std::fs::write(tmp.join("logs").join("crashes.log"), b"crash entry\n").unwrap();
        let note = detect_recent_crash_log(&tmp, false, false);
        assert!(note.is_some());
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn lmb_normalize_preset_sync_toggles_and_uninstall_roundtrip() {
        let dir = std::env::temp_dir().join(format!("m0_lmb_roundtrip_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("bin")).unwrap();
        std::fs::write(dir.join("larp-launcher.exe"), b"stub").unwrap();
        std::fs::write(dir.join("bin").join("larp.exe"), b"stub").unwrap();
        std::fs::write(
            dir.join("lmb.toml"),
            "[meta]\nschema_version = 1\ngame_dir = 'D:\\Games\\GTA6'\ncache_dir = 'D:\\Cache\\v08'\nprofile = \"series_x\"\n\n[graphics]\ndirectional_shadow_quality = \"high\"\nlocal_shadow_quality = \"medium\"\nsoft_shadows = \"high\"\nreflection_quality = \"high\"\nvolumetrics_quality = \"high\"\nwater_quality = \"high\"\n\n[overrides]\nLARP_D16_BIAS = \"1\"\n",
        )
        .unwrap();

        assert_eq!(normalize_lmb_dir(&dir), Some(dir.clone()));
        assert_eq!(normalize_lmb_dir(&dir.join("bin")), Some(dir.clone()));

        let mut hw = HardwareProfile::default();
        hw.is_nvidia = true;
        hw.is_amd = false;
        hw.vram_mb = 16_050;
        let hk = HotkeySettings::default();

        // PS5 Pro sync preserves game_dir, cache_dir, and [overrides]
        apply_preset_to_lmb(&dir, &hw, hk, PresetChoice::Ps5ProQuality).unwrap();
        let txt = std::fs::read_to_string(dir.join("lmb.toml")).unwrap();
        assert_eq!(read_lmb_toml_val(&txt, "meta", "game_dir").as_deref(), Some("D:\\Games\\GTA6"));
        assert_eq!(read_lmb_toml_val(&txt, "meta", "cache_dir").as_deref(), Some("D:\\Cache\\v08"));
        assert_eq!(read_lmb_toml_val(&txt, "overrides", "LARP_D16_BIAS").as_deref(), Some("1"));
        assert_eq!(read_lmb_toml_val(&txt, "meta", "profile").as_deref(), Some("ps5_pro"));
        assert_eq!(read_lmb_toml_val(&txt, "graphics", "rr_raw").as_deref(), Some("true"));
        assert_eq!(read_lmb_toml_val(&txt, "graphics", "rt_ultra").as_deref(), Some("crisp"));
        assert_eq!(read_lmb_toml_val(&txt, "raw_block", "texture_streaming_quality").as_deref(), Some("high"));
        assert_eq!(read_lmb_toml_val(&txt, "raw_block", "ped_max_texture_quality").as_deref(), Some("ultra"));
        assert_eq!(read_lmb_toml_val(&txt, "raw_block", "max_tex_upgrades_per_frame").as_deref(), Some("20"));
        assert!(!dir.join("options.ini").exists(), "must never create options.ini for LMB");

        // High End PC -> MaxFpsSeriesS MUST update [graphics] AND clear heavy [raw_block] ultra overrides!
        apply_preset_to_lmb(&dir, &hw, hk, PresetChoice::MaxVisualsRt).unwrap();
        let he = std::fs::read_to_string(dir.join("lmb.toml")).unwrap();
        assert_eq!(read_lmb_toml_val(&he, "meta", "profile").as_deref(), Some("high_end_pc"));
        assert_eq!(read_lmb_toml_val(&he, "graphics", "directional_shadow_quality").as_deref(), Some("ultra"));
        assert_eq!(read_lmb_toml_val(&he, "graphics", "local_shadow_quality").as_deref(), Some("ultra"));
        assert_eq!(read_lmb_toml_val(&he, "graphics", "soft_shadows").as_deref(), Some("ultra"));
        assert_eq!(read_lmb_toml_val(&he, "graphics", "reflection_quality").as_deref(), Some("ultra"));
        assert_eq!(read_lmb_toml_val(&he, "graphics", "volumetrics_quality").as_deref(), Some("ultra"));
        assert_eq!(read_lmb_toml_val(&he, "graphics", "water_quality").as_deref(), Some("high"));
        for dup_key in [
            "directional_shadow_quality",
            "local_shadow_quality",
            "soft_shadows",
            "reflection_quality",
            "volumetrics_quality",
            "water_quality",
        ] {
            assert_eq!(read_lmb_toml_val(&he, "raw_block", dup_key), None, "duplicate `{dup_key}` in [raw_block]");
        }
        assert_eq!(read_lmb_toml_val(&he, "raw_block", "bvh_quality").as_deref(), Some("ultra+"));
        assert_eq!(read_lmb_toml_val(&he, "raw_block", "tex_lod_scale_global").as_deref(), Some("4"));
        assert_eq!(read_lmb_toml_val(&he, "raw_block", "max_tex_upgrades_per_frame").as_deref(), Some("40"));

        apply_preset_to_lmb(&dir, &hw, hk, PresetChoice::MaxFpsSeriesS).unwrap();
        let mf = std::fs::read_to_string(dir.join("lmb.toml")).unwrap();
        assert_eq!(read_lmb_toml_val(&mf, "meta", "console").as_deref(), Some("series-s"));
        assert_eq!(read_lmb_toml_val(&mf, "meta", "profile").as_deref(), Some("series_s"));
        assert_eq!(read_lmb_toml_val(&mf, "graphics", "upscaler_mode").as_deref(), Some("performance"));
        assert_eq!(read_lmb_toml_val(&mf, "graphics", "dlss_preset").as_deref(), Some("k"));
        assert_eq!(read_lmb_toml_val(&mf, "graphics", "latency_mode").as_deref(), Some("reflex_boost"));
        assert_eq!(read_lmb_toml_val(&mf, "graphics", "fg_multiplier").as_deref(), Some("off"));
        assert_eq!(read_lmb_toml_val(&mf, "graphics", "rt_ultra").as_deref(), Some("off"));
        assert_eq!(read_lmb_toml_val(&mf, "graphics", "rr_raw").as_deref(), Some("false"));
        assert_eq!(read_lmb_toml_val(&mf, "graphics", "directional_shadow_quality").as_deref(), Some("default"));
        assert_eq!(read_lmb_toml_val(&mf, "graphics", "local_shadow_quality").as_deref(), Some("default"));
        assert_eq!(read_lmb_toml_val(&mf, "graphics", "soft_shadows").as_deref(), Some("default"));
        assert_eq!(read_lmb_toml_val(&mf, "graphics", "reflection_quality").as_deref(), Some("default"));
        assert_eq!(read_lmb_toml_val(&mf, "graphics", "volumetrics_quality").as_deref(), Some("default"));
        assert_eq!(read_lmb_toml_val(&mf, "graphics", "water_quality").as_deref(), Some("default"));
        assert_eq!(read_lmb_toml_val(&mf, "graphics", "hair_tile_shadows").as_deref(), Some("true"));
        assert_eq!(read_lmb_toml_val(&mf, "graphics", "view_distance").as_deref(), Some("0.65"));
        assert_eq!(read_lmb_toml_val(&mf, "graphics", "lod_scale").as_deref(), Some("0.5"));
        for dup_key in [
            "directional_shadow_quality",
            "local_shadow_quality",
            "soft_shadows",
            "reflection_quality",
            "volumetrics_quality",
            "water_quality",
            "lod_scale",
        ] {
            assert_eq!(read_lmb_toml_val(&mf, "raw_block", dup_key), None, "duplicate `{dup_key}` in [raw_block]");
        }
        for retail_kept in [
            "global_illumination_quality",
            "lighting_quality",
            "directional_shadow_quality",
            "shadow_soft_shadows",
            "bvh_quality",
            "rt_directional_shadows",
            "rt_dynamic_shadows",
        ] {
            assert_eq!(read_lmb_toml_val(&mf, "raw_block", retail_kept), None, "must keep Series S retail `{retail_kept}`");
        }
        assert_eq!(read_lmb_toml_val(&mf, "raw_block", "vrs_enabled").as_deref(), Some("off"));
        assert_eq!(read_lmb_toml_val(&mf, "raw_block", "directional_screen_space_shadow_quality").as_deref(), Some("0"));
        assert_eq!(read_lmb_toml_val(&mf, "raw_block", "grass_lod").as_deref(), Some("0.25"));
        assert_eq!(read_lmb_toml_val(&mf, "raw_block", "small_cull_threshold").as_deref(), Some("4"));
        assert_eq!(read_lmb_toml_val(&mf, "raw_block", "vehicle_hd_count").as_deref(), Some("0"));
        assert_eq!(read_lmb_toml_val(&mf, "raw_block", "max_tex_upgrades_per_frame").as_deref(), Some("5"));
        assert_eq!(read_lmb_toml_val(&mf, "raw_block", "tex_lod_scale_global"), None);
        assert_eq!(read_lmb_toml_val(&mf, "overrides", "LARP_D16_BIAS").as_deref(), Some("1"));

        // RTX 5060 Ti @ 300 Hz gets 3x MFG on MaxFpsSeriesS.
        let mut hw50 = hw.clone();
        hw50.gpu_name = "NVIDIA GeForce RTX 5060 Ti".into();
        hw50.display_hz = 300;
        apply_preset_to_lmb(&dir, &hw50, hk, PresetChoice::MaxFpsSeriesS).unwrap();
        let mf50 = std::fs::read_to_string(dir.join("lmb.toml")).unwrap();
        assert_eq!(read_lmb_toml_val(&mf50, "graphics", "fg_multiplier").as_deref(), Some("3x"));

        // SeriesXBalanced must be distinct from Ps5ProQuality (no forced PS5 Pro ultra RT / rr_raw).
        apply_preset_to_lmb(&dir, &hw, hk, PresetChoice::SeriesXBalanced).unwrap();
        let sxb = std::fs::read_to_string(dir.join("lmb.toml")).unwrap();
        assert_eq!(read_lmb_toml_val(&sxb, "meta", "profile").as_deref(), Some("series_x"));
        assert_eq!(read_lmb_toml_val(&sxb, "graphics", "upscaler_mode").as_deref(), Some("balanced"));
        assert_eq!(read_lmb_toml_val(&sxb, "graphics", "rr_raw").as_deref(), Some("false"));
        assert_eq!(read_lmb_toml_val(&sxb, "graphics", "rt_ultra").as_deref(), Some("off"));

        // MaxRtSeriesS2k / MaxRtSeriesS4k must preserve RT instead of collapsing to all-low MaxFps.
        apply_preset_to_lmb(&dir, &hw, hk, PresetChoice::MaxRtSeriesS2k).unwrap();
        let mrs2 = std::fs::read_to_string(dir.join("lmb.toml")).unwrap();
        assert_eq!(read_lmb_toml_val(&mrs2, "meta", "console").as_deref(), Some("series-s"));
        assert_eq!(read_lmb_toml_val(&mrs2, "graphics", "rt_ultra").as_deref(), Some("crisp"));
        assert_eq!(read_lmb_toml_val(&mrs2, "graphics", "rr_raw").as_deref(), Some("true"));
        assert_eq!(read_lmb_toml_val(&mrs2, "graphics", "fg_multiplier").as_deref(), Some("2x"));

        // KeepCurrent must leave lmb.toml untouched.
        apply_preset_to_lmb(&dir, &hw, hk, PresetChoice::KeepCurrent).unwrap();
        let kept = std::fs::read_to_string(dir.join("lmb.toml")).unwrap();
        assert_eq!(read_lmb_toml_val(&kept, "meta", "console").as_deref(), Some("series-s"));
        assert_eq!(read_lmb_toml_val(&kept, "graphics", "fg_multiplier").as_deref(), Some("2x"));

        apply_preset_to_lmb(&dir, &hw, hk, PresetChoice::LowVramSafe).unwrap();
        let lv = std::fs::read_to_string(dir.join("lmb.toml")).unwrap();
        assert_eq!(read_lmb_toml_val(&lv, "meta", "profile").as_deref(), Some("low_spec_8gb"));
        assert_eq!(read_lmb_toml_val(&lv, "graphics", "vram_limit").as_deref(), Some("85"));
        assert_eq!(read_lmb_toml_val(&lv, "graphics", "stream_budget").as_deref(), Some("3600"));
        assert_eq!(read_lmb_toml_val(&lv, "graphics", "rr_raw").as_deref(), Some("false"));
        assert_eq!(read_lmb_toml_val(&lv, "graphics", "upscaler_mode").as_deref(), Some("performance"));

        apply_preset_to_lmb(&dir, &hw, hk, PresetChoice::Dlss5Neural).unwrap();
        let d5 = std::fs::read_to_string(dir.join("lmb.toml")).unwrap();
        assert_eq!(read_lmb_toml_val(&d5, "graphics", "fg_multiplier").as_deref(), Some("off"));
        assert_eq!(read_lmb_toml_val(&d5, "graphics", "rr_raw").as_deref(), Some("true"));

        // Power toggles
        let (rr_next, _) = toggle_lmb_rr_raw(&dir).unwrap();
        assert!(!rr_next);
        let (fg_next, _) = cycle_lmb_fg_mult(&dir).unwrap();
        assert_eq!(fg_next, "2x");
        let (fg_next2, _) = cycle_lmb_fg_mult(&dir).unwrap();
        assert_eq!(fg_next2, "3x");

        // Install & Uninstall roundtrip (LMB-native mods\M0ModMenu.dll only)
        if !is_lmb_running() {
            install_m0_lmb(&dir, &hw, hk, PresetChoice::Ps5ProQuality).unwrap();
            assert!(is_m0_installed_lmb(&dir));
            assert!(!dir.join("bin").join("dxgi.dll").exists());
            assert!(!dir.join("options.ini").exists());
            assert!(dir.join("M0ModMenu").join("trainer").join("rvas.json").is_file());

            uninstall_m0_lmb(&dir, true).unwrap();
            assert!(!is_m0_installed_lmb(&dir));
            assert!(dir.join("lmb.toml").is_file());
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn new_port_launch_helpers_find_game_dir_and_leila_exe() {
        let tmp = std::env::temp_dir().join(format!("m0_new_port_launch_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let game = tmp.join("Game");
        let teq = game.join("Tequila");
        let leila = tmp.join("Leila");
        std::fs::create_dir_all(&teq).unwrap();
        std::fs::create_dir_all(&leila).unwrap();
        std::fs::write(game.join("game_scarlett_master.exe"), b"MZ").unwrap();
        let cfg = format!(
            "{{\"paths\":{{\"gameDir\":\"{}\"}}}}",
            game.display().to_string().replace('\\', "\\\\")
        );
        assert_eq!(find_tequila_game_dir(&teq, &cfg), Some(game.clone()));
        assert_eq!(find_tequila_game_dir(&teq, "{}"), Some(game));

        assert!(find_leila_exe(&leila).is_none());
        std::fs::write(leila.join("Leila.V2.3.exe"), b"MZ").unwrap();
        assert_eq!(find_leila_exe(&leila), Some(leila.join("Leila.V2.3.exe")));
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn vodka_continued_takes_priority_over_legacy_vodka_and_syncs_launcher_config() {
        let tmp = std::env::temp_dir().join(format!("m0_vodka_cont_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);

        // 1. Fresh VODKA Continued-only folder (no legacy vodka.exe)
        let fresh = tmp.join("vodka-continued-win64");
        std::fs::create_dir_all(&fresh).unwrap();
        std::fs::write(fresh.join("vodka-continued.exe"), b"MZcont").unwrap();
        std::fs::write(fresh.join("vodka-continued-launcher.exe"), b"MZcontl").unwrap();
        assert_eq!(normalize_vodka_dir(&fresh), Some(fresh.clone()));
        assert_eq!(normalize_vodka_dir(&tmp), Some(fresh.clone()));
        assert_eq!(vodka_runtime_exe(&fresh), Some(fresh.join("vodka-continued.exe")));
        assert_eq!(
            vodka_launcher_exe(&fresh),
            Some(fresh.join("vodka-continued-launcher.exe"))
        );

        // 2. Mixed folder with BOTH legacy vodka.exe/vodka-launcher.exe and Continued
        let mixed = tmp.join("Vodka");
        std::fs::create_dir_all(&mixed).unwrap();
        std::fs::write(mixed.join("vodka.exe"), b"MZold").unwrap();
        std::fs::write(mixed.join("vodka-launcher.exe"), b"MZoldl").unwrap();
        std::fs::write(mixed.join("vodka-continued.exe"), b"MZnew").unwrap();
        std::fs::write(mixed.join("vodka-continued-launcher.exe"), b"MZnewl").unwrap();
        let old_exe_escaped = mixed.join("vodka.exe").to_string_lossy().replace('\\', "\\\\");
        let cfg_path = mixed.join("launcher-config.json");
        std::fs::write(
            &cfg_path,
            format!(
                "{{\n  \"paths\": {{\n    \"gameDir\": \"D:\\\\GTA6\",\n    \"larpExe\": \"{old_exe_escaped}\"\n  }},\n  \"keepMe\": true\n}}\n"
            ),
        )
        .unwrap();

        assert_eq!(normalize_vodka_dir(&mixed), Some(mixed.clone()));
        assert_eq!(vodka_runtime_exe(&mixed), Some(mixed.join("vodka-continued.exe")));
        assert_eq!(
            vodka_launcher_exe(&mixed),
            Some(mixed.join("vodka-continued-launcher.exe"))
        );
        assert_eq!(sync_vodka_continued_launcher_config(&mixed), Some(cfg_path.clone()));
        let updated = std::fs::read_to_string(&cfg_path).unwrap();
        assert_eq!(
            json_extract_string_field(&updated, "larpExe").as_deref(),
            Some(mixed.join("vodka-continued.exe").to_string_lossy().as_ref())
        );
        assert_eq!(
            json_extract_string_field(&updated, "gameDir").as_deref(),
            Some(r"D:\GTA6")
        );
        assert!(updated.contains("\"keepMe\": true"));

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn mandy_and_suspect_and_leila_detect_and_pick_updated_exes() {
        let tmp = std::env::temp_dir().join(format!("m0_multiport_exe_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);

        // Mandy v2.2.7 layout: mandy-launcher.exe + leonida.exe (no Mandy.exe)
        let mandy = tmp.join("Mandy");
        std::fs::create_dir_all(&mandy).unwrap();
        std::fs::write(mandy.join("mandy-launcher.exe"), b"MZ").unwrap();
        std::fs::write(mandy.join("leonida.exe"), b"MZ").unwrap();
        assert!(is_mandy_root(&mandy));
        assert_eq!(normalize_mandy_dir(&mandy), Some(mandy.clone()));
        assert_eq!(mandy_launch_exe(&mandy), Some(mandy.join("mandy-launcher.exe")));
        assert_eq!(classify_port_exe("leonida.exe"), Some("MANDY"));
        assert_eq!(classify_port_exe("mandy-launcher.exe"), None);

        // Suspect: picks highest versioned native\Suspect-Native-*.exe
        let suspect = tmp.join("Suspect");
        std::fs::create_dir_all(suspect.join("native")).unwrap();
        std::fs::write(suspect.join("native").join("Suspect-Native-3.1.0.exe"), b"MZ").unwrap();
        std::fs::write(suspect.join("native").join("Suspect-Native-3.3.0.exe"), b"MZ").unwrap();
        assert!(is_suspect_root(&suspect));
        assert_eq!(
            suspect_launch_exe(&suspect),
            Some(suspect.join("native").join("Suspect-Native-3.3.0.exe"))
        );

        // Leila: picks highest versioned Leila.V*.exe when unversioned leila.exe is absent
        let leila = tmp.join("Leila");
        std::fs::create_dir_all(&leila).unwrap();
        std::fs::write(leila.join("Leila.V2.3.exe"), b"MZ").unwrap();
        std::fs::write(leila.join("Leila.V2.5.1.exe"), b"MZ").unwrap();
        assert_eq!(find_leila_exe(&leila), Some(leila.join("Leila.V2.5.1.exe")));

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn lmb_moonshot_v09_fresh_install_preset_nvprofile_and_uninstall_without_bin_larp_exe() {
        let tmp = std::env::temp_dir().join(format!("m0_lmb_moonshot_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let lmb = tmp.join("LarpMoreBetter");
        std::fs::create_dir_all(lmb.join("tools")).unwrap();
        std::fs::write(lmb.join("larp-launcher.exe"), b"MZ").unwrap();
        std::fs::write(
            lmb.join("release-manifest.json"),
            r#"{"package_format":"moonshot-v1","version":"0.9.1"}"#,
        )
        .unwrap();
        std::fs::write(lmb.join("tools").join("larp_runtime.dll"), b"MZ").unwrap();

        // Normalize accepts root, tools\, and parent dir containing LarpMoreBetter.
        assert_eq!(normalize_lmb_dir(&lmb), Some(lmb.clone()));
        assert_eq!(normalize_lmb_dir(&lmb.join("tools")), Some(lmb.clone()));
        assert_eq!(normalize_lmb_dir(&tmp), Some(lmb.clone()));

        assert!(is_lmb_moonshot(&lmb));
        assert!(!lmb_supports_legacy_nvprofile(&lmb));
        assert_eq!(probe_lmb_nvprofile_status(&lmb), None);

        let hw = HardwareProfile::detect_basic();
        let nv_msg = run_lmb_nv_profile_fix(&lmb, &hw).expect("moonshot nvprofile ok");
        assert!(nv_msg.contains("Moonshot"), "{nv_msg}");

        // Fresh install without bin\larp.exe or lmb.toml.
        let hk = HotkeySettings::default();
        install_m0_lmb(&lmb, &hw, hk, PresetChoice::KeepCurrent).expect("moonshot install ok");
        assert!(lmb.join("mods").join("M0ModMenu.dll").is_file());
        assert!(lmb.join("M0ModMenu").join("trainer").join("rvas.json").is_file());
        assert!(lmb.join("M0ModMenu").join("trainer").join("names.json").is_file());
        assert!(!lmb.join("options.ini").exists());
        assert!(!lmb.join("bin").join("dxgi.dll").exists());
        assert!(!lmb.join("lmb.toml").exists());
        let cfg = BoostConfig::load(&lmb.join("M0ModMenu"), &hw);
        assert!(cfg.mod_menu_only);

        // Applying a preset writes lmb.toml without injecting stale cache-v08 on Moonshot.
        apply_preset_to_lmb(&lmb, &hw, hk, PresetChoice::Ps5ProQuality).expect("preset ok");
        let toml_txt = std::fs::read_to_string(lmb.join("lmb.toml")).unwrap();
        assert!(toml_txt.contains("profile = \"ps5_pro\""), "{toml_txt}");
        assert!(!toml_txt.contains("cache-v08"), "{toml_txt}");

        // Cache dir resolution prefers cache-v10 > cache-v09 > cache-v08, and packs on Moonshot.
        std::fs::create_dir_all(lmb.join("packs")).unwrap();
        assert_eq!(resolve_lmb_cache_dir(&lmb, ""), lmb.join("packs"));
        std::fs::create_dir_all(lmb.join("cache-v08")).unwrap();
        std::fs::create_dir_all(lmb.join("cache-v09")).unwrap();
        std::fs::create_dir_all(lmb.join("cache-v10")).unwrap();
        assert_eq!(resolve_lmb_cache_dir(&lmb, ""), lmb.join("cache-v10"));

        // Clean uninstall removes mods\M0ModMenu.dll.
        uninstall_m0_lmb(&lmb, true).expect("moonshot uninstall ok");
        assert!(!lmb.join("mods").join("M0ModMenu.dll").exists());

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn lmb_upgraded_v08_to_v09_hybrid_treats_as_moonshot_and_prefers_root_larp_exe() {
        let tmp = std::env::temp_dir().join(format!("m0_lmb_hybrid_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(tmp.join("bin")).unwrap();
        std::fs::create_dir_all(tmp.join("tools")).unwrap();
        std::fs::write(tmp.join("bin").join("larp.exe"), b"MZold").unwrap();
        std::fs::write(tmp.join("tools").join("larp_runtime.dll"), b"MZnew").unwrap();
        std::fs::write(tmp.join("larp.exe"), b"MZroot").unwrap();

        assert!(is_lmb_moonshot(&tmp));
        assert!(!lmb_supports_legacy_nvprofile(&tmp));
        assert_eq!(lmb_choose_exe(&tmp), tmp.join("larp.exe"));

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn lmb_normalize_handles_hyphenated_and_nested_zip_wrapper_dirs() {
        let tmp = std::env::temp_dir().join(format!("m0_lmb_nested_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);

        let direct_hyphen = tmp.join("larp-more-better");
        std::fs::create_dir_all(direct_hyphen.join("tools")).unwrap();
        std::fs::write(direct_hyphen.join("larp-launcher.exe"), b"MZ").unwrap();
        std::fs::write(direct_hyphen.join("tools").join("larp_runtime.dll"), b"MZ").unwrap();
        assert_eq!(normalize_lmb_dir(&direct_hyphen), Some(direct_hyphen.clone()));
        assert_eq!(normalize_lmb_dir(&tmp), Some(direct_hyphen));

        let wrapper = tmp.join("wrapper");
        let nested = wrapper.join("LarpMoreBetter-v0.9.1");
        std::fs::create_dir_all(nested.join("tools")).unwrap();
        std::fs::write(nested.join("larp-launcher.exe"), b"MZ").unwrap();
        std::fs::write(nested.join("tools").join("larp_runtime.dll"), b"MZ").unwrap();
        assert_eq!(normalize_lmb_dir(&wrapper), Some(nested));

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn cnf_v2_detect_install_game_txt_and_uninstall_roundtrip() {
        let tmp = std::env::temp_dir().join(format!("m0_cnf_ops_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let wrapper = tmp.join("downloads");
        let cnf = wrapper.join("cnf-ee424ca0e9");
        std::fs::create_dir_all(cnf.join("bin")).unwrap();
        std::fs::write(cnf.join("bin").join("cnf.exe"), b"MZcnf").unwrap();
        std::fs::write(cnf.join("bin").join("sl.interposer.dll"), b"MZsigned").unwrap();
        assert_eq!(normalize_cnf_dir(&cnf), Some(cnf.clone()));
        assert_eq!(normalize_cnf_dir(&cnf.join("bin")), Some(cnf.clone()));
        assert_eq!(normalize_cnf_dir(&wrapper), Some(cnf.clone()));
        assert_eq!(classify_port_exe("cnf.exe"), Some("CNF"));

        let hw = HardwareProfile::detect_basic();
        let hk = HotkeySettings::default();
        install_m0_cnf(&cnf, &hw, hk).expect("install_m0_cnf ok");
        assert!(cnf.join("bin").join("dxgi.dll").is_file());
        assert!(cnf.join("M0ModMenu").join("trainer").join("rvas.json").is_file());
        assert!(!cnf.join("options.ini").exists());
        assert_eq!(
            std::fs::read(cnf.join("bin").join("sl.interposer.dll")).unwrap(),
            b"MZsigned"
        );
        let cfg = BoostConfig::load(&cnf.join("M0ModMenu"), &hw);
        assert!(cfg.mod_menu_only);
        assert!(cfg.disable_eco_qos && cfg.high_res_timer_1ms && cfg.keep_awake);

        uninstall_m0_cnf(&cnf, true).expect("uninstall_m0_cnf ok");
        assert!(!cnf.join("bin").join("dxgi.dll").exists());
        assert_eq!(
            std::fs::read(cnf.join("bin").join("sl.interposer.dll")).unwrap(),
            b"MZsigned"
        );

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
