//! Read-only declarative mod compatibility & conflict scanner (pure Rust, zero DLL loading).
//!
//! Scans `<GameRoot>\mods\`, `<GameRoot>\plugins\`, and `<Larp>\mods\` for filenames only,
//! flagging known duplicate/conflicting plugins, missing runtime prerequisites, and overlaps
//! with M0's built-in Protagonist Swap, Iron Man Mode, and hotkeys.
//!
//! Inspired by declarative mod-compatibility architectures (such as `larp-modman`, GPL-3.0);
//! implemented 100% originally with zero external code copied and zero dynamic loading.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

/// Known conflicting pair of mod plugin filenames (case-insensitive basenames).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModConflict {
    pub a: String,
    pub b: String,
    pub reason: &'static str,
}

/// A detected plugin whose required host/core library appears missing from scanned folders.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModMissingDep {
    pub plugin: String,
    pub requires: &'static str,
    pub note: &'static str,
}

/// Non-fatal overlap or compatibility notice (e.g., M0 built-in overlap or hotkey clash).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModNotice {
    pub plugin: String,
    pub note: &'static str,
}

/// Aggregated read-only compatibility report over installed `.asi` / `.dll` / `.luau` files.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ModCompatReport {
    pub scanned_dirs: usize,
    pub total_plugins: usize,
    pub conflicts: Vec<ModConflict>,
    pub missing_deps: Vec<ModMissingDep>,
    pub notices: Vec<ModNotice>,
}

impl ModCompatReport {
    /// Short uppercase status badge suitable for M0 Trainer's status row.
    pub fn short_badge(&self) -> String {
        if !self.conflicts.is_empty() {
            format!("CONFLICT ({})", self.conflicts.len())
        } else if !self.missing_deps.is_empty() {
            format!("MISSING ({})", self.missing_deps.len())
        } else if !self.notices.is_empty() {
            format!("WARN ({})", self.notices.len())
        } else {
            format!("CLEAN ({})", self.total_plugins)
        }
    }

    pub fn is_clean(&self) -> bool {
        self.conflicts.is_empty() && self.missing_deps.is_empty()
    }

    /// Concise single-line human summary suitable for tooltips and diagnostics logs.
    pub fn summary_line(&self) -> String {
        if let Some(c) = self.conflicts.first() {
            return format!("Conflict: {} vs {} ({})", c.a, c.b, c.reason);
        }
        if let Some(m) = self.missing_deps.first() {
            return format!("Missing dep: {} needs {} ({})", m.plugin, m.requires, m.note);
        }
        if let Some(n) = self.notices.first() {
            return format!("{}: {}", n.plugin, n.note);
        }
        if self.total_plugins == 0 {
            "No external .asi/.dll/.luau plugins detected in mods/ or plugins/.".into()
        } else {
            format!(
                "{} plugin file(s) scanned across {} folder(s) — zero known conflicts.",
                self.total_plugins, self.scanned_dirs
            )
        }
    }
}

const CONFLICT_PAIRS: &[(&str, &str, &str)] = &[
    (
        "enhancedgore.asi",
        "enhancegore.dll",
        "duplicate gore mods — keep only one",
    ),
    (
        "phonemod.asi",
        "phonemod-v7.dll",
        "duplicate PandaMart phone mods — keep only one",
    ),
    (
        "wallpapersexpanded.asi",
        "vise-wallpaper.asi",
        "duplicate wallpaper mods — keep only one",
    ),
    (
        "ow_radio.asi",
        "vi_radio_allstations.asi",
        "duplicate custom radio mods",
    ),
    (
        "ow_radio.dll",
        "vi_radio_allstations.asi",
        "duplicate custom radio mods",
    ),
];

const REQUIRED_DEPS: &[(&str, &str, &str)] = &[
    ("sixm_host.dll", "sixm.dll", "FasterMP host runtime"),
    ("enhancedtriggers.asi", "vicehook.dll", "Enhanced Triggers hook"),
    ("vicenet.asi", "vise_core.dll", "VISE core runtime"),
    ("extendedshops.asi", "vise_core.dll", "VISE core runtime"),
    ("phonemod.asi", "vise_core.dll", "VISE core runtime"),
    ("vi_radio.asi", "vise_core.dll", "VISE core runtime"),
    ("leonidaexchange.asi", "vise_core.dll", "VISE core runtime"),
    ("phone-kit.asi", "vise_core.dll", "VISE core runtime"),
];

