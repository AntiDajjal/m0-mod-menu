//! M0 Universal Save Manager — Single Universal Save Vault shared across all 9 GTA VI PC ports
//! (`Larp`, `Vodka`, `Bogdy`, `LMB`, `Tequila`, `Suspect`, `Mandy`, `Leila`, and `CNF v2`).
//!
//! Features:
//! - Lossless bidirectional conversion between **Larp dialect** (`<Name>~<hash>`, no inline blob
//!   count, separate `blobs` file, `0 = Save Game Data`, `1 = Save Game Header`) and **CNF v2
//!   dialect** (`<hash>`, inline `u32_le` blob count, no `blobs` file, `0 = Save Game Header`,
//!   `1 = Save Game Data`).
//! - Canonical dialect-independent vault stored in `%LOCALAPPDATA%\M0ModMenu\universal_saves\`.
//! - Strict user opt-in permissions (`universal_sync_enabled` & `auto_sync_on_play` default `false`,
//!   per-build `FullSync` / `ReadOnly` / `Isolated` permissions).
//! - Automatic pre-overwrite rollback backups (pruned to newest 10 per port) + 1-click Undo/Restore.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use m0_mod_menu::amd_support::{sha256_bytes, sha256_file};

use crate::ops;
use crate::universal_ops::{PORT_COUNT, RuntimeTarget, UniversalPaths};

const DEFAULT_LARP_XUID: &str = "0009000000000001";
const LARP_SCID_DIR: &str = "00000000-0000-0000-0000-00007952987a";
const DEFAULT_CNF_XUID: &str = "000900002C4E0001";
const CNF_SCID_DIR: &str = "scid-00000000-0000-0000-0000-00007952987a";
const BLOB_HEADER: &str = "Save Game Header";
const BLOB_DATA: &str = "Save Game Data";
const MAX_BACKUPS_PER_PORT: usize = 10;

/// Xbox GameSave on-disk serialization dialect used by a GTA VI PC port.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveDialect {
    /// `<Name>~<hash>\v<N>\` with `0 = Data`, `1 = Header`, separate `blobs` file, no count in manifest.
    Larp,
    /// `<hash>\v<N>\` with `0 = Header`, `1 = Data`, inline `u32_le(count)` in manifest, no `blobs` file.
    Cnf,
}

impl SaveDialect {
    pub const fn for_runtime(rt: RuntimeTarget) -> Self {
        match rt {
            RuntimeTarget::Cnf => Self::Cnf,
            _ => Self::Larp,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Larp => "LARP",
            Self::Cnf => "CNF v2",
        }
    }
}

/// Per-port permission controlling how the Universal Save Manager may interact with a build's saves.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum PortSavePermission {
    /// Permitted to both pull saves into the Vault and write/convert Vault saves into this build.
    #[default]
    FullSync,
    /// May read/pull saves into the Vault, but never overwrites this build's saves.
    ReadOnly,
    /// Completely excluded from Universal Save Vault pulls, pushes, and Auto-Sync.
    Isolated,
}

impl PortSavePermission {
    pub const fn cycle(self) -> Self {
        match self {
            Self::FullSync => Self::ReadOnly,
            Self::ReadOnly => Self::Isolated,
            Self::Isolated => Self::FullSync,
        }
    }

    pub const fn ini_val(self) -> &'static str {
        match self {
            Self::FullSync => "full",
            Self::ReadOnly => "readonly",
            Self::Isolated => "isolated",
        }
    }

    pub fn from_ini(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "readonly" | "read_only" | "pull" | "pullonly" | "pull_only" => Self::ReadOnly,
            "isolated" | "none" | "off" | "blocked" => Self::Isolated,
            _ => Self::FullSync,
        }
    }

    pub const fn short_label(self) -> &'static str {
        match self {
            Self::FullSync => "✓ Read + Write",
            Self::ReadOnly => "↓ Pull Only",
            Self::Isolated => "✕ Isolated",
        }
    }

    pub const fn can_read(self) -> bool {
        !matches!(self, Self::Isolated)
    }

    pub const fn can_write(self) -> bool {
        matches!(self, Self::FullSync)
    }
}

/// Persisted user preferences and permissions for the M0 Universal Save Manager.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SaveManagerPrefs {
    /// Master opt-in switch for multi-build sync & Auto-Sync Before Play (defaults OFF).
    pub universal_sync_enabled: bool,
    /// Automatically sync launching build with Universal Vault right before PLAY (defaults OFF).
    pub auto_sync_on_play: bool,
    /// Snapshot existing saves to `backups\<port>-<epoch>\` before any overwrite (defaults ON).
    pub auto_backup: bool,
    /// Include `SettingsProfileSettings` container in pulls/pushes (defaults ON).
    pub include_profile_settings: bool,
    /// `None` = Auto (newest timestamp wins per slot); `Some(rt)` = prefer `rt` as master source.
    pub master_source: Option<RuntimeTarget>,
    /// Per-port permission matrix indexed by `RuntimeTarget::port_index()`.
    pub port_perms: [PortSavePermission; PORT_COUNT],
}

impl Default for SaveManagerPrefs {
    fn default() -> Self {
        Self {
            universal_sync_enabled: false,
            auto_sync_on_play: false,
            auto_backup: true,
            include_profile_settings: true,
            master_source: None,
            port_perms: [PortSavePermission::FullSync; PORT_COUNT],
        }
    }
}

impl SaveManagerPrefs {
    pub fn permission(&self, rt: RuntimeTarget) -> PortSavePermission {
        rt.port_index()
            .map_or(PortSavePermission::Isolated, |i| self.port_perms[i])
    }

    pub fn set_permission(&mut self, rt: RuntimeTarget, perm: PortSavePermission) {
        if let Some(i) = rt.port_index() {
            self.port_perms[i] = perm;
        }
    }

    pub fn cycle_master_source(&mut self, paths: &UniversalPaths) {
        let mut choices: Vec<Option<RuntimeTarget>> = vec![None];
        for rt in concrete_ports() {
            if paths.get(rt).is_some()
                || rt == RuntimeTarget::Cnf
                || self.master_source == Some(rt)
            {
                choices.push(Some(rt));
            }
        }
        let pos = choices
            .iter()
            .position(|c| *c == self.master_source)
            .unwrap_or(0);
        self.master_source = choices[(pos + 1) % choices.len()];
    }

    pub fn load() -> Self {
        Self::load_from_dir(&universal_saves_root())
    }

