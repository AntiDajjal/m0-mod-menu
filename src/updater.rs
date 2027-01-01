//! Zero-dependency native Windows (`winhttp.dll`) GitHub Releases auto-updater.
//!
//! Supports both:
//! 1. **In-game (`dxgi.dll`) live auto-update**: queries `AntiDajjal/m0-mod-menu/releases/latest`
//!    asynchronously on a background thread (never blocks `Present()`), downloads the compact
//!    manual release ZIP + `SHA256SUMS.txt`, verifies exact NIST FIPS 180-4 SHA-256 + ZIP CRC-32 +
//!    PE `M0ModMenuProxyMarker`, atomically swaps `Larp\bin\dxgi.dll` -> `dxgi.dll.old` + places
//!    the new `dxgi.dll` & trainer DB (`rvas.json` + `names.json`), and deletes stale `.old` files
//!    on next boot.
//! 2. **Desktop Setup (`M0-Mod-Menu-Larp.exe`) self-update**: streams the latest
//!    `M0-Mod-Menu-Larp.exe` with live byte progress, verifies exact SHA-256 against
//!    `SHA256SUMS.txt` + PE marker, atomically swaps the running EXE in place (or stages into
//!    `%LOCALAPPDATA%\M0ModMenu\updates\` if read-only), and relaunches into the new version.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

use crate::amd_support::sha256_file;

pub const GITHUB_REPO_OWNER: &str = "AntiDajjal";
pub const GITHUB_REPO_NAME: &str = "m0-mod-menu";
pub const RELEASES_PAGE_URL: &str = "https://github.com/AntiDajjal/m0-mod-menu/releases/latest";
pub const CREATOR_NAME: &str = "Moiz Chouhan";
pub const SUPPORT_URL: &str = "https://buymeacoffee.com/m012";
pub const DISCORD_INVITE_URL: &str = "https://discord.gg/Uk9EzeqYr";

