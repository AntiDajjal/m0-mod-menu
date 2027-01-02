//! Pure UI state, hit-testing geometry, download telemetry, and activity log model for the
//! Vice Glass Desktop Setup Launcher (`M0-Mod-Menu-Larp.exe`).

use std::path::PathBuf;
use std::time::Instant;

use m0_mod_menu::animator::damp;
use m0_mod_menu::config::{BoostConfig, HardwareProfile, Language};
use m0_mod_menu::updater::UpdateState;

use crate::ops;
use crate::universal_ops::{
    self, GraphicsSubTab, LegacyArtifact, RuntimeTarget, SettingId, Top5Preset, TuningSubTab,
    UniversalPaths,
};

/// Logical DIP dimensions (`900x620` legacy glass layout, scaled crisply for 100%–200% DPI).
pub const BASE_W: i32 = 900;
pub const BASE_H: i32 = 620;
pub const TOPBAR_H: i32 = 44;
pub const SIDEBAR_W: i32 = 176;
pub const CONTENT_X: i32 = SIDEBAR_W;
pub const CONTENT_W: i32 = BASE_W - SIDEBAR_W;
pub const DRAWER_MAX_H: i32 = 220;

/// M0 Universal Launcher — Responsive 4-Zone Desktop Shell logical DIP dimensions.
pub const UNI_W: i32 = 1200;
pub const UNI_H: i32 = 740;
pub const UNI_MIN_W: i32 = 1040;
pub const UNI_MIN_H: i32 = 640;
pub const UNI_TOP_H: i32 = 54;
pub const UNI_RAIL_W: i32 = 68;
pub const UNI_INSPECT_W: i32 = 276;
pub const UNI_DOCK_H: i32 = 64;
/// Global setting search native EDIT box anchor in the Universal Top Command Bar.
pub const UNI_SEARCH_X: i32 = 548;
pub const UNI_SEARCH_Y: i32 = 14;
pub const UNI_SEARCH_W: i32 = 216;
pub const UNI_SEARCH_H: i32 = 26;

/// Native path input box placement (in logical DIP coordinates, visible on Dashboard tab only).
pub const PATH_EDIT_X: i32 = CONTENT_X + 40;
pub const PATH_EDIT_Y: i32 = 264;
pub const PATH_EDIT_W: i32 = CONTENT_W - 234;
pub const PATH_EDIT_H: i32 = 26;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum LauncherTheme {
    ObsidianBlue = 0,
    MonsterPlush = 1,
    ViceGlass = 2,
    #[default]
    CyberViolet = 3,
}