    pub fn load_from_dir(root: &Path) -> Self {
        let path = root.join("save_manager.ini");
        let Ok(txt) = fs::read_to_string(path) else {
            return Self::default();
        };
        let mut prefs = Self::default();
        for raw_line in txt.lines() {
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with('#') || line.starts_with(';') || line.starts_with('[') {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let key = k.trim();
            let val = v.trim();
            match key {
                "universal_sync_enabled" => prefs.universal_sync_enabled = parse_bool(val),
                "auto_sync_on_play" => prefs.auto_sync_on_play = parse_bool(val),
                "auto_backup" => prefs.auto_backup = parse_bool(val),
                "include_profile_settings" => prefs.include_profile_settings = parse_bool(val),
                "master_source" => {
                    prefs.master_source = if val.is_empty() || val.eq_ignore_ascii_case("auto") {
                        None
                    } else {
                        concrete_ports()
                            .into_iter()
                            .find(|rt| rt.legacy_kind().eq_ignore_ascii_case(val))
                    };
                }
                _ => {
                    if let Some(kind) = key.strip_prefix("perm_")
                        && let Some(rt) = concrete_ports()
                            .into_iter()
                            .find(|rt| rt.legacy_kind().eq_ignore_ascii_case(kind))
                    {
                        prefs.set_permission(rt, PortSavePermission::from_ini(val));
                    }
                }
            }
        }
        prefs
    }

    pub fn save(&self) -> Result<PathBuf, String> {
        self.save_to_dir(&universal_saves_root())
    }

    pub fn save_to_dir(&self, root: &Path) -> Result<PathBuf, String> {
        fs::create_dir_all(root).map_err(|e| format!("create save manager dir: {e}"))?;
        let path = root.join("save_manager.ini");
        let master = self
            .master_source
            .map_or("auto", |rt| rt.legacy_kind());
        let mut out = String::new();
        out.push_str("[SaveManager]\r\n");
        out.push_str(&format!(
            "universal_sync_enabled={}\r\n",
            if self.universal_sync_enabled { 1 } else { 0 }
        ));
        out.push_str(&format!(
            "auto_sync_on_play={}\r\n",
            if self.auto_sync_on_play { 1 } else { 0 }
        ));
        out.push_str(&format!(
            "auto_backup={}\r\n",
            if self.auto_backup { 1 } else { 0 }
        ));
        out.push_str(&format!(
            "include_profile_settings={}\r\n",
            if self.include_profile_settings { 1 } else { 0 }
        ));
        out.push_str(&format!("master_source={master}\r\n"));
        for rt in concrete_ports() {
            out.push_str(&format!(
                "perm_{}={}\r\n",
                rt.legacy_kind(),
                self.permission(rt).ini_val()
            ));
        }
        fs::write(&path, out).map_err(|e| format!("write {}: {e}", path.display()))?;
        Ok(path)
    }
}

/// Dialect-independent Xbox GameSave container held in memory or inside the Universal Vault.
#[derive(Clone, Debug)]
pub struct SaveContainer {
    pub name: String,
    pub display_name: String,
    pub hash_hex: String,
    pub header_title: String,
    pub mtime_unix: u64,
    pub blobs: Vec<(String, Vec<u8>)>,
}

impl SaveContainer {
    pub fn total_bytes(&self) -> u64 {
        self.blobs.iter().map(|(_, b)| b.len() as u64).sum()
    }

    pub fn is_profile_settings(&self) -> bool {
        self.name.eq_ignore_ascii_case("SettingsProfileSettings")
    }

    pub fn display_title(&self) -> &str {
        if !self.header_title.is_empty() {
            &self.header_title
        } else if !self.display_name.is_empty() {
            &self.display_name
        } else {
            &self.name
        }
    }

    pub fn canonical_blobs(&self) -> Vec<(String, &[u8])> {
        let mut refs: Vec<(String, &[u8])> = self
            .blobs
            .iter()
            .map(|(n, b)| (n.clone(), b.as_slice()))
            .collect();
        refs.sort_by(|a, b| a.0.cmp(&b.0));
        refs
    }

