//! Self-contained M0 Mod Menu installation, uninstallation, payload verification,
//! and automatic Larp folder discovery (zero external scripts or dependencies).

use std::path::{Path, PathBuf};

mod meta {
    include!(concat!(env!("OUT_DIR"), "/payload_meta.rs"));
}

const PAYLOAD_DXGI: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/payload_dxgi.zlib"));
const PAYLOAD_RVAS: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/payload_rvas.zlib"));
const PAYLOAD_NAMES: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/payload_names.zlib"));

fn decompress_payload(compressed: &[u8], expected_len: usize, label: &str) -> Result<Vec<u8>, String> {
    let mut out = vec![0u8; expected_len];
    let (slice, rc) = zlib_rs::decompress_slice(&mut out, compressed, zlib_rs::InflateConfig::default());
    if rc != zlib_rs::ReturnCode::Ok || slice.len() != expected_len {
        return Err(format!(
            "Failed to decompress embedded {label} payload (rc={rc:?}, got {} / {expected_len} bytes)",
            slice.len()
        ));
    }
    Ok(out)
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
    if p.join("bin").join("larp.exe").is_file() {
        return Some(p);
    }
    if p.join("Larp").join("bin").join("larp.exe").is_file() {
        return Some(p.join("Larp"));
    }
    if p.join("larp.exe").is_file()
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

/// Returns true if `larp.exe` is currently running (so we can warn cleanly before overwriting `dxgi.dll`).
#[cfg(windows)]
pub fn is_larp_running() -> bool {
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
        if name.eq_ignore_ascii_case("larp.exe") {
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
pub fn is_larp_running() -> bool {
    false
}

/// Checks if M0 Mod Menu is already installed in `larp_dir`.
pub fn is_m0_installed(larp_dir: &Path) -> bool {
    let dll = larp_dir.join("bin").join("dxgi.dll");
    dll.is_file() && is_m0_proxy_dll(&dll)
}

/// Installs or updates M0 Mod Menu cleanly into `larp_dir`.
pub fn install_m0(raw_path: &Path) -> Result<Vec<String>, String> {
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

    let dxgi_bytes = decompress_payload(PAYLOAD_DXGI, meta::DXGI_RAW_LEN, "dxgi.dll")?;
    let rvas_bytes = decompress_payload(PAYLOAD_RVAS, meta::RVAS_RAW_LEN, "rvas.json")?;
    let names_bytes = decompress_payload(PAYLOAD_NAMES, meta::NAMES_RAW_LEN, "names.json")?;

    // Preserve any third-party dxgi.dll (ReShade / SpecialK / etc.) as dxgi_chain.dll
    let dst_dll = bin_dir.join("dxgi.dll");
    let chain_dll = bin_dir.join("dxgi_chain.dll");
    if dst_dll.is_file() && !is_m0_proxy_dll(&dst_dll) && !chain_dll.is_file() {
        std::fs::rename(&dst_dll, &chain_dll).map_err(|e| {
            format!("Failed to preserve existing third-party dxgi.dll as dxgi_chain.dll: {e}")
        })?;
        log.push("Preserved existing third-party dxgi.dll -> bin\\dxgi_chain.dll".into());
    }

    std::fs::write(&dst_dll, &dxgi_bytes).map_err(|e| {
        format!(
            "Failed to write {}: {e} (make sure larp.exe is closed and folder is writable)",
            dst_dll.display()
        )
    })?;
    log.push(format!(
        "Installed dxgi.dll ({:.2} MB) -> {}",
        dxgi_bytes.len() as f64 / (1024.0 * 1024.0),
        dst_dll.display()
    ));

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

    log.push("READY! Launch Larp normally — M0 auto-tunes on first launch.".into());
    log.push("Hotkeys: [Insert] M0 Menu  |  [F4] GTA VI Trainer  |  [Tab] Switch  |  [F6] Waypoint".into());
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
            "larp.exe is currently running! Close Larp first, then click Uninstall again.".into(),
        );
    }

    let mut log = Vec::new();
    let bin_dir = larp_dir.join("bin");
    let mods_dir = larp_dir.join("mods");
    let m0_dir = larp_dir.join("M0ModMenu");

    let dst_dll = bin_dir.join("dxgi.dll");
    let chain_dll = bin_dir.join("dxgi_chain.dll");
    if dst_dll.is_file() {
        if is_m0_proxy_dll(&dst_dll) {
            std::fs::remove_file(&dst_dll)
                .map_err(|e| format!("Failed to remove dxgi.dll: {e}"))?;
            log.push("Removed M0 Mod Menu proxy (bin\\dxgi.dll)".into());
        } else {
            log.push("Skipped bin\\dxgi.dll (belongs to another overlay, not M0)".into());
        }
    } else {
        log.push("bin\\dxgi.dll was already absent".into());
    }

    if chain_dll.is_file() && !dst_dll.is_file() {
        std::fs::rename(&chain_dll, &dst_dll)
            .map_err(|e| format!("Failed to restore dxgi_chain.dll: {e}"))?;
        log.push("Restored previous third-party overlay: dxgi_chain.dll -> dxgi.dll".into());
    }

    let disabled_ps_dll = mods_dir.join("protagonist-swap.dll.disabled-by-m0");
    let old_ps_dll = mods_dir.join("protagonist-swap.dll");
    if disabled_ps_dll.is_file() && !old_ps_dll.is_file() {
        let _ = std::fs::rename(&disabled_ps_dll, &old_ps_dll);
        log.push("Restored standalone mods\\protagonist-swap.dll".into());
    }

    if purge_config && m0_dir.is_dir() {
        std::fs::remove_dir_all(&m0_dir)
            .map_err(|e| format!("Failed to remove M0ModMenu folder: {e}"))?;
        log.push("Deleted saved M0ModMenu settings & cache folder".into());
    } else if m0_dir.is_dir() {
        log.push("Kept your saved settings in Larp\\M0ModMenu (safe for reinstall)".into());
    }

    log.push("Uninstall complete.".into());
    Ok(log)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_payload_integrity_and_full_install_uninstall_roundtrip() {
        // 1. Verify embedded dxgi.dll decompresses to a valid PE with M0ModMenuProxyMarker
        let dll = decompress_payload(PAYLOAD_DXGI, meta::DXGI_RAW_LEN, "dxgi.dll").unwrap();
        assert_eq!(&dll[0..2], b"MZ");
        assert!(contains_bytes(&dll, b"M0ModMenuProxyMarker"));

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

        // Normalize works from parent folder too!
        assert_eq!(normalize_larp_dir(&tmp), Some(larp.clone()));

        let ilog = install_m0(&tmp).expect("install M0");
        assert!(!ilog.is_empty());
        assert!(is_m0_installed(&larp));
        assert_eq!(
            std::fs::read(larp.join("bin").join("dxgi_chain.dll")).unwrap(),
            b"MZthirdparty-reshade"
        );
        assert!(larp.join("M0ModMenu").join("trainer").join("rvas.json").is_file());
        assert!(larp.join("M0ModMenu").join("trainer").join("names.json").is_file());
        assert!(larp.join("M0ModMenu").join("trainer").join("protagonist-swap.ini").is_file());
        assert!(!larp.join("mods").join("protagonist-swap.dll").exists());
        assert!(larp.join("mods").join("protagonist-swap.dll.disabled-by-m0").is_file());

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
}
