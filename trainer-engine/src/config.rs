use std::path::{Path, PathBuf};
use std::sync::OnceLock;

static STUFF_DIR: OnceLock<PathBuf> = OnceLock::new();

pub fn set_stuff_dir(dir: PathBuf) {
    let _ = STUFF_DIR.set(dir);
}

pub fn resolve_stuff_dir() -> PathBuf {
    if let Some(d) = STUFF_DIR.get() {
        return d.clone();
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(parent) = exe.parent()
    {
        let root = if parent
            .file_name()
            .is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case("bin"))
        {
            parent.parent().unwrap_or(parent)
        } else {
            parent
        };
        return root.join("M0ModMenu").join("trainer");
    }
    PathBuf::from("M0ModMenu").join("trainer")
}

/// Shared cross-port persistent personal garage directory (`%LOCALAPPDATA%\M0ModMenu\garage\`).
/// Survives game restarts, port upgrades (`v2.5.0` -> `v2.6.0`), switching between VIctory Bogdy /
/// VODKA / Larp / Trainer-Only, and standalone cache cleanups!
pub fn resolve_shared_garage_dir() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .filter(|v| !v.is_empty())
        .map(|base| PathBuf::from(base).join("M0ModMenu").join("garage"))
}

/// Legacy Trainer-Only standalone trainer folder (`%LOCALAPPDATA%\M0ModMenu\standalone\trainer\`),
/// checked during garage migration so previously registered rides carry over automatically.
pub fn resolve_standalone_trainer_dir() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .filter(|v| !v.is_empty())
        .map(|base| {
            PathBuf::from(base)
                .join("M0ModMenu")
                .join("standalone")
                .join("trainer")
        })
}

/// Minimal stub satisfying `trainer.rs`'s unused theme helpers without pulling Menyoo UI config.
#[derive(Clone, Debug, Default)]
pub struct MenyooConfig {
    pub gradients: bool,
    pub rainbow_mode: bool,
    pub thin_line_over_footer: bool,
    pub titlebox: [u8; 4],
    pub bg: [u8; 4],
    pub titletext: [u8; 4],
    pub optiontext: [u8; 4],
    pub selectedtext: [u8; 4],
    pub optionbreaks: [u8; 4],
    pub optioncount: [u8; 4],
    pub selectionhi: [u8; 4],
    pub accent: [u8; 4],
    pub font_title: u8,
    pub font_options: u8,
    pub font_selection: u8,
    pub font_breaks: u8,
    pub category_banners: bool,
}

impl MenyooConfig {
    pub fn load(_dir: &Path) -> Self {
        Self::default()
    }

    pub fn save(&self, dir: &Path) -> std::io::Result<PathBuf> {
        std::fs::create_dir_all(dir)?;
        let p = dir.join("menyooConfig.ini");
        std::fs::write(&p, "")?;
        Ok(p)
    }
}