const M0_NOTICES: &[(&str, &str)] = &[
    (
        "protagonist-swap.dll",
        "overlaps M0 built-in Protagonist Swap — remove standalone DLL",
    ),
    (
        "vironman.asi",
        "closed-source flight plugin; avoid enabling M0 Iron Man Flight at the same time",
    ),
    (
        "kerosene.asi",
        "uses F4 hotkey (same default as M0 Trainer)",
    ),
    (
        "truekeys.dll",
        "external keyboard/mouse input hook detected",
    ),
    (
        "truekeys.asi",
        "external keyboard/mouse input hook detected",
    ),
    (
        "truekey.dll",
        "external keyboard/mouse input hook detected",
    ),
    (
        "truekey.asi",
        "external keyboard/mouse input hook detected",
    ),
    (
        "native_input.dll",
        "JF PC Native Controls input hook detected",
    ),
];

/// Returns `true` when `name` is a recognized plugin/script file extension we inspect.
fn is_plugin_filename(name_low: &str) -> bool {
    name_low.ends_with(".asi") || name_low.ends_with(".dll") || name_low.ends_with(".luau")
}

/// Pure analyzer operating strictly on normalized plugin basenames (never touches the filesystem).
pub fn analyze_installed_mod_files(files: &[String], scanned_dirs: usize) -> ModCompatReport {
    let mut present: BTreeSet<String> = BTreeSet::new();
    for raw in files {
        let base = raw
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or(raw)
            .trim()
            .to_ascii_lowercase();
        if !base.is_empty() && is_plugin_filename(&base) {
            present.insert(base);
        }
    }

    let mut conflicts = Vec::new();
    for &(a, b, reason) in CONFLICT_PAIRS {
        if present.contains(a) && present.contains(b) {
            conflicts.push(ModConflict {
                a: a.to_owned(),
                b: b.to_owned(),
                reason,
            });
        }
    }

    let mut missing_deps = Vec::new();
    for &(plugin, req, note) in REQUIRED_DEPS {
        if present.contains(plugin) && !present.contains(req) {
            missing_deps.push(ModMissingDep {
                plugin: plugin.to_owned(),
                requires: req,
                note,
            });
        }
    }

    let mut notices = Vec::new();
    for &(plugin, note) in M0_NOTICES {
        if present.contains(plugin) {
            notices.push(ModNotice {
                plugin: plugin.to_owned(),
                note,
            });
        }
    }

    ModCompatReport {
        scanned_dirs,
        total_plugins: present.len(),
        conflicts,
        missing_deps,
        notices,
    }
}

/// Candidate mod/plugin directories relative to the running executable and `stuff_dir`.
pub fn candidate_mod_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Ok(exe) = std::env::current_exe()
        && let Some(exe_dir) = exe.parent()
    {
        dirs.push(exe_dir.join("mods"));
        dirs.push(exe_dir.join("plugins"));
        if let Some(parent) = exe_dir.parent() {
            dirs.push(parent.join("mods"));
            dirs.push(parent.join("plugins"));
        }
    }
    let stuff = crate::config::resolve_stuff_dir();
    if let Some(larp_dir) = stuff.parent().and_then(|p| p.parent()) {
        dirs.push(larp_dir.join("mods"));
        dirs.push(larp_dir.join("plugins"));
        if let Some(game_root) = larp_dir.parent() {
            dirs.push(game_root.join("mods"));
            dirs.push(game_root.join("plugins"));
        }
    }
    let mut unique = Vec::new();
    for d in dirs {
        if d.is_dir() && !unique.contains(&d) {
            unique.push(d);
        }
    }
    unique
}

/// Scans an explicit list of directories (read-only filename listing, max depth 2).
pub fn scan_mod_dirs(dirs: &[PathBuf]) -> ModCompatReport {
    let mut names = Vec::new();
    let mut scanned = 0usize;
    for dir in dirs {
        let Ok(rd) = std::fs::read_dir(dir) else {
            continue;
        };
        scanned += 1;
        for entry in rd.flatten() {
            let p = entry.path();
            if p.is_file() {
                if let Some(n) = p.file_name().and_then(|s| s.to_str()) {
                    names.push(n.to_owned());
                }
            } else if p.is_dir()
                && let Ok(sub_rd) = std::fs::read_dir(&p)
            {
                for sub in sub_rd.flatten() {
                    let sp = sub.path();
                    if sp.is_file()
                        && let Some(n) = sp.file_name().and_then(|s| s.to_str())
                    {
                        names.push(n.to_owned());
                    }
                }
            }
        }
    }
    analyze_installed_mod_files(&names, scanned)
}