    /// SHA-256 hex fingerprint over `(hash, sorted blob names, sorted blob bytes)` — ignores dialect framing.
    pub fn content_fingerprint(&self) -> String {
        let mut buf = Vec::new();
        buf.extend_from_slice(self.hash_hex.to_ascii_lowercase().as_bytes());
        buf.push(0);
        for (n, b) in self.canonical_blobs() {
            buf.extend_from_slice(n.as_bytes());
            buf.push(0);
            buf.extend_from_slice(&(b.len() as u64).to_le_bytes());
            buf.extend_from_slice(b);
        }
        sha256_bytes(&buf)
    }
}

#[derive(Clone, Debug, Default)]
pub struct VaultSlotSummary {
    pub name: String,
    pub hash_hex: String,
    pub title: String,
    pub size_bytes: u64,
    pub mtime_unix: u64,
    pub is_profile_settings: bool,
}

#[derive(Clone, Debug)]
pub struct PortSaveSummary {
    pub target: RuntimeTarget,
    pub dialect: SaveDialect,
    pub save_root: Option<PathBuf>,
    pub container_count: usize,
    pub latest_title: Option<String>,
    pub latest_mtime_unix: u64,
    pub backup_count: usize,
    pub in_sync_with_vault: bool,
}

#[derive(Clone, Debug)]
pub struct SaveManagerSnapshot {
    pub vault_dir: PathBuf,
    pub vault_slots: Vec<VaultSlotSummary>,
    pub vault_latest_title: Option<String>,
    pub vault_latest_mtime: u64,
    pub total_backups: usize,
    pub ports: [PortSaveSummary; PORT_COUNT],
}

impl Default for SaveManagerSnapshot {
    fn default() -> Self {
        let ports = std::array::from_fn(|idx| {
            let target = concrete_ports()
                .into_iter()
                .find(|rt| rt.port_index() == Some(idx))
                .unwrap_or(RuntimeTarget::Larp);
            PortSaveSummary {
                target,
                dialect: SaveDialect::for_runtime(target),
                save_root: None,
                container_count: 0,
                latest_title: None,
                latest_mtime_unix: 0,
                backup_count: 0,
                in_sync_with_vault: false,
            }
        });
        Self {
            vault_dir: PathBuf::new(),
            vault_slots: Vec::new(),
            vault_latest_title: None,
            vault_latest_mtime: 0,
            total_backups: 0,
            ports,
        }
    }
}

pub fn concrete_ports() -> [RuntimeTarget; PORT_COUNT] {
    [
        RuntimeTarget::Larp,
        RuntimeTarget::Vodka,
        RuntimeTarget::Bogdy,
        RuntimeTarget::Lmb,
        RuntimeTarget::Tequila,
        RuntimeTarget::Suspect,
        RuntimeTarget::Mandy,
        RuntimeTarget::Leila,
        RuntimeTarget::Cnf,
    ]
}

pub fn universal_saves_root() -> PathBuf {
    if let Some(local) = std::env::var_os("LOCALAPPDATA")
        .filter(|s| !s.is_empty())
        .or_else(|| std::env::var_os("APPDATA").filter(|s| !s.is_empty()))
    {
        return PathBuf::from(local)
            .join("M0ModMenu")
            .join("universal_saves");
    }
    std::env::temp_dir()
        .join("M0ModMenu")
        .join("universal_saves")
}

fn parse_bool(raw: &str) -> bool {
    matches!(
        raw.trim().to_ascii_lowercase().as_str(),
        "1" | "true" | "yes" | "on"
    )
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn file_mtime_unix(path: &Path) -> u64 {
    fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn set_file_mtime_unix(path: &Path, secs: u64) {
    if secs == 0 {
        return;
    }
    let st = UNIX_EPOCH + Duration::from_secs(secs);
    if let Ok(f) = fs::File::options().write(true).open(path) {
        let _ = f.set_modified(st);
    }
}

fn read_len_prefixed_str(bytes: &[u8], pos: &mut usize) -> Option<String> {
    if *pos + 4 > bytes.len() {
        return None;
    }
    let len = u32::from_le_bytes([
        bytes[*pos],
        bytes[*pos + 1],
        bytes[*pos + 2],
        bytes[*pos + 3],
    ]) as usize;
    *pos += 4;
    if *pos + len > bytes.len() {
        return None;
    }
    let s = String::from_utf8(bytes[*pos..*pos + len].to_vec()).ok()?;
    *pos += len;
    Some(s)
}

fn write_len_prefixed_str(out: &mut Vec<u8>, s: &str) {
    let raw = s.as_bytes();
    out.extend_from_slice(&(raw.len() as u32).to_le_bytes());
    out.extend_from_slice(raw);
}

/// Decodes the UTF-16LE null-terminated mission/slot title stored at offset `0x24` in a 296-byte Save Game Header.
pub fn extract_header_title(header_bytes: &[u8]) -> String {
    if header_bytes.len() < 38 {
        return String::new();
    }
    let mut words = Vec::new();
    let mut i = 36usize;
    while i + 1 < header_bytes.len() {
        let w = u16::from_le_bytes([header_bytes[i], header_bytes[i + 1]]);
        if w == 0 {
            break;
        }
        words.push(w);
        i += 2;
    }
    String::from_utf16_lossy(&words).trim().to_owned()
}

fn is_hex16(s: &str) -> bool {
    s.len() == 16 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

fn find_highest_version_dir(container_dir: &Path) -> Option<(u64, PathBuf)> {
    let entries = fs::read_dir(container_dir).ok()?;
    let mut best: Option<(u64, PathBuf)> = None;
    for ent in entries.flatten() {
        let p = ent.path();
        if !p.is_dir() {
            continue;
        }
        let Some(fname) = p.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        let Some(num_str) = fname.strip_prefix('v') else {
            continue;
        };
        let Ok(ver) = num_str.parse::<u64>() else {
            continue;
        };
        if best.as_ref().is_none_or(|(bv, _)| ver > *bv) {
            best = Some((ver, p));
        }
    }
    best
}

fn find_existing_xuid_dir(parent: &Path, scid_child: &str, default_xuid: &str) -> PathBuf {
    if let Ok(entries) = fs::read_dir(parent) {
        let mut best: Option<(usize, PathBuf)> = None;
        for ent in entries.flatten() {
            let p = ent.path();
            if !p.is_dir() {
                continue;
            }
            let Some(name) = p.file_name().and_then(|s| s.to_str()) else {
                continue;
            };
            if name.to_ascii_lowercase().starts_with("backup") {
                continue;
            }
            let candidate = p.join(scid_child);
            if candidate.is_dir() {
                let count = fs::read_dir(&candidate)
                    .map(|it| it.flatten().count())
                    .unwrap_or(0);
                if best.as_ref().is_none_or(|(bc, _)| count > *bc) {
                    best = Some((count, candidate));
                }
            }
        }
        if let Some((_, best_path)) = best {
            return best_path;
        }
    }
    parent.join(default_xuid).join(scid_child)
}

/// Resolves the Xbox GameSave container root for `rt`, using the port's real data directory layout.
pub fn resolve_port_save_root(rt: RuntimeTarget, port_dir: Option<&Path>) -> Option<PathBuf> {
    match rt {
        RuntimeTarget::TrainerOnly => None,
        RuntimeTarget::Cnf => {
            let cnf_local = ops::cnf_local_appdata_dir()?;
            if !cnf_local.is_dir() && port_dir.is_none() {
                return None;
            }
            let gamesave = cnf_local.join("GameSave");
            Some(find_existing_xuid_dir(
                &gamesave,
                CNF_SCID_DIR,
                DEFAULT_CNF_XUID,
            ))
        }
        RuntimeTarget::Vodka => {
            let d = port_dir?;
            let data_root = ops::resolve_vodka_data_dir(d);
            let saves = data_root.join("7952987A").join("saves");
            Some(find_existing_xuid_dir(
                &saves,
                LARP_SCID_DIR,
                DEFAULT_LARP_XUID,
            ))
        }
        RuntimeTarget::Bogdy => {
            let appdata_data = ops::resolve_bogdy_data_dir();
            if appdata_data.join("7952987A").is_dir() || port_dir.is_some() {
                let base = if appdata_data.join("7952987A").is_dir() {
                    appdata_data
                } else {
                    let pd = port_dir?;
                    let local_data = pd.join("data");
                    if local_data.join("7952987A").is_dir() {
                        local_data
                    } else {
                        appdata_data
                    }
                };
                let saves = base.join("7952987A").join("saves");
                return Some(find_existing_xuid_dir(
                    &saves,
                    LARP_SCID_DIR,
                    DEFAULT_LARP_XUID,
                ));
            }
            None
        }
        RuntimeTarget::Larp => {
            let data_root = if let Some(pd) = port_dir {
                let local_data = pd.join("data");
                if local_data.join("7952987A").is_dir() {
                    local_data
                } else if let Some(la) = std::env::var_os("LOCALAPPDATA") {
                    let fallback = PathBuf::from(la).join("larp");
                    if fallback.join("7952987A").is_dir() {
                        fallback
                    } else {
                        local_data
                    }
                } else {
                    local_data
                }
            } else {
                return None;
            };
            let saves = data_root.join("7952987A").join("saves");
            Some(find_existing_xuid_dir(
                &saves,
                LARP_SCID_DIR,
                DEFAULT_LARP_XUID,
            ))
        }
        RuntimeTarget::Lmb
        | RuntimeTarget::Tequila
        | RuntimeTarget::Suspect
        | RuntimeTarget::Mandy
        | RuntimeTarget::Leila => {
            let pd = port_dir?;
            let saves = pd.join("data").join("7952987A").join("saves");
            Some(find_existing_xuid_dir(
                &saves,
                LARP_SCID_DIR,
                DEFAULT_LARP_XUID,
            ))
        }
    }
}

/// Parses all valid save containers inside `save_root` using `dialect`.
pub fn read_port_containers(save_root: &Path, dialect: SaveDialect) -> Vec<SaveContainer> {
    let Ok(entries) = fs::read_dir(save_root) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for ent in entries.flatten() {
        let cpath = ent.path();
        if !cpath.is_dir() {
            continue;
        }
        let Some(folder_name) = cpath.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        let hash_hex = match dialect {
            SaveDialect::Larp => {
                let Some((_, suffix)) = folder_name.rsplit_once('~') else {
                    continue;
                };
                if !is_hex16(suffix) {
                    continue;
                }
                suffix.to_ascii_lowercase()
            }
            SaveDialect::Cnf => {
                if !is_hex16(folder_name) {
                    continue;
                }
                folder_name.to_ascii_lowercase()
            }
        };
        let Some((_, ver_dir)) = find_highest_version_dir(&cpath) else {
            continue;
        };
        let manifest_path = ver_dir.join("manifest");
        let Ok(mbytes) = fs::read(&manifest_path) else {
            continue;
        };
        let mut pos = 0usize;
        let Some(name) = read_len_prefixed_str(&mbytes, &mut pos) else {
            continue;
        };
        let Some(display_name) = read_len_prefixed_str(&mbytes, &mut pos) else {
            continue;
        };
        let expected_blobs: Option<usize> = match dialect {
            SaveDialect::Larp => None,
            SaveDialect::Cnf => {
                if pos + 4 > mbytes.len() {
                    continue;
                }
                let cnt = u32::from_le_bytes([
                    mbytes[pos],
                    mbytes[pos + 1],
                    mbytes[pos + 2],
                    mbytes[pos + 3],
                ]) as usize;
                pos += 4;
                Some(cnt)
            }
        };
        let mut blobs = Vec::new();
        let mut idx = 0usize;
        let mut ok = true;
        while pos < mbytes.len() {
            let Some(bname) = read_len_prefixed_str(&mbytes, &mut pos) else {
                ok = false;
                break;
            };
            let bpath = ver_dir.join(idx.to_string());
            let Ok(bdata) = fs::read(&bpath) else {
                ok = false;
                break;
            };
            blobs.push((bname, bdata));
            idx += 1;
            if expected_blobs.is_some_and(|cnt| idx >= cnt) {
                break;
            }
        }
        if !ok || blobs.is_empty() {
            continue;
        }
        if let Some(cnt) = expected_blobs
            && blobs.len() != cnt
        {
            continue;
        }
        let header_title = blobs
            .iter()
            .find(|(n, _)| n == BLOB_HEADER)
            .map(|(_, b)| extract_header_title(b))
            .unwrap_or_default();
        let mtime_unix = file_mtime_unix(&manifest_path);
        out.push(SaveContainer {
            name,
            display_name,
            hash_hex,
            header_title,
            mtime_unix,
            blobs,
        });
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

fn order_blobs_for_dialect<'a>(
    blobs: &'a [(String, Vec<u8>)],
    dialect: SaveDialect,
) -> Vec<&'a (String, Vec<u8>)> {
    let mut ordered: Vec<(usize, &'a (String, Vec<u8>))> = blobs
        .iter()
        .enumerate()
        .map(|(i, item)| {
            let rank = match dialect {
                SaveDialect::Cnf => {
                    if item.0 == BLOB_HEADER {
                        0
                    } else if item.0 == BLOB_DATA {
                        1
                    } else {
                        2 + i
                    }
                }
                SaveDialect::Larp => {
                    if item.0 == BLOB_DATA {
                        0
                    } else if item.0 == BLOB_HEADER {
                        1
                    } else {
                        2 + i
                    }
                }
            };
            (rank, item)
        })
        .collect();
    ordered.sort_by_key(|(rank, _)| *rank);
    ordered.into_iter().map(|(_, item)| item).collect()
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<(), String> {
    fs::create_dir_all(dst).map_err(|e| format!("create {}: {e}", dst.display()))?;
    for ent in fs::read_dir(src).map_err(|e| format!("read {}: {e}", src.display()))? {
        let ent = ent.map_err(|e| format!("dir entry: {e}"))?;
        let sp = ent.path();
        let dp = dst.join(ent.file_name());
        if sp.is_dir() {
            copy_dir_recursive(&sp, &dp)?;
        } else {
            fs::copy(&sp, &dp).map_err(|e| format!("copy {} -> {}: {e}", sp.display(), dp.display()))?;
        }
    }
    Ok(())
}

fn list_port_backups(backup_root: &Path, port_kind: &str) -> Vec<PathBuf> {
    let prefix = format!("{port_kind}-");
    let Ok(entries) = fs::read_dir(backup_root) else {
        return Vec::new();
    };
    let mut out: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.is_dir()
                && p.file_name()
                    .and_then(|s| s.to_str())
                    .is_some_and(|n| n.starts_with(&prefix))
        })
        .collect();
    out.sort_by(|a, b| b.file_name().cmp(&a.file_name()));
    out
}

fn prune_port_backups(backup_root: &Path, port_kind: &str) {
    let backups = list_port_backups(backup_root, port_kind);
    for old in backups.into_iter().skip(MAX_BACKUPS_PER_PORT) {
        let _ = fs::remove_dir_all(old);
    }
}

fn unique_backup_dir(backup_root: &Path, port_kind: &str) -> PathBuf {
    let base = format!("{port_kind}-{}", now_unix());
    let cand = backup_root.join(&base);
    if !cand.exists() {
        return cand;
    }
    for n in 1..1000u32 {
        let alt = backup_root.join(format!("{base}-{n}"));
        if !alt.exists() {
            return alt;
        }
    }
    backup_root.join(format!("{base}-latest"))
}

/// Writes `containers` into `save_root` using `dialect`, optionally backing up existing saves first,
/// and verifies every written blob byte-for-byte via SHA-256.
#[allow(clippy::too_many_arguments)]
pub fn write_port_containers(
    save_root: &Path,
    dialect: SaveDialect,
    containers: &[SaveContainer],
    include_profile: bool,
    auto_backup: bool,
    backup_root: &Path,
    port_kind: &str,
) -> Result<(usize, Option<PathBuf>), String> {
    let filtered: Vec<&SaveContainer> = containers
        .iter()
        .filter(|c| include_profile || !c.is_profile_settings())
        .collect();
    if filtered.is_empty() {
        return Err("No save containers to write (enable Profile Settings or pull saves first).".into());
    }

    let mut backup_created = None;
    if auto_backup && save_root.is_dir() {
        let has_existing = fs::read_dir(save_root)
            .map(|it| it.flatten().any(|e| e.path().is_dir()))
            .unwrap_or(false);
        if has_existing {
            let bdir = unique_backup_dir(backup_root, port_kind);
            copy_dir_recursive(save_root, &bdir)?;
            prune_port_backups(backup_root, port_kind);
            backup_created = Some(bdir);
        }
    }

    fs::create_dir_all(save_root).map_err(|e| format!("create {}: {e}", save_root.display()))?;

    // Clear replaced container folders with matching hashes (or stale profile when included).
    for c in &filtered {
        let target_folder_name = match dialect {
            SaveDialect::Larp => format!("{}~{}", c.name, c.hash_hex),
            SaveDialect::Cnf => c.hash_hex.clone(),
        };
        let target_container_dir = save_root.join(&target_folder_name);
        if target_container_dir.is_dir() {
            let _ = fs::remove_dir_all(&target_container_dir);
        }
        // Remove any alternate Larp folder sharing the same 16-hex hash suffix so duplicates never occur.
        if let Ok(entries) = fs::read_dir(save_root) {
            for ent in entries.flatten() {
                let p = ent.path();
                if !p.is_dir() {
                    continue;
                }
                if let Some(n) = p.file_name().and_then(|s| s.to_str())
                    && n.to_ascii_lowercase().ends_with(&format!("~{}", c.hash_hex))
                    && p != target_container_dir
                {
                    let _ = fs::remove_dir_all(p);
                }
            }
        }

        let ver_dir = target_container_dir.join("v1");
        fs::create_dir_all(&ver_dir).map_err(|e| format!("create {}: {e}", ver_dir.display()))?;

        let ordered = order_blobs_for_dialect(&c.blobs, dialect);
        let mut manifest = Vec::new();
        write_len_prefixed_str(&mut manifest, &c.name);
        write_len_prefixed_str(&mut manifest, &c.display_name);
        if dialect == SaveDialect::Cnf {
            manifest.extend_from_slice(&(ordered.len() as u32).to_le_bytes());
        }
        for (i, (bname, bbytes)) in ordered.iter().enumerate() {
            write_len_prefixed_str(&mut manifest, bname);
            let dst_blob = ver_dir.join(i.to_string());
            fs::write(&dst_blob, bbytes)
                .map_err(|e| format!("write {}: {e}", dst_blob.display()))?;
            let src_hash = sha256_bytes(bbytes);
            let dst_hash = sha256_file(&dst_blob)
                .map_err(|e| format!("verify {}: {e}", dst_blob.display()))?;
            if src_hash != dst_hash {
                return Err(format!("SHA-256 verification failed on {}", dst_blob.display()));
            }
            set_file_mtime_unix(&dst_blob, c.mtime_unix);
        }
        if dialect == SaveDialect::Larp {
            let blobs_file = ver_dir.join("blobs");
            fs::write(&blobs_file, (ordered.len() as u32).to_le_bytes())
                .map_err(|e| format!("write {}: {e}", blobs_file.display()))?;
            set_file_mtime_unix(&blobs_file, c.mtime_unix);
        }
        let manifest_path = ver_dir.join("manifest");
        fs::write(&manifest_path, &manifest)
            .map_err(|e| format!("write {}: {e}", manifest_path.display()))?;
        set_file_mtime_unix(&manifest_path, c.mtime_unix);
        set_file_mtime_unix(&ver_dir, c.mtime_unix);
    }

    Ok((filtered.len(), backup_created))
}

fn vault_dir_of(root: &Path) -> PathBuf {
    root.join("vault")
}

fn backups_dir_of(root: &Path) -> PathBuf {
    root.join("backups")
}

pub fn read_vault_containers(vault_root: &Path) -> Vec<SaveContainer> {
    let vdir = vault_dir_of(vault_root);
    let Ok(entries) = fs::read_dir(&vdir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for ent in entries.flatten() {
        let p = ent.path();
        if !p.is_dir() {
            continue;
        }
        let meta_path = p.join("meta.ini");
        let Ok(txt) = fs::read_to_string(&meta_path) else {
            continue;
        };
        let mut map: HashMap<String, String> = HashMap::new();
        for line in txt.lines() {
            if let Some((k, v)) = line.split_once('=') {
                map.insert(k.trim().to_owned(), v.trim().to_owned());
            }
        }
        let Some(name) = map.get("name").cloned().filter(|s| !s.is_empty()) else {
            continue;
        };
        let Some(hash_hex) = map.get("hash").cloned().filter(|s| is_hex16(s)) else {
            continue;
        };
        let display_name = map.get("display").cloned().unwrap_or_else(|| name.clone());
        let mtime_unix = map.get("mtime_unix").and_then(|s| s.parse().ok()).unwrap_or(0);
        let blob_count: usize = map.get("blob_count").and_then(|s| s.parse().ok()).unwrap_or(0);
        if blob_count == 0 {
            continue;
        }
        let mut blobs = Vec::with_capacity(blob_count);
        let mut ok = true;
        for i in 0..blob_count {
            let Some(bname) = map.get(&format!("blob_{i}_name")).cloned() else {
                ok = false;
                break;
            };
            let bpath = p.join(format!("blob_{i}.bin"));
            let Ok(bdata) = fs::read(&bpath) else {
                ok = false;
                break;
            };
            blobs.push((bname, bdata));
        }
        if !ok {
            continue;
        }
        let header_title = blobs
            .iter()
            .find(|(n, _)| n == BLOB_HEADER)
            .map(|(_, b)| extract_header_title(b))
            .unwrap_or_default();
        out.push(SaveContainer {
            name,
            display_name,
            hash_hex: hash_hex.to_ascii_lowercase(),
            header_title,
            mtime_unix,
            blobs,
        });
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

pub fn write_vault_containers(
    vault_root: &Path,
    containers: &[SaveContainer],
) -> Result<usize, String> {
    let vdir = vault_dir_of(vault_root);
    fs::create_dir_all(&vdir).map_err(|e| format!("create {}: {e}", vdir.display()))?;
    for c in containers {
        let cdir = vdir.join(&c.hash_hex);
        fs::create_dir_all(&cdir).map_err(|e| format!("create {}: {e}", cdir.display()))?;
        let mut meta = String::new();
        meta.push_str(&format!("name={}\r\n", c.name));
        meta.push_str(&format!("display={}\r\n", c.display_name));
        meta.push_str(&format!("hash={}\r\n", c.hash_hex));
        meta.push_str(&format!("mtime_unix={}\r\n", c.mtime_unix));
        meta.push_str(&format!("blob_count={}\r\n", c.blobs.len()));
        for (i, (bname, bbytes)) in c.blobs.iter().enumerate() {
            meta.push_str(&format!("blob_{i}_name={bname}\r\n"));
            let bpath = cdir.join(format!("blob_{i}.bin"));
            fs::write(&bpath, bbytes).map_err(|e| format!("write {}: {e}", bpath.display()))?;
        }
        let meta_path = cdir.join("meta.ini");
        fs::write(&meta_path, meta).map_err(|e| format!("write {}: {e}", meta_path.display()))?;
    }
    Ok(containers.len())
}

fn containers_fingerprint_map(containers: &[SaveContainer]) -> HashMap<String, String> {
    containers
        .iter()
        .map(|c| (c.hash_hex.clone(), c.content_fingerprint()))
        .collect()
}

fn is_port_in_sync_with_vault(
    port_containers: &[SaveContainer],
    vault_containers: &[SaveContainer],
    include_profile: bool,
) -> bool {
    let filtered_vault: Vec<&SaveContainer> = vault_containers
        .iter()
        .filter(|c| include_profile || !c.is_profile_settings())
        .collect();
    if filtered_vault.is_empty() {
        return false;
    }
    let pmap = containers_fingerprint_map(port_containers);
    filtered_vault
        .iter()
        .all(|vc| pmap.get(&vc.hash_hex) == Some(&vc.content_fingerprint()))
}

fn latest_save_summary(containers: &[SaveContainer]) -> (Option<String>, u64) {
    let best = containers
        .iter()
        .filter(|c| !c.is_profile_settings() && !c.name.eq_ignore_ascii_case("Player"))
        .max_by_key(|c| c.mtime_unix)
        .or_else(|| containers.iter().max_by_key(|c| c.mtime_unix));
    match best {
        Some(c) => (Some(c.display_title().to_owned()), c.mtime_unix),
        None => (None, 0),
    }
}

pub fn inspect_all_saves(paths: &UniversalPaths, prefs: &SaveManagerPrefs) -> SaveManagerSnapshot {
    inspect_all_saves_with_root(paths, prefs, &universal_saves_root())
}

pub fn inspect_all_saves_with_root(
    paths: &UniversalPaths,
    prefs: &SaveManagerPrefs,
    vault_root: &Path,
) -> SaveManagerSnapshot {
    let vault = read_vault_containers(vault_root);
    let (vault_latest_title, vault_latest_mtime) = latest_save_summary(&vault);
    let mut vault_slots: Vec<VaultSlotSummary> = vault
        .iter()
        .map(|c| VaultSlotSummary {
            name: c.name.clone(),
            hash_hex: c.hash_hex.clone(),
            title: c.display_title().to_owned(),
            size_bytes: c.total_bytes(),
            mtime_unix: c.mtime_unix,
            is_profile_settings: c.is_profile_settings(),
        })
        .collect();
    vault_slots.sort_by(|a, b| {
        a.is_profile_settings
            .cmp(&b.is_profile_settings)
            .then_with(|| b.mtime_unix.cmp(&a.mtime_unix))
    });

    let bdir = backups_dir_of(vault_root);
    let mut total_backups = 0usize;
    let ports = std::array::from_fn(|idx| {
        let target = concrete_ports()
            .into_iter()
            .find(|rt| rt.port_index() == Some(idx))
            .unwrap_or(RuntimeTarget::Larp);
        let dialect = SaveDialect::for_runtime(target);
        let save_root = resolve_port_save_root(target, paths.get(target));
        let containers = save_root
            .as_deref()
            .filter(|p| p.is_dir())
            .map(|p| read_port_containers(p, dialect))
            .unwrap_or_default();
        let (latest_title, latest_mtime_unix) = latest_save_summary(&containers);
        let backup_count = list_port_backups(&bdir, target.legacy_kind()).len();
        total_backups += backup_count;
        let in_sync_with_vault =
            is_port_in_sync_with_vault(&containers, &vault, prefs.include_profile_settings);
        PortSaveSummary {
            target,
            dialect,
            save_root,
            container_count: containers.len(),
            latest_title,
            latest_mtime_unix,
            backup_count,
            in_sync_with_vault,
        }
    });

    SaveManagerSnapshot {
        vault_dir: vault_dir_of(vault_root),
        vault_slots,
        vault_latest_title,
        vault_latest_mtime,
        total_backups,
        ports,
    }
}

pub fn pull_port_to_vault(
    rt: RuntimeTarget,
    paths: &UniversalPaths,
    prefs: &SaveManagerPrefs,
) -> Result<Vec<String>, String> {
    let root = resolve_port_save_root(rt, paths.get(rt))
        .ok_or_else(|| format!("{} save folder not found.", rt.short_label()))?;
    pull_port_to_vault_with_roots(rt, &root, prefs, &universal_saves_root())
}

pub fn pull_port_to_vault_with_roots(
    rt: RuntimeTarget,
    port_save_root: &Path,
    prefs: &SaveManagerPrefs,
    vault_root: &Path,
) -> Result<Vec<String>, String> {
    if !prefs.permission(rt).can_read() {
        return Err(format!(
            "Permission denied: {} is set to Isolated — change permission to Pull Only or Read + Write first.",
            rt.short_label()
        ));
    }
    let dialect = SaveDialect::for_runtime(rt);
    let mut containers = read_port_containers(port_save_root, dialect);
    if !prefs.include_profile_settings {
        containers.retain(|c| !c.is_profile_settings());
    }
    if containers.is_empty() {
        return Err(format!(
            "No readable {} ({}) save containers found in {}.",
            rt.short_label(),
            dialect.label(),
            port_save_root.display()
        ));
    }
    let n = write_vault_containers(vault_root, &containers)?;
    let (latest_title, _) = latest_save_summary(&containers);
    Ok(vec![format!(
        "Pulled {n} save container(s) from {} ({}) into Universal Vault (latest: {}).",
        rt.short_label(),
        dialect.label(),
        latest_title.unwrap_or_else(|| "OK".into())
    )])
}

pub fn push_vault_to_port(
    rt: RuntimeTarget,
    paths: &UniversalPaths,
    prefs: &SaveManagerPrefs,
) -> Result<Vec<String>, String> {
    let root = resolve_port_save_root(rt, paths.get(rt))
        .ok_or_else(|| format!("{} folder is not set — browse it on Home first.", rt.short_label()))?;
    push_vault_to_port_with_roots(rt, &root, prefs, &universal_saves_root())
}

pub fn push_vault_to_port_with_roots(
    rt: RuntimeTarget,
    port_save_root: &Path,
    prefs: &SaveManagerPrefs,
    vault_root: &Path,
) -> Result<Vec<String>, String> {
    if !prefs.permission(rt).can_write() {
        return Err(format!(
            "Permission denied: {} is set to {} — switch permission to Read + Write to push saves.",
            rt.short_label(),
            prefs.permission(rt).short_label()
        ));
    }
    let vault = read_vault_containers(vault_root);
    if vault.is_empty() {
        return Err("Universal Vault is empty — pull saves from a build first.".into());
    }
    let dialect = SaveDialect::for_runtime(rt);
    let existing = read_port_containers(port_save_root, dialect);
    if is_port_in_sync_with_vault(&existing, &vault, prefs.include_profile_settings) {
        return Ok(vec![format!(
            "{} ({}) is already in sync with the Universal Vault.",
            rt.short_label(),
            dialect.label()
        )]);
    }
    let (written, backup) = write_port_containers(
        port_save_root,
        dialect,
        &vault,
        prefs.include_profile_settings,
        prefs.auto_backup,
        &backups_dir_of(vault_root),
        rt.legacy_kind(),
    )?;
    let mut logs = Vec::new();
    if let Some(bdir) = backup {
        logs.push(format!(
            "Backed up previous {} saves -> {}",
            rt.short_label(),
            bdir.display()
        ));
    }
    logs.push(format!(
        "Pushed & verified {written} save container(s) -> {} ({} format).",
        rt.short_label(),
        dialect.label()
    ));
    Ok(logs)
}

pub fn sync_all_permitted_ports(
    paths: &UniversalPaths,
    prefs: &SaveManagerPrefs,
) -> Result<Vec<String>, String> {
    let mut roots: [Option<PathBuf>; PORT_COUNT] = std::array::from_fn(|_| None);
    for rt in concrete_ports() {
        if let Some(i) = rt.port_index() {
            roots[i] = resolve_port_save_root(rt, paths.get(rt));
        }
    }
    sync_all_permitted_ports_with_roots(&roots, prefs, &universal_saves_root())
}

pub fn sync_all_permitted_ports_with_roots(
    roots: &[Option<PathBuf>; PORT_COUNT],
    prefs: &SaveManagerPrefs,
    vault_root: &Path,
) -> Result<Vec<String>, String> {
    if !prefs.universal_sync_enabled {
        return Err(
            "Universal Save Sync permission is OFF — toggle 'Universal Save Sync (Master Permission)' ON first."
                .into(),
        );
    }

    let mut logs = Vec::new();
    let mut merged: HashMap<String, SaveContainer> = read_vault_containers(vault_root)
        .into_iter()
        .map(|c| (c.hash_hex.clone(), c))
        .collect();

    if let Some(master_rt) = prefs.master_source {
        if !prefs.permission(master_rt).can_read() {
            return Err(format!(
                "Master source {} is set to Isolated — change its permission or set Master Source to Auto.",
                master_rt.short_label()
            ));
        }
        if let Some(Some(mroot)) = master_rt.port_index().map(|i| &roots[i])
            && mroot.is_dir()
        {
            let mc = read_port_containers(mroot, SaveDialect::for_runtime(master_rt));
            for c in mc {
                if prefs.include_profile_settings || !c.is_profile_settings() {
                    merged.insert(c.hash_hex.clone(), c);
                }
            }
            logs.push(format!(
                "Selected Master Source: {} (updated Vault).",
                master_rt.short_label()
            ));
        }
    } else {
        let mut newest_sources = 0usize;
        for rt in concrete_ports() {
            if !prefs.permission(rt).can_read() {
                continue;
            }
            let Some(Some(r)) = rt.port_index().map(|i| &roots[i]) else {
                continue;
            };
            if !r.is_dir() {
                continue;
            }
            let list = read_port_containers(r, SaveDialect::for_runtime(rt));
            let mut updated_any = false;
            for c in list {
                if !prefs.include_profile_settings && c.is_profile_settings() {
                    continue;
                }
                let replace = merged
                    .get(&c.hash_hex)
                    .is_none_or(|prev| c.mtime_unix > prev.mtime_unix);
                if replace {
                    merged.insert(c.hash_hex.clone(), c);
                    updated_any = true;
                }
            }
            if updated_any {
                newest_sources += 1;
                logs.push(format!(
                    "Imported newer saves from {} into Universal Vault.",
                    rt.short_label()
                ));
            }
        }
        if newest_sources == 0 && !merged.is_empty() {
            logs.push("Universal Vault already holds the newest saves across all readable builds.".into());
        }
    }

    if merged.is_empty() {
        return Err("No saves found in any permitted build or Universal Vault.".into());
    }
    let mut final_list: Vec<SaveContainer> = merged.into_values().collect();
    final_list.sort_by(|a, b| a.name.cmp(&b.name));
    write_vault_containers(vault_root, &final_list)?;

    let mut pushed_ports = 0usize;
    for rt in concrete_ports() {
        if !prefs.permission(rt).can_write() {
            continue;
        }
        let Some(Some(dst)) = rt.port_index().map(|i| &roots[i]) else {
            continue;
        };
        let dialect = SaveDialect::for_runtime(rt);
        let existing = read_port_containers(dst, dialect);
        if is_port_in_sync_with_vault(&existing, &final_list, prefs.include_profile_settings) {
            continue;
        }
        let (written, bdir) = write_port_containers(
            dst,
            dialect,
            &final_list,
            prefs.include_profile_settings,
            prefs.auto_backup,
            &backups_dir_of(vault_root),
            rt.legacy_kind(),
        )?;
        if let Some(b) = bdir {
            logs.push(format!("Backup ({}) -> {}", rt.short_label(), b.display()));
        }
        logs.push(format!(
            "Synced {written} container(s) -> {} ({})",
            rt.short_label(),
            dialect.label()
        ));
        pushed_ports += 1;
    }

    if pushed_ports == 0 {
        logs.push("All permitted Read + Write builds are already up to date with Universal Vault.".into());
    }
    Ok(logs)
}

/// Optional zero-touch hook invoked before Play — strictly no-ops unless the user explicitly enabled
/// both `universal_sync_enabled` AND `auto_sync_on_play` AND gave `rt` `FullSync` permission.
pub fn sync_before_play(
    rt: RuntimeTarget,
    paths: &UniversalPaths,
    prefs: &SaveManagerPrefs,
) -> Result<Vec<String>, String> {
    if !prefs.universal_sync_enabled
        || !prefs.auto_sync_on_play
        || !prefs.permission(rt).can_write()
    {
        return Ok(Vec::new());
    }
    let mut roots: [Option<PathBuf>; PORT_COUNT] = std::array::from_fn(|_| None);
    for p in concrete_ports() {
        if let Some(i) = p.port_index() {
            roots[i] = resolve_port_save_root(p, paths.get(p));
        }
    }
    sync_before_play_with_roots(rt, &roots, prefs, &universal_saves_root())
}

pub fn sync_before_play_with_roots(
    rt: RuntimeTarget,
    roots: &[Option<PathBuf>; PORT_COUNT],
    prefs: &SaveManagerPrefs,
    vault_root: &Path,
) -> Result<Vec<String>, String> {
    if !prefs.universal_sync_enabled
        || !prefs.auto_sync_on_play
        || !prefs.permission(rt).can_write()
    {
        return Ok(Vec::new());
    }
    let Some(target_idx) = rt.port_index() else {
        return Ok(Vec::new());
    };
    let Some(target_root) = roots[target_idx].as_deref() else {
        return Ok(Vec::new());
    };

    // Refresh Vault from readable sources (or pinned master_source) first.
    let mut merged: HashMap<String, SaveContainer> = read_vault_containers(vault_root)
        .into_iter()
        .map(|c| (c.hash_hex.clone(), c))
        .collect();
    let sources: Vec<RuntimeTarget> = match prefs.master_source {
        Some(m) if prefs.permission(m).can_read() => vec![m],
        Some(_) => Vec::new(),
        None => concrete_ports()
            .into_iter()
            .filter(|p| prefs.permission(*p).can_read())
            .collect(),
    };
    for src_rt in sources {
        let Some(Some(sroot)) = src_rt.port_index().map(|i| &roots[i]) else {
            continue;
        };
        if !sroot.is_dir() {
            continue;
        }
        for c in read_port_containers(sroot, SaveDialect::for_runtime(src_rt)) {
            if !prefs.include_profile_settings && c.is_profile_settings() {
                continue;
            }
            let replace = prefs.master_source == Some(src_rt)
                || merged
                    .get(&c.hash_hex)
                    .is_none_or(|prev| c.mtime_unix > prev.mtime_unix);
            if replace {
                merged.insert(c.hash_hex.clone(), c);
            }
        }
    }
    if merged.is_empty() {
        return Ok(Vec::new());
    }
    let mut vault_list: Vec<SaveContainer> = merged.into_values().collect();
    vault_list.sort_by(|a, b| a.name.cmp(&b.name));
    let _ = write_vault_containers(vault_root, &vault_list);

    let dialect = SaveDialect::for_runtime(rt);
    let existing = read_port_containers(target_root, dialect);
    if is_port_in_sync_with_vault(&existing, &vault_list, prefs.include_profile_settings) {
        return Ok(Vec::new());
    }
    let (written, backup) = write_port_containers(
        target_root,
        dialect,
        &vault_list,
        prefs.include_profile_settings,
        prefs.auto_backup,
        &backups_dir_of(vault_root),
        rt.legacy_kind(),
    )?;
    let mut out = Vec::new();
    if let Some(b) = backup {
        out.push(format!("Auto-backup ({}) -> {}", rt.short_label(), b.display()));
    }
    out.push(format!(
        "Auto-synced {written} Universal save container(s) -> {} ({}) before launch!",
        rt.short_label(),
        dialect.label()
    ));
    Ok(out)
}

pub fn restore_latest_port_backup(
    rt: RuntimeTarget,
    paths: &UniversalPaths,
    prefs: &SaveManagerPrefs,
) -> Result<Vec<String>, String> {
    let root = resolve_port_save_root(rt, paths.get(rt))
        .ok_or_else(|| format!("{} folder is not set.", rt.short_label()))?;
    restore_latest_port_backup_with_roots(rt, &root, prefs, &universal_saves_root())
}

pub fn restore_latest_port_backup_with_roots(
    rt: RuntimeTarget,
    port_save_root: &Path,
    prefs: &SaveManagerPrefs,
    vault_root: &Path,
) -> Result<Vec<String>, String> {
    if !prefs.permission(rt).can_write() {
        return Err(format!(
            "Permission denied: {} is set to {} — switch to Read + Write to restore backup.",
            rt.short_label(),
            prefs.permission(rt).short_label()
        ));
    }
    let backups = list_port_backups(&backups_dir_of(vault_root), rt.legacy_kind());
    let Some(latest) = backups.into_iter().next() else {
        return Err(format!("No rollback backups found for {}.", rt.short_label()));
    };
    if port_save_root.is_dir() {
        let _ = fs::remove_dir_all(port_save_root);
    }
    copy_dir_recursive(&latest, port_save_root)?;
    let name = latest
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("backup");
    Ok(vec![format!(
        "Restored {} saves from rollback snapshot '{name}'.",
        rt.short_label()
    )])
}

/// Formats a Unix epoch timestamp as `YYYY-MM-DD HH:MM` (UTC) without pulling in extra crates.
pub fn format_unix_timestamp(secs: u64) -> String {
    if secs == 0 {
        return "—".into();
    }
    let days = (secs / 86_400) as i64;
    let sod = secs % 86_400;
    let hh = sod / 3_600;
    let mm = (sod % 3_600) / 60;
    // Howard Hinnant civil-from-days algorithm
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let mut y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    if m <= 2 {
        y += 1;
    }
    format!("{y:04}-{m:02}-{d:02} {hh:02}:{mm:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_fake_header(title: &str) -> Vec<u8> {
        let mut h = vec![0u8; 296];
        h[0] = 6;
        let mut off = 36usize;
        for u in title.encode_utf16() {
            if off + 1 >= h.len() {
                break;
            }
            let b = u.to_le_bytes();
            h[off] = b[0];
            h[off + 1] = b[1];
            off += 2;
        }
        h
    }

    fn make_sample_container(name: &str, hash: &str, title: &str, data: &[u8], mtime: u64) -> SaveContainer {
        SaveContainer {
            name: name.into(),
            display_name: name.into(),
            hash_hex: hash.into(),
            header_title: title.into(),
            mtime_unix: mtime,
            blobs: vec![
                (BLOB_DATA.into(), data.to_vec()),
                (BLOB_HEADER.into(), make_fake_header(title)),
            ],
        }
    }

    #[test]
    fn larp_to_cnf_and_cnf_to_larp_roundtrip_preserves_exact_bytes_titles_and_timestamps() {
        let tmp = std::env::temp_dir().join(format!("m0_savemgr_rt_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        let larp1 = tmp.join("larp1");
        let cnf = tmp.join("cnf");
        let larp2 = tmp.join("larp2");
        let vault = tmp.join("vault_root");

        let autosave = make_sample_container(
            "SARC0015",
            "f3ad35e1a05a7da0",
            "(Autosave) Behind on Payments",
            b"GTA6_SAVE_PAYLOAD_AUTOSAVE_123456",
            1_798_800_000,
        );
        let profile = make_sample_container(
            "SettingsProfileSettings",
            "0b4e25fca06268d0",
            "Profile Settings",
            b"GTA6_PROFILE_SETTINGS_BYTES",
            1_798_700_000,
        );
        write_port_containers(
            &larp1,
            SaveDialect::Larp,
            &[autosave.clone(), profile.clone()],
            true,
            false,
            &backups_dir_of(&vault),
            "larp",
        )
        .unwrap();

        let prefs = SaveManagerPrefs::default();
        pull_port_to_vault_with_roots(RuntimeTarget::Larp, &larp1, &prefs, &vault).unwrap();
        push_vault_to_port_with_roots(RuntimeTarget::Cnf, &cnf, &prefs, &vault).unwrap();

        // Verify exact CNF on-disk binary structure
        let cnf_ver = cnf.join("f3ad35e1a05a7da0").join("v1");
        assert!(cnf_ver.is_dir());
        assert!(!cnf_ver.join("blobs").exists(), "CNF must NOT emit a separate blobs file");
        assert_eq!(fs::metadata(cnf_ver.join("0")).unwrap().len(), 296);
        assert_eq!(
            fs::read(cnf_ver.join("1")).unwrap(),
            b"GTA6_SAVE_PAYLOAD_AUTOSAVE_123456"
        );
        let cnf_m = fs::read(cnf_ver.join("manifest")).unwrap();
        let larp_m = fs::read(larp1.join("SARC0015~f3ad35e1a05a7da0").join("v1").join("manifest")).unwrap();
        assert_eq!(cnf_m.len(), larp_m.len() + 4);

        // Round-trip back from CNF -> fresh Larp dir
        let vault2 = tmp.join("vault_root2");
        pull_port_to_vault_with_roots(RuntimeTarget::Cnf, &cnf, &prefs, &vault2).unwrap();
        push_vault_to_port_with_roots(RuntimeTarget::Vodka, &larp2, &prefs, &vault2).unwrap();

        let read_back = read_port_containers(&larp2, SaveDialect::Larp);
        assert_eq!(read_back.len(), 2);
        let got_auto = read_back.iter().find(|c| c.hash_hex == "f3ad35e1a05a7da0").unwrap();
        assert_eq!(got_auto.header_title, "(Autosave) Behind on Payments");
        assert_eq!(got_auto.content_fingerprint(), autosave.content_fingerprint());
        assert_eq!(got_auto.mtime_unix, autosave.mtime_unix);
        assert!(larp2.join("SARC0015~f3ad35e1a05a7da0").join("v1").join("blobs").is_file());

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn permissions_block_isolated_and_readonly_writes_and_enforce_master_opt_in() {
        let tmp = std::env::temp_dir().join(format!("m0_savemgr_perm_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        let src = tmp.join("vodka");
        let dst_ro = tmp.join("larp");
        let dst_iso = tmp.join("cnf");
        let vault = tmp.join("vault");

        let s1 = make_sample_container("SARC0001", "f3a9b5e1a0576e49", "Feng Shui", b"DATA_1", 1_798_800_100);
        let prof = make_sample_container("SettingsProfileSettings", "0b4e25fca06268d0", "Profile Settings", b"PROF_1", 1_798_800_100);
        write_port_containers(&src, SaveDialect::Larp, &[s1, prof], true, false, &backups_dir_of(&vault), "vodka").unwrap();

        let mut prefs = SaveManagerPrefs::default();
        assert!(!prefs.universal_sync_enabled);
        assert!(!prefs.auto_sync_on_play);

        let mut roots: [Option<PathBuf>; PORT_COUNT] = std::array::from_fn(|_| None);
        roots[RuntimeTarget::Vodka.port_index().unwrap()] = Some(src.clone());
        roots[RuntimeTarget::Larp.port_index().unwrap()] = Some(dst_ro.clone());
        roots[RuntimeTarget::Cnf.port_index().unwrap()] = Some(dst_iso.clone());

        // Master permission OFF -> sync_all errors cleanly and sync_before_play is a strict no-op
        assert!(sync_all_permitted_ports_with_roots(&roots, &prefs, &vault).is_err());
        assert!(sync_before_play_with_roots(RuntimeTarget::Cnf, &roots, &prefs, &vault).unwrap().is_empty());

        // Isolated blocks pull AND push
        prefs.set_permission(RuntimeTarget::Vodka, PortSavePermission::Isolated);
        assert!(pull_port_to_vault_with_roots(RuntimeTarget::Vodka, &src, &prefs, &vault).is_err());
        prefs.set_permission(RuntimeTarget::Vodka, PortSavePermission::FullSync);

        // include_profile_settings = false excludes profile settings on pull
        prefs.include_profile_settings = false;
        pull_port_to_vault_with_roots(RuntimeTarget::Vodka, &src, &prefs, &vault).unwrap();
        let vlist = read_vault_containers(&vault);
        assert_eq!(vlist.len(), 1);
        assert_eq!(vlist[0].name, "SARC0001");

        // ReadOnly allows pull but refuses push
        prefs.set_permission(RuntimeTarget::Larp, PortSavePermission::ReadOnly);
        assert!(push_vault_to_port_with_roots(RuntimeTarget::Larp, &dst_ro, &prefs, &vault).is_err());
        assert!(!dst_ro.exists());

        // Isolated excluded during sync_all_permitted_ports even with master ON
        prefs.universal_sync_enabled = true;
        prefs.set_permission(RuntimeTarget::Cnf, PortSavePermission::Isolated);
        let _ = sync_all_permitted_ports_with_roots(&roots, &prefs, &vault).unwrap();
        assert!(!dst_ro.exists());
        assert!(!dst_iso.exists());

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn auto_backup_and_restore_recovers_previous_saves() {
        let tmp = std::env::temp_dir().join(format!("m0_savemgr_bak_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        let target = tmp.join("cnf_target");
        let vault = tmp.join("vault");

        let orig = make_sample_container("SARC0015", "f3ad35e1a05a7da0", "Old Save", b"ORIGINAL_BYTES", 1_798_000_000);
        let newer = make_sample_container("SARC0015", "f3ad35e1a05a7da0", "New Save", b"NEW_OVERWRITE_BYTES", 1_798_900_000);
        write_port_containers(&target, SaveDialect::Cnf, &[orig], true, false, &backups_dir_of(&vault), "cnf").unwrap();
        write_vault_containers(&vault, &[newer]).unwrap();

        let prefs = SaveManagerPrefs::default();
        push_vault_to_port_with_roots(RuntimeTarget::Cnf, &target, &prefs, &vault).unwrap();
        let after_push = read_port_containers(&target, SaveDialect::Cnf);
        assert_eq!(after_push[0].header_title, "New Save");

        restore_latest_port_backup_with_roots(RuntimeTarget::Cnf, &target, &prefs, &vault).unwrap();
        let after_restore = read_port_containers(&target, SaveDialect::Cnf);
        assert_eq!(after_restore[0].header_title, "Old Save");
        let data_blob = after_restore[0].blobs.iter().find(|(n, _)| n == BLOB_DATA).unwrap();
        assert_eq!(data_blob.1, b"ORIGINAL_BYTES");

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn prefs_ini_roundtrip_preserves_all_permissions_and_master_source() {
        let tmp = std::env::temp_dir().join(format!("m0_savemgr_ini_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        let mut prefs = SaveManagerPrefs::default();
        prefs.universal_sync_enabled = true;
        prefs.auto_sync_on_play = true;
        prefs.auto_backup = false;
        prefs.include_profile_settings = false;
        prefs.master_source = Some(RuntimeTarget::Vodka);
        prefs.set_permission(RuntimeTarget::Cnf, PortSavePermission::ReadOnly);
        prefs.set_permission(RuntimeTarget::Lmb, PortSavePermission::Isolated);
        prefs.save_to_dir(&tmp).unwrap();

        let loaded = SaveManagerPrefs::load_from_dir(&tmp);
        assert_eq!(loaded, prefs);
        assert_eq!(format_unix_timestamp(0), "—");
        assert!(format_unix_timestamp(1_798_800_000).starts_with("2027-01-01 "));

        let _ = fs::remove_dir_all(&tmp);
    }
}
