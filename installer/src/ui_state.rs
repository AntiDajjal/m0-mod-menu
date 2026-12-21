//! Pure UI state, hit-testing geometry, download telemetry, and activity log model for the
//! Vice Glass Desktop Setup Launcher (`M0-Mod-Menu-Larp.exe`).

use std::path::PathBuf;
use std::time::Instant;

use m0_mod_menu::animator::damp;
use m0_mod_menu::config::{HardwareProfile, Language};
use m0_mod_menu::updater::UpdateState;

use crate::ops;

/// Logical DIP dimensions (`900x620` modern wide glass layout, scaled crisply for 100%–200% DPI).
pub const BASE_W: i32 = 900;
pub const BASE_H: i32 = 620;
pub const TOPBAR_H: i32 = 44;
pub const SIDEBAR_W: i32 = 176;
pub const CONTENT_X: i32 = SIDEBAR_W;
pub const CONTENT_W: i32 = BASE_W - SIDEBAR_W;
pub const DRAWER_MAX_H: i32 = 220;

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
    /// `M0-Mod-Menu-Larp.exe` — Full Larp Edition (Booster + Picture Studio + Trainer + Injector).
    LarpSetup,
    /// `M0-Vodka-Booster.exe` — Dedicated VODKA Edition (`skuza-oss/vodka`: root `vodka.exe`, `mods\`, `launcher-config.json`, VODKA `settings.ini`).
    VodkaBooster,
    /// `M0-VictoryBogdy-NVIDIA.exe` — Dedicated NVIDIA-oriented VIctory Bogdy Edition (`victory-amd.exe`, Streamline Crash Shield, Direct Play, `ENV_AMD.ps1` NVIDIA tuning, `nvprofile` heap fix).
    VictoryBogdyNvidia,
    /// `M0-Trainer-Only.exe` — Universal GTA VI Trainer & Picture Settings Injector for Darner, Victory, Foxhunter, Vodka, Larp, Clancy & all PC ports.
    TrainerOnly,
}