impl LauncherTheme {
    pub const fn ini_val(self) -> &'static str {
        match self {
            Self::ObsidianBlue => "obsidian",
            Self::MonsterPlush => "plush",
            Self::ViceGlass => "vice",
            Self::CyberViolet => "cyber",
        }
    }

    pub fn from_name(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "obsidian" | "obsidian-blue" | "obsidian_blue" | "blue" => Self::ObsidianBlue,
            "plush" | "monster-plush" | "monster_plush" | "monster" => Self::MonsterPlush,
            "vice" | "vice-glass" | "vice_glass" | "neon" | "classic" => Self::ViceGlass,
            "cyber" | "cyber-violet" | "cyber_violet" | "violet" | "amethyst" => Self::CyberViolet,
            _ => Self::CyberViolet,
        }
    }

    pub const fn display_name(self) -> &'static str {
        match self {
            Self::ObsidianBlue => "Obsidian Blue",
            Self::MonsterPlush => "Monster Plush",
            Self::ViceGlass => "Vice Glass",
            Self::CyberViolet => "Cyber Violet",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppEdition {
    /// `M0-Universal-Launcher.exe` — Unified v3.0 Universal Launcher consolidating Larp, VODKA,
    /// Victory/Bogdy (AMD & NVIDIA), LarpMoreBetter (LMB), and Trainer-Only into one binary.
    Universal,
    /// `M0-Mod-Menu-Larp.exe` — Full Larp Edition (Booster + Picture Studio + Trainer + Injector).
    LarpSetup,
    /// `M0-Vodka-Booster.exe` — Dedicated VODKA Edition (`skuza-oss/vodka`: root `vodka.exe`, `mods\`, `launcher-config.json`, VODKA `settings.ini`).
    VodkaBooster,
    /// `M0-VictoryBogdy-NVIDIA.exe` — Dedicated NVIDIA-oriented VIctory Bogdy Edition (`victory-amd.exe`, Streamline Crash Shield, Direct Play, `ENV_AMD.ps1` NVIDIA tuning, `nvprofile` heap fix).
    VictoryBogdyNvidia,
    /// `M0-LarpMoreBetter-Launcher.exe` — Dedicated `larp-more-better v0.8.1` Edition (`larp-launcher.exe`, `lmb.toml`, Beer RR + Crisp RT, LMB-native `mods\M0ModMenu.dll`).
    LarpMoreBetter,
    /// `M0-Trainer-Only.exe` — Universal GTA VI Trainer & Picture Settings Injector for Darner, Victory, Foxhunter, Vodka, Larp, Clancy & all PC ports.
    TrainerOnly,
}

impl AppEdition {
    #[inline]
    pub const fn is_universal(self) -> bool {
        matches!(self, Self::Universal)
    }

    #[inline]
    pub const fn is_standalone_only(self) -> bool {
        matches!(self, Self::TrainerOnly)
    }

    #[inline]
    pub const fn is_vodka(self) -> bool {
        matches!(self, Self::VodkaBooster)
    }

    #[inline]
    pub const fn is_bogdy(self) -> bool {
        matches!(self, Self::VictoryBogdyNvidia)
    }

    #[inline]
    pub const fn is_lmb(self) -> bool {
        matches!(self, Self::LarpMoreBetter)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavTab {
    Dashboard = 0,
    Presets = 1,
    Standalone = 2,
    Keybinds = 3,
    Settings = 4,
}

/// 6-item Slim Left Icon Rail navigation for M0 Universal Launcher v4.2.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UniversalTab {
    Home = 0,
    Graphics = 1,
    Tuning = 2,
    Saves = 3,
    Keybinds = 4,
    Settings = 5,
}

impl UniversalTab {
    pub const ALL: [UniversalTab; 6] = [
        Self::Home,
        Self::Graphics,
        Self::Tuning,
        Self::Saves,
        Self::Keybinds,
        Self::Settings,
    ];

    pub const fn short_label(self) -> &'static str {
        match self {
            Self::Home => "Home",
            Self::Graphics => "Graphics",
            Self::Tuning => "Tuning",
            Self::Saves => "Saves",
            Self::Keybinds => "Binds",
            Self::Settings => "Settings",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogSeverity {
    Info,
    Success,
    Warn,
    Error,
}

#[derive(Clone, Debug)]
pub struct LogEntry {
    pub stamp: String,
    pub severity: LogSeverity,
    pub text: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UiRect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl UiRect {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }

    #[inline]
    pub fn contains(&self, px: i32, py: i32) -> bool {
        px >= self.x && px < self.x + self.w && py >= self.y && py < self.y + self.h
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HitId {
    None,
    TitleDrag,
    BtnMinimize,
    BtnMaximize,
    BtnClose,
    BtnUpdatePill,
    NavDashboard,
    NavPresets,
    NavStandalone,
    NavKeybinds,
    NavSettings,
    PresetCard(ops::PresetChoice),
    BtnJoinDiscord,
    BtnSupportCreator,
    BtnActivityLog,
    BtnBrowse,
    BtnPresetPrev,
    BtnPresetName,
    BtnPresetNext,
    BtnPresetApply,
    PresetQuickAuto,
    PresetQuickVisuals,
    PresetQuickBalanced,
    PresetQuickPerf,
    BtnLaunchX,
    BtnLaunchS,
    BtnInstallPrimary,
    BtnDlss5,
    BtnInstallFsr,
    BtnInstallAmdnr,
    BtnOpenAmdlss5,
    BtnOpenNeuralHub,
    BtnBogdyToggleShield,
    BtnBogdyNvProfile,
    BtnBogdyPatchEnv,
    BtnBogdyOpenCache,
    BtnBogdyToggleRt,
    BtnBogdyToggleSkipIntro,
    BtnBogdyToggleDualSense,
    BtnBogdyBridgeDlssNr,
    BtnLmbToggleRrRaw,
    BtnLmbCycleFg,
    BtnLmbNvProfile,
    BtnLmbOpenCache,
    KeyCardMenu,
    KeyCardTrainer,
    KeyCardWaypoint,
    PadCardMenu,
    PadCardTrainer,
    PadCardWaypoint,
    BtnSaveKeys,
    LangEnglish,
    LangTurkish,
    LangChinese,
    ThemeObsidian,
    ThemeMonsterPlush,
    ThemeViceGlass,
    ThemeCyberViolet,
    ToggleModMenuOnly,
    ToggleAutoUpdate,
    ToggleAutoInstall,
    ToggleCloseOnPlay,
    TogglePurge,
    BtnSafeLaunch,
    BtnDangerUninstall,
    ModalBackdrop,
    ModalCancelUninstall,
    ModalConfirmUninstall,
    ModalConfirmUninstallLauncher,
    DrawerCopyLog,
    DrawerClose,
    BtnScanProcesses,
    ToggleAutoInject,
    ToggleShowAllProcs,
    ProcRow0,
    ProcRow1,
    ProcRow2,
    BtnBrowseCustomDll,
    BtnClearCustomDll,
    BtnExportStandalone,
    BtnInjectNow,
    BtnOpenStandaloneDir,
    BtnCleanStandaloneCache,
    // --- Universal Launcher v3.0 Hit IDs ---
    UniNav(UniversalTab),
    UniRuntime(RuntimeTarget),
    UniPreset(Top5Preset),
    UniGfxSub(GraphicsSubTab),
    UniTuneSub(TuningSubTab),
    UniSettingRow(SettingId),
    UniSettingPrev(SettingId),
    UniSettingNext(SettingId),
    UniSettingToggle(SettingId),
    UniResetInspected,
    UniToggleChangedOnly,
    UniResetSection,
    UniResetStockZeroIntervention,
    UniSearchClear,
    UniProfileCycle,
    UniLangCycle,
    UniDockTarget(u8),
    UniPlayMain,
    UniPlaySplit,
    UniQuickLaunch(u8),
    UniBrowseRuntime(RuntimeTarget),
    UniInstallRuntime(RuntimeTarget),
    UniUninstallRuntime(RuntimeTarget),
    UniUninstallCompleteLauncher,
    UniOneClickFixAll,
    UniRestartAsAdmin,
    UniDismissAdminBanner,
    UniRepairLarpIni,
    UniUndoPreset,
    UniToggleGhViseGuard,
    UniToggleBuildDlss5,
    BtnCnfOpenData,
    BtnCnfAutoLinkGame,
    UniSaveConfig,
    // --- Universal Launcher Round 11: 9-Port Picker, Upstream Updater & Features Hub ---
    UniTogglePortPicker,
    UniCheckPortUpdates,
    UniUpdateActivePort,
    UniOpenPortRepo,
    UniFeatureTab(u8),
    UniInstallFeature(universal_ops::FeatureId),
    // --- Universal Save Manager Hit IDs ---
    UniSaveRefresh,
    UniSaveSyncAll,
    UniSaveOpenVault,
    UniSaveToggleMaster,
    UniSaveToggleAutoPlay,
    UniSaveToggleBackup,
    UniSaveToggleProfile,
    UniSaveCycleMasterSource,
    UniSaveCyclePortPerm(RuntimeTarget),
    UniSavePullFromPort(RuntimeTarget),
    UniSavePushToPort(RuntimeTarget),
    UniSaveRestorePort(RuntimeTarget),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DownloadKind {
    #[default]
    NvidiaDlss5,
    AmdFsr240,
    AmdnrLauncher,
    M0SelfUpdate,
}

#[derive(Clone, Debug, Default)]
pub struct DownloadTelemetry {
    pub active: bool,
    pub kind: DownloadKind,
    pub stage: String,
    pub done_bytes: u64,
    pub total_bytes: u64,
    pub started_at: Option<Instant>,
    pub speed_mbps: f64,
    pub eta_secs: u64,
}

impl DownloadTelemetry {
    pub fn fraction(&self) -> f32 {
        if self.stage.eq_ignore_ascii_case("Extracting")
            || self.stage.eq_ignore_ascii_case("Verifying")
            || self.stage.eq_ignore_ascii_case("Applying")
            || self.stage.eq_ignore_ascii_case("Installing")
        {
            1.0
        } else if self.total_bytes > 0 {
            (self.done_bytes as f64 / self.total_bytes as f64).clamp(0.0, 1.0) as f32
        } else {
            0.0
        }
    }

    pub fn update_progress(&mut self, done: u64, total: u64, stage: String) {
        self.active = true;
        let start = *self.started_at.get_or_insert_with(Instant::now);
        self.done_bytes = done;
        self.total_bytes = total;
        self.stage = stage;
        let elapsed = start.elapsed().as_secs_f64().max(0.1);
        self.speed_mbps = (done as f64 / (1024.0 * 1024.0)) / elapsed;
        if total > done && self.speed_mbps > 0.05 {
            let rem_mb = (total - done) as f64 / (1024.0 * 1024.0);
            self.eta_secs = (rem_mb / self.speed_mbps).ceil().min(999.0) as u64;
        } else {
            self.eta_secs = 0;
        }
    }

    pub fn reset(&mut self) {
        self.active = false;
        self.stage.clear();
        self.done_bytes = 0;
        self.total_bytes = 0;
        self.started_at = None;
        self.speed_mbps = 0.0;
        self.eta_secs = 0;
    }
}

pub struct LauncherState {
    /// Active desktop binary edition (`LarpSetup`, `VodkaBooster`, or `TrainerOnly`).
    pub edition: AppEdition,
    pub hw: HardwareProfile,
    pub active_tab: NavTab,
    pub hover_id: HitId,
    pub pressed_id: HitId,
    pub larp_path_text: String,
    pub path_valid: bool,
    pub already_installed: bool,
    pub optiscaler_detected: Option<String>,
    pub dlss5_ready: bool,
    pub dlss5_update_required: bool,
    pub fsr_latest_ready: bool,
    pub fsr_update_required: bool,
    pub amdnr_launcher_ready: bool,
    pub amdnr_update_required: bool,
    pub amd_nr_backend: m0_mod_menu::amd_support::AmdNeuralBackend,
    // VIctory Bogdy NVIDIA live status fields
    pub bogdy_streamline_shield: bool,
    pub bogdy_nvprofile_ok: Option<bool>,
    pub bogdy_env_patched: bool,
    pub bogdy_cache_dir: String,
    pub bogdy_rt_enabled: bool,
    pub bogdy_rt_prepared: bool,
    pub bogdy_skip_intro: bool,
    pub bogdy_dualsense_on: bool,
    pub bogdy_dlssnr_ready: bool,
    /// Detected VIctory Bogdy engine version string (e.g. `"v3.1.1"` from folder / `config.json`).
    pub bogdy_version: String,
    /// True when detected VIctory Bogdy engine is AMD-only (`build-info.json` `profile == "amd"` or `v3.x+`).
    pub bogdy_amd_only_engine: bool,
    pub lmb_profile: String,
    pub lmb_rr_raw: bool,
    pub lmb_rt_crisp: bool,
    pub lmb_fg_mult: String,
    pub lmb_cache_dir: String,
    pub lmb_nvprofile_ok: Option<bool>,
    pub open_vk: u32,
    pub trainer_vk: u32,
    pub waypoint_vk: u32,
    pub open_pad: u32,
    pub trainer_pad: u32,
    pub waypoint_pad: u32,
    pub pad_kind: m0_mod_menu::gamepad::ControllerKind,
    pub pad_capture_hold: u32,
    pub auto_check_updates: bool,
    pub auto_install_updates: bool,
    pub mod_menu_only: bool,
    pub language: Language,
    pub theme: LauncherTheme,
    pub close_on_play: bool,
    pub recent_crash_note: Option<String>,
    pub purge_on_uninstall: bool,
    pub keys_dirty: bool,
    pub selected_preset: ops::PresetChoice,
    pub preset_dirty: bool,
    /// `0` = idle, `1..=3` = capturing Keyboard (Menu/Trainer/Waypoint),
    /// `4..=6` = capturing Controller/DualShock (Menu/Trainer/Waypoint).
    pub capturing_slot: u8,
    pub last_loaded_dir: Option<PathBuf>,
    pub last_loaded_cfg_mtime: Option<std::time::SystemTime>,
    pub update_state: UpdateState,
    pub self_update_tag: String,
    pub post_update_from: Option<String>,
    pub download: DownloadTelemetry,
    pub log_drawer_open: bool,
    pub log_unread_error: bool,
    pub log_scroll: usize,
    pub logs: Vec<LogEntry>,
    pub confirm_uninstall_open: bool,
    pub confirm_uninstall_launcher_open: bool,
    pub dropzone_hover: bool,
    pub copied_log_until: Option<Instant>,
    /// Temporary launch/action banner shown cleanly in the dashboard footer caption.
    pub status_banner: Option<(String, bool, Instant)>,

    // Universal Standalone Mod Injector state (Larp, Darner, Clancy, Victory & any GTA VI port)
    pub standalone_procs: Vec<ops::TargetProcess>,
    pub selected_pid: Option<u32>,
    pub auto_inject_standalone: bool,
    pub show_all_procs: bool,
    pub custom_dll_path: Option<PathBuf>,
    pub auto_injected_pids: Vec<u32>,

    // Smooth exponential-damped animation channels (60Hz / 144Hz / 300Hz invariant)
    pub nav_pill_y: f32,
    pub drawer_t: f32,
    pub modal_t: f32,
    pub toggle_upd_t: f32,
    pub toggle_auto_inst_t: f32,
    pub toggle_mod_only_t: f32,
    pub toggle_close_play_t: f32,
    pub toggle_purge_t: f32,
    pub toggle_auto_inj_t: f32,
    pub toggle_all_procs_t: f32,
    pub dl_progress_t: f32,
    pub anim_clock: f32,
    pub last_tick: Instant,

    /// Populated by renderer every paint so hit-testing matches painted geometry pixel-for-pixel.
    pub hit_rects: Vec<(UiRect, HitId)>,

    // --- M0 Universal Launcher v3.1 State ---
    pub uni_tab: UniversalTab,
    pub uni_runtime: RuntimeTarget,
    pub uni_paths: UniversalPaths,
    /// Per-port M0 installation status indexed by `RuntimeTarget::port_index()`:
    /// `[0=Larp, 1=Vodka, 2=Bogdy, 3=Lmb, 4=Tequila, 5=Suspect, 6=Mandy, 7=Leila]`.
    pub uni_installed: [bool; universal_ops::PORT_COUNT],
    /// Per-port upstream release update status indexed by `RuntimeTarget::port_index()`.
    pub port_updates: [universal_ops::PortUpdateState; universal_ops::PORT_COUNT],
    /// Whether the Top Command Bar 3×3 9-port picker popover is open.
    pub uni_port_picker_open: bool,
    /// Active tab in Home's Runtimes & Features Hub (`0 = Port Tools`, `1 = Required Runtimes`, `2 = Upscalers & Add-Ons`).
    pub uni_feature_tab: u8,
    /// Cached Runtimes & Good-to-Have Features Hub specs for the active port.
    pub uni_features: Vec<universal_ops::FeatureSpec>,
    /// Active background feature/port-update download progress: `(Option<FeatureId>, label, done, total, stage)`.
    pub uni_feature_busy: Option<(Option<universal_ops::FeatureId>, String, u64, u64, String)>,
    pub uni_preset: Top5Preset,
    pub uni_profile_idx: u8,
    pub uni_gfx_sub: GraphicsSubTab,
    pub uni_tune_sub: TuningSubTab,
    pub uni_search: String,
    pub uni_show_changed: bool,
    pub uni_hovered_setting: SettingId,
    pub uni_scroll_y: i32,
    pub uni_max_scroll: i32,
    pub uni_launch_popover: bool,
    pub uni_cfg: BoostConfig,
    pub uni_defaults: BoostConfig,
    pub uni_legacy_artifacts: Vec<LegacyArtifact>,
    /// Quick console target pill on Sticky Launch Dock: 0 = Series S, 1 = Series X, 2 = PS5 Pro.
    pub uni_dock_target: u8,
    pub migrated_from_exe: Option<String>,
    /// Whether the current launcher process holds Windows Administrator elevation.
    pub is_elevated: bool,
    /// When `Some`, displays the Administrator Rights Required UAC banner across the workspace.
    pub admin_banner_reason: Option<String>,
    /// True when the user selected **Reset to Stock (0 M0 Gfx)** (`SmartPreset::StockClean`).
    /// While active, launcher play/save/sync actions never inject M0 graphics presets, env vars, or INI edits.
    pub uni_stock_zero_intervention: bool,
    /// True when `<port>\M0ModMenu\m0_preset_undo.ini` is available to restore previous `settings.ini` values.
    pub uni_can_undo_preset: bool,
    /// True when the detected Larp directory is a Golden Hour distribution (`golden-hour.json` or `GoldenHour.exe`).
    pub gh_detected: bool,
    /// True when Golden Hour's bundled VISE 0.9.8 trainer (`trainer.vise_menu`) is enabled in `mods.ini`.
    pub gh_vise_enabled: bool,
    /// Hardware-probed Golden Hour smart preset advice (tier, reasons, upscaler, FG, busy-row guard).
    pub gh_advice: m0_mod_menu::config::GoldenHourAdvice,
    /// Single-flight debounce timestamp for game launches so rapid double-clicks never spawn two instances.
    pub last_game_launch_at: Option<Instant>,
    /// When clicking PLAY on an uninstalled upstream port, queues automatic M0 install as soon as
    /// the fresh port download completes in `WM_APP_PORT_UPDATE_INSTALL_DONE`.
    pub uni_auto_install_after_port_download: Option<RuntimeTarget>,
    /// Live logical DIP viewport width & height for the resizable Universal window.
    pub uni_view_w: i32,
    pub uni_view_h: i32,
    /// True when the Universal window is currently maximized.
    pub is_maximized: bool,
    /// Active clipping rect applied by `push_hit` so scrolled-away buttons cannot intercept chrome clicks.
    pub hit_clip: Option<UiRect>,
    /// True while a background install or 1-Click Fix All worker is executing off the UI thread.
    pub uni_install_busy: bool,
    /// Universal Save Manager user preferences and per-build permission matrix.
    pub save_prefs: crate::save_manager::SaveManagerPrefs,
    /// Cached Universal Save Vault + all 9 builds' save slot & backup summaries.
    pub save_snapshot: crate::save_manager::SaveManagerSnapshot,
}

impl LauncherState {
    #[inline]
    pub const fn is_universal(&self) -> bool {
        self.edition.is_universal()
    }

    #[inline]
    pub fn uni_viewport(&self) -> (i32, i32) {
        (
            self.uni_view_w.max(UNI_MIN_W),
            self.uni_view_h.max(UNI_MIN_H),
        )
    }

    /// Computes the exact responsive DIP rect of the global setting search EDIT box
    /// at the current viewport width, matching `draw_top_command_bar` pixel-for-pixel.
    pub fn uni_search_rect(&self) -> UiRect {
        let (vw, _) = self.uni_viewport();
        let min_x = vw - 88;
        let upd_x = min_x - 104 - 8;
        let prof_x = upd_x - 80 - 6;
        let hw_w = if vw >= 1440 { 180 } else { 146 };
        let hw_x = prof_x - hw_w - 6;
        let sx = UNI_SEARCH_X;
        let sw = (hw_x - sx - 28).max(110);
        UiRect::new(sx, UNI_SEARCH_Y, sw, UNI_SEARCH_H)
    }

    /// Pushes an interactive hit-rect intersected with `self.hit_clip` when active.
    pub fn push_hit(&mut self, rc: UiRect, id: HitId) {
        if let Some(clip) = self.hit_clip {
            let x0 = rc.x.max(clip.x);
            let y0 = rc.y.max(clip.y);
            let x1 = (rc.x + rc.w).min(clip.x + clip.w);
            let y1 = (rc.y + rc.h).min(clip.y + clip.h);
            if x1 <= x0 || y1 <= y0 {
                return;
            }
            self.hit_rects.push((UiRect::new(x0, y0, x1 - x0, y1 - y0), id));
        } else {
            self.hit_rects.push((rc, id));
        }
    }

    /// Returns the topmost hit rect recorded for `target` (used for click-slop tolerance).
    pub fn hit_rect_for(&self, target: HitId) -> Option<UiRect> {
        self.hit_rects
            .iter()
            .rev()
            .find(|&&(_, id)| id == target)
            .map(|&(rc, _)| rc)
    }

    #[inline]
    pub const fn window_size(&self) -> (i32, i32) {
        if self.edition.is_universal() {
            (UNI_W, UNI_H)
        } else {
            (BASE_W, BASE_H)
        }
    }

    #[inline]
    pub const fn is_standalone_only(&self) -> bool {
        self.edition.is_standalone_only()
    }

    #[inline]
    pub const fn is_vodka(&self) -> bool {
        self.edition.is_vodka()
    }

    #[inline]
    pub const fn is_bogdy(&self) -> bool {
        self.edition.is_bogdy()
    }

    #[inline]
    pub const fn is_lmb(&self) -> bool {
        self.edition.is_lmb()
    }

    pub fn new(
        hw: HardwareProfile,
        initial_dir: Option<PathBuf>,
        initial_hk: ops::HotkeySettings,
        initial_preset: ops::PresetChoice,
    ) -> Self {
        Self::new_with_edition(
            AppEdition::LarpSetup,
            hw,
            initial_dir,
            initial_hk,
            initial_preset,
        )
    }

    pub fn new_vodka(
        hw: HardwareProfile,
        initial_dir: Option<PathBuf>,
        initial_hk: ops::HotkeySettings,
        initial_preset: ops::PresetChoice,
    ) -> Self {
        Self::new_with_edition(
            AppEdition::VodkaBooster,
            hw,
            initial_dir,
            initial_hk,
            initial_preset,
        )
    }

    pub fn new_bogdy(
        hw: HardwareProfile,
        initial_dir: Option<PathBuf>,
        initial_hk: ops::HotkeySettings,
        initial_preset: ops::PresetChoice,
    ) -> Self {
        Self::new_with_edition(
            AppEdition::VictoryBogdyNvidia,
            hw,
            initial_dir,
            initial_hk,
            initial_preset,
        )
    }

    pub fn new_standalone(hw: HardwareProfile, initial_hk: ops::HotkeySettings) -> Self {
        Self::new_with_edition(
            AppEdition::TrainerOnly,
            hw,
            None,
            initial_hk,
            ops::PresetChoice::KeepCurrent,
        )
    }

    pub fn new_universal(
        hw: HardwareProfile,
        initial_runtime: Option<RuntimeTarget>,
        initial_dir: Option<PathBuf>,
        initial_hk: ops::HotkeySettings,
    ) -> Self {
        let mut paths = if cfg!(test) {
            UniversalPaths::default()
        } else {
            UniversalPaths::auto_detect_all()
        };
        let rt = initial_runtime.unwrap_or_else(|| paths.best_default_runtime());
        if let Some(d) = initial_dir.as_deref() {
            let valid = match rt {
                RuntimeTarget::Larp => ops::normalize_larp_dir(d),
                RuntimeTarget::Vodka => ops::normalize_vodka_dir(d),
                RuntimeTarget::Bogdy => ops::normalize_bogdy_dir(d),
                RuntimeTarget::Lmb => ops::normalize_lmb_dir(d),
                RuntimeTarget::Tequila => ops::normalize_tequila_dir(d),
                RuntimeTarget::Suspect => ops::normalize_suspect_dir(d),
                RuntimeTarget::Mandy => ops::normalize_mandy_dir(d),
                RuntimeTarget::Leila => ops::normalize_leila_dir(d),
                RuntimeTarget::Cnf => ops::normalize_cnf_dir(d),
                RuntimeTarget::TrainerOnly => None,
            };
            if let Some(norm) = valid {
                paths.set(rt, Some(norm));
            }
        }
        let active_dir = paths.get(rt).map(PathBuf::from);
        let mut st = Self::new_with_edition(
            AppEdition::Universal,
            hw.clone(),
            active_dir.clone(),
            initial_hk,
            ops::PresetChoice::SmartBalanced,
        );
        st.uni_paths = paths;
        st.uni_runtime = rt;
        st.uni_defaults = BoostConfig::for_hardware(&hw);
        st.uni_cfg = universal_ops::load_universal_config(rt, active_dir.as_deref(), &hw);
        // Keep Universal launcher language synced with saved launcher pref / active port M0Config.ini.
        if let Some(saved_lang) = ops::load_saved_launcher_language() {
            st.language = saved_lang;
            st.uni_cfg.language = saved_lang;
        } else {
            st.language = st.uni_cfg.language;
        }
        st.mod_menu_only = if rt == RuntimeTarget::TrainerOnly {
            true
        } else {
            st.uni_cfg.mod_menu_only
        };
        st.uni_preset = Self::detect_top5_preset(&st.uni_cfg);
        st.uni_stock_zero_intervention = Self::is_stock_zero_intervention(&st.uni_cfg);
        st.uni_dock_target = Self::detect_dock_target(&st.uni_cfg, st.uni_preset);
        st.sync_universal_runtime_status();
        if !cfg!(test) {
            st.uni_legacy_artifacts = universal_ops::scan_legacy_artifacts(&st.uni_paths);
            st.save_prefs = crate::save_manager::SaveManagerPrefs::load();
            st.save_snapshot =
                crate::save_manager::inspect_all_saves(&st.uni_paths, &st.save_prefs);
        }
        let pending_legacy = st
            .uni_legacy_artifacts
            .iter()
            .filter(|a| a.status == universal_ops::LegacyStatus::Detected)
            .count();
        st.push_log(
            LogSeverity::Success,
            format!(
                "M0 Universal Launcher v{} ready — {} port(s) detected, active: {}, {} legacy build(s) found.",
                env!("CARGO_PKG_VERSION"),
                st.uni_paths.detected_count(),
                st.uni_runtime.full_label(st.hw.is_amd),
                pending_legacy
            ),
        );
        st
    }

    pub fn is_stock_zero_intervention(cfg: &BoostConfig) -> bool {
        matches!(
            cfg.active_profile,
            m0_mod_menu::config::ActiveProfile::Template(
                m0_mod_menu::config::SmartPreset::StockClean
            )
        )
    }

    fn detect_top5_preset(cfg: &BoostConfig) -> Top5Preset {
        use m0_mod_menu::config::{ActiveProfile, SmartPreset};
        match cfg.active_profile {
            ActiveProfile::Template(SmartPreset::MaxFpsSeriesS | SmartPreset::LowVramSafe) => {
                Top5Preset::MaxFps
            }
            ActiveProfile::Template(SmartPreset::SeriesXBalanced) => Top5Preset::Performance,
            ActiveProfile::Template(SmartPreset::SmartBalanced) => Top5Preset::Balanced,
            ActiveProfile::Template(SmartPreset::StockClean) => Top5Preset::Custom,
            ActiveProfile::Template(
                SmartPreset::MaxVisualsRt
                | SmartPreset::Ps5ProQuality
                | SmartPreset::Dlss5Neural
                | SmartPreset::MaxRtDlss5CitySafe
                | SmartPreset::MaxRtSeriesS2k
                | SmartPreset::MaxRtSeriesX4k
                | SmartPreset::MaxRtSeriesS4k,
            ) => Top5Preset::TopNotchVisuals,
            ActiveProfile::Custom | ActiveProfile::CustomSlot(_) => Top5Preset::Custom,
        }
    }

    fn detect_dock_target(cfg: &BoostConfig, preset: Top5Preset) -> u8 {
        if cfg.ps5_pro_quality {
            2
        } else if preset == Top5Preset::MaxFps
            || matches!(
                cfg.f10_picture_target,
                m0_mod_menu::config::F10PictureTarget::SeriesS1080Quality2xFg
                    | m0_mod_menu::config::F10PictureTarget::SeriesS1440Quality2xFg
            )
        {
            0
        } else {
            1
        }
    }

    pub fn switch_universal_runtime(&mut self, rt: RuntimeTarget) {
        self.uni_runtime = rt;
        self.uni_scroll_y = 0;
        self.uni_launch_popover = false;
        self.uni_port_picker_open = false;
        let dir = self.uni_paths.get(rt).map(PathBuf::from);
        self.uni_cfg = universal_ops::load_universal_config(rt, dir.as_deref(), &self.hw);
        self.uni_cfg.language = self.language;
        self.uni_preset = Self::detect_top5_preset(&self.uni_cfg);
        self.uni_stock_zero_intervention = Self::is_stock_zero_intervention(&self.uni_cfg);
        self.selected_preset = if self.uni_stock_zero_intervention {
            ops::PresetChoice::StockClean
        } else {
            self.uni_preset.to_preset_choice()
        };
        self.uni_dock_target = Self::detect_dock_target(&self.uni_cfg, self.uni_preset);
        self.mod_menu_only = if rt == RuntimeTarget::TrainerOnly {
            true
        } else {
            self.uni_cfg.mod_menu_only
        };
        self.sync_universal_runtime_status();
        self.push_log(
            LogSeverity::Info,
            format!("Switched active runtime -> {}", rt.full_label(self.hw.is_amd)),
        );
    }

    pub fn sync_universal_runtime_status(&mut self) {
        let rt = self.uni_runtime;
        let dir = self.uni_paths.get(rt).map(PathBuf::from);
        self.larp_path_text = dir
            .as_ref()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        self.last_loaded_dir = dir.clone();
        self.path_valid = rt == RuntimeTarget::TrainerOnly || dir.is_some();
        self.uni_installed = [
            self.uni_paths.larp.as_deref().is_some_and(ops::is_m0_installed),
            self.uni_paths.vodka.as_deref().is_some_and(ops::is_m0_installed_vodka),
            self.uni_paths.bogdy.as_deref().is_some_and(ops::is_m0_installed_bogdy),
            self.uni_paths.lmb.as_deref().is_some_and(ops::is_m0_installed_lmb),
            self.uni_paths.tequila.as_deref().is_some_and(ops::is_m0_installed_tequila),
            self.uni_paths.suspect.as_deref().is_some_and(ops::is_m0_installed_suspect),
            self.uni_paths.mandy.as_deref().is_some_and(ops::is_m0_installed_mandy),
            self.uni_paths.leila.as_deref().is_some_and(ops::is_m0_installed_leila),
            self.uni_paths.cnf.as_deref().is_some_and(ops::is_m0_installed_cnf),
        ];
        self.already_installed = rt
            .port_index()
            .map_or(true, |idx| self.uni_installed[idx]);
        if !cfg!(test) {
            self.uni_features =
                universal_ops::inspect_features_hub(rt, dir.as_deref(), &self.hw);
        }
        self.gh_detected = self
            .uni_paths
            .larp
            .as_deref()
            .is_some_and(universal_ops::is_golden_hour_dir);
        self.gh_vise_enabled = self
            .uni_paths
            .larp
            .as_deref()
            .is_some_and(universal_ops::is_gh_vise_trainer_enabled);
        self.uni_can_undo_preset = dir
            .as_deref()
            .is_some_and(|d| universal_ops::can_undo_gh_preset(rt, d));
        self.gh_advice = m0_mod_menu::config::golden_hour_preset_advice(&self.hw);
        self.optiscaler_detected = dir.as_deref().and_then(|d| match rt {
            RuntimeTarget::Larp => ops::detect_optiscaler_in_larp(d),
            RuntimeTarget::Vodka => ops::detect_optiscaler_in_vodka(d),
            RuntimeTarget::Bogdy => ops::detect_optiscaler_in_bogdy(d),
            _ => None,
        });
        self.dlss5_ready = dir.as_deref().is_some_and(ops::is_dlss5_installed);
        self.dlss5_update_required = dir.as_deref().is_some_and(ops::is_dlss5_update_required);
        self.fsr_latest_ready = dir.as_deref().is_some_and(ops::is_fsr_latest_installed);
        self.fsr_update_required = dir.as_deref().is_some_and(ops::is_fsr_update_required);
        self.amdnr_launcher_ready = dir
            .as_deref()
            .and_then(ops::amdnr_launcher_path)
            .is_some();
        self.amd_nr_backend = dir
            .as_deref()
            .map(ops::detect_amd_nr_backend)
            .unwrap_or(m0_mod_menu::amd_support::AmdNeuralBackend::None);
        if rt == RuntimeTarget::Bogdy {
            let (bogdy_ver, bogdy_amd_only) = dir
                .as_deref()
                .map(universal_ops::detect_bogdy_engine_info)
                .unwrap_or_else(|| ("v3.1.1".to_owned(), false));
            self.bogdy_version = bogdy_ver;
            self.bogdy_amd_only_engine = bogdy_amd_only;
            self.bogdy_streamline_shield = dir
                .as_deref()
                .map(|d| ops::load_bogdy_streamline_shield(d, &self.hw))
                .unwrap_or(self.uni_cfg.bogdy_streamline_shield);
            self.uni_cfg.bogdy_streamline_shield = self.bogdy_streamline_shield;
            self.bogdy_env_patched = dir
                .as_deref()
                .is_some_and(ops::is_bogdy_env_amd_nvidia_patched);
            self.bogdy_cache_dir = ops::resolve_bogdy_cache_dir().display().to_string();
            if dir.is_none() {
                self.bogdy_nvprofile_ok = None;
            }
        }
        if rt == RuntimeTarget::Lmb
            && let Some(d) = dir.as_deref()
        {
            // Keep UI thread non-blocking: read lmb.toml only; nvprofile probe runs asynchronously.
            let st = ops::read_lmb_status(d, false);
            self.lmb_profile = st.profile;
            self.lmb_rr_raw = st.rr_raw;
            self.lmb_rt_crisp = st.rt_crisp;
            self.lmb_fg_mult = st.fg_mult;
            self.lmb_cache_dir = st.cache_dir;
        } else if rt == RuntimeTarget::Lmb {
            self.lmb_nvprofile_ok = None;
        }
    }

    pub fn apply_top5_preset(&mut self, preset: Top5Preset) {
        self.uni_stock_zero_intervention = false;
        self.uni_preset = preset;
        self.selected_preset = preset.to_preset_choice();
        preset.apply_to_config(&mut self.uni_cfg, &self.hw);
        // Applying a performance/graphics preset on Larp, VODKA, or Bogdy must enable M0's
        // booster pipeline so dxgi.dll never silently skips Phase A/B due to leaked mod_menu_only=1.
        if matches!(
            self.uni_runtime,
            RuntimeTarget::Larp | RuntimeTarget::Vodka | RuntimeTarget::Bogdy
        ) {
            self.uni_cfg.mod_menu_only = false;
            self.mod_menu_only = false;
        }
        self.uni_dock_target = if self.uni_cfg.ps5_pro_quality {
            2
        } else if preset == Top5Preset::MaxFps
            || matches!(
                self.uni_cfg.f10_picture_target,
                m0_mod_menu::config::F10PictureTarget::SeriesS1080Quality2xFg
                    | m0_mod_menu::config::F10PictureTarget::SeriesS1440Quality2xFg
            )
        {
            0
        } else {
            1
        };
        let dir = self.uni_paths.get(self.uni_runtime);
        let _ = universal_ops::save_universal_config(self.uni_runtime, dir, &self.uni_cfg);
        self.push_log(
            LogSeverity::Success,
            format!("Applied Top 5 preset: {} ({})", preset.name(), preset.subtitle()),
        );
    }

    pub fn new_with_edition(
        edition: AppEdition,
        hw: HardwareProfile,
        initial_dir: Option<PathBuf>,
        mut initial_hk: ops::HotkeySettings,
        initial_preset: ops::PresetChoice,
    ) -> Self {
        let standalone_only = edition.is_standalone_only();
        let is_vodka = edition.is_vodka();
        let is_bogdy = edition.is_bogdy();
        let is_lmb = edition.is_lmb();
        if standalone_only {
            initial_hk.mod_menu_only = true;
        }
        let larp_path_text = if standalone_only {
            String::new()
        } else {
            initial_dir
                .as_ref()
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_default()
        };
        let path_valid = !standalone_only && initial_dir.is_some();
        let already_installed = !standalone_only
            && initial_dir.as_deref().is_some_and(|d| {
                if is_lmb {
                    ops::is_m0_installed_lmb(d)
                } else if is_bogdy {
                    ops::is_m0_installed_bogdy(d)
                } else if is_vodka {
                    ops::is_m0_installed_vodka(d)
                } else {
                    ops::is_m0_installed(d)
                }
            });
        let optiscaler_detected = if standalone_only || is_lmb {
            None
        } else {
            initial_dir.as_deref().and_then(|d| {
                if is_bogdy {
                    ops::detect_optiscaler_in_bogdy(d)
                } else if is_vodka {
                    ops::detect_optiscaler_in_vodka(d)
                } else {
                    ops::detect_optiscaler_in_larp(d)
                }
            })
        };
        let bogdy_streamline_shield = if is_bogdy {
            initial_dir
                .as_deref()
                .map(|d| ops::load_bogdy_streamline_shield(d, &hw))
                .unwrap_or(false)
        } else {
            false
        };
        let bogdy_nvprofile_ok = if is_bogdy && hw.is_nvidia {
            initial_dir.as_deref().and_then(ops::probe_bogdy_nvprofile_status)
        } else {
            None
        };
        let bogdy_env_patched = if is_bogdy {
            initial_dir
                .as_deref()
                .is_some_and(ops::is_bogdy_env_amd_nvidia_patched)
        } else {
            false
        };
        let bogdy_cache_dir = if is_bogdy {
            ops::resolve_bogdy_cache_dir().display().to_string()
        } else {
            String::new()
        };
        let (bogdy_rt_enabled, bogdy_rt_prepared) = if is_bogdy && !cfg!(test) {
            ops::probe_bogdy_rt_status()
        } else {
            (false, false)
        };
        let bogdy_skip_intro = if is_bogdy && !cfg!(test) {
            ops::probe_bogdy_skip_intro()
        } else {
            false
        };
        let bogdy_dualsense_on = if is_bogdy {
            initial_dir
                .as_deref()
                .map(|d| ops::load_bogdy_dualsense(d, &hw))
                .unwrap_or(true)
        } else {
            false
        };
        let bogdy_dlssnr_ready = if is_bogdy {
            initial_dir.as_deref().is_some_and(ops::is_bogdy_dlssnr_present)
        } else {
            false
        };
        let (bogdy_version, bogdy_amd_only_engine) = if is_bogdy {
            initial_dir
                .as_deref()
                .map(universal_ops::detect_bogdy_engine_info)
                .unwrap_or_else(|| ("v3.1.1".to_owned(), false))
        } else {
            ("v3.1.1".to_owned(), false)
        };
        let lmb_status = if is_lmb {
            initial_dir
                .as_deref()
                .map(|d| ops::read_lmb_status(d, !cfg!(test) && hw.is_nvidia))
                .unwrap_or_default()
        } else {
            ops::LmbStatus::default()
        };
        let dlss5_ready = !standalone_only
            && initial_dir.as_deref().is_some_and(ops::is_dlss5_installed);
        let dlss5_update_required = !standalone_only
            && initial_dir
                .as_deref()
                .is_some_and(ops::is_dlss5_update_required);
        let fsr_latest_ready = !standalone_only
            && initial_dir
                .as_deref()
                .is_some_and(ops::is_fsr_latest_installed);
        let fsr_update_required = !standalone_only
            && initial_dir.as_deref().is_some_and(ops::is_fsr_update_required);
        let amdnr_launcher_ready = !standalone_only
            && initial_dir
                .as_deref()
                .and_then(ops::amdnr_launcher_path)
                .is_some();
        let amdnr_update_required = !standalone_only
            && initial_dir
                .as_deref()
                .is_some_and(ops::is_amdnr_update_required);
        let amd_nr_backend = if standalone_only {
            m0_mod_menu::amd_support::AmdNeuralBackend::None
        } else {
            initial_dir
                .as_deref()
                .map(ops::detect_amd_nr_backend)
                .unwrap_or(m0_mod_menu::amd_support::AmdNeuralBackend::None)
        };

        let init_uni_cfg = BoostConfig::for_hardware(&hw);
        let init_gh_advice = m0_mod_menu::config::golden_hour_preset_advice(&hw);
        let mut st = Self {
            edition,
            hw,
            active_tab: if standalone_only {
                NavTab::Standalone
            } else {
                NavTab::Dashboard
            },
            hover_id: HitId::None,
            pressed_id: HitId::None,
            larp_path_text,
            path_valid,
            already_installed,
            optiscaler_detected,
            dlss5_ready,
            dlss5_update_required,
            fsr_latest_ready,
            fsr_update_required,
            amdnr_launcher_ready,
            amdnr_update_required,
            amd_nr_backend,
            bogdy_streamline_shield,
            bogdy_nvprofile_ok,
            bogdy_env_patched,
            bogdy_cache_dir,
            bogdy_rt_enabled,
            bogdy_rt_prepared,
            bogdy_skip_intro,
            bogdy_dualsense_on,
            bogdy_dlssnr_ready,
            bogdy_version,
            bogdy_amd_only_engine,
            lmb_profile: lmb_status.profile,
            lmb_rr_raw: lmb_status.rr_raw,
            lmb_rt_crisp: lmb_status.rt_crisp,
            lmb_fg_mult: lmb_status.fg_mult,
            lmb_cache_dir: lmb_status.cache_dir,
            lmb_nvprofile_ok: lmb_status.nvprofile_ok,
            open_vk: initial_hk.open_vk,
            trainer_vk: initial_hk.trainer_vk,
            waypoint_vk: initial_hk.waypoint_vk,
            open_pad: initial_hk.open_pad,
            trainer_pad: initial_hk.trainer_pad,
            waypoint_pad: initial_hk.waypoint_pad,
            pad_kind: m0_mod_menu::gamepad::ControllerKind::None,
            pad_capture_hold: 0,
            auto_check_updates: initial_hk.auto_check_updates,
            auto_install_updates: initial_hk.auto_install_updates,
            mod_menu_only: initial_hk.mod_menu_only,
            language: initial_hk.language,
            theme: ops::load_saved_launcher_theme().unwrap_or(LauncherTheme::CyberViolet),
            close_on_play: ops::load_saved_close_on_play(),
            recent_crash_note: None,
            purge_on_uninstall: false,
            keys_dirty: false,
            selected_preset: initial_preset,
            preset_dirty: false,
            capturing_slot: 0,
            last_loaded_dir: initial_dir,
            last_loaded_cfg_mtime: None,
            update_state: UpdateState::Idle,
            self_update_tag: String::new(),
            post_update_from: None,
            download: DownloadTelemetry::default(),
            log_drawer_open: false,
            log_unread_error: false,
            log_scroll: 0,
            logs: Vec::new(),
            confirm_uninstall_open: false,
            confirm_uninstall_launcher_open: false,
            dropzone_hover: false,
            copied_log_until: None,
            status_banner: None,
            standalone_procs: Vec::new(),
            selected_pid: None,
            auto_inject_standalone: false,
            show_all_procs: false,
            custom_dll_path: None,
            auto_injected_pids: Vec::new(),
            nav_pill_y: 0.0,
            drawer_t: 0.0,
            modal_t: 0.0,
            toggle_upd_t: if initial_hk.auto_check_updates { 1.0 } else { 0.0 },
            toggle_auto_inst_t: if initial_hk.auto_install_updates { 1.0 } else { 0.0 },
            toggle_mod_only_t: if initial_hk.mod_menu_only { 1.0 } else { 0.0 },
            toggle_close_play_t: if ops::load_saved_close_on_play() { 1.0 } else { 0.0 },
            toggle_purge_t: 0.0,
            toggle_auto_inj_t: 0.0,
            toggle_all_procs_t: 0.0,
            dl_progress_t: 0.0,
            anim_clock: 0.0,
            last_tick: Instant::now(),
            hit_rects: Vec::with_capacity(64),
            uni_tab: UniversalTab::Home,
            uni_runtime: RuntimeTarget::from_edition(edition),
            uni_paths: UniversalPaths::default(),
            uni_installed: [false; universal_ops::PORT_COUNT],
            port_updates: std::array::from_fn(|_| universal_ops::PortUpdateState::Idle),
            uni_port_picker_open: false,
            uni_feature_tab: 0,
            uni_features: Vec::new(),
            uni_feature_busy: None,
            uni_preset: Top5Preset::from_preset_choice(initial_preset),
            uni_profile_idx: 0,
            uni_gfx_sub: GraphicsSubTab::All,
            uni_tune_sub: TuningSubTab::All,
            uni_search: String::new(),
            uni_show_changed: false,
            uni_hovered_setting: SettingId::UpscalerEngine,
            uni_scroll_y: 0,
            uni_max_scroll: 0,
            uni_launch_popover: false,
            uni_cfg: init_uni_cfg.clone(),
            uni_defaults: init_uni_cfg,
            uni_legacy_artifacts: Vec::new(),
            uni_dock_target: 1,
            migrated_from_exe: None,
            is_elevated: universal_ops::is_process_elevated(),
            uni_stock_zero_intervention: initial_preset == ops::PresetChoice::StockClean,
            admin_banner_reason: None,
            uni_can_undo_preset: false,
            gh_detected: false,
            gh_vise_enabled: false,
            gh_advice: init_gh_advice,
            last_game_launch_at: None,
            uni_auto_install_after_port_download: None,
            uni_view_w: UNI_W,
            uni_view_h: UNI_H,
            is_maximized: false,
            hit_clip: None,
            uni_install_busy: false,
            save_prefs: crate::save_manager::SaveManagerPrefs::default(),
            save_snapshot: crate::save_manager::SaveManagerSnapshot::default(),
        };
        st.recent_crash_note = st
            .last_loaded_dir
            .as_deref()
            .and_then(|d| ops::detect_recent_crash_log(d, st.is_vodka(), st.is_bogdy()));
        if let Some(ref note) = st.recent_crash_note {
            st.push_log(LogSeverity::Warn, note.clone());
        }
        st.push_log(
            LogSeverity::Info,
            format!(
                "Detected {} ({} GB VRAM, {}T CPU, {} GB RAM, {}x{} @ {}Hz)",
                st.hw.short_gpu_name(),
                st.hw.vram_gb_rounded(),
                st.hw.logical_cpus,
                st.hw.total_ram_gb_rounded(),
                st.hw.display_w,
                st.hw.display_h,
                st.hw.display_hz
            ),
        );
        if st.is_standalone_only() {
            st.push_log(
                LogSeverity::Success,
                "M0 Trainer-Only Injector ready — supports Darner, Victory, Foxhunter, Vodka, Larp, Clancy & all GTA VI PC ports!",
            );
        } else if st.is_bogdy() {
            if st.path_valid {
                st.push_log(
                    LogSeverity::Success,
                    format!(
                        "Auto-detected VIctory Bogdy folder: {} (Shader Cache: {})",
                        st.larp_path_text, st.bogdy_cache_dir
                    ),
                );
                if st.hw.is_nvidia {
                    let shield_s = if st.bogdy_streamline_shield { "Shield ON (No FG)" } else { "VODKA DLSS FG ON" };
                    let heap_s = match st.bogdy_nvprofile_ok {
                        Some(true) => "OK (1024+ MiB)",
                        Some(false) => "NOT SET (click Fix NV Shader Heap in Settings)",
                        None => "Unchecked",
                    };
                    st.push_log(
                        LogSeverity::Info,
                        format!(
                            "NVIDIA Suite: DLSS FG={shield_s} | Shader Heap={heap_s} | ENV_AMD.ps1={}",
                            if st.bogdy_env_patched { "NVIDIA-Tuned" } else { "Stock (click Install to patch)" }
                        ),
                    );
                }
            } else {
                st.push_log(
                    LogSeverity::Warn,
                    "Select or drag & drop your VIctory Bogdy folder (containing victory-amd.exe or v3.1.1\\) to install M0 Booster.",
                );
            }
        } else if st.is_vodka() {
            if st.path_valid {
                st.push_log(
                    LogSeverity::Success,
                    format!("Auto-detected VODKA folder: {}", st.larp_path_text),
                );
            } else {
                st.push_log(
                    LogSeverity::Warn,
                    "Select or drag & drop your VODKA folder (containing vodka.exe) to install M0 VODKA Booster.",
                );
            }
        } else if st.path_valid {
            st.push_log(
                LogSeverity::Success,
                format!("Auto-detected Larp folder: {}", st.larp_path_text),
            );
        } else {
            st.push_log(
                LogSeverity::Warn,
                "Select or drag & drop your Larp folder (containing bin\\larp.exe), or use Trainer Only for any PC port.",
            );
        }
        st
    }

    pub fn refresh_save_manager_snapshot(&mut self) {
        self.save_snapshot =
            crate::save_manager::inspect_all_saves(&self.uni_paths, &self.save_prefs);
    }

    pub fn nav_slot_target(&self) -> f32 {
        if self.is_standalone_only() {
            match self.active_tab {
                NavTab::Standalone | NavTab::Dashboard | NavTab::Presets => 0.0,
                NavTab::Keybinds => 1.0,
                NavTab::Settings => 2.0,
            }
        } else {
            self.active_tab as usize as f32
        }
    }

    pub fn current_hotkeys(&self) -> ops::HotkeySettings {
        ops::HotkeySettings {
            open_vk: self.open_vk,
            trainer_vk: self.trainer_vk,
            waypoint_vk: self.waypoint_vk,
            open_pad: self.open_pad,
            trainer_pad: self.trainer_pad,
            waypoint_pad: self.waypoint_pad,
            auto_check_updates: self.auto_check_updates,
            auto_install_updates: self.auto_install_updates,
            mod_menu_only: if self.is_universal() {
                self.uni_runtime == RuntimeTarget::TrainerOnly || self.uni_cfg.mod_menu_only
            } else {
                self.mod_menu_only
            },
            language: self.language,
        }
    }

    pub fn refresh_standalone_procs(&mut self) {
        self.standalone_procs = ops::scan_injectable_processes(self.show_all_procs);
        if let Some(sel) = self.selected_pid {
            if !self.standalone_procs.iter().any(|p| p.pid == sel) {
                self.selected_pid = self.standalone_procs.first().map(|p| p.pid);
            }
        } else {
            self.selected_pid = self.standalone_procs.first().map(|p| p.pid);
        }
        // Prune dead PIDs from auto-injected memory
        self.auto_injected_pids
            .retain(|pid| self.standalone_procs.iter().any(|p| p.pid == *pid));
    }

    pub fn selected_target(&self) -> Option<&ops::TargetProcess> {
        self.selected_pid
            .and_then(|pid| self.standalone_procs.iter().find(|p| p.pid == pid))
            .or_else(|| self.standalone_procs.first())
    }

    pub fn push_log(&mut self, severity: LogSeverity, text: impl Into<String>) {
        let secs = self.anim_clock as u64;
        let stamp = format!("{:02}:{:02}", (secs / 60) % 60, secs % 60);
        for line in text.into().lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            self.logs.push(LogEntry {
                stamp: stamp.clone(),
                severity,
                text: trimmed.to_owned(),
            });
        }
        if self.logs.len() > 250 {
            let excess = self.logs.len() - 250;
            self.logs.drain(0..excess);
        }
        if severity == LogSeverity::Error {
            self.log_drawer_open = true;
            self.log_unread_error = true;
        }
        self.log_scroll = 0; // pin to newest lines
    }

    pub fn all_log_text(&self) -> String {
        let mut out = String::new();
        for e in &self.logs {
            let tag = match e.severity {
                LogSeverity::Info => "INFO",
                LogSeverity::Success => "OK  ",
                LogSeverity::Warn => "WARN",
                LogSeverity::Error => "ERR ",
            };
            out.push_str(&format!("[{}] [{}] {}\r\n", e.stamp, tag, e.text));
        }
        out
    }

    pub fn hit_test(&self, lx: i32, ly: i32) -> HitId {
        // Iterate in reverse paint order so modals & drawers capture hits before background cards.
        for &(rc, id) in self.hit_rects.iter().rev() {
            if rc.contains(lx, ly) {
                return id;
            }
        }
        if self.is_universal() {
            let (vw, _) = self.uni_viewport();
            if ly < UNI_TOP_H && lx < vw - 96 {
                return HitId::TitleDrag;
            }
            return HitId::None;
        }
        if (ly < TOPBAR_H && lx < BASE_W - 84) || (lx < SIDEBAR_W && ly < 130) {
            return HitId::TitleDrag;
        }
        HitId::None
    }

    pub fn step_animations(&mut self, dt_secs: f32) -> bool {
        let dt = dt_secs.clamp(0.0, 0.05);
        self.anim_clock += dt;
        let mut moved = false;

        let target_nav = self.nav_slot_target();
        let next_nav = damp(self.nav_pill_y, target_nav, 18.0, dt);
        if (next_nav - self.nav_pill_y).abs() > 1e-4 {
            moved = true;
        }
        self.nav_pill_y = next_nav;

        let target_drawer = if self.log_drawer_open { 1.0 } else { 0.0 };
        let next_drawer = damp(self.drawer_t, target_drawer, 18.0, dt);
        if (next_drawer - self.drawer_t).abs() > 1e-4 {
            moved = true;
        }
        self.drawer_t = next_drawer;

        let target_modal = if self.confirm_uninstall_open || self.confirm_uninstall_launcher_open {
            1.0
        } else {
            0.0
        };
        let next_modal = damp(self.modal_t, target_modal, 22.0, dt);
        if (next_modal - self.modal_t).abs() > 1e-4 {
            moved = true;
        }
        self.modal_t = next_modal;

        let t_upd = if self.auto_check_updates { 1.0 } else { 0.0 };
        let next_upd = damp(self.toggle_upd_t, t_upd, 20.0, dt);
        if (next_upd - self.toggle_upd_t).abs() > 1e-4 {
            moved = true;
        }
        self.toggle_upd_t = next_upd;

        let t_ai = if self.auto_install_updates { 1.0 } else { 0.0 };
        let next_ai = damp(self.toggle_auto_inst_t, t_ai, 20.0, dt);
        if (next_ai - self.toggle_auto_inst_t).abs() > 1e-4 {
            moved = true;
        }
        self.toggle_auto_inst_t = next_ai;

        let t_mo = if self.mod_menu_only { 1.0 } else { 0.0 };
        let next_mo = damp(self.toggle_mod_only_t, t_mo, 20.0, dt);
        if (next_mo - self.toggle_mod_only_t).abs() > 1e-4 {
            moved = true;
        }
        self.toggle_mod_only_t = next_mo;

        let t_cp = if self.close_on_play { 1.0 } else { 0.0 };
        let next_cp = damp(self.toggle_close_play_t, t_cp, 20.0, dt);
        if (next_cp - self.toggle_close_play_t).abs() > 1e-4 {
            moved = true;
        }
        self.toggle_close_play_t = next_cp;

        let t_purge = if self.purge_on_uninstall { 1.0 } else { 0.0 };
        let next_purge = damp(self.toggle_purge_t, t_purge, 20.0, dt);
        if (next_purge - self.toggle_purge_t).abs() > 1e-4 {
            moved = true;
        }
        self.toggle_purge_t = next_purge;

        let t_ainj = if self.auto_inject_standalone { 1.0 } else { 0.0 };
        let next_ainj = damp(self.toggle_auto_inj_t, t_ainj, 20.0, dt);
        if (next_ainj - self.toggle_auto_inj_t).abs() > 1e-4 {
            moved = true;
        }
        self.toggle_auto_inj_t = next_ainj;

        let t_allp = if self.show_all_procs { 1.0 } else { 0.0 };
        let next_allp = damp(self.toggle_all_procs_t, t_allp, 20.0, dt);
        if (next_allp - self.toggle_all_procs_t).abs() > 1e-4 {
            moved = true;
        }
        self.toggle_all_procs_t = next_allp;

        let t_dl = self.download.fraction();
        let next_dl = damp(self.dl_progress_t, t_dl, 12.0, dt);
        if (next_dl - self.dl_progress_t).abs() > 1e-4 {
            moved = true;
        }
        self.dl_progress_t = next_dl;

        if self.capturing_slot != 0 || self.download.active {
            moved = true;
        }
        if self.expire_timed_notices() {
            moved = true;
        }
        moved
    }

    pub fn expire_timed_notices(&mut self) -> bool {
        let now = Instant::now();
        let mut expired = false;
        if let Some(until) = self.copied_log_until
            && now >= until
        {
            self.copied_log_until = None;
            expired = true;
        }
        if let Some((_, _, until)) = self.status_banner
            && now >= until
        {
            self.status_banner = None;
            expired = true;
        }
        expired
    }

    pub fn needs_banner_timer(&self) -> bool {
        self.copied_log_until.is_some() || self.status_banner.is_some()
    }

    pub fn needs_animation_timer(&self) -> bool {
        (self.nav_pill_y - self.nav_slot_target()).abs() > 0.002
            || (self.drawer_t - if self.log_drawer_open { 1.0 } else { 0.0 }).abs() > 0.002
            || (self.modal_t
                - if self.confirm_uninstall_open || self.confirm_uninstall_launcher_open {
                    1.0
                } else {
                    0.0
                })
                .abs()
                > 0.002
            || (self.toggle_upd_t - if self.auto_check_updates { 1.0 } else { 0.0 }).abs() > 0.002
            || (self.toggle_auto_inst_t - if self.auto_install_updates { 1.0 } else { 0.0 }).abs()
                > 0.002
            || (self.toggle_mod_only_t - if self.mod_menu_only { 1.0 } else { 0.0 }).abs() > 0.002
            || (self.toggle_close_play_t - if self.close_on_play { 1.0 } else { 0.0 }).abs() > 0.002
            || (self.toggle_purge_t - if self.purge_on_uninstall { 1.0 } else { 0.0 }).abs() > 0.002
            || (self.toggle_auto_inj_t - if self.auto_inject_standalone { 1.0 } else { 0.0 }).abs()
                > 0.002
            || (self.toggle_all_procs_t - if self.show_all_procs { 1.0 } else { 0.0 }).abs() > 0.002
            || self.capturing_slot != 0
            || (!self.is_universal() && self.active_tab == NavTab::Keybinds)
            || (self.is_universal() && self.uni_tab == UniversalTab::Keybinds)
            || self.download.active
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn download_telemetry_progress_and_reset() {
        let mut dl = DownloadTelemetry::default();
        assert!(!dl.active);
        assert_eq!(dl.fraction(), 0.0);

        dl.update_progress(58_000_000, 116_000_000, "Downloading".into());
        assert!(dl.active);
        assert!((dl.fraction() - 0.5).abs() < 0.01);
        assert!(dl.speed_mbps > 0.0);

        dl.update_progress(116_000_000, 116_000_000, "Extracting".into());
        assert_eq!(dl.fraction(), 1.0);
        assert_eq!(dl.eta_secs, 0);

        dl.reset();
        assert!(!dl.active);
        assert_eq!(dl.fraction(), 0.0);
    }

    #[test]
    fn error_log_auto_opens_drawer_and_animations_settle() {
        let hw = HardwareProfile::default();
        let mut st = LauncherState::new(
            hw,
            None,
            ops::HotkeySettings::default(),
            ops::PresetChoice::SmartBalanced,
        );
        assert!(!st.log_drawer_open);

        st.push_log(LogSeverity::Info, "Informational step");
        assert!(!st.log_drawer_open);

        st.push_log(LogSeverity::Error, "Simulated failure");
        assert!(st.log_drawer_open);
        assert!(st.log_unread_error);
        assert!(st.needs_animation_timer());

        // Step exponential damping cleanly until settled (zero idle CPU).
        for _ in 0..80 {
            st.step_animations(1.0 / 60.0);
        }
        assert!((st.drawer_t - 1.0).abs() < 0.005);
        assert!(!st.needs_animation_timer());
    }

    #[test]
    fn hit_test_prioritizes_modal_over_background_and_title_drag() {
        let hw = HardwareProfile::default();
        let mut st = LauncherState::new(
            hw,
            None,
            ops::HotkeySettings::default(),
            ops::PresetChoice::SmartBalanced,
        );
        // Top bar open space triggers native frameless drag
        assert_eq!(st.hit_test(240, 18), HitId::TitleDrag);

        // Background card vs top-most modal button
        st.hit_rects.push((UiRect::new(100, 100, 200, 50), HitId::BtnInstallPrimary));
        st.hit_rects.push((UiRect::new(0, 0, BASE_W, BASE_H), HitId::ModalBackdrop));
        st.hit_rects.push((UiRect::new(120, 110, 80, 30), HitId::ModalConfirmUninstall));

        assert_eq!(st.hit_test(150, 120), HitId::ModalConfirmUninstall);
        assert_eq!(st.hit_test(250, 120), HitId::ModalBackdrop);
        assert_eq!(st.hit_test(240, 18), HitId::ModalBackdrop);
    }

    #[test]
    fn push_hit_clips_scrolled_controls_and_search_rect_scales_responsively() {
        let hw = HardwareProfile::default();
        let mut st = LauncherState::new_universal(
            hw,
            Some(RuntimeTarget::Larp),
            None,
            ops::HotkeySettings::default(),
        );
        st.hit_rects.clear();
        // Clip to main workspace [68..924, 54..676]
        st.hit_clip = Some(UiRect::new(68, 54, 856, 622));
        // Fully scrolled above top bar -> dropped completely
        st.push_hit(UiRect::new(100, 10, 120, 30), HitId::BtnInstallPrimary);
        assert!(st.hit_rects.is_empty());
        // Partially peeking under bottom dock -> intersected strictly to workspace
        st.push_hit(UiRect::new(100, 660, 120, 40), HitId::BtnInstallPrimary);
        assert_eq!(st.hit_rects.len(), 1);
        assert_eq!(st.hit_rects[0].0, UiRect::new(100, 660, 120, 16));
        st.hit_clip = None;

        // Search box grows smoothly with viewport width
        st.uni_view_w = UNI_MIN_W;
        let s_min = st.uni_search_rect();
        st.uni_view_w = 1920;
        let s_fhd = st.uni_search_rect();
        st.uni_view_w = 2560;
        let s_qhd = st.uni_search_rect();
        assert!(s_min.w >= 110);
        assert!(s_fhd.w > s_min.w);
        assert!(s_qhd.w > s_fhd.w);
        assert!(st.hit_rect_for(HitId::BtnInstallPrimary).is_some());
    }

    #[test]
    fn launcher_theme_roundtrips_and_geometry_fits_edit_well() {
        assert_eq!(LauncherTheme::default(), LauncherTheme::CyberViolet);
        assert_eq!(LauncherTheme::ObsidianBlue.ini_val(), "obsidian");
        assert_eq!(LauncherTheme::MonsterPlush.ini_val(), "plush");
        assert_eq!(LauncherTheme::ViceGlass.ini_val(), "vice");
        assert_eq!(LauncherTheme::CyberViolet.ini_val(), "cyber");
        assert_eq!(LauncherTheme::from_name("obsidian"), LauncherTheme::ObsidianBlue);
        assert_eq!(LauncherTheme::from_name("plush"), LauncherTheme::MonsterPlush);
        assert_eq!(LauncherTheme::from_name("vice"), LauncherTheme::ViceGlass);
        assert_eq!(LauncherTheme::from_name("cyber"), LauncherTheme::CyberViolet);
        assert_eq!(LauncherTheme::from_name("violet"), LauncherTheme::CyberViolet);
        assert_eq!(LauncherTheme::from_name("unknown"), LauncherTheme::CyberViolet);
        assert!(BASE_W == 900 && BASE_H == 620);
        assert!(PATH_EDIT_X > CONTENT_X && PATH_EDIT_X + PATH_EDIT_W < BASE_W);
    }

    #[test]
    fn presets_tab_nav_slot_targets_and_standalone_layout() {
        let hw = HardwareProfile::default();
        let mut st = LauncherState::new_with_edition(
            AppEdition::VodkaBooster,
            hw.clone(),
            None,
            ops::HotkeySettings::default(),
            ops::PresetChoice::SmartBalanced,
        );
        st.active_tab = NavTab::Dashboard;
        assert_eq!(st.nav_slot_target(), 0.0);
        st.active_tab = NavTab::Presets;
        assert_eq!(st.nav_slot_target(), 1.0);
        st.active_tab = NavTab::Standalone;
        assert_eq!(st.nav_slot_target(), 2.0);
        st.active_tab = NavTab::Keybinds;
        assert_eq!(st.nav_slot_target(), 3.0);
        st.active_tab = NavTab::Settings;
        assert_eq!(st.nav_slot_target(), 4.0);

        let mut st_only = LauncherState::new_with_edition(
            AppEdition::TrainerOnly,
            hw,
            None,
            ops::HotkeySettings::default(),
            ops::PresetChoice::KeepCurrent,
        );
        st_only.active_tab = NavTab::Standalone;
        assert_eq!(st_only.nav_slot_target(), 0.0);
        st_only.active_tab = NavTab::Keybinds;
        assert_eq!(st_only.nav_slot_target(), 1.0);
        st_only.active_tab = NavTab::Settings;
        assert_eq!(st_only.nav_slot_target(), 2.0);
    }

    #[test]
    fn new_universal_rejects_mismatched_initial_dir_for_lmb() {
        let base = std::env::temp_dir().join(format!("m0_uni_initdir_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let fake_larp = base.join("Larp");
        std::fs::create_dir_all(fake_larp.join("bin")).unwrap();
        std::fs::write(fake_larp.join("bin").join("larp.exe"), b"MZ").unwrap();

        let hw = HardwareProfile::default();
        let st = LauncherState::new_universal(
            hw,
            Some(RuntimeTarget::Lmb),
            Some(fake_larp),
            ops::HotkeySettings::default(),
        );
        assert!(
            st.uni_paths.lmb.is_none(),
            "Larp directory must never overwrite uni_paths.lmb"
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn detect_top5_preset_and_dock_target_roundtrip_all_profiles() {
        use m0_mod_menu::config::{ActiveProfile, SmartPreset};
        let hw = HardwareProfile::default();
        let mut cfg = BoostConfig::for_hardware(&hw);

        cfg.active_profile = ActiveProfile::Template(SmartPreset::MaxFpsSeriesS);
        cfg.ps5_pro_quality = false;
        assert_eq!(LauncherState::detect_top5_preset(&cfg), Top5Preset::MaxFps);
        assert_eq!(LauncherState::detect_dock_target(&cfg, Top5Preset::MaxFps), 0);

        cfg.active_profile = ActiveProfile::Template(SmartPreset::SeriesXBalanced);
        assert_eq!(LauncherState::detect_top5_preset(&cfg), Top5Preset::Performance);
        assert_eq!(LauncherState::detect_dock_target(&cfg, Top5Preset::Performance), 1);

        cfg.active_profile = ActiveProfile::Template(SmartPreset::SmartBalanced);
        assert_eq!(LauncherState::detect_top5_preset(&cfg), Top5Preset::Balanced);

        cfg.active_profile = ActiveProfile::Template(SmartPreset::Ps5ProQuality);
        cfg.ps5_pro_quality = true;
        assert_eq!(LauncherState::detect_top5_preset(&cfg), Top5Preset::TopNotchVisuals);
        assert_eq!(LauncherState::detect_dock_target(&cfg, Top5Preset::TopNotchVisuals), 2);

        cfg.active_profile = ActiveProfile::Custom;
        cfg.ps5_pro_quality = false;
        assert_eq!(LauncherState::detect_top5_preset(&cfg), Top5Preset::Custom);
        assert!(!LauncherState::is_stock_zero_intervention(&cfg));

        cfg.active_profile = ActiveProfile::Template(SmartPreset::StockClean);
        assert_eq!(LauncherState::detect_top5_preset(&cfg), Top5Preset::Custom);
        assert!(LauncherState::is_stock_zero_intervention(&cfg));
    }

    #[test]
    fn status_banner_uses_banner_timer_not_60fps_anim_timer() {
        let hw = HardwareProfile::default();
        let mut st = LauncherState::new_universal(
            hw,
            Some(RuntimeTarget::Larp),
            None,
            ops::HotkeySettings::default(),
        );
        for _ in 0..80 {
            st.step_animations(1.0 / 60.0);
        }
        assert!(!st.needs_animation_timer());
        assert!(!st.needs_banner_timer());

        st.status_banner = Some((
            "Saved preset".into(),
            true,
            Instant::now() + std::time::Duration::from_secs(5),
        ));
        assert!(
            !st.needs_animation_timer(),
            "static status_banner must NOT spin the 16ms 60 FPS animation timer"
        );
        assert!(st.needs_banner_timer());

        st.status_banner = Some((
            "Expired banner".into(),
            true,
            Instant::now() - std::time::Duration::from_millis(10),
        ));
        assert!(st.expire_timed_notices());
        assert!(!st.needs_banner_timer());
        assert!(!st.expire_timed_notices());

        st.copied_log_until = Some(Instant::now() + std::time::Duration::from_secs(3));
        assert!(!st.needs_animation_timer());
        assert!(st.needs_banner_timer());
    }
}
