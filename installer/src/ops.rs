//! Self-contained M0 Mod Menu installation, uninstallation, payload verification,
//! hotkey configuration, and automatic Larp folder discovery (zero external scripts or dependencies).

use std::path::{Path, PathBuf};

use m0_mod_menu::config::{
    ActiveProfile, BoostConfig, HardwareProfile, SmartPreset, vk_display_name,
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
    let larp_dir = normalize_larp_dir(larp_raw).ok_or_else(|| {
        format!(
            "Select a valid Larp folder first (missing bin\\larp.exe in {}).",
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
    Ok(vec![
        format!("Imported DLSS 5 Neural runtime from: {}", found_src.display()),
        format!("Installed ({copied} file(s) updated) -> {}", dst_neural.display()),
        "READY! In-game DLSS 5 Neural Engine is now unlocked.".into(),
    ])
}

/// Returns true if `Larp\M0ModMenu\neural\` already contains a ready DLSS 5 runtime.
pub fn is_dlss5_installed(larp_dir: &Path) -> bool {
    neural_engine::is_valid_runtime_dir(&larp_dir.join("M0ModMenu").join("neural"))
}

/// Returns true if `Larp\bin\fsr\` already contains official AMD FidelityFX SDK v2.4.0+
/// (`FSR 4.1.2` + `FSR-FG 4.0.2`).
pub fn is_fsr_latest_installed(larp_dir: &Path) -> bool {
    m0_mod_menu::amd_support::detect_fsr_runtime(larp_dir).is_latest_sdk_240()
}

/// Detects any installed AMD DLSS 5 Neural Rendering backend (`AMDLSS5`, `NeuralHub`, `DLSSNR-AMD`).
pub fn detect_amd_nr_backend(larp_dir: &Path) -> m0_mod_menu::amd_support::AmdNeuralBackend {
    m0_mod_menu::amd_support::detect_amd_neural_backend(larp_dir)
}

pub const DLSS5_RUNTIME_HOST: &str = "github.com";
pub const DLSS5_RUNTIME_PATH: &str =
    "/AntiDajjal/m0-mod-menu/releases/download/dlss5-runtime/M0-DLSS5-Runtime.zip";
pub const DLSS5_RUNTIME_URL: &str =
    "https://github.com/AntiDajjal/m0-mod-menu/releases/download/dlss5-runtime/M0-DLSS5-Runtime.zip";

fn crc32_ieee(data: &[u8]) -> u32 {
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

/// Safely extracts ONLY the allowlisted DLSS 5 runtime DLLs (`nvngx.dll`, `nvngx_dlssnr.dll`,
/// `nvngx_dlssg.dll`, `Spout.dll`, `SpoutDX.dll`) from a standard ZIP archive with CRC-32 check.
pub fn extract_dlss5_zip(zip_path: &Path, dst_dir: &Path) -> Result<Vec<String>, String> {
    use std::io::{Read, Seek, SeekFrom};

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

    std::fs::create_dir_all(dst_dir)
        .map_err(|e| format!("Failed to create {}: {e}", dst_dir.display()))?;

    let mut extracted = Vec::new();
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

        // Sanitize: basename only & strict allowlist (immune to zip-slip!)
        let base = raw_name.rsplit(['/', '\\']).next().unwrap_or("");
        let Some(&canon_name) = DLSS5_RUNTIME_FILES
            .iter()
            .find(|&&allow| allow.eq_ignore_ascii_case(base))
        else {
            continue;
        };
        if uncomp_size > 512 * 1024 * 1024 || comp_size > 512 * 1024 * 1024 {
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
        let lfh_name_len = u16_le(&lfh, 26) as u64;
        let lfh_extra_len = u16_le(&lfh, 28) as u64;
        let data_off = lfh_offset + 30 + lfh_name_len + lfh_extra_len;
        f.seek(SeekFrom::Start(data_off))
            .map_err(|e| format!("Seek data for {canon_name} failed: {e}"))?;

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
                    return Err(format!(
                        "Deflate failed for {canon_name} (rc={rc:?}, got {} / {uncomp_size} bytes)",
                        decoded.len()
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
        if actual_crc != expected_crc {
            return Err(format!(
                "CRC-32 mismatch for {canon_name} (expected 0x{expected_crc:08X}, got 0x{actual_crc:08X}) — please retry download."
            ));
        }

        let dst_file = dst_dir.join(canon_name);
        std::fs::write(&dst_file, &raw_out)
            .map_err(|e| format!("Failed to write {}: {e}", dst_file.display()))?;
        extracted.push(format!(
            "{canon_name} ({:.2} MB)",
            raw_out.len() as f64 / (1024.0 * 1024.0)
        ));
    }

    if !neural_engine::is_valid_runtime_dir(dst_dir) {
        return Err("Archive extracted, but required nvngx.dll + nvngx_dlssnr.dll were missing.".into());
    }
    Ok(extracted)
}

/// Downloads `M0-DLSS5-Runtime.zip` from GitHub via native `winhttp.dll` (streaming to disk with
/// live byte progress) and extracts the verified DLLs directly into `Larp\M0ModMenu\neural\`.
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

    let larp_dir = normalize_larp_dir(larp_raw).ok_or_else(|| {
        format!(
            "Select a valid Larp folder first (missing bin\\larp.exe in {}).",
            larp_raw.display()
        )
    })?;
    if is_larp_running() {
        return Err(
            "larp.exe is currently running! Close the game first, then click Download DLSS 5 again."
                .into(),
        );
    }

    let dst_neural = larp_dir.join("M0ModMenu").join("neural");
    std::fs::create_dir_all(&dst_neural)
        .map_err(|e| format!("Failed to create {}: {e}", dst_neural.display()))?;
    let tmp_zip = dst_neural.join(".m0_dlss5_runtime.zip.part");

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
    let agent = w(&format!("M0-Mod-Menu-Setup/{}", env!("CARGO_PKG_VERSION")));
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

    on_progress(downloaded, total_bytes, "Extracting");
    let extracted = extract_dlss5_zip(&tmp_zip, &dst_neural);
    let _ = std::fs::remove_file(&tmp_zip);
    let files = extracted?;

    let mut log = vec![
        format!(
            "Downloaded M0-DLSS5-Runtime.zip ({:.2} MB) from GitHub!",
            downloaded as f64 / (1024.0 * 1024.0)
        ),
        format!("Extracted {} DLL(s) -> {}", files.len(), dst_neural.display()),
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

    let larp_dir = normalize_larp_dir(larp_raw).ok_or_else(|| {
        format!(
            "Select a valid Larp folder first (missing bin\\larp.exe in {}).",
            larp_raw.display()
        )
    })?;
    if is_larp_running() {
        return Err(
            "larp.exe is currently running! Close the game first, then click Download FSR 4.1.2 again."
                .into(),
        );
    }

    let dst_fsr = larp_dir.join("bin").join("fsr");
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
    let agent = w(&format!("M0-Mod-Menu-Setup/{}", env!("CARGO_PKG_VERSION")));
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
    StockClean = 10,
}

impl PresetChoice {
    pub const ALL: [PresetChoice; 11] = [
        PresetChoice::KeepCurrent,
        PresetChoice::SmartBalanced,
        PresetChoice::MaxFpsSeriesS,
        PresetChoice::SeriesXBalanced,
        PresetChoice::MaxRtSeriesX2k,
        PresetChoice::MaxRtSeriesS2k,
        PresetChoice::MaxRtSeriesX4k,
        PresetChoice::MaxRtSeriesS4k,
        PresetChoice::MaxVisualsRt,
        PresetChoice::LowVramSafe,
        PresetChoice::StockClean,
    ];

    pub fn step(self, delta: i32) -> Self {
        let len = Self::ALL.len() as i32;
        let next = (self as i32 + delta).rem_euclid(len) as usize;
        Self::ALL[next]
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
            Self::LowVramSafe => Some(SmartPreset::LowVramSafe),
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
            ActiveProfile::Template(SmartPreset::LowVramSafe) => Self::LowVramSafe,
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
            "max-visuals" | "visuals" | "cinema" => Some(Self::MaxVisualsRt),
            "low-vram" | "lowvram" | "8gb" | "safe" => Some(Self::LowVramSafe),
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
            Self::MaxVisualsRt => "Max Visuals (Series X 4K + 3x)",
            Self::LowVramSafe => "Low-VRAM Safe (8-12 GB)",
            Self::StockClean => "Stock Clean (A/B Compare)",
        }
    }

    pub fn summary(self) -> &'static str {
        match self {
            Self::KeepCurrent => "Preserves your saved custom tweaks & F10 settings untouched",
            Self::SmartBalanced => "Auto-tuned for your exact GPU, VRAM, CPU & RAM (Recommended)",
            Self::MaxFpsSeriesS => "Highest FPS & lowest VRAM — Series S + Quality + 2x FG",
            Self::SeriesXBalanced => "Crisp 1440p Series X RT + Quality + 2x FG + Neural Clarity",
            Self::MaxRtSeriesX2k => "1440p Series X Full RT + 4x FG (Shader-hash-safe City RT)",
            Self::MaxRtSeriesS2k => "1440p Series S Max RT + 3x FG (Lower VRAM & CPU draw calls)",
            Self::MaxRtSeriesX4k => "4K 2160p Series X Max RT + 4x FG (RTX 4090 / 5090 / 24-32G)",
            Self::MaxRtSeriesS4k => "4K 2160p Series S Max RT + 3x FG (Smooth 4K RT w/ headroom)",
            Self::MaxVisualsRt => "4K Series X Ultra Visuals + 3x FG + Neural Clarity sharpening",
            Self::LowVramSafe => "Safe 8-12 GB VRAM cap + shared alias + 512M mips (Series S)",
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
            | Self::MaxVisualsRt => "Series X",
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
    PresetChoice::from_active_profile(cfg.active_profile)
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

    // Sync options.ini (strict options.ps1-safe) + F10 settings.ini if preset sets a picture target
    let opt_ini = larp_dir.join("options.ini");
    if opt_ini.is_file() {
        if let Err(e) = injector::sync_options_ini_at(&opt_ini, &cfg, hw) {
            log.push(format!("Note: options.ini sync skipped ({e})"));
        } else {
            log.push("Synced Larp\\options.ini (strict options.ps1-safe)".into());
        }
    }
    if cfg.f10_picture_target != m0_mod_menu::config::F10PictureTarget::KeepUserCurrent {
        let f10_ini = larp_dir.join("data").join("7952987A").join("settings.ini");
        if let Some(parent) = f10_ini.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Err(e) = injector::sync_f10_settings_ini_at(&f10_ini, &cfg, hw) {
            log.push(format!("Note: F10 settings.ini sync skipped ({e})"));
        } else {
            log.push(format!(
                "Synced F10 picture profile ({}) -> data\\7952987A\\settings.ini",
                cfg.f10_picture_target.name()
            ));
        }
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
    pub auto_check_updates: bool,
    pub auto_install_updates: bool,
}

impl Default for HotkeySettings {
    fn default() -> Self {
        Self {
            open_vk: 0x2D,     // Insert
            trainer_vk: 0x73,  // F4
            waypoint_vk: 0x75, // F6
            auto_check_updates: true,
            auto_install_updates: true,
        }
    }
}

/// Loads saved hotkeys & auto-update preference from `Larp\M0ModMenu\M0Config.ini` if present.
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
        auto_check_updates: cfg.auto_check_updates,
        auto_install_updates: cfg.auto_install_updates,
    }
}

/// Saves hotkeys & auto-update toggle into `Larp\M0ModMenu\M0Config.ini` (preserving all existing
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
    cfg.auto_check_updates = hk.auto_check_updates;
    cfg.auto_install_updates = hk.auto_install_updates;
    cfg.sanitize_guardrails();
    let saved_path = cfg
        .save(&m0_dir)
        .map_err(|e| format!("Failed to save {}: {e}", m0_dir.join("M0Config.ini").display()))?;
    let sanitized = HotkeySettings {
        open_vk: cfg.open_vk,
        trainer_vk: cfg.trainer_vk,
        waypoint_vk: cfg.waypoint_vk,
        auto_check_updates: cfg.auto_check_updates,
        auto_install_updates: cfg.auto_install_updates,
    };
    let summary = format!(
        "Saved keybinds & updater -> {}  (Menu=[{}] | Trainer=[{}] | Waypoint=[{}] | Auto-Check={} | Auto-Install={})",
        saved_path.display(),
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
#[cfg(all(windows, not(test)))]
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

#[cfg(any(not(windows), test))]
pub fn is_larp_running() -> bool {
    false
}

/// Checks if M0 Mod Menu is already installed in `larp_dir`.
pub fn is_m0_installed(larp_dir: &Path) -> bool {
    let dll = larp_dir.join("bin").join("dxgi.dll");
    dll.is_file() && is_m0_proxy_dll(&dll)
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
    let _ = m0_mod_menu::updater::cleanup_stale_old_files(&bin_dir, "dxgi.dll");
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
            log.push("Tip: Click 'DOWNLOAD DLSS 5' above to auto-download & install the optional DLSS 5 Neural Engine runtime (~116 MB) directly from GitHub!".into());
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

    // Write configured hotkeys + hardware-auto-tuned M0Config.ini (preserving any existing user config!)
    let (saved_hk, hk_msg) = save_hotkeys_to_larp(&larp_dir, hw, hk)?;
    log.push(hk_msg);

    log.push("READY! Click 'LAUNCH SERIES X' / 'LAUNCH SERIES S' below, or launch via your normal series-x.cmd / series-s.cmd anytime.".into());
    log.push(format!(
        "Hotkeys: [{}] M0 Menu  |  [{}] GTA VI Trainer  |  [Tab] Switch  |  [{}] Waypoint",
        vk_display_name(saved_hk.open_vk),
        vk_display_name(saved_hk.trainer_vk),
        vk_display_name(saved_hk.waypoint_vk),
    ));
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

    let _ = m0_mod_menu::updater::cleanup_stale_old_files(&bin_dir, "dxgi.dll");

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
            auto_check_updates: false,
            auto_install_updates: false,
        };
        let ilog = install_m0(&tmp, &hw, custom_hk).expect("install M0");
        assert!(!ilog.is_empty());
        assert!(is_m0_installed(&larp));
        assert_eq!(load_hotkeys_from_larp(&larp, &hw), custom_hk);

        // Standalone hotkey update persists cleanly without reinstalling
        let updated_hk = HotkeySettings {
            open_vk: 0x2D,    // Insert
            trainer_vk: 0x72, // F3
            waypoint_vk: 0x00, // Off
            auto_check_updates: true,
            auto_install_updates: true,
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

        let plog = apply_preset_to_larp(&larp, &hw, updated_hk, PresetChoice::MaxRtSeriesX4k)
            .expect("apply MaxRtSeriesX4k preset");
        assert!(!plog.is_empty());
        assert_eq!(
            load_preset_from_larp(&larp, &hw),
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
}