static REPORT_CACHE: OnceLock<Mutex<Option<ModCompatReport>>> = OnceLock::new();

fn cache_slot() -> &'static Mutex<Option<ModCompatReport>> {
    REPORT_CACHE.get_or_init(|| Mutex::new(None))
}

/// Clears the cached mod compatibility scan so the next UI read rescans disk.
pub fn invalidate_mod_compat_cache() {
    if let Ok(mut g) = cache_slot().lock() {
        *g = None;
    }
}

/// Returns the cached read-only mod compatibility report (scans disk once until invalidated).
pub fn scan_installed_mods_cached() -> ModCompatReport {
    if let Ok(g) = cache_slot().lock()
        && let Some(rep) = g.as_ref()
    {
        return rep.clone();
    }
    let dirs = candidate_mod_dirs();
    let rep = scan_mod_dirs(&dirs);
    if let Ok(mut g) = cache_slot().lock() {
        *g = Some(rep.clone());
    }
    rep
}

/// Helper used by diagnostics to inspect a single game directory directly.
pub fn scan_game_root(game_root: &Path) -> ModCompatReport {
    let dirs: Vec<PathBuf> = [game_root.join("mods"), game_root.join("plugins")]
        .into_iter()
        .filter(|d| d.is_dir())
        .collect();
    scan_mod_dirs(&dirs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clean_empty_and_non_plugin_files_report_clean() {
        let rep = analyze_installed_mod_files(
            &["readme.txt".into(), "notes.md".into(), "custom.ini".into()],
            1,
        );
        assert!(rep.is_clean());
        assert_eq!(rep.total_plugins, 0);
        assert_eq!(rep.short_badge(), "CLEAN (0)");
    }

    #[test]
    fn detects_conflicts_missing_deps_and_m0_notices() {
        let files = vec![
            "EnhancedGore.ASI".into(),
            "sub/enhancegore.dll".into(),
            "vicenet.asi".into(),
            "protagonist-swap.dll".into(),
            "VIronMan.asi".into(),
            "kerosene.asi".into(),
        ];
        let rep = analyze_installed_mod_files(&files, 2);
        assert!(!rep.is_clean());
        assert_eq!(rep.total_plugins, 6);
        assert_eq!(rep.conflicts.len(), 1);
        assert_eq!(rep.conflicts[0].a, "enhancedgore.asi");
        assert_eq!(rep.conflicts[0].b, "enhancegore.dll");
        assert_eq!(rep.missing_deps.len(), 1);
        assert_eq!(rep.missing_deps[0].plugin, "vicenet.asi");
        assert_eq!(rep.missing_deps[0].requires, "vise_core.dll");
        assert_eq!(rep.notices.len(), 3);
        assert_eq!(rep.short_badge(), "CONFLICT (1)");
        assert!(rep.summary_line().contains("enhancedgore.asi"));
    }

    #[test]
    fn missing_dep_clears_when_core_runtime_is_present() {
        let files = vec!["vicenet.asi".into(), "vise_core.dll".into()];
        let rep = analyze_installed_mod_files(&files, 1);
        assert!(rep.is_clean());
        assert_eq!(rep.short_badge(), "CLEAN (2)");
    }

    #[test]
    fn scan_game_root_reads_nested_mod_folders() {
        let tmp = std::env::temp_dir().join(format!("m0_mod_compat_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let nested = tmp.join("mods").join("gore");
        let plugins = tmp.join("plugins");
        std::fs::create_dir_all(&nested).unwrap();
        std::fs::create_dir_all(&plugins).unwrap();
        std::fs::write(nested.join("enhancedgore.asi"), b"").unwrap();
        std::fs::write(plugins.join("enhancegore.dll"), b"").unwrap();

        let rep = scan_game_root(&tmp);
        assert_eq!(rep.scanned_dirs, 2);
        assert_eq!(rep.conflicts.len(), 1);
        assert_eq!(rep.short_badge(), "CONFLICT (1)");

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
