//! Zero-dependency native Windows (`winhttp.dll`) GitHub Releases auto-update checker.
//!
//! Queries `https://api.github.com/repos/AntiDajjal/m0-mod-menu/releases/latest` asynchronously
//! with bounded timeouts (never blocks `Present()` or GUI startup; degrades quietly when offline).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

pub const GITHUB_REPO_OWNER: &str = "AntiDajjal";
pub const GITHUB_REPO_NAME: &str = "m0-mod-menu";
pub const RELEASES_PAGE_URL: &str = "https://github.com/AntiDajjal/m0-mod-menu/releases/latest";
pub const CREATOR_NAME: &str = "Moiz Chouhan";
pub const SUPPORT_URL: &str = "https://buymeacoffee.com/m012";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpdateState {
    Idle,
    Checking,
    UpToDate {
        latest_tag: String,
    },
    UpdateAvailable {
        latest_tag: String,
        html_url: String,
        setup_exe_url: Option<String>,
    },
    Offline(String),
}

impl UpdateState {
    pub fn short_badge(&self) -> String {
        match self {
            Self::Idle => "IDLE".into(),
            Self::Checking => "CHECKING...".into(),
            Self::UpToDate { latest_tag } => format!("UP TO DATE ({latest_tag})"),
            Self::UpdateAvailable { latest_tag, .. } => format!("UPDATE {latest_tag}!"),
            Self::Offline(_) => "OFFLINE".into(),
        }
    }

    pub fn is_update_available(&self) -> bool {
        matches!(self, Self::UpdateAvailable { .. })
    }
}

static UPDATE_STATE: OnceLock<Mutex<UpdateState>> = OnceLock::new();
static CHECK_STARTED: AtomicBool = AtomicBool::new(false);
static TOAST_EMITTED: AtomicBool = AtomicBool::new(false);

fn state_lock() -> &'static Mutex<UpdateState> {
    UPDATE_STATE.get_or_init(|| Mutex::new(UpdateState::Idle))
}

pub fn current_state() -> UpdateState {
    state_lock()
        .lock()
        .map(|g| g.clone())
        .unwrap_or(UpdateState::Idle)
}

/// Returns `Some((latest_tag, url))` exactly once when a newer GitHub release is discovered.
pub fn take_new_update_notice() -> Option<(String, String)> {
    if TOAST_EMITTED.load(Ordering::Acquire) {
        return None;
    }
    if let UpdateState::UpdateAvailable {
        latest_tag,
        html_url,
        ..
    } = current_state()
        && !TOAST_EMITTED.swap(true, Ordering::AcqRel)
    {
        return Some((latest_tag, html_url));
    }
    None
}

/// Spawns a single non-blocking background GitHub update check (safe to call repeatedly).
pub fn spawn_background_check(enabled: bool) {
    if !enabled || CHECK_STARTED.swap(true, Ordering::AcqRel) {
        return;
    }
    spawn_check_inner(None);
}

/// Forces a fresh background update check (used by manual "Check for Updates" button or Setup EXE).
pub fn spawn_check_with_callback(on_done: impl FnOnce(UpdateState) + Send + 'static) {
    spawn_check_inner(Some(Box::new(on_done)));
}

fn spawn_check_inner(cb: Option<Box<dyn FnOnce(UpdateState) + Send>>) {
    if let Ok(mut g) = state_lock().lock() {
        *g = UpdateState::Checking;
    }
    let _ = std::thread::Builder::new()
        .name("m0-update-check".into())
        .spawn(move || {
            let result = check_latest_github_release_blocking(env!("CARGO_PKG_VERSION"));
            if let Ok(mut g) = state_lock().lock() {
                *g = result.clone();
            }
            if let Some(f) = cb {
                f(result);
            }
        });
}

/// Parses `"v1.2.3"` / `"1.2.3-beta"` into `(major, minor, patch)`.
pub fn parse_semver_triplet(raw: &str) -> Option<(u32, u32, u32)> {
    let clean = raw
        .trim()
        .trim_start_matches(['v', 'V'])
        .split(['-', '+'])
        .next()?;
    let mut parts = clean.split('.');
    let major = parts.next()?.parse::<u32>().ok()?;
    let minor = parts.next().and_then(|s| s.parse::<u32>().ok()).unwrap_or(0);
    let patch = parts.next().and_then(|s| s.parse::<u32>().ok()).unwrap_or(0);
    Some((major, minor, patch))
}