const MAX_SETUP_EXE_BYTES: u64 = 64 * 1024 * 1024; // 64 MiB hard cap
const MIN_SETUP_EXE_BYTES: u64 = 512 * 1024; // 512 KiB sanity floor
const MAX_MANUAL_ZIP_BYTES: u64 = 32 * 1024 * 1024; // 32 MiB hard cap
const MIN_DXGI_DLL_BYTES: usize = 256 * 1024; // 256 KiB sanity floor
const M0_PROXY_MARKER: &[u8] = b"M0ModMenuProxyMarker";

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
        universal_exe_url: Option<String>,
        setup_exe_url: Option<String>,
        vodka_exe_url: Option<String>,
        bogdy_exe_url: Option<String>,
        lmb_exe_url: Option<String>,
        standalone_exe_url: Option<String>,
        manual_zip_url: Option<String>,
        sha256sums_url: Option<String>,
    },
    Downloading {
        latest_tag: String,
        done_bytes: u64,
        total_bytes: u64,
        stage: String,
    },
    UpdateApplied {
        latest_tag: String,
        html_url: String,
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
            Self::Downloading {
                latest_tag,
                done_bytes,
                total_bytes,
                stage,
            } => {
                if *total_bytes > 0 {
                    let pct = ((*done_bytes as f64 / *total_bytes as f64) * 100.0)
                        .clamp(0.0, 100.0)
                        .round() as u32;
                    format!("UPDATING {latest_tag} ({pct}%)")
                } else if !stage.is_empty() {
                    format!("{stage}...")
                } else {
                    format!("UPDATING {latest_tag}...")
                }
            }
            Self::UpdateApplied { latest_tag, .. } => format!("INSTALLED {latest_tag} (RESTART)"),
            Self::Offline(_) => "OFFLINE".into(),
        }
    }

    pub fn is_update_available(&self) -> bool {
        matches!(self, Self::UpdateAvailable { .. })
    }

    pub fn is_update_applied(&self) -> bool {
        matches!(self, Self::UpdateApplied { .. })
    }

    pub fn is_busy(&self) -> bool {
        matches!(self, Self::Checking | Self::Downloading { .. })
    }

    /// Resolves the best OTA self-update EXE URL for any legacy or universal M0 launcher.
    /// When a v3.0+ release publishes `M0-Universal-Launcher.exe`, ALL legacy builds
    /// (`M0-Mod-Menu-Larp.exe`, `M0-Vodka-Booster.exe`, `M0-Trainer-Only.exe`,
    /// `M0-LarpMoreBetter-Launcher.exe`, `VIctory-Bogdy-nvidia-Launcher.exe`) upgrade
    /// directly into the Universal EXE. Falls back to the matching legacy asset if absent.
    pub fn preferred_universal_exe_url(&self, legacy_kind: &str) -> Option<&str> {
        let Self::UpdateAvailable {
            universal_exe_url,
            setup_exe_url,
            vodka_exe_url,
            bogdy_exe_url,
            lmb_exe_url,
            standalone_exe_url,
            ..
        } = self
        else {
            return None;
        };
        if let Some(u) = universal_exe_url.as_deref() {
            return Some(u);
        }
        match legacy_kind {
            "vodka" => vodka_exe_url.as_deref().or(setup_exe_url.as_deref()),
            "bogdy" => bogdy_exe_url.as_deref().or(setup_exe_url.as_deref()),
            "lmb" => lmb_exe_url.as_deref().or(setup_exe_url.as_deref()),
            "trainer" | "standalone" => standalone_exe_url.as_deref().or(setup_exe_url.as_deref()),
            _ => setup_exe_url.as_deref(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelfUpdateResult {
    pub latest_tag: String,
    pub relaunched_exe: PathBuf,
    pub replaced_in_place: bool,
    pub sha256_verified: bool,
}

static UPDATE_STATE: OnceLock<Mutex<UpdateState>> = OnceLock::new();
static CHECK_STARTED: AtomicBool = AtomicBool::new(false);
static INSTALL_IN_FLIGHT: AtomicBool = AtomicBool::new(false);
static TOAST_EMITTED: AtomicBool = AtomicBool::new(false);
static APPLIED_TOAST_EMITTED: AtomicBool = AtomicBool::new(false);

fn state_lock() -> &'static Mutex<UpdateState> {
    UPDATE_STATE.get_or_init(|| Mutex::new(UpdateState::Idle))
}

fn set_state(next: UpdateState) {
    if let Ok(mut g) = state_lock().lock() {
        *g = next;
    }
}

pub fn current_state() -> UpdateState {
    state_lock()
        .lock()
        .map(|g| g.clone())
        .unwrap_or(UpdateState::Idle)
}

/// Returns `Some((latest_tag, url))` exactly once when a newer GitHub release is discovered
/// (used to notify the player when automatic background installation is OFF).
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

/// Returns `Some(latest_tag)` exactly once when an in-game M0 auto-update has been
/// SHA-256 verified and atomically swapped into `Larp\bin\dxgi.dll`.
pub fn take_update_applied_notice() -> Option<String> {
    if APPLIED_TOAST_EMITTED.load(Ordering::Acquire) {
        return None;
    }
    if let UpdateState::UpdateApplied { latest_tag, .. } = current_state()
        && !APPLIED_TOAST_EMITTED.swap(true, Ordering::AcqRel)
    {
        return Some(latest_tag);
    }
    None
}

/// Spawns a single non-blocking background GitHub update check (notify-only compatibility wrapper).
pub fn spawn_background_check(enabled: bool) {
    spawn_background_check_and_auto_update(enabled, false);
}

/// Spawns a single non-blocking background GitHub check on game launch.
/// When `auto_install` is true AND running inside `larp.exe`, automatically downloads the compact
/// manual ZIP + `SHA256SUMS.txt`, verifies SHA-256 + CRC-32 + PE marker, and atomically swaps
/// `Larp\bin\dxgi.dll` + trainer DB so the new version loads cleanly on the very next launch.
pub fn spawn_background_check_and_auto_update(auto_check: bool, auto_install: bool) {
    if !auto_check || CHECK_STARTED.swap(true, Ordering::AcqRel) {
        return;
    }
    set_state(UpdateState::Checking);
    let _ = std::thread::Builder::new()
        .name("m0-update-check".into())
        .spawn(move || {
            let result = check_latest_github_release_blocking(env!("CARGO_PKG_VERSION"));
            if auto_install
                && crate::injector::is_larp_process()
                && let UpdateState::UpdateAvailable {
                    ref latest_tag,
                    ref html_url,
                    ref manual_zip_url,
                    ref sha256sums_url,
                    ..
                } = result
                && let Some(ref zip_url) = *manual_zip_url
            {
                if !INSTALL_IN_FLIGHT.swap(true, Ordering::AcqRel) {
                    set_state(UpdateState::Downloading {
                        latest_tag: latest_tag.clone(),
                        done_bytes: 0,
                        total_bytes: 0,
                        stage: "Downloading".into(),
                    });
                    let larp_dir = crate::config::resolve_larp_root();
                    let tag_c = latest_tag.clone();
                    let res = download_and_install_larp_update_blocking(
                        &larp_dir,
                        latest_tag,
                        zip_url,
                        sha256sums_url.as_deref(),
                        |done, total, stage| {
                            set_state(UpdateState::Downloading {
                                latest_tag: tag_c.clone(),
                                done_bytes: done,
                                total_bytes: total,
                                stage: stage.to_owned(),
                            });
                        },
                    );
                    INSTALL_IN_FLIGHT.store(false, Ordering::Release);
                    match res {
                        Ok(lines) => {
                            for l in &lines {
                                crate::config::append_boost_log(&format!("[AutoUpdate] {l}"));
                            }
                            TOAST_EMITTED.store(true, Ordering::Release);
                            set_state(UpdateState::UpdateApplied {
                                latest_tag: latest_tag.clone(),
                                html_url: html_url.clone(),
                            });
                            return;
                        }
                        Err(e) => {
                            crate::config::append_boost_log(&format!(
                                "[AutoUpdate] Background auto-install skipped ({latest_tag}): {e}"
                            ));
                            // Fall back cleanly to UpdateAvailable so user can retry manually.
                        }
                    }
                }
            }
            set_state(result);
        });
}

/// Forces a fresh background update check (used by manual "Check for Updates" button or Setup EXE).
pub fn spawn_check_with_callback(on_done: impl FnOnce(UpdateState) + Send + 'static) {
    if INSTALL_IN_FLIGHT.load(Ordering::Acquire) {
        on_done(current_state());
        return;
    }
    set_state(UpdateState::Checking);
    let _ = std::thread::Builder::new()
        .name("m0-update-check".into())
        .spawn(move || {
            let result = check_latest_github_release_blocking(env!("CARGO_PKG_VERSION"));
            set_state(result.clone());
            on_done(result);
        });
}

/// User-triggered 1-click in-game M0 auto-update (from `[Insert] -> Diagnostics`).
/// Checks GitHub if needed, downloads + SHA-256 verifies the manual release ZIP, and live-swaps
/// `Larp\bin\dxgi.dll` + `rvas.json` + `names.json` cleanly off the render thread.
pub fn spawn_in_game_install_update(
    on_done: impl FnOnce(Result<String, String>) + Send + 'static,
) {
    if INSTALL_IN_FLIGHT.swap(true, Ordering::AcqRel) {
        on_done(Err("An M0 update download is already in progress...".into()));
        return;
    }
    let _ = std::thread::Builder::new()
        .name("m0-self-update".into())
        .spawn(move || {
            let outcome = (|| -> Result<String, String> {
                if !crate::injector::is_larp_process() {
                    return Err(
                        "In-game live update is only active inside larp.exe (use M0-Mod-Menu-Larp.exe instead)."
                            .into(),
                    );
                }

                // Reuse cached UpdateAvailable or run a fresh GitHub check first
                let state = match current_state() {
                    st @ UpdateState::UpdateAvailable { .. } => st,
                    UpdateState::UpdateApplied { latest_tag, .. } => {
                        return Ok(format!(
                            "M0 {latest_tag} is already installed! Click 'Apply & Restart Larp' to load it."
                        ));
                    }
                    _ => {
                        set_state(UpdateState::Checking);
                        let fresh =
                            check_latest_github_release_blocking(env!("CARGO_PKG_VERSION"));
                        set_state(fresh.clone());
                        fresh
                    }
                };

                match state {
                    UpdateState::UpToDate { latest_tag } => {
                        Ok(format!("M0 Mod Menu is already up to date ({latest_tag})!"))
                    }
                    UpdateState::Offline(err) => Err(format!("GitHub unreachable: {err}")),
                    UpdateState::UpdateAvailable {
                        latest_tag,
                        html_url,
                        universal_exe_url,
                        manual_zip_url,
                        sha256sums_url,
                        setup_exe_url,
                        vodka_exe_url,
                        bogdy_exe_url,
                        lmb_exe_url,
                        standalone_exe_url,
                    } => {
                        let Some(zip_url) = manual_zip_url.clone() else {
                            return Err(format!(
                                "Release {latest_tag} has no manual ZIP asset — open GitHub Releases to download."
                            ));
                        };
                        let larp_dir = crate::config::resolve_larp_root();
                        let tag_c = latest_tag.clone();
                        set_state(UpdateState::Downloading {
                            latest_tag: latest_tag.clone(),
                            done_bytes: 0,
                            total_bytes: 0,
                            stage: "Connecting".into(),
                        });
                        match download_and_install_larp_update_blocking(
                            &larp_dir,
                            &latest_tag,
                            &zip_url,
                            sha256sums_url.as_deref(),
                            |done, total, stage| {
                                set_state(UpdateState::Downloading {
                                    latest_tag: tag_c.clone(),
                                    done_bytes: done,
                                    total_bytes: total,
                                    stage: stage.to_owned(),
                                });
                            },
                        ) {
                            Ok(lines) => {
                                for l in &lines {
                                    crate::config::append_boost_log(&format!("[AutoUpdate] {l}"));
                                }
                                TOAST_EMITTED.store(true, Ordering::Release);
                                APPLIED_TOAST_EMITTED.store(true, Ordering::Release);
                                set_state(UpdateState::UpdateApplied {
                                    latest_tag: latest_tag.clone(),
                                    html_url,
                                });
                                Ok(format!(
                                    "M0 {latest_tag} installed (SHA-256 verified)! Click 'Apply & Restart Larp' or relaunch game."
                                ))
                            }
                            Err(e) => {
                                crate::config::append_boost_log(&format!(
                                    "[AutoUpdate] Manual install failed ({latest_tag}): {e}"
                                ));
                                set_state(UpdateState::UpdateAvailable {
                                    latest_tag,
                                    html_url,
                                    universal_exe_url,
                                    setup_exe_url,
                                    vodka_exe_url,
                                    bogdy_exe_url,
                                    lmb_exe_url,
                                    standalone_exe_url,
                                    manual_zip_url,
                                    sha256sums_url,
                                });
                                Err(format!("Auto-update failed: {e}"))
                            }
                        }
                    }
                    _ => Err("Update state changed — please try again.".into()),
                }
            })();

            INSTALL_IN_FLIGHT.store(false, Ordering::Release);
            on_done(outcome);
        });
}

/// Removes stale `<prefix>.old*` backup binaries created by a previous atomic live swap.
pub fn cleanup_stale_old_files(dir: &Path, filename_prefix: &str) -> usize {
    let want = format!("{}.old", filename_prefix.to_ascii_lowercase());
    let mut removed = 0usize;
    let Ok(rd) = std::fs::read_dir(dir) else {
        return 0;
    };
    for entry in rd.flatten() {
        let name_low = entry.file_name().to_string_lossy().to_ascii_lowercase();
        if name_low == want || name_low.starts_with(&format!("{want}.")) {
            if std::fs::remove_file(entry.path()).is_ok() {
                removed += 1;
            }
        }
    }
    removed
}

/// Called once on Larp boot to delete any `Larp\bin\dxgi.dll.old*` left behind by a prior
/// in-game auto-update, plus any leftover temporary staging folder.
pub fn cleanup_stale_larp_update_files() {
    if !crate::injector::is_larp_process() {
        return;
    }
    let bin_dir = crate::config::resolve_bin_dir();
    let mut removed = cleanup_stale_old_files(&bin_dir, "dxgi.dll");
    let mods_dir = crate::config::resolve_larp_root().join("mods");
    if mods_dir.is_dir() {
        removed += cleanup_stale_old_files(&mods_dir, "M0ModMenu.dll");
    }
    if removed > 0 {
        crate::config::append_boost_log(&format!(
            "[AutoUpdate] Cleaned {removed} previous .old backup(s) after successful update to v{}",
            env!("CARGO_PKG_VERSION")
        ));
    }
    let upd_tmp = crate::config::resolve_stuff_dir().join("updates");
    if upd_tmp.is_dir() {
        let _ = std::fs::remove_dir_all(&upd_tmp);
    }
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

/// Strictly validates that a download URL points over HTTPS to an allowed `owner/repo`
/// GitHub Releases asset or GitHub CDN host. Rejects HTTP, arbitrary hosts, and control chars.
pub fn parse_trusted_github_repo_https_url<'a>(
    url: &'a str,
    owner: &str,
    repo: &str,
) -> Result<(&'a str, &'a str), String> {
    if url.bytes().any(|b| b < 0x20 || b == 0x7F || b == b' ') {
        return Err("URL contains invalid whitespace or control characters.".into());
    }
    let rest = url
        .strip_prefix("https://")
        .ok_or_else(|| "Refusing non-HTTPS update URL.".to_owned())?;
    let slash = rest
        .find('/')
        .ok_or_else(|| "Malformed HTTPS URL (missing path).".to_owned())?;
    let host = &rest[..slash];
    let path = &rest[slash..];
    if host.is_empty() || path.len() < 2 {
        return Err("Malformed HTTPS URL.".into());
    }

    let host_low = host.to_ascii_lowercase();
    let path_low = path.to_ascii_lowercase();
    let repo_prefix = format!(
        "/{}/{}/",
        owner.to_ascii_lowercase(),
        repo.to_ascii_lowercase()
    );
    let api_prefix = format!(
        "/repos/{}/{}/",
        owner.to_ascii_lowercase(),
        repo.to_ascii_lowercase()
    );

    let trusted = match host_low.as_str() {
        "github.com" => path_low.starts_with(&format!("{repo_prefix}releases/download/")),
        "api.github.com" => path_low.starts_with(&api_prefix),
        "objects.githubusercontent.com" | "release-assets.githubusercontent.com" => true,
        _ => false,
    };

    if !trusted {
        return Err(format!("Refusing untrusted update URL host/path: {host}"));
    }
    Ok((host, path))
}

/// Strictly validates that a download URL points over HTTPS to our official GitHub repository
/// release assets (or GitHub CDN hosts). Rejects HTTP, arbitrary hosts, and control characters.
pub fn parse_trusted_github_https_url(url: &str) -> Result<(&str, &str), String> {
    parse_trusted_github_repo_https_url(url, GITHUB_REPO_OWNER, GITHUB_REPO_NAME)
}

/// Parses a standard `SHA256SUMS.txt` file and returns the lowercase 64-hex SHA-256 digest
/// for `asset_filename` (matching basename case-insensitively).
pub fn parse_sha256_for_asset(sums_txt: &str, asset_filename: &str) -> Option<String> {
    let want = asset_filename
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(asset_filename)
        .trim();
    if want.is_empty() {
        return None;
    }
    for raw_line in sums_txt.lines() {
        let line = raw_line.trim_start_matches('\u{FEFF}').trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.splitn(2, |c: char| c.is_ascii_whitespace());
        let hash = parts.next()?.trim();
        let file = parts
            .next()?
            .trim()
            .trim_start_matches('*')
            .trim();
        let base = file.rsplit(['/', '\\']).next().unwrap_or(file);
        if hash.len() == 64
            && hash.bytes().all(|b| b.is_ascii_hexdigit())
            && base.eq_ignore_ascii_case(want)
        {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

fn url_filename(url: &str) -> &str {
    let no_query = url.split('?').next().unwrap_or(url);
    no_query.rsplit('/').next().unwrap_or(no_query)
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

struct ReleaseAssetUrls {
    universal_exe: Option<String>,
    setup_exe: Option<String>,
    vodka_exe: Option<String>,
    bogdy_exe: Option<String>,
    lmb_exe: Option<String>,
    standalone_exe: Option<String>,
    manual_zip: Option<String>,
    sha256sums: Option<String>,
}

fn extract_release_asset_urls(json: &str) -> ReleaseAssetUrls {
    let mut out = ReleaseAssetUrls {
        universal_exe: None,
        setup_exe: None,
        vodka_exe: None,
        bogdy_exe: None,
        lmb_exe: None,
        standalone_exe: None,
        manual_zip: None,
        sha256sums: None,
    };

    let mut pos = 0usize;
    while let Some(rel) = json[pos..].find("\"browser_download_url\"") {
        let start = pos + rel;
        if let Some(url) = extract_json_string(&json[start..], "browser_download_url") {
            let low = url.to_ascii_lowercase();
            let base = url_filename(&low);
            if base == "m0-universal-launcher.exe"
                || (out.universal_exe.is_none() && base == "m0-universal.exe")
            {
                out.universal_exe = Some(url);
            } else if base == "m0-mod-menu-larp.exe"
                || (out.setup_exe.is_none() && base == "m0-mod-menu-setup.exe")
            {
                out.setup_exe = Some(url);
            } else if out.vodka_exe.is_none() && base == "m0-vodka-booster.exe" {
                out.vodka_exe = Some(url);
            } else if out.bogdy_exe.is_none()
                && (base == "victory-bogdy-nvidia-launcher.exe"
                    || base == "m0-victorybogdy-nvidia.exe")
            {
                out.bogdy_exe = Some(url);
            } else if out.lmb_exe.is_none() && base == "m0-larpmorebetter-launcher.exe" {
                out.lmb_exe = Some(url);
            } else if out.standalone_exe.is_none()
                && (base == "m0-trainer-only.exe" || base == "m0-mod-menu-standalone.exe")
            {
                out.standalone_exe = Some(url);
            } else if out.manual_zip.is_none()
                && base.starts_with("m0-mod-menu-")
                && base.ends_with(".zip")
            {
                out.manual_zip = Some(url);
            } else if out.sha256sums.is_none() && base == "sha256sums.txt" {
                out.sha256sums = Some(url);
            }
        }
        pos = start + 22;
    }
    out
}

pub fn parse_github_release_json(json: &str, current_version: &str) -> UpdateState {
    let Some(tag) = extract_json_string(json, "tag_name") else {
        return UpdateState::Offline("Unexpected GitHub API response".into());
    };
    let html_url = extract_json_string(json, "html_url")
        .unwrap_or_else(|| RELEASES_PAGE_URL.to_owned());
    let assets = extract_release_asset_urls(json);

    if is_newer_version(current_version, &tag) {
        UpdateState::UpdateAvailable {
            latest_tag: tag,
            html_url,
            universal_exe_url: assets.universal_exe,
            setup_exe_url: assets.setup_exe,
            vodka_exe_url: assets.vodka_exe,
            bogdy_exe_url: assets.bogdy_exe,
            lmb_exe_url: assets.lmb_exe,
            standalone_exe_url: assets.standalone_exe,
            manual_zip_url: assets.manual_zip,
            sha256sums_url: assets.sha256sums,
        }
    } else {
        UpdateState::UpToDate { latest_tag: tag }
    }
}

/// Synchronously queries GitHub Releases API over HTTPS using native `winhttp.dll`.
pub fn check_latest_github_release_blocking(current_version: &str) -> UpdateState {
    let url = format!(
        "https://api.github.com/repos/{GITHUB_REPO_OWNER}/{GITHUB_REPO_NAME}/releases/latest"
    );
    match fetch_https_text(&url, true, 256 * 1024) {
        Ok(body) => parse_github_release_json(&body, current_version),
        Err(e) => UpdateState::Offline(e),
    }
}

fn contains_bytes(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() || haystack.len() < needle.len() {
        return false;
    }
    haystack.windows(needle.len()).any(|w| w == needle)
}

fn is_m0_binary_file(path: &Path) -> bool {
    let Ok(bytes) = std::fs::read(path) else {
        return false;
    };
    bytes.starts_with(b"MZ")
        && (contains_bytes(&bytes, M0_PROXY_MARKER)
            || contains_bytes(&bytes, b"LarpBoostProxyMarker"))
}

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

/// Safely extracts ONLY the allowlisted M0 release payload (`dxgi.dll`, `rvas.json`, `names.json`)
/// from a manual release ZIP archive with full CRC-32 & zip-slip protection.
pub fn extract_m0_manual_zip(zip_path: &Path, staged_dir: &Path) -> Result<Vec<String>, String> {
    use std::io::{Read, Seek, SeekFrom};

    const ALLOWLIST: &[&str] = &["dxgi.dll", "rvas.json", "names.json"];

    let mut f = std::fs::File::open(zip_path)
        .map_err(|e| format!("Failed to open update archive: {e}"))?;
    let file_len = f
        .metadata()
        .map_err(|e| format!("Failed to stat update archive: {e}"))?
        .len();
    if file_len < 22 {
        return Err("Downloaded update archive is truncated or empty.".into());
    }

    let tail_len = file_len.min(65_557) as usize;
    f.seek(SeekFrom::Start(file_len - tail_len as u64))
        .map_err(|e| format!("ZIP seek failed: {e}"))?;
    let mut tail = vec![0u8; tail_len];
    f.read_exact(&mut tail)
        .map_err(|e| format!("ZIP EOCD read failed: {e}"))?;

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
        .map_err(|e| format!("ZIP CD seek failed: {e}"))?;
    let mut cd = vec![0u8; cd_size];
    f.read_exact(&mut cd)
        .map_err(|e| format!("ZIP CD read failed: {e}"))?;

    std::fs::create_dir_all(staged_dir)
        .map_err(|e| format!("Failed creating staging dir: {e}"))?;

    let mut extracted = Vec::new();
    let mut has_dxgi = false;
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

        // Basename only + strict allowlist (immune to zip-slip traversal)
        let base = raw_name.rsplit(['/', '\\']).next().unwrap_or("");
        let Some(&canon_name) = ALLOWLIST
            .iter()
            .find(|&&allow| allow.eq_ignore_ascii_case(base))
        else {
            continue;
        };
        if uncomp_size > 64 * 1024 * 1024 || comp_size > 64 * 1024 * 1024 {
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
                "CRC-32 mismatch for {canon_name} (expected 0x{expected_crc:08X}, got 0x{actual_crc:08X})"
            ));
        }

        if canon_name == "dxgi.dll" {
            if !raw_out.starts_with(b"MZ") || !contains_bytes(&raw_out, M0_PROXY_MARKER) {
                return Err("Extracted dxgi.dll failed M0 PE/marker verification.".into());
            }
            has_dxgi = true;
        }

        let dst_file = staged_dir.join(canon_name);
        std::fs::write(&dst_file, &raw_out)
            .map_err(|e| format!("Failed writing staged {canon_name}: {e}"))?;
        extracted.push(canon_name.to_owned());
    }

    if !has_dxgi {
        return Err("Release archive did not contain a valid M0 dxgi.dll.".into());
    }
    Ok(extracted)
}

/// Atomically swaps a verified staged M0 update (`dxgi.dll` + optional `rvas.json` & `names.json`)
/// into `larp_dir`. Safe even while `Larp\bin\dxgi.dll` is loaded by a running `larp.exe`:
/// renames the active `dxgi.dll` -> `dxgi.dll.old` (rolled back if placement fails), places the
/// new `dxgi.dll` at the exact live path, and updates the trainer database atomically.
pub fn apply_staged_larp_update(
    larp_dir: &Path,
    staged_dir: &Path,
    require_min_dll_size: bool,
) -> Result<Vec<String>, String> {
    let staged_dll = staged_dir.join("dxgi.dll");
    let dll_bytes = std::fs::read(&staged_dll)
        .map_err(|e| format!("Failed reading staged dxgi.dll: {e}"))?;
    if require_min_dll_size && dll_bytes.len() < MIN_DXGI_DLL_BYTES {
        return Err(format!(
            "Staged dxgi.dll is suspiciously small ({} bytes).",
            dll_bytes.len()
        ));
    }
    if !dll_bytes.starts_with(b"MZ") || !contains_bytes(&dll_bytes, M0_PROXY_MARKER) {
        return Err("Staged dxgi.dll failed M0 signature marker check.".into());
    }

    // Support Larp (`<Root>\bin\dxgi.dll`), VODKA root (`<Root>\dxgi.dll`), and
    // OptiScaler/AMDNR coexistence (`<Root>\mods\M0ModMenu.dll`).
    let is_vodka_root =
        larp_dir.join("vodka-continued.exe").is_file() || larp_dir.join("vodka.exe").is_file();
    let exe_dir = if is_vodka_root {
        larp_dir.to_path_buf()
    } else {
        let bin = larp_dir.join("bin");
        if !bin.is_dir() {
            return Err(format!("Missing Larp bin directory: {}", bin.display()));
        }
        bin
    };
    let mods_dll = larp_dir.join("mods").join("M0ModMenu.dll");
    let proxy_dll = exe_dir.join("dxgi.dll");
    let (target_dir, target_name, dst_dll, target_label) =
        if proxy_dll.is_file() && !is_m0_binary_file(&proxy_dll) && mods_dll.is_file() && is_m0_binary_file(&mods_dll) {
            (
                larp_dir.join("mods"),
                "M0ModMenu.dll",
                mods_dll,
                "mods\\M0ModMenu.dll",
            )
        } else {
            if proxy_dll.is_file() && !is_m0_binary_file(&proxy_dll) {
                return Err(
                    "Refusing to overwrite non-M0 dxgi.dll — use M0 Setup / VODKA Booster to preserve it as dxgi_chain.dll."
                        .into(),
                );
            }
            let lbl = if is_vodka_root {
                "Vodka\\dxgi.dll"
            } else {
                "Larp\\bin\\dxgi.dll"
            };
            (exe_dir, "dxgi.dll", proxy_dll, lbl)
        };

    let _ = cleanup_stale_old_files(&target_dir, target_name);

    // Stage onto the same volume as target DLL so rename is instantaneous & atomic
    let tmp_new = target_dir.join(format!(".{target_name}.m0new"));
    std::fs::write(&tmp_new, &dll_bytes)
        .map_err(|e| format!("Failed staging new {target_name}: {e}"))?;
    remove_zone_identifier(&tmp_new);

    let mut moved_old: Option<PathBuf> = None;
    if dst_dll.is_file() {
        let primary_old = target_dir.join(format!("{target_name}.old"));
        let backup_path = if !primary_old.exists() || std::fs::remove_file(&primary_old).is_ok() {
            primary_old
        } else {
            target_dir.join(format!("{target_name}.old.{}", std::process::id()))
        };
        if let Err(e) = std::fs::rename(&dst_dll, &backup_path) {
            let _ = std::fs::remove_file(&tmp_new);
            return Err(format!(
                "Could not rotate active {target_name} for live swap: {e}"
            ));
        }
        moved_old = Some(backup_path);
    }

    if let Err(e) = std::fs::rename(&tmp_new, &dst_dll) {
        // Atomic rollback so the active DLL is NEVER left missing!
        if let Some(ref old_p) = moved_old {
            let _ = std::fs::rename(old_p, &dst_dll);
        }
        let _ = std::fs::remove_file(&tmp_new);
        return Err(format!("Failed activating updated {target_name}: {e}"));
    }

    // Best-effort immediate cleanup of .old (succeeds when closed; cleaned next boot if running)
    if let Some(ref old_p) = moved_old {
        let _ = std::fs::remove_file(old_p);
    }

    let mut log = vec![format!(
        "Swapped {target_label} ({:.2} MB)",
        dll_bytes.len() as f64 / (1024.0 * 1024.0)
    )];

    // Atomically refresh trainer database (rvas.json + names.json) without touching user settings
    let trainer_dir = larp_dir.join("M0ModMenu").join("trainer");
    if std::fs::create_dir_all(&trainer_dir).is_ok() {
        for name in ["rvas.json", "names.json"] {
            let src = staged_dir.join(name);
            if src.is_file() {
                let dst = trainer_dir.join(name);
                let tmp = trainer_dir.join(format!(".{name}.m0new"));
                if let Ok(raw) = std::fs::read(&src)
                    && std::fs::write(&tmp, &raw).is_ok()
                {
                    let ok = std::fs::rename(&tmp, &dst)
                        .or_else(|_| std::fs::copy(&tmp, &dst).map(|_| ()))
                        .is_ok();
                    let _ = std::fs::remove_file(&tmp);
                    if ok {
                        log.push(format!("Updated M0ModMenu\\trainer\\{name}"));
                    }
                }
            }
        }
    }

    Ok(log)
}

fn verify_expected_sha256(
    file_path: &Path,
    asset_url: &str,
    sha256sums_url: Option<&str>,
) -> Result<bool, String> {
    let Some(sums_url) = sha256sums_url else {
        return Ok(false);
    };
    let sums_txt = fetch_https_text(sums_url, false, 64 * 1024)
        .map_err(|e| format!("Failed downloading SHA256SUMS.txt: {e}"))?;
    let asset_name = url_filename(asset_url);
    let Some(expected) = parse_sha256_for_asset(&sums_txt, asset_name) else {
        return Err(format!(
            "SHA256SUMS.txt did not contain a checksum entry for {asset_name}."
        ));
    };
    let actual = sha256_file(file_path)
        .map_err(|e| format!("Failed computing SHA-256 of {asset_name}: {e}"))?;
    if !actual.eq_ignore_ascii_case(&expected) {
        return Err(format!(
            "SHA-256 mismatch for {asset_name} (expected {expected}, got {actual}) — aborting update."
        ));
    }
    Ok(true)
}

/// Downloads, SHA-256 verifies, extracts, and atomically live-swaps a new M0 release into `larp_dir`.
pub fn download_and_install_larp_update_blocking<F>(
    larp_dir: &Path,
    latest_tag: &str,
    manual_zip_url: &str,
    sha256sums_url: Option<&str>,
    mut on_progress: F,
) -> Result<Vec<String>, String>
where
    F: FnMut(u64, u64, &str),
{
    let upd_root = larp_dir.join("M0ModMenu").join("updates");
    std::fs::create_dir_all(&upd_root)
        .map_err(|e| format!("Failed creating updates folder: {e}"))?;
    let zip_part = upd_root.join(".m0_update.zip.part");
    let staged_dir = upd_root.join("staged");
    let _ = std::fs::remove_dir_all(&staged_dir);
    let _ = std::fs::remove_file(&zip_part);

    let result = (|| -> Result<Vec<String>, String> {
        on_progress(0, 0, "Connecting");
        let downloaded = download_https_file(
            manual_zip_url,
            &zip_part,
            MAX_MANUAL_ZIP_BYTES,
            |done, total| on_progress(done, total, "Downloading"),
        )?;

        on_progress(downloaded, downloaded, "Verifying");
        let sha_ok = verify_expected_sha256(&zip_part, manual_zip_url, sha256sums_url)?;

        on_progress(downloaded, downloaded, "Extracting");
        let _extracted = extract_m0_manual_zip(&zip_part, &staged_dir)?;

        on_progress(downloaded, downloaded, "Installing");
        let mut log = apply_staged_larp_update(larp_dir, &staged_dir, true)?;
        log.insert(
            0,
            format!(
                "Downloaded M0 {latest_tag} ({:.2} MB{})",
                downloaded as f64 / (1024.0 * 1024.0),
                if sha_ok { ", SHA-256 verified" } else { "" }
            ),
        );
        Ok(log)
    })();

    let _ = std::fs::remove_file(&zip_part);
    let _ = std::fs::remove_dir_all(&staged_dir);
    result
}

/// Downloads the latest `M0-Mod-Menu-Larp.exe`, verifies exact SHA-256 against `SHA256SUMS.txt`
/// plus PE + `M0ModMenuProxyMarker` integrity, atomically swaps the running Setup EXE in place
/// (or stages in `%LOCALAPPDATA%\M0ModMenu\updates\` if the current folder is read-only), and
/// launches the updated EXE with `--post-update <prev_ver>` (and optional `--larp-dir <path>`).
#[cfg(windows)]
pub fn self_update_setup_exe_blocking<F>(
    latest_tag: &str,
    setup_exe_url: &str,
    sha256sums_url: Option<&str>,
    larp_dir: Option<&Path>,
    mut on_progress: F,
) -> Result<SelfUpdateResult, String>
where
    F: FnMut(u64, u64, &str),
{
    let cur_exe = std::env::current_exe()
        .map_err(|e| format!("Could not resolve current Setup EXE path: {e}"))?;
    let cur_dir = cur_exe
        .parent()
        .ok_or_else(|| "Current Setup EXE has no parent folder.".to_owned())?;
    let exe_name = cur_exe
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("M0-Mod-Menu-Larp.exe")
        .to_owned();

    // Prefer staging in the same folder as the running EXE for an atomic in-place swap;
    // gracefully fall back to %LOCALAPPDATA%\M0ModMenu\updates\ if the folder is read-only.
    let probe_path = cur_dir.join(format!(".{exe_name}.m0new"));
    let (stage_path, in_place_dir) = match std::fs::File::create(&probe_path) {
        Ok(_) => {
            let _ = std::fs::remove_file(&probe_path);
            (probe_path, true)
        }
        Err(_) => {
            let fallback_root = std::env::var_os("LOCALAPPDATA")
                .map(PathBuf::from)
                .unwrap_or_else(std::env::temp_dir)
                .join("M0ModMenu")
                .join("updates");
            std::fs::create_dir_all(&fallback_root)
                .map_err(|e| format!("Failed creating update cache folder: {e}"))?;
            let safe_tag: String = latest_tag
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '-' || *c == '_')
                .collect();
            (
                fallback_root.join(format!("M0-Mod-Menu-Larp-{safe_tag}.exe.part")),
                false,
            )
        }
    };

    on_progress(0, 0, "Connecting");
    let dl_res = download_https_file(
        setup_exe_url,
        &stage_path,
        MAX_SETUP_EXE_BYTES,
        |done, total| on_progress(done, total, "Downloading"),
    );
    let downloaded = match dl_res {
        Ok(n) => n,
        Err(e) => {
            let _ = std::fs::remove_file(&stage_path);
            return Err(e);
        }
    };

    on_progress(downloaded, downloaded, "Verifying");
    if downloaded < MIN_SETUP_EXE_BYTES {
        let _ = std::fs::remove_file(&stage_path);
        return Err(format!(
            "Downloaded Setup EXE is too small ({downloaded} bytes) — aborting."
        ));
    }
    let sha_verified = match verify_expected_sha256(&stage_path, setup_exe_url, sha256sums_url) {
        Ok(v) => v,
        Err(e) => {
            let _ = std::fs::remove_file(&stage_path);
            return Err(e);
        }
    };
    if !is_m0_binary_file(&stage_path) {
        let _ = std::fs::remove_file(&stage_path);
        return Err("Downloaded Setup EXE failed M0 PE/marker verification.".into());
    }
    remove_zone_identifier(&stage_path);

    on_progress(downloaded, downloaded, "Applying");
    let (target_exe, replaced_in_place) = if in_place_dir {
        let _ = cleanup_stale_old_files(cur_dir, &exe_name);
        let primary_old = cur_dir.join(format!("{exe_name}.old"));
        let backup_old = if !primary_old.exists() || std::fs::remove_file(&primary_old).is_ok() {
            primary_old
        } else {
            cur_dir.join(format!("{exe_name}.old.{}", std::process::id()))
        };

        if let Err(e) = std::fs::rename(&cur_exe, &backup_old) {
            let _ = std::fs::remove_file(&stage_path);
            return Err(format!("Could not rotate running Setup EXE: {e}"));
        }
        if let Err(e) = std::fs::rename(&stage_path, &cur_exe) {
            // Rollback immediately so the user's EXE never disappears!
            let _ = std::fs::rename(&backup_old, &cur_exe);
            let _ = std::fs::remove_file(&stage_path);
            return Err(format!("Could not activate updated Setup EXE: {e}"));
        }
        (cur_exe.clone(), true)
    } else {
        let final_exe = stage_path.with_extension("exe");
        let _ = std::fs::remove_file(&final_exe);
        if let Err(e) = std::fs::rename(&stage_path, &final_exe) {
            let _ = std::fs::remove_file(&stage_path);
            return Err(format!("Could not finalize updated Setup EXE: {e}"));
        }
        (final_exe, false)
    };

        let mut cmd = std::process::Command::new(&target_exe);
        cmd.arg("--post-update").arg(env!("CARGO_PKG_VERSION"));
        let remote_base = url_filename(setup_exe_url);
        if remote_base.eq_ignore_ascii_case("M0-Universal-Launcher.exe")
            && !exe_name.eq_ignore_ascii_case("M0-Universal-Launcher.exe")
        {
            cmd.arg("--migrated-from").arg(&exe_name);
        }
    if let Some(dir) = larp_dir
        && !dir.as_os_str().is_empty()
    {
        cmd.arg("--larp-dir").arg(dir);
    }
    if let Some(parent) = target_exe.parent() {
        cmd.current_dir(parent);
    }
    cmd.spawn()
        .map_err(|e| format!("Updated EXE placed at {}, but relaunch failed: {e}", target_exe.display()))?;

    Ok(SelfUpdateResult {
        latest_tag: latest_tag.to_owned(),
        relaunched_exe: target_exe,
        replaced_in_place,
        sha256_verified: sha_verified,
    })
}

#[cfg(not(windows))]
pub fn self_update_setup_exe_blocking<F>(
    _latest_tag: &str,
    _setup_exe_url: &str,
    _sha256sums_url: Option<&str>,
    _larp_dir: Option<&Path>,
    _on_progress: F,
) -> Result<SelfUpdateResult, String>
where
    F: FnMut(u64, u64, &str),
{
    Err("Self-update is supported on Windows only.".into())
}

#[cfg(windows)]
fn remove_zone_identifier(path: &Path) {
    let ads = format!("{}:Zone.Identifier", path.display());
    let _ = std::fs::remove_file(ads);
}

#[cfg(not(windows))]
fn remove_zone_identifier(_path: &Path) {}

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
mod winhttp_io {
    use std::ffi::c_void;
    use std::io::{BufWriter, Write};
    use std::path::Path;

    use super::parse_trusted_github_repo_https_url;

    type HInternet = *mut c_void;
    const WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY: u32 = 4;
    const WINHTTP_FLAG_SECURE: u32 = 0x0080_0000;
    const INTERNET_DEFAULT_HTTPS_PORT: u16 = 443;
    const WINHTTP_ADDREQ_FLAG_ADD: u32 = 0x2000_0000;
    const WINHTTP_QUERY_STATUS_CODE: u32 = 19;
    const WINHTTP_QUERY_CONTENT_LENGTH: u32 = 5;
    const WINHTTP_QUERY_FLAG_NUMBER: u32 = 0x2000_0000;
    const WINHTTP_OPTION_REDIRECT_POLICY: u32 = 88;
    const WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP: u32 = 1;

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
        fn WinHttpSetOption(
            h_internet: HInternet,
            dw_option: u32,
            lp_buffer: *const c_void,
            dw_buffer_length: u32,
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

    fn w(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn open_https_request(
        url: &str,
        owner: &str,
        repo: &str,
        accept_github_json: bool,
        receive_timeout_ms: i32,
    ) -> Result<(HandleGuard, HandleGuard, HandleGuard, u64), String> {
        let (host_str, path_str) = parse_trusted_github_repo_https_url(url, owner, repo)?;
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
            let _ = WinHttpSetTimeouts(session.0, 5_000, 10_000, 10_000, receive_timeout_ms);
        }

        let host_w = w(host_str);
        let conn = HandleGuard(unsafe {
            WinHttpConnect(session.0, host_w.as_ptr(), INTERNET_DEFAULT_HTTPS_PORT, 0)
        });
        if conn.0.is_null() {
            return Err(format!("Could not connect to {host_str}"));
        }

        let verb = w("GET");
        let path_w = w(path_str);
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
            return Err("WinHttpOpenRequest failed".into());
        }
        // Explicitly disallow HTTPS -> HTTP downgrade redirects even if process defaults change.
        let redir_policy: u32 = WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP;
        unsafe {
            let _ = WinHttpSetOption(
                req.0,
                WINHTTP_OPTION_REDIRECT_POLICY,
                (&redir_policy as *const u32).cast(),
                std::mem::size_of::<u32>() as u32,
            );
        }

        if accept_github_json {
            let hdrs =
                w("Accept: application/vnd.github+json\r\nX-GitHub-Api-Version: 2022-11-28\r\n");
            unsafe {
                let _ = WinHttpAddRequestHeaders(
                    req.0,
                    hdrs.as_ptr(),
                    (hdrs.len() - 1) as u32,
                    WINHTTP_ADDREQ_FLAG_ADD,
                );
            }
        }

        unsafe {
            if WinHttpSendRequest(req.0, std::ptr::null(), 0, std::ptr::null_mut(), 0, 0, 0) == 0 {
                return Err("Offline or GitHub unreachable".into());
            }
            if WinHttpReceiveResponse(req.0, std::ptr::null_mut()) == 0 {
                return Err("No response from GitHub".into());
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
            return Err(format!("GitHub returned HTTP {status_code}"));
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

        Ok((session, conn, req, total_bytes))
    }

    pub fn fetch_https_text(
        url: &str,
        owner: &str,
        repo: &str,
        accept_github_json: bool,
        max_bytes: usize,
    ) -> Result<String, String> {
        let (_s, _c, req, _total) =
            open_https_request(url, owner, repo, accept_github_json, 10_000)?;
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
            if body.len() > max_bytes {
                return Err("GitHub response exceeded safety size cap.".into());
            }
        }
        String::from_utf8(body).map_err(|_| "Invalid UTF-8 response from GitHub".into())
    }

    pub fn download_https_file<F>(
        url: &str,
        owner: &str,
        repo: &str,
        dst_path: &Path,
        max_bytes: u64,
        mut on_progress: F,
    ) -> Result<u64, String>
    where
        F: FnMut(u64, u64),
    {
        let (_s, _c, req, total_bytes) = open_https_request(url, owner, repo, false, 60_000)?;
        if total_bytes > max_bytes {
            return Err(format!(
                "Update file ({total_bytes} bytes) exceeds safety limit ({max_bytes} bytes)."
            ));
        }

        let file = std::fs::File::create(dst_path)
            .map_err(|e| format!("Failed creating temp update file: {e}"))?;
        let mut writer = BufWriter::with_capacity(256 * 1024, file);
        let mut buf = vec![0u8; 65_536];
        let mut downloaded = 0u64;
        let mut last_reported = 0u64;
        on_progress(0, total_bytes);

        loop {
            let mut avail = 0u32;
            if unsafe { WinHttpQueryDataAvailable(req.0, &mut avail) } == 0 {
                return Err("Connection interrupted during update download.".into());
            }
            if avail == 0 {
                break;
            }
            let want = (avail as usize).min(buf.len()) as u32;
            let mut read = 0u32;
            if unsafe { WinHttpReadData(req.0, buf.as_mut_ptr().cast(), want, &mut read) } == 0 {
                return Err("Failed reading update stream from GitHub.".into());
            }
            if read == 0 {
                break;
            }
            downloaded += u64::from(read);
            if downloaded > max_bytes {
                return Err("Update download exceeded safety size cap.".into());
            }
            writer
                .write_all(&buf[..read as usize])
                .map_err(|e| format!("Disk write error during update: {e}"))?;
            if downloaded.saturating_sub(last_reported) >= 131_072
                || (total_bytes > 0 && downloaded >= total_bytes)
            {
                last_reported = downloaded;
                on_progress(downloaded, total_bytes);
            }
        }
        writer
            .flush()
            .map_err(|e| format!("Failed flushing update file: {e}"))?;
        if total_bytes > 0 && downloaded < total_bytes {
            return Err(format!(
                "Incomplete update download ({downloaded} / {total_bytes} bytes) — please retry."
            ));
        }
        if downloaded == 0 {
            return Err("Empty update download from GitHub.".into());
        }
        Ok(downloaded)
    }
}

/// Downloads UTF-8 text (e.g. GitHub Releases API JSON or `SHA256SUMS.txt`) from a trusted `owner/repo` HTTPS URL.
#[cfg(windows)]
pub fn fetch_github_repo_https_text(
    url: &str,
    owner: &str,
    repo: &str,
    accept_github_json: bool,
    max_bytes: usize,
) -> Result<String, String> {
    winhttp_io::fetch_https_text(url, owner, repo, accept_github_json, max_bytes)
}

#[cfg(not(windows))]
pub fn fetch_github_repo_https_text(
    _url: &str,
    _owner: &str,
    _repo: &str,
    _accept_github_json: bool,
    _max_bytes: usize,
) -> Result<String, String> {
    Err("Unsupported platform".into())
}

/// Downloads a binary asset from a trusted `owner/repo` GitHub release HTTPS URL via native `winhttp.dll`.
#[cfg(windows)]
pub fn download_github_repo_https_file<F>(
    url: &str,
    owner: &str,
    repo: &str,
    dst_path: &Path,
    max_bytes: u64,
    on_progress: F,
) -> Result<u64, String>
where
    F: FnMut(u64, u64),
{
    winhttp_io::download_https_file(url, owner, repo, dst_path, max_bytes, on_progress)
}

#[cfg(not(windows))]
pub fn download_github_repo_https_file<F>(
    _url: &str,
    _owner: &str,
    _repo: &str,
    _dst_path: &Path,
    _max_bytes: u64,
    _on_progress: F,
) -> Result<u64, String>
where
    F: FnMut(u64, u64),
{
    Err("Unsupported platform".into())
}

#[cfg(windows)]
fn fetch_https_text(
    url: &str,
    accept_github_json: bool,
    max_bytes: usize,
) -> Result<String, String> {
    winhttp_io::fetch_https_text(
        url,
        GITHUB_REPO_OWNER,
        GITHUB_REPO_NAME,
        accept_github_json,
        max_bytes,
    )
}

#[cfg(not(windows))]
fn fetch_https_text(
    _url: &str,
    _accept_github_json: bool,
    _max_bytes: usize,
) -> Result<String, String> {
    Err("Unsupported platform".into())
}

#[cfg(windows)]
fn download_https_file<F>(
    url: &str,
    dst_path: &Path,
    max_bytes: u64,
    on_progress: F,
) -> Result<u64, String>
where
    F: FnMut(u64, u64),
{
    winhttp_io::download_https_file(
        url,
        GITHUB_REPO_OWNER,
        GITHUB_REPO_NAME,
        dst_path,
        max_bytes,
        on_progress,
    )
}

#[cfg(not(windows))]
fn download_https_file<F>(
    _url: &str,
    _dst_path: &Path,
    _max_bytes: u64,
    _on_progress: F,
) -> Result<u64, String>
where
    F: FnMut(u64, u64),
{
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
            "tag_name": "v1.7.6",
            "html_url": "https://github.com/AntiDajjal/m0-mod-menu/releases/tag/v1.7.6",
            "assets": [
                {"browser_download_url": "https://github.com/AntiDajjal/m0-mod-menu/releases/download/v1.7.6/M0-Mod-Menu-Larp.exe"},
                {"browser_download_url": "https://github.com/AntiDajjal/m0-mod-menu/releases/download/v1.7.6/M0-Mod-Menu-Setup.exe"},
                {"browser_download_url": "https://github.com/AntiDajjal/m0-mod-menu/releases/download/v1.7.6/M0-Vodka-Booster.exe"},
                {"browser_download_url": "https://github.com/AntiDajjal/m0-mod-menu/releases/download/v1.7.6/M0-Trainer-Only.exe"},
                {"browser_download_url": "https://github.com/AntiDajjal/m0-mod-menu/releases/download/v1.7.6/M0-Mod-Menu-v1.7.6-Manual-Windows-x64.zip"},
                {"browser_download_url": "https://github.com/AntiDajjal/m0-mod-menu/releases/download/v1.7.6/SHA256SUMS.txt"}
            ]
        }"#;
        let st = parse_github_release_json(sample, "1.7.5");
        assert_eq!(
            st,
            UpdateState::UpdateAvailable {
                latest_tag: "v1.7.6".into(),
                html_url: "https://github.com/AntiDajjal/m0-mod-menu/releases/tag/v1.7.6".into(),
                universal_exe_url: None,
                setup_exe_url: Some(
                    "https://github.com/AntiDajjal/m0-mod-menu/releases/download/v1.7.6/M0-Mod-Menu-Larp.exe"
                        .into()
                ),
                vodka_exe_url: Some(
                    "https://github.com/AntiDajjal/m0-mod-menu/releases/download/v1.7.6/M0-Vodka-Booster.exe"
                        .into()
                ),
                bogdy_exe_url: None,
                lmb_exe_url: None,
                standalone_exe_url: Some(
                    "https://github.com/AntiDajjal/m0-mod-menu/releases/download/v1.7.6/M0-Trainer-Only.exe"
                        .into()
                ),
                manual_zip_url: Some(
                    "https://github.com/AntiDajjal/m0-mod-menu/releases/download/v1.7.6/M0-Mod-Menu-v1.7.6-Manual-Windows-x64.zip"
                        .into()
                ),
                sha256sums_url: Some(
                    "https://github.com/AntiDajjal/m0-mod-menu/releases/download/v1.7.6/SHA256SUMS.txt"
                        .into()
                ),
            }
        );

        let uni_sample = r#"{
            "tag_name": "v3.0.0",
            "html_url": "https://github.com/AntiDajjal/m0-mod-menu/releases/tag/v3.0.0",
            "assets": [
                {"browser_download_url": "https://github.com/AntiDajjal/m0-mod-menu/releases/download/v3.0.0/M0-Universal-Launcher.exe"},
                {"browser_download_url": "https://github.com/AntiDajjal/m0-mod-menu/releases/download/v3.0.0/M0-Mod-Menu-Larp.exe"},
                {"browser_download_url": "https://github.com/AntiDajjal/m0-mod-menu/releases/download/v3.0.0/SHA256SUMS.txt"}
            ]
        }"#;
        let uni_st = parse_github_release_json(uni_sample, "2.2.0");
        for kind in ["larp", "vodka", "bogdy", "lmb", "trainer"] {
            assert_eq!(
                uni_st.preferred_universal_exe_url(kind),
                Some("https://github.com/AntiDajjal/m0-mod-menu/releases/download/v3.0.0/M0-Universal-Launcher.exe")
            );
        }

        let legacy_sample = r#"{
            "tag_name": "v1.7.6",
            "assets": [
                {"browser_download_url": "https://github.com/AntiDajjal/m0-mod-menu/releases/download/v1.7.6/M0-Mod-Menu-Setup.exe"}
            ]
        }"#;
        let legacy_st = parse_github_release_json(legacy_sample, "1.7.5");
        assert!(matches!(
            legacy_st,
            UpdateState::UpdateAvailable { setup_exe_url: Some(u), .. } if u.ends_with("M0-Mod-Menu-Setup.exe")
        ));

        let same = parse_github_release_json(sample, "1.7.6");
        assert_eq!(
            same,
            UpdateState::UpToDate {
                latest_tag: "v1.7.6".into()
            }
        );
    }

    #[test]
    fn trusted_url_policy_and_sha256sums_parser_enforce_integrity() {
        assert!(
            parse_trusted_github_https_url(
                "https://github.com/AntiDajjal/m0-mod-menu/releases/download/v1.5.4/M0-Mod-Menu-Larp.exe"
            )
            .is_ok()
        );
        assert!(
            parse_trusted_github_https_url(
                "https://api.github.com/repos/AntiDajjal/m0-mod-menu/releases/latest"
            )
            .is_ok()
        );
        // Reject HTTP, untrusted repos, and other domains
        assert!(
            parse_trusted_github_https_url(
                "http://github.com/AntiDajjal/m0-mod-menu/releases/download/v1.5.4/M0-Mod-Menu-Larp.exe"
            )
            .is_err()
        );
        assert!(
            parse_trusted_github_https_url(
                "https://github.com/evil/m0-mod-menu/releases/download/v1.5.4/M0-Mod-Menu-Larp.exe"
            )
            .is_err()
        );
        assert!(
            parse_trusted_github_https_url("https://evil.example.com/M0-Mod-Menu-Larp.exe")
                .is_err()
        );

        let sums = "\u{FEFF}606c51914bd74b4facd0a4266d6022d6d4e4cb15a9cbc877ce27ecdd5b103ab3  M0-Mod-Menu-Larp.exe\r\n\
                    1928eecfc474fd6bbd483247a95043b5a075e5b30105a3b4c96739412ab0ad6c *M0-Mod-Menu-v1.5.4-Manual-Windows-x64.zip\r\n";
        assert_eq!(
            parse_sha256_for_asset(sums, "M0-Mod-Menu-Larp.exe").as_deref(),
            Some("606c51914bd74b4facd0a4266d6022d6d4e4cb15a9cbc877ce27ecdd5b103ab3")
        );
        assert_eq!(
            parse_sha256_for_asset(sums, "M0-Mod-Menu-v1.5.4-Manual-Windows-x64.zip").as_deref(),
            Some("1928eecfc474fd6bbd483247a95043b5a075e5b30105a3b4c96739412ab0ad6c")
        );
        assert_eq!(parse_sha256_for_asset(sums, "missing.zip"), None);
    }

    #[test]
    fn manual_zip_extraction_and_atomic_live_dll_swap_roundtrip() {
        let tmp = std::env::temp_dir().join(format!("m0_autoupd_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let larp = tmp.join("Larp");
        std::fs::create_dir_all(larp.join("bin")).unwrap();
        std::fs::create_dir_all(larp.join("M0ModMenu").join("trainer")).unwrap();

        let old_dll = b"MZ-old-m0-v153-M0ModMenuProxyMarker-payload";
        let new_dll = b"MZ-new-m0-v154-M0ModMenuProxyMarker-upgraded-payload";
        let new_rvas = br#"{"version":"1.5.4","rvas":[]}"#;
        let new_names = br#"{"names":["banshee"]}"#;

        std::fs::write(larp.join("bin").join("dxgi.dll"), old_dll).unwrap();
        std::fs::write(larp.join("bin").join("dxgi.dll.old"), b"stale").unwrap();
        std::fs::write(larp.join("M0ModMenu").join("M0Config.ini"), b"keep_me=1\r\n").unwrap();

        // Build a real deflated ZIP with allowlisted entries + zip-slip attack entry
        let entries: &[(&str, &[u8], bool)] = &[
            ("dxgi.dll", new_dll, true),
            ("assets/trainer/rvas.json", new_rvas, true),
            ("assets/trainer/names.json", new_names, false),
            ("../pwned.dll", b"MZ-evil", false),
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
        zip.extend_from_slice(b"PK\x05\x06");
        zip.extend_from_slice(&0u16.to_le_bytes());
        zip.extend_from_slice(&0u16.to_le_bytes());
        zip.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        zip.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        zip.extend_from_slice(&cd_len.to_le_bytes());
        zip.extend_from_slice(&cd_off.to_le_bytes());
        zip.extend_from_slice(&0u16.to_le_bytes());

        let zip_path = tmp.join("update.zip");
        std::fs::write(&zip_path, &zip).unwrap();
        let staged = tmp.join("staged");
        let extracted = extract_m0_manual_zip(&zip_path, &staged).expect("extract manual zip");
        assert_eq!(extracted.len(), 3);
        assert!(!tmp.join("pwned.dll").exists());
        assert!(!staged.join("pwned.dll").exists());

        // Apply atomic swap into Larp
        let log = apply_staged_larp_update(&larp, &staged, false).expect("apply staged update");
        assert!(!log.is_empty());
        assert_eq!(std::fs::read(larp.join("bin").join("dxgi.dll")).unwrap(), new_dll);
        assert_eq!(
            std::fs::read(larp.join("M0ModMenu").join("trainer").join("rvas.json")).unwrap(),
            new_rvas
        );
        assert_eq!(
            std::fs::read(larp.join("M0ModMenu").join("trainer").join("names.json")).unwrap(),
            new_names
        );
        // Existing user M0Config.ini untouched!
        assert_eq!(
            std::fs::read_to_string(larp.join("M0ModMenu").join("M0Config.ini")).unwrap(),
            "keep_me=1\r\n"
        );
        // Refuse to overwrite a third-party dxgi.dll (e.g., ReShade)
        std::fs::write(larp.join("bin").join("dxgi.dll"), b"MZ-reshade-not-m0").unwrap();
        assert!(apply_staged_larp_update(&larp, &staged, false).is_err());

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