impl AppEdition {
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
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavTab {
    Dashboard = 0,
    Presets = 1,
    Standalone = 2,
    Keybinds = 3,
    Settings = 4,
    Benchmark = 5,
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
    BtnClose,
    BtnUpdatePill,
    NavDashboard,
    NavPresets,
    NavStandalone,
    NavKeybinds,
    NavSettings,
    NavBenchmark,
    BenchTargetMaxFps,
    BenchTargetMaxVisual,
    BenchTargetBalanced,
    BenchDepthQuick,
    BenchDepthThorough,
    BenchFpsFloorPrev,
    BenchFpsFloorNext,
    BenchVramHeadroomPrev,
    BenchVramHeadroomNext,
    BtnBenchStart,
    BtnBenchCancel,
    BtnBenchApplyWinner,
    BtnBenchExportReport,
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

pub const BENCH_FPS_FLOORS: &[f32] = &[30.0, 45.0, 60.0, 75.0, 90.0, 120.0];
pub const BENCH_VRAM_HEADROOMS_MB: &[u32] = &[512, 768, 1024, 1536, 2048];

#[derive(Clone, Debug)]
pub struct BenchmarkUiState {
    pub target: m0_mod_menu::live_bench::BenchTarget,
    pub depth: m0_mod_menu::live_bench::SweepDepth,
    pub target_fps_floor: f32,
    pub vram_headroom_mb: u32,
    pub running: bool,
    pub phase_label: String,
    pub trial_idx: u32,
    pub trial_total: u32,
    pub active_label: String,
    pub active_diff: String,
    pub live_metrics: m0_mod_menu::live_bench::TrialMetrics,
    pub baseline: Option<m0_mod_menu::live_bench::TrialRecord>,
    pub best_so_far: Option<m0_mod_menu::live_bench::TrialRecord>,
    pub last_report: Option<m0_mod_menu::live_bench::BenchmarkReport>,
    pub last_export_path: Option<String>,
    pub status_note: String,
    pub status_is_err: bool,
    pub progress_t: f32,
}

impl Default for BenchmarkUiState {
    fn default() -> Self {
        Self {
            target: m0_mod_menu::live_bench::BenchTarget::BestBalanced,
            depth: m0_mod_menu::live_bench::SweepDepth::Quick,
            target_fps_floor: 60.0,
            vram_headroom_mb: 768,
            running: false,
            phase_label: String::new(),
            trial_idx: 0,
            trial_total: 0,
            active_label: String::new(),
            active_diff: String::new(),
            live_metrics: m0_mod_menu::live_bench::TrialMetrics::default(),
            baseline: None,
            best_so_far: None,
            last_report: None,
            last_export_path: None,
            status_note: "Ready — launch VODKA or attach to running vodka.exe".into(),
            status_is_err: false,
            progress_t: 0.0,
        }
    }
}

impl BenchmarkUiState {
    pub fn progress_fraction(&self) -> f32 {
        if self.trial_total == 0 {
            if self.last_report.is_some() { 1.0 } else { 0.0 }
        } else {
            (self.trial_idx as f32 / self.trial_total as f32).clamp(0.0, 1.0)
        }
    }

    pub fn to_bench_config(&self) -> m0_mod_menu::live_bench::BenchConfig {
        m0_mod_menu::live_bench::BenchConfig {
            target: self.target,
            depth: self.depth,
            target_fps_floor: self.target_fps_floor,
            vram_headroom_mb: self.vram_headroom_mb,
            warmup_ms: self.depth.warmup_ms(),
            sample_ms: self.depth.sample_ms(),
            ..Default::default()
        }
    }

    pub fn step_fps_floor(&mut self, dir: i32) {
        let idx = BENCH_FPS_FLOORS
            .iter()
            .position(|&v| (v - self.target_fps_floor).abs() < 0.5)
            .unwrap_or(2);
        let next = (idx as i32 + dir).clamp(0, BENCH_FPS_FLOORS.len() as i32 - 1) as usize;
        self.target_fps_floor = BENCH_FPS_FLOORS[next];
    }

    pub fn step_vram_headroom(&mut self, dir: i32) {
        let idx = BENCH_VRAM_HEADROOMS_MB
            .iter()
            .position(|&v| v == self.vram_headroom_mb)
            .unwrap_or(1);
        let next = (idx as i32 + dir).clamp(0, BENCH_VRAM_HEADROOMS_MB.len() as i32 - 1) as usize;
        self.vram_headroom_mb = BENCH_VRAM_HEADROOMS_MB[next];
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
    pub bench: BenchmarkUiState,
    pub log_drawer_open: bool,
    pub log_unread_error: bool,
    pub log_scroll: usize,
    pub logs: Vec<LogEntry>,
    pub confirm_uninstall_open: bool,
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
}

impl LauncherState {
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
                if is_bogdy {
                    ops::is_m0_installed_bogdy(d)
                } else if is_vodka {
                    ops::is_m0_installed_vodka(d)
                } else {
                    ops::is_m0_installed(d)
                }
            });
        let optiscaler_detected = if standalone_only {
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
            bench: BenchmarkUiState::default(),
            log_drawer_open: false,
            log_unread_error: false,
            log_scroll: 0,
            logs: Vec::new(),
            confirm_uninstall_open: false,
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
            hit_rects: Vec::with_capacity(32),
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
                    "Select or drag & drop your VIctory Bogdy folder (containing victory-amd.exe or v2.5.0\\) to install M0 NVIDIA Booster.",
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

    pub fn nav_slot_target(&self) -> f32 {
        if self.is_standalone_only() {
            match self.active_tab {
                NavTab::Standalone | NavTab::Dashboard | NavTab::Presets | NavTab::Benchmark => 0.0,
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
            mod_menu_only: self.mod_menu_only,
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

        let target_modal = if self.confirm_uninstall_open { 1.0 } else { 0.0 };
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

        let t_bench = self.bench.progress_fraction();
        let next_bench = damp(self.bench.progress_t, t_bench, 12.0, dt);
        if (next_bench - self.bench.progress_t).abs() > 1e-4 {
            moved = true;
        }
        self.bench.progress_t = next_bench;

        if self.capturing_slot != 0 || self.download.active || self.bench.running {
            moved = true;
        }
        if let Some(until) = self.copied_log_until
            && Instant::now() >= until
        {
            self.copied_log_until = None;
            moved = true;
        }
        if let Some((_, _, until)) = self.status_banner
            && Instant::now() >= until
        {
            self.status_banner = None;
            moved = true;
        }
        moved
    }

    pub fn needs_animation_timer(&self) -> bool {
        (self.nav_pill_y - self.nav_slot_target()).abs() > 0.002
            || (self.drawer_t - if self.log_drawer_open { 1.0 } else { 0.0 }).abs() > 0.002
            || (self.modal_t - if self.confirm_uninstall_open { 1.0 } else { 0.0 }).abs() > 0.002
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
            || self.active_tab == NavTab::Keybinds
            || self.download.active
            || self.bench.running
            || (self.bench.progress_t - self.bench.progress_fraction()).abs() > 0.002
            || self.copied_log_until.is_some()
            || self.status_banner.is_some()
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
}