pub fn is_newer_version(current: &str, latest: &str) -> bool {
    match (parse_semver_triplet(current), parse_semver_triplet(latest)) {
        (Some(cur), Some(lat)) => lat > cur,
        _ => false,
    }
}

/// Minimal zero-dependency JSON string field extractor (sufficient for GitHub Releases API response).
fn extract_json_string(json: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\"");
    let mut search_from = 0usize;
    while let Some(rel) = json[search_from..].find(&needle) {
        let pos = search_from + rel + needle.len();
        let rest = json[pos..].trim_start();
        if let Some(after_colon) = rest.strip_prefix(':') {
            let val = after_colon.trim_start();
            if let Some(after_quote) = val.strip_prefix('"') {
                let mut out = String::new();
                let mut chars = after_quote.chars();
                while let Some(c) = chars.next() {
                    if c == '\\' {
                        if let Some(esc) = chars.next() {
                            match esc {
                                '"' | '\\' | '/' => out.push(esc),
                                'n' => out.push('\n'),
                                'r' => out.push('\r'),
                                't' => out.push('\t'),
                                other => out.push(other),
                            }
                        }
                    } else if c == '"' {
                        return Some(out);
                    } else {
                        out.push(c);
                    }
                }
            }
        }
        search_from = pos;
    }
    None
}

fn extract_setup_exe_download_url(json: &str) -> Option<String> {
    let mut pos = 0usize;
    while let Some(rel) = json[pos..].find("\"browser_download_url\"") {
        let start = pos + rel;
        if let Some(url) = extract_json_string(&json[start..], "browser_download_url")
            && url.to_ascii_lowercase().ends_with("m0-mod-menu-setup.exe")
        {
            return Some(url);
        }
        pos = start + 22;
    }
    None
}

pub fn parse_github_release_json(json: &str, current_version: &str) -> UpdateState {
    let Some(tag) = extract_json_string(json, "tag_name") else {
        return UpdateState::Offline("Unexpected GitHub API response".into());
    };
    let html_url = extract_json_string(json, "html_url")
        .unwrap_or_else(|| RELEASES_PAGE_URL.to_owned());
    let setup_exe_url = extract_setup_exe_download_url(json);

    if is_newer_version(current_version, &tag) {
        UpdateState::UpdateAvailable {
            latest_tag: tag,
            html_url,
            setup_exe_url,
        }
    } else {
        UpdateState::UpToDate { latest_tag: tag }
    }
}

/// Synchronously queries GitHub Releases API over HTTPS using native `winhttp.dll`.
pub fn check_latest_github_release_blocking(current_version: &str) -> UpdateState {
    match fetch_latest_release_json() {
        Ok(body) => parse_github_release_json(&body, current_version),
        Err(e) => UpdateState::Offline(e),
    }
}

/// Opens a URL in the user's default browser cleanly (no console window).
#[cfg(windows)]
pub fn open_url_in_browser(url: &str) -> Result<(), String> {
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
    let op: Vec<u16> = "open\0".encode_utf16().collect();
    let file: Vec<u16> = url.encode_utf16().chain(std::iter::once(0)).collect();
    let res = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            op.as_ptr(),
            file.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            1, // SW_SHOWNORMAL
        )
    };
    if res > 32 {
        Ok(())
    } else {
        Err(format!("Could not open browser (ShellExecuteW={res})"))
    }
}

#[cfg(not(windows))]
pub fn open_url_in_browser(_url: &str) -> Result<(), String> {
    Err("Browser open supported on Windows only".into())
}

#[cfg(windows)]
fn fetch_latest_release_json() -> Result<String, String> {
    use std::ffi::c_void;

    type HInternet = *mut c_void;
    const WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY: u32 = 4;
    const WINHTTP_FLAG_SECURE: u32 = 0x0080_0000;
    const INTERNET_DEFAULT_HTTPS_PORT: u16 = 443;
    const WINHTTP_ADDREQ_FLAG_ADD: u32 = 0x2000_0000;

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
        fn WinHttpAddRequestHeaders(
            h_request: HInternet,
            lpsz_headers: *const u16,
            dw_headers_length: u32,
            dw_modifiers: u32,
        ) -> i32;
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

    let w = |s: &str| -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() };
    let agent = w(&format!("M0-Mod-Menu/{}", env!("CARGO_PKG_VERSION")));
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
        return Err("WinHttpOpen failed".into());
    }
    unsafe {
        let _ = WinHttpSetTimeouts(session.0, 3000, 4000, 4000, 5000);
    }

    let host = w("api.github.com");
    let conn = HandleGuard(unsafe {
        WinHttpConnect(session.0, host.as_ptr(), INTERNET_DEFAULT_HTTPS_PORT, 0)
    });
    if conn.0.is_null() {
        return Err("Could not connect to api.github.com".into());
    }

    let verb = w("GET");
    let path = w(&format!(
        "/repos/{GITHUB_REPO_OWNER}/{GITHUB_REPO_NAME}/releases/latest"
    ));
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
        return Err("WinHttpOpenRequest failed".into());
    }

    let hdrs = w("Accept: application/vnd.github+json\r\nX-GitHub-Api-Version: 2022-11-28\r\n");
    unsafe {
        let _ = WinHttpAddRequestHeaders(
            req.0,
            hdrs.as_ptr(),
            (hdrs.len() - 1) as u32,
            WINHTTP_ADDREQ_FLAG_ADD,
        );
        if WinHttpSendRequest(req.0, std::ptr::null(), 0, std::ptr::null_mut(), 0, 0, 0) == 0 {
            return Err("Offline or GitHub unreachable".into());
        }
        if WinHttpReceiveResponse(req.0, std::ptr::null_mut()) == 0 {
            return Err("No response from GitHub".into());
        }
    }

    let mut body = Vec::with_capacity(8192);
    loop {
        let mut avail = 0u32;
        if unsafe { WinHttpQueryDataAvailable(req.0, &mut avail) } == 0 || avail == 0 {
            break;
        }
        let to_read = avail.min(16_384) as usize;
        let mut chunk = vec![0u8; to_read];
        let mut read = 0u32;
        if unsafe {
            WinHttpReadData(
                req.0,
                chunk.as_mut_ptr().cast(),
                to_read as u32,
                &mut read,
            )
        } == 0
            || read == 0
        {
            break;
        }
        body.extend_from_slice(&chunk[..read as usize]);
        if body.len() > 256 * 1024 {
            break;
        }
    }
    String::from_utf8(body).map_err(|_| "Invalid UTF-8 from GitHub".into())
}

#[cfg(not(windows))]
fn fetch_latest_release_json() -> Result<String, String> {
    Err("Unsupported platform".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_and_github_release_json_parsing_work() {
        assert_eq!(parse_semver_triplet("v1.0.0"), Some((1, 0, 0)));
        assert_eq!(parse_semver_triplet("1.2.10-beta"), Some((1, 2, 10)));
        assert!(is_newer_version("1.0.0", "v1.1.0"));
        assert!(is_newer_version("1.1.0", "v2.0.0"));
        assert!(!is_newer_version("1.1.0", "v1.1.0"));
        assert!(!is_newer_version("1.2.0", "v1.1.9"));

        let sample = r#"{
            "tag_name": "v1.2.0",
            "html_url": "https://github.com/AntiDajjal/m0-mod-menu/releases/tag/v1.2.0",
            "assets": [
                {"browser_download_url": "https://github.com/AntiDajjal/m0-mod-menu/releases/download/v1.2.0/M0-Mod-Menu-Setup.exe"}
            ]
        }"#;
        let st = parse_github_release_json(sample, "1.1.0");
        assert_eq!(
            st,
            UpdateState::UpdateAvailable {
                latest_tag: "v1.2.0".into(),
                html_url: "https://github.com/AntiDajjal/m0-mod-menu/releases/tag/v1.2.0".into(),
                setup_exe_url: Some(
                    "https://github.com/AntiDajjal/m0-mod-menu/releases/download/v1.2.0/M0-Mod-Menu-Setup.exe"
                        .into()
                ),
            }
        );

        let same = parse_github_release_json(sample, "1.2.0");
        assert_eq!(
            same,
            UpdateState::UpToDate {
                latest_tag: "v1.2.0".into()
            }
        );
    }
}
