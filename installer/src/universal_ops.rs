//! M0 Universal Launcher v3.0 — Multi-port runtime routing, Top 5 preset mapping,
//! real hardware VRAM/FPS telemetry estimation, real `BoostConfig` setting descriptors,
//! and SHA-256 verified legacy build scanner / consolidator with rollback backup.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use m0_mod_menu::amd_support::sha256_file;
use m0_mod_menu::config::{
    ActiveProfile, BoostConfig, DlssPresetMode, F10PictureTarget, FrameGeneratorChoiceMode,
    FsrFgVersionMode, GhPresetTier, HardwareProfile, NeuralClarityMode, PicturePreset,
    PictureSettings, ReflexMode, SmartPreset, UpscalerChoiceMode, VodkaSharpenerMode,
    golden_hour_fit_for_tier, golden_hour_preset_advice,
};

use crate::ops;
use crate::ui_state::AppEdition;

/// Active GTA VI PC port / runtime pipeline selected in the Universal Launcher Top Command Bar.
/// Existing discriminants `0..=4` stay stable for backward compatibility.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RuntimeTarget {
    Larp = 0,
    Vodka = 1,
    Bogdy = 2,
    Lmb = 3,
    TrainerOnly = 4,
    Tequila = 5,
    Suspect = 6,
    Mandy = 7,
    Leila = 8,
    Cnf = 9,
}

/// Number of concrete game ports (all `RuntimeTarget` variants except `TrainerOnly`).
pub const PORT_COUNT: usize = 9;

impl RuntimeTarget {
    pub const ALL: [RuntimeTarget; 10] = [
        RuntimeTarget::Larp,
        RuntimeTarget::Vodka,
        RuntimeTarget::Tequila,
        RuntimeTarget::Bogdy,
        RuntimeTarget::Suspect,
        RuntimeTarget::Lmb,
        RuntimeTarget::Cnf,
        RuntimeTarget::Mandy,
        RuntimeTarget::Leila,
        RuntimeTarget::TrainerOnly,
    ];

    /// Fixed slot index `0..PORT_COUNT` for per-port arrays (`uni_installed`, `port_updates`).
    /// Slots `0..=3` preserve the legacy Larp/Vodka/Bogdy/LMB order.
    pub const fn port_index(self) -> Option<usize> {
        match self {
            Self::Larp => Some(0),
            Self::Vodka => Some(1),
            Self::Bogdy => Some(2),
            Self::Lmb => Some(3),
            Self::Tequila => Some(4),
            Self::Suspect => Some(5),
            Self::Mandy => Some(6),
            Self::Leila => Some(7),
            Self::Cnf => Some(8),
            Self::TrainerOnly => None,
        }
    }

    pub const fn short_label(self) -> &'static str {
        match self {
            Self::Larp => "Larp",
            Self::Vodka => "Vodka",
            Self::Tequila => "Tequila",
            Self::Bogdy => "Bogdy",
            Self::Suspect => "Suspect",
            Self::Lmb => "LMB",
            Self::Cnf => "CNF",
            Self::Mandy => "Mandy",
            Self::Leila => "Leila",
            Self::TrainerOnly => "Trainer",
        }
    }

    pub const fn full_label(self, is_amd: bool) -> &'static str {
        match self {
            Self::Larp => "Larp Full Edition",
            Self::Vodka => "VODKA Booster",
            Self::Tequila => "Tequila RTX Parity",
            Self::Bogdy => {
                if is_amd {
                    "Bogdy AMD (FSR 4)"
                } else {
                    "Bogdy NVIDIA Pro"
                }
            }
            Self::Suspect => "VIctory Suspect",
            Self::Lmb => "LarpMoreBetter (LMB)",
            Self::Cnf => "CNF v2 (D3D12)",
            Self::Mandy => "Mandy PC Port",
            Self::Leila => "Leila Portable",
            Self::TrainerOnly => "Trainer Only (F4)",
        }
    }

    pub const fn dock_chip(self, is_amd: bool) -> &'static str {
        match self {
            Self::Larp => "Larp/bin/dxgi.dll",
            Self::Vodka => "Vodka/dxgi.dll",
            Self::Tequila => "Tequila/mods/M0",
            Self::Bogdy => {
                if is_amd {
                    "Bogdy AMD (ENV_AMD)"
                } else {
                    "Bogdy NV (Streamline)"
                }
            }
            Self::Suspect => "Suspect/mods/M0",
            Self::Lmb => "LMB mods\\M0ModMenu.dll",
            Self::Cnf => "CNF/bin/dxgi.dll",
            Self::Mandy => "Mandy/mods/M0",
            Self::Leila => "Leila/mods/M0 (Isolated)",
            Self::TrainerOnly => "Trainer Only (F4)",
        }
    }

    pub const fn legacy_kind(self) -> &'static str {
        match self {
            Self::Larp => "larp",
            Self::Vodka => "vodka",
            Self::Tequila => "tequila",
            Self::Bogdy => "bogdy",
            Self::Suspect => "suspect",
            Self::Lmb => "lmb",
            Self::Cnf => "cnf",
            Self::Mandy => "mandy",
            Self::Leila => "leila",
            Self::TrainerOnly => "trainer",
        }
    }

    pub const fn to_legacy_edition(self) -> AppEdition {
        match self {
            Self::Larp | Self::Tequila | Self::Suspect | Self::Mandy | Self::Cnf => {
                AppEdition::LarpSetup
            }
            Self::Vodka => AppEdition::VodkaBooster,
            Self::Bogdy => AppEdition::VictoryBogdyNvidia,
            Self::Lmb => AppEdition::LarpMoreBetter,
            Self::Leila | Self::TrainerOnly => AppEdition::TrainerOnly,
        }
    }

    pub const fn from_edition(ed: AppEdition) -> Self {
        match ed {
            AppEdition::Universal | AppEdition::LarpSetup => Self::Larp,
            AppEdition::VodkaBooster => Self::Vodka,
            AppEdition::VictoryBogdyNvidia => Self::Bogdy,
            AppEdition::LarpMoreBetter => Self::Lmb,
            AppEdition::TrainerOnly => Self::TrainerOnly,
        }
    }

    pub fn from_cli(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "larp" | "larpcity" => Some(Self::Larp),
            "vodka" | "vodka-continued" => Some(Self::Vodka),
            "tequila" => Some(Self::Tequila),
            "bogdy" | "victory" | "brodgy" => Some(Self::Bogdy),
            "suspect" | "victory-suspect" => Some(Self::Suspect),
            "lmb" | "larpmorebetter" | "larp-more-better" => Some(Self::Lmb),
            "cnf" | "cnf-v2" | "cnfv2" => Some(Self::Cnf),
            "mandy" => Some(Self::Mandy),
            "leila" => Some(Self::Leila),
            "trainer" | "trainer-only" | "f4" | "standalone" => Some(Self::TrainerOnly),
            _ => None,
        }
    }
}

/// Auto-detected installation paths across all supported GTA VI PC ports.
#[derive(Clone, Debug, Default)]
pub struct UniversalPaths {
    pub larp: Option<PathBuf>,
    pub vodka: Option<PathBuf>,
    pub tequila: Option<PathBuf>,
    pub bogdy: Option<PathBuf>,
    pub suspect: Option<PathBuf>,
    pub lmb: Option<PathBuf>,
    pub cnf: Option<PathBuf>,
    pub mandy: Option<PathBuf>,
    pub leila: Option<PathBuf>,
}

impl UniversalPaths {
    pub fn auto_detect_all() -> Self {
        Self {
            larp: ops::auto_detect_larp_dir(),
            vodka: ops::auto_detect_vodka_dir(),
            tequila: ops::auto_detect_tequila_dir(),
            bogdy: ops::auto_detect_bogdy_dir(),
            suspect: ops::auto_detect_suspect_dir(),
            lmb: ops::auto_detect_lmb_dir(),
            cnf: ops::auto_detect_cnf_dir(),
            mandy: ops::auto_detect_mandy_dir(),
            leila: ops::auto_detect_leila_dir(),
        }
    }

    pub fn get(&self, rt: RuntimeTarget) -> Option<&Path> {
        match rt {
            RuntimeTarget::Larp => self.larp.as_deref(),
            RuntimeTarget::Vodka => self.vodka.as_deref(),
            RuntimeTarget::Tequila => self.tequila.as_deref(),
            RuntimeTarget::Bogdy => self.bogdy.as_deref(),
            RuntimeTarget::Suspect => self.suspect.as_deref(),
            RuntimeTarget::Lmb => self.lmb.as_deref(),
            RuntimeTarget::Cnf => self.cnf.as_deref(),
            RuntimeTarget::Mandy => self.mandy.as_deref(),
            RuntimeTarget::Leila => self.leila.as_deref(),
            RuntimeTarget::TrainerOnly => None,
        }
    }

    pub fn set(&mut self, rt: RuntimeTarget, path: Option<PathBuf>) {
        match rt {
            RuntimeTarget::Larp => self.larp = path,
            RuntimeTarget::Vodka => self.vodka = path,
            RuntimeTarget::Tequila => self.tequila = path,
            RuntimeTarget::Bogdy => self.bogdy = path,
            RuntimeTarget::Suspect => self.suspect = path,
            RuntimeTarget::Lmb => self.lmb = path,
            RuntimeTarget::Cnf => self.cnf = path,
            RuntimeTarget::Mandy => self.mandy = path,
            RuntimeTarget::Leila => self.leila = path,
            RuntimeTarget::TrainerOnly => {}
        }
    }

    pub fn best_default_runtime(&self) -> RuntimeTarget {
        if self.larp.is_some() {
            RuntimeTarget::Larp
        } else if self.vodka.is_some() {
            RuntimeTarget::Vodka
        } else if self.tequila.is_some() {
            RuntimeTarget::Tequila
        } else if self.bogdy.is_some() {
            RuntimeTarget::Bogdy
        } else if self.suspect.is_some() {
            RuntimeTarget::Suspect
        } else if self.lmb.is_some() {
            RuntimeTarget::Lmb
        } else if self.cnf.is_some() {
            RuntimeTarget::Cnf
        } else if self.mandy.is_some() {
            RuntimeTarget::Mandy
        } else if self.leila.is_some() {
            RuntimeTarget::Leila
        } else {
            RuntimeTarget::Larp
        }
    }

    pub fn detected_count(&self) -> usize {
        [
            &self.larp,
            &self.vodka,
            &self.tequila,
            &self.bogdy,
            &self.suspect,
            &self.lmb,
            &self.cnf,
            &self.mandy,
            &self.leila,
        ]
        .iter()
        .filter(|p| p.is_some())
        .count()
    }
}

/// Effective DLSS 5 (`neural_rendering` + NeuralScreen) status for a specific build & GPU.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuildDlss5Status {
    Enabled,
    Disabled,
    UnsupportedBuild,
    NonNvidiaGpu,
}

/// Computes whether DLSS 5 is active, disabled, or unsupported for the given port & hardware.
pub fn build_dlss5_status(
    rt: RuntimeTarget,
    cfg: &BoostConfig,
    hw: &HardwareProfile,
    bogdy_amd_only: bool,
) -> BuildDlss5Status {
    if !hw.is_nvidia {
        return BuildDlss5Status::NonNvidiaGpu;
    }
    if matches!(
        rt,
        RuntimeTarget::Cnf | RuntimeTarget::Lmb | RuntimeTarget::Leila
    ) || (rt == RuntimeTarget::Bogdy && bogdy_amd_only)
    {
        return BuildDlss5Status::UnsupportedBuild;
    }
    if cfg.dlss5_enabled || (cfg.ultra_rt_visuals && !cfg.dlss5_neural_opt_out) {
        BuildDlss5Status::Enabled
    } else {
        BuildDlss5Status::Disabled
    }
}

/// Top 5 Graphics Presets featured in the prominent slanted preset bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Top5Preset {
    MaxFps = 0,
    Performance = 1,
    Balanced = 2,
    TopNotchVisuals = 3,
    Custom = 4,
}

impl Top5Preset {
    pub const ALL: [Top5Preset; 5] = [
        Top5Preset::MaxFps,
        Top5Preset::Performance,
        Top5Preset::Balanced,
        Top5Preset::TopNotchVisuals,
        Top5Preset::Custom,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::MaxFps => "Max FPS",
            Self::Performance => "Performance",
            Self::Balanced => "Balanced",
            Self::TopNotchVisuals => "Top-Notch",
            Self::Custom => "Custom",
        }
    }

    pub const fn subtitle(self) -> &'static str {
        match self {
            Self::MaxFps => "Series S • Low Latency",
            Self::Performance => "High FPS • Crisp Scale",
            Self::Balanced => "Auto-Tune • Smart Mix",
            Self::TopNotchVisuals => "Ultra RT • Full Visuals",
            Self::Custom => "Manual Fine-Tuning",
        }
    }

    pub const fn to_preset_choice(self) -> ops::PresetChoice {
        match self {
            Self::MaxFps => ops::PresetChoice::MaxFpsSeriesS,
            Self::Performance => ops::PresetChoice::SeriesXBalanced,
            Self::Balanced => ops::PresetChoice::SmartBalanced,
            Self::TopNotchVisuals => ops::PresetChoice::MaxVisualsRt,
            Self::Custom => ops::PresetChoice::KeepCurrent,
        }
    }

    pub fn from_preset_choice(choice: ops::PresetChoice) -> Self {
        match choice {
            ops::PresetChoice::MaxFpsSeriesS | ops::PresetChoice::LowVramSafe => Self::MaxFps,
            ops::PresetChoice::SeriesXBalanced => Self::Performance,
            ops::PresetChoice::SmartBalanced | ops::PresetChoice::StockClean => Self::Balanced,
            ops::PresetChoice::MaxVisualsRt
            | ops::PresetChoice::Ps5ProQuality
            | ops::PresetChoice::MaxRtSeriesX2k
            | ops::PresetChoice::MaxRtSeriesS2k
            | ops::PresetChoice::MaxRtSeriesX4k
            | ops::PresetChoice::MaxRtSeriesS4k
            | ops::PresetChoice::Dlss5Neural => Self::TopNotchVisuals,
            ops::PresetChoice::KeepCurrent => Self::Custom,
        }
    }

    /// Applies this Top 5 preset to a live `BoostConfig`, respecting detected GPU vendor, VRAM,
    /// and Golden Hour speed-class / `BUSY` CPU/RAM guards.
    pub fn apply_to_config(self, cfg: &mut BoostConfig, hw: &HardwareProfile) {
        let adv = golden_hour_preset_advice(hw);
        match self {
            Self::MaxFps => {
                cfg.apply_preset(SmartPreset::MaxFpsSeriesS, hw);
                // Preserve SmartPreset::MaxFpsSeriesS's resolution- & low-Hz-aware target
                // (never blindly force 1080p + 2x FG on 1440p/4K or 60 Hz displays).
                cfg.ultra_rt_visuals = false;
                cfg.ps5_pro_quality = false;
                cfg.dlss5_enabled = false;
                cfg.vodka_sharpener = VodkaSharpenerMode::Rcas;
                cfg.gh_rt_gi_ultra = false;
                cfg.gh_rr_raw = false;
                cfg.gh_rr_coat = true;
                cfg.gh_skip_aim_prefetch = true;
                cfg.gh_wave_folded = true;
                cfg.gh_d16_bias = true;
                cfg.gh_record_room = true;
                cfg.vodka_ray_reconstruction = false;
                cfg.vodka_draw_scale_pct = 75;
                cfg.vodka_crowd_density_pct = 75;
                cfg.vodka_traffic_density_pct = 75;
                if hw.is_nvidia {
                    cfg.reflex_mode = ReflexMode::Reflex1;
                } else if hw.is_amd {
                    cfg.amd_antilag2 = true;
                }
            }
            Self::Performance => {
                cfg.apply_preset(SmartPreset::SeriesXBalanced, hw);
                cfg.ultra_rt_visuals = false;
                cfg.ps5_pro_quality = false;
                cfg.vodka_sharpener = VodkaSharpenerMode::Rcas;
                cfg.gh_rt_gi_ultra = false;
                cfg.gh_rr_raw = false;
                cfg.gh_rr_coat = true;
                cfg.gh_skip_aim_prefetch = true;
                cfg.gh_wave_folded = true;
                cfg.gh_d16_bias = true;
                cfg.gh_record_room = true;
                cfg.vodka_ray_reconstruction = adv.upscaler == "dlss-rr";
                cfg.vodka_draw_scale_pct = 85;
                if adv.limit_busy_rows {
                    cfg.vodka_crowd_density_pct = 75;
                    cfg.vodka_traffic_density_pct = 75;
                }
                if hw.is_nvidia {
                    cfg.upscaler_choice = UpscalerChoiceMode::Dlss;
                    cfg.frame_generator_choice = FrameGeneratorChoiceMode::Dlss;
                    cfg.reflex_mode = ReflexMode::Reflex1;
                } else if hw.is_amd {
                    cfg.upscaler_choice = UpscalerChoiceMode::Fsr;
                    cfg.frame_generator_choice = FrameGeneratorChoiceMode::Fsr;
                    cfg.amd_antilag2 = true;
                }
            }
            Self::Balanced => {
                cfg.apply_preset(SmartPreset::SmartBalanced, hw);
                cfg.vodka_sharpener = VodkaSharpenerMode::Rcas;
                cfg.vodka_draw_scale_pct = 100;
                let low_hz = hw.is_low_refresh_panel();
                cfg.f10_picture_target = match adv.tier {
                    GhPresetTier::Light => {
                        if hw.display_res_tier() >= 1440 {
                            if low_hz {
                                F10PictureTarget::SeriesS1440NoFg
                            } else {
                                F10PictureTarget::SeriesS1440Quality2xFg
                            }
                        } else if low_hz {
                            F10PictureTarget::SeriesS1080NoFg
                        } else {
                            F10PictureTarget::SeriesS1080Quality2xFg
                        }
                    }
                    GhPresetTier::Balanced | GhPresetTier::High => {
                        if low_hz {
                            F10PictureTarget::SeriesX1440NoFg
                        } else {
                            F10PictureTarget::SeriesX1440Quality2xFg
                        }
                    }
                    GhPresetTier::Max => {
                        if hw.display_res_tier() >= 2160 {
                            if low_hz {
                                F10PictureTarget::SeriesX4kNoFg
                            } else {
                                F10PictureTarget::SeriesX4kQuality3xFg
                            }
                        } else if low_hz {
                            F10PictureTarget::SeriesX1440NoFg
                        } else {
                            F10PictureTarget::SeriesX1440Quality2xFg
                        }
                    }
                };
            }
            Self::TopNotchVisuals => {
                cfg.apply_preset(SmartPreset::MaxVisualsRt, hw);
                cfg.ultra_rt_visuals = true;
                cfg.vodka_ray_reconstruction =
                    !hw.is_amd && (hw.vram_mb == 0 || hw.vram_mb >= 8_000);
                cfg.gh_rr_raw = true;
                cfg.gh_rr_coat = true;
                cfg.gh_rt_gi_ultra = hw.vram_mb == 0 || hw.vram_mb >= 14_500;
                cfg.gh_skip_aim_prefetch = true;
                cfg.gh_wave_folded = true;
                cfg.gh_d16_bias = true;
                cfg.gh_record_room = true;
                cfg.vodka_draw_scale_pct = 100;
                cfg.vodka_sharpener = VodkaSharpenerMode::Rcas;
                cfg.neural_clarity = NeuralClarityMode::Crisp;
                if hw.is_nvidia {
                    cfg.upscaler_choice = UpscalerChoiceMode::Dlss;
                    cfg.dlss_preset = if hw.supports_dlss_fg() {
                        DlssPresetMode::ModelM
                    } else {
                        DlssPresetMode::ModelK
                    };
                } else if hw.is_amd {
                    cfg.upscaler_choice = UpscalerChoiceMode::Fsr;
                    cfg.fsr_fg_version = FsrFgVersionMode::V402;
                }
            }
            Self::Custom => {
                cfg.active_profile = ActiveProfile::Custom;
            }
        }
    }
}

/// Real hardware-probed VRAM budget & projected FPS estimate derived from `BoostConfig` + `HardwareProfile`.
#[derive(Clone, Copy, Debug)]
pub struct TelemetryEstimate {
    pub vram_low_gb: f32,
    pub vram_high_gb: f32,
    pub vram_total_gb: f32,
    pub vram_pct: u8,
    pub est_fps: u32,
    pub latency_label: &'static str,
}

pub fn estimate_vram_and_fps(
    cfg: &BoostConfig,
    hw: &HardwareProfile,
    rt: RuntimeTarget,
) -> TelemetryEstimate {
    let total_gb = (hw.vram_gb_rounded().max(4) as f32).max(4.0);
    let mut vram: f32 = 5.6;

    // Console quality target & resolution tier
    if cfg.ps5_pro_quality {
        vram += 2.2;
    } else if matches!(
        cfg.f10_picture_target,
        F10PictureTarget::SeriesX1440Quality2xFg
            | F10PictureTarget::SeriesX4kQuality3xFg
            | F10PictureTarget::SeriesX1440MaxRtDlss5
            | F10PictureTarget::SeriesX4kMaxRtDlss5
    ) {
        vram += 1.3;
    }
    if hw.display_res_tier() >= 2160 {
        vram += 2.2;
    } else if hw.display_res_tier() >= 1440 {
        vram += 0.8;
    }

    // Ray tracing & neural denoising
    if cfg.ultra_rt_visuals {
        vram += 2.1;
        if cfg.gh_rt_gi_ultra {
            vram += 0.55;
        }
    }
    if cfg.vodka_ray_reconstruction {
        vram += 0.4;
    }
    if cfg.gh_rr_raw && (cfg.vodka_ray_reconstruction || cfg.ultra_rt_visuals) {
        vram += 0.15;
    }
    if build_dlss5_status(rt, cfg, hw, false) == BuildDlss5Status::Enabled {
        vram += 0.9;
    }

    // Frame Generation overhead
    let target_fg_active = matches!(
        cfg.f10_picture_target,
        F10PictureTarget::SeriesS1080Quality2xFg
            | F10PictureTarget::SeriesS1440Quality2xFg
            | F10PictureTarget::SeriesX1080Quality2xFg
            | F10PictureTarget::SeriesX1440Quality2xFg
            | F10PictureTarget::SeriesX4kQuality3xFg
    );
    let fg_active = cfg.dlss5_fg_mult >= 2
        || target_fg_active
        || matches!(
            cfg.frame_generator_choice,
            FrameGeneratorChoiceMode::Dlss
                | FrameGeneratorChoiceMode::Fsr
                | FrameGeneratorChoiceMode::Mvfg
                | FrameGeneratorChoiceMode::Xess
        );
    if fg_active && !cfg.bogdy_streamline_shield {
        vram += match cfg.dlss5_fg_mult {
            4..=6 => 0.95,
            3 => 0.75,
            _ => 0.55,
        };
    }

    // Explicit streaming/RT budgets
    if cfg.kept_mips_mb >= 2048 {
        vram += 0.7;
    } else if cfg.kept_mips_mb >= 1024 {
        vram += 0.3;
    }
    if cfg.rt_positions_mb >= 2048 {
        vram += 0.6;
    }

    if cfg.mod_menu_only || rt == RuntimeTarget::TrainerOnly {
        vram = (vram - 1.4).max(4.2);
    }

    let low = (vram - 0.35).clamp(3.8, total_gb.max(4.0));
    let high = (vram + 0.45).clamp(low + 0.3, total_gb + 1.5);
    let pct = ((high / total_gb) * 100.0).clamp(5.0, 100.0).round() as u8;

    // Projected FPS based on real GPU VRAM tier, resolution, RT, and FG
    let mut base_fps: f32 = if hw.vram_mb >= 20_000 {
        118.0
    } else if hw.vram_mb >= 14_500 {
        92.0
    } else if hw.vram_mb >= 10_500 {
        72.0
    } else {
        56.0
    };
    if hw.display_res_tier() >= 2160 {
        base_fps *= 0.68;
    } else if hw.display_res_tier() <= 1080 {
        base_fps *= 1.24;
    }
    if matches!(
        cfg.f10_picture_target,
        F10PictureTarget::SeriesS1080Quality2xFg
            | F10PictureTarget::SeriesS1440Quality2xFg
            | F10PictureTarget::SeriesS1080NoFg
            | F10PictureTarget::SeriesS1440NoFg
    ) {
        base_fps *= 1.08;
    }
    if cfg.vodka_draw_scale_pct > 0 && cfg.vodka_draw_scale_pct < 100 {
        let scale = cfg.vodka_draw_scale_pct.clamp(50, 100) as f32;
        base_fps *= (100.0 / scale).powf(0.55);
    }
    if cfg.ultra_rt_visuals {
        base_fps *= 0.78;
        if cfg.gh_rt_gi_ultra {
            base_fps *= 0.91;
        }
    }
    if cfg.gh_rr_raw && (cfg.vodka_ray_reconstruction || cfg.ultra_rt_visuals) {
        base_fps *= 0.97;
    }
    if cfg.ps5_pro_quality {
        base_fps *= 0.88;
    }
    if matches!(cfg.upscaler_choice, UpscalerChoiceMode::Off) {
        base_fps *= 0.74;
    }
    if cfg.vodka_async_compute || cfg.keep_world_load {
        base_fps *= 1.05;
    }
    let mult: f32 = if cfg.mod_menu_only || cfg.bogdy_streamline_shield {
        1.0
    } else {
        match cfg.dlss5_fg_mult {
            6 => 3.4,
            5 => 3.0,
            4 => 2.65,
            3 => 2.15,
            2 => 1.72,
            _ if fg_active => 1.68,
            _ => 1.0,
        }
    };
    let mut est_fps = (base_fps * mult).round().max(30.0) as u32;
    let cap = if cfg.fps_cap > 0 {
        cfg.fps_cap
    } else if hw.display_hz >= 60 {
        hw.display_hz
    } else {
        240
    };
    est_fps = est_fps.min(cap);

    let latency_label = if hw.is_nvidia && matches!(cfg.reflex_mode, ReflexMode::Reflex2FrameWarp) {
        "Ultra-Low (Reflex 2)"
    } else if hw.is_nvidia && matches!(cfg.reflex_mode, ReflexMode::Reflex1) {
        "Low (Reflex + Boost)"
    } else if hw.is_amd && cfg.amd_antilag2 {
        "Low (Anti-Lag 2)"
    } else if fg_active {
        "Balanced (FG Paced)"
    } else {
        "Standard"
    };

    TelemetryEstimate {
        vram_low_gb: (low * 10.0).round() / 10.0,
        vram_high_gb: (high * 10.0).round() / 10.0,
        vram_total_gb: total_gb,
        vram_pct: pct,
        est_fps,
        latency_label,
    }
}

/// Sub-tabs inside the Graphics view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GraphicsSubTab {
    All = 0,
    ImageQuality = 1,
    RayTracing = 2,
    FrameGen = 3,
    DisplayPicture = 4,
}

impl GraphicsSubTab {
    pub const ALL: [GraphicsSubTab; 5] = [
        Self::All,
        Self::ImageQuality,
        Self::RayTracing,
        Self::FrameGen,
        Self::DisplayPicture,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::All => "All Graphics",
            Self::ImageQuality => "Image Quality",
            Self::RayTracing => "Ray Tracing",
            Self::FrameGen => "Frame Gen",
            Self::DisplayPicture => "Display & Picture",
        }
    }
}

/// Sub-tabs inside the External Fine-Tuning view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TuningSubTab {
    All = 0,
    EngineBooster = 1,
    CpuMemHdr = 2,
    DllSafety = 3,
}

impl TuningSubTab {
    pub const ALL: [TuningSubTab; 4] = [
        Self::All,
        Self::EngineBooster,
        Self::CpuMemHdr,
        Self::DllSafety,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::All => "All Fine-Tuning",
            Self::EngineBooster => "Engine & Booster",
            Self::CpuMemHdr => "CPU / Mem / HDR",
            Self::DllSafety => "DLL Proxy & Safety",
        }
    }
}

/// Strongly-typed identifier for every interactive Graphics & External Fine-Tuning setting row.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SettingId {
    // Graphics -> Image Quality
    ConsoleTarget,
    UpscalerEngine,
    DlssPreset,
    Dlss5Neural,
    Dlss5Profile,
    Dlss5Style,
    Dlss5Intensity,
    Dlss5WorkScale,
    Dlss5NrPasses,
    Dlss5NrInterval,
    Dlss5NrPreset,
    Dlss5Stabilizer,
    Dlss5SkinProtect,
    Dlss5ArchSpoof,
    NvidiaShadowReplace,
    SharpenerFilter,
    NeuralClarity,
    VodkaDrawScale,
    VodkaCrowdDensity,
    VodkaTrafficDensity,
    // Graphics -> Ray Tracing
    UltraRtVisuals,
    RayReconstruction,
    GhRrRaw,
    GhRrCoat,
    GhRtGiUltra,
    RtPositionsPool,
    AmdCrashShield,
    KeepGameTaa,
    // Graphics -> Frame Gen
    FrameGenBackend,
    FrameGenMult,
    MfgUnlocker,
    FsrFgVersion,
    FgHudless,
    FgPaceMade,
    BogdyStreamlineShield,
    Dlss5FgLite,
    Dlss5FgUiProtect,
    Dlss5GpuWaitCapture,
    // Graphics -> Display & Picture Studio
    LowLatency,
    ReflexSleep,
    Reflex2AntiSmear,
    Reflex2DrawAhead,
    DisplayMode,
    BorderlessFlip,
    StretchAspect,
    FpsCap,
    VodkaVsync,
    VodkaHideBanner,
    PicturePreset,
    MotionRcas,
    MotionRcasStrength,
    PictureSharpen,
    PictureClarity,
    PictureDehaze,
    PictureBrightness,
    PictureContrast,
    PictureGamma,
    PictureShadowLift,
    PictureVibrance,
    PictureSaturation,
    PictureTemp,
    PictureAntiVignette,
    PictureSplitCompare,
    // Tuning -> Engine & Booster
    InjectEnabled,
    DspReverbBypass,
    KeepDrawnPipelines,
    KeepWorldLoad,
    KeepGraphicsPipelines,
    QuadPrewarm,
    HostFloatFast,
    TextureAtCache,
    CopyMemo,
    DescriptorStripes,
    PipelineWaitMs,
    WaitSpinUs,
    PreloadThreads,
    PipelineHoldPrio,
    SubrenderWorkers,
    AmdInlineSmallCopies,
    EvenPacing,
    ResidencyPriority,
    NoTearing,
    WeatherFix,
    GhSkipAimPrefetch,
    GhWaveFolded,
    GhD16Bias,
    GhRecordRoom,
    VodkaAsyncCompute,
    FsrAutoExposure,
    LiveGovernor,
    AudioGuardXma,
    ProcessPriority,
    CompilerThrottle,
    RenderThreadPrio,
    DstorageThreadPrio,
    // Tuning -> CPU / Mem / HDR
    CoresMode,
    AutoHdr10,
    AutoVramTuning,
    StreamBudgetMb,
    CardBudgetMb,
    AliasShare,
    KeptMipsMb,
    NvapiCvv,
    MemoryOrphans,
    KeepRamGb,
    DstorageStagingMb,
    DstorageWorkers,
    DstorageCacheGb,
    DisableEcoQos,
    HighResTimer,
    KeepAwake,
    // Tuning -> DLL Proxy & Safety
    F4OnlyMode,
    InputHooks,
    HudEnabled,
    HudSparkline,
    HudCorner,
    UiScale,
    PromptsMode,
    MouseCamera,
    KeyboardDriving,
    FlightMouse,
    DsTriggers,
    TrainerCompat,
    LarpPerfOverlay,
    MouseNav,
    QuickHotkeys,
    GhNativeMenu,
    AutoCheckUpdates,
    AutoInstallUpdates,
    CloseOnPlay,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlKind {
    Toggle,
    Cycle,
}

#[derive(Clone, Copy, Debug)]
pub struct SettingSpec {
    pub id: SettingId,
    pub is_tuning: bool,
    pub gfx_sub: GraphicsSubTab,
    pub tune_sub: TuningSubTab,
    pub group: &'static str,
    pub label: &'static str,
    pub badge: &'static str,
    pub kind: ControlKind,
    pub desc: &'static str,
    pub fps_impact: &'static str,
    pub vram_delta: &'static str,
}

pub const ALL_SETTINGS: &[SettingSpec] = &[
    // --- Graphics: Image Quality ---
    SettingSpec {
        id: SettingId::ConsoleTarget,
        is_tuning: false,
        gfx_sub: GraphicsSubTab::ImageQuality,
        tune_sub: TuningSubTab::All,
        group: "CONSOLE & IMAGE QUALITY",
        label: "Console Quality Target",
        badge: "F10",
        kind: ControlKind::Cycle,
        desc: "Selects base Series S, Series X, or PS5 Pro geometry, shadow cascades, and draw distance before PC upscaling overrides apply.",
        fps_impact: "High",
        vram_delta: "+1.3 to +2.2 GB",
    },
    SettingSpec {
        id: SettingId::UpscalerEngine,
        is_tuning: false,
        gfx_sub: GraphicsSubTab::ImageQuality,
        tune_sub: TuningSubTab::All,
        group: "CONSOLE & IMAGE QUALITY",
        label: "Upscaler Engine (LARP_UPSCALER)",
        badge: "ADAPTIVE",
        kind: ControlKind::Cycle,
        desc: "Vendor-safe upscaler pipeline: binds NVIDIA DLSS on RTX, AMD FSR 4.1.2 / 3.1.6 on Radeon, or DittoSR/XeSS without separate builds.",
        fps_impact: "Very High",
        vram_delta: "-0.6 GB vs Native",
    },
    SettingSpec {
        id: SettingId::DlssPreset,
        is_tuning: false,
        gfx_sub: GraphicsSubTab::ImageQuality,
        tune_sub: TuningSubTab::All,
        group: "CONSOLE & IMAGE QUALITY",
        label: "NVIDIA NGX DLSS Preset",
        badge: "NVIDIA",
        kind: ControlKind::Cycle,
        desc: "Pins the NVIDIA NGX super-resolution model (Preset M recommended for crisp motion stability on Bogdy/Larp/VODKA).",
        fps_impact: "Low",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::Dlss5Neural,
        is_tuning: false,
        gfx_sub: GraphicsSubTab::ImageQuality,
        tune_sub: TuningSubTab::All,
        group: "CONSOLE & IMAGE QUALITY",
        label: "Headless DLSS 5 Neural Rendering",
        badge: "NS v2.7.1",
        kind: ControlKind::Toggle,
        desc: "Engages official NeuralScreen v2.7.1 headless 10-bit DDA neural rendering & NVOFA optical flow on NVIDIA RTX GPUs.",
        fps_impact: "Medium (+Visuals)",
        vram_delta: "+0.9 GB",
    },
    SettingSpec {
        id: SettingId::Dlss5Profile,
        is_tuning: false,
        gfx_sub: GraphicsSubTab::ImageQuality,
        tune_sub: TuningSubTab::All,
        group: "DLSS 5 NEURALSCREEN CONTROLS",
        label: "DLSS 5 Neural Profile",
        badge: "NVIDIA",
        kind: ControlKind::Cycle,
        desc: "Selects NeuralScreen calibration preset (Faithful, Natural, Cinematic, Overdrive, or Cascade Balanced).",
        fps_impact: "Medium",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::Dlss5Style,
        is_tuning: false,
        gfx_sub: GraphicsSubTab::ImageQuality,
        tune_sub: TuningSubTab::All,
        group: "DLSS 5 NEURALSCREEN CONTROLS",
        label: "DLSS 5 Look Style (DLSSNR.Style)",
        badge: "NVIDIA",
        kind: ControlKind::Cycle,
        desc: "Chooses NeuralScreen tone & detail kernel: Sharp (Default), Natural, or Cinematic.",
        fps_impact: "None",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::Dlss5Intensity,
        is_tuning: false,
        gfx_sub: GraphicsSubTab::ImageQuality,
        tune_sub: TuningSubTab::All,
        group: "DLSS 5 NEURALSCREEN CONTROLS",
        label: "DLSS 5 Neural Intensity",
        badge: "NVIDIA",
        kind: ControlKind::Cycle,
        desc: "Controls blend intensity of NeuralScreen lighting and detail synthesis (0%–100%).",
        fps_impact: "None",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::Dlss5WorkScale,
        is_tuning: false,
        gfx_sub: GraphicsSubTab::ImageQuality,
        tune_sub: TuningSubTab::All,
        group: "DLSS 5 NEURALSCREEN CONTROLS",
        label: "DLSS 5 Neural Work Scale",
        badge: "PERF",
        kind: ControlKind::Cycle,
        desc: "Internal NeuralScreen working resolution scale (50%–100%); lowering boosts FPS via matched residual composite.",
        fps_impact: "High",
        vram_delta: "±0.4 GB",
    },
    SettingSpec {
        id: SettingId::Dlss5NrPasses,
        is_tuning: false,
        gfx_sub: GraphicsSubTab::ImageQuality,
        tune_sub: TuningSubTab::All,
        group: "DLSS 5 NEURALSCREEN CONTROLS",
        label: "DLSS 5 NR Cascade Passes",
        badge: "1x-3x",
        kind: ControlKind::Cycle,
        desc: "Number of Neural Rendering passes (1x Fast/Low VRAM, 2x Cascade, 3x Deep Multipass).",
        fps_impact: "High",
        vram_delta: "+0.3 to +0.8 GB",
    },
    SettingSpec {
        id: SettingId::Dlss5NrInterval,
        is_tuning: false,
        gfx_sub: GraphicsSubTab::ImageQuality,
        tune_sub: TuningSubTab::All,
        group: "DLSS 5 NEURALSCREEN CONTROLS",
        label: "DLSS 5 NR Frame Interval",
        badge: "REPROJ",
        kind: ControlKind::Cycle,
        desc: "Runs full NR every 1st, 2nd, or 3rd frame and motion-reprojects intermediate frames for higher FPS.",
        fps_impact: "+25% to +60%",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::Dlss5NrPreset,
        is_tuning: false,
        gfx_sub: GraphicsSubTab::ImageQuality,
        tune_sub: TuningSubTab::All,
        group: "DLSS 5 NEURALSCREEN CONTROLS",
        label: "DLSS 5 NR Model Preset (NS_NR_PRESET)",
        badge: "FP8",
        kind: ControlKind::Cycle,
        desc: "Pins NR model weight preset: Auto, Preset A (Original), or Preset B (faster FP8 for Ada/Blackwell).",
        fps_impact: "+15% (FP8)",
        vram_delta: "-0.2 GB",
    },
    SettingSpec {
        id: SettingId::Dlss5Stabilizer,
        is_tuning: false,
        gfx_sub: GraphicsSubTab::ImageQuality,
        tune_sub: TuningSubTab::All,
        group: "DLSS 5 NEURALSCREEN CONTROLS",
        label: "DLSS 5 Temporal Edit Stabilizer",
        badge: "STABLE",
        kind: ControlKind::Toggle,
        desc: "Stabilizes neural lighting edits across camera motion to prevent flicker on foliage and facades.",
        fps_impact: "Low",
        vram_delta: "+0.1 GB",
    },
    SettingSpec {
        id: SettingId::Dlss5SkinProtect,
        is_tuning: false,
        gfx_sub: GraphicsSubTab::ImageQuality,
        tune_sub: TuningSubTab::All,
        group: "DLSS 5 NEURALSCREEN CONTROLS",
        label: "DLSS 5 Skin Tone Protection",
        badge: "FACES",
        kind: ControlKind::Toggle,
        desc: "Protects character faces and skin tones from over-sharpening during NeuralScreen passes.",
        fps_impact: "None",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::Dlss5ArchSpoof,
        is_tuning: false,
        gfx_sub: GraphicsSubTab::ImageQuality,
        tune_sub: TuningSubTab::All,
        group: "DLSS 5 NEURALSCREEN CONTROLS",
        label: "DLSS 5 GPU Arch Spoof (NS_ARCH_SPOOF)",
        badge: "RTX 40/30",
        kind: ControlKind::Cycle,
        desc: "Auto-enables NS_ARCH_SPOOF=1 on RTX 40/30/20 cards while staying native OFF on RTX 50 Blackwell.",
        fps_impact: "Compat",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::NvidiaShadowReplace,
        is_tuning: false,
        gfx_sub: GraphicsSubTab::ImageQuality,
        tune_sub: TuningSubTab::All,
        group: "DLSS 5 NEURALSCREEN CONTROLS",
        label: "NVIDIA Shadow Shader Fix (616-620)",
        badge: "RTX 50",
        kind: ControlKind::Cycle,
        desc: "Controls LARP_NVIDIA_SHADOW_REPLACE (-Od Blackwell / -O3 Full / Off) to eliminate shadow corruption.",
        fps_impact: "Visual Fix",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::SharpenerFilter,
        is_tuning: false,
        gfx_sub: GraphicsSubTab::ImageQuality,
        tune_sub: TuningSubTab::All,
        group: "CONSOLE & IMAGE QUALITY",
        label: "Upscaler Sharpener (RCAS / CAS)",
        badge: "VODKA",
        kind: ControlKind::Cycle,
        desc: "Selects post-upscale sharpening kernel (RCAS clean anti-ringing vs CAS micro-contrast) written directly to VODKA settings.ini.",
        fps_impact: "Negligible",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::NeuralClarity,
        is_tuning: false,
        gfx_sub: GraphicsSubTab::ImageQuality,
        tune_sub: TuningSubTab::All,
        group: "CONSOLE & IMAGE QUALITY",
        label: "Neural Clarity Shader",
        badge: "HLSL",
        kind: ControlKind::Cycle,
        desc: "Zero-restart DX12 post-upscale luma clarity pass for crisp foliage and distant skyline detail.",
        fps_impact: "< 1%",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::VodkaDrawScale,
        is_tuning: false,
        gfx_sub: GraphicsSubTab::ImageQuality,
        tune_sub: TuningSubTab::All,
        group: "VODKA NATIVE VISUAL KEYS",
        label: "VODKA Draw Scale (draw_scale)",
        badge: "VODKA",
        kind: ControlKind::Cycle,
        desc: "Direct VODKA settings.ini draw_scale percentage (50%–100%). Lowering boosts GPU FPS while preserving UI sharpness.",
        fps_impact: "Very High",
        vram_delta: "±0.8 GB",
    },
    SettingSpec {
        id: SettingId::VodkaCrowdDensity,
        is_tuning: false,
        gfx_sub: GraphicsSubTab::ImageQuality,
        tune_sub: TuningSubTab::All,
        group: "VODKA NATIVE VISUAL KEYS",
        label: "VODKA Crowd Density",
        badge: "VODKA",
        kind: ControlKind::Cycle,
        desc: "Controls pedestrian density in VODKA settings.ini. Lower values reduce CPU main-thread bottlenecks in dense city blocks.",
        fps_impact: "High (CPU)",
        vram_delta: "±0.3 GB",
    },
    SettingSpec {
        id: SettingId::VodkaTrafficDensity,
        is_tuning: false,
        gfx_sub: GraphicsSubTab::ImageQuality,
        tune_sub: TuningSubTab::All,
        group: "VODKA NATIVE VISUAL KEYS",
        label: "VODKA Traffic Density",
        badge: "VODKA",
        kind: ControlKind::Cycle,
        desc: "Controls ambient vehicle density in VODKA settings.ini for smoother highway frame pacing.",
        fps_impact: "Medium (CPU)",
        vram_delta: "±0.3 GB",
    },
    // --- Graphics: Ray Tracing ---
    SettingSpec {
        id: SettingId::UltraRtVisuals,
        is_tuning: false,
        gfx_sub: GraphicsSubTab::RayTracing,
        tune_sub: TuningSubTab::All,
        group: "RAY TRACING & LIGHTING",
        label: "Ultra RT GI & Reflections (MaxVisualsRt)",
        badge: "ULTRA RT",
        kind: ControlKind::Toggle,
        desc: "Enables full hardware RT global illumination, crisp reflections, full textures, negative mip-bias, and RCAS across VODKA, Bogdy & Larp.",
        fps_impact: "Very High",
        vram_delta: "+2.1 GB",
    },
    SettingSpec {
        id: SettingId::RayReconstruction,
        is_tuning: false,
        gfx_sub: GraphicsSubTab::RayTracing,
        tune_sub: TuningSubTab::All,
        group: "RAY TRACING & LIGHTING",
        label: "Ray Reconstruction (ray_reconstruction)",
        badge: "NEURAL RR",
        kind: ControlKind::Toggle,
        desc: "Replaces legacy RT denoisers with unified neural Ray Reconstruction for cleaner reflections and bounce lighting.",
        fps_impact: "Low (+Visuals)",
        vram_delta: "+0.4 GB",
    },
    SettingSpec {
        id: SettingId::GhRrRaw,
        is_tuning: false,
        gfx_sub: GraphicsSubTab::RayTracing,
        tune_sub: TuningSubTab::All,
        group: "RAY TRACING & LIGHTING",
        label: "Foxhound Raw Per-Pixel RR Reflections (LARP_RR_RAW)",
        badge: "GOLDEN HOUR",
        kind: ControlKind::Toggle,
        desc: "Feeds raw per-pixel reflections to Ray Reconstruction for razor-sharp wet roads and car paint without denoiser smear.",
        fps_impact: "Visuals+",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::GhRrCoat,
        is_tuning: false,
        gfx_sub: GraphicsSubTab::RayTracing,
        tune_sub: TuningSubTab::All,
        group: "RAY TRACING & LIGHTING",
        label: "RR Clear Coat & Wet Film Guides (LARP_RR_COAT)",
        badge: "GOLDEN HOUR",
        kind: ControlKind::Toggle,
        desc: "Supplies clear coat and wet film roughness guides into Ray Reconstruction so rain-slicked surfaces reflect crisply.",
        fps_impact: "Visuals+",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::GhRtGiUltra,
        is_tuning: false,
        gfx_sub: GraphicsSubTab::RayTracing,
        tune_sub: TuningSubTab::All,
        group: "RAY TRACING & LIGHTING",
        label: "Allow True GI Ultra Tier (LARP_RT_GI_ULTRA)",
        badge: "GOLDEN HOUR",
        kind: ControlKind::Toggle,
        desc: "Unlocks true Ultra ray-traced global illumination tier; turn OFF to hold GI Ultra safely at High for extra FPS.",
        fps_impact: "High",
        vram_delta: "+0.6 GB",
    },
    SettingSpec {
        id: SettingId::RtPositionsPool,
        is_tuning: false,
        gfx_sub: GraphicsSubTab::RayTracing,
        tune_sub: TuningSubTab::All,
        group: "RAY TRACING & LIGHTING",
        label: "RT Positions Sparse Pool",
        badge: "VRAM",
        kind: ControlKind::Cycle,
        desc: "Configures the DX12 BVH ray-tracing positions reserved pool (up to 4095 MiB) to avoid downtown RT hitching.",
        fps_impact: "Stutter Fix",
        vram_delta: "+0.6 GB at 2G+",
    },
    SettingSpec {
        id: SettingId::AmdCrashShield,
        is_tuning: false,
        gfx_sub: GraphicsSubTab::RayTracing,
        tune_sub: TuningSubTab::All,
        group: "RAY TRACING & LIGHTING",
        label: "AMD / City RT Crash Shield",
        badge: "SAFE RT",
        kind: ControlKind::Toggle,
        desc: "Enables LARP_ONE_QUEUE=1 + LARP_RT_WHOLE=1 shader-hash-safe City RT guard preventing RDNA 2/3/4 and downtown driver timeouts.",
        fps_impact: "Stability Fix",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::KeepGameTaa,
        is_tuning: false,
        gfx_sub: GraphicsSubTab::RayTracing,
        tune_sub: TuningSubTab::All,
        group: "RAY TRACING & LIGHTING",
        label: "Keep Native Game TAA (Off = Anti-Double-TAA)",
        badge: "CLARITY",
        kind: ControlKind::Toggle,
        desc: "Leave OFF to auto-bypass double TAA smear when DLSS or FSR is active.",
        fps_impact: "None",
        vram_delta: "0 GB",
    },
    // --- Graphics: Frame Gen ---
    SettingSpec {
        id: SettingId::FrameGenBackend,
        is_tuning: false,
        gfx_sub: GraphicsSubTab::FrameGen,
        tune_sub: TuningSubTab::All,
        group: "FRAME GENERATION",
        label: "Frame Generator Backend",
        badge: "FG",
        kind: ControlKind::Cycle,
        desc: "Selects LARP_FRAME_GENERATOR / frame_generator backend: NVIDIA DLSS-G, AMD FSR-FG 4.0.2, Intel XeSS 3 FG, or Larp MVFG.",
        fps_impact: "+70% to +240%",
        vram_delta: "+0.6 GB",
    },
    SettingSpec {
        id: SettingId::FrameGenMult,
        is_tuning: false,
        gfx_sub: GraphicsSubTab::FrameGen,
        tune_sub: TuningSubTab::All,
        group: "FRAME GENERATION",
        label: "Multi-Frame Gen Multiplier",
        badge: "2x-6x",
        kind: ControlKind::Cycle,
        desc: "Sets 2x–6x Frame Generation multiplier (Blackwell native, Ada via MFG Unlocker, or post-NR DLSS-G).",
        fps_impact: "+70% to +300%",
        vram_delta: "+0.6 to +1.0 GB",
    },
    SettingSpec {
        id: SettingId::MfgUnlocker,
        is_tuning: false,
        gfx_sub: GraphicsSubTab::FrameGen,
        tune_sub: TuningSubTab::All,
        group: "FRAME GENERATION",
        label: "Ada MFG Unlocker (LARP_MFG_UNLOCKER)",
        badge: "RTX 40",
        kind: ControlKind::Toggle,
        desc: "Unlocks 2x–6x Multi-Frame Generation on RTX 40 Ada Lovelace GPUs via LarpCity built-in unlocker.",
        fps_impact: "+120% FPS",
        vram_delta: "+0.2 GB",
    },
    SettingSpec {
        id: SettingId::FsrFgVersion,
        is_tuning: false,
        gfx_sub: GraphicsSubTab::FrameGen,
        tune_sub: TuningSubTab::All,
        group: "FRAME GENERATION",
        label: "AMD FSR-FG Version Pin",
        badge: "AMD FSR",
        kind: ControlKind::Cycle,
        desc: "Pins LARP_FSR_FG_VERSION / fsr_fg_version to FidelityFX SDK 2.4.0 (4.0.2 / 3.1.6) or 3.1 RX 9000 compat mode.",
        fps_impact: "Pacing Fix",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::FgHudless,
        is_tuning: false,
        gfx_sub: GraphicsSubTab::FrameGen,
        tune_sub: TuningSubTab::All,
        group: "FRAME GENERATION",
        label: "FG HUD-Less UI Protection",
        badge: "CLEAN UI",
        kind: ControlKind::Toggle,
        desc: "Prevents minimap, subtitles, and HUD ghosting during interpolated Frame Generation frames.",
        fps_impact: "Negligible",
        vram_delta: "+0.1 GB",
    },
    SettingSpec {
        id: SettingId::FgPaceMade,
        is_tuning: false,
        gfx_sub: GraphicsSubTab::FrameGen,
        tune_sub: TuningSubTab::All,
        group: "FRAME GENERATION",
        label: "FG Frame Pacing (FG_PACE_MADE)",
        badge: "SMOOTH",
        kind: ControlKind::Toggle,
        desc: "Enables LARP_FG_PACE_MADE=1 / BOGDY_FG_PACE_MADE=1 for even frame delivery on high-refresh monitors.",
        fps_impact: "1% Lows +15%",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::BogdyStreamlineShield,
        is_tuning: false,
        gfx_sub: GraphicsSubTab::FrameGen,
        tune_sub: TuningSubTab::All,
        group: "FRAME GENERATION",
        label: "Bogdy Streamline Crash Shield",
        badge: "BOGDY NV",
        kind: ControlKind::Toggle,
        desc: "Bypasses sl.dlss_g.dll swapchain hook on VIctory Bogdy NVIDIA if needed, keeping NGX DLSS Preset M + Reflex Boost active.",
        fps_impact: "Stability Fix",
        vram_delta: "-0.5 GB",
    },
    SettingSpec {
        id: SettingId::Dlss5FgLite,
        is_tuning: false,
        gfx_sub: GraphicsSubTab::FrameGen,
        tune_sub: TuningSubTab::All,
        group: "FRAME GENERATION",
        label: "DLSS 5 Post-NR FG Lite Mode (Preset C)",
        badge: "NVIDIA",
        kind: ControlKind::Toggle,
        desc: "Uses lightweight Preset C optical flow for DLSS-G post-NR frame generation to cut GPU overhead.",
        fps_impact: "+8% FG Perf",
        vram_delta: "-0.2 GB",
    },
    SettingSpec {
        id: SettingId::Dlss5FgUiProtect,
        is_tuning: false,
        gfx_sub: GraphicsSubTab::FrameGen,
        tune_sub: TuningSubTab::All,
        group: "FRAME GENERATION",
        label: "DLSS 5 FG Static UI Rects (UIRC)",
        badge: "NVIDIA",
        kind: ControlKind::Toggle,
        desc: "Masks static HUD/minimap regions via UIRC during DLSS-G interpolation to prevent HUD warping.",
        fps_impact: "Negligible",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::Dlss5GpuWaitCapture,
        is_tuning: false,
        gfx_sub: GraphicsSubTab::FrameGen,
        tune_sub: TuningSubTab::All,
        group: "FRAME GENERATION",
        label: "DLSS 5 Async GPU Fence Capture",
        badge: "NVIDIA",
        kind: ControlKind::Toggle,
        desc: "Enables NS_GPU_WAIT_CAPTURE=1 async GPU fence waits to avoid CPU DDA stalls under heavy GPU load.",
        fps_impact: "1% Lows +10%",
        vram_delta: "0 GB",
    },
    // --- Graphics: Display & Picture Studio ---
    SettingSpec {
        id: SettingId::LowLatency,
        is_tuning: false,
        gfx_sub: GraphicsSubTab::DisplayPicture,
        tune_sub: TuningSubTab::All,
        group: "DISPLAY & LOW LATENCY",
        label: "Low Latency (Reflex / Anti-Lag 2)",
        badge: "LATENCY",
        kind: ControlKind::Cycle,
        desc: "Configures NVIDIA Reflex 1 / Reflex 2 (Frame Warp) or AMD Anti-Lag 2 (LARP_ANTILAG2) to slash input lag under FG.",
        fps_impact: "Latency -35%",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::ReflexSleep,
        is_tuning: false,
        gfx_sub: GraphicsSubTab::DisplayPicture,
        tune_sub: TuningSubTab::All,
        group: "DISPLAY & LOW LATENCY",
        label: "NVIDIA Reflex Pre-Tick Sleep",
        badge: "NVIDIA",
        kind: ControlKind::Toggle,
        desc: "Leave OFF (LARP_REFLEX_SLEEP=0) to skip #4642 pre-tick sleep for maximum throughput; turn ON for strict pacing.",
        fps_impact: "Pacing",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::Reflex2AntiSmear,
        is_tuning: false,
        gfx_sub: GraphicsSubTab::DisplayPicture,
        tune_sub: TuningSubTab::All,
        group: "DISPLAY & LOW LATENCY",
        label: "Reflex 2 Anti-Smear Guard",
        badge: "REFLEX 2",
        kind: ControlKind::Toggle,
        desc: "Enforces LARP_FRAME_WARP_ORBIT=0 + LARP_FRAME_WARP_PITCH=0 to prevent edge banding/smear under Frame Warp.",
        fps_impact: "Clean Warp",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::Reflex2DrawAhead,
        is_tuning: false,
        gfx_sub: GraphicsSubTab::DisplayPicture,
        tune_sub: TuningSubTab::All,
        group: "DISPLAY & LOW LATENCY",
        label: "Reflex 2 Frame Warp Draw-Ahead",
        badge: "REFLEX 2",
        kind: ControlKind::Cycle,
        desc: "Sets LARP_FRAME_WARP_AHEAD scale (0=Off, 50%–200%, default 70%) for responsive camera warp prediction.",
        fps_impact: "Latency-",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::DisplayMode,
        is_tuning: false,
        gfx_sub: GraphicsSubTab::DisplayPicture,
        tune_sub: TuningSubTab::All,
        group: "DISPLAY & LOW LATENCY",
        label: "Display Presentation Mode",
        badge: "SWAPCHAIN",
        kind: ControlKind::Cycle,
        desc: "Controls Borderless / Fullscreen / Windowed mode and enforces Bogdy 1:1 Borderless Swapchain Fix (BOGDY_SWAPCHAIN_WINDOW=0).",
        fps_impact: "Pacing",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::BorderlessFlip,
        is_tuning: false,
        gfx_sub: GraphicsSubTab::DisplayPicture,
        tune_sub: TuningSubTab::All,
        group: "DISPLAY & LOW LATENCY",
        label: "Borderless Flip Presentation",
        badge: "VRR / DSC",
        kind: ControlKind::Cycle,
        desc: "Selects Auto, Composed (DSC black-screen safe), or Exact (VRR low-latency independent flip).",
        fps_impact: "VRR Fix",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::StretchAspect,
        is_tuning: false,
        gfx_sub: GraphicsSubTab::DisplayPicture,
        tune_sub: TuningSubTab::All,
        group: "DISPLAY & LOW LATENCY",
        label: "Stretch Aspect Ratio (Ultrawide)",
        badge: "ASPECT",
        kind: ControlKind::Toggle,
        desc: "Fills 21:9 / 32:9 / 16:10 displays without pillarboxing when native aspect ratio differs.",
        fps_impact: "None",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::FpsCap,
        is_tuning: false,
        gfx_sub: GraphicsSubTab::DisplayPicture,
        tune_sub: TuningSubTab::All,
        group: "DISPLAY & LOW LATENCY",
        label: "Frame Rate Limiter",
        badge: "PACING",
        kind: ControlKind::Cycle,
        desc: "Caps frame rate cleanly inside the G-Sync / FreeSync VRR window (0 = Uncapped).",
        fps_impact: "Smoothness",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::VodkaVsync,
        is_tuning: false,
        gfx_sub: GraphicsSubTab::DisplayPicture,
        tune_sub: TuningSubTab::All,
        group: "DISPLAY & LOW LATENCY",
        label: "VODKA Vertical Sync (vsync)",
        badge: "VODKA",
        kind: ControlKind::Toggle,
        desc: "Controls native vsync toggle inside VODKA settings.ini.",
        fps_impact: "Tear-Free",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::VodkaHideBanner,
        is_tuning: false,
        gfx_sub: GraphicsSubTab::DisplayPicture,
        tune_sub: TuningSubTab::All,
        group: "DISPLAY & LOW LATENCY",
        label: "VODKA Hide Pipeline Compilation Banner",
        badge: "VODKA",
        kind: ControlKind::Toggle,
        desc: "Hides VODKA's top-screen shader pipeline compilation banner during gameplay.",
        fps_impact: "None",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::PicturePreset,
        is_tuning: false,
        gfx_sub: GraphicsSubTab::DisplayPicture,
        tune_sub: TuningSubTab::All,
        group: "LIVE PICTURE & VISUAL SETTINGS STUDIO",
        label: "Picture Studio Preset (SDR / HDR10 / scRGB)",
        badge: "0.00ms OFF",
        kind: ControlKind::Cycle,
        desc: "Applies real-time DX12 Picture Studio presets (No Blur + Sharp, Auto Day/Night, Vivid Leonida, Cinema HDR, Night Clarity, Photoreal).",
        fps_impact: "0.00ms Off",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::MotionRcas,
        is_tuning: false,
        gfx_sub: GraphicsSubTab::DisplayPicture,
        tune_sub: TuningSubTab::All,
        group: "LIVE PICTURE & VISUAL SETTINGS STUDIO",
        label: "Motion-Adaptive Luma RCAS Anti-Blur",
        badge: "NO HALO",
        kind: ControlKind::Toggle,
        desc: "Activates halo-free luma RCAS only during camera pans to eliminate TAA motion smear with 0.00ms idle cost.",
        fps_impact: "0.00ms Idle",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::MotionRcasStrength,
        is_tuning: false,
        gfx_sub: GraphicsSubTab::DisplayPicture,
        tune_sub: TuningSubTab::All,
        group: "LIVE PICTURE & VISUAL SETTINGS STUDIO",
        label: "Motion RCAS Peak Panning Strength",
        badge: "STUDIO",
        kind: ControlKind::Cycle,
        desc: "Peak luma sharpening strength (0%–100%) applied dynamically during fast Right-Stick or mouse camera turns.",
        fps_impact: "0.00ms Idle",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::PictureSharpen,
        is_tuning: false,
        gfx_sub: GraphicsSubTab::DisplayPicture,
        tune_sub: TuningSubTab::All,
        group: "LIVE PICTURE & VISUAL SETTINGS STUDIO",
        label: "Luma RCAS Sharpening Strength",
        badge: "STUDIO",
        kind: ControlKind::Cycle,
        desc: "Static halo-free Luma-Only RCAS sharpening intensity (0%–100%).",
        fps_impact: "< 0.1ms",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::PictureClarity,
        is_tuning: false,
        gfx_sub: GraphicsSubTab::DisplayPicture,
        tune_sub: TuningSubTab::All,
        group: "LIVE PICTURE & VISUAL SETTINGS STUDIO",
        label: "2px Micro-Contrast Clarity / De-Blur",
        badge: "STUDIO",
        kind: ControlKind::Cycle,
        desc: "Recovers fine architectural and foliage edge contrast lost to temporal upscaling (0%–100%).",
        fps_impact: "< 0.1ms",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::PictureDehaze,
        is_tuning: false,
        gfx_sub: GraphicsSubTab::DisplayPicture,
        tune_sub: TuningSubTab::All,
        group: "LIVE PICTURE & VISUAL SETTINGS STUDIO",
        label: "Atmospheric De-Haze",
        badge: "STUDIO",
        kind: ControlKind::Cycle,
        desc: "Clears milky atmospheric fog and restores distant Leonida skyline depth in SDR and HDR10.",
        fps_impact: "< 0.1ms",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::PictureBrightness,
        is_tuning: false,
        gfx_sub: GraphicsSubTab::DisplayPicture,
        tune_sub: TuningSubTab::All,
        group: "LIVE PICTURE & VISUAL SETTINGS STUDIO",
        label: "Highlight-Safe Brightness / Exposure",
        badge: "STUDIO",
        kind: ControlKind::Cycle,
        desc: "Adjusts overall exposure (-20% to +30%) with smooth highlight shoulder protection.",
        fps_impact: "None",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::PictureContrast,
        is_tuning: false,
        gfx_sub: GraphicsSubTab::DisplayPicture,
        tune_sub: TuningSubTab::All,
        group: "LIVE PICTURE & VISUAL SETTINGS STUDIO",
        label: "Perceptual S-Curve Contrast",
        badge: "STUDIO",
        kind: ControlKind::Cycle,
        desc: "Shapes midtone punch and dynamic range contrast (-20% to +40%) without clipping blacks.",
        fps_impact: "None",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::PictureGamma,
        is_tuning: false,
        gfx_sub: GraphicsSubTab::DisplayPicture,
        tune_sub: TuningSubTab::All,
        group: "LIVE PICTURE & VISUAL SETTINGS STUDIO",
        label: "Gamma Response Curve",
        badge: "STUDIO",
        kind: ControlKind::Cycle,
        desc: "Fine-tunes display gamma curve (80%–130%, 100% = neutral 1.00).",
        fps_impact: "None",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::PictureShadowLift,
        is_tuning: false,
        gfx_sub: GraphicsSubTab::DisplayPicture,
        tune_sub: TuningSubTab::All,
        group: "LIVE PICTURE & VISUAL SETTINGS STUDIO",
        label: "Shadow Lift / Night Clarity Boost",
        badge: "STUDIO",
        kind: ControlKind::Cycle,
        desc: "Lifts crushed dark interiors and night shadows without washing out bright HDR highlights.",
        fps_impact: "None",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::PictureVibrance,
        is_tuning: false,
        gfx_sub: GraphicsSubTab::DisplayPicture,
        tune_sub: TuningSubTab::All,
        group: "LIVE PICTURE & VISUAL SETTINGS STUDIO",
        label: "Skin-Safe Perceptual Vibrance",
        badge: "STUDIO",
        kind: ControlKind::Cycle,
        desc: "Boosts muted Vice City skies and foliage while protecting natural skin tones.",
        fps_impact: "None",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::PictureSaturation,
        is_tuning: false,
        gfx_sub: GraphicsSubTab::DisplayPicture,
        tune_sub: TuningSubTab::All,
        group: "LIVE PICTURE & VISUAL SETTINGS STUDIO",
        label: "Master Color Saturation",
        badge: "STUDIO",
        kind: ControlKind::Cycle,
        desc: "Adjusts global color saturation (-30% to +50%) from photorealistic desaturated to vivid.",
        fps_impact: "None",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::PictureTemp,
        is_tuning: false,
        gfx_sub: GraphicsSubTab::DisplayPicture,
        tune_sub: TuningSubTab::All,
        group: "LIVE PICTURE & VISUAL SETTINGS STUDIO",
        label: "Color Temperature / Warmth",
        badge: "STUDIO",
        kind: ControlKind::Cycle,
        desc: "Shifts white balance cooler (-20% cyan) or warmer (+25% Vice City golden sunset).",
        fps_impact: "None",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::PictureAntiVignette,
        is_tuning: false,
        gfx_sub: GraphicsSubTab::DisplayPicture,
        tune_sub: TuningSubTab::All,
        group: "LIVE PICTURE & VISUAL SETTINGS STUDIO",
        label: "Anti-Vignette / Dark Edges Removal",
        badge: "STUDIO",
        kind: ControlKind::Toggle,
        desc: "Counteracts dark screen-edge vignette (also maps to VODKA dark_edges / aim_vignette).",
        fps_impact: "None",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::PictureSplitCompare,
        is_tuning: false,
        gfx_sub: GraphicsSubTab::DisplayPicture,
        tune_sub: TuningSubTab::All,
        group: "LIVE PICTURE & VISUAL SETTINGS STUDIO",
        label: "50% Before / After Split Compare",
        badge: "LIVE A/B",
        kind: ControlKind::Toggle,
        desc: "Splits the live DX12 frame 50/50 so you can compare vanilla vs Picture Studio tuning in real time.",
        fps_impact: "None",
        vram_delta: "0 GB",
    },
    // --- External Fine-Tuning: Engine & Booster ---
    SettingSpec {
        id: SettingId::InjectEnabled,
        is_tuning: true,
        gfx_sub: GraphicsSubTab::All,
        tune_sub: TuningSubTab::EngineBooster,
        group: "LARPCITY & VODKA ENGINE SWITCHES",
        label: "Master LARP_* Env & Config Injection",
        badge: "MASTER",
        kind: ControlKind::Toggle,
        desc: "Master switch enabling M0's hardware-tuned LARP_* engine variables on launch (turn OFF for stock engine env).",
        fps_impact: "Master",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::DspReverbBypass,
        is_tuning: true,
        gfx_sub: GraphicsSubTab::All,
        tune_sub: TuningSubTab::EngineBooster,
        group: "LARPCITY & VODKA ENGINE SWITCHES",
        label: "Audio DSP Reverb Bypass (LARP_DSP_REVERB=0)",
        badge: "CPU+",
        kind: ControlKind::Toggle,
        desc: "Disables heavy CPU convolution reverb in larp-dsp to free CPU headroom and eliminate audio crackles.",
        fps_impact: "+4% 1% Lows",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::KeepDrawnPipelines,
        is_tuning: true,
        gfx_sub: GraphicsSubTab::All,
        tune_sub: TuningSubTab::EngineBooster,
        group: "LARPCITY & VODKA ENGINE SWITCHES",
        label: "Keep Hot Drawn PSOs (drawn-pipelines.txt)",
        badge: "PSO",
        kind: ControlKind::Toggle,
        desc: "Keeps actively drawn graphics pipeline states resident in memory to eliminate repeat shader stutters.",
        fps_impact: "Stutter -35%",
        vram_delta: "+0.2 GB",
    },
    SettingSpec {
        id: SettingId::KeepWorldLoad,
        is_tuning: true,
        gfx_sub: GraphicsSubTab::All,
        tune_sub: TuningSubTab::EngineBooster,
        group: "LARPCITY & VODKA ENGINE SWITCHES",
        label: "Keep World-Load PSOs (LARP_KEEP_WORLD_LOAD)",
        badge: "STUTTER",
        kind: ControlKind::Toggle,
        desc: "Keeps up to 256 world-load pipeline state objects resident to stop traversal shader compilation stutters.",
        fps_impact: "Stutter -40%",
        vram_delta: "+0.1 GB",
    },
    SettingSpec {
        id: SettingId::KeepGraphicsPipelines,
        is_tuning: true,
        gfx_sub: GraphicsSubTab::All,
        tune_sub: TuningSubTab::EngineBooster,
        group: "LARPCITY & VODKA ENGINE SWITCHES",
        label: "Keep All Graphics PSOs (64GB+ RAM Opt-In)",
        badge: "64GB RAM",
        kind: ControlKind::Toggle,
        desc: "Keeps compiled graphics PSOs resident across zones (LARP_KEEP_GRAPHICS_PIPELINES — recommended on 64 GB+ RAM).",
        fps_impact: "Stutter Fix",
        vram_delta: "+0.5 GB RAM",
    },
    SettingSpec {
        id: SettingId::QuadPrewarm,
        is_tuning: true,
        gfx_sub: GraphicsSubTab::All,
        tune_sub: TuningSubTab::EngineBooster,
        group: "LARPCITY & VODKA ENGINE SWITCHES",
        label: "Quad Mask Triangle PSO Prewarm",
        badge: "OPT-IN",
        kind: ControlKind::Toggle,
        desc: "Prewarms quad-mask triangle PSO variants (LARP_QUAD_PREWARM=1; keep OFF on NVIDIA if driver recompiles stall).",
        fps_impact: "Warmup+",
        vram_delta: "+0.3 GB",
    },
    SettingSpec {
        id: SettingId::HostFloatFast,
        is_tuning: true,
        gfx_sub: GraphicsSubTab::All,
        tune_sub: TuningSubTab::EngineBooster,
        group: "LARPCITY & VODKA ENGINE SWITCHES",
        label: "NVIDIA Native Fast Host Float (LARP_HOST_FLOAT)",
        badge: "NVIDIA",
        kind: ControlKind::Toggle,
        desc: "Uses native FMax/FMin/med3/legacy_mul shader ops on NVIDIA (triggers shader cache rebuild when toggled).",
        fps_impact: "+2% to +4%",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::TextureAtCache,
        is_tuning: true,
        gfx_sub: GraphicsSubTab::All,
        tune_sub: TuningSubTab::EngineBooster,
        group: "LARPCITY & VODKA ENGINE SWITCHES",
        label: "Per-Thread 16K Texture Lookup Cache",
        badge: "CPU+",
        kind: ControlKind::Toggle,
        desc: "Enables opt-in per-thread 16K texture address cache to reduce descriptor lookup overhead on busy scenes.",
        fps_impact: "+3% CPU",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::CopyMemo,
        is_tuning: true,
        gfx_sub: GraphicsSubTab::All,
        tune_sub: TuningSubTab::EngineBooster,
        group: "LARPCITY & VODKA ENGINE SWITCHES",
        label: "64-Slot Weak Shadow Copy Memo",
        badge: "CPU+",
        kind: ControlKind::Toggle,
        desc: "Enables per-command-list 64-slot shadow resource lookup memoization to speed up DX12 resource copies.",
        fps_impact: "+2% CPU",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::DescriptorStripes,
        is_tuning: true,
        gfx_sub: GraphicsSubTab::All,
        tune_sub: TuningSubTab::EngineBooster,
        group: "LARPCITY & VODKA ENGINE SWITCHES",
        label: "Descriptor Heap Lock Striping",
        badge: "64/1K/16K",
        kind: ControlKind::Cycle,
        desc: "Sets LARP_DESCRIPTOR_STRIPES (64 / 1024 / 16384) to reduce multi-threaded DX12 descriptor lock contention.",
        fps_impact: "+5% CPU FPS",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::PipelineWaitMs,
        is_tuning: true,
        gfx_sub: GraphicsSubTab::All,
        tune_sub: TuningSubTab::EngineBooster,
        group: "LARPCITY & VODKA ENGINE SWITCHES",
        label: "Pipeline Compile Wait Cap (ms)",
        badge: "PSO WAIT",
        kind: ControlKind::Cycle,
        desc: "Maximum time (ms) a render thread waits for an async PSO compile before skipping to prevent hard hitches.",
        fps_impact: "Hitch Fix",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::WaitSpinUs,
        is_tuning: true,
        gfx_sub: GraphicsSubTab::All,
        tune_sub: TuningSubTab::EngineBooster,
        group: "LARPCITY & VODKA ENGINE SWITCHES",
        label: "Non-Alertable Wait Spin (LARP_WAIT_SPIN_US)",
        badge: "MICRO-LAG",
        kind: ControlKind::Cycle,
        desc: "Brief user-mode spin duration (microseconds) before kernel sleep to cut thread wake latency.",
        fps_impact: "1% Lows+",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::PreloadThreads,
        is_tuning: true,
        gfx_sub: GraphicsSubTab::All,
        tune_sub: TuningSubTab::EngineBooster,
        group: "LARPCITY & VODKA ENGINE SWITCHES",
        label: "Pipeline Compiler Threads (LARP_PRELOAD_THREADS)",
        badge: "WARMUP",
        kind: ControlKind::Cycle,
        desc: "Controls how many CPU worker threads compile shaders during preload and world streaming.",
        fps_impact: "Load Speed",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::PipelineHoldPrio,
        is_tuning: true,
        gfx_sub: GraphicsSubTab::All,
        tune_sub: TuningSubTab::EngineBooster,
        group: "LARPCITY & VODKA ENGINE SWITCHES",
        label: "Menu-Hold Compiler Priority",
        badge: "WARMUP",
        kind: ControlKind::Cycle,
        desc: "Sets LARP_PIPELINE_HOLD_PRIORITY (Below keeps desktop responsive; Normal speeds shader warmup ~3%).",
        fps_impact: "Warmup +3%",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::SubrenderWorkers,
        is_tuning: true,
        gfx_sub: GraphicsSubTab::All,
        tune_sub: TuningSubTab::EngineBooster,
        group: "LARPCITY & VODKA ENGINE SWITCHES",
        label: "Parallel Subrender Workers (2–8)",
        badge: "DX12 MT",
        kind: ControlKind::Cycle,
        desc: "Sets LARP_SUBRENDER_WORKERS for parallel DX12 command-list recording (2–3 on 6C CPUs, 6–8 on 8C+ CPUs).",
        fps_impact: "+6% CPU FPS",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::AmdInlineSmallCopies,
        is_tuning: true,
        gfx_sub: GraphicsSubTab::All,
        tune_sub: TuningSubTab::EngineBooster,
        group: "LARPCITY & VODKA ENGINE SWITCHES",
        label: "AMD Inline Small Copies (UMA / APU)",
        badge: "AMD",
        kind: ControlKind::Toggle,
        desc: "Enables LARP_INLINE_SMALL_COPIES=1 to speed up small buffer uploads on Radeon & Ryzen AI APUs.",
        fps_impact: "+3% APU",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::EvenPacing,
        is_tuning: true,
        gfx_sub: GraphicsSubTab::All,
        tune_sub: TuningSubTab::EngineBooster,
        group: "LARPCITY & VODKA ENGINE SWITCHES",
        label: "Anti-Catch-Up Pacing (LARP_EVEN_PACING)",
        badge: "PACING",
        kind: ControlKind::Toggle,
        desc: "Smooths frame-time spikes and eliminates fast-forward catch-up stutter on both AMD and NVIDIA.",
        fps_impact: "1% Lows +10%",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::ResidencyPriority,
        is_tuning: true,
        gfx_sub: GraphicsSubTab::All,
        tune_sub: TuningSubTab::EngineBooster,
        group: "LARPCITY & VODKA ENGINE SWITCHES",
        label: "WDDM Tiered VRAM Residency Priority",
        badge: "WDDM",
        kind: ControlKind::Toggle,
        desc: "Sets LARP_RESIDENCY_PRIORITY so Windows keeps active GTA VI render targets in fast local VRAM.",
        fps_impact: "Stutter Fix",
        vram_delta: "Optimizes Pool",
    },
    SettingSpec {
        id: SettingId::NoTearing,
        is_tuning: true,
        gfx_sub: GraphicsSubTab::All,
        tune_sub: TuningSubTab::EngineBooster,
        group: "LARPCITY & VODKA ENGINE SWITCHES",
        label: "Borderless Tear Fix (LARP_NO_TEARING)",
        badge: "DISPLAY",
        kind: ControlKind::Toggle,
        desc: "Disables DXGI_PRESENT_ALLOW_TEARING in borderless window mode to eliminate horizontal tear bands.",
        fps_impact: "Tear-Free",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::WeatherFix,
        is_tuning: true,
        gfx_sub: GraphicsSubTab::All,
        tune_sub: TuningSubTab::EngineBooster,
        group: "LARPCITY & VODKA ENGINE SWITCHES",
        label: "Stuck Weather Lock Fix (LARP_WEATHER_FIX)",
        badge: "1.0.2.1",
        kind: ControlKind::Toggle,
        desc: "Fixes GTA VI 1.0.2.1 stuck weather hold/lock bug during long sessions.",
        fps_impact: "None",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::GhSkipAimPrefetch,
        is_tuning: true,
        gfx_sub: GraphicsSubTab::All,
        tune_sub: TuningSubTab::EngineBooster,
        group: "LARPCITY & VODKA ENGINE SWITCHES",
        label: "Skip Aim Zoom Prefetch Hitch (LARP_SKIP_AIM_PREFETCH)",
        badge: "GOLDEN HOUR",
        kind: ControlKind::Toggle,
        desc: "Eliminates frame-time spikes when aiming down sights or releasing zoom in dense Vice City streets.",
        fps_impact: "1% Lows+",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::GhWaveFolded,
        is_tuning: true,
        gfx_sub: GraphicsSubTab::All,
        tune_sub: TuningSubTab::EngineBooster,
        group: "LARPCITY & VODKA ENGINE SWITCHES",
        label: "NVIDIA 32-Lane Fog/Sky Block Fix (LARP_WAVE_FOLDED)",
        badge: "GOLDEN HOUR",
        kind: ControlKind::Toggle,
        desc: "Fixes dark/white square wave-lane blocks in volumetric fog and sky shaders on 32-lane NVIDIA GPUs.",
        fps_impact: "Visual Fix",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::GhD16Bias,
        is_tuning: true,
        gfx_sub: GraphicsSubTab::All,
        tune_sub: TuningSubTab::EngineBooster,
        group: "LARPCITY & VODKA ENGINE SWITCHES",
        label: "Headlight D16 Shadow Ripple Fix (LARP_D16_BIAS)",
        badge: "GOLDEN HOUR",
        kind: ControlKind::Toggle,
        desc: "Eliminates concentric ring-shaped shadow bias ripples around car headlights at night.",
        fps_impact: "Visual Fix",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::GhRecordRoom,
        is_tuning: true,
        gfx_sub: GraphicsSubTab::All,
        tune_sub: TuningSubTab::EngineBooster,
        group: "LARPCITY & VODKA ENGINE SWITCHES",
        label: "40K Draw Record Room Guard (LARP_RECORD_ROOM)",
        badge: "CRASH FIX",
        kind: ControlKind::Toggle,
        desc: "Expands render record room to 40,000 draw records to prevent crowded-scene 0xC0000005 access-violation crashes.",
        fps_impact: "Crash Guard",
        vram_delta: "+0.1 GB",
    },
    SettingSpec {
        id: SettingId::VodkaAsyncCompute,
        is_tuning: true,
        gfx_sub: GraphicsSubTab::All,
        tune_sub: TuningSubTab::EngineBooster,
        group: "LARPCITY & VODKA ENGINE SWITCHES",
        label: "Async Compute Queue (VODKA / RDNA)",
        badge: "GPU+",
        kind: ControlKind::Toggle,
        desc: "Runs volumetric fog and RT passes on asynchronous GPU compute queues (+5–9% FPS on RDNA & Blackwell).",
        fps_impact: "+5% to +9%",
        vram_delta: "+0.1 GB",
    },
    SettingSpec {
        id: SettingId::FsrAutoExposure,
        is_tuning: true,
        gfx_sub: GraphicsSubTab::All,
        tune_sub: TuningSubTab::EngineBooster,
        group: "LARPCITY & VODKA ENGINE SWITCHES",
        label: "FSR Auto-Exposure",
        badge: "AMD FSR",
        kind: ControlKind::Toggle,
        desc: "Controls LARP_FSR_AUTO_EXPOSURE for consistent brightness adaptation under FSR 4.1.2 / 3.1.6.",
        fps_impact: "None",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::LiveGovernor,
        is_tuning: true,
        gfx_sub: GraphicsSubTab::All,
        tune_sub: TuningSubTab::EngineBooster,
        group: "LIVE OS & THREAD GOVERNOR",
        label: "Live OS & Thread Governor",
        badge: "BOOSTER",
        kind: ControlKind::Toggle,
        desc: "Raises game process priority, trims background OS jitter, and optimizes render + DirectStorage worker priorities.",
        fps_impact: "+8% 1% Lows",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::AudioGuardXma,
        is_tuning: true,
        gfx_sub: GraphicsSubTab::All,
        tune_sub: TuningSubTab::EngineBooster,
        group: "LIVE OS & THREAD GOVERNOR",
        label: "Audio Guard (larp-apu / larp-dsp TIME_CRITICAL)",
        badge: "AUDIO",
        kind: ControlKind::Toggle,
        desc: "Protects larp-apu & larp-dsp audio threads at TIME_CRITICAL priority so VODKA/Larp audio never crackles under heavy load.",
        fps_impact: "Zero Crackles",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::ProcessPriority,
        is_tuning: true,
        gfx_sub: GraphicsSubTab::All,
        tune_sub: TuningSubTab::EngineBooster,
        group: "LIVE OS & THREAD GOVERNOR",
        label: "Game Process Priority Class",
        badge: "OS PRIO",
        kind: ControlKind::Cycle,
        desc: "Sets Windows scheduler priority class (Normal, Above Normal, or High) for the active GTA VI process.",
        fps_impact: "+3% Lows",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::CompilerThrottle,
        is_tuning: true,
        gfx_sub: GraphicsSubTab::All,
        tune_sub: TuningSubTab::EngineBooster,
        group: "LIVE OS & THREAD GOVERNOR",
        label: "Background Shader Compiler Throttle",
        badge: "CPU PRIO",
        kind: ControlKind::Cycle,
        desc: "Controls priority of background DX12 shader compiler threads (Below/Lowest prevents frame drops, Warmup boosts initial compile).",
        fps_impact: "Stutter Fix",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::RenderThreadPrio,
        is_tuning: true,
        gfx_sub: GraphicsSubTab::All,
        tune_sub: TuningSubTab::EngineBooster,
        group: "LIVE OS & THREAD GOVERNOR",
        label: "Render Thread Priority Boost",
        badge: "RENDER",
        kind: ControlKind::Cycle,
        desc: "Sets relative priority boost (Normal / Above +1 / Highest +2) for the primary DX12 render thread.",
        fps_impact: "Pacing+",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::DstorageThreadPrio,
        is_tuning: true,
        gfx_sub: GraphicsSubTab::All,
        tune_sub: TuningSubTab::EngineBooster,
        group: "LIVE OS & THREAD GOVERNOR",
        label: "DirectStorage Thread Priority",
        badge: "NVME",
        kind: ControlKind::Cycle,
        desc: "Adjusts DirectStorage I/O worker thread priority (-1 Below to +2 Highest) to balance streaming vs render.",
        fps_impact: "Streaming",
        vram_delta: "0 GB",
    },
    // --- External Fine-Tuning: CPU / Memory / HDR ---
    SettingSpec {
        id: SettingId::CoresMode,
        is_tuning: true,
        gfx_sub: GraphicsSubTab::All,
        tune_sub: TuningSubTab::CpuMemHdr,
        group: "CPU TOPOLOGY & WINDOWS 11 HDR10",
        label: "CPU Core Placement (LARP_CORES=ccd)",
        badge: "RYZEN CCD",
        kind: ControlKind::Cycle,
        desc: "Pins primary render and simulation threads onto the first AMD Ryzen CCD (or Intel P-Cores) to eliminate cross-CCX latency.",
        fps_impact: "+6% 1% Lows",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::AutoHdr10,
        is_tuning: true,
        gfx_sub: GraphicsSubTab::All,
        tune_sub: TuningSubTab::CpuMemHdr,
        group: "CPU TOPOLOGY & WINDOWS 11 HDR10",
        label: "Auto Windows 11 24H2 HDR10 (ACM-Safe)",
        badge: "HDR10",
        kind: ControlKind::Toggle,
        desc: "Engages native display HDR via DISPLAYCONFIG_DEVICE_INFO_SET_HDR_STATE before IDXGIOutput6 query and restores SDR cleanly on exit.",
        fps_impact: "Zero Cost",
        vram_delta: "+0.1 GB",
    },
    SettingSpec {
        id: SettingId::AutoVramTuning,
        is_tuning: true,
        gfx_sub: GraphicsSubTab::All,
        tune_sub: TuningSubTab::CpuMemHdr,
        group: "VRAM & DIRECTSTORAGE POOLS",
        label: "Auto Hardware-Probed VRAM Tuning",
        badge: "AUTO VRAM",
        kind: ControlKind::Toggle,
        desc: "Automatically calculates safe streaming, mip, and RT pool caps from your GPU's real DXGI VRAM budget.",
        fps_impact: "OOM Safe",
        vram_delta: "Auto-Fit",
    },
    SettingSpec {
        id: SettingId::StreamBudgetMb,
        is_tuning: true,
        gfx_sub: GraphicsSubTab::All,
        tune_sub: TuningSubTab::CpuMemHdr,
        group: "VRAM & DIRECTSTORAGE POOLS",
        label: "Texture Streaming VRAM Budget",
        badge: "VRAM",
        kind: ControlKind::Cycle,
        desc: "Overrides Larp streaming heap cap (0 = Auto-Tuned to your detected GPU VRAM).",
        fps_impact: "Pop-In Fix",
        vram_delta: "Direct Cap",
    },
    SettingSpec {
        id: SettingId::CardBudgetMb,
        is_tuning: true,
        gfx_sub: GraphicsSubTab::All,
        tune_sub: TuningSubTab::CpuMemHdr,
        group: "VRAM & DIRECTSTORAGE POOLS",
        label: "Reported GPU Card Budget Override",
        badge: "VRAM",
        kind: ControlKind::Cycle,
        desc: "Overrides LARP_CARD_BUDGET_MB reported to the engine allocator (0 = Auto physical GPU budget).",
        fps_impact: "Stability",
        vram_delta: "Direct Cap",
    },
    SettingSpec {
        id: SettingId::AliasShare,
        is_tuning: true,
        gfx_sub: GraphicsSubTab::All,
        tune_sub: TuningSubTab::CpuMemHdr,
        group: "VRAM & DIRECTSTORAGE POOLS",
        label: "VRAM Alias Pool Sharing (LARP_ALIAS_SHARE)",
        badge: "ALIAS",
        kind: ControlKind::Cycle,
        desc: "Controls whether transient DX12 heaps share aliased VRAM (Shared saves VRAM; Dedicated reduces barriers).",
        fps_impact: "VRAM Opt",
        vram_delta: "±0.8 GB",
    },
    SettingSpec {
        id: SettingId::KeptMipsMb,
        is_tuning: true,
        gfx_sub: GraphicsSubTab::All,
        tune_sub: TuningSubTab::CpuMemHdr,
        group: "VRAM & DIRECTSTORAGE POOLS",
        label: "Kept Mips Pool (LARP_KEPT_MIPS_MB)",
        badge: "TEXTURES",
        kind: ControlKind::Cycle,
        desc: "Reserves resident texture mipmaps in VRAM to prevent blurry pop-in during high-speed driving.",
        fps_impact: "Crisp Textures",
        vram_delta: "+0.3 to +0.7 GB",
    },
    SettingSpec {
        id: SettingId::NvapiCvv,
        is_tuning: true,
        gfx_sub: GraphicsSubTab::All,
        tune_sub: TuningSubTab::CpuMemHdr,
        group: "VRAM & DIRECTSTORAGE POOLS",
        label: "NVAPI CPU-Visible VRAM (LARP_CVV)",
        badge: "NVIDIA",
        kind: ControlKind::Toggle,
        desc: "Enables NVAPI CPU-Visible VRAM mapping on Turing/Win10 ReBAR configurations to cut staging copies.",
        fps_impact: "+3% Stream",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::MemoryOrphans,
        is_tuning: true,
        gfx_sub: GraphicsSubTab::All,
        tune_sub: TuningSubTab::CpuMemHdr,
        group: "VRAM & DIRECTSTORAGE POOLS",
        label: "Reclaim Orphaned VRAM Pages",
        badge: "MEMORY",
        kind: ControlKind::Toggle,
        desc: "Aggressively frees orphaned transient memory allocations during long open-world play sessions.",
        fps_impact: "Leak Guard",
        vram_delta: "-0.4 GB",
    },
    SettingSpec {
        id: SettingId::KeepRamGb,
        is_tuning: true,
        gfx_sub: GraphicsSubTab::All,
        tune_sub: TuningSubTab::CpuMemHdr,
        group: "VRAM & DIRECTSTORAGE POOLS",
        label: "Keep System RAM Headroom (GB)",
        badge: "SYS RAM",
        kind: ControlKind::Cycle,
        desc: "Reserves system RAM headroom (0 = Auto) before background cache trimming triggers.",
        fps_impact: "No Paging",
        vram_delta: "System RAM",
    },
    SettingSpec {
        id: SettingId::DstorageStagingMb,
        is_tuning: true,
        gfx_sub: GraphicsSubTab::All,
        tune_sub: TuningSubTab::CpuMemHdr,
        group: "VRAM & DIRECTSTORAGE POOLS",
        label: "DirectStorage Staging Buffer",
        badge: "NVME",
        kind: ControlKind::Cycle,
        desc: "Sets DirectStorage staging ring buffer size (64–256 MB) for faster NVMe asset streaming.",
        fps_impact: "Load Speed+",
        vram_delta: "System RAM",
    },
    SettingSpec {
        id: SettingId::DstorageWorkers,
        is_tuning: true,
        gfx_sub: GraphicsSubTab::All,
        tune_sub: TuningSubTab::CpuMemHdr,
        group: "VRAM & DIRECTSTORAGE POOLS",
        label: "DirectStorage Decompression Workers",
        badge: "NVME",
        kind: ControlKind::Cycle,
        desc: "Sets DirectStorage worker thread count (0 = Auto scaled to logical CPU cores).",
        fps_impact: "Stream Speed",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::DstorageCacheGb,
        is_tuning: true,
        gfx_sub: GraphicsSubTab::All,
        tune_sub: TuningSubTab::CpuMemHdr,
        group: "VRAM & DIRECTSTORAGE POOLS",
        label: "DirectStorage RAM Asset Cache",
        badge: "NVME",
        kind: ControlKind::Cycle,
        desc: "Allocates RAM cache (0 = Auto, 1–8 GB) for hot DirectStorage asset blocks.",
        fps_impact: "Pop-In Fix",
        vram_delta: "System RAM",
    },
    SettingSpec {
        id: SettingId::DisableEcoQos,
        is_tuning: true,
        gfx_sub: GraphicsSubTab::All,
        tune_sub: TuningSubTab::CpuMemHdr,
        group: "VRAM & DIRECTSTORAGE POOLS",
        label: "Disable Windows EcoQoS Efficiency Throttling",
        badge: "WIN11",
        kind: ControlKind::Toggle,
        desc: "Prevents Windows 11 Efficiency Mode from parking game threads onto low-clock E-cores.",
        fps_impact: "+4% Lows",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::HighResTimer,
        is_tuning: true,
        gfx_sub: GraphicsSubTab::All,
        tune_sub: TuningSubTab::CpuMemHdr,
        group: "VRAM & DIRECTSTORAGE POOLS",
        label: "High-Resolution 1ms OS Timer",
        badge: "TIMER",
        kind: ControlKind::Toggle,
        desc: "Requests 1ms Windows multimedia timer resolution while GTA VI is running for tighter frame pacing.",
        fps_impact: "Pacing+",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::KeepAwake,
        is_tuning: true,
        gfx_sub: GraphicsSubTab::All,
        tune_sub: TuningSubTab::CpuMemHdr,
        group: "VRAM & DIRECTSTORAGE POOLS",
        label: "Prevent Display Sleep & Screensaver",
        badge: "POWER",
        kind: ControlKind::Toggle,
        desc: "Calls SetThreadExecutionState while GTA VI runs so controllers don't trigger monitor sleep during cutscenes.",
        fps_impact: "None",
        vram_delta: "0 GB",
    },
    // --- External Fine-Tuning: DLL Proxy & Safety ---
    SettingSpec {
        id: SettingId::F4OnlyMode,
        is_tuning: true,
        gfx_sub: GraphicsSubTab::All,
        tune_sub: TuningSubTab::DllSafety,
        group: "DLL PROXY & COEXISTENCE SAFETY",
        label: "F4-Only Minimal Trainer Mode",
        badge: "TRAINER",
        kind: ControlKind::Toggle,
        desc: "Disables all graphics/env hooks & [Insert] overlay, running ONLY the [F4] Trainer + Picture Studio (keeps [Insert] free for OptiScaler).",
        fps_impact: "Zero Hook Cost",
        vram_delta: "-0.5 GB",
    },
    SettingSpec {
        id: SettingId::InputHooks,
        is_tuning: true,
        gfx_sub: GraphicsSubTab::All,
        tune_sub: TuningSubTab::DllSafety,
        group: "DLL PROXY & COEXISTENCE SAFETY",
        label: "Keyboard / RawInput Isolation Hooks",
        badge: "INPUT",
        kind: ControlKind::Toggle,
        desc: "Isolates GTA VI phone & camera input while M0 menu is open (disable only if a 3rd-party overlay conflicts).",
        fps_impact: "None",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::HudEnabled,
        is_tuning: true,
        gfx_sub: GraphicsSubTab::All,
        tune_sub: TuningSubTab::DllSafety,
        group: "IN-GAME OVERLAY & HUD",
        label: "In-Game Performance Telemetry HUD",
        badge: "HUD",
        kind: ControlKind::Toggle,
        desc: "Displays compact live FPS, 1% lows, frametime, and VRAM pill in the selected screen corner.",
        fps_impact: "< 0.05ms",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::HudSparkline,
        is_tuning: true,
        gfx_sub: GraphicsSubTab::All,
        tune_sub: TuningSubTab::DllSafety,
        group: "IN-GAME OVERLAY & HUD",
        label: "HUD Live Frametime Sparkline",
        badge: "HUD",
        kind: ControlKind::Toggle,
        desc: "Renders a real-time frametime graph inside the in-game telemetry HUD.",
        fps_impact: "Negligible",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::HudCorner,
        is_tuning: true,
        gfx_sub: GraphicsSubTab::All,
        tune_sub: TuningSubTab::DllSafety,
        group: "IN-GAME OVERLAY & HUD",
        label: "Telemetry HUD Corner Anchor",
        badge: "HUD",
        kind: ControlKind::Cycle,
        desc: "Anchors the live telemetry HUD to Bottom-Left, Top-Right, Bottom-Right, or Top-Left.",
        fps_impact: "None",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::UiScale,
        is_tuning: true,
        gfx_sub: GraphicsSubTab::All,
        tune_sub: TuningSubTab::DllSafety,
        group: "IN-GAME OVERLAY & HUD",
        label: "In-Game Overlay UI Scale",
        badge: "4K FIT",
        kind: ControlKind::Cycle,
        desc: "Scales the [Insert] / [F4] overlay cleanly for 1080p, 1440p ultrawide, and 4K displays.",
        fps_impact: "None",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::LarpPerfOverlay,
        is_tuning: true,
        gfx_sub: GraphicsSubTab::All,
        tune_sub: TuningSubTab::DllSafety,
        group: "IN-GAME OVERLAY & HUD",
        label: "Boot With Native Larp Perf Overlay",
        badge: "DEBUG",
        kind: ControlKind::Toggle,
        desc: "Enables Larp's built-in diagnostic performance overlay automatically on game startup.",
        fps_impact: "None",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::PromptsMode,
        is_tuning: true,
        gfx_sub: GraphicsSubTab::All,
        tune_sub: TuningSubTab::DllSafety,
        group: "CONTROLS & INPUT QOL",
        label: "In-Game Button Prompts (LARP_PROMPTS)",
        badge: "ICONS",
        kind: ControlKind::Cycle,
        desc: "Forces PC Keys, PlayStation, Xbox, or Auto button glyphs in GTA VI UI prompts.",
        fps_impact: "None",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::MouseCamera,
        is_tuning: true,
        gfx_sub: GraphicsSubTab::All,
        tune_sub: TuningSubTab::DllSafety,
        group: "CONTROLS & INPUT QOL",
        label: "Mouse Camera Mode (LARP_MOUSE_CAMERA)",
        badge: "KBM",
        kind: ControlKind::Cycle,
        desc: "Selects Auto (Direct 1:1), Force Direct 1:1 mouse aim, or Classic Stick emulation.",
        fps_impact: "None",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::KeyboardDriving,
        is_tuning: true,
        gfx_sub: GraphicsSubTab::All,
        tune_sub: TuningSubTab::DllSafety,
        group: "CONTROLS & INPUT QOL",
        label: "Keyboard Driving Assist",
        badge: "KBM",
        kind: ControlKind::Toggle,
        desc: "Enables smoother progressive keyboard steering and throttle curves when driving with WASD.",
        fps_impact: "None",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::FlightMouse,
        is_tuning: true,
        gfx_sub: GraphicsSubTab::All,
        tune_sub: TuningSubTab::DllSafety,
        group: "CONTROLS & INPUT QOL",
        label: "Pilot-Seat Mouse Flight (LARP_FLIGHT_MOUSE)",
        badge: "KBM",
        kind: ControlKind::Toggle,
        desc: "Enables direct mouse pitch/roll control while piloting aircraft and helicopters.",
        fps_impact: "None",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::DsTriggers,
        is_tuning: true,
        gfx_sub: GraphicsSubTab::All,
        tune_sub: TuningSubTab::DllSafety,
        group: "CONTROLS & INPUT QOL",
        label: "DualSense Adaptive Triggers & Haptics",
        badge: "PS5 PAD",
        kind: ControlKind::Toggle,
        desc: "Enables PlayStation 5 DualSense adaptive trigger resistance and haptic feedback when connected.",
        fps_impact: "None",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::TrainerCompat,
        is_tuning: true,
        gfx_sub: GraphicsSubTab::All,
        tune_sub: TuningSubTab::DllSafety,
        group: "CONTROLS & INPUT QOL",
        label: "Third-Party Trainer Coexistence Mode",
        badge: "COMPAT",
        kind: ControlKind::Toggle,
        desc: "Preserves clean hook chaining and hotkey isolation when running alongside external trainers or mods.",
        fps_impact: "None",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::MouseNav,
        is_tuning: true,
        gfx_sub: GraphicsSubTab::All,
        tune_sub: TuningSubTab::DllSafety,
        group: "CONTROLS & INPUT QOL",
        label: "In-Game Overlay Mouse Navigation",
        badge: "UX",
        kind: ControlKind::Toggle,
        desc: "Allows clicking, hovering, and scrolling directly inside the in-game [Insert] and [F4] menus.",
        fps_impact: "None",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::QuickHotkeys,
        is_tuning: true,
        gfx_sub: GraphicsSubTab::All,
        tune_sub: TuningSubTab::DllSafety,
        group: "CONTROLS & INPUT QOL",
        label: "Quick In-Game Action Hotkeys",
        badge: "BINDS",
        kind: ControlKind::Toggle,
        desc: "Enables quick shortcut keys (e.g. instant waypoint teleport and quick toggles) during gameplay.",
        fps_impact: "None",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::GhNativeMenu,
        is_tuning: true,
        gfx_sub: GraphicsSubTab::All,
        tune_sub: TuningSubTab::DllSafety,
        group: "CONTROLS & INPUT QOL",
        label: "Golden Hour Native Pause Settings Menu (LARP_NATIVE_MENU)",
        badge: "GOLDEN HOUR",
        kind: ControlKind::Toggle,
        desc: "Integrates F10 graphics settings directly inside the native GTA VI Pause -> Settings screen.",
        fps_impact: "None",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::AutoCheckUpdates,
        is_tuning: true,
        gfx_sub: GraphicsSubTab::All,
        tune_sub: TuningSubTab::DllSafety,
        group: "OTA UPDATES & LAUNCHER BEHAVIOR",
        label: "Auto-Check GitHub Releases (WinHTTP)",
        badge: "SHA-256",
        kind: ControlKind::Toggle,
        desc: "Checks AntiDajjal/m0-mod-menu on startup via native WinHTTP (turn OFF for 100% offline-safe operation).",
        fps_impact: "None",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::AutoInstallUpdates,
        is_tuning: true,
        gfx_sub: GraphicsSubTab::All,
        tune_sub: TuningSubTab::DllSafety,
        group: "OTA UPDATES & LAUNCHER BEHAVIOR",
        label: "Auto-Install Verified In-Game DLL Updates",
        badge: "LIVE SWAP",
        kind: ControlKind::Toggle,
        desc: "Automatically downloads, SHA-256 verifies, and live-swaps dxgi.dll + rvas.json + names.json on game launch.",
        fps_impact: "None",
        vram_delta: "0 GB",
    },
    SettingSpec {
        id: SettingId::CloseOnPlay,
        is_tuning: true,
        gfx_sub: GraphicsSubTab::All,
        tune_sub: TuningSubTab::DllSafety,
        group: "OTA UPDATES & LAUNCHER BEHAVIOR",
        label: "Close Launcher Automatically on Play",
        badge: "UX",
        kind: ControlKind::Toggle,
        desc: "Automatically exits M0 Universal Launcher after handing off to the game.",
        fps_impact: "None",
        vram_delta: "0 GB",
    },
];

pub fn setting_spec(id: SettingId) -> &'static SettingSpec {
    ALL_SETTINGS
        .iter()
        .find(|s| s.id == id)
        .unwrap_or(&ALL_SETTINGS[0])
}

/// Returns whether a setting should be visible for the currently active runtime and GPU vendor.
pub fn setting_visible_for(
    id: SettingId,
    rt: RuntimeTarget,
    hw: &HardwareProfile,
) -> bool {
    match id {
        SettingId::DlssPreset
        | SettingId::Dlss5Neural
        | SettingId::Dlss5Profile
        | SettingId::Dlss5Style
        | SettingId::Dlss5Intensity
        | SettingId::Dlss5WorkScale
        | SettingId::Dlss5NrPasses
        | SettingId::Dlss5NrInterval
        | SettingId::Dlss5NrPreset
        | SettingId::Dlss5Stabilizer
        | SettingId::Dlss5SkinProtect
        | SettingId::Dlss5ArchSpoof
        | SettingId::NvidiaShadowReplace
        | SettingId::MfgUnlocker
        | SettingId::Dlss5FgLite
        | SettingId::Dlss5FgUiProtect
        | SettingId::Dlss5GpuWaitCapture
        | SettingId::ReflexSleep
        | SettingId::Reflex2AntiSmear
        | SettingId::Reflex2DrawAhead
        | SettingId::HostFloatFast
        | SettingId::NvapiCvv
        | SettingId::GhWaveFolded => hw.is_nvidia,
        SettingId::BogdyStreamlineShield => rt == RuntimeTarget::Bogdy && hw.is_nvidia,
        SettingId::FsrFgVersion
        | SettingId::FsrAutoExposure
        | SettingId::AmdInlineSmallCopies => hw.is_amd || !hw.is_nvidia,
        SettingId::VodkaDrawScale
        | SettingId::VodkaCrowdDensity
        | SettingId::VodkaTrafficDensity
        | SettingId::VodkaVsync
        | SettingId::VodkaHideBanner => rt == RuntimeTarget::Vodka,
        _ => true,
    }
}

/// Formats the current value of `id` from the live `BoostConfig` + `close_on_play`.
pub fn format_setting_value(
    id: SettingId,
    cfg: &BoostConfig,
    hw: &HardwareProfile,
    close_on_play: bool,
) -> String {
    match id {
        SettingId::ConsoleTarget => {
            if cfg.ps5_pro_quality {
                "PS5 Pro".into()
            } else if matches!(
                cfg.f10_picture_target,
                F10PictureTarget::SeriesS1080Quality2xFg
                    | F10PictureTarget::SeriesS1440Quality2xFg
                    | F10PictureTarget::SeriesS1080NoFg
                    | F10PictureTarget::SeriesS1440NoFg
                    | F10PictureTarget::SeriesS1440MaxRtDlss5
                    | F10PictureTarget::SeriesS4kMaxRtDlss5
            ) {
                "Series S".into()
            } else {
                "Series X".into()
            }
        }
        SettingId::UpscalerEngine => {
            if cfg.dlss5_enabled && hw.is_nvidia {
                "DLSS 5 Neural".into()
            } else if hw.is_intel && matches!(cfg.upscaler_choice, UpscalerChoiceMode::Auto) {
                "Auto (Intel XeSS)".into()
            } else {
                cfg.upscaler_choice.name().into()
            }
        }
        SettingId::DlssPreset => cfg.dlss_preset.name().into(),
        SettingId::Dlss5Neural => {
            if cfg.dlss5_enabled {
                "ON (Neural)".into()
            } else if cfg.ultra_rt_visuals && !cfg.dlss5_neural_opt_out {
                "ON (Top-Notch)".into()
            } else {
                "OFF".into()
            }
        }
        SettingId::Dlss5Profile => cfg.dlss5_profile.name().into(),
        SettingId::Dlss5Style => cfg.dlss5_style.name().into(),
        SettingId::Dlss5Intensity => format!("{}%", cfg.dlss5_intensity_pct),
        SettingId::Dlss5WorkScale => format!("{}%", cfg.dlss5_work_scale_pct),
        SettingId::Dlss5NrPasses => match cfg.dlss5_nr_passes {
            1 => "1x (Fast)".into(),
            2 => "2x (Cascade)".into(),
            n => format!("{n}x (Deep)"),
        },
        SettingId::Dlss5NrInterval => match cfg.dlss5_nr_interval {
            1 => "Every Frame (1)".into(),
            2 => "Every 2nd (2)".into(),
            n => format!("Every {n}rd ({n})"),
        },
        SettingId::Dlss5NrPreset => cfg.dlss5_nr_preset.name().into(),
        SettingId::Dlss5Stabilizer => bool_label(cfg.dlss5_stabilizer),
        SettingId::Dlss5SkinProtect => bool_label(cfg.dlss5_skin_protection),
        SettingId::Dlss5ArchSpoof => cfg.dlss5_arch_spoof.name().into(),
        SettingId::NvidiaShadowReplace => cfg.nvidia_shadow_replace.name().into(),
        SettingId::SharpenerFilter => match cfg.vodka_sharpener {
            VodkaSharpenerMode::Rcas => "RCAS (Clean)".into(),
            VodkaSharpenerMode::Cas => "CAS (Micro)".into(),
        },
        SettingId::NeuralClarity => cfg.neural_clarity.name().into(),
        SettingId::VodkaDrawScale => format!("{}%", cfg.vodka_draw_scale_pct),
        SettingId::VodkaCrowdDensity => format!("{}%", cfg.vodka_crowd_density_pct),
        SettingId::VodkaTrafficDensity => format!("{}%", cfg.vodka_traffic_density_pct),
        SettingId::UltraRtVisuals => bool_label(cfg.ultra_rt_visuals),
        SettingId::RayReconstruction => bool_label(cfg.vodka_ray_reconstruction),
        SettingId::GhRrRaw => bool_label(cfg.gh_rr_raw),
        SettingId::GhRrCoat => bool_label(cfg.gh_rr_coat),
        SettingId::GhRtGiUltra => bool_label(cfg.gh_rt_gi_ultra),
        SettingId::RtPositionsPool => {
            if cfg.rt_positions_mb == 0 {
                "Auto".into()
            } else {
                format!("{} MB", cfg.rt_positions_mb)
            }
        }
        SettingId::AmdCrashShield => bool_label(cfg.amd_crash_shield),
        SettingId::KeepGameTaa => bool_label(cfg.keep_game_taa),
        SettingId::FrameGenBackend => cfg.frame_generator_choice.name().into(),
        SettingId::FrameGenMult => {
            if cfg.dlss5_fg_mult == 0 {
                "Off / Auto".into()
            } else {
                format!("{}x FG", cfg.dlss5_fg_mult)
            }
        }
        SettingId::MfgUnlocker => bool_label(cfg.mfg_unlocker),
        SettingId::FsrFgVersion => cfg.fsr_fg_version.name().into(),
        SettingId::FgHudless => bool_label(cfg.fg_hudless),
        SettingId::FgPaceMade => bool_label(cfg.fg_pace_made),
        SettingId::BogdyStreamlineShield => bool_label(cfg.bogdy_streamline_shield),
        SettingId::Dlss5FgLite => bool_label(cfg.dlss5_fg_lite),
        SettingId::Dlss5FgUiProtect => bool_label(cfg.dlss5_fg_ui_protect),
        SettingId::Dlss5GpuWaitCapture => bool_label(cfg.dlss5_gpu_wait_capture),
        SettingId::LowLatency => {
            if hw.is_nvidia {
                cfg.reflex_mode.name().into()
            } else if hw.is_amd {
                if cfg.amd_antilag2 {
                    "Anti-Lag 2 ON".into()
                } else {
                    "Off".into()
                }
            } else {
                "Auto".into()
            }
        }
        SettingId::ReflexSleep => bool_label(cfg.reflex_sleep),
        SettingId::Reflex2AntiSmear => bool_label(cfg.reflex2_anti_smear),
        SettingId::Reflex2DrawAhead => {
            if cfg.reflex2_draw_ahead_pct == 0 {
                "Off".into()
            } else {
                format!("{}%", cfg.reflex2_draw_ahead_pct)
            }
        }
        SettingId::DisplayMode => cfg.display_mode.name().into(),
        SettingId::BorderlessFlip => cfg.borderless_flip.name().into(),
        SettingId::StretchAspect => bool_label(cfg.stretch_aspect),
        SettingId::FpsCap => {
            if cfg.fps_cap == 0 {
                "Uncapped".into()
            } else {
                format!("{} FPS", cfg.fps_cap)
            }
        }
        SettingId::VodkaVsync => bool_label(cfg.vodka_vsync),
        SettingId::VodkaHideBanner => bool_label(cfg.vodka_hide_pipeline_banner),
        SettingId::PicturePreset => cfg.picture.preset.name().into(),
        SettingId::MotionRcas => bool_label(cfg.rs_anti_blur),
        SettingId::MotionRcasStrength => format!("{}%", cfg.rs_motion_sharpness_pct),
        SettingId::PictureSharpen => format!("{}%", cfg.picture.sharpen_pct),
        SettingId::PictureClarity => format!("{}%", cfg.picture.clarity_pct),
        SettingId::PictureDehaze => format!("{}%", cfg.picture.dehaze_pct),
        SettingId::PictureBrightness => format!("{:+}%", cfg.picture.brightness_pct),
        SettingId::PictureContrast => format!("{:+}%", cfg.picture.contrast_pct),
        SettingId::PictureGamma => format!("{}%", cfg.picture.gamma_pct),
        SettingId::PictureShadowLift => format!("{:+}%", cfg.picture.shadow_lift_pct),
        SettingId::PictureVibrance => format!("{:+}%", cfg.picture.vibrance_pct),
        SettingId::PictureSaturation => format!("{:+}%", cfg.picture.saturation_pct),
        SettingId::PictureTemp => format!("{:+}%", cfg.picture.temperature_pct),
        SettingId::PictureAntiVignette => bool_label(cfg.picture.vignette_pct < 0),
        SettingId::PictureSplitCompare => bool_label(cfg.picture.split_compare),
        SettingId::InjectEnabled => bool_label(cfg.inject_enabled),
        SettingId::DspReverbBypass => bool_label(cfg.dsp_reverb_bypass),
        SettingId::KeepDrawnPipelines => bool_label(cfg.keep_drawn_pipelines),
        SettingId::KeepWorldLoad => bool_label(cfg.keep_world_load),
        SettingId::KeepGraphicsPipelines => bool_label(cfg.keep_graphics_pipelines),
        SettingId::QuadPrewarm => bool_label(cfg.quad_prewarm),
        SettingId::HostFloatFast => bool_label(cfg.host_float_fast),
        SettingId::TextureAtCache => bool_label(cfg.texture_at_cache),
        SettingId::CopyMemo => bool_label(cfg.copy_memo),
        SettingId::DescriptorStripes => cfg.descriptor_stripes.name().into(),
        SettingId::PipelineWaitMs => {
            if cfg.pipeline_wait_ms == 0 {
                "0 ms (Off)".into()
            } else {
                format!("{} ms", cfg.pipeline_wait_ms)
            }
        }
        SettingId::WaitSpinUs => {
            if cfg.wait_spin_us == 0 {
                "0 us (Off)".into()
            } else {
                format!("{} us", cfg.wait_spin_us)
            }
        }
        SettingId::PreloadThreads => cfg.preload_threads.name().into(),
        SettingId::PipelineHoldPrio => cfg.pipeline_hold_prio.name().into(),
        SettingId::SubrenderWorkers => cfg.subrender_workers.name().into(),
        SettingId::AmdInlineSmallCopies => bool_label(cfg.amd_inline_small_copies),
        SettingId::EvenPacing => bool_label(cfg.even_pacing),
        SettingId::ResidencyPriority => bool_label(cfg.residency_priority),
        SettingId::NoTearing => bool_label(cfg.no_tearing),
        SettingId::WeatherFix => bool_label(cfg.weather_fix),
        SettingId::GhSkipAimPrefetch => bool_label(cfg.gh_skip_aim_prefetch),
        SettingId::GhWaveFolded => bool_label(cfg.gh_wave_folded),
        SettingId::GhD16Bias => bool_label(cfg.gh_d16_bias),
        SettingId::GhRecordRoom => bool_label(cfg.gh_record_room),
        SettingId::VodkaAsyncCompute => bool_label(cfg.vodka_async_compute),
        SettingId::FsrAutoExposure => bool_label(cfg.fsr_auto_exposure),
        SettingId::LiveGovernor => bool_label(cfg.governor_enabled),
        SettingId::AudioGuardXma => bool_label(cfg.audio_guard_xma),
        SettingId::ProcessPriority => cfg.process_priority.name().into(),
        SettingId::CompilerThrottle => cfg.compiler_throttle.name().into(),
        SettingId::RenderThreadPrio => match cfg.render_thread_priority {
            ..=0 => "Normal (0)".into(),
            1 => "Above (+1)".into(),
            _ => "Highest (+2)".into(),
        },
        SettingId::DstorageThreadPrio => match cfg.dstorage_thread_priority {
            ..=-1 => "Below (-1)".into(),
            0 => "Normal (0)".into(),
            1 => "Above (+1)".into(),
            _ => "Highest (+2)".into(),
        },
        SettingId::CoresMode => cfg.cores_mode.name().into(),
        SettingId::AutoHdr10 => bool_label(cfg.hdr_enabled),
        SettingId::AutoVramTuning => bool_label(cfg.auto_vram_tuning),
        SettingId::StreamBudgetMb => {
            if cfg.stream_budget_mb == 0 {
                "Auto".into()
            } else {
                format!("{} MB", cfg.stream_budget_mb)
            }
        }
        SettingId::CardBudgetMb => {
            if cfg.card_budget_mb == 0 {
                "Auto".into()
            } else {
                format!("{} MB", cfg.card_budget_mb)
            }
        }
        SettingId::AliasShare => cfg.alias_share.name().into(),
        SettingId::KeptMipsMb => {
            if cfg.kept_mips_mb == 0 {
                "Auto".into()
            } else {
                format!("{} MB", cfg.kept_mips_mb)
            }
        }
        SettingId::NvapiCvv => bool_label(cfg.nvapi_cvv),
        SettingId::MemoryOrphans => bool_label(cfg.memory_orphans),
        SettingId::KeepRamGb => {
            if cfg.keep_ram_gb == 0 {
                "Auto (Off)".into()
            } else {
                format!("{} GB", cfg.keep_ram_gb)
            }
        }
        SettingId::DstorageStagingMb => {
            if cfg.dstorage_staging_mb == 0 {
                "Auto".into()
            } else {
                format!("{} MB", cfg.dstorage_staging_mb)
            }
        }
        SettingId::DstorageWorkers => {
            if cfg.dstorage_workers == 0 {
                "Auto (Cores)".into()
            } else {
                format!("{} Workers", cfg.dstorage_workers)
            }
        }
        SettingId::DstorageCacheGb => {
            if cfg.dstorage_cache_gb == 0 {
                "Auto".into()
            } else {
                format!("{} GB", cfg.dstorage_cache_gb)
            }
        }
        SettingId::DisableEcoQos => bool_label(cfg.disable_eco_qos),
        SettingId::HighResTimer => bool_label(cfg.high_res_timer_1ms),
        SettingId::KeepAwake => bool_label(cfg.keep_awake),
        SettingId::F4OnlyMode => bool_label(cfg.mod_menu_only),
        SettingId::InputHooks => bool_label(cfg.input_hooks),
        SettingId::HudEnabled => bool_label(cfg.hud_enabled),
        SettingId::HudSparkline => bool_label(cfg.hud_sparkline),
        SettingId::HudCorner => cfg.hud_corner.name().into(),
        SettingId::UiScale => cfg.ui_scale.name().into(),
        SettingId::PromptsMode => cfg.prompts_mode.name().into(),
        SettingId::MouseCamera => cfg.mouse_camera.name().into(),
        SettingId::KeyboardDriving => bool_label(cfg.keyboard_driving),
        SettingId::FlightMouse => bool_label(cfg.flight_mouse),
        SettingId::DsTriggers => bool_label(cfg.ds_triggers),
        SettingId::TrainerCompat => bool_label(cfg.trainer_compat),
        SettingId::LarpPerfOverlay => bool_label(cfg.larp_perf_overlay_boot),
        SettingId::MouseNav => bool_label(cfg.mouse_nav),
        SettingId::QuickHotkeys => bool_label(cfg.quick_hotkeys),
        SettingId::GhNativeMenu => bool_label(cfg.gh_native_menu),
        SettingId::AutoCheckUpdates => bool_label(cfg.auto_check_updates),
        SettingId::AutoInstallUpdates => bool_label(cfg.auto_install_updates),
        SettingId::CloseOnPlay => bool_label(close_on_play),
    }
}

fn bool_label(v: bool) -> String {
    if v { "ON".into() } else { "OFF".into() }
}

pub fn setting_is_on(id: SettingId, cfg: &BoostConfig, close_on_play: bool) -> bool {
    match id {
        SettingId::Dlss5Neural => {
            cfg.dlss5_enabled || (cfg.ultra_rt_visuals && !cfg.dlss5_neural_opt_out)
        }
        SettingId::Dlss5Stabilizer => cfg.dlss5_stabilizer,
        SettingId::Dlss5SkinProtect => cfg.dlss5_skin_protection,
        SettingId::UltraRtVisuals => cfg.ultra_rt_visuals,
        SettingId::RayReconstruction => cfg.vodka_ray_reconstruction,
        SettingId::GhRrRaw => cfg.gh_rr_raw,
        SettingId::GhRrCoat => cfg.gh_rr_coat,
        SettingId::GhRtGiUltra => cfg.gh_rt_gi_ultra,
        SettingId::AmdCrashShield => cfg.amd_crash_shield,
        SettingId::KeepGameTaa => cfg.keep_game_taa,
        SettingId::MfgUnlocker => cfg.mfg_unlocker,
        SettingId::FgHudless => cfg.fg_hudless,
        SettingId::FgPaceMade => cfg.fg_pace_made,
        SettingId::BogdyStreamlineShield => cfg.bogdy_streamline_shield,
        SettingId::Dlss5FgLite => cfg.dlss5_fg_lite,
        SettingId::Dlss5FgUiProtect => cfg.dlss5_fg_ui_protect,
        SettingId::Dlss5GpuWaitCapture => cfg.dlss5_gpu_wait_capture,
        SettingId::ReflexSleep => cfg.reflex_sleep,
        SettingId::Reflex2AntiSmear => cfg.reflex2_anti_smear,
        SettingId::StretchAspect => cfg.stretch_aspect,
        SettingId::VodkaVsync => cfg.vodka_vsync,
        SettingId::VodkaHideBanner => cfg.vodka_hide_pipeline_banner,
        SettingId::MotionRcas => cfg.rs_anti_blur,
        SettingId::PictureAntiVignette => cfg.picture.vignette_pct < 0,
        SettingId::PictureSplitCompare => cfg.picture.split_compare,
        SettingId::InjectEnabled => cfg.inject_enabled,
        SettingId::DspReverbBypass => cfg.dsp_reverb_bypass,
        SettingId::KeepDrawnPipelines => cfg.keep_drawn_pipelines,
        SettingId::KeepWorldLoad => cfg.keep_world_load,
        SettingId::KeepGraphicsPipelines => cfg.keep_graphics_pipelines,
        SettingId::QuadPrewarm => cfg.quad_prewarm,
        SettingId::HostFloatFast => cfg.host_float_fast,
        SettingId::TextureAtCache => cfg.texture_at_cache,
        SettingId::CopyMemo => cfg.copy_memo,
        SettingId::AmdInlineSmallCopies => cfg.amd_inline_small_copies,
        SettingId::EvenPacing => cfg.even_pacing,
        SettingId::ResidencyPriority => cfg.residency_priority,
        SettingId::NoTearing => cfg.no_tearing,
        SettingId::WeatherFix => cfg.weather_fix,
        SettingId::GhSkipAimPrefetch => cfg.gh_skip_aim_prefetch,
        SettingId::GhWaveFolded => cfg.gh_wave_folded,
        SettingId::GhD16Bias => cfg.gh_d16_bias,
        SettingId::GhRecordRoom => cfg.gh_record_room,
        SettingId::VodkaAsyncCompute => cfg.vodka_async_compute,
        SettingId::FsrAutoExposure => cfg.fsr_auto_exposure,
        SettingId::LiveGovernor => cfg.governor_enabled,
        SettingId::AudioGuardXma => cfg.audio_guard_xma,
        SettingId::AutoHdr10 => cfg.hdr_enabled,
        SettingId::AutoVramTuning => cfg.auto_vram_tuning,
        SettingId::NvapiCvv => cfg.nvapi_cvv,
        SettingId::MemoryOrphans => cfg.memory_orphans,
        SettingId::DisableEcoQos => cfg.disable_eco_qos,
        SettingId::HighResTimer => cfg.high_res_timer_1ms,
        SettingId::KeepAwake => cfg.keep_awake,
        SettingId::F4OnlyMode => cfg.mod_menu_only,
        SettingId::InputHooks => cfg.input_hooks,
        SettingId::HudEnabled => cfg.hud_enabled,
        SettingId::HudSparkline => cfg.hud_sparkline,
        SettingId::KeyboardDriving => cfg.keyboard_driving,
        SettingId::FlightMouse => cfg.flight_mouse,
        SettingId::DsTriggers => cfg.ds_triggers,
        SettingId::TrainerCompat => cfg.trainer_compat,
        SettingId::LarpPerfOverlay => cfg.larp_perf_overlay_boot,
        SettingId::MouseNav => cfg.mouse_nav,
        SettingId::QuickHotkeys => cfg.quick_hotkeys,
        SettingId::GhNativeMenu => cfg.gh_native_menu,
        SettingId::AutoCheckUpdates => cfg.auto_check_updates,
        SettingId::AutoInstallUpdates => cfg.auto_install_updates,
        SettingId::CloseOnPlay => close_on_play,
        _ => false,
    }
}

/// Compares a setting's current value against the hardware-tuned Balanced default.
pub fn is_setting_modified(
    id: SettingId,
    cfg: &BoostConfig,
    defaults: &BoostConfig,
    close_on_play: bool,
) -> bool {
    match id {
        SettingId::ConsoleTarget => {
            cfg.ps5_pro_quality != defaults.ps5_pro_quality
                || cfg.f10_picture_target != defaults.f10_picture_target
        }
        SettingId::UpscalerEngine => cfg.upscaler_choice != defaults.upscaler_choice,
        SettingId::DlssPreset => cfg.dlss_preset != defaults.dlss_preset,
        SettingId::Dlss5Neural => cfg.dlss5_enabled != defaults.dlss5_enabled,
        SettingId::Dlss5Profile => cfg.dlss5_profile != defaults.dlss5_profile,
        SettingId::Dlss5Style => cfg.dlss5_style != defaults.dlss5_style,
        SettingId::Dlss5Intensity => cfg.dlss5_intensity_pct != defaults.dlss5_intensity_pct,
        SettingId::Dlss5WorkScale => cfg.dlss5_work_scale_pct != defaults.dlss5_work_scale_pct,
        SettingId::Dlss5NrPasses => cfg.dlss5_nr_passes != defaults.dlss5_nr_passes,
        SettingId::Dlss5NrInterval => cfg.dlss5_nr_interval != defaults.dlss5_nr_interval,
        SettingId::Dlss5NrPreset => cfg.dlss5_nr_preset != defaults.dlss5_nr_preset,
        SettingId::Dlss5Stabilizer => cfg.dlss5_stabilizer != defaults.dlss5_stabilizer,
        SettingId::Dlss5SkinProtect => cfg.dlss5_skin_protection != defaults.dlss5_skin_protection,
        SettingId::Dlss5ArchSpoof => cfg.dlss5_arch_spoof != defaults.dlss5_arch_spoof,
        SettingId::NvidiaShadowReplace => cfg.nvidia_shadow_replace != defaults.nvidia_shadow_replace,
        SettingId::SharpenerFilter => cfg.vodka_sharpener != defaults.vodka_sharpener,
        SettingId::NeuralClarity => cfg.neural_clarity != defaults.neural_clarity,
        SettingId::VodkaDrawScale => cfg.vodka_draw_scale_pct != defaults.vodka_draw_scale_pct,
        SettingId::VodkaCrowdDensity => {
            cfg.vodka_crowd_density_pct != defaults.vodka_crowd_density_pct
        }
        SettingId::VodkaTrafficDensity => {
            cfg.vodka_traffic_density_pct != defaults.vodka_traffic_density_pct
        }
        SettingId::UltraRtVisuals => cfg.ultra_rt_visuals != defaults.ultra_rt_visuals,
        SettingId::RayReconstruction => {
            cfg.vodka_ray_reconstruction != defaults.vodka_ray_reconstruction
        }
        SettingId::GhRrRaw => cfg.gh_rr_raw != defaults.gh_rr_raw,
        SettingId::GhRrCoat => cfg.gh_rr_coat != defaults.gh_rr_coat,
        SettingId::GhRtGiUltra => cfg.gh_rt_gi_ultra != defaults.gh_rt_gi_ultra,
        SettingId::RtPositionsPool => cfg.rt_positions_mb != defaults.rt_positions_mb,
        SettingId::AmdCrashShield => cfg.amd_crash_shield != defaults.amd_crash_shield,
        SettingId::KeepGameTaa => cfg.keep_game_taa != defaults.keep_game_taa,
        SettingId::FrameGenBackend => {
            cfg.frame_generator_choice != defaults.frame_generator_choice
        }
        SettingId::FrameGenMult => cfg.dlss5_fg_mult != defaults.dlss5_fg_mult,
        SettingId::MfgUnlocker => cfg.mfg_unlocker != defaults.mfg_unlocker,
        SettingId::FsrFgVersion => cfg.fsr_fg_version != defaults.fsr_fg_version,
        SettingId::FgHudless => cfg.fg_hudless != defaults.fg_hudless,
        SettingId::FgPaceMade => cfg.fg_pace_made != defaults.fg_pace_made,
        SettingId::BogdyStreamlineShield => {
            cfg.bogdy_streamline_shield != defaults.bogdy_streamline_shield
        }
        SettingId::Dlss5FgLite => cfg.dlss5_fg_lite != defaults.dlss5_fg_lite,
        SettingId::Dlss5FgUiProtect => cfg.dlss5_fg_ui_protect != defaults.dlss5_fg_ui_protect,
        SettingId::Dlss5GpuWaitCapture => {
            cfg.dlss5_gpu_wait_capture != defaults.dlss5_gpu_wait_capture
        }
        SettingId::LowLatency => {
            cfg.reflex_mode != defaults.reflex_mode || cfg.amd_antilag2 != defaults.amd_antilag2
        }
        SettingId::ReflexSleep => cfg.reflex_sleep != defaults.reflex_sleep,
        SettingId::Reflex2AntiSmear => cfg.reflex2_anti_smear != defaults.reflex2_anti_smear,
        SettingId::Reflex2DrawAhead => {
            cfg.reflex2_draw_ahead_pct != defaults.reflex2_draw_ahead_pct
        }
        SettingId::DisplayMode => cfg.display_mode != defaults.display_mode,
        SettingId::BorderlessFlip => cfg.borderless_flip != defaults.borderless_flip,
        SettingId::StretchAspect => cfg.stretch_aspect != defaults.stretch_aspect,
        SettingId::FpsCap => cfg.fps_cap != defaults.fps_cap,
        SettingId::VodkaVsync => cfg.vodka_vsync != defaults.vodka_vsync,
        SettingId::VodkaHideBanner => {
            cfg.vodka_hide_pipeline_banner != defaults.vodka_hide_pipeline_banner
        }
        SettingId::PicturePreset => cfg.picture.preset != defaults.picture.preset,
        SettingId::MotionRcas => cfg.rs_anti_blur != defaults.rs_anti_blur,
        SettingId::MotionRcasStrength => {
            cfg.rs_motion_sharpness_pct != defaults.rs_motion_sharpness_pct
        }
        SettingId::PictureSharpen => cfg.picture.sharpen_pct != defaults.picture.sharpen_pct,
        SettingId::PictureClarity => cfg.picture.clarity_pct != defaults.picture.clarity_pct,
        SettingId::PictureDehaze => cfg.picture.dehaze_pct != defaults.picture.dehaze_pct,
        SettingId::PictureBrightness => {
            cfg.picture.brightness_pct != defaults.picture.brightness_pct
        }
        SettingId::PictureContrast => cfg.picture.contrast_pct != defaults.picture.contrast_pct,
        SettingId::PictureGamma => cfg.picture.gamma_pct != defaults.picture.gamma_pct,
        SettingId::PictureShadowLift => {
            cfg.picture.shadow_lift_pct != defaults.picture.shadow_lift_pct
        }
        SettingId::PictureVibrance => cfg.picture.vibrance_pct != defaults.picture.vibrance_pct,
        SettingId::PictureSaturation => {
            cfg.picture.saturation_pct != defaults.picture.saturation_pct
        }
        SettingId::PictureTemp => cfg.picture.temperature_pct != defaults.picture.temperature_pct,
        SettingId::PictureAntiVignette => {
            (cfg.picture.vignette_pct < 0) != (defaults.picture.vignette_pct < 0)
        }
        SettingId::PictureSplitCompare => cfg.picture.split_compare != defaults.picture.split_compare,
        SettingId::InjectEnabled => cfg.inject_enabled != defaults.inject_enabled,
        SettingId::DspReverbBypass => cfg.dsp_reverb_bypass != defaults.dsp_reverb_bypass,
        SettingId::KeepDrawnPipelines => cfg.keep_drawn_pipelines != defaults.keep_drawn_pipelines,
        SettingId::KeepWorldLoad => cfg.keep_world_load != defaults.keep_world_load,
        SettingId::KeepGraphicsPipelines => {
            cfg.keep_graphics_pipelines != defaults.keep_graphics_pipelines
        }
        SettingId::QuadPrewarm => cfg.quad_prewarm != defaults.quad_prewarm,
        SettingId::HostFloatFast => cfg.host_float_fast != defaults.host_float_fast,
        SettingId::TextureAtCache => cfg.texture_at_cache != defaults.texture_at_cache,
        SettingId::CopyMemo => cfg.copy_memo != defaults.copy_memo,
        SettingId::DescriptorStripes => cfg.descriptor_stripes != defaults.descriptor_stripes,
        SettingId::PipelineWaitMs => cfg.pipeline_wait_ms != defaults.pipeline_wait_ms,
        SettingId::WaitSpinUs => cfg.wait_spin_us != defaults.wait_spin_us,
        SettingId::PreloadThreads => cfg.preload_threads != defaults.preload_threads,
        SettingId::PipelineHoldPrio => cfg.pipeline_hold_prio != defaults.pipeline_hold_prio,
        SettingId::SubrenderWorkers => cfg.subrender_workers != defaults.subrender_workers,
        SettingId::AmdInlineSmallCopies => {
            cfg.amd_inline_small_copies != defaults.amd_inline_small_copies
        }
        SettingId::EvenPacing => cfg.even_pacing != defaults.even_pacing,
        SettingId::ResidencyPriority => cfg.residency_priority != defaults.residency_priority,
        SettingId::NoTearing => cfg.no_tearing != defaults.no_tearing,
        SettingId::WeatherFix => cfg.weather_fix != defaults.weather_fix,
        SettingId::GhSkipAimPrefetch => cfg.gh_skip_aim_prefetch != defaults.gh_skip_aim_prefetch,
        SettingId::GhWaveFolded => cfg.gh_wave_folded != defaults.gh_wave_folded,
        SettingId::GhD16Bias => cfg.gh_d16_bias != defaults.gh_d16_bias,
        SettingId::GhRecordRoom => cfg.gh_record_room != defaults.gh_record_room,
        SettingId::VodkaAsyncCompute => cfg.vodka_async_compute != defaults.vodka_async_compute,
        SettingId::FsrAutoExposure => cfg.fsr_auto_exposure != defaults.fsr_auto_exposure,
        SettingId::LiveGovernor => cfg.governor_enabled != defaults.governor_enabled,
        SettingId::AudioGuardXma => cfg.audio_guard_xma != defaults.audio_guard_xma,
        SettingId::ProcessPriority => cfg.process_priority != defaults.process_priority,
        SettingId::CompilerThrottle => cfg.compiler_throttle != defaults.compiler_throttle,
        SettingId::RenderThreadPrio => {
            cfg.render_thread_priority != defaults.render_thread_priority
        }
        SettingId::DstorageThreadPrio => {
            cfg.dstorage_thread_priority != defaults.dstorage_thread_priority
        }
        SettingId::CoresMode => cfg.cores_mode != defaults.cores_mode,
        SettingId::AutoHdr10 => cfg.hdr_enabled != defaults.hdr_enabled,
        SettingId::AutoVramTuning => cfg.auto_vram_tuning != defaults.auto_vram_tuning,
        SettingId::StreamBudgetMb => cfg.stream_budget_mb != defaults.stream_budget_mb,
        SettingId::CardBudgetMb => cfg.card_budget_mb != defaults.card_budget_mb,
        SettingId::AliasShare => cfg.alias_share != defaults.alias_share,
        SettingId::KeptMipsMb => cfg.kept_mips_mb != defaults.kept_mips_mb,
        SettingId::NvapiCvv => cfg.nvapi_cvv != defaults.nvapi_cvv,
        SettingId::MemoryOrphans => cfg.memory_orphans != defaults.memory_orphans,
        SettingId::KeepRamGb => cfg.keep_ram_gb != defaults.keep_ram_gb,
        SettingId::DstorageStagingMb => cfg.dstorage_staging_mb != defaults.dstorage_staging_mb,
        SettingId::DstorageWorkers => cfg.dstorage_workers != defaults.dstorage_workers,
        SettingId::DstorageCacheGb => cfg.dstorage_cache_gb != defaults.dstorage_cache_gb,
        SettingId::DisableEcoQos => cfg.disable_eco_qos != defaults.disable_eco_qos,
        SettingId::HighResTimer => cfg.high_res_timer_1ms != defaults.high_res_timer_1ms,
        SettingId::KeepAwake => cfg.keep_awake != defaults.keep_awake,
        SettingId::F4OnlyMode => cfg.mod_menu_only != defaults.mod_menu_only,
        SettingId::InputHooks => cfg.input_hooks != defaults.input_hooks,
        SettingId::HudEnabled => cfg.hud_enabled != defaults.hud_enabled,
        SettingId::HudSparkline => cfg.hud_sparkline != defaults.hud_sparkline,
        SettingId::HudCorner => cfg.hud_corner != defaults.hud_corner,
        SettingId::UiScale => cfg.ui_scale != defaults.ui_scale,
        SettingId::PromptsMode => cfg.prompts_mode != defaults.prompts_mode,
        SettingId::MouseCamera => cfg.mouse_camera != defaults.mouse_camera,
        SettingId::KeyboardDriving => cfg.keyboard_driving != defaults.keyboard_driving,
        SettingId::FlightMouse => cfg.flight_mouse != defaults.flight_mouse,
        SettingId::DsTriggers => cfg.ds_triggers != defaults.ds_triggers,
        SettingId::TrainerCompat => cfg.trainer_compat != defaults.trainer_compat,
        SettingId::LarpPerfOverlay => {
            cfg.larp_perf_overlay_boot != defaults.larp_perf_overlay_boot
        }
        SettingId::MouseNav => cfg.mouse_nav != defaults.mouse_nav,
        SettingId::QuickHotkeys => cfg.quick_hotkeys != defaults.quick_hotkeys,
        SettingId::GhNativeMenu => cfg.gh_native_menu != defaults.gh_native_menu,
        SettingId::AutoCheckUpdates => cfg.auto_check_updates != defaults.auto_check_updates,
        SettingId::AutoInstallUpdates => cfg.auto_install_updates != defaults.auto_install_updates,
        SettingId::CloseOnPlay => close_on_play,
    }
}

pub fn count_modified_settings(
    cfg: &BoostConfig,
    defaults: &BoostConfig,
    rt: RuntimeTarget,
    hw: &HardwareProfile,
    close_on_play: bool,
) -> usize {
    ALL_SETTINGS
        .iter()
        .filter(|s| setting_visible_for(s.id, rt, hw))
        .filter(|s| is_setting_modified(s.id, cfg, defaults, close_on_play))
        .count()
}

fn cycle_u32(cur: u32, opts: &[u32], delta: i32) -> u32 {
    let idx = opts.iter().position(|&v| v == cur).unwrap_or(0) as i32;
    opts[(idx + delta).rem_euclid(opts.len() as i32) as usize]
}

fn cycle_i32(cur: i32, opts: &[i32], delta: i32) -> i32 {
    let idx = opts.iter().position(|&v| v == cur).unwrap_or(0) as i32;
    opts[(idx + delta).rem_euclid(opts.len() as i32) as usize]
}

fn cycle_u8(cur: u8, opts: &[u8], delta: i32) -> u8 {
    let idx = opts.iter().position(|&v| v == cur).unwrap_or(0) as i32;
    opts[(idx + delta).rem_euclid(opts.len() as i32) as usize]
}

fn cycle_i8(cur: i8, opts: &[i8], delta: i32) -> i8 {
    let idx = opts.iter().position(|&v| v == cur).unwrap_or(0) as i32;
    opts[(idx + delta).rem_euclid(opts.len() as i32) as usize]
}

/// Steps or toggles a real `BoostConfig` setting by `delta` (`+1` or `-1`).
pub fn step_setting(
    id: SettingId,
    delta: i32,
    cfg: &mut BoostConfig,
    hw: &HardwareProfile,
    close_on_play: &mut bool,
) {
    match id {
        SettingId::ConsoleTarget => {
            let cur = if cfg.ps5_pro_quality {
                2
            } else if matches!(
                cfg.f10_picture_target,
                F10PictureTarget::SeriesS1080Quality2xFg
                    | F10PictureTarget::SeriesS1440Quality2xFg
                    | F10PictureTarget::SeriesS1080NoFg
                    | F10PictureTarget::SeriesS1440NoFg
            ) {
                0
            } else {
                1
            };
            match (cur + delta).rem_euclid(3) {
                0 => {
                    cfg.ps5_pro_quality = false;
                    cfg.f10_picture_target = if hw.display_res_tier() >= 1440 {
                        F10PictureTarget::SeriesS1440Quality2xFg
                    } else {
                        F10PictureTarget::SeriesS1080Quality2xFg
                    };
                }
                1 => {
                    cfg.ps5_pro_quality = false;
                    cfg.f10_picture_target = if hw.display_res_tier() >= 2160 {
                        F10PictureTarget::SeriesX4kQuality3xFg
                    } else {
                        F10PictureTarget::SeriesX1440Quality2xFg
                    };
                }
                _ => {
                    cfg.ps5_pro_quality = true;
                    cfg.f10_picture_target = F10PictureTarget::SeriesX1440Quality2xFg;
                }
            }
        }
        SettingId::UpscalerEngine => {
            cfg.upscaler_choice = cfg.upscaler_choice.next_for_vendor(delta, hw.is_nvidia);
            if matches!(cfg.upscaler_choice, UpscalerChoiceMode::Off) {
                cfg.dlss5_enabled = false;
            }
        }
        SettingId::DlssPreset => {
            cfg.dlss_preset = cfg.dlss_preset.next(delta);
        }
        SettingId::Dlss5Neural => {
            if hw.is_nvidia {
                let effective_on =
                    cfg.dlss5_enabled || (cfg.ultra_rt_visuals && !cfg.dlss5_neural_opt_out);
                if effective_on {
                    cfg.dlss5_enabled = false;
                    cfg.dlss5_fg_mult = 0;
                    cfg.dlss5_neural_opt_out = true;
                } else {
                    cfg.dlss5_enabled = true;
                    cfg.dlss5_neural_opt_out = false;
                }
            }
        }
        SettingId::Dlss5Profile => {
            cfg.dlss5_profile = cfg.dlss5_profile.next(delta);
        }
        SettingId::Dlss5Style => {
            cfg.dlss5_style = cfg.dlss5_style.next(delta);
        }
        SettingId::Dlss5Intensity => {
            cfg.dlss5_intensity_pct =
                cycle_u32(cfg.dlss5_intensity_pct, &[0, 25, 50, 70, 85, 100], delta);
        }
        SettingId::Dlss5WorkScale => {
            cfg.dlss5_work_scale_pct =
                cycle_u32(cfg.dlss5_work_scale_pct, &[50, 67, 75, 85, 100], delta);
        }
        SettingId::Dlss5NrPasses => {
            cfg.dlss5_nr_passes = cycle_u32(cfg.dlss5_nr_passes, &[1, 2, 3], delta);
        }
        SettingId::Dlss5NrInterval => {
            cfg.dlss5_nr_interval = cycle_u32(cfg.dlss5_nr_interval, &[1, 2, 3], delta);
        }
        SettingId::Dlss5NrPreset => {
            cfg.dlss5_nr_preset = cfg.dlss5_nr_preset.next(delta);
        }
        SettingId::Dlss5Stabilizer => cfg.dlss5_stabilizer = !cfg.dlss5_stabilizer,
        SettingId::Dlss5SkinProtect => cfg.dlss5_skin_protection = !cfg.dlss5_skin_protection,
        SettingId::Dlss5ArchSpoof => {
            cfg.dlss5_arch_spoof = cfg.dlss5_arch_spoof.next(delta);
        }
        SettingId::NvidiaShadowReplace => {
            cfg.nvidia_shadow_replace = cfg.nvidia_shadow_replace.next(delta);
        }
        SettingId::SharpenerFilter => {
            cfg.vodka_sharpener = match cfg.vodka_sharpener {
                VodkaSharpenerMode::Rcas => VodkaSharpenerMode::Cas,
                VodkaSharpenerMode::Cas => VodkaSharpenerMode::Rcas,
            };
        }
        SettingId::NeuralClarity => {
            cfg.neural_clarity = cfg.neural_clarity.next(delta);
        }
        SettingId::VodkaDrawScale => {
            cfg.vodka_draw_scale_pct =
                cycle_u32(cfg.vodka_draw_scale_pct, &[50, 67, 75, 85, 100], delta);
        }
        SettingId::VodkaCrowdDensity => {
            cfg.vodka_crowd_density_pct =
                cycle_u32(cfg.vodka_crowd_density_pct, &[50, 75, 100], delta);
        }
        SettingId::VodkaTrafficDensity => {
            cfg.vodka_traffic_density_pct =
                cycle_u32(cfg.vodka_traffic_density_pct, &[50, 75, 100], delta);
        }
        SettingId::UltraRtVisuals => cfg.ultra_rt_visuals = !cfg.ultra_rt_visuals,
        SettingId::RayReconstruction => {
            cfg.vodka_ray_reconstruction = !cfg.vodka_ray_reconstruction;
        }
        SettingId::GhRrRaw => cfg.gh_rr_raw = !cfg.gh_rr_raw,
        SettingId::GhRrCoat => cfg.gh_rr_coat = !cfg.gh_rr_coat,
        SettingId::GhRtGiUltra => cfg.gh_rt_gi_ultra = !cfg.gh_rt_gi_ultra,
        SettingId::RtPositionsPool => {
            cfg.rt_positions_mb = cycle_u32(cfg.rt_positions_mb, &[0, 512, 1024, 2048, 4095], delta);
        }
        SettingId::AmdCrashShield => cfg.amd_crash_shield = !cfg.amd_crash_shield,
        SettingId::KeepGameTaa => cfg.keep_game_taa = !cfg.keep_game_taa,
        SettingId::FrameGenBackend => {
            cfg.frame_generator_choice = cfg
                .frame_generator_choice
                .next_for_vendor(delta, hw.is_nvidia);
        }
        SettingId::FrameGenMult => {
            cfg.dlss5_fg_mult = cycle_u32(cfg.dlss5_fg_mult, &[0, 2, 3, 4, 5, 6], delta);
        }
        SettingId::MfgUnlocker => cfg.mfg_unlocker = !cfg.mfg_unlocker,
        SettingId::FsrFgVersion => cfg.fsr_fg_version = cfg.fsr_fg_version.next(delta),
        SettingId::FgHudless => cfg.fg_hudless = !cfg.fg_hudless,
        SettingId::FgPaceMade => cfg.fg_pace_made = !cfg.fg_pace_made,
        SettingId::BogdyStreamlineShield => {
            cfg.bogdy_streamline_shield = !cfg.bogdy_streamline_shield;
        }
        SettingId::Dlss5FgLite => cfg.dlss5_fg_lite = !cfg.dlss5_fg_lite,
        SettingId::Dlss5FgUiProtect => cfg.dlss5_fg_ui_protect = !cfg.dlss5_fg_ui_protect,
        SettingId::Dlss5GpuWaitCapture => {
            cfg.dlss5_gpu_wait_capture = !cfg.dlss5_gpu_wait_capture;
        }
        SettingId::LowLatency => {
            if hw.is_nvidia {
                cfg.reflex_mode = cfg.reflex_mode.next_for_hw(delta, true);
            } else if hw.is_amd {
                cfg.amd_antilag2 = !cfg.amd_antilag2;
            }
        }
        SettingId::ReflexSleep => cfg.reflex_sleep = !cfg.reflex_sleep,
        SettingId::Reflex2AntiSmear => cfg.reflex2_anti_smear = !cfg.reflex2_anti_smear,
        SettingId::Reflex2DrawAhead => {
            cfg.reflex2_draw_ahead_pct = cycle_u32(
                cfg.reflex2_draw_ahead_pct,
                &[0, 50, 70, 100, 130, 160, 200],
                delta,
            );
        }
        SettingId::DisplayMode => {
            cfg.display_mode = cfg.display_mode.next(delta);
        }
        SettingId::BorderlessFlip => {
            cfg.borderless_flip = cfg.borderless_flip.next(delta);
        }
        SettingId::StretchAspect => cfg.stretch_aspect = !cfg.stretch_aspect,
        SettingId::FpsCap => {
            cfg.fps_cap = cycle_u32(cfg.fps_cap, &[0, 60, 90, 120, 144, 165, 240, 300], delta);
        }
        SettingId::VodkaVsync => cfg.vodka_vsync = !cfg.vodka_vsync,
        SettingId::VodkaHideBanner => {
            cfg.vodka_hide_pipeline_banner = !cfg.vodka_hide_pipeline_banner;
        }
        SettingId::PicturePreset => {
            let next = cfg.picture.preset.next_selectable(delta);
            cfg.picture = PictureSettings::from_preset(next);
        }
        SettingId::MotionRcas => cfg.rs_anti_blur = !cfg.rs_anti_blur,
        SettingId::MotionRcasStrength => {
            cfg.rs_motion_sharpness_pct = cycle_u32(
                cfg.rs_motion_sharpness_pct,
                &[0, 20, 35, 45, 60, 80, 100],
                delta,
            );
        }
        SettingId::PictureSharpen => {
            cfg.picture.sharpen_pct =
                cycle_u8(cfg.picture.sharpen_pct, &[0, 20, 35, 45, 60, 80, 100], delta);
            cfg.picture.preset = PicturePreset::Custom;
        }
        SettingId::PictureClarity => {
            cfg.picture.clarity_pct =
                cycle_u8(cfg.picture.clarity_pct, &[0, 15, 30, 45, 60, 80, 100], delta);
            cfg.picture.preset = PicturePreset::Custom;
        }
        SettingId::PictureDehaze => {
            cfg.picture.dehaze_pct =
                cycle_u8(cfg.picture.dehaze_pct, &[0, 10, 20, 35, 50, 70, 90], delta);
            cfg.picture.preset = PicturePreset::Custom;
        }
        SettingId::PictureBrightness => {
            cfg.picture.brightness_pct =
                cycle_i8(cfg.picture.brightness_pct, &[-20, -10, 0, 5, 10, 20, 30], delta);
            cfg.picture.preset = PicturePreset::Custom;
        }
        SettingId::PictureContrast => {
            cfg.picture.contrast_pct =
                cycle_i8(cfg.picture.contrast_pct, &[-20, -10, 0, 6, 12, 20, 30, 40], delta);
            cfg.picture.preset = PicturePreset::Custom;
        }
        SettingId::PictureGamma => {
            cfg.picture.gamma_pct =
                cycle_u8(cfg.picture.gamma_pct, &[80, 90, 95, 100, 105, 110, 120, 130], delta);
            cfg.picture.preset = PicturePreset::Custom;
        }
        SettingId::PictureShadowLift => {
            cfg.picture.shadow_lift_pct =
                cycle_i8(cfg.picture.shadow_lift_pct, &[-10, 0, 4, 10, 20, 30, 40], delta);
            cfg.picture.preset = PicturePreset::Custom;
        }
        SettingId::PictureVibrance => {
            cfg.picture.vibrance_pct =
                cycle_i8(cfg.picture.vibrance_pct, &[-15, 0, 10, 20, 30, 45], delta);
            cfg.picture.preset = PicturePreset::Custom;
        }
        SettingId::PictureSaturation => {
            cfg.picture.saturation_pct =
                cycle_i8(cfg.picture.saturation_pct, &[-30, -15, 0, 10, 20, 35, 50], delta);
            cfg.picture.preset = PicturePreset::Custom;
        }
        SettingId::PictureTemp => {
            cfg.picture.temperature_pct =
                cycle_i8(cfg.picture.temperature_pct, &[-20, -10, 0, 8, 16, 25], delta);
            cfg.picture.preset = PicturePreset::Custom;
        }
        SettingId::PictureAntiVignette => {
            cfg.picture.vignette_pct = if cfg.picture.vignette_pct < 0 { 0 } else { -35 };
            cfg.picture.preset = PicturePreset::Custom;
        }
        SettingId::PictureSplitCompare => {
            cfg.picture.split_compare = !cfg.picture.split_compare;
        }
        SettingId::InjectEnabled => cfg.inject_enabled = !cfg.inject_enabled,
        SettingId::DspReverbBypass => cfg.dsp_reverb_bypass = !cfg.dsp_reverb_bypass,
        SettingId::KeepDrawnPipelines => cfg.keep_drawn_pipelines = !cfg.keep_drawn_pipelines,
        SettingId::KeepWorldLoad => cfg.keep_world_load = !cfg.keep_world_load,
        SettingId::KeepGraphicsPipelines => {
            cfg.keep_graphics_pipelines = !cfg.keep_graphics_pipelines;
        }
        SettingId::QuadPrewarm => cfg.quad_prewarm = !cfg.quad_prewarm,
        SettingId::HostFloatFast => cfg.host_float_fast = !cfg.host_float_fast,
        SettingId::TextureAtCache => cfg.texture_at_cache = !cfg.texture_at_cache,
        SettingId::CopyMemo => cfg.copy_memo = !cfg.copy_memo,
        SettingId::DescriptorStripes => {
            cfg.descriptor_stripes = cfg.descriptor_stripes.next(delta);
        }
        SettingId::PipelineWaitMs => {
            cfg.pipeline_wait_ms =
                cycle_u32(cfg.pipeline_wait_ms, &[0, 20, 50, 100, 250, 500], delta);
        }
        SettingId::WaitSpinUs => {
            cfg.wait_spin_us = cycle_u32(cfg.wait_spin_us, &[0, 50, 100, 250, 500, 1000], delta);
        }
        SettingId::PreloadThreads => {
            cfg.preload_threads = cfg.preload_threads.next(delta);
        }
        SettingId::PipelineHoldPrio => {
            cfg.pipeline_hold_prio = cfg.pipeline_hold_prio.next(delta);
        }
        SettingId::SubrenderWorkers => {
            cfg.subrender_workers = cfg.subrender_workers.next(delta);
        }
        SettingId::AmdInlineSmallCopies => {
            cfg.amd_inline_small_copies = !cfg.amd_inline_small_copies;
        }
        SettingId::EvenPacing => cfg.even_pacing = !cfg.even_pacing,
        SettingId::ResidencyPriority => cfg.residency_priority = !cfg.residency_priority,
        SettingId::NoTearing => cfg.no_tearing = !cfg.no_tearing,
        SettingId::WeatherFix => cfg.weather_fix = !cfg.weather_fix,
        SettingId::GhSkipAimPrefetch => cfg.gh_skip_aim_prefetch = !cfg.gh_skip_aim_prefetch,
        SettingId::GhWaveFolded => cfg.gh_wave_folded = !cfg.gh_wave_folded,
        SettingId::GhD16Bias => cfg.gh_d16_bias = !cfg.gh_d16_bias,
        SettingId::GhRecordRoom => cfg.gh_record_room = !cfg.gh_record_room,
        SettingId::VodkaAsyncCompute => cfg.vodka_async_compute = !cfg.vodka_async_compute,
        SettingId::FsrAutoExposure => cfg.fsr_auto_exposure = !cfg.fsr_auto_exposure,
        SettingId::LiveGovernor => cfg.governor_enabled = !cfg.governor_enabled,
        SettingId::AudioGuardXma => cfg.audio_guard_xma = !cfg.audio_guard_xma,
        SettingId::ProcessPriority => {
            cfg.process_priority = cfg.process_priority.next(delta);
        }
        SettingId::CompilerThrottle => {
            cfg.compiler_throttle = cfg.compiler_throttle.next(delta);
        }
        SettingId::RenderThreadPrio => {
            cfg.render_thread_priority = cycle_i32(cfg.render_thread_priority, &[0, 1, 2], delta);
        }
        SettingId::DstorageThreadPrio => {
            cfg.dstorage_thread_priority =
                cycle_i32(cfg.dstorage_thread_priority, &[-1, 0, 1, 2], delta);
        }
        SettingId::CoresMode => {
            cfg.cores_mode = cfg.cores_mode.next(delta);
        }
        SettingId::AutoHdr10 => cfg.hdr_enabled = !cfg.hdr_enabled,
        SettingId::AutoVramTuning => cfg.auto_vram_tuning = !cfg.auto_vram_tuning,
        SettingId::StreamBudgetMb => {
            cfg.stream_budget_mb = cycle_u32(
                cfg.stream_budget_mb,
                &[0, 6144, 8192, 10240, 12288, 14336, 16384],
                delta,
            );
        }
        SettingId::CardBudgetMb => {
            cfg.card_budget_mb = cycle_u32(
                cfg.card_budget_mb,
                &[0, 6144, 8192, 10240, 12288, 16384, 20480],
                delta,
            );
        }
        SettingId::AliasShare => {
            cfg.alias_share = cfg.alias_share.next(delta);
        }
        SettingId::KeptMipsMb => {
            cfg.kept_mips_mb = cycle_u32(cfg.kept_mips_mb, &[0, 512, 1024, 1536, 2048], delta);
        }
        SettingId::NvapiCvv => cfg.nvapi_cvv = !cfg.nvapi_cvv,
        SettingId::MemoryOrphans => cfg.memory_orphans = !cfg.memory_orphans,
        SettingId::KeepRamGb => {
            cfg.keep_ram_gb = cycle_u32(cfg.keep_ram_gb, &[0, 4, 8, 12, 16, 24], delta);
        }
        SettingId::DstorageStagingMb => {
            cfg.dstorage_staging_mb = cycle_u32(cfg.dstorage_staging_mb, &[0, 64, 128, 256], delta);
        }
        SettingId::DstorageWorkers => {
            cfg.dstorage_workers =
                cycle_u32(cfg.dstorage_workers, &[0, 2, 4, 6, 8, 12, 16], delta);
        }
        SettingId::DstorageCacheGb => {
            cfg.dstorage_cache_gb = cycle_u32(cfg.dstorage_cache_gb, &[0, 1, 2, 4, 8], delta);
        }
        SettingId::DisableEcoQos => cfg.disable_eco_qos = !cfg.disable_eco_qos,
        SettingId::HighResTimer => cfg.high_res_timer_1ms = !cfg.high_res_timer_1ms,
        SettingId::KeepAwake => cfg.keep_awake = !cfg.keep_awake,
        SettingId::F4OnlyMode => cfg.mod_menu_only = !cfg.mod_menu_only,
        SettingId::InputHooks => cfg.input_hooks = !cfg.input_hooks,
        SettingId::HudEnabled => cfg.hud_enabled = !cfg.hud_enabled,
        SettingId::HudSparkline => cfg.hud_sparkline = !cfg.hud_sparkline,
        SettingId::HudCorner => {
            cfg.hud_corner = cfg.hud_corner.next(delta);
        }
        SettingId::UiScale => {
            cfg.ui_scale = cfg.ui_scale.next(delta);
        }
        SettingId::PromptsMode => {
            cfg.prompts_mode = cfg.prompts_mode.next(delta);
        }
        SettingId::MouseCamera => {
            cfg.mouse_camera = cfg.mouse_camera.next(delta);
        }
        SettingId::KeyboardDriving => cfg.keyboard_driving = !cfg.keyboard_driving,
        SettingId::FlightMouse => cfg.flight_mouse = !cfg.flight_mouse,
        SettingId::DsTriggers => cfg.ds_triggers = !cfg.ds_triggers,
        SettingId::TrainerCompat => cfg.trainer_compat = !cfg.trainer_compat,
        SettingId::LarpPerfOverlay => cfg.larp_perf_overlay_boot = !cfg.larp_perf_overlay_boot,
        SettingId::MouseNav => cfg.mouse_nav = !cfg.mouse_nav,
        SettingId::QuickHotkeys => cfg.quick_hotkeys = !cfg.quick_hotkeys,
        SettingId::GhNativeMenu => cfg.gh_native_menu = !cfg.gh_native_menu,
        SettingId::AutoCheckUpdates => cfg.auto_check_updates = !cfg.auto_check_updates,
        SettingId::AutoInstallUpdates => cfg.auto_install_updates = !cfg.auto_install_updates,
        SettingId::CloseOnPlay => {
            *close_on_play = !*close_on_play;
            #[cfg(not(test))]
            ops::save_close_on_play(*close_on_play);
        }
    }
    cfg.active_profile = ActiveProfile::Custom;
}

/// Resets a single setting back to the hardware-probed Auto-Tune Balanced default.
pub fn reset_single_setting(
    id: SettingId,
    cfg: &mut BoostConfig,
    defaults: &BoostConfig,
    close_on_play: &mut bool,
) {
    match id {
        SettingId::ConsoleTarget => {
            cfg.ps5_pro_quality = defaults.ps5_pro_quality;
            cfg.f10_picture_target = defaults.f10_picture_target;
        }
        SettingId::UpscalerEngine => cfg.upscaler_choice = defaults.upscaler_choice,
        SettingId::DlssPreset => cfg.dlss_preset = defaults.dlss_preset,
        SettingId::Dlss5Neural => cfg.dlss5_enabled = defaults.dlss5_enabled,
        SettingId::Dlss5Profile => cfg.dlss5_profile = defaults.dlss5_profile,
        SettingId::Dlss5Style => cfg.dlss5_style = defaults.dlss5_style,
        SettingId::Dlss5Intensity => cfg.dlss5_intensity_pct = defaults.dlss5_intensity_pct,
        SettingId::Dlss5WorkScale => cfg.dlss5_work_scale_pct = defaults.dlss5_work_scale_pct,
        SettingId::Dlss5NrPasses => cfg.dlss5_nr_passes = defaults.dlss5_nr_passes,
        SettingId::Dlss5NrInterval => cfg.dlss5_nr_interval = defaults.dlss5_nr_interval,
        SettingId::Dlss5NrPreset => cfg.dlss5_nr_preset = defaults.dlss5_nr_preset,
        SettingId::Dlss5Stabilizer => cfg.dlss5_stabilizer = defaults.dlss5_stabilizer,
        SettingId::Dlss5SkinProtect => cfg.dlss5_skin_protection = defaults.dlss5_skin_protection,
        SettingId::Dlss5ArchSpoof => cfg.dlss5_arch_spoof = defaults.dlss5_arch_spoof,
        SettingId::NvidiaShadowReplace => {
            cfg.nvidia_shadow_replace = defaults.nvidia_shadow_replace;
        }
        SettingId::SharpenerFilter => cfg.vodka_sharpener = defaults.vodka_sharpener,
        SettingId::NeuralClarity => cfg.neural_clarity = defaults.neural_clarity,
        SettingId::VodkaDrawScale => cfg.vodka_draw_scale_pct = defaults.vodka_draw_scale_pct,
        SettingId::VodkaCrowdDensity => {
            cfg.vodka_crowd_density_pct = defaults.vodka_crowd_density_pct;
        }
        SettingId::VodkaTrafficDensity => {
            cfg.vodka_traffic_density_pct = defaults.vodka_traffic_density_pct;
        }
        SettingId::UltraRtVisuals => cfg.ultra_rt_visuals = defaults.ultra_rt_visuals,
        SettingId::RayReconstruction => {
            cfg.vodka_ray_reconstruction = defaults.vodka_ray_reconstruction;
        }
        SettingId::GhRrRaw => cfg.gh_rr_raw = defaults.gh_rr_raw,
        SettingId::GhRrCoat => cfg.gh_rr_coat = defaults.gh_rr_coat,
        SettingId::GhRtGiUltra => cfg.gh_rt_gi_ultra = defaults.gh_rt_gi_ultra,
        SettingId::RtPositionsPool => cfg.rt_positions_mb = defaults.rt_positions_mb,
        SettingId::AmdCrashShield => cfg.amd_crash_shield = defaults.amd_crash_shield,
        SettingId::KeepGameTaa => cfg.keep_game_taa = defaults.keep_game_taa,
        SettingId::FrameGenBackend => cfg.frame_generator_choice = defaults.frame_generator_choice,
        SettingId::FrameGenMult => cfg.dlss5_fg_mult = defaults.dlss5_fg_mult,
        SettingId::MfgUnlocker => cfg.mfg_unlocker = defaults.mfg_unlocker,
        SettingId::FsrFgVersion => cfg.fsr_fg_version = defaults.fsr_fg_version,
        SettingId::FgHudless => cfg.fg_hudless = defaults.fg_hudless,
        SettingId::FgPaceMade => cfg.fg_pace_made = defaults.fg_pace_made,
        SettingId::BogdyStreamlineShield => {
            cfg.bogdy_streamline_shield = defaults.bogdy_streamline_shield;
        }
        SettingId::Dlss5FgLite => cfg.dlss5_fg_lite = defaults.dlss5_fg_lite,
        SettingId::Dlss5FgUiProtect => cfg.dlss5_fg_ui_protect = defaults.dlss5_fg_ui_protect,
        SettingId::Dlss5GpuWaitCapture => {
            cfg.dlss5_gpu_wait_capture = defaults.dlss5_gpu_wait_capture;
        }
        SettingId::LowLatency => {
            cfg.reflex_mode = defaults.reflex_mode;
            cfg.amd_antilag2 = defaults.amd_antilag2;
        }
        SettingId::ReflexSleep => cfg.reflex_sleep = defaults.reflex_sleep,
        SettingId::Reflex2AntiSmear => cfg.reflex2_anti_smear = defaults.reflex2_anti_smear,
        SettingId::Reflex2DrawAhead => {
            cfg.reflex2_draw_ahead_pct = defaults.reflex2_draw_ahead_pct;
        }
        SettingId::DisplayMode => cfg.display_mode = defaults.display_mode,
        SettingId::BorderlessFlip => cfg.borderless_flip = defaults.borderless_flip,
        SettingId::StretchAspect => cfg.stretch_aspect = defaults.stretch_aspect,
        SettingId::FpsCap => cfg.fps_cap = defaults.fps_cap,
        SettingId::VodkaVsync => cfg.vodka_vsync = defaults.vodka_vsync,
        SettingId::VodkaHideBanner => {
            cfg.vodka_hide_pipeline_banner = defaults.vodka_hide_pipeline_banner;
        }
        SettingId::PicturePreset => cfg.picture = defaults.picture,
        SettingId::MotionRcas => cfg.rs_anti_blur = defaults.rs_anti_blur,
        SettingId::MotionRcasStrength => {
            cfg.rs_motion_sharpness_pct = defaults.rs_motion_sharpness_pct;
        }
        SettingId::PictureSharpen => cfg.picture.sharpen_pct = defaults.picture.sharpen_pct,
        SettingId::PictureClarity => cfg.picture.clarity_pct = defaults.picture.clarity_pct,
        SettingId::PictureDehaze => cfg.picture.dehaze_pct = defaults.picture.dehaze_pct,
        SettingId::PictureBrightness => {
            cfg.picture.brightness_pct = defaults.picture.brightness_pct;
        }
        SettingId::PictureContrast => cfg.picture.contrast_pct = defaults.picture.contrast_pct,
        SettingId::PictureGamma => cfg.picture.gamma_pct = defaults.picture.gamma_pct,
        SettingId::PictureShadowLift => {
            cfg.picture.shadow_lift_pct = defaults.picture.shadow_lift_pct;
        }
        SettingId::PictureVibrance => cfg.picture.vibrance_pct = defaults.picture.vibrance_pct,
        SettingId::PictureSaturation => {
            cfg.picture.saturation_pct = defaults.picture.saturation_pct;
        }
        SettingId::PictureTemp => cfg.picture.temperature_pct = defaults.picture.temperature_pct,
        SettingId::PictureAntiVignette => cfg.picture.vignette_pct = defaults.picture.vignette_pct,
        SettingId::PictureSplitCompare => {
            cfg.picture.split_compare = defaults.picture.split_compare;
        }
        SettingId::InjectEnabled => cfg.inject_enabled = defaults.inject_enabled,
        SettingId::DspReverbBypass => cfg.dsp_reverb_bypass = defaults.dsp_reverb_bypass,
        SettingId::KeepDrawnPipelines => cfg.keep_drawn_pipelines = defaults.keep_drawn_pipelines,
        SettingId::KeepWorldLoad => cfg.keep_world_load = defaults.keep_world_load,
        SettingId::KeepGraphicsPipelines => {
            cfg.keep_graphics_pipelines = defaults.keep_graphics_pipelines;
        }
        SettingId::QuadPrewarm => cfg.quad_prewarm = defaults.quad_prewarm,
        SettingId::HostFloatFast => cfg.host_float_fast = defaults.host_float_fast,
        SettingId::TextureAtCache => cfg.texture_at_cache = defaults.texture_at_cache,
        SettingId::CopyMemo => cfg.copy_memo = defaults.copy_memo,
        SettingId::DescriptorStripes => cfg.descriptor_stripes = defaults.descriptor_stripes,
        SettingId::PipelineWaitMs => cfg.pipeline_wait_ms = defaults.pipeline_wait_ms,
        SettingId::WaitSpinUs => cfg.wait_spin_us = defaults.wait_spin_us,
        SettingId::PreloadThreads => cfg.preload_threads = defaults.preload_threads,
        SettingId::PipelineHoldPrio => cfg.pipeline_hold_prio = defaults.pipeline_hold_prio,
        SettingId::SubrenderWorkers => cfg.subrender_workers = defaults.subrender_workers,
        SettingId::AmdInlineSmallCopies => {
            cfg.amd_inline_small_copies = defaults.amd_inline_small_copies;
        }
        SettingId::EvenPacing => cfg.even_pacing = defaults.even_pacing,
        SettingId::ResidencyPriority => cfg.residency_priority = defaults.residency_priority,
        SettingId::NoTearing => cfg.no_tearing = defaults.no_tearing,
        SettingId::WeatherFix => cfg.weather_fix = defaults.weather_fix,
        SettingId::GhSkipAimPrefetch => cfg.gh_skip_aim_prefetch = defaults.gh_skip_aim_prefetch,
        SettingId::GhWaveFolded => cfg.gh_wave_folded = defaults.gh_wave_folded,
        SettingId::GhD16Bias => cfg.gh_d16_bias = defaults.gh_d16_bias,
        SettingId::GhRecordRoom => cfg.gh_record_room = defaults.gh_record_room,
        SettingId::VodkaAsyncCompute => cfg.vodka_async_compute = defaults.vodka_async_compute,
        SettingId::FsrAutoExposure => cfg.fsr_auto_exposure = defaults.fsr_auto_exposure,
        SettingId::LiveGovernor => cfg.governor_enabled = defaults.governor_enabled,
        SettingId::AudioGuardXma => cfg.audio_guard_xma = defaults.audio_guard_xma,
        SettingId::ProcessPriority => cfg.process_priority = defaults.process_priority,
        SettingId::CompilerThrottle => cfg.compiler_throttle = defaults.compiler_throttle,
        SettingId::RenderThreadPrio => {
            cfg.render_thread_priority = defaults.render_thread_priority;
        }
        SettingId::DstorageThreadPrio => {
            cfg.dstorage_thread_priority = defaults.dstorage_thread_priority;
        }
        SettingId::CoresMode => cfg.cores_mode = defaults.cores_mode,
        SettingId::AutoHdr10 => cfg.hdr_enabled = defaults.hdr_enabled,
        SettingId::AutoVramTuning => cfg.auto_vram_tuning = defaults.auto_vram_tuning,
        SettingId::StreamBudgetMb => cfg.stream_budget_mb = defaults.stream_budget_mb,
        SettingId::CardBudgetMb => cfg.card_budget_mb = defaults.card_budget_mb,
        SettingId::AliasShare => cfg.alias_share = defaults.alias_share,
        SettingId::KeptMipsMb => cfg.kept_mips_mb = defaults.kept_mips_mb,
        SettingId::NvapiCvv => cfg.nvapi_cvv = defaults.nvapi_cvv,
        SettingId::MemoryOrphans => cfg.memory_orphans = defaults.memory_orphans,
        SettingId::KeepRamGb => cfg.keep_ram_gb = defaults.keep_ram_gb,
        SettingId::DstorageStagingMb => cfg.dstorage_staging_mb = defaults.dstorage_staging_mb,
        SettingId::DstorageWorkers => cfg.dstorage_workers = defaults.dstorage_workers,
        SettingId::DstorageCacheGb => cfg.dstorage_cache_gb = defaults.dstorage_cache_gb,
        SettingId::DisableEcoQos => cfg.disable_eco_qos = defaults.disable_eco_qos,
        SettingId::HighResTimer => cfg.high_res_timer_1ms = defaults.high_res_timer_1ms,
        SettingId::KeepAwake => cfg.keep_awake = defaults.keep_awake,
        SettingId::F4OnlyMode => cfg.mod_menu_only = defaults.mod_menu_only,
        SettingId::InputHooks => cfg.input_hooks = defaults.input_hooks,
        SettingId::HudEnabled => cfg.hud_enabled = defaults.hud_enabled,
        SettingId::HudSparkline => cfg.hud_sparkline = defaults.hud_sparkline,
        SettingId::HudCorner => cfg.hud_corner = defaults.hud_corner,
        SettingId::UiScale => cfg.ui_scale = defaults.ui_scale,
        SettingId::PromptsMode => cfg.prompts_mode = defaults.prompts_mode,
        SettingId::MouseCamera => cfg.mouse_camera = defaults.mouse_camera,
        SettingId::KeyboardDriving => cfg.keyboard_driving = defaults.keyboard_driving,
        SettingId::FlightMouse => cfg.flight_mouse = defaults.flight_mouse,
        SettingId::DsTriggers => cfg.ds_triggers = defaults.ds_triggers,
        SettingId::TrainerCompat => cfg.trainer_compat = defaults.trainer_compat,
        SettingId::LarpPerfOverlay => {
            cfg.larp_perf_overlay_boot = defaults.larp_perf_overlay_boot;
        }
        SettingId::MouseNav => cfg.mouse_nav = defaults.mouse_nav,
        SettingId::QuickHotkeys => cfg.quick_hotkeys = defaults.quick_hotkeys,
        SettingId::GhNativeMenu => cfg.gh_native_menu = defaults.gh_native_menu,
        SettingId::AutoCheckUpdates => cfg.auto_check_updates = defaults.auto_check_updates,
        SettingId::AutoInstallUpdates => cfg.auto_install_updates = defaults.auto_install_updates,
        SettingId::CloseOnPlay => {
            *close_on_play = false;
            #[cfg(not(test))]
            ops::save_close_on_play(false);
        }
    }
}

/// Loads `BoostConfig` for the given runtime & optional folder path.
pub fn load_universal_config(
    rt: RuntimeTarget,
    dir: Option<&Path>,
    hw: &HardwareProfile,
) -> BoostConfig {
    if rt == RuntimeTarget::TrainerOnly {
        let ini = ops::standalone_stage_dir().join("M0Config.ini");
        if ini.is_file() {
            return BoostConfig::load_from_file(&ini, hw);
        }
        let mut cfg = BoostConfig::for_hardware(hw);
        cfg.mod_menu_only = true;
        return cfg;
    }
    if let Some(d) = dir {
        let ini = d.join("M0ModMenu").join("M0Config.ini");
        if ini.is_file() {
            return BoostConfig::load_from_file(&ini, hw);
        }
    }
    BoostConfig::for_hardware(hw)
}

/// Saves `BoostConfig` cleanly to the active port's `M0ModMenu\M0Config.ini` without breaking
/// port-specific constraints (e.g. zero `options.ini` writes on VODKA / LMB / TrainerOnly).
pub fn save_universal_config(
    rt: RuntimeTarget,
    dir: Option<&Path>,
    cfg: &BoostConfig,
) -> Result<PathBuf, String> {
    let target_dir = if rt == RuntimeTarget::TrainerOnly {
        ops::standalone_stage_dir()
    } else if let Some(d) = dir {
        d.join("M0ModMenu")
    } else {
        ops::standalone_stage_dir()
    };
    std::fs::create_dir_all(&target_dir)
        .map_err(|e| format!("Failed creating {}: {e}", target_dir.display()))?;
    cfg.save(&target_dir)
        .map_err(|e| format!("Failed saving {}: {e}", target_dir.display()))
}

// ============================================================================
// LEGACY BUILD SCANNER, CONSOLIDATOR & ROLLBACK BACKUP
// ============================================================================

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LegacyStatus {
    Detected,
    Migrated,
    VerifiedCurrent,
}

#[derive(Clone, Debug)]
pub struct LegacyArtifact {
    pub id: String,
    pub label: String,
    pub path: PathBuf,
    pub is_dll: bool,
    pub sha256_short: String,
    pub m0_signed_marker: bool,
    pub status: LegacyStatus,
    pub note: String,
}

const LEGACY_EXE_NAMES: &[(&str, &str)] = &[
    (
        "M0-Mod-Menu-Larp.exe",
        "Imports Larp presets, hotkeys & Larp\\bin\\dxgi.dll chain",
    ),
    (
        "M0-Vodka-Booster.exe",
        "Consolidates VODKA Booster & launcher-config.json settings",
    ),
    (
        "M0-Trainer-Only.exe",
        "Consolidates F4 Trainer-Only injector & custom DLL list",
    ),
    (
        "M0-LarpMoreBetter-Launcher.exe",
        "Consolidates LMB lmb.toml & mods\\M0ModMenu.dll setup",
    ),
    (
        "VIctory-Bogdy-nvidia-Launcher.exe",
        "Consolidates Bogdy NVIDIA/AMD Streamline & bogdy-cache paths",
    ),
];

pub fn migration_backup_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("M0ModMenu")
        .join("migration_backup")
}

fn check_m0_marker(path: &Path) -> bool {
    let Ok(bytes) = std::fs::read(path) else {
        return false;
    };
    bytes.starts_with(b"MZ")
        && (bytes
            .windows(b"M0ModMenuProxyMarker".len())
            .any(|w| w == b"M0ModMenuProxyMarker")
            || bytes
                .windows(b"LarpBoostProxyMarker".len())
                .any(|w| w == b"LarpBoostProxyMarker"))
}

fn short_sha256(path: &Path) -> String {
    match sha256_file(path) {
        Ok(h) if h.len() >= 12 => format!("{}…", &h[..12]),
        Ok(h) => h,
        Err(_) => "unreadable".into(),
    }
}

/// Scans current exe directory and all detected GTA VI port folders for legacy M0 executables
/// and installed DXGI / mods DLLs, computing real SHA-256 hashes and PE marker verification.
pub fn scan_legacy_artifacts(paths: &UniversalPaths) -> Vec<LegacyArtifact> {
    let cur_exe = std::env::current_exe().ok();
    let mut search_dirs: Vec<PathBuf> = Vec::new();
    if let Some(ref exe) = cur_exe
        && let Some(p) = exe.parent()
    {
        search_dirs.push(p.to_path_buf());
        if let Some(gp) = p.parent() {
            search_dirs.push(gp.to_path_buf());
        }
    }
    for opt in [&paths.larp, &paths.vodka, &paths.bogdy, &paths.lmb] {
        if let Some(d) = opt {
            search_dirs.push(d.clone());
            if let Some(p) = d.parent() {
                search_dirs.push(p.to_path_buf());
            }
        }
    }

    let mut seen: Vec<PathBuf> = Vec::new();
    let mut out: Vec<LegacyArtifact> = Vec::new();
    let mut idx = 0usize;

    for dir in &search_dirs {
        for &(exe_name, note) in LEGACY_EXE_NAMES {
            let cand = dir.join(exe_name);
            if !cand.is_file() {
                continue;
            }
            let canon = std::fs::canonicalize(&cand).unwrap_or_else(|_| cand.clone());
            if seen.iter().any(|s| s == &canon) {
                continue;
            }
            // Skip if this exact file is the currently running universal EXE
            if let Some(ref cur) = cur_exe {
                let cur_canon = std::fs::canonicalize(cur).unwrap_or_else(|_| cur.clone());
                if cur_canon == canon {
                    continue;
                }
            }
            seen.push(canon);
            idx += 1;
            out.push(LegacyArtifact {
                id: format!("exe_{idx}"),
                label: exe_name.to_owned(),
                path: cand.clone(),
                is_dll: false,
                sha256_short: short_sha256(&cand),
                m0_signed_marker: check_m0_marker(&cand),
                status: LegacyStatus::Detected,
                note: note.to_owned(),
            });
        }
    }

    // Check installed M0 DLLs across detected ports
    let dll_checks: &[(&Option<PathBuf>, &str, &str)] = &[
        (&paths.larp, "bin\\dxgi.dll", "Larp\\bin\\dxgi.dll"),
        (&paths.larp, "mods\\M0ModMenu.dll", "Larp\\mods\\M0ModMenu.dll"),
        (&paths.vodka, "dxgi.dll", "Vodka\\dxgi.dll"),
        (&paths.bogdy, "mods\\M0ModMenu.dll", "Bogdy\\mods\\M0ModMenu.dll"),
        (&paths.lmb, "mods\\M0ModMenu.dll", "LMB\\mods\\M0ModMenu.dll"),
    ];
    for &(root_opt, rel, label) in dll_checks {
        if let Some(root) = root_opt {
            let p = root.join(rel);
            if p.is_file() {
                idx += 1;
                let signed = check_m0_marker(&p);
                out.push(LegacyArtifact {
                    id: format!("dll_{idx}"),
                    label: (*label).to_owned(),
                    path: p.clone(),
                    is_dll: true,
                    sha256_short: short_sha256(&p),
                    m0_signed_marker: signed,
                    status: if signed {
                        LegacyStatus::VerifiedCurrent
                    } else {
                        LegacyStatus::Detected
                    },
                    note: if signed {
                        "Verified M0 proxy/mod DLL (PE marker + SHA-256 OK)".into()
                    } else {
                        "Non-M0 DLL detected — preserved cleanly via dxgi_chain.dll".into()
                    },
                });
            }
        }
    }

    out
}

/// Consolidates a single legacy executable by backing it up into `%LOCALAPPDATA%\M0ModMenu\migration_backup\`
/// (with SHA-256 verification for 1-click rollback) and removing the redundant legacy EXE.
pub fn migrate_legacy_artifact(art: &mut LegacyArtifact) -> Result<String, String> {
    if art.status == LegacyStatus::Migrated || art.status == LegacyStatus::VerifiedCurrent {
        return Ok(format!("{} already unified.", art.label));
    }
    if art.is_dll {
        art.status = LegacyStatus::VerifiedCurrent;
        return Ok(format!("Verified {} ({})", art.label, art.sha256_short));
    }
    if !art.path.is_file() {
        art.status = LegacyStatus::Migrated;
        return Ok(format!("{} already removed.", art.label));
    }

    let backup_root = migration_backup_dir();
    std::fs::create_dir_all(&backup_root)
        .map_err(|e| format!("Failed creating migration backup dir: {e}"))?;
    let src_hash = sha256_file(&art.path)
        .map_err(|e| format!("Failed hashing {}: {e}", art.path.display()))?;
    let bak_name = format!("{}.bak", art.label);
    let bak_path = backup_root.join(&bak_name);
    let manifest_path = backup_root.join(format!("{}.origin.txt", art.label));

    std::fs::copy(&art.path, &bak_path)
        .map_err(|e| format!("Failed backing up {}: {e}", art.label))?;
    let bak_hash = sha256_file(&bak_path)
        .map_err(|e| format!("Failed verifying backup hash for {}: {e}", art.label))?;
    if !src_hash.eq_ignore_ascii_case(&bak_hash) {
        let _ = std::fs::remove_file(&bak_path);
        return Err(format!("Backup SHA-256 mismatch for {} — aborted!", art.label));
    }
    let _ = std::fs::write(&manifest_path, art.path.to_string_lossy().as_bytes());

    std::fs::remove_file(&art.path)
        .map_err(|e| format!("Backed up {} but could not remove original (in use?): {e}", art.label))?;
    art.status = LegacyStatus::Migrated;
    Ok(format!(
        "Migrated {} -> Universal v3.0 (rollback backup verified: {})",
        art.label,
        &bak_hash[..12.min(bak_hash.len())]
    ))
}

/// Restores all legacy executables previously backed up in `%LOCALAPPDATA%\M0ModMenu\migration_backup\`.
pub fn rollback_legacy_migrations() -> Result<Vec<String>, String> {
    let backup_root = migration_backup_dir();
    if !backup_root.is_dir() {
        return Err("No migration backups found to roll back.".into());
    }
    let mut restored = Vec::new();
    let rd = std::fs::read_dir(&backup_root)
        .map_err(|e| format!("Failed reading backup folder: {e}"))?;
    for entry in rd.flatten() {
        let p = entry.path();
        let Some(name) = p.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if let Some(orig_name) = name.strip_suffix(".bak") {
            let manifest = backup_root.join(format!("{orig_name}.origin.txt"));
            if let Ok(dst_str) = std::fs::read_to_string(&manifest) {
                let dst = PathBuf::from(dst_str.trim());
                if let Some(parent) = dst.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                if std::fs::copy(&p, &dst).is_ok() {
                    let _ = std::fs::remove_file(&p);
                    let _ = std::fs::remove_file(&manifest);
                    restored.push(format!("Restored {} -> {}", orig_name, dst.display()));
                }
            }
        }
    }
    if restored.is_empty() {
        return Err("No migration backups found to roll back.".into());
    }
    Ok(restored)
}

/// Returns the per-user M0 launcher data directory (`%LOCALAPPDATA%\M0ModMenu`).
pub fn launcher_data_dir() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("APPDATA"))
        .map(|base| PathBuf::from(base).join("M0ModMenu"))
}

/// Completely uninstalls the M0 Universal Launcher:
/// - When `uninstall_ports` is true, removes M0 from every detected port in `paths`
///   (ignoring already-uninstalled errors).
/// - Cleans `%LOCALAPPDATA%\M0ModMenu\` and `ops::standalone_stage_dir()`.
/// - On Windows (outside tests), spawns a detached hidden `cmd.exe` self-delete helper
///   so `M0-Universal-Launcher.exe` is cleanly removed after exit.
pub fn uninstall_complete_launcher(
    paths: &UniversalPaths,
    uninstall_ports: bool,
) -> Result<Vec<String>, String> {
    let data_dir = launcher_data_dir();
    let stage_dir = ops::standalone_stage_dir();
    uninstall_complete_launcher_inner(
        paths,
        uninstall_ports,
        data_dir.as_deref(),
        Some(stage_dir.as_path()),
    )
}

fn uninstall_complete_launcher_inner(
    paths: &UniversalPaths,
    uninstall_ports: bool,
    data_dir: Option<&Path>,
    stage_dir: Option<&Path>,
) -> Result<Vec<String>, String> {
    let mut logs: Vec<String> = Vec::new();

    if uninstall_ports {
        if let Some(dir) = paths.larp.as_deref() {
            match ops::uninstall_m0(dir, true) {
                Ok(lines) => logs.extend(lines),
                Err(e) => logs.push(format!("Larp skipped: {e}")),
            }
        }
        if let Some(dir) = paths.vodka.as_deref() {
            match ops::uninstall_m0_vodka(dir, true) {
                Ok(lines) => logs.extend(lines),
                Err(e) => logs.push(format!("VODKA skipped: {e}")),
            }
        }
        if let Some(dir) = paths.bogdy.as_deref() {
            match ops::uninstall_m0_bogdy(dir, true) {
                Ok(lines) => logs.extend(lines),
                Err(e) => logs.push(format!("Bogdy skipped: {e}")),
            }
        }
        if let Some(dir) = paths.lmb.as_deref() {
            match ops::uninstall_m0_lmb(dir, true) {
                Ok(lines) => logs.extend(lines),
                Err(e) => logs.push(format!("LMB skipped: {e}")),
            }
        }
        if let Some(dir) = paths.tequila.as_deref() {
            match ops::uninstall_m0_tequila(dir, true) {
                Ok(lines) => logs.extend(lines),
                Err(e) => logs.push(format!("Tequila skipped: {e}")),
            }
        }
        if let Some(dir) = paths.suspect.as_deref() {
            match ops::uninstall_m0_suspect(dir, true) {
                Ok(lines) => logs.extend(lines),
                Err(e) => logs.push(format!("Suspect skipped: {e}")),
            }
        }
        if let Some(dir) = paths.mandy.as_deref() {
            match ops::uninstall_m0_mandy(dir, true) {
                Ok(lines) => logs.extend(lines),
                Err(e) => logs.push(format!("Mandy skipped: {e}")),
            }
        }
        if let Some(dir) = paths.leila.as_deref() {
            match ops::uninstall_m0_leila(dir, true) {
                Ok(lines) => logs.extend(lines),
                Err(e) => logs.push(format!("Leila skipped: {e}")),
            }
        }
    }

    // Clean standalone staging directory first (may live inside or outside %LOCALAPPDATA%\M0ModMenu).
    if let Some(stage) = stage_dir
        && stage.exists()
    {
        match std::fs::remove_dir_all(stage) {
            Ok(()) => logs.push(format!("Removed standalone staging dir: {}", stage.display())),
            Err(e) => logs.push(format!(
                "Warning: could not remove standalone staging dir {}: {e}",
                stage.display()
            )),
        }
    }

    // Clean %LOCALAPPDATA%\M0ModMenu\
    if let Some(data) = data_dir
        && data.exists()
    {
        std::fs::remove_dir_all(data)
            .map_err(|e| format!("Failed removing launcher data dir {}: {e}", data.display()))?;
        logs.push(format!("Removed launcher data dir: {}", data.display()));
    }

    #[cfg(all(windows, not(test)))]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        if let Ok(exe) = std::env::current_exe() {
            let exe_str = exe.to_string_lossy();
            let raw_cmd = format!("/C ping 127.0.0.1 -n 3 >NUL & del /F /Q \"{exe_str}\"");
            match std::process::Command::new("cmd.exe")
                .raw_arg(&raw_cmd)
                .creation_flags(CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP)
                .spawn()
            {
                Ok(_) => logs.push(format!("Scheduled self-removal of {}", exe.display())),
                Err(e) => logs.push(format!(
                    "Warning: could not schedule launcher binary removal: {e}"
                )),
            }
        }
    }

    logs.push("M0 Universal Launcher complete uninstall finished.".into());
    Ok(logs)
}

// ============================================================================
// ADMIN ELEVATION (UAC) & 1-CLICK FIX PERMISSION CHECKS
// ============================================================================

/// Returns `true` if the current process holds Windows Administrator elevation.
#[cfg(windows)]
pub fn is_process_elevated() -> bool {
    use std::ffi::c_void;

    const TOKEN_QUERY: u32 = 0x0008;
    const TOKEN_ELEVATION_CLASS: u32 = 20;

    #[repr(C)]
    struct TokenElevation {
        token_is_elevated: u32,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> *mut c_void;
        fn CloseHandle(h_object: *mut c_void) -> i32;
    }

    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn OpenProcessToken(
            process_handle: *mut c_void,
            desired_access: u32,
            token_handle: *mut *mut c_void,
        ) -> i32;
        fn GetTokenInformation(
            token_handle: *mut c_void,
            token_information_class: u32,
            token_information: *mut c_void,
            token_information_length: u32,
            return_length: *mut u32,
        ) -> i32;
    }

    unsafe {
        let mut token: *mut c_void = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 || token.is_null() {
            return false;
        }
        let mut elev = TokenElevation {
            token_is_elevated: 0,
        };
        let mut ret_len: u32 = 0;
        let ok = GetTokenInformation(
            token,
            TOKEN_ELEVATION_CLASS,
            (&mut elev as *mut TokenElevation).cast::<c_void>(),
            std::mem::size_of::<TokenElevation>() as u32,
            &mut ret_len,
        );
        let _ = CloseHandle(token);
        ok != 0 && elev.token_is_elevated != 0
    }
}

#[cfg(not(windows))]
pub fn is_process_elevated() -> bool {
    false
}

/// Relaunches the current `M0-Universal-Launcher.exe` elevated via Windows UAC (`runas`),
/// preserving the active `RuntimeTarget` via `--runtime <kind>`.
#[cfg(windows)]
pub fn relaunch_as_administrator(rt: RuntimeTarget) -> Result<(), String> {
    let exe = std::env::current_exe()
        .map_err(|e| format!("Failed resolving launcher executable path: {e}"))?;
    let verb_w: Vec<u16> = "runas\0".encode_utf16().collect();
    let file_w: Vec<u16> = exe
        .as_os_str()
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let params = format!("--runtime {}", rt.legacy_kind());
    let params_w: Vec<u16> = params.encode_utf16().chain(std::iter::once(0)).collect();
    let dir_w: Vec<u16> = exe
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
            verb_w.as_ptr(),
            file_w.as_ptr(),
            params_w.as_ptr(),
            dir_w.as_ptr(),
            1, // SW_SHOWNORMAL
        )
    };
    if rc > 32 {
        Ok(())
    } else {
        Err(format!(
            "UAC elevation cancelled or failed (ShellExecuteW code {rc})."
        ))
    }
}

#[cfg(not(windows))]
pub fn relaunch_as_administrator(_rt: RuntimeTarget) -> Result<(), String> {
    Err("Administrator elevation is only supported on Windows.".into())
}

fn is_protected_or_readonly_dir(dir: &Path) -> bool {
    let lower = dir.to_string_lossy().to_ascii_lowercase();
    if lower.contains("\\program files\\")
        || lower.contains("\\program files (x86)\\")
        || lower.ends_with("\\program files")
        || lower.ends_with("\\program files (x86)")
    {
        return true;
    }
    if dir.is_dir() {
        let probe = dir.join(format!(".m0_write_probe_{}", std::process::id()));
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&probe)
        {
            Ok(_) => {
                let _ = std::fs::remove_file(&probe);
                false
            }
            Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => true,
            Err(_) => false,
        }
    } else {
        false
    }
}

/// Returns `Some(reason)` when the current action/environment requires Administrator elevation,
/// or `None` if already elevated or no protected locations / driver profiles need elevation.
pub fn admin_requirement_reason(
    paths: &UniversalPaths,
    hw: &HardwareProfile,
    rt: RuntimeTarget,
) -> Option<String> {
    if is_process_elevated() {
        return None;
    }
    admin_requirement_reason_unprivileged(paths, hw, rt)
}

fn admin_requirement_reason_unprivileged(
    paths: &UniversalPaths,
    hw: &HardwareProfile,
    rt: RuntimeTarget,
) -> Option<String> {
    let mut protected_ports: Vec<&'static str> = Vec::new();
    for (name, opt) in [
        ("Larp", &paths.larp),
        ("VODKA", &paths.vodka),
        ("Tequila", &paths.tequila),
        ("Bogdy", &paths.bogdy),
        ("Suspect", &paths.suspect),
        ("LMB", &paths.lmb),
        ("CNF", &paths.cnf),
        ("Mandy", &paths.mandy),
        ("Leila", &paths.leila),
    ] {
        if let Some(dir) = opt.as_deref()
            && is_protected_or_readonly_dir(dir)
        {
            protected_ports.push(name);
        }
    }

    let lmb_needs_nv = rt == RuntimeTarget::Lmb
        && paths
            .lmb
            .as_deref()
            .map_or(true, ops::lmb_supports_legacy_nvprofile);
    let needs_nvprofile = hw.is_nvidia && (rt == RuntimeTarget::Bogdy || lmb_needs_nv);

    match (needs_nvprofile, protected_ports.is_empty()) {
        (true, false) => Some(format!(
            "Administrator rights required for NVIDIA Driver Shader Heap (nvprofile) and protected folder(s): {}.",
            protected_ports.join(", ")
        )),
        (true, true) => Some(
            "Administrator rights required to apply the NVIDIA Driver Shader Heap fix (nvprofile) for Bogdy/LMB."
                .into(),
        ),
        (false, false) => Some(format!(
            "Administrator rights required to modify protected/Program Files folder(s): {}.",
            protected_ports.join(", ")
        )),
        (false, true) => None,
    }
}

// ============================================================================
// GOLDEN HOUR v0.6.8 TEMPLATE-SAFE 48-KEY PRESET WRITER, UNDO & VISE GUARD
// ============================================================================

/// 16 CPU/RAM/streaming-heavy `settings.ini` keys held at `default` when `advice.limit_busy_rows`
/// is active (with `lod_scale = 0.75` on `Light` + `limit_busy_rows`).
pub const GH_BUSY: &[&str] = &[
    "lod_scale",
    "grass_lod",
    "small_cull_threshold",
    "max_tex_upgrades_per_frame",
    "texture_streaming_quality",
    "ped_max_texture_quality",
    "ped_prop_max_texture_quality",
    "vehicle_max_texture_quality",
    "vehicle_hd_count",
    "weapon_max_texture_quality",
    "tree_quality",
    "tree_tessellation_enabled",
    "imposter_quality",
    "vehicle_lod_bias",
    "hair_simulation_quality",
    "fur_display_quality",
];

/// Hardware-fitted `[picture]` keys populated from `GoldenHourAdvice` + `HardwareProfile`.
pub const GH_FITTED: &[&str] = &[
    "upscaler",
    "upscaler_mode",
    "frame_generation",
    "frame_generator",
    "reflex",
];

/// Golden Hour Light tier (48 validated `settings.ini` keys) tuned for maximum raw FPS
/// while keeping Xbox Series S retail shadow/GI/lighting floors to prevent sun-shadow flickering.
pub const GH_LIGHT: &[(&str, &str)] = &[
    // Lighting / GI / RT (9)
    ("global_illumination_quality", "medium"),
    ("reflection_quality", "low"),
    ("mirror_quality", "low"),
    ("lighting_quality", "medium"),
    ("bvh_quality", "low"),
    ("rt_directional_shadows", "low"),
    ("rt_local_shadows", "low"),
    ("rt_lod_light_shadows", "off"),
    ("rt_dynamic_shadows", "on"),
    // Shadows (9)
    ("directional_shadow_quality", "medium"),
    ("local_shadow_quality", "low"),
    ("shadow_soft_shadows", "default"),
    ("directional_screen_space_shadow_quality", "0"),
    ("shadow_alpha_shadow_quality", "low"),
    ("shadow_alpha_tinted_shadows", "off"),
    ("shadow_grass_shadows", "low"),
    ("shadow_long_shadows", "off"),
    ("shadow_particle_shadows", "default"),
    // Volumetrics, Water, Particles & Shaders (14)
    ("volumetrics_quality", "low"),
    ("volumetrics_lighting_quality", "low"),
    ("volumetrics_raymarch_resolution_unclamped", "off"),
    ("water_quality", "low"),
    ("water_lighting_quality", "low"),
    ("water_simulation_quality", "low"),
    ("water_surface_wave_sim_quality", "low"),
    ("water_tessellation_quality", "low"),
    ("water_reflection_ssr", "off"),
    ("particle_quality", "low"),
    ("subsurface_scatter_quality", "low"),
    ("tessellation", "low"),
    ("pom_quality", "low"),
    ("decal_quality", "low"),
    // Busy / Streaming / Geometry / Hair / Fur (16)
    ("lod_scale", "0.5"),
    ("grass_lod", "0.25"),
    ("small_cull_threshold", "4"),
    ("max_tex_upgrades_per_frame", "5"),
    ("texture_streaming_quality", "low"),
    ("ped_max_texture_quality", "medium"),
    ("ped_prop_max_texture_quality", "medium"),
    ("vehicle_max_texture_quality", "medium"),
    ("vehicle_hd_count", "0"),
    ("weapon_max_texture_quality", "medium"),
    ("tree_quality", "low"),
    ("tree_tessellation_enabled", "off"),
    ("imposter_quality", "low"),
    ("vehicle_lod_bias", "0.5"),
    ("hair_simulation_quality", "low"),
    ("fur_display_quality", "low"),
];

/// Golden Hour High tier (48 validated `settings.ini` keys).
pub const GH_HIGH: &[(&str, &str)] = &[
    // Lighting / GI / RT (9)
    ("global_illumination_quality", "high"),
    ("reflection_quality", "high"),
    ("mirror_quality", "high"),
    ("lighting_quality", "high"),
    ("bvh_quality", "high"),
    ("rt_directional_shadows", "high"),
    ("rt_local_shadows", "medium"),
    ("rt_lod_light_shadows", "on"),
    ("rt_dynamic_shadows", "on"),
    // Shadows (9)
    ("directional_shadow_quality", "high"),
    ("local_shadow_quality", "high"),
    ("shadow_soft_shadows", "high"),
    ("directional_screen_space_shadow_quality", "2"),
    ("shadow_alpha_shadow_quality", "high"),
    ("shadow_alpha_tinted_shadows", "on"),
    ("shadow_grass_shadows", "high"),
    ("shadow_long_shadows", "on"),
    ("shadow_particle_shadows", "on"),
    // Volumetrics, Water, Particles & Shaders (14)
    ("volumetrics_quality", "high"),
    ("volumetrics_lighting_quality", "high"),
    ("volumetrics_raymarch_resolution_unclamped", "on"),
    ("water_quality", "high"),
    ("water_lighting_quality", "high"),
    ("water_simulation_quality", "high"),
    ("water_surface_wave_sim_quality", "high"),
    ("water_tessellation_quality", "high"),
    ("water_reflection_ssr", "on"),
    ("particle_quality", "high"),
    ("subsurface_scatter_quality", "high"),
    ("tessellation", "high"),
    ("pom_quality", "high"),
    ("decal_quality", "high"),
    // Busy / Streaming / Geometry / Hair / Fur (16)
    ("lod_scale", "1"),
    ("grass_lod", "1"),
    ("small_cull_threshold", "0.5"),
    ("max_tex_upgrades_per_frame", "20"),
    ("texture_streaming_quality", "high"),
    ("ped_max_texture_quality", "high"),
    ("ped_prop_max_texture_quality", "high"),
    ("vehicle_max_texture_quality", "high"),
    ("vehicle_hd_count", "3"),
    ("weapon_max_texture_quality", "high"),
    ("tree_quality", "high"),
    ("tree_tessellation_enabled", "on"),
    ("imposter_quality", "high"),
    ("vehicle_lod_bias", "0"),
    ("hair_simulation_quality", "high"),
    ("fur_display_quality", "high"),
];

/// Golden Hour Max tier (48 validated `settings.ini` keys).
pub const GH_MAX: &[(&str, &str)] = &[
    // Lighting / GI / RT (9)
    ("global_illumination_quality", "ultra"),
    ("reflection_quality", "ultra"),
    ("mirror_quality", "ultra"),
    ("lighting_quality", "ultra"),
    ("bvh_quality", "ultra"),
    ("rt_directional_shadows", "ultra"),
    ("rt_local_shadows", "high"),
    ("rt_lod_light_shadows", "on"),
    ("rt_dynamic_shadows", "on"),
    // Shadows (9)
    ("directional_shadow_quality", "ultra"),
    ("local_shadow_quality", "ultra"),
    ("shadow_soft_shadows", "ultra"),
    ("directional_screen_space_shadow_quality", "3"),
    ("shadow_alpha_shadow_quality", "ultra"),
    ("shadow_alpha_tinted_shadows", "on"),
    ("shadow_grass_shadows", "ultra"),
    ("shadow_long_shadows", "on"),
    ("shadow_particle_shadows", "on"),
    // Volumetrics, Water, Particles & Shaders (14)
    ("volumetrics_quality", "ultra"),
    ("volumetrics_lighting_quality", "ultra"),
    ("volumetrics_raymarch_resolution_unclamped", "on"),
    ("water_quality", "ultra"),
    ("water_lighting_quality", "ultra"),
    ("water_simulation_quality", "ultra"),
    ("water_surface_wave_sim_quality", "ultra"),
    ("water_tessellation_quality", "ultra"),
    ("water_reflection_ssr", "on"),
    ("particle_quality", "ultra"),
    ("subsurface_scatter_quality", "ultra"),
    ("tessellation", "ultra"),
    ("pom_quality", "ultra"),
    ("decal_quality", "ultra"),
    // Busy / Streaming / Geometry / Hair / Fur (16)
    ("lod_scale", "1.5"),
    ("grass_lod", "1.5"),
    ("small_cull_threshold", "0"),
    ("max_tex_upgrades_per_frame", "40"),
    ("texture_streaming_quality", "ultra"),
    ("ped_max_texture_quality", "ultra"),
    ("ped_prop_max_texture_quality", "ultra"),
    ("vehicle_max_texture_quality", "ultra"),
    ("vehicle_hd_count", "6"),
    ("weapon_max_texture_quality", "ultra"),
    ("tree_quality", "ultra"),
    ("tree_tessellation_enabled", "on"),
    ("imposter_quality", "ultra"),
    ("vehicle_lod_bias", "-0.5"),
    ("hair_simulation_quality", "ultra"),
    ("fur_display_quality", "ultra"),
];

fn atomic_write_file(path: &Path, content: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Failed creating {}: {e}", parent.display()))?;
    }
    let tmp = path.with_extension("m0tmp");
    std::fs::write(&tmp, content.as_bytes())
        .map_err(|e| format!("Failed writing temp file {}: {e}", tmp.display()))?;
    if std::fs::rename(&tmp, path).is_err() {
        std::fs::copy(&tmp, path)
            .map_err(|e| format!("Failed replacing {}: {e}", path.display()))?;
        let _ = std::fs::remove_file(&tmp);
    }
    Ok(())
}

/// Larp v1.4-rc.1+ renamed `[untested]` keys mapped cleanly to avoid dead duplicates in `[picture]`.
const LARP_V14_KEY_ALIASES: &[(&str, &str)] = &[
    ("lod_scale", "object_detail_distance"),
    ("max_tex_upgrades_per_frame", "texture_upgrades_a_frame"),
    ("ped_max_texture_quality", "people_texture_limit"),
    ("ped_prop_max_texture_quality", "people_props_texture_limit"),
    ("vehicle_max_texture_quality", "vehicle_texture_limit"),
    ("weapon_max_texture_quality", "weapon_texture_limit"),
];

/// Core keys always safe to upsert across Larp / VODKA / Bogdy `settings.ini`.
const CORE_UNIVERSAL_KEYS: &[&str] = &[
    "upscaler",
    "upscaler_mode",
    "frame_generation",
    "frame_generator",
    "reflex",
    "vrs_enabled",
    "texture_detail",
    "global_illumination_quality",
    "reflection_quality",
    "bvh_quality",
];

fn resolve_gh_settings_ini_path(rt: RuntimeTarget, port_dir: &Path) -> PathBuf {
    match rt {
        RuntimeTarget::Vodka => {
            let local_direct = port_dir.join("7952987A").join("settings.ini");
            if local_direct.is_file() {
                return local_direct;
            }
            let local_data = port_dir.join("data").join("7952987A").join("settings.ini");
            if local_data.is_file() {
                return local_data;
            }
            ops::resolve_vodka_data_dir(port_dir)
                .join("7952987A")
                .join("settings.ini")
        }
        RuntimeTarget::Bogdy => {
            let local_data = port_dir.join("data").join("7952987A").join("settings.ini");
            if local_data.is_file() {
                return local_data;
            }
            ops::resolve_bogdy_data_dir()
                .join("7952987A")
                .join("settings.ini")
        }
        _ => {
            let larp_path = port_dir.join("data").join("7952987A").join("settings.ini");
            if larp_path.is_file() {
                return larp_path;
            }
            let flat_path = port_dir.join("7952987A").join("settings.ini");
            if flat_path.is_file() {
                return flat_path;
            }
            larp_path
        }
    }
}

fn gh_preset_undo_path(port_dir: &Path) -> PathBuf {
    port_dir.join("M0ModMenu").join("m0_preset_undo.ini")
}

/// Parses `; Values: ...` comment annotations from `settings.ini` or `bin\settings-template.ini`.
/// Cuts cleanly at `". "` (sentence boundary) or trailing `"."` BEFORE splitting on `,` so decimal
/// tokens like `0.25, 0.5, 0.75` stay intact while trailing prose (`Takes effect at once...`) is stripped.
fn parse_template_allowed_values(template_text: &str) -> HashMap<String, Vec<String>> {
    let mut map: HashMap<String, Vec<String>> = HashMap::new();
    let mut pending: Option<Vec<String>> = None;

    for raw in template_text.lines() {
        let t = raw.trim();
        if t.is_empty() {
            continue;
        }
        if t.starts_with('[') && t.ends_with(']') {
            pending = None;
            continue;
        }
        if t.starts_with(';') || t.starts_with('#') {
            let body = t.trim_start_matches([';', '#', ' ', '\t']);
            let lower = body.to_ascii_lowercase();
            if let Some(pos) = lower.find("values:") {
                let mut list_str = body[pos + "values:".len()..].trim();
                // Cut trailing prose starting after `". "` (preserving decimals like `0.75`).
                if let Some(dot_sp) = list_str.find(". ") {
                    list_str = &list_str[..dot_sp];
                }
                if let Some(dot_tab) = list_str.find(".\t") {
                    list_str = &list_str[..dot_tab];
                }
                list_str = list_str.trim().trim_end_matches('.');
                let sep = if list_str.contains(',') { ',' } else { '|' };
                let vals: Vec<String> = list_str
                    .split(sep)
                    .map(|tok| {
                        let cleaned = tok.split_once('(').map(|(l, _)| l).unwrap_or(tok);
                        cleaned.trim().trim_end_matches('.').to_owned()
                    })
                    .filter(|s| !s.is_empty())
                    .collect();
                if !vals.is_empty() {
                    pending = Some(vals);
                }
            }
            continue;
        }
        if let Some((k, _)) = t.split_once('=') {
            let key = k.trim().to_ascii_lowercase();
            if !key.is_empty()
                && let Some(vals) = pending.take()
            {
                map.insert(key, vals);
            }
        }
    }
    map
}

fn collect_ini_keys(text: &str) -> HashSet<String> {
    let mut keys = HashSet::new();
    for raw in text.lines() {
        let t = raw.trim();
        if t.is_empty() || t.starts_with(';') || t.starts_with('#') || t.starts_with('[') {
            continue;
        }
        if let Some((k, _)) = t.split_once('=') {
            let kl = k.trim().to_ascii_lowercase();
            if !kl.is_empty() {
                keys.insert(kl);
            }
        }
    }
    keys
}

fn resolve_target_key<'a>(
    canonical: &'a str,
    existing_keys: &HashSet<String>,
    template_keys: &HashSet<String>,
) -> &'a str {
    if existing_keys.contains(canonical) {
        return canonical;
    }
    for &(legacy, v14) in LARP_V14_KEY_ALIASES {
        if canonical == legacy && (existing_keys.contains(v14) || template_keys.contains(v14)) {
            return v14;
        }
        if canonical == v14 && (existing_keys.contains(legacy) || template_keys.contains(legacy)) {
            return legacy;
        }
    }
    canonical
}

fn validate_against_template(
    key: &str,
    desired: &str,
    allowed_map: &HashMap<String, Vec<String>>,
    is_golden_hour: bool,
) -> String {
    let kl = key.to_ascii_lowercase();
    let Some(allowed) = allowed_map.get(&kl) else {
        // Without explicit `; Values:` comments (e.g. flat VODKA or Bogdy), only Golden Hour
        // accepts `upscaler = dlss-rr`; all other ports use `dlss` + separate `ray_reconstruction`.
        if kl == "upscaler" && desired.eq_ignore_ascii_case("dlss-rr") && !is_golden_hour {
            return "dlss".to_owned();
        }
        return desired.to_owned();
    };
    if allowed.iter().any(|a| a.eq_ignore_ascii_case(desired)) {
        return desired.to_owned();
    }
    if kl == "upscaler"
        && desired.eq_ignore_ascii_case("dlss-rr")
        && allowed.iter().any(|a| a.eq_ignore_ascii_case("dlss"))
    {
        return "dlss".to_owned();
    }
    if kl == "upscaler_mode" {
        if desired.eq_ignore_ascii_case("ultra quality")
            && allowed.iter().any(|a| a.eq_ignore_ascii_case("quality"))
        {
            return "quality".to_owned();
        }
        if desired.eq_ignore_ascii_case("ultra performance")
            && allowed.iter().any(|a| a.eq_ignore_ascii_case("performance"))
        {
            return "performance".to_owned();
        }
    }
    if desired.eq_ignore_ascii_case("off")
        && allowed.iter().any(|a| a.eq_ignore_ascii_case("low"))
    {
        return "low".to_owned();
    }
    // Snap numeric values (e.g. `4` against `default, 1, 2, 5, 10, 20, 40`) to nearest allowed number.
    if let Ok(want_f) = desired.parse::<f64>() {
        let mut best: Option<(f64, &str)> = None;
        for a in allowed {
            if let Ok(af) = a.parse::<f64>() {
                let d = (af - want_f).abs();
                if best.is_none_or(|(bd, _)| d < bd) {
                    best = Some((d, a.as_str()));
                }
            }
        }
        if let Some((_, snapped)) = best {
            return snapped.to_owned();
        }
    }
    "default".to_owned()
}

fn read_ini_key_value(lines: &[String], key: &str) -> Option<String> {
    for raw in lines {
        let t = raw.trim();
        if t.is_empty() || t.starts_with(';') || t.starts_with('#') || t.starts_with('[') {
            continue;
        }
        if let Some((k, v)) = t.split_once('=')
            && k.trim().eq_ignore_ascii_case(key)
        {
            let clean = v
                .split_once(';')
                .map(|(left, _)| left)
                .unwrap_or(v)
                .trim();
            return Some(clean.to_owned());
        }
    }
    None
}

/// Updates `key = val` in place if present anywhere in `lines`; otherwise appends directly when
/// `flat_ini` is true (flat VODKA `settings.ini` with no section headers) or inserts cleanly under
/// `[picture]` (creating `[picture]` if missing).
fn upsert_settings_key(lines: &mut Vec<String>, key: &str, val: &str, flat_ini: bool) {
    for line in lines.iter_mut() {
        let t = line.trim();
        if t.is_empty() || t.starts_with(';') || t.starts_with('#') || t.starts_with('[') {
            continue;
        }
        if let Some((k, _)) = t.split_once('=')
            && k.trim().eq_ignore_ascii_case(key)
        {
            *line = format!("{key} = {val}");
            return;
        }
    }

    if flat_ini {
        lines.push(format!("{key} = {val}"));
        return;
    }

    // Insert at the end of existing `[picture]` section, or append a new `[picture]` section.
    let mut pic_start: Option<usize> = None;
    let mut pic_end: usize = lines.len();
    for (i, line) in lines.iter().enumerate() {
        let t = line.trim();
        if t.starts_with('[') && t.ends_with(']') {
            if pic_start.is_some() {
                pic_end = i;
                break;
            }
            if t.eq_ignore_ascii_case("[picture]") {
                pic_start = Some(i);
            }
        }
    }

    if let Some(start) = pic_start {
        let mut insert_at = pic_end;
        while insert_at > start + 1 && lines[insert_at - 1].trim().is_empty() {
            insert_at -= 1;
        }
        lines.insert(insert_at, format!("{key} = {val}"));
    } else {
        if lines.last().is_some_and(|l| !l.trim().is_empty()) {
            lines.push(String::new());
        }
        lines.push("[picture]".into());
        lines.push(format!("{key} = {val}"));
    }
}

fn parse_undo_file(path: &Path) -> (Vec<(String, String)>, HashMap<String, String>) {
    let mut before_list: Vec<(String, String)> = Vec::new();
    let mut wrote_map: HashMap<String, String> = HashMap::new();
    let Ok(text) = std::fs::read_to_string(path) else {
        return (before_list, wrote_map);
    };
    let mut section = "";
    for raw in text.lines() {
        let t = raw.trim();
        if t.is_empty() || t.starts_with(';') || t.starts_with('#') {
            continue;
        }
        if t.starts_with('[') && t.ends_with(']') {
            if t.eq_ignore_ascii_case("[before]") {
                section = "before";
            } else if t.eq_ignore_ascii_case("[wrote]") {
                section = "wrote";
            } else {
                section = "";
            }
            continue;
        }
        if let Some((k, v)) = t.split_once('=') {
            let key = k.trim().to_ascii_lowercase();
            let val = v.trim().to_owned();
            if key.is_empty() {
                continue;
            }
            if section == "before" {
                before_list.push((key, val));
            } else if section == "wrote" {
                wrote_map.insert(key, val);
            }
        }
    }
    (before_list, wrote_map)
}

/// Applies a template-safe preset to the active port's real `settings.ini` (`Larp`, `Vodka`, or
/// `Bogdy`), resolving Larp v1.4-rc.1 renamed keys in-place, validating against `; Values:` comments
/// from both `settings.ini` itself and `bin\settings-template.ini`, and recording a non-destructive
/// Undo manifest in `<port_dir>\M0ModMenu\m0_preset_undo.ini` without touching `options.ini`.
pub fn apply_gh_settings_preset(
    rt: RuntimeTarget,
    port_dir: &Path,
    preset: Top5Preset,
    hw: &HardwareProfile,
) -> Result<String, String> {
    let advice = golden_hour_preset_advice(hw);
    let tier = match preset {
        Top5Preset::MaxFps => GhPresetTier::Light,
        Top5Preset::Performance => GhPresetTier::Balanced,
        // Keep Balanced strictly above Performance even on entry-level GPUs whose advisor tier is Light.
        Top5Preset::Balanced => {
            if advice.tier == GhPresetTier::Light {
                GhPresetTier::Balanced
            } else {
                advice.tier
            }
        }
        Top5Preset::TopNotchVisuals => GhPresetTier::Max,
        Top5Preset::Custom => {
            return Ok("Custom preset keeps your current settings.ini unchanged.".into());
        }
    };

    let settings_path = resolve_gh_settings_ini_path(rt, port_dir);
    let template_path = port_dir.join("bin").join("settings-template.ini");
    let is_gh = is_golden_hour_dir(port_dir);

    let template_text = if template_path.is_file() {
        std::fs::read_to_string(&template_path).ok()
    } else {
        None
    };

    let initial_text = if settings_path.is_file() {
        std::fs::read_to_string(&settings_path)
            .map_err(|e| format!("Failed reading {}: {e}", settings_path.display()))?
    } else if let Some(ref tpl) = template_text {
        tpl.clone()
    } else {
        return Err(format!(
            "Neither {} nor bin\\settings-template.ini found.",
            settings_path.display()
        ));
    };

    // Parse `; Values:` from BOTH `bin\settings-template.ini` AND `settings.ini` itself so ports
    // without a separate template (like Larp v1.4-rc.1) still enforce exact allowed values!
    let mut allowed_map = template_text
        .as_deref()
        .map(parse_template_allowed_values)
        .unwrap_or_default();
    for (k, v) in parse_template_allowed_values(&initial_text) {
        allowed_map.insert(k, v);
    }

    let existing_keys = collect_ini_keys(&initial_text);
    let template_keys = template_text
        .as_deref()
        .map(collect_ini_keys)
        .unwrap_or_default();
    let has_any_section = initial_text.lines().any(|l| {
        let t = l.trim();
        t.starts_with('[') && t.ends_with(']')
    });
    let flat_ini = !has_any_section && rt == RuntimeTarget::Vodka;
    let is_4k = (hw.display_w as u64) * (hw.display_h as u64) >= 7_000_000;

    let mut lines: Vec<String> = initial_text.lines().map(str::to_owned).collect();

    // Build desired key/value plan (resolving Larp v1.4 renamed keys in-place without dead duplicates).
    let mut planned: Vec<(&'static str, String)> = Vec::with_capacity(GH_LIGHT.len() + 14);
    let base_table: &[(&str, &str)] = match tier {
        GhPresetTier::Light => GH_LIGHT,
        GhPresetTier::Balanced => GH_LIGHT,
        GhPresetTier::High => GH_HIGH,
        GhPresetTier::Max => GH_MAX,
    };

    for &(k, v) in base_table {
        let target_key = resolve_target_key(k, &existing_keys, &template_keys);
        let is_known = existing_keys.is_empty()
            || existing_keys.contains(target_key)
            || template_keys.contains(target_key)
            || CORE_UNIVERSAL_KEYS.contains(&target_key);
        if !is_known {
            continue;
        }

        let mut desired = if preset == Top5Preset::Performance {
            match k {
                "rt_directional_shadows" | "rt_local_shadows" => "low".to_owned(),
                "rt_lod_light_shadows" | "tree_tessellation_enabled" => "off".to_owned(),
                "rt_dynamic_shadows" => "on".to_owned(),
                "directional_screen_space_shadow_quality" => "0".to_owned(),
                _ if GH_BUSY.contains(&k) => "default".to_owned(),
                _ => match v {
                    "low" => "medium".to_owned(),
                    "off" => "off".to_owned(),
                    "1" => "2".to_owned(),
                    other => other.to_owned(),
                },
            }
        } else if tier == GhPresetTier::Balanced {
            "default".to_owned()
        } else {
            v.to_owned()
        };

        if tier == GhPresetTier::Max && k == "global_illumination_quality" {
            desired = if hw.vram_mb >= 14_500 {
                "ultra".to_owned()
            } else {
                "high".to_owned()
            };
        }

        // Only hold heavy `GH_BUSY` keys at `"default"` on High/Max — NEVER raise Light/MaxFps!
        if advice.limit_busy_rows && tier > GhPresetTier::Balanced && GH_BUSY.contains(&k) {
            desired = "default".to_owned();
        }
        // Tequila v1.0.1-rc2 `Ememas07#73`: AMD RX 7000/9000 hold `rt_local_shadows = low` to avoid DEVICE_HUNG.
        if hw.needs_amd_rt_local_shadows_low() && k == "rt_local_shadows" {
            desired = "low".to_owned();
        }

        let validated = validate_against_template(target_key, &desired, &allowed_map, is_gh);
        planned.push((target_key, validated));
    }

    // Extra raw-FPS / visual-fidelity levers (`vrs_enabled`, `texture_detail`, Bogdy `picture_mode`,
    // and VODKA-native `ray_reconstruction`, `draw_scale`, `crowd_density`, `traffic_density`).
    // Keep `vrs_enabled = off` even on Max FPS: coarse 2x2 shading destabilizes shadow edges & reflections.
    let (vrs_val, tex_detail_val) = match preset {
        Top5Preset::MaxFps => ("off", "1 level down"),
        Top5Preset::TopNotchVisuals => ("off", "full"),
        _ => ("default", "full"),
    };
    for (k, v) in [("vrs_enabled", vrs_val), ("texture_detail", tex_detail_val)] {
        let validated = validate_against_template(k, v, &allowed_map, is_gh);
        planned.push((k, validated));
    }

    if existing_keys.contains("picture_mode") || rt == RuntimeTarget::Bogdy {
        let pm = if preset == Top5Preset::MaxFps {
            "series-s"
        } else {
            "series-x"
        };
        let validated = validate_against_template("picture_mode", pm, &allowed_map, is_gh);
        planned.push(("picture_mode", validated));
    }

    // VIctory Bogdy v3.1.1 `ray_tracing` accepts ONLY `default, off, lite, full` (NEVER `on`!).
    if rt == RuntimeTarget::Bogdy && existing_keys.contains("ray_tracing") {
        let rt_val = match preset {
            Top5Preset::MaxFps => "lite",
            Top5Preset::TopNotchVisuals => "full",
            _ => "default",
        };
        let validated = validate_against_template("ray_tracing", rt_val, &allowed_map, is_gh);
        planned.push(("ray_tracing", validated));
    }

    let bogdy_amd_only = rt == RuntimeTarget::Bogdy && detect_bogdy_engine_info(port_dir).1;
    if rt == RuntimeTarget::Vodka || existing_keys.contains("ray_reconstruction") {
        let rr_val = if bogdy_amd_only || !hw.is_nvidia {
            "off"
        } else {
            match preset {
                Top5Preset::MaxFps | Top5Preset::Performance => "off",
                Top5Preset::TopNotchVisuals => "on",
                _ => {
                    if advice.upscaler == "dlss-rr" {
                        "on"
                    } else {
                        "off"
                    }
                }
            }
        };
        let validated = validate_against_template("ray_reconstruction", rr_val, &allowed_map, is_gh);
        planned.push(("ray_reconstruction", validated));
    }

    if existing_keys.contains("full_reflections") {
        let fr_val = match preset {
            Top5Preset::TopNotchVisuals => "on",
            Top5Preset::MaxFps => "off",
            _ => "default",
        };
        let validated = validate_against_template("full_reflections", fr_val, &allowed_map, is_gh);
        planned.push(("full_reflections", validated));
    }
    if existing_keys.contains("beer_rr") {
        let beer_val = if preset == Top5Preset::TopNotchVisuals
            && hw.is_nvidia
            && !hw.is_under_12gb_vram()
            && !bogdy_amd_only
        {
            "on"
        } else if preset == Top5Preset::MaxFps || preset == Top5Preset::Performance {
            "off"
        } else {
            "default"
        };
        let validated = validate_against_template("beer_rr", beer_val, &allowed_map, is_gh);
        planned.push(("beer_rr", validated));
    }

    if rt == RuntimeTarget::Vodka || existing_keys.contains("draw_scale") {
        let (draw_s, crowd_s, traffic_s) = match preset {
            Top5Preset::MaxFps => (
                m0_mod_menu::injector::vodka_draw_scale_ini_val(75),
                "75%",
                "75%",
            ),
            Top5Preset::Performance => (
                m0_mod_menu::injector::vodka_draw_scale_ini_val(85),
                if advice.limit_busy_rows { "75%" } else { "default" },
                if advice.limit_busy_rows { "75%" } else { "default" },
            ),
            Top5Preset::Balanced => (
                "default",
                if advice.limit_busy_rows { "75%" } else { "default" },
                if advice.limit_busy_rows { "75%" } else { "default" },
            ),
            _ => ("default", "default", "default"),
        };
        for (k, v) in [
            ("draw_scale", draw_s),
            ("crowd_density", crowd_s),
            ("traffic_density", traffic_s),
        ] {
            let validated = validate_against_template(k, v, &allowed_map, is_gh);
            planned.push((k, validated));
        }
    }

    // Hardware-fitted upscaler / frame generation / Reflex keys (`GH_FITTED`) tailored to `preset` + `tier`.
    let (mut up, mut up_mode, mut fg) = golden_hour_fit_for_tier(tier, hw);
    if preset == Top5Preset::MaxFps {
        // Max FPS: disable RR in upscaler (`dlss`, never `dlss-rr`), drop render scale to performance
        // (50% or 33% at 4K) for genuine raw GPU FPS gains!
        if up == "dlss-rr" {
            up = "dlss";
        }
        up_mode = if is_4k {
            "ultra performance"
        } else {
            "performance"
        };
        let gpu_l = hw.gpu_name.to_ascii_lowercase();
        let supports_2x_fg = hw.supports_dlss_fg()
            || hw.is_amd
            || gpu_l.contains("rtx 40")
            || gpu_l.contains("rtx 50");
        let is_rtx50 = hw.supports_dlss_mfg() || gpu_l.contains("rtx 50");
        if is_rtx50 && hw.display_hz >= 144 && hw.vram_mb >= 10_000 {
            fg = "3x";
        } else if supports_2x_fg && hw.vram_mb >= 10_000 && !hw.is_low_refresh_panel() {
            fg = "2x";
        } else {
            fg = "off";
        }
    } else if preset == Top5Preset::Performance {
        if up == "dlss-rr" {
            up = "dlss";
        }
        up_mode = match up_mode {
            "ultra quality" => "quality",
            "quality" => "balanced",
            other => other,
        };
        if hw.is_low_refresh_panel() {
            fg = "off";
        }
    } else if hw.is_low_refresh_panel() {
        fg = "off";
    }

    let fitted_upscaler = if bogdy_amd_only && (up == "dlss" || up == "dlss-rr") {
        "fsr"
    } else {
        up
    };
    let fitted_fg_gen = if bogdy_amd_only || !hw.is_nvidia {
        "fsr"
    } else {
        "dlss"
    };
    let fitted_pairs: [(&'static str, &str); 5] = [
        ("upscaler", fitted_upscaler),
        ("upscaler_mode", up_mode),
        ("frame_generation", fg),
        ("frame_generator", fitted_fg_gen),
        ("reflex", if hw.is_nvidia && !bogdy_amd_only { "boost" } else { "default" }),
    ];
    for (k, v) in fitted_pairs {
        let validated = validate_against_template(k, v, &allowed_map, is_gh);
        planned.push((k, validated));
    }

    // Load prior undo state so consecutive preset switches preserve the true original `before` value.
    let undo_path = gh_preset_undo_path(port_dir);
    let (prev_before_list, prev_wrote_map) = parse_undo_file(&undo_path);
    let prev_before_map: HashMap<String, String> = prev_before_list.into_iter().collect();

    let mut new_before: Vec<(String, String)> = Vec::with_capacity(planned.len());
    let mut new_wrote: Vec<(String, String)> = Vec::with_capacity(planned.len());

    for (k, new_val) in &planned {
        let kl = k.to_ascii_lowercase();
        let cur_val = read_ini_key_value(&lines, k).unwrap_or_else(|| "default".to_owned());
        let before_val = if let (Some(pw), Some(pb)) = (prev_wrote_map.get(&kl), prev_before_map.get(&kl))
            && pw.eq_ignore_ascii_case(&cur_val)
        {
            pb.clone()
        } else {
            cur_val
        };
        new_before.push((kl.clone(), before_val));
        new_wrote.push((kl, new_val.clone()));
        upsert_settings_key(&mut lines, k, new_val, flat_ini);
    }

    let mut out_settings = lines.join("\n");
    out_settings.push('\n');
    atomic_write_file(&settings_path, &out_settings)?;

    let mut undo_buf = String::from("; M0 Universal Launcher — Non-destructive preset Undo manifest\n[before]\n");
    for (k, v) in &new_before {
        undo_buf.push_str(&format!("{k} = {v}\n"));
    }
    undo_buf.push_str("\n[wrote]\n");
    for (k, v) in &new_wrote {
        undo_buf.push_str(&format!("{k} = {v}\n"));
    }
    atomic_write_file(&undo_path, &undo_buf)?;

    Ok(format!(
        "Applied {} ({} tier, {} keys{}) -> {}",
        preset.name(),
        tier.name(),
        planned.len(),
        if advice.limit_busy_rows && tier > GhPresetTier::Balanced {
            ", BUSY guard ON"
        } else {
            ""
        },
        settings_path.display()
    ))
}

/// Returns `true` when `<port_dir>\M0ModMenu\m0_preset_undo.ini` exists and can restore a preset.
pub fn can_undo_gh_preset(_rt: RuntimeTarget, port_dir: &Path) -> bool {
    gh_preset_undo_path(port_dir).is_file()
}

/// Restores every key in `[before]` ONLY if the current `settings.ini` value still equals `[wrote]`
/// (preserving manual F10 edits!), then removes `m0_preset_undo.ini`.
pub fn undo_gh_settings_preset(rt: RuntimeTarget, port_dir: &Path) -> Result<String, String> {
    let undo_path = gh_preset_undo_path(port_dir);
    if !undo_path.is_file() {
        return Err("No preset undo snapshot available for this port.".into());
    }
    let settings_path = resolve_gh_settings_ini_path(rt, port_dir);
    if !settings_path.is_file() {
        let _ = std::fs::remove_file(&undo_path);
        return Err(format!("{} not found to restore.", settings_path.display()));
    }

    let (before_entries, wrote_map) = parse_undo_file(&undo_path);
    if before_entries.is_empty() {
        let _ = std::fs::remove_file(&undo_path);
        return Err("Preset undo manifest was empty.".into());
    }

    let text = std::fs::read_to_string(&settings_path)
        .map_err(|e| format!("Failed reading {}: {e}", settings_path.display()))?;
    let has_any_section = text.lines().any(|l| {
        let t = l.trim();
        t.starts_with('[') && t.ends_with(']')
    });
    let flat_ini = !has_any_section && rt == RuntimeTarget::Vodka;
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();

    let mut restored = 0usize;
    let mut preserved = 0usize;
    for (k, before_val) in &before_entries {
        let cur_val = read_ini_key_value(&lines, k).unwrap_or_else(|| "default".to_owned());
        if let Some(wrote_val) = wrote_map.get(k)
            && cur_val.eq_ignore_ascii_case(wrote_val)
        {
            upsert_settings_key(&mut lines, k, before_val, flat_ini);
            restored += 1;
        } else {
            preserved += 1;
        }
    }

    let mut out = lines.join("\n");
    out.push('\n');
    atomic_write_file(&settings_path, &out)?;
    let _ = std::fs::remove_file(&undo_path);

    Ok(format!(
        "Restored {restored} settings.ini key(s) ({preserved} manual F10 edit(s) preserved)."
    ))
}

/// Resets every M0-managed graphics key already present in `settings.ini` back to `"default"`
/// (or preserves any non-graphics keys untouched) when no `m0_preset_undo.ini` snapshot exists.
fn reset_settings_ini_graphics_keys_to_default(
    rt: RuntimeTarget,
    port_dir: &Path,
) -> Result<Option<String>, String> {
    let settings_path = resolve_gh_settings_ini_path(rt, port_dir);
    if !settings_path.is_file() {
        return Ok(None);
    }
    let text = std::fs::read_to_string(&settings_path)
        .map_err(|e| format!("Failed reading {}: {e}", settings_path.display()))?;
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();

    let mut managed: HashSet<&str> = HashSet::with_capacity(GH_LIGHT.len() + 24);
    for &(k, _) in GH_LIGHT {
        managed.insert(k);
    }
    for &(legacy, v14) in LARP_V14_KEY_ALIASES {
        managed.insert(legacy);
        managed.insert(v14);
    }
    for k in [
        "upscaler",
        "upscaler_mode",
        "upscaler_sharpening",
        "upscaler_sharpener",
        "frame_generation",
        "frame_generator",
        "reflex",
        "vrs_enabled",
        "texture_detail",
        "texture_level_bias",
        "manual_mip_bias",
        "anisotropy",
        "picture_mode",
        "ray_tracing",
        "ray_reconstruction",
        "beer_rr",
        "full_reflections",
        "neural_rendering",
        "draw_scale",
        "crowd_density",
        "traffic_density",
        "motion_blur",
        "motion_blur_limit",
        "motion_blur_scale",
        "depth_of_field",
        "vignette",
        "aim_vignette",
        "dark_edges",
        "heat_haze",
        "film_grain",
        "desired_fps",
    ] {
        managed.insert(k);
    }

    let mut reset_count = 0usize;
    for line in &mut lines {
        let t = line.trim();
        if t.is_empty() || t.starts_with(';') || t.starts_with('#') || t.starts_with('[') {
            continue;
        }
        let Some((k, v)) = t.split_once('=') else {
            continue;
        };
        let key_trim = k.trim();
        let key_low = key_trim.to_ascii_lowercase();
        let val_trim = v.split([';', '#']).next().unwrap_or("").trim();
        if managed.contains(key_low.as_str()) && !val_trim.eq_ignore_ascii_case("default") {
            *line = format!("{key_trim} = default");
            reset_count += 1;
        }
    }

    if reset_count > 0 {
        let mut out = lines.join("\n");
        out.push('\n');
        atomic_write_file(&settings_path, &out)?;
        Ok(Some(format!(
            "Reset {reset_count} M0-managed graphics key(s) to default -> {}",
            settings_path.display()
        )))
    } else {
        Ok(Some(format!(
            "Graphics keys already at default in {}",
            settings_path.display()
        )))
    }
}

/// True 1-click **Reset to Default (0 M0 Graphics Intervention)**:
/// - Switches `cfg` to `SmartPreset::StockClean` (`inject_enabled = false`, zero DLSS/FSR/FG/RT/HDR/post-processing overrides)
///   while preserving hotkeys, language, updates, and `[F4]` Trainer access (`mod_menu_only` kept as-is).
/// - Saves `M0Config.ini` for the active runtime (when `dir` is provided).
/// - Reverts port files cleanly without corrupting user saves, paths, or non-graphics settings:
///   - `Larp` / `VODKA` / `Bogdy`: restores `m0_preset_undo.ini` if present, otherwise resets M0-managed
///     graphics keys already present in `settings.ini` to `"default"`.
///   - `Larp`: resets `options.ini` back to stock defaults (strict `options.ps1`-safe).
///   - `Bogdy`: restores `scripts\ENV_AMD.ps1.orig.bak` if present (completely removes M0's env patch).
///   - `LMB`: strips M0 `[raw_block]` overrides & resets `lmb.toml` graphics knobs to neutral defaults
///     (preserving user paths & `[overrides]`).
/// - Leaves `OptiScaler.ini` and `launcher-config.json` untouched on reset.
pub fn reset_to_stock_zero_intervention(
    rt: RuntimeTarget,
    dir: Option<&Path>,
    cfg: &mut BoostConfig,
    hw: &HardwareProfile,
) -> Result<Vec<String>, String> {
    let keep_mod_menu_only = cfg.mod_menu_only;
    let keep_open_vk = cfg.open_vk;
    let keep_trainer_vk = cfg.trainer_vk;
    let keep_waypoint_vk = cfg.waypoint_vk;
    let keep_deliver_veh_vk = cfg.deliver_veh_vk;
    let keep_open_pad = cfg.open_pad;
    let keep_trainer_pad = cfg.trainer_pad;
    let keep_waypoint_pad = cfg.waypoint_pad;
    let keep_deliver_veh_pad = cfg.deliver_veh_pad;
    let keep_quick_hotkeys = cfg.quick_hotkeys;
    let keep_mouse_nav = cfg.mouse_nav;
    let keep_input_hooks = cfg.input_hooks;
    let keep_language = cfg.language;
    let keep_theme = cfg.theme;
    let keep_ui_scale = cfg.ui_scale;
    let keep_auto_check = cfg.auto_check_updates;
    let keep_auto_install = cfg.auto_install_updates;
    let keep_ds_triggers = cfg.ds_triggers;
    let keep_prompts_mode = cfg.prompts_mode;

    cfg.apply_preset(SmartPreset::StockClean, hw);
    cfg.mod_menu_only = keep_mod_menu_only;
    cfg.open_vk = keep_open_vk;
    cfg.trainer_vk = keep_trainer_vk;
    cfg.waypoint_vk = keep_waypoint_vk;
    cfg.deliver_veh_vk = keep_deliver_veh_vk;
    cfg.open_pad = keep_open_pad;
    cfg.trainer_pad = keep_trainer_pad;
    cfg.waypoint_pad = keep_waypoint_pad;
    cfg.deliver_veh_pad = keep_deliver_veh_pad;
    cfg.quick_hotkeys = keep_quick_hotkeys;
    cfg.mouse_nav = keep_mouse_nav;
    cfg.input_hooks = keep_input_hooks;
    cfg.language = keep_language;
    cfg.theme = keep_theme;
    cfg.ui_scale = keep_ui_scale;
    cfg.auto_check_updates = keep_auto_check;
    cfg.auto_install_updates = keep_auto_install;
    cfg.ds_triggers = keep_ds_triggers;
    cfg.prompts_mode = keep_prompts_mode;
    cfg.sanitize_guardrails();

    let mut log = vec![
        "Switched M0 profile to Stock Clean (0 M0 Gfx Intervention — F4 Trainer & Insert Menu stay active)."
            .to_owned(),
    ];

    let Some(raw_dir) = dir else {
        return Ok(log);
    };

    if rt == RuntimeTarget::TrainerOnly {
        save_universal_config(rt, Some(raw_dir), cfg)?;
        log.push("Saved Stock Clean config for Trainer-Only mode.".into());
        return Ok(log);
    }

    let port_dir = match rt {
        RuntimeTarget::Larp => ops::normalize_larp_dir(raw_dir).unwrap_or_else(|| raw_dir.to_path_buf()),
        RuntimeTarget::Vodka => ops::normalize_vodka_dir(raw_dir).unwrap_or_else(|| raw_dir.to_path_buf()),
        RuntimeTarget::Tequila => ops::normalize_tequila_dir(raw_dir).unwrap_or_else(|| raw_dir.to_path_buf()),
        RuntimeTarget::Bogdy => ops::normalize_bogdy_dir(raw_dir).unwrap_or_else(|| raw_dir.to_path_buf()),
        RuntimeTarget::Suspect => ops::normalize_suspect_dir(raw_dir).unwrap_or_else(|| raw_dir.to_path_buf()),
        RuntimeTarget::Lmb => ops::normalize_lmb_dir(raw_dir).unwrap_or_else(|| raw_dir.to_path_buf()),
        RuntimeTarget::Cnf => ops::normalize_cnf_dir(raw_dir).unwrap_or_else(|| raw_dir.to_path_buf()),
        RuntimeTarget::Mandy => ops::normalize_mandy_dir(raw_dir).unwrap_or_else(|| raw_dir.to_path_buf()),
        RuntimeTarget::Leila => ops::normalize_leila_dir(raw_dir).unwrap_or_else(|| raw_dir.to_path_buf()),
        RuntimeTarget::TrainerOnly => raw_dir.to_path_buf(),
    };

    save_universal_config(rt, Some(&port_dir), cfg)?;
    log.push(format!(
        "Saved Stock Clean (inject_enabled=0) -> {}",
        port_dir.join("M0ModMenu").join("M0Config.ini").display()
    ));

    match rt {
        RuntimeTarget::Larp
        | RuntimeTarget::Vodka
        | RuntimeTarget::Tequila
        | RuntimeTarget::Bogdy
        | RuntimeTarget::Suspect
        | RuntimeTarget::Mandy => {
            if can_undo_gh_preset(rt, &port_dir) {
                match undo_gh_settings_preset(rt, &port_dir) {
                    Ok(msg) => log.push(format!("Preset Undo: {msg}")),
                    Err(e) => log.push(format!("Note: undo snapshot restore skipped ({e})")),
                }
            }
            if let Some(msg) = reset_settings_ini_graphics_keys_to_default(rt, &port_dir)? {
                log.push(msg);
            }
            if rt == RuntimeTarget::Larp {
                let opt_ini = port_dir.join("options.ini");
                if opt_ini.is_file() {
                    m0_mod_menu::injector::sync_options_ini_at(&opt_ini, cfg, hw)?;
                    log.push("Reset Larp\\options.ini back to stock defaults (options.ps1-safe).".into());
                }
            }
            if rt == RuntimeTarget::Bogdy {
                let env_ps1 = port_dir.join("scripts").join("ENV_AMD.ps1");
                let orig_bak = port_dir.join("scripts").join("ENV_AMD.ps1.orig.bak");
                if orig_bak.is_file() {
                    std::fs::copy(&orig_bak, &env_ps1)
                        .map_err(|e| format!("Failed restoring ENV_AMD.ps1 from backup: {e}"))?;
                    log.push("Restored Bogdy scripts\\ENV_AMD.ps1 from ENV_AMD.ps1.orig.bak (0 M0 env patches).".into());
                }
            }
        }
        RuntimeTarget::Leila => {
            log.push("Leila isolation preserved: zero LARP_* or options.ini changes made.".into());
        }
        RuntimeTarget::Cnf => {
            log.push("CNF v2 isolation preserved: zero LARP_*, options.ini, or Streamline DLL changes made.".into());
        }
        RuntimeTarget::Lmb => {
            let hk = ops::HotkeySettings {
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
            if port_dir.join("lmb.toml").is_file() {
                match ops::apply_preset_to_lmb(&port_dir, hw, hk, ops::PresetChoice::StockClean) {
                    Ok(mut l) => log.append(&mut l),
                    Err(e) => log.push(format!("Note: lmb.toml stock reset skipped ({e})")),
                }
            }
        }
        RuntimeTarget::TrainerOnly => {}
    }

    Ok(log)
}

/// Extracts a simple `"key": "value"` JSON string field without pulling in a JSON parser crate.
fn extract_json_str_field(json: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\"");
    let pos = json.find(&needle)?;
    let rest = &json[pos + needle.len()..];
    let colon = rest.find(':')?;
    let after_colon = rest[colon + 1..].trim_start();
    if !after_colon.starts_with('"') {
        return None;
    }
    let inner = &after_colon[1..];
    let end = inner.find('"')?;
    Some(inner[..end].to_owned())
}

fn parse_bogdy_major_version(ver: &str) -> Option<u32> {
    let trimmed = ver.trim().trim_start_matches(['v', 'V']);
    let major_str = trimmed.split('.').next()?;
    major_str.parse::<u32>().ok()
}

/// Detects the installed VIctory Bogdy engine version string (e.g. `"v3.1.1"`) and whether the
/// engine is AMD-only (`build-info.json` `profile == "amd"` or engine version `>= 3.0`).
/// Inspects `<bogdy_dir>\build-info.json`, `<bogdy_dir>` folder name, and `<bogdy_dir>\..\config.json` (`selected`).
pub fn detect_bogdy_engine_info(bogdy_dir: &Path) -> (String, bool) {
    // 1. Version from folder name (`v3.1.1`) or parent `config.json` `"selected": "v3.1.1"`
    let mut version = bogdy_dir
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|n| {
            let l = n.to_ascii_lowercase();
            l.starts_with('v') && l[1..].chars().next().is_some_and(|c| c.is_ascii_digit())
        })
        .map(str::to_owned);

    if version.is_none() {
        for cfg_cand in [
            bogdy_dir.join("config.json"),
            bogdy_dir.parent().map(|p| p.join("config.json")).unwrap_or_default(),
        ] {
            if cfg_cand.is_file()
                && let Ok(txt) = std::fs::read_to_string(&cfg_cand)
                && let Some(sel) = extract_json_str_field(&txt, "selected")
                && !sel.trim().is_empty()
            {
                version = Some(sel.trim().to_owned());
                break;
            }
        }
    }

    let version_str = version.unwrap_or_else(|| "v3.1.1".to_owned());
    let major_ge_3 = parse_bogdy_major_version(&version_str).is_some_and(|m| m >= 3);

    // 2. Check `build-info.json` for `"profile": "amd"`
    let mut profile_amd = false;
    let build_info = bogdy_dir.join("build-info.json");
    if build_info.is_file()
        && let Ok(txt) = std::fs::read_to_string(&build_info)
        && let Some(prof) = extract_json_str_field(&txt, "profile")
    {
        profile_amd = prof.eq_ignore_ascii_case("amd");
    }

    let amd_only = profile_amd || major_ge_3;
    (version_str, amd_only)
}

/// Returns `true` if `dir` is a Golden Hour distribution (`golden-hour.json` or `GoldenHour.exe`).
pub fn is_golden_hour_dir(dir: &Path) -> bool {
    dir.join("golden-hour.json").is_file() || dir.join("GoldenHour.exe").is_file()
}

fn resolve_gh_mods_ini_path(dir: &Path) -> PathBuf {
    let root = dir.join("mods.ini");
    if root.is_file() {
        return root;
    }
    let bin = dir.join("bin").join("mods.ini");
    if bin.is_file() {
        return bin;
    }
    let data = dir.join("data").join("mods.ini");
    if data.is_file() {
        return data;
    }
    root
}

/// Returns `true` if Golden Hour's `mods.ini` enables VISE 0.9.8 (`trainer.vise_menu = 1/on/true`).
pub fn is_gh_vise_trainer_enabled(dir: &Path) -> bool {
    let path = resolve_gh_mods_ini_path(dir);
    let Ok(text) = std::fs::read_to_string(&path) else {
        return false;
    };
    for raw in text.lines() {
        let t = raw.trim();
        if t.is_empty() || t.starts_with(';') || t.starts_with('#') || t.starts_with('[') {
            continue;
        }
        if let Some((k, v)) = t.split_once('=')
            && k.trim().eq_ignore_ascii_case("trainer.vise_menu")
        {
            let clean = v
                .split_once(';')
                .map(|(l, _)| l)
                .unwrap_or(v)
                .trim()
                .to_ascii_lowercase();
            return matches!(clean.as_str(), "1" | "on" | "true" | "yes");
        }
    }
    false
}

/// Upserts `trainer.vise_menu = 1` or `0` cleanly in Golden Hour's `mods.ini`.
pub fn set_gh_vise_trainer_enabled(dir: &Path, enabled: bool) -> Result<String, String> {
    let path = resolve_gh_mods_ini_path(dir);
    let val = if enabled { "1" } else { "0" };
    let mut lines: Vec<String> = if path.is_file() {
        std::fs::read_to_string(&path)
            .map_err(|e| format!("Failed reading {}: {e}", path.display()))?
            .lines()
            .map(str::to_owned)
            .collect()
    } else {
        Vec::new()
    };

    let mut replaced = false;
    for line in lines.iter_mut() {
        let t = line.trim();
        if t.is_empty() || t.starts_with(';') || t.starts_with('#') || t.starts_with('[') {
            continue;
        }
        if let Some((k, _)) = t.split_once('=')
            && k.trim().eq_ignore_ascii_case("trainer.vise_menu")
        {
            *line = format!("trainer.vise_menu = {val}");
            replaced = true;
            break;
        }
    }
    if !replaced {
        lines.push(format!("trainer.vise_menu = {val}"));
    }

    let mut out = lines.join("\n");
    out.push('\n');
    atomic_write_file(&path, &out)?;

    if enabled {
        Ok(format!(
            "Enabled VISE 0.9.8 trainer (trainer.vise_menu = 1) in {}",
            path.display()
        ))
    } else {
        Ok(format!(
            "Disabled VISE 0.9.8 trainer (trainer.vise_menu = 0) in {} — M0 F4/Insert safe!",
            path.display()
        ))
    }
}

// ============================================================================
// PER-PORT UPSTREAM AUTO-UPDATER (GitHub + Forgejo/Codefloe, WinHTTP HTTPS)
// ============================================================================

/// Upstream API flavor used for a port's public release feed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RepoHostKind {
    GitHub,
    Forgejo,
    None,
}

/// Official upstream repository metadata for a supported GTA VI PC port.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PortUpstreamRepo {
    pub target: RuntimeTarget,
    pub display_repo: &'static str,
    pub host_kind: RepoHostKind,
    pub api_url: &'static str,
    pub html_url: &'static str,
    pub asset_hint: &'static str,
}

/// Strict HTTPS host allowlist for upstream port checks, downloads, and official runtimes.
pub const ALLOWED_PORT_HOSTS: &[&str] = &[
    "api.github.com",
    "github.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
    "codefloe.com",
    "git.gtahub.st",
    "git.gtahub.pk",
    "git.larpcity.xyz",
    "lucia.st",
    "victorybogdy.xyz",
    "download.visualstudio.microsoft.com",
];

/// GPU vendor selector for vendor-specific upstream port builds (e.g. LarpCity NVIDIA/AMD/Intel Arc).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PortGpuVendor {
    Nvidia,
    Amd,
    Intel,
}

impl PortGpuVendor {
    pub fn from_hw(hw: &HardwareProfile) -> Self {
        if hw.is_amd {
            Self::Amd
        } else if hw.is_intel {
            Self::Intel
        } else {
            Self::Nvidia
        }
    }
}

const VCREDIST_X64_URL: &str = "https://download.visualstudio.microsoft.com/download/pr/ced55bd0-7b56-4221-832d-ba87f2f40e8c/CC0FF0EB1DC3F5188AE6300FAEF32BF5BEEBA4BDD6E8E445A9184072096B713B/VC_redist.x64.exe";

/// Verified Intel XeSS 2 DLL hashes (`tshadofr/Leila` `xess.json` & `AmericasLauncher` `runtimes.json`).
const XESS2_VERIFIED_DLLS: &[(&str, &str)] = &[
    ("libxess.dll", "251659DD84A3E84DE67C886A4186E01F3ECA49B00641906FE38BB6B807E5D5B7"),
    ("libxess_fg.dll", "EC5E0C65E075570C6EDE72618BB666D0BE0C2E10B2EA9762C0FE8CB8E375AB27"),
    ("libxell.dll", "D2030DCD694FDA8F2EC7E044B13E6DB8F0B56D4BA9113A5EFAD334E3F3DED8C7"),
];

pub const fn port_upstream_repo(rt: RuntimeTarget) -> PortUpstreamRepo {
    match rt {
        RuntimeTarget::Larp => PortUpstreamRepo {
            target: rt,
            display_repo: "larpcity/larp",
            host_kind: RepoHostKind::Forgejo,
            api_url: "https://git.larpcity.xyz/api/v1/repos/larpcity/larp/releases?limit=10",
            html_url: "https://git.larpcity.xyz/larpcity/larp/releases",
            asset_hint: "windows-FULL.zip",
        },
        RuntimeTarget::Vodka => PortUpstreamRepo {
            target: rt,
            display_repo: "ClemEsBot1/vodka-continued",
            host_kind: RepoHostKind::Forgejo,
            // Official VODKA Continued release notes point downloads to GTAHub (Codefloe rate-limits assets with HTTP 429).
            api_url: "https://git.gtahub.st/api/v1/repos/ClemEsBot1/vodka-continued/releases?limit=10",
            html_url: "https://git.gtahub.st/ClemEsBot1/vodka-continued/releases",
            asset_hint: "vodka-continued-win64.zip",
        },
        RuntimeTarget::Tequila => PortUpstreamRepo {
            target: rt,
            display_repo: "recompdev/tequila",
            host_kind: RepoHostKind::GitHub,
            api_url: "https://api.github.com/repos/recompdev/tequila/releases?per_page=10",
            html_url: "https://github.com/recompdev/tequila/releases",
            asset_hint: "tequila-win64.zip",
        },
        RuntimeTarget::Bogdy => PortUpstreamRepo {
            target: rt,
            display_repo: "victory-bogdy/victory-bogdy",
            host_kind: RepoHostKind::Forgejo,
            api_url: "https://victorybogdy.xyz/git/api/v1/repos/victory-bogdy/victory-bogdy/releases?limit=10",
            html_url: "https://victorybogdy.xyz/git/victory-bogdy/victory-bogdy/releases",
            asset_hint: "victory-amd.exe",
        },
        RuntimeTarget::Suspect => PortUpstreamRepo {
            target: rt,
            display_repo: "DKSus17/Suspect",
            host_kind: RepoHostKind::GitHub,
            api_url: "https://api.github.com/repos/DKSus17/Suspect/releases?per_page=10",
            html_url: "https://github.com/DKSus17/Suspect/releases",
            asset_hint: "Suspect-Native-",
        },
        RuntimeTarget::Lmb => PortUpstreamRepo {
            target: rt,
            display_repo: "larp-more-better/larp-more-better",
            host_kind: RepoHostKind::GitHub,
            api_url: "https://api.github.com/repos/larp-more-better/larp-more-better/releases?per_page=10",
            html_url: "https://github.com/larp-more-better/larp-more-better/releases",
            asset_hint: "LarpMoreBetter-",
        },
        RuntimeTarget::Cnf => PortUpstreamRepo {
            target: rt,
            display_repo: "recklessfish/cnf-v2",
            host_kind: RepoHostKind::Forgejo,
            api_url: "https://git.gtahub.pk/api/v1/repos/recklessfish/cnf-v2/releases?limit=10",
            html_url: "https://git.gtahub.pk/recklessfish/cnf-v2/releases",
            asset_hint: "cnf-*.7z",
        },
        RuntimeTarget::Mandy => PortUpstreamRepo {
            target: rt,
            display_repo: "MandyFR/mandy",
            host_kind: RepoHostKind::GitHub,
            api_url: "https://api.github.com/repos/MandyFR/mandy/releases?per_page=10",
            html_url: "https://github.com/MandyFR/mandy/releases",
            asset_hint: "mandy-win64.zip",
        },
        RuntimeTarget::Leila => PortUpstreamRepo {
            target: rt,
            display_repo: "tshadofr/Leila",
            host_kind: RepoHostKind::GitHub,
            api_url: "https://api.github.com/repos/tshadofr/Leila/releases?per_page=10",
            html_url: "https://github.com/tshadofr/Leila/releases",
            asset_hint: "leila.exe",
        },
        RuntimeTarget::TrainerOnly => PortUpstreamRepo {
            target: rt,
            display_repo: "AntiDajjal/m0-mod-menu",
            host_kind: RepoHostKind::None,
            api_url: "",
            html_url: "https://github.com/AntiDajjal/m0-mod-menu/releases",
            asset_hint: "",
        },
    }
}

/// Live upstream update status for a single GTA VI PC port.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PortUpdateState {
    Idle,
    Checking,
    UpToDate {
        local: Option<String>,
        latest: String,
        html_url: String,
    },
    UpdateAvailable {
        local: Option<String>,
        latest: String,
        download_url: String,
        html_url: String,
        asset_name: String,
        asset_size: u64,
        sha256sums_url: Option<String>,
        notes_line: String,
    },
    NoAssetRelease {
        local: Option<String>,
        latest: String,
        html_url: String,
        notes_line: String,
    },
    Downloading {
        asset_name: String,
        done_bytes: u64,
        total_bytes: u64,
        stage: String,
    },
    Installed {
        version: String,
        summary: String,
    },
    NoUpstream {
        note: String,
    },
    Error(String),
}

impl PortUpdateState {
    pub fn short_status(&self) -> String {
        match self {
            Self::Idle => "Not checked".into(),
            Self::Checking => "Checking...".into(),
            Self::UpToDate { latest, .. } => format!("Up to date ({latest})"),
            Self::UpdateAvailable { latest, .. } => format!("Update: {latest}"),
            Self::NoAssetRelease { latest, .. } => format!("Tag {latest} (no win binary)"),
            Self::Downloading { done_bytes, total_bytes, stage, .. } => {
                if *total_bytes > 0 {
                    let pct = (*done_bytes as f64 / *total_bytes as f64 * 100.0).min(100.0);
                    format!("{stage} {pct:.0}%")
                } else {
                    format!("{stage}...")
                }
            }
            Self::Installed { version, .. } => format!("Updated to {version}"),
            Self::NoUpstream { note } => note.clone(),
            Self::Error(e) => {
                let first = e.lines().next().unwrap_or("Check failed");
                first.chars().take(48).collect()
            }
        }
    }

    pub fn can_update(&self) -> bool {
        matches!(self, Self::UpdateAvailable { .. })
    }

    pub fn html_url(&self) -> Option<&str> {
        match self {
            Self::UpToDate { html_url, .. }
            | Self::UpdateAvailable { html_url, .. }
            | Self::NoAssetRelease { html_url, .. } => Some(html_url.as_str()),
            _ => None,
        }
    }
}

/// Validates that `url` uses HTTPS, has no control chars, and targets `ALLOWED_PORT_HOSTS`.
pub fn is_trusted_port_https_url(url: &str) -> Result<(&str, &str), String> {
    if url.bytes().any(|b| b < 0x20 || b == 0x7F) {
        return Err("URL contains invalid control characters.".into());
    }
    let Some(rest) = url.strip_prefix("https://") else {
        return Err("Refusing non-HTTPS URL.".into());
    };
    let slash = rest
        .find('/')
        .ok_or_else(|| "URL is missing a path component.".to_owned())?;
    let authority = &rest[..slash];
    if authority.contains('@') || authority.contains('\\') || authority.contains(':') {
        return Err(format!("Refusing suspicious URL authority: {authority}"));
    }
    let path = &rest[slash..];
    let host_low = authority.to_ascii_lowercase();
    if !ALLOWED_PORT_HOSTS.contains(&host_low.as_str()) {
        return Err(format!("Untrusted upstream host rejected: {authority}"));
    }
    Ok((authority, path))
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct ParsedPortVersion {
    core: [u32; 5],
    prerelease: Option<String>,
}

fn parse_port_version(raw: &str) -> Option<ParsedPortVersion> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }
    let bytes = s.as_bytes();
    let start = bytes.iter().position(|b| b.is_ascii_digit())?;
    let tail = &s[start..];
    let mut parts = [0u32; 5];
    let mut idx = 0usize;
    let mut pos = 0usize;
    let tb = tail.as_bytes();
    while idx < 5 && pos < tb.len() {
        let dig_start = pos;
        while pos < tb.len() && tb[pos].is_ascii_digit() {
            pos += 1;
        }
        if pos == dig_start {
            return None;
        }
        parts[idx] = tail[dig_start..pos].parse::<u32>().ok()?;
        idx += 1;
        if pos < tb.len() && tb[pos] == b'.' && idx < 5 {
            pos += 1;
        } else {
            break;
        }
    }
    if idx < 2 {
        return None;
    }
    let rest = tail[pos..].trim();
    let prerelease = rest
        .strip_prefix('-')
        .or_else(|| rest.strip_prefix('_'))
        .map(|p| {
            p.split(|c: char| !c.is_ascii_alphanumeric() && c != '.')
                .next()
                .unwrap_or("")
                .to_ascii_lowercase()
        })
        .filter(|p| !p.is_empty());
    Some(ParsedPortVersion {
        core: parts,
        prerelease,
    })
}

fn cmp_prerelease(a: Option<&str>, b: Option<&str>) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    match (a, b) {
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Greater,
        (Some(_), None) => Ordering::Less,
        (Some(pa), Some(pb)) => {
            if pa == pb {
                return Ordering::Equal;
            }
            fn split_alpha_num(x: &str) -> (&str, u32) {
                let npos = x
                    .find(|c: char| c.is_ascii_digit())
                    .unwrap_or(x.len());
                let num = x[npos..]
                    .chars()
                    .take_while(|c| c.is_ascii_digit())
                    .collect::<String>()
                    .parse::<u32>()
                    .unwrap_or(0);
                (&x[..npos], num)
            }
            let (aa, na) = split_alpha_num(pa);
            let (ab, nb) = split_alpha_num(pb);
            aa.cmp(ab).then(na.cmp(&nb))
        }
    }
}

/// Semver + prerelease comparison (`1.0.1-rc2 > 1.0.0`, `1.0.0-rc1 < 1.0.0`).
pub fn compare_port_versions(local: &str, latest: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    match (parse_port_version(local), parse_port_version(latest)) {
        (Some(a), Some(b)) => a
            .core
            .cmp(&b.core)
            .then_with(|| cmp_prerelease(a.prerelease.as_deref(), b.prerelease.as_deref())),
        _ => {
            if local.trim().eq_ignore_ascii_case(latest.trim()) {
                Ordering::Equal
            } else {
                Ordering::Less
            }
        }
    }
}

fn extract_heading_version(text: &str) -> Option<String> {
    for line in text.lines().take(40) {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix("## ") {
            let tok = rest.split_whitespace().next()?;
            if parse_port_version(tok).is_some() {
                return Some(tok.trim_matches(|c: char| c == ',' || c == ':').to_owned());
            }
        }
    }
    None
}

/// Detects the locally installed version string for `rt` without mutating any game files.
pub fn detect_local_port_version(rt: RuntimeTarget, installed_dir: &Path) -> Option<String> {
    let marker = installed_dir.join("m0-port-version.txt");
    if let Ok(txt) = std::fs::read_to_string(&marker) {
        let t = txt.trim();
        if !t.is_empty() && parse_port_version(t).is_some() {
            return Some(t.to_owned());
        }
    }
    match rt {
        RuntimeTarget::Bogdy => {
            let (ver, _) = detect_bogdy_engine_info(installed_dir);
            if parse_port_version(&ver).is_some() {
                return Some(ver);
            }
        }
        RuntimeTarget::Tequila => {
            if let Ok(txt) = std::fs::read_to_string(installed_dir.join("tequila.json"))
                && let Some(tag) = extract_json_str_field(&txt, "tag")
                && parse_port_version(&tag).is_some()
            {
                return Some(tag);
            }
        }
        RuntimeTarget::Vodka => {
            if let Ok(txt) = std::fs::read_to_string(installed_dir.join("vodka.json"))
                && let Some(tag) = extract_json_str_field(&txt, "tag")
                && parse_port_version(&tag).is_some()
            {
                return Some(tag);
            }
        }
        RuntimeTarget::Suspect => {
            if let Ok(txt) = std::fs::read_to_string(installed_dir.join("native").join("suspect-native.json"))
                && let Some(v) = extract_json_str_field(&txt, "version")
                && parse_port_version(&v).is_some()
            {
                return Some(v);
            }
            if let Ok(txt) = std::fs::read_to_string(installed_dir.join("suspect.json"))
                && let Some(v) = extract_json_str_field(&txt, "version")
                && parse_port_version(&v).is_some()
            {
                return Some(v);
            }
        }
        RuntimeTarget::Lmb => {
            if let Ok(txt) = std::fs::read_to_string(installed_dir.join("VERSION")) {
                let t = txt.trim();
                if parse_port_version(t).is_some() {
                    return Some(t.to_owned());
                }
            }
            if let Ok(txt) = std::fs::read_to_string(installed_dir.join("release-manifest.json"))
                && let Some(v) = extract_json_str_field(&txt, "version")
                    .or_else(|| extract_json_str_field(&txt, "tag"))
                && parse_port_version(&v).is_some()
            {
                return Some(v);
            }
            if let Ok(rd) = std::fs::read_dir(installed_dir) {
                for entry in rd.flatten().take(48) {
                    let name = entry.file_name().to_string_lossy().into_owned();
                    let low = name.to_ascii_lowercase();
                    if low.starts_with("release_notes_v") && low.ends_with(".md")
                        && parse_port_version(&name).is_some()
                    {
                        let ver = name
                            .trim_start_matches("RELEASE_NOTES_")
                            .trim_start_matches("release_notes_")
                            .trim_end_matches(".md");
                        return Some(ver.to_owned());
                    }
                }
            }
            if let Ok(txt) = std::fs::read_to_string(installed_dir.join("lmb.toml"))
                && let Some(v) = ops::read_lmb_toml_val(&txt, "meta", "last_version")
                && parse_port_version(&v).is_some()
            {
                return Some(v);
            }
        }
        RuntimeTarget::Mandy => {
            if let Ok(txt) = std::fs::read_to_string(installed_dir.join("mandy.json"))
                && let Some(v) = extract_json_str_field(&txt, "tag")
                    .or_else(|| extract_json_str_field(&txt, "version"))
                && parse_port_version(&v).is_some()
            {
                return Some(v);
            }
        }
        RuntimeTarget::Leila => {
            if let Ok(txt) = std::fs::read_to_string(installed_dir.join("leila.json"))
                && let Some(v) = extract_json_str_field(&txt, "tag")
                    .or_else(|| extract_json_str_field(&txt, "version"))
                && parse_port_version(&v).is_some()
            {
                return Some(v);
            }
        }
        RuntimeTarget::Larp => {
            if let Ok(txt) = std::fs::read_to_string(installed_dir.join("BUILD.txt"))
                && let Some(first_line) = txt.lines().map(str::trim).find(|l| !l.is_empty())
            {
                for tok in first_line.split_whitespace() {
                    let clean = tok.trim_matches(|c: char| matches!(c, ',' | ':' | ')' | '('));
                    if parse_port_version(clean).is_some() {
                        return Some(clean.to_owned());
                    }
                }
            }
        }
        RuntimeTarget::Cnf => {
            if let Some(fname) = installed_dir.file_name().and_then(|s| s.to_str())
                && parse_port_version(fname).is_some()
            {
                return Some(fname.to_owned());
            }
        }
        RuntimeTarget::TrainerOnly => {}
    }
    if let Ok(txt) = std::fs::read_to_string(installed_dir.join("release-manifest.json"))
        && let Some(v) = extract_json_str_field(&txt, "version")
            .or_else(|| extract_json_str_field(&txt, "tag"))
        && parse_port_version(&v).is_some()
    {
        return Some(v);
    }
    if let Ok(cl) = std::fs::read_to_string(installed_dir.join("CHANGELOG.md"))
        && let Some(v) = extract_heading_version(&cl)
    {
        return Some(v);
    }
    None
}

#[derive(Clone, Debug)]
struct ParsedReleaseAsset {
    name: String,
    size: u64,
    url: String,
}

#[derive(Clone, Debug)]
struct ParsedReleaseEntry {
    tag: String,
    name: String,
    draft: bool,
    prerelease: bool,
    html_url: String,
    body: String,
    assets: Vec<ParsedReleaseAsset>,
}

fn find_matching_brace(s: &str, open_idx: usize) -> Option<usize> {
    let b = s.as_bytes();
    let mut depth = 0i32;
    let mut in_str = false;
    let mut esc = false;
    let mut i = open_idx;
    while i < b.len() {
        let ch = b[i];
        if in_str {
            if esc {
                esc = false;
            } else if ch == b'\\' {
                esc = true;
            } else if ch == b'"' {
                in_str = false;
            }
        } else {
            match ch {
                b'"' => in_str = true,
                b'{' | b'[' => depth += 1,
                b'}' | b']' => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(i);
                    }
                }
                _ => {}
            }
        }
        i += 1;
    }
    None
}

fn json_obj_get_str(obj: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\"");
    let b = obj.as_bytes();
    let mut i = 0usize;
    let mut depth = 0i32;
    let mut in_str = false;
    let mut esc = false;
    while i < b.len() {
        let ch = b[i];
        if in_str {
            if esc {
                esc = false;
            } else if ch == b'\\' {
                esc = true;
            } else if ch == b'"' {
                in_str = false;
            }
            i += 1;
            continue;
        }
        match ch {
            b'{' | b'[' => {
                depth += 1;
                i += 1;
            }
            b'}' | b']' => {
                depth -= 1;
                i += 1;
            }
            b'"' if depth == 1 && obj[i..].starts_with(&needle) => {
                let mut j = i + needle.len();
                while j < b.len() && b[j].is_ascii_whitespace() {
                    j += 1;
                }
                if b.get(j) == Some(&b':') {
                    j += 1;
                    while j < b.len() && b[j].is_ascii_whitespace() {
                        j += 1;
                    }
                    if b.get(j) == Some(&b'"') {
                        return parse_json_str_literal(obj, j).map(|(v, _)| v);
                    }
                    return None;
                }
                in_str = true;
                i += 1;
            }
            b'"' => {
                in_str = true;
                i += 1;
            }
            _ => i += 1,
        }
    }
    None
}

fn parse_json_str_literal(s: &str, start_quote: usize) -> Option<(String, usize)> {
    let b = s.as_bytes();
    if b.get(start_quote) != Some(&b'"') {
        return None;
    }
    let mut out = String::new();
    let mut i = start_quote + 1;
    while i < b.len() {
        let ch = s[i..].chars().next()?;
        i += ch.len_utf8();
        if ch == '"' {
            return Some((out, i));
        }
        if ch == '\\' {
            let esc = s[i..].chars().next()?;
            i += esc.len_utf8();
            match esc {
                '"' | '\\' | '/' => out.push(esc),
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                'u' if i + 4 <= b.len() => {
                    if let Ok(cp) = u32::from_str_radix(&s[i..i + 4], 16)
                        && let Some(c) = char::from_u32(cp)
                    {
                        out.push(c);
                    }
                    i += 4;
                }
                other => out.push(other),
            }
        } else {
            out.push(ch);
        }
    }
    None
}

fn json_obj_get_bool(obj: &str, key: &str) -> bool {
    let needle = format!("\"{key}\"");
    let b = obj.as_bytes();
    let mut i = 0usize;
    let mut depth = 0i32;
    let mut in_str = false;
    let mut esc = false;
    while i < b.len() {
        let ch = b[i];
        if in_str {
            if esc {
                esc = false;
            } else if ch == b'\\' {
                esc = true;
            } else if ch == b'"' {
                in_str = false;
            }
            i += 1;
            continue;
        }
        match ch {
            b'{' | b'[' => {
                depth += 1;
                i += 1;
            }
            b'}' | b']' => {
                depth -= 1;
                i += 1;
            }
            b'"' if depth == 1 && obj[i..].starts_with(&needle) => {
                let mut j = i + needle.len();
                while j < b.len() && b[j].is_ascii_whitespace() {
                    j += 1;
                }
                if b.get(j) == Some(&b':') {
                    j += 1;
                    while j < b.len() && b[j].is_ascii_whitespace() {
                        j += 1;
                    }
                    return obj[j..].starts_with("true");
                }
                in_str = true;
                i += 1;
            }
            b'"' => {
                in_str = true;
                i += 1;
            }
            _ => i += 1,
        }
    }
    false
}

fn json_obj_get_u64(obj: &str, key: &str) -> u64 {
    let needle = format!("\"{key}\"");
    let b = obj.as_bytes();
    let mut i = 0usize;
    let mut depth = 0i32;
    let mut in_str = false;
    let mut esc = false;
    while i < b.len() {
        let ch = b[i];
        if in_str {
            if esc {
                esc = false;
            } else if ch == b'\\' {
                esc = true;
            } else if ch == b'"' {
                in_str = false;
            }
            i += 1;
            continue;
        }
        match ch {
            b'{' | b'[' => {
                depth += 1;
                i += 1;
            }
            b'}' | b']' => {
                depth -= 1;
                i += 1;
            }
            b'"' if depth == 1 && obj[i..].starts_with(&needle) => {
                let mut j = i + needle.len();
                while j < b.len() && b[j].is_ascii_whitespace() {
                    j += 1;
                }
                if b.get(j) == Some(&b':') {
                    j += 1;
                    while j < b.len() && b[j].is_ascii_whitespace() {
                        j += 1;
                    }
                    let num_start = j;
                    while j < b.len() && b[j].is_ascii_digit() {
                        j += 1;
                    }
                    return obj[num_start..j].parse::<u64>().unwrap_or(0);
                }
                in_str = true;
                i += 1;
            }
            b'"' => {
                in_str = true;
                i += 1;
            }
            _ => i += 1,
        }
    }
    0
}

fn json_obj_get_array_slice<'a>(obj: &'a str, key: &str) -> Option<&'a str> {
    let needle = format!("\"{key}\"");
    let b = obj.as_bytes();
    let mut i = 0usize;
    let mut depth = 0i32;
    let mut in_str = false;
    let mut esc = false;
    while i < b.len() {
        let ch = b[i];
        if in_str {
            if esc {
                esc = false;
            } else if ch == b'\\' {
                esc = true;
            } else if ch == b'"' {
                in_str = false;
            }
            i += 1;
            continue;
        }
        match ch {
            b'{' | b'[' => {
                depth += 1;
                i += 1;
            }
            b'}' | b']' => {
                depth -= 1;
                i += 1;
            }
            b'"' if depth == 1 && obj[i..].starts_with(&needle) => {
                let mut j = i + needle.len();
                while j < b.len() && b[j].is_ascii_whitespace() {
                    j += 1;
                }
                if b.get(j) == Some(&b':') {
                    j += 1;
                    while j < b.len() && b[j].is_ascii_whitespace() {
                        j += 1;
                    }
                    if b.get(j) == Some(&b'[') {
                        let end = find_matching_brace(obj, j)?;
                        return Some(&obj[j..=end]);
                    }
                    return None;
                }
                in_str = true;
                i += 1;
            }
            b'"' => {
                in_str = true;
                i += 1;
            }
            _ => i += 1,
        }
    }
    None
}

fn split_json_array_objects(arr: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let b = arr.as_bytes();
    let mut i = 0usize;
    while i < b.len() {
        if b[i] == b'{' {
            if let Some(end) = find_matching_brace(arr, i) {
                out.push(&arr[i..=end]);
                i = end + 1;
                continue;
            }
            break;
        }
        i += 1;
    }
    out
}

fn parse_releases_json(json: &str) -> Vec<ParsedReleaseEntry> {
    let trimmed = json.trim();
    let objects: Vec<&str> = if trimmed.starts_with('[') {
        split_json_array_objects(trimmed)
    } else if trimmed.starts_with('{') {
        vec![trimmed]
    } else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for obj in objects {
        let Some(tag) = json_obj_get_str(obj, "tag_name") else {
            continue;
        };
        let name = json_obj_get_str(obj, "name").unwrap_or_default();
        let draft = json_obj_get_bool(obj, "draft");
        let prerelease = json_obj_get_bool(obj, "prerelease");
        let html_url = json_obj_get_str(obj, "html_url").unwrap_or_default();
        let body = json_obj_get_str(obj, "body").unwrap_or_default();
        let mut assets = Vec::new();
        if let Some(arr) = json_obj_get_array_slice(obj, "assets") {
            for aobj in split_json_array_objects(arr) {
                if let (Some(aname), Some(aurl)) = (
                    json_obj_get_str(aobj, "name"),
                    json_obj_get_str(aobj, "browser_download_url"),
                ) {
                    let asize = json_obj_get_u64(aobj, "size");
                    assets.push(ParsedReleaseAsset {
                        name: aname,
                        size: asize,
                        url: aurl,
                    });
                }
            }
        }
        out.push(ParsedReleaseEntry {
            tag,
            name,
            draft,
            prerelease,
            html_url,
            body,
            assets,
        });
    }
    out
}

fn select_port_windows_asset<'a>(
    rt: RuntimeTarget,
    assets: &'a [ParsedReleaseAsset],
    vendor: PortGpuVendor,
) -> Option<&'a ParsedReleaseAsset> {
    let valid: Vec<&ParsedReleaseAsset> = assets
        .iter()
        .filter(|a| is_trusted_port_https_url(&a.url).is_ok())
        .collect();
    let find = |pred: &dyn Fn(&str) -> bool| -> Option<&'a ParsedReleaseAsset> {
        valid
            .iter()
            .copied()
            .find(|a| pred(&a.name.to_ascii_lowercase()))
    };
    match rt {
        RuntimeTarget::Larp => match vendor {
            PortGpuVendor::Amd => find(&|n| n.contains("windows-amd") && n.ends_with(".zip"))
                .or_else(|| {
                    find(&|n| {
                        n.contains("amd")
                            && n.contains("windows")
                            && !n.contains("linux")
                            && n.ends_with(".zip")
                    })
                }),
            PortGpuVendor::Intel => find(&|n| n.contains("windows-arc") && n.ends_with(".zip"))
                .or_else(|| {
                    find(&|n| {
                        n.contains("arc")
                            && n.contains("windows")
                            && !n.contains("linux")
                            && n.ends_with(".zip")
                    })
                }),
            PortGpuVendor::Nvidia => find(&|n| {
                n.contains("windows-full")
                    && !n.contains("amd")
                    && !n.contains("arc")
                    && !n.contains("linux")
                    && n.ends_with(".zip")
            })
            .or_else(|| {
                find(&|n| {
                    n.contains("windows")
                        && !n.contains("amd")
                        && !n.contains("arc")
                        && !n.contains("linux")
                        && n.ends_with(".zip")
                })
            }),
        },
        RuntimeTarget::Vodka => find(&|n| n.contains("win64") && n.ends_with(".zip"))
            .or_else(|| find(&|n| n.contains("win") && n.ends_with(".zip"))),
        RuntimeTarget::Tequila => find(&|n| n == "tequila-win64.zip")
            .or_else(|| find(&|n| n.contains("win") && n.ends_with(".zip"))),
        RuntimeTarget::Bogdy => find(&|n| n == "victory-amd.exe")
            .or_else(|| find(&|n| n.ends_with(".zip") && !n.contains("source"))),
        RuntimeTarget::Suspect => find(&|n| n.starts_with("suspect-native-") && n.ends_with(".exe"))
            .or_else(|| find(&|n| n.starts_with("suspect-classic-") && n.ends_with(".zip"))),
        RuntimeTarget::Lmb => find(&|n| {
            n.starts_with("larpmorebetter-")
                && n.ends_with(".zip")
                && !n.contains("dropin")
                && !n.contains("source")
        })
        .or_else(|| {
            find(&|n| {
                (n.starts_with("lmb-") || n.starts_with("larp-more-better-"))
                    && n.ends_with(".zip")
                    && !n.contains("dropin")
                    && !n.contains("source")
                    && !n.contains("linux")
            })
        }),
        RuntimeTarget::Cnf => find(&|n| {
            n.starts_with("cnf") && n.ends_with(".7z") && !n.contains("source")
        })
        .or_else(|| find(&|n| n.starts_with("cnf") && n.ends_with(".zip") && !n.contains("source"))),
        RuntimeTarget::Mandy => find(&|n| n == "mandy-win64.zip")
            .or_else(|| find(&|n| n == "mandy.exe")),
        RuntimeTarget::Leila => find(&|n| n == "leila.exe")
            .or_else(|| find(&|n| n.starts_with("leila") && n.ends_with(".exe"))),
        RuntimeTarget::TrainerOnly => None,
    }
}

fn find_sha256sums_url(assets: &[ParsedReleaseAsset]) -> Option<String> {
    assets
        .iter()
        .find(|a| {
            let n = a.name.to_ascii_lowercase();
            (n == "sha256sums.txt" || n.ends_with("sha256sums.txt"))
                && is_trusted_port_https_url(&a.url).is_ok()
        })
        .map(|a| a.url.clone())
}

fn first_notes_line(body: &str, name: &str) -> String {
    for line in body.lines() {
        let t = line.trim().trim_start_matches(['#', '>', '-', '*', ' ']).trim();
        if t.len() >= 8 && !t.starts_with('[') && !t.starts_with('|') {
            return t.chars().take(96).collect();
        }
    }
    name.chars().take(96).collect()
}

/// Pure parser turning GitHub or Forgejo/Codefloe releases JSON into `PortUpdateState`
/// using GPU-vendor-aware asset selection (NVIDIA / AMD / Intel Arc).
fn evaluate_port_releases_json_for_vendor(
    rt: RuntimeTarget,
    local_ver: Option<&str>,
    json: &str,
    vendor: PortGpuVendor,
) -> PortUpdateState {
    let repo = port_upstream_repo(rt);
    let releases = parse_releases_json(json);
    let candidates: Vec<&ParsedReleaseEntry> = releases
        .iter()
        .filter(|r| !r.draft)
        .filter(|r| {
            if rt == RuntimeTarget::Bogdy {
                !r.tag.to_ascii_lowercase().starts_with("launcher-")
            } else {
                true
            }
        })
        .collect();
    if candidates.is_empty() {
        return PortUpdateState::Error("No public releases returned by upstream API.".into());
    }

    let newest = candidates
        .iter()
        .copied()
        .find(|r| !r.prerelease)
        .unwrap_or(candidates[0]);
    let with_asset = candidates
        .iter()
        .copied()
        .filter(|r| !r.prerelease || newest.prerelease)
        .find_map(|r| select_port_windows_asset(rt, &r.assets, vendor).map(|a| (r, a)));

    if let Some((rel, asset)) = with_asset {
        let is_newer = match local_ver {
            Some(lv) => compare_port_versions(lv, &rel.tag) == std::cmp::Ordering::Less,
            None => true,
        };
        if is_newer {
            return PortUpdateState::UpdateAvailable {
                local: local_ver.map(str::to_owned),
                latest: rel.tag.clone(),
                download_url: asset.url.clone(),
                html_url: if rel.html_url.is_empty() {
                    repo.html_url.to_owned()
                } else {
                    rel.html_url.clone()
                },
                asset_name: asset.name.clone(),
                asset_size: asset.size,
                sha256sums_url: find_sha256sums_url(&rel.assets),
                notes_line: first_notes_line(&rel.body, &rel.name),
            };
        }
        return PortUpdateState::UpToDate {
            local: local_ver.map(str::to_owned),
            latest: newest.tag.clone(),
            html_url: if newest.html_url.is_empty() {
                repo.html_url.to_owned()
            } else {
                newest.html_url.clone()
            },
        };
    }

    if let Some(lv) = local_ver
        && compare_port_versions(lv, &newest.tag) != std::cmp::Ordering::Less
    {
        return PortUpdateState::UpToDate {
            local: Some(lv.to_owned()),
            latest: newest.tag.clone(),
            html_url: if newest.html_url.is_empty() {
                repo.html_url.to_owned()
            } else {
                newest.html_url.clone()
            },
        };
    }
    PortUpdateState::NoAssetRelease {
        local: local_ver.map(str::to_owned),
        latest: newest.tag.clone(),
        html_url: if newest.html_url.is_empty() {
            repo.html_url.to_owned()
        } else {
            newest.html_url.clone()
        },
        notes_line: first_notes_line(&newest.body, &newest.name),
    }
}

#[cfg(test)]
fn evaluate_port_releases_json(
    rt: RuntimeTarget,
    local_ver: Option<&str>,
    json: &str,
) -> PortUpdateState {
    evaluate_port_releases_json_for_vendor(rt, local_ver, json, PortGpuVendor::Nvidia)
}

#[cfg(windows)]
mod port_winhttp {
    use super::is_trusted_port_https_url;
    use std::ffi::c_void;
    use std::io::{BufWriter, Write};
    use std::path::Path;

    type HInternet = *mut c_void;
    const WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY: u32 = 4;
    const WINHTTP_FLAG_SECURE: u32 = 0x0080_0000;
    const INTERNET_DEFAULT_HTTPS_PORT: u16 = 443;
    const WINHTTP_QUERY_STATUS_CODE: u32 = 19;
    const WINHTTP_QUERY_CONTENT_LENGTH: u32 = 5;
    const WINHTTP_QUERY_LOCATION: u32 = 33;
    const WINHTTP_QUERY_RETRY_AFTER: u32 = 46;
    const WINHTTP_QUERY_FLAG_NUMBER: u32 = 0x2000_0000;
    const WINHTTP_OPTION_REDIRECT_POLICY: u32 = 88;
    const WINHTTP_OPTION_REDIRECT_POLICY_NEVER: u32 = 0;
    const WINHTTP_ADDREQ_FLAG_ADD: u32 = 0x2000_0000;

    #[link(name = "winhttp")]
    unsafe extern "system" {
        fn WinHttpOpen(
            agent: *const u16,
            access_type: u32,
            proxy: *const u16,
            bypass: *const u16,
            flags: u32,
        ) -> HInternet;
        fn WinHttpSetTimeouts(h: HInternet, r: i32, c: i32, s: i32, rx: i32) -> i32;
        fn WinHttpSetOption(h: HInternet, option: u32, buf: *const c_void, len: u32) -> i32;
        fn WinHttpConnect(h: HInternet, server: *const u16, port: u16, res: u32) -> HInternet;
        fn WinHttpOpenRequest(
            h: HInternet,
            verb: *const u16,
            path: *const u16,
            ver: *const u16,
            ref_: *const u16,
            accept: *const *const u16,
            flags: u32,
        ) -> HInternet;
        fn WinHttpAddRequestHeaders(
            h: HInternet,
            headers: *const u16,
            len: u32,
            modifiers: u32,
        ) -> i32;
        fn WinHttpSendRequest(
            h: HInternet,
            hdrs: *const u16,
            hdrs_len: u32,
            opt: *mut c_void,
            opt_len: u32,
            total_len: u32,
            ctx: usize,
        ) -> i32;
        fn WinHttpReceiveResponse(h: HInternet, res: *mut c_void) -> i32;
        fn WinHttpQueryHeaders(
            h: HInternet,
            level: u32,
            name: *const u16,
            buf: *mut c_void,
            len: *mut u32,
            idx: *mut u32,
        ) -> i32;
        fn WinHttpQueryDataAvailable(h: HInternet, avail: *mut u32) -> i32;
        fn WinHttpReadData(h: HInternet, buf: *mut c_void, want: u32, read: *mut u32) -> i32;
        fn WinHttpCloseHandle(h: HInternet) -> i32;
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

    fn query_header_string(req: HInternet, level: u32) -> Option<String> {
        let mut buf = vec![0u16; 1024];
        let mut bytes = (buf.len() * 2) as u32;
        let ok = unsafe {
            WinHttpQueryHeaders(
                req,
                level,
                std::ptr::null(),
                buf.as_mut_ptr().cast(),
                &mut bytes,
                std::ptr::null_mut(),
            )
        };
        if ok == 0 {
            return None;
        }
        let chars = (bytes as usize / 2).min(buf.len());
        let s = String::from_utf16_lossy(&buf[..chars])
            .trim_matches('\0')
            .trim()
            .to_owned();
        if s.is_empty() { None } else { Some(s) }
    }

    fn open_following_redirects(
        initial_url: &str,
        accept: &str,
        receive_timeout_ms: i32,
    ) -> Result<(HandleGuard, HandleGuard, HandleGuard, u64), String> {
        let mut cur_url = initial_url.to_owned();
        let mut retries_429 = 0u32;
        for _hop in 0..=8 {
            let (host, path) = is_trusted_port_https_url(&cur_url)?;
            let agent = w(&format!("M0-Universal-Launcher/{}", env!("CARGO_PKG_VERSION")));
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
                return Err("WinHttpOpen failed.".into());
            }
            unsafe {
                let _ = WinHttpSetTimeouts(session.0, 5_000, 10_000, 10_000, receive_timeout_ms);
            }
            let host_w = w(host);
            let conn = HandleGuard(unsafe {
                WinHttpConnect(session.0, host_w.as_ptr(), INTERNET_DEFAULT_HTTPS_PORT, 0)
            });
            if conn.0.is_null() {
                return Err(format!("Could not connect to {host}"));
            }
            let verb = w("GET");
            let path_w = w(path);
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
                return Err("WinHttpOpenRequest failed.".into());
            }
            let policy: u32 = WINHTTP_OPTION_REDIRECT_POLICY_NEVER;
            unsafe {
                let _ = WinHttpSetOption(
                    req.0,
                    WINHTTP_OPTION_REDIRECT_POLICY,
                    (&policy as *const u32).cast(),
                    std::mem::size_of::<u32>() as u32,
                );
                let hdr = w(&format!("Accept: {accept}\r\n"));
                let _ = WinHttpAddRequestHeaders(
                    req.0,
                    hdr.as_ptr(),
                    hdr.len().saturating_sub(1) as u32,
                    WINHTTP_ADDREQ_FLAG_ADD,
                );
                if WinHttpSendRequest(req.0, std::ptr::null(), 0, std::ptr::null_mut(), 0, 0, 0) == 0
                {
                    return Err(format!("Failed sending HTTPS request to {host}"));
                }
                if WinHttpReceiveResponse(req.0, std::ptr::null_mut()) == 0 {
                    return Err(format!("No HTTPS response from {host}"));
                }
            }
            let mut status: u32 = 0;
            let mut status_len: u32 = 4;
            unsafe {
                let _ = WinHttpQueryHeaders(
                    req.0,
                    WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                    std::ptr::null(),
                    (&mut status as *mut u32).cast(),
                    &mut status_len,
                    std::ptr::null_mut(),
                );
            }
            if matches!(status, 301 | 302 | 303 | 307 | 308) {
                let loc = query_header_string(req.0, WINHTTP_QUERY_LOCATION)
                    .ok_or_else(|| format!("Redirect HTTP {status} missing Location header"))?;
                cur_url = if loc.starts_with('/') {
                    format!("https://{host}{loc}")
                } else {
                    loc
                };
                continue;
            }
            if status == 429 && retries_429 < 2 {
                // Honor Retry-After (bounded 1..=3s) for transient rate limits; never bypass anti-bot gates.
                let wait_secs = query_header_string(req.0, WINHTTP_QUERY_RETRY_AFTER)
                    .and_then(|s| s.parse::<u64>().ok())
                    .map(|n| n.clamp(1, 3))
                    .unwrap_or(if retries_429 == 0 { 1 } else { 2 });
                retries_429 += 1;
                std::thread::sleep(std::time::Duration::from_secs(wait_secs));
                continue;
            }
            if status == 429 {
                return Err(format!(
                    "{host} is rate-limiting automated downloads (HTTP 429) — opening the official release page in your browser to download manually."
                ));
            }
            if status != 200 {
                return Err(format!("{host} returned HTTP {status}"));
            }
            let total = query_header_string(req.0, WINHTTP_QUERY_CONTENT_LENGTH)
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(0);
            return Ok((session, conn, req, total));
        }
        Err("Too many redirects or retries (max 8).".into())
    }

    pub fn fetch_https_text(url: &str, accept: &str, max_bytes: usize) -> Result<String, String> {
        let (_s, _c, req, _total) = open_following_redirects(url, accept, 15_000)?;
        let mut out = Vec::new();
        let mut buf = vec![0u8; 16_384];
        loop {
            let mut avail = 0u32;
            if unsafe { WinHttpQueryDataAvailable(req.0, &mut avail) } == 0 || avail == 0 {
                break;
            }
            let want = (avail as usize).min(buf.len()) as u32;
            let mut read = 0u32;
            if unsafe { WinHttpReadData(req.0, buf.as_mut_ptr().cast(), want, &mut read) } == 0
                || read == 0
            {
                break;
            }
            if out.len() + read as usize > max_bytes {
                return Err("Upstream response exceeded safety size limit.".into());
            }
            out.extend_from_slice(&buf[..read as usize]);
        }
        String::from_utf8(out).map_err(|_| "Upstream response was not valid UTF-8.".into())
    }

    pub fn download_https_file<F>(
        url: &str,
        dst_path: &Path,
        max_bytes: u64,
        mut on_progress: F,
    ) -> Result<u64, String>
    where
        F: FnMut(u64, u64, &str),
    {
        if let Some(parent) = dst_path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Failed creating {}: {e}", parent.display()))?;
        }
        on_progress(0, 0, "Connecting");
        let (_s, _c, req, total) =
            open_following_redirects(url, "application/octet-stream", 60_000)?;
        if total > max_bytes {
            return Err(format!("Remote asset too large ({total} bytes > limit {max_bytes})."));
        }
        let file = std::fs::File::create(dst_path)
            .map_err(|e| format!("Failed creating {}: {e}", dst_path.display()))?;
        let mut writer = BufWriter::with_capacity(256 * 1024, file);
        let mut buf = vec![0u8; 65_536];
        let mut done = 0u64;
        let mut last_report = 0u64;
        on_progress(0, total, "Downloading");
        loop {
            let mut avail = 0u32;
            if unsafe { WinHttpQueryDataAvailable(req.0, &mut avail) } == 0 {
                return Err("Connection interrupted during download.".into());
            }
            if avail == 0 {
                break;
            }
            let want = (avail as usize).min(buf.len()) as u32;
            let mut read = 0u32;
            if unsafe { WinHttpReadData(req.0, buf.as_mut_ptr().cast(), want, &mut read) } == 0 {
                return Err("Failed reading remote stream.".into());
            }
            if read == 0 {
                break;
            }
            done += u64::from(read);
            if done > max_bytes {
                return Err("Downloaded payload exceeded safety limit.".into());
            }
            writer
                .write_all(&buf[..read as usize])
                .map_err(|e| format!("Disk write failed: {e}"))?;
            if done.saturating_sub(last_report) >= 262_144 || (total > 0 && done >= total) {
                last_report = done;
                on_progress(done, total, "Downloading");
            }
        }
        writer.flush().map_err(|e| format!("Flush failed: {e}"))?;
        if total > 0 && done < total {
            return Err(format!("Incomplete download ({done} / {total} bytes)."));
        }
        Ok(done)
    }
}

/// Checks upstream releases for `rt` over native WinHTTP HTTPS (blocking — call off the UI thread).
#[allow(dead_code)]
pub fn check_port_upstream_update(
    rt: RuntimeTarget,
    installed_dir: Option<&Path>,
) -> PortUpdateState {
    check_port_upstream_update_for_vendor(rt, installed_dir, PortGpuVendor::Nvidia)
}

/// Checks upstream releases for `rt` using `vendor` for vendor-specific builds (e.g. LarpCity).
pub fn check_port_upstream_update_for_vendor(
    rt: RuntimeTarget,
    installed_dir: Option<&Path>,
    vendor: PortGpuVendor,
) -> PortUpdateState {
    let repo = port_upstream_repo(rt);
    match repo.host_kind {
        RepoHostKind::None => {
            return PortUpdateState::NoUpstream {
                note: "Managed by M0 self-updater".into(),
            };
        }
        RepoHostKind::GitHub | RepoHostKind::Forgejo => {}
    }
    let local_ver = installed_dir.and_then(|d| detect_local_port_version(rt, d));
    #[cfg(windows)]
    {
        let accept = if repo.host_kind == RepoHostKind::GitHub {
            "application/vnd.github+json"
        } else {
            "application/json"
        };
        match port_winhttp::fetch_https_text(repo.api_url, accept, 4 * 1024 * 1024) {
            Ok(body) => {
                evaluate_port_releases_json_for_vendor(rt, local_ver.as_deref(), &body, vendor)
            }
            Err(e) => PortUpdateState::Error(e),
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (local_ver, vendor);
        PortUpdateState::Error("Upstream update checks run on Windows WinHTTP only.".into())
    }
}

fn is_preserved_port_rel_path(rel_path: &str) -> bool {
    let norm = rel_path.replace('\\', "/").to_ascii_lowercase();
    let trimmed = norm.trim_start_matches("./");
    const PRESERVED_DIRS: &[&str] = &[
        "data/",
        "saves/",
        "m0modmenu/",
        "mods/",
        "plugins/",
        "bogdy-cache/",
        "suspect-cache/",
        "cache/",
        "packs/",
        "screenshots/",
        "settings-backup/",
        "reports/",
        "artwork/",
        "save-backups/",
    ];
    if PRESERVED_DIRS.iter().any(|p| trimmed.starts_with(p)) {
        return true;
    }
    if trimmed.starts_with("cache-") && trimmed.contains('/') {
        return true;
    }
    let base = trimmed.rsplit('/').next().unwrap_or(trimmed);
    matches!(
        base,
        "settings.ini"
            | "lmb.toml"
            | "env.ini"
            | "launcher-config.json"
            | "controls.ini"
            | "options.ini"
            | "m0config.ini"
            | "m0-port-version.txt"
    )
}

fn extract_port_update_zip_safe(zip_path: &Path, dst_dir: &Path) -> Result<usize, String> {
    use std::io::{Read, Seek, SeekFrom};

    let mut f = std::fs::File::open(zip_path)
        .map_err(|e| format!("Failed opening archive: {e}"))?;
    let file_len = f
        .metadata()
        .map_err(|e| format!("Failed stating archive: {e}"))?
        .len();
    if file_len < 22 {
        return Err("Archive is empty or truncated.".into());
    }
    let tail_len = file_len.min(65_557) as usize;
    f.seek(SeekFrom::Start(file_len - tail_len as u64))
        .map_err(|e| format!("Seek EOCD failed: {e}"))?;
    let mut tail = vec![0u8; tail_len];
    f.read_exact(&mut tail)
        .map_err(|e| format!("Read EOCD failed: {e}"))?;
    let eocd_rel = (0..=tail_len.saturating_sub(22))
        .rev()
        .find(|&i| &tail[i..i + 4] == b"PK\x05\x06")
        .ok_or_else(|| "Not a valid ZIP archive (missing EOCD).".to_owned())?;

    let u16_le = |b: &[u8], o: usize| u16::from_le_bytes([b[o], b[o + 1]]);
    let u32_le = |b: &[u8], o: usize| u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);

    let cd_entries = u16_le(&tail, eocd_rel + 10) as usize;
    let cd_size = u32_le(&tail, eocd_rel + 12) as usize;
    let cd_offset = u64::from(u32_le(&tail, eocd_rel + 16));
    if cd_offset + cd_size as u64 > file_len || cd_size > 32 * 1024 * 1024 {
        return Err("ZIP central directory bounds are invalid.".into());
    }
    f.seek(SeekFrom::Start(cd_offset))
        .map_err(|e| format!("Seek CD failed: {e}"))?;
    let mut cd = vec![0u8; cd_size];
    f.read_exact(&mut cd)
        .map_err(|e| format!("Read CD failed: {e}"))?;

    struct ZipEntryMeta {
        name: String,
        method: u16,
        expected_crc: u32,
        comp_size: usize,
        uncomp_size: usize,
        lfh_offset: u64,
    }
    let mut entries = Vec::with_capacity(cd_entries);
    let mut pos = 0usize;
    for _ in 0..cd_entries {
        if pos + 46 > cd.len() || &cd[pos..pos + 4] != b"PK\x01\x02" {
            return Err("Corrupt ZIP central directory entry.".into());
        }
        let method = u16_le(&cd, pos + 10);
        let expected_crc = u32_le(&cd, pos + 16);
        let comp_size = u32_le(&cd, pos + 20) as usize;
        let uncomp_size = u32_le(&cd, pos + 24) as usize;
        let name_len = u16_le(&cd, pos + 28) as usize;
        let extra_len = u16_le(&cd, pos + 30) as usize;
        let comment_len = u16_le(&cd, pos + 32) as usize;
        let lfh_offset = u64::from(u32_le(&cd, pos + 42));
        if pos + 46 + name_len + extra_len + comment_len > cd.len() {
            return Err("Truncated ZIP entry metadata.".into());
        }
        let raw_name = String::from_utf8_lossy(&cd[pos + 46..pos + 46 + name_len]).into_owned();
        if ops::is_unsafe_zip_entry_path(&raw_name) {
            return Err(format!("Blocked unsafe zip-slip entry: {raw_name}"));
        }
        if !raw_name.ends_with('/') && !raw_name.ends_with('\\') {
            if uncomp_size > 512 * 1024 * 1024 {
                return Err(format!("ZIP entry too large: {raw_name}"));
            }
            entries.push(ZipEntryMeta {
                name: raw_name.replace('\\', "/"),
                method,
                expected_crc,
                comp_size,
                uncomp_size,
                lfh_offset,
            });
        }
        pos += 46 + name_len + extra_len + comment_len;
    }

    let common_prefix: Option<String> = if !entries.is_empty()
        && entries.iter().all(|e| e.name.contains('/'))
    {
        let first = entries[0].name.split('/').next().unwrap_or("");
        if !first.is_empty()
            && entries
                .iter()
                .all(|e| e.name.starts_with(&format!("{first}/")))
        {
            Some(format!("{first}/"))
        } else {
            None
        }
    } else {
        None
    };

    std::fs::create_dir_all(dst_dir)
        .map_err(|e| format!("Failed creating {}: {e}", dst_dir.display()))?;
    let mut extracted = 0usize;
    for entry in entries {
        let rel = match &common_prefix {
            Some(p) => entry.name.strip_prefix(p).unwrap_or(&entry.name),
            None => entry.name.as_str(),
        };
        if rel.is_empty() || ops::is_unsafe_zip_entry_path(rel) {
            return Err(format!("Blocked unsafe relative path: {rel}"));
        }
        let target = dst_dir.join(rel.replace('/', std::path::MAIN_SEPARATOR_STR));
        if target.exists() && is_preserved_port_rel_path(rel) {
            continue;
        }
        f.seek(SeekFrom::Start(entry.lfh_offset))
            .map_err(|e| format!("Seek LFH failed: {e}"))?;
        let mut lfh = [0u8; 30];
        f.read_exact(&mut lfh)
            .map_err(|e| format!("Read LFH failed: {e}"))?;
        if &lfh[..4] != b"PK\x03\x04" {
            return Err(format!("Bad ZIP local header for {rel}"));
        }
        let lname_len = u16_le(&lfh, 26) as u64;
        let lextra_len = u16_le(&lfh, 28) as u64;
        f.seek(SeekFrom::Start(entry.lfh_offset + 30 + lname_len + lextra_len))
            .map_err(|e| format!("Seek entry data failed: {e}"))?;
        let mut comp = vec![0u8; entry.comp_size];
        f.read_exact(&mut comp)
            .map_err(|e| format!("Read entry data failed for {rel}: {e}"))?;
        let decoded = match entry.method {
            0 => comp,
            8 => {
                let mut out = vec![0u8; entry.uncomp_size];
                let (sl, rc) = zlib_rs::decompress_slice(
                    &mut out,
                    &comp,
                    zlib_rs::InflateConfig { window_bits: -15 },
                );
                if rc != zlib_rs::ReturnCode::Ok || sl.len() != entry.uncomp_size {
                    return Err(format!("Inflate failed for {rel} ({rc:?})"));
                }
                out
            }
            other => return Err(format!("Unsupported ZIP compression {other} for {rel}")),
        };
        if ops::crc32_ieee(&decoded) != entry.expected_crc {
            return Err(format!("CRC-32 mismatch for {rel}"));
        }
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Failed creating {}: {e}", parent.display()))?;
        }
        let tmp_file = target.with_extension("m0_upd_tmp");
        std::fs::write(&tmp_file, &decoded)
            .map_err(|e| format!("Failed writing {}: {e}", tmp_file.display()))?;
        if target.exists() {
            let _ = std::fs::remove_file(&target);
        }
        std::fs::rename(&tmp_file, &target)
            .or_else(|_| {
                let res = std::fs::copy(&tmp_file, &target).map(|_| ());
                let _ = std::fs::remove_file(&tmp_file);
                res
            })
            .map_err(|e| format!("Failed replacing {}: {e}", target.display()))?;
        extracted += 1;
    }
    Ok(extracted)
}

fn copy_staged_dir_preserving_user_paths(
    stage_root: &Path,
    cur_dir: &Path,
    dst_dir: &Path,
    extracted: &mut usize,
) -> Result<(), String> {
    let rd = std::fs::read_dir(cur_dir)
        .map_err(|e| format!("Failed reading staged dir {}: {e}", cur_dir.display()))?;
    for entry in rd {
        let entry = entry.map_err(|e| format!("Failed reading staged entry: {e}"))?;
        let p = entry.path();
        let meta = std::fs::symlink_metadata(&p)
            .map_err(|e| format!("Failed stating {}: {e}", p.display()))?;
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            copy_staged_dir_preserving_user_paths(stage_root, &p, dst_dir, extracted)?;
            continue;
        }
        let Ok(rel_path) = p.strip_prefix(stage_root) else {
            continue;
        };
        let rel_str = rel_path.to_string_lossy().replace('\\', "/");
        if rel_str.is_empty()
            || rel_str.contains("..")
            || rel_str.starts_with('/')
            || is_preserved_port_rel_path(&rel_str)
        {
            continue;
        }
        let target = dst_dir.join(rel_path);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Failed creating {}: {e}", parent.display()))?;
        }
        let tmp_file = target.with_extension("m0_upd_tmp");
        std::fs::copy(&p, &tmp_file)
            .map_err(|e| format!("Failed staging {}: {e}", tmp_file.display()))?;
        if target.exists() {
            let _ = std::fs::remove_file(&target);
        }
        std::fs::rename(&tmp_file, &target)
            .or_else(|_| {
                let res = std::fs::copy(&tmp_file, &target).map(|_| ());
                let _ = std::fs::remove_file(&tmp_file);
                res
            })
            .map_err(|e| format!("Failed replacing {}: {e}", target.display()))?;
        *extracted += 1;
    }
    Ok(())
}

/// Safely extracts a `.7z` port update archive via `7z.exe` or built-in Windows `tar.exe`,
/// stripping a single top-level wrapper folder and preserving user configs/saves/mods/caches.
fn extract_port_update_7z_safe(archive_path: &Path, dst_dir: &Path) -> Result<usize, String> {
    let stage_dir = dst_dir.join("M0ModMenu").join("port-updates").join("_stage_7z");
    let _ = std::fs::remove_dir_all(&stage_dir);
    std::fs::create_dir_all(&stage_dir)
        .map_err(|e| format!("Failed creating 7z stage dir: {e}"))?;

    #[cfg(windows)]
    let ok = {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let seven_zip = [
            PathBuf::from(r"C:\Program Files\7-Zip\7z.exe"),
            PathBuf::from(r"C:\Program Files (x86)\7-Zip\7z.exe"),
        ]
        .into_iter()
        .find(|p| p.is_file());
        if let Some(sz) = seven_zip {
            std::process::Command::new(sz)
                .arg("x")
                .arg("-y")
                .arg(format!("-o{}", stage_dir.display()))
                .arg(archive_path)
                .creation_flags(CREATE_NO_WINDOW)
                .status()
                .map(|s| s.success())
                .unwrap_or(false)
        } else {
            std::process::Command::new("tar.exe")
                .args(["-xf"])
                .arg(archive_path)
                .args(["-C"])
                .arg(&stage_dir)
                .creation_flags(CREATE_NO_WINDOW)
                .status()
                .map(|s| s.success())
                .unwrap_or(false)
        }
    };
    #[cfg(not(windows))]
    let ok = {
        let _ = archive_path;
        false
    };
    if !ok {
        let _ = std::fs::remove_dir_all(&stage_dir);
        return Err(
            "Could not extract .7z archive (install 7-Zip or use Windows 11 tar.exe with 7z support)."
                .into(),
        );
    }

    // Strip a single top-level wrapper folder (e.g. `cnf-ee424ca0e9\`).
    let mut copy_root = stage_dir.clone();
    if let Ok(rd) = std::fs::read_dir(&stage_dir) {
        let entries: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
        if entries.len() == 1 && entries[0].is_dir() {
            copy_root = entries[0].clone();
        }
    }
    let mut extracted = 0usize;
    let res = copy_staged_dir_preserving_user_paths(&copy_root, &copy_root, dst_dir, &mut extracted);
    let _ = std::fs::remove_dir_all(&stage_dir);
    res?;
    Ok(extracted)
}

fn verify_file_against_sha256sums(file_path: &Path, asset_name: &str, sums_txt: &str) -> Result<bool, String> {
    let Some(expected) = m0_mod_menu::updater::parse_sha256_for_asset(sums_txt, asset_name) else {
        return Ok(false);
    };
    let actual = sha256_file(file_path).map_err(|e| format!("SHA-256 read failed: {e}"))?;
    if !actual.eq_ignore_ascii_case(&expected) {
        return Err(format!(
            "SHA-256 verification FAILED for {asset_name} (expected {expected}, got {actual})."
        ));
    }
    Ok(true)
}

/// Returns `true` when an error message represents an HTTP 429 / rate-limit block
/// where opening the official release page in the user's browser is the right fallback.
pub fn is_port_rate_limited_error(err: &str) -> bool {
    let low = err.to_ascii_lowercase();
    low.contains("http 429") || low.contains("rate-limit") || low.contains("too many requests")
}

/// Canonical folder name for a fresh port installation.
fn default_port_folder_name(rt: RuntimeTarget) -> &'static str {
    match rt {
        RuntimeTarget::Larp => "Larp",
        RuntimeTarget::Vodka => "Vodka",
        RuntimeTarget::Tequila => "Tequila",
        RuntimeTarget::Bogdy => "VIctoryBogdy",
        RuntimeTarget::Suspect => "Suspect",
        RuntimeTarget::Lmb => "LarpMoreBetter",
        RuntimeTarget::Cnf => "CNF",
        RuntimeTarget::Mandy => "Mandy",
        RuntimeTarget::Leila => "Leila",
        RuntimeTarget::TrainerOnly => "M0ModMenu",
    }
}

/// Chooses a clean default folder for downloading/installing an uninstalled port `rt`:
/// places it beside any already-detected sibling port (e.g. `D:\GTA VI v1.0.2.1\Suspect`),
/// falling back to `%LOCALAPPDATA%\M0Ports\<FolderName>`.
pub fn default_port_install_dir(rt: RuntimeTarget, paths: &UniversalPaths) -> PathBuf {
    let folder = default_port_folder_name(rt);
    for existing in [
        paths.larp.as_deref(),
        paths.vodka.as_deref(),
        paths.tequila.as_deref(),
        paths.lmb.as_deref(),
        paths.suspect.as_deref(),
        paths.mandy.as_deref(),
        paths.leila.as_deref(),
    ]
    .into_iter()
    .flatten()
    {
        if let Some(parent) = existing.parent()
            && parent.is_dir()
        {
            return parent.join(folder);
        }
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA").or_else(|| std::env::var_os("APPDATA")) {
        return PathBuf::from(local).join("M0Ports").join(folder);
    }
    PathBuf::from(r"D:\GTA VI v1.0.2.1").join(folder)
}

/// Downloads, verifies (via `SHA256SUMS.txt` when present), and stages a port update
/// (or fresh install into a newly created `install_dir`) while preserving existing user
/// `data/`, saves, `M0ModMenu/`, `mods/`, `settings.ini`, `lmb.toml`, etc.
pub fn download_and_stage_port_update<F>(
    rt: RuntimeTarget,
    install_dir: &Path,
    latest: &str,
    asset_name: &str,
    download_url: &str,
    sha256sums_url: Option<&str>,
    mut on_progress: F,
) -> Result<Vec<String>, String>
where
    F: FnMut(u64, u64, &str),
{
    let _ = is_trusted_port_https_url(download_url)?;
    if asset_name.is_empty()
        || asset_name.contains(['/', '\\', ':', '\0'])
        || asset_name.contains("..")
    {
        return Err(format!("Unsafe asset filename rejected: {asset_name}"));
    }
    if ops::is_larp_running()
        || ops::is_vodka_running()
        || ops::is_bogdy_running()
        || ops::is_lmb_running()
        || ops::is_tequila_running()
        || ops::is_suspect_running()
        || ops::is_mandy_running()
        || ops::is_leila_running()
        || ops::is_cnf_running()
    {
        return Err("Close the running game process before updating the port.".into());
    }
    #[cfg(windows)]
    {
        std::fs::create_dir_all(install_dir)
            .map_err(|e| format!("Failed creating {}: {e}", install_dir.display()))?;
        let dl_dir = install_dir.join("M0ModMenu").join("port-updates");
        std::fs::create_dir_all(&dl_dir)
            .map_err(|e| format!("Failed creating {}: {e}", dl_dir.display()))?;
        let tmp_asset = dl_dir.join(format!("{asset_name}.part"));
        let downloaded = port_winhttp::download_https_file(
            download_url,
            &tmp_asset,
            1024 * 1024 * 1024,
            &mut on_progress,
        );
        let size = match downloaded {
            Ok(n) => n,
            Err(e) => {
                let _ = std::fs::remove_file(&tmp_asset);
                return Err(e);
            }
        };

        let mut logs = vec![format!(
            "Downloaded {asset_name} ({:.2} MB) for {} {latest}.",
            size as f64 / (1024.0 * 1024.0),
            rt.short_label()
        )];

        if let Some(sums_url) = sha256sums_url
            && is_trusted_port_https_url(sums_url).is_ok()
        {
            on_progress(size, size, "Verifying");
            match port_winhttp::fetch_https_text(sums_url, "text/plain", 512 * 1024) {
                Ok(sums_txt) => match verify_file_against_sha256sums(&tmp_asset, asset_name, &sums_txt) {
                    Ok(true) => logs.push(format!("SHA-256 verified against SHA256SUMS.txt for {asset_name}.")),
                    Ok(false) => logs.push("Note: asset hash not listed in SHA256SUMS.txt.".into()),
                    Err(e) => {
                        let _ = std::fs::remove_file(&tmp_asset);
                        return Err(e);
                    }
                },
                Err(e) if is_port_rate_limited_error(&e) => {
                    logs.push("Note: host rate-limited SHA256SUMS.txt (HTTP 429) — skipped checksum fetch after asset download.".into());
                }
                Err(_) => {
                    logs.push("Note: SHA256SUMS.txt could not be fetched (continuing safely).".into());
                }
            }
        }

        let lower_name = asset_name.to_ascii_lowercase();
        if lower_name.ends_with(".zip") {
            on_progress(size, size, "Extracting");
            let count = match extract_port_update_zip_safe(&tmp_asset, install_dir) {
                Ok(n) => n,
                Err(e) => {
                    let _ = std::fs::remove_file(&tmp_asset);
                    return Err(e);
                }
            };
            logs.push(format!(
                "Extracted {count} file(s) -> {} (user data, saves, mods & configs preserved).",
                install_dir.display()
            ));
            if rt == RuntimeTarget::Vodka
                && let Some(cfg_p) = ops::sync_vodka_continued_launcher_config(install_dir)
            {
                logs.push(format!(
                    "Switched VODKA launcher-config.json larpExe -> vodka-continued.exe ({}).",
                    cfg_p.display()
                ));
            }
        } else if lower_name.ends_with(".7z") {
            on_progress(size, size, "Extracting");
            let count = match extract_port_update_7z_safe(&tmp_asset, install_dir) {
                Ok(n) => n,
                Err(e) => {
                    let _ = std::fs::remove_file(&tmp_asset);
                    return Err(e);
                }
            };
            logs.push(format!(
                "Extracted {count} file(s) from 7z -> {} (user data, saves, mods & configs preserved).",
                install_dir.display()
            ));
            if rt == RuntimeTarget::Cnf
                && let Ok(Some(gexe)) = ops::ensure_cnf_game_txt(install_dir, &[])
            {
                logs.push(format!("CNF game.txt linked -> {}", gexe.display()));
            }
        } else if lower_name.ends_with(".exe") {
            let mut magic = [0u8; 2];
            if let Ok(mut f) = std::fs::File::open(&tmp_asset) {
                use std::io::Read;
                let _ = f.read_exact(&mut magic);
            }
            if &magic != b"MZ" {
                let _ = std::fs::remove_file(&tmp_asset);
                return Err(format!("Downloaded {asset_name} is not a valid Windows executable."));
            }
            let target_exe = if rt == RuntimeTarget::Suspect
                && lower_name.starts_with("suspect-native-")
            {
                let nd = install_dir.join("native");
                let _ = std::fs::create_dir_all(&nd);
                nd.join(asset_name)
            } else {
                install_dir.join(asset_name)
            };
            if target_exe.is_file() {
                let bak = target_exe.with_extension("exe.bak");
                let _ = std::fs::copy(&target_exe, &bak);
                let _ = std::fs::remove_file(&target_exe);
            }
            std::fs::rename(&tmp_asset, &target_exe)
                .or_else(|_| std::fs::copy(&tmp_asset, &target_exe).map(|_| ()))
                .map_err(|e| format!("Failed placing {}: {e}", target_exe.display()))?;
            logs.push(format!("Updated executable -> {} (backup saved as .bak).", target_exe.display()));
        } else {
            let _ = std::fs::remove_file(&tmp_asset);
            return Err(format!("Unsupported release asset type: {asset_name}"));
        }

        let _ = std::fs::remove_file(&tmp_asset);
        let _ = std::fs::write(install_dir.join("m0-port-version.txt"), format!("{latest}\n"));
        logs.push(format!("Recorded version marker {latest} in m0-port-version.txt."));
        Ok(logs)
    }
    #[cfg(not(windows))]
    {
        let _ = (latest, sha256sums_url, &mut on_progress);
        Err("Port updates require Windows WinHTTP.".into())
    }
}

// ============================================================================
// RUNTIMES & GOOD-TO-HAVE FEATURES HUB (AmericasLauncher-inspired)
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FeatureCategory {
    RequiredRuntime,
    GpuUpscaler,
    GoodToHave,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FeatureId {
    VcRedistX64 = 0,
    D3d12Agility = 1,
    Dlss5Neural = 2,
    AmdFsr4 = 3,
    AmdNrOptiScaler = 4,
    IntelXess2 = 5,
    Streamline6Dll = 6,
    MfgUnlocker = 7,
    Sdl3Runtime = 8,
    ViseAsiLoader = 9,
    NvShaderHeapProfile = 10,
    DirectXShaderCache = 11,
}

impl FeatureId {
    pub const ALL: [FeatureId; 12] = [
        Self::VcRedistX64,
        Self::D3d12Agility,
        Self::Sdl3Runtime,
        Self::Dlss5Neural,
        Self::AmdFsr4,
        Self::AmdNrOptiScaler,
        Self::IntelXess2,
        Self::Streamline6Dll,
        Self::MfgUnlocker,
        Self::ViseAsiLoader,
        Self::NvShaderHeapProfile,
        Self::DirectXShaderCache,
    ];
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FeatureStatus {
    Ready(String),
    Missing(String),
    UpdateAvailable(String),
    Optional(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FeatureSpec {
    pub id: FeatureId,
    pub category: FeatureCategory,
    pub label: &'static str,
    pub detail: &'static str,
    pub status: FeatureStatus,
    pub action_label: &'static str,
    pub downloadable: bool,
    pub external_url: Option<&'static str>,
}

#[cfg(windows)]
fn detect_vcredist_x64() -> Option<String> {
    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn RegGetValueW(
            hkey: isize,
            subkey: *const u16,
            value: *const u16,
            flags: u32,
            rtype: *mut u32,
            data: *mut std::ffi::c_void,
            pcb_data: *mut u32,
        ) -> i32;
    }
    const HKEY_LOCAL_MACHINE: isize = -2_147_483_646;
    const RRF_RT_REG_DWORD: u32 = 0x10;
    const RRF_RT_REG_SZ: u32 = 0x02;
    let w = |s: &str| -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() };
    let subkey = w(r"SOFTWARE\Microsoft\VisualStudio\14.0\VC\Runtimes\x64");
    let mut installed: u32 = 0;
    let mut cb = std::mem::size_of::<u32>() as u32;
    let rc = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            subkey.as_ptr(),
            w("Installed").as_ptr(),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            (&mut installed as *mut u32).cast(),
            &mut cb,
        )
    };
    if rc != 0 || installed != 1 {
        return None;
    }
    let mut buf = vec![0u16; 64];
    let mut vcb = (buf.len() * 2) as u32;
    let vrc = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            subkey.as_ptr(),
            w("Version").as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buf.as_mut_ptr().cast(),
            &mut vcb,
        )
    };
    if vrc == 0 {
        let chars = (vcb as usize / 2).min(buf.len());
        let s = String::from_utf16_lossy(&buf[..chars])
            .trim_matches('\0')
            .trim()
            .to_owned();
        if !s.is_empty() {
            return Some(s);
        }
    }
    Some("Installed".into())
}

#[cfg(not(windows))]
fn detect_vcredist_x64() -> Option<String> {
    None
}

fn find_port_subdir_file(dir: &Path, sub: &str, name: &str) -> Option<PathBuf> {
    for c in [
        dir.join(sub).join(name),
        dir.join("bin").join(sub).join(name),
        dir.join(name),
        dir.join("bin").join(name),
    ] {
        if c.is_file() {
            return Some(c);
        }
    }
    None
}

/// Scans required OS runtimes, GPU upscalers, and good-to-have utilities for the active port.
pub fn inspect_features_hub(
    rt: RuntimeTarget,
    installed_dir: Option<&Path>,
    hw: &HardwareProfile,
) -> Vec<FeatureSpec> {
    let mut out = Vec::with_capacity(FeatureId::ALL.len());

    let vc_status = match detect_vcredist_x64() {
        Some(ver) => FeatureStatus::Ready(ver),
        None => FeatureStatus::Missing("Missing x64 runtime".into()),
    };
    out.push(FeatureSpec {
        id: FeatureId::VcRedistX64,
        category: FeatureCategory::RequiredRuntime,
        label: "VC++ Redistributable (x64)",
        detail: "Required C/C++ runtime (vcruntime140, msvcp140) for every port & trainer.",
        status: vc_status,
        action_label: "Install VC++",
        downloadable: true,
        external_url: Some(VCREDIST_X64_URL),
    });

    let d3d_status = installed_dir
        .and_then(|d| find_port_subdir_file(d, "D3D12", "D3D12Core.dll"))
        .map(|_| FeatureStatus::Ready("D3D12Core.dll present".into()))
        .unwrap_or_else(|| FeatureStatus::Missing("No D3D12Core.dll".into()));
    out.push(FeatureSpec {
        id: FeatureId::D3d12Agility,
        category: FeatureCategory::RequiredRuntime,
        label: "Direct3D 12 Agility SDK",
        detail: "Modern DX12 shader & ray tracing runtime shipped per port folder.",
        status: d3d_status,
        action_label: "Check Folder",
        downloadable: false,
        external_url: Some("https://devblogs.microsoft.com/directx/directx12agility/"),
    });

    let sdl_status = installed_dir
        .and_then(|d| {
            [d.join("SDL3.dll"), d.join("bin").join("SDL3.dll")]
                .into_iter()
                .find(|p| p.is_file())
        })
        .map(|_| FeatureStatus::Ready("SDL3.dll present".into()))
        .unwrap_or_else(|| FeatureStatus::Optional("Optional / bundled".into()));
    out.push(FeatureSpec {
        id: FeatureId::Sdl3Runtime,
        category: FeatureCategory::RequiredRuntime,
        label: "SDL3 Controller Runtime",
        detail: "Powers DualSense, Xbox & gyro HID input across VODKA / Tequila / LMB.",
        status: sdl_status,
        action_label: "Verify",
        downloadable: false,
        external_url: Some("https://github.com/libsdl-org/SDL/releases"),
    });

    let dlss5_status = if let Some(d) = installed_dir {
        if ops::is_dlss5_installed(d) {
            if ops::is_dlss5_update_required(d) {
                FeatureStatus::UpdateAvailable("v2.7.1 ready".into())
            } else {
                FeatureStatus::Ready("v2.7.1 verified".into())
            }
        } else if hw.is_nvidia {
            FeatureStatus::Missing("Not installed".into())
        } else {
            FeatureStatus::Optional("NVIDIA RTX".into())
        }
    } else {
        FeatureStatus::Optional("Select port".into())
    };
    out.push(FeatureSpec {
        id: FeatureId::Dlss5Neural,
        category: FeatureCategory::GpuUpscaler,
        label: "DLSS 5 Neural (v2.7.1)",
        detail: "SHA-256 verified NeuralScreen DLLs (perseval-BLR/NeuralScreen).",
        status: dlss5_status,
        action_label: "Download",
        downloadable: installed_dir.is_some(),
        external_url: Some("https://github.com/perseval-BLR/NeuralScreen/releases"),
    });

    let fsr_status = if let Some(d) = installed_dir {
        if ops::is_fsr_latest_installed(d) {
            FeatureStatus::Ready("SDK 2.4.0 / 4.1.2".into())
        } else if ops::is_fsr_update_required(d) {
            FeatureStatus::UpdateAvailable("Update to 4.1.2".into())
        } else {
            FeatureStatus::Missing("Not installed".into())
        }
    } else {
        FeatureStatus::Optional("Select port".into())
    };
    out.push(FeatureSpec {
        id: FeatureId::AmdFsr4,
        category: FeatureCategory::GpuUpscaler,
        label: "AMD FSR 4.1.2 + FG 4.0.2",
        detail: "Official MIT AMD-signed FidelityFX SDK v2.4.0 DLLs.",
        status: fsr_status,
        action_label: "Download",
        downloadable: installed_dir.is_some(),
        external_url: Some("https://github.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK/releases"),
    });

    let amdnr_status = if let Some(d) = installed_dir {
        let b = ops::detect_amd_nr_backend(d);
        if b.is_installed() {
            if ops::is_amdnr_update_required(d) {
                FeatureStatus::UpdateAvailable(b.display_name().to_owned())
            } else {
                FeatureStatus::Ready(b.display_name().to_owned())
            }
        } else {
            FeatureStatus::Optional("Optional".into())
        }
    } else {
        FeatureStatus::Optional("Select port".into())
    };
    out.push(FeatureSpec {
        id: FeatureId::AmdNrOptiScaler,
        category: FeatureCategory::GpuUpscaler,
        label: "AMDNR / OptiScaler",
        detail: "DLSS-to-FSR/XeSS bridge & AMD Neural Rendering launcher.",
        status: amdnr_status,
        action_label: "Get AMDNR",
        downloadable: installed_dir.is_some(),
        external_url: Some("https://github.com/3zwr1/AMD-NR---OptiScaler/releases"),
    });

    let xess_status = if let Some(d) = installed_dir {
        let mut found = 0usize;
        let mut verified = 0usize;
        for &(name, want_sha) in XESS2_VERIFIED_DLLS {
            if let Some(p) = find_port_subdir_file(d, "xess", name) {
                found += 1;
                if sha256_file(&p).is_ok_and(|h| h.eq_ignore_ascii_case(want_sha)) {
                    verified += 1;
                }
            }
        }
        if verified == XESS2_VERIFIED_DLLS.len() {
            FeatureStatus::Ready("XeSS 2 (3/3 SHA)".into())
        } else if found > 0 {
            FeatureStatus::Ready(format!("XeSS ({found}/3 DLLs)"))
        } else {
            FeatureStatus::Optional("Not bundled".into())
        }
    } else {
        FeatureStatus::Optional("Select port".into())
    };
    out.push(FeatureSpec {
        id: FeatureId::IntelXess2,
        category: FeatureCategory::GpuUpscaler,
        label: "Intel XeSS 2 / FG / LL",
        detail: "Checks libxess.dll, libxess_fg.dll & libxell.dll SHA-256 (Leila/AL pins).",
        status: xess_status,
        action_label: "Releases",
        downloadable: false,
        external_url: Some("https://github.com/intel/xess/releases"),
    });

    let sl_status = if let Some(d) = installed_dir {
        let dlls = [
            "sl.interposer.dll",
            "sl.common.dll",
            "sl.dlss_g.dll",
            "sl.pcl.dll",
            "sl.reflex.dll",
            "nvngx_dlssg.dll",
        ];
        let count = dlls
            .iter()
            .filter(|n| {
                find_port_subdir_file(d, "streamline", n).is_some()
                    || find_port_subdir_file(d, "dlss", n).is_some()
            })
            .count();
        if count == dlls.len() {
            FeatureStatus::Ready("6/6 DLLs ready".into())
        } else if count > 0 {
            FeatureStatus::UpdateAvailable(format!("{count}/6 DLLs"))
        } else if hw.is_nvidia {
            FeatureStatus::Missing("Not found".into())
        } else {
            FeatureStatus::Optional("NVIDIA only".into())
        }
    } else {
        FeatureStatus::Optional("Select port".into())
    };
    out.push(FeatureSpec {
        id: FeatureId::Streamline6Dll,
        category: FeatureCategory::GpuUpscaler,
        label: "NVIDIA Streamline (6-DLL)",
        detail: "Enables DLSS Frame Generation, Reflex & PCL latency pacing.",
        status: sl_status,
        action_label: "Releases",
        downloadable: false,
        external_url: Some("https://github.com/NVIDIA-RTX/Streamline/releases"),
    });

    let mfg_status = if let Some(d) = installed_dir {
        if find_port_subdir_file(d, "mfg", "MFGUnlocker.dll").is_some() {
            FeatureStatus::Ready("MFGUnlocker present".into())
        } else if hw.is_nvidia {
            FeatureStatus::Optional("Optional (2x-4x FG)".into())
        } else {
            FeatureStatus::Optional("NVIDIA RTX".into())
        }
    } else {
        FeatureStatus::Optional("Select port".into())
    };
    out.push(FeatureSpec {
        id: FeatureId::MfgUnlocker,
        category: FeatureCategory::GoodToHave,
        label: "Universal MFG-Unlocker",
        detail: "Multi-Frame Generation unlock plugin for RTX 20/30/40 series GPUs.",
        status: mfg_status,
        action_label: "Docs",
        downloadable: false,
        external_url: Some("https://github.com/recompdev/tequila/releases"),
    });

    let vise_status = if let Some(d) = installed_dir {
        let has_loader = d.join("dinput8.dll").is_file()
            || d.join("xinput1_4.dll").is_file()
            || d.join("mods").is_dir()
            || d.join("plugins").is_dir();
        if has_loader {
            FeatureStatus::Ready("Mods/ASI ready".into())
        } else {
            FeatureStatus::Optional("No mods/ folder".into())
        }
    } else {
        FeatureStatus::Optional("Select port".into())
    };
    out.push(FeatureSpec {
        id: FeatureId::ViseAsiLoader,
        category: FeatureCategory::GoodToHave,
        label: "VISE / ASI Mod Loader",
        detail: "Shows ASI/DLL mod loader readiness across mods/ and plugins/.",
        status: vise_status,
        action_label: "Open Folder",
        downloadable: false,
        external_url: None,
    });

    let nv_status = if !hw.is_nvidia {
        FeatureStatus::Optional("NVIDIA GPUs only".into())
    } else if rt == RuntimeTarget::Lmb && installed_dir.is_some_and(ops::is_lmb_moonshot) {
        FeatureStatus::Ready("Managed by launcher".into())
    } else if matches!(rt, RuntimeTarget::Bogdy | RuntimeTarget::Lmb) {
        FeatureStatus::UpdateAvailable("Recommended".into())
    } else {
        FeatureStatus::Ready("Optional boost".into())
    };
    out.push(FeatureSpec {
        id: FeatureId::NvShaderHeapProfile,
        category: FeatureCategory::GoodToHave,
        label: "NV Shader Heap Profile",
        detail: "Prevents DX12 shader heap OOM stalls on Bogdy / LMB / Tequila.",
        status: nv_status,
        action_label: "Apply Profile",
        downloadable: false,
        external_url: None,
    });

    let cache_status = if rt == RuntimeTarget::Cnf {
        if ops::cnf_local_appdata_dir().is_some_and(|d| {
            d.join("texture_cache").is_dir() || d.join("zlib_cache").is_dir()
        }) || installed_dir.is_some_and(|d| d.join("bin").join("pipelines.cache").is_file())
        {
            FeatureStatus::Ready("CNF cache active".into())
        } else {
            FeatureStatus::Optional("Builds on launch".into())
        }
    } else {
        installed_dir
            .map(|d| {
                let has_named_cache = d.join("cache").is_dir()
                    || d.join("bogdy-cache").is_dir()
                    || d.join("suspect-cache").is_dir()
                    || d.join("packs").is_dir();
                let has_versioned_cache = std::fs::read_dir(d).ok().is_some_and(|rd| {
                    rd.flatten().take(64).any(|e| {
                        e.path().is_dir()
                            && e.file_name()
                                .to_string_lossy()
                                .to_ascii_lowercase()
                                .starts_with("cache-")
                    })
                });
                if has_named_cache || has_versioned_cache {
                    FeatureStatus::Ready("Cache active".into())
                } else {
                    FeatureStatus::Optional("Builds on launch".into())
                }
            })
            .unwrap_or_else(|| FeatureStatus::Optional("Select port".into()))
    };
    out.push(FeatureSpec {
        id: FeatureId::DirectXShaderCache,
        category: FeatureCategory::GoodToHave,
        label: "DirectX / PSO Shader Cache",
        detail: "Reused across port updates to eliminate first-run shader stutter.",
        status: cache_status,
        action_label: "Open Folder",
        downloadable: false,
        external_url: None,
    });

    out
}

/// Runs the 1-click install/download/open action for a Runtimes & Features Hub row.
pub fn install_feature_action<F>(
    id: FeatureId,
    rt: RuntimeTarget,
    installed_dir: Option<&Path>,
    hw: &HardwareProfile,
    mut on_progress: F,
) -> Result<Vec<String>, String>
where
    F: FnMut(u64, u64, &str),
{
    match id {
        FeatureId::VcRedistX64 => {
            #[cfg(windows)]
            {
                let base = launcher_data_dir()
                    .ok_or_else(|| "Could not resolve %LOCALAPPDATA%\\M0ModMenu.".to_owned())?;
                let dst = base.join("downloads").join("VC_redist.x64.exe");
                let sz = port_winhttp::download_https_file(
                    VCREDIST_X64_URL,
                    &dst,
                    128 * 1024 * 1024,
                    &mut on_progress,
                )?;
                let mut magic = [0u8; 2];
                if let Ok(mut f) = std::fs::File::open(&dst) {
                    use std::io::Read;
                    let _ = f.read_exact(&mut magic);
                }
                if &magic != b"MZ" {
                    let _ = std::fs::remove_file(&dst);
                    return Err("Downloaded VC_redist.x64.exe failed PE header check.".into());
                }
                let _ = ops::launch_local_executable(&dst)?;
                Ok(vec![
                    format!(
                        "Downloaded official Microsoft VC_redist.x64.exe ({:.1} MB).",
                        sz as f64 / (1024.0 * 1024.0)
                    ),
                    "Launched Microsoft Visual C++ Redistributable installer — complete the prompt and restart if asked.".into(),
                ])
            }
            #[cfg(not(windows))]
            {
                let _ = &mut on_progress;
                Err("VC++ Redistributable installer is Windows-only.".into())
            }
        }
        FeatureId::Dlss5Neural => {
            let dir = installed_dir.ok_or_else(|| "Select a port folder first.".to_owned())?;
            ops::download_and_install_dlss5_runtime(dir, on_progress)
        }
        FeatureId::AmdFsr4 => {
            let dir = installed_dir.ok_or_else(|| "Select a port folder first.".to_owned())?;
            ops::download_and_install_fsr_runtime(dir, on_progress)
        }
        FeatureId::AmdNrOptiScaler => {
            let dir = installed_dir.ok_or_else(|| "Select a port folder first.".to_owned())?;
            ops::download_and_verify_amdnr_launcher(dir, false, on_progress)
        }
        FeatureId::IntelXess2
        | FeatureId::Streamline6Dll
        | FeatureId::MfgUnlocker
        | FeatureId::D3d12Agility
        | FeatureId::Sdl3Runtime => {
            let _ = &mut on_progress;
            let url = match id {
                FeatureId::IntelXess2 => "https://github.com/intel/xess/releases",
                FeatureId::Streamline6Dll => "https://github.com/NVIDIA-RTX/Streamline/releases",
                FeatureId::MfgUnlocker => "https://github.com/recompdev/tequila/releases",
                FeatureId::D3d12Agility => "https://devblogs.microsoft.com/directx/directx12agility/",
                _ => "https://github.com/libsdl-org/SDL/releases",
            };
            let _ = ops::open_url_in_browser(url);
            Ok(vec![format!("Opened official page: {url}")])
        }
        FeatureId::ViseAsiLoader | FeatureId::DirectXShaderCache => {
            let _ = &mut on_progress;
            let dir = installed_dir.ok_or_else(|| "Select a port folder first.".to_owned())?;
            let sub = if id == FeatureId::ViseAsiLoader {
                let m = dir.join("mods");
                if m.is_dir() { m } else { dir.to_path_buf() }
            } else if rt == RuntimeTarget::Cnf {
                ops::cnf_local_appdata_dir()
                    .filter(|d| d.is_dir())
                    .unwrap_or_else(|| dir.to_path_buf())
            } else if rt == RuntimeTarget::Lmb {
                let toml_txt = std::fs::read_to_string(dir.join("lmb.toml")).unwrap_or_default();
                let resolved = ops::resolve_lmb_cache_dir(dir, &toml_txt);
                if resolved.is_dir() {
                    resolved
                } else {
                    dir.to_path_buf()
                }
            } else {
                let named = [
                    dir.join("cache"),
                    dir.join("bogdy-cache"),
                    dir.join("suspect-cache"),
                    dir.join("packs"),
                ]
                .into_iter()
                .find(|p| p.is_dir());
                named
                    .or_else(|| {
                        std::fs::read_dir(dir).ok().and_then(|rd| {
                            rd.flatten()
                                .take(64)
                                .map(|e| e.path())
                                .find(|p| {
                                    p.is_dir()
                                        && p.file_name()
                                            .and_then(|n| n.to_str())
                                            .is_some_and(|n| {
                                                n.to_ascii_lowercase().starts_with("cache-")
                                            })
                                })
                        })
                    })
                    .unwrap_or_else(|| dir.to_path_buf())
            };
            let _ = ops::open_folder_in_explorer(&sub);
            Ok(vec![format!("Opened {} for {}.", sub.display(), rt.short_label())])
        }
        FeatureId::NvShaderHeapProfile => {
            let _ = &mut on_progress;
            if let Some(dir) = installed_dir {
                if rt == RuntimeTarget::Lmb {
                    return ops::run_lmb_nv_profile_fix(dir, hw).map(|m| vec![m]);
                }
                let cmd = dir.join("Setup-Tequila-NVProfile-RunAsAdmin.cmd");
                let fix = dir.join("Fix-NVIDIA-Profile-RunAsAdmin.cmd");
                if cmd.is_file() {
                    ops::launch_local_executable(&cmd)?;
                    return Ok(vec![format!("Launched {}", cmd.display())]);
                } else if fix.is_file() {
                    ops::launch_local_executable(&fix)?;
                    return Ok(vec![format!("Launched {}", fix.display())]);
                }
            }
            Err("No bundled NVIDIA profile helper script found in this port folder.".into())
        }
    }
}

/// Returns `true` when `rt` needs M0 installed or refreshed in `dir` before launching:
/// missing trainer DB (`M0ModMenu\trainer\rvas.json` or `names.json`), missing M0 DLL, or a stale
/// DLL whose bytes differ from the embedded `dxgi.dll` payload. Always returns `false` for
/// `RuntimeTarget::TrainerOnly`.
pub fn port_m0_needs_install_or_refresh(rt: RuntimeTarget, dir: &Path) -> bool {
    let port_dir = match rt {
        RuntimeTarget::TrainerOnly => return false,
        RuntimeTarget::Larp => ops::normalize_larp_dir(dir),
        RuntimeTarget::Vodka => ops::normalize_vodka_dir(dir),
        RuntimeTarget::Bogdy => ops::normalize_bogdy_dir(dir),
        RuntimeTarget::Lmb => ops::normalize_lmb_dir(dir),
        RuntimeTarget::Tequila => ops::normalize_tequila_dir(dir),
        RuntimeTarget::Suspect => ops::normalize_suspect_dir(dir),
        RuntimeTarget::Mandy => ops::normalize_mandy_dir(dir),
        RuntimeTarget::Leila => ops::normalize_leila_dir(dir),
        RuntimeTarget::Cnf => ops::normalize_cnf_dir(dir),
    }
    .unwrap_or_else(|| dir.to_path_buf());

    let trainer_dir = port_dir.join("M0ModMenu").join("trainer");
    if !trainer_dir.join("rvas.json").is_file() || !trainer_dir.join("names.json").is_file() {
        return true;
    }

    let mods_dll = port_dir.join("mods").join("M0ModMenu.dll");
    let current = match rt {
        RuntimeTarget::Larp => {
            ops::is_embedded_m0_dll_current(&port_dir.join("bin").join("dxgi.dll"))
                || ops::is_embedded_m0_dll_current(&mods_dll)
        }
        RuntimeTarget::Vodka => {
            let exe_dxgi = ops::vodka_exe_dir(&port_dir).join("dxgi.dll");
            ops::is_embedded_m0_dll_current(&exe_dxgi)
                || ops::is_embedded_m0_dll_current(&mods_dll)
        }
        RuntimeTarget::Bogdy | RuntimeTarget::Tequila | RuntimeTarget::Mandy => {
            ops::is_embedded_m0_dll_current(&port_dir.join("dxgi.dll"))
                || ops::is_embedded_m0_dll_current(&mods_dll)
        }
        RuntimeTarget::Suspect => {
            ops::is_embedded_m0_dll_current(&mods_dll)
                || ops::is_embedded_m0_dll_current(&port_dir.join("dxgi.dll"))
                || ops::is_embedded_m0_dll_current(&port_dir.join("classic").join("dxgi.dll"))
                || ops::is_embedded_m0_dll_current(&port_dir.join("native").join("dxgi.dll"))
        }
        RuntimeTarget::Lmb | RuntimeTarget::Leila => ops::is_embedded_m0_dll_current(&mods_dll),
        RuntimeTarget::Cnf => {
            ops::is_embedded_m0_dll_current(&port_dir.join("bin").join("dxgi.dll"))
                || ops::is_embedded_m0_dll_current(&port_dir.join("dxgi.dll"))
                || ops::is_embedded_m0_dll_current(&mods_dll)
        }
        RuntimeTarget::TrainerOnly => true,
    };
    !current
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn top5_presets_and_vram_estimator_adapt_across_vendors() {
        let mut nv_hw = HardwareProfile::detect_basic();
        nv_hw.is_nvidia = true;
        nv_hw.is_amd = false;
        nv_hw.is_intel = false;
        nv_hw.vram_mb = 16_384;
        nv_hw.display_w = 2560;
        nv_hw.display_h = 1440;
        nv_hw.display_hz = 240;

        let mut cfg = BoostConfig::for_hardware(&nv_hw);
        Top5Preset::TopNotchVisuals.apply_to_config(&mut cfg, &nv_hw);
        assert!(cfg.ultra_rt_visuals);
        assert!(cfg.vodka_ray_reconstruction);
        assert_eq!(cfg.upscaler_choice, UpscalerChoiceMode::Dlss);
        let est_ultra = estimate_vram_and_fps(&cfg, &nv_hw, RuntimeTarget::Larp);
        assert!(est_ultra.vram_high_gb > est_ultra.vram_low_gb);
        assert!(est_ultra.est_fps >= 30 && est_ultra.est_fps <= 240);

        // Switch to AMD Radeon RDNA 4
        let mut amd_hw = nv_hw.clone();
        amd_hw.is_nvidia = false;
        amd_hw.is_amd = true;
        let mut amd_cfg = BoostConfig::for_hardware(&amd_hw);
        Top5Preset::TopNotchVisuals.apply_to_config(&mut amd_cfg, &amd_hw);
        assert_eq!(amd_cfg.upscaler_choice, UpscalerChoiceMode::Fsr);
        assert_eq!(amd_cfg.fsr_fg_version, FsrFgVersionMode::V402);
        assert!(!setting_visible_for(
            SettingId::Dlss5Neural,
            RuntimeTarget::Bogdy,
            &amd_hw
        ));
        assert!(setting_visible_for(
            SettingId::FsrFgVersion,
            RuntimeTarget::Bogdy,
            &amd_hw
        ));

        // Intel Arc XeSS visibility
        let mut intel_hw = nv_hw.clone();
        intel_hw.is_nvidia = false;
        intel_hw.is_amd = false;
        intel_hw.is_intel = true;
        let intel_cfg = BoostConfig::for_hardware(&intel_hw);
        assert!(format_setting_value(SettingId::UpscalerEngine, &intel_cfg, &intel_hw, false)
            .contains("XeSS"));
    }

    #[test]
    fn legacy_migration_backup_and_rollback_roundtrip() {
        let tmp = std::env::temp_dir().join(format!("m0_uni_mig_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let fake_exe = tmp.join("M0-Vodka-Booster.exe");
        let payload = b"MZ-legacy-vodka-booster-M0ModMenuProxyMarker-test-payload";
        std::fs::write(&fake_exe, payload).unwrap();

        let mut art = LegacyArtifact {
            id: "test_1".into(),
            label: "M0-Vodka-Booster.exe".into(),
            path: fake_exe.clone(),
            is_dll: false,
            sha256_short: short_sha256(&fake_exe),
            m0_signed_marker: check_m0_marker(&fake_exe),
            status: LegacyStatus::Detected,
            note: "test".into(),
        };
        assert!(art.m0_signed_marker);
        let msg = migrate_legacy_artifact(&mut art).expect("migrate legacy exe");
        assert!(msg.contains("rollback backup verified"));
        assert_eq!(art.status, LegacyStatus::Migrated);
        assert!(!fake_exe.exists());

        let restored = rollback_legacy_migrations().expect("rollback");
        assert!(restored.iter().any(|l| l.contains("M0-Vodka-Booster.exe")));
        assert_eq!(std::fs::read(&fake_exe).unwrap(), payload);

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn uninstall_complete_launcher_cleans_mock_data_dir_and_preserves_test_exe() {
        let tmp = std::env::temp_dir().join(format!(
            "m0_uni_complete_uninstall_test_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&tmp);
        let mock_data = tmp.join("M0ModMenu");
        let mock_stage = mock_data.join("standalone");
        std::fs::create_dir_all(&mock_stage).unwrap();
        std::fs::write(mock_data.join("launcher_theme.txt"), "cyber").unwrap();
        std::fs::write(mock_stage.join("M0Config.ini"), "mod_menu_only=1\n").unwrap();

        let cur_exe = std::env::current_exe().expect("current test runner exe");
        assert!(cur_exe.is_file());

        let paths = UniversalPaths::default();
        let logs = uninstall_complete_launcher_inner(
            &paths,
            false,
            Some(&mock_data),
            Some(&mock_stage),
        )
        .expect("complete uninstall succeeds");

        assert!(!mock_stage.exists(), "mock standalone stage dir should be removed");
        assert!(!mock_data.exists(), "mock launcher data dir should be removed");
        assert!(
            logs.iter().any(|l| l.contains("Removed launcher data dir")),
            "logs should record data dir removal: {logs:?}"
        );
        assert!(
            cur_exe.is_file(),
            "test runner binary must never be touched during unit tests"
        );

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn all_settings_roundtrip_format_step_modified_and_reset() {
        let mut nv_hw = HardwareProfile::detect_basic();
        nv_hw.is_nvidia = true;
        nv_hw.is_amd = false;
        nv_hw.is_intel = false;
        nv_hw.vram_mb = 16_384;
        nv_hw.display_w = 2560;
        nv_hw.display_h = 1440;
        nv_hw.display_hz = 240;

        let mut amd_hw = nv_hw.clone();
        amd_hw.is_nvidia = false;
        amd_hw.is_amd = true;

        for spec in ALL_SETTINGS {
            let (rt, hw) = if setting_visible_for(spec.id, RuntimeTarget::Vodka, &nv_hw) {
                (RuntimeTarget::Vodka, &nv_hw)
            } else if setting_visible_for(spec.id, RuntimeTarget::Bogdy, &nv_hw) {
                (RuntimeTarget::Bogdy, &nv_hw)
            } else if setting_visible_for(spec.id, RuntimeTarget::Vodka, &amd_hw) {
                (RuntimeTarget::Vodka, &amd_hw)
            } else {
                (RuntimeTarget::Larp, &amd_hw)
            };

            assert!(
                setting_visible_for(spec.id, rt, hw),
                "setting {:?} should be visible for chosen test profile",
                spec.id
            );

            let defaults = BoostConfig::for_hardware(hw);
            let mut cfg = defaults.clone();
            let mut close_on_play = false;

            let initial_val = format_setting_value(spec.id, &cfg, hw, close_on_play);
            assert!(
                !initial_val.is_empty(),
                "initial formatted value for {:?} must be non-empty",
                spec.id
            );
            assert!(
                !is_setting_modified(spec.id, &cfg, &defaults, close_on_play),
                "setting {:?} should start unmodified",
                spec.id
            );

            step_setting(spec.id, 1, &mut cfg, hw, &mut close_on_play);
            let stepped_val = format_setting_value(spec.id, &cfg, hw, close_on_play);
            assert!(
                !stepped_val.is_empty(),
                "stepped formatted value for {:?} must be non-empty",
                spec.id
            );
            assert!(
                is_setting_modified(spec.id, &cfg, &defaults, close_on_play),
                "setting {:?} should report modified after step_setting (+1) (before={initial_val}, after={stepped_val})",
                spec.id
            );

            reset_single_setting(spec.id, &mut cfg, &defaults, &mut close_on_play);
            assert!(
                !is_setting_modified(spec.id, &cfg, &defaults, close_on_play),
                "setting {:?} should return to unmodified after reset_single_setting",
                spec.id
            );
        }

        // Verify admin_requirement_reason_unprivileged catches Program Files & NVIDIA Bogdy/LMB.
        let pf_paths = UniversalPaths {
            larp: Some(PathBuf::from(r"C:\Program Files\LarpCity")),
            ..UniversalPaths::default()
        };
        assert!(
            admin_requirement_reason_unprivileged(&pf_paths, &amd_hw, RuntimeTarget::Larp)
                .is_some()
        );
        let empty_paths = UniversalPaths::default();
        assert!(
            admin_requirement_reason_unprivileged(&empty_paths, &nv_hw, RuntimeTarget::Bogdy)
                .is_some()
        );
        assert!(
            admin_requirement_reason_unprivileged(&empty_paths, &nv_hw, RuntimeTarget::Lmb)
                .is_some()
        );
        assert!(
            admin_requirement_reason_unprivileged(&empty_paths, &amd_hw, RuntimeTarget::Larp)
                .is_none()
        );
    }

    #[test]
    fn gh_settings_preset_template_fallback_busy_guard_and_nondestructive_undo() {
        let tmp = std::env::temp_dir().join(format!("m0_gh_preset_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(tmp.join("bin")).unwrap();
        std::fs::create_dir_all(tmp.join("data").join("7952987A")).unwrap();

        // Template where `upscaler` only supports `off, dlss, fsr` (no `dlss-rr`),
        // `pom_quality` only supports `default, low, medium, high` (no `ultra`),
        // and `water_quality` supports `default, low, medium, high, ultra`.
        let template = "\
[picture]
; Values: off, dlss, fsr
upscaler = off
; Values: default, quality, balanced, performance, ultra performance
upscaler_mode = default
; Values: off, 2x, 3x, 4x
frame_generation = off
; Values: default, low, medium, high, ultra
global_illumination_quality = default
; Values: default, low, medium, high
pom_quality = default
; Values: default, low, medium, high, ultra
water_quality = high
; Values: default, 0.5, 0.75, 1, 1.5
lod_scale = 1
; Values: default, 0.5, 1, 1.5
grass_lod = 1
";
        std::fs::write(tmp.join("bin").join("settings-template.ini"), template).unwrap();

        // 4-core/8-thread non-X3D + 16 GB RAM triggers `limit_busy_rows = true`, RTX 4080 16 GB.
        let mut hw = HardwareProfile::detect_basic();
        hw.gpu_name = "NVIDIA GeForce RTX 4080".into();
        hw.is_nvidia = true;
        hw.is_amd = false;
        hw.is_intel = false;
        hw.vram_mb = 16_384;
        hw.logical_cpus = 8;
        hw.total_ram_mb = 16_384;
        hw.cpu_brand = "Intel Core i5-12400F".into();
        hw.display_w = 2560;
        hw.display_h = 1440;

        assert_eq!(GH_LIGHT.len(), 48);
        assert_eq!(GH_HIGH.len(), 48);
        assert_eq!(GH_MAX.len(), 48);
        assert_eq!(GH_BUSY.len(), 16);

        // 1. Apply Top-Notch (Max) — creates settings.ini from template, falls back unsupported
        // `pom_quality = ultra` -> `default` and `dlss-rr` -> `dlss`, holds BUSY keys at `default`.
        let msg1 = apply_gh_settings_preset(
            RuntimeTarget::Larp,
            &tmp,
            Top5Preset::TopNotchVisuals,
            &hw,
        )
        .expect("apply Max preset");
        assert!(msg1.contains("BUSY guard ON"), "expected BUSY guard note: {msg1}");
        assert!(can_undo_gh_preset(RuntimeTarget::Larp, &tmp));
        assert!(
            !tmp.join("options.ini").exists(),
            "preset writer must never create or touch options.ini"
        );

        let settings_path = tmp.join("data").join("7952987A").join("settings.ini");
        let lines1: Vec<String> = std::fs::read_to_string(&settings_path)
            .unwrap()
            .lines()
            .map(str::to_owned)
            .collect();
        assert_eq!(read_ini_key_value(&lines1, "global_illumination_quality").as_deref(), Some("ultra"));
        assert_eq!(read_ini_key_value(&lines1, "pom_quality").as_deref(), Some("default"));
        assert_eq!(read_ini_key_value(&lines1, "water_quality").as_deref(), Some("ultra"));
        assert_eq!(read_ini_key_value(&lines1, "upscaler").as_deref(), Some("dlss"));
        assert_eq!(read_ini_key_value(&lines1, "lod_scale").as_deref(), Some("default"));
        assert_eq!(read_ini_key_value(&lines1, "grass_lod").as_deref(), Some("default"));

        // 2. Immediately switch to MaxFps (Light) — consecutive switch must preserve original `before`
        // (`water_quality = high`, `lod_scale = 1`), and Light NEVER raises `grass_lod` back to `default`!
        apply_gh_settings_preset(RuntimeTarget::Larp, &tmp, Top5Preset::MaxFps, &hw)
            .expect("apply Light preset");
        let lines2: Vec<String> = std::fs::read_to_string(&settings_path)
            .unwrap()
            .lines()
            .map(str::to_owned)
            .collect();
        assert_eq!(read_ini_key_value(&lines2, "water_quality").as_deref(), Some("low"));
        assert_eq!(read_ini_key_value(&lines2, "lod_scale").as_deref(), Some("0.5"));
        // Synthetic template omits `0.25` from `grass_lod`, so template guard clamps to `0.5`.
        assert_eq!(read_ini_key_value(&lines2, "grass_lod").as_deref(), Some("0.5"));

        // 3. Simulate a manual F10 edit on `water_quality` (`low` -> `medium`).
        let mut edited = lines2.clone();
        upsert_settings_key(&mut edited, "water_quality", "medium", false);
        std::fs::write(&settings_path, format!("{}\n", edited.join("\n"))).unwrap();

        // 4. Undo preset — must restore untouched keys (`lod_scale` -> `1`, `global_illumination_quality` -> `default`)
        // while PRESERVING the manual F10 edit (`water_quality = medium`)!
        let undo_msg = undo_gh_settings_preset(RuntimeTarget::Larp, &tmp).expect("undo preset");
        assert!(undo_msg.contains("manual F10 edit(s) preserved"), "msg: {undo_msg}");
        assert!(!can_undo_gh_preset(RuntimeTarget::Larp, &tmp));

        let lines3: Vec<String> = std::fs::read_to_string(&settings_path)
            .unwrap()
            .lines()
            .map(str::to_owned)
            .collect();
        assert_eq!(
            read_ini_key_value(&lines3, "water_quality").as_deref(),
            Some("medium"),
            "manual F10 edit must be preserved on undo"
        );
        assert_eq!(
            read_ini_key_value(&lines3, "lod_scale").as_deref(),
            Some("1"),
            "original pre-preset lod_scale must be restored across consecutive preset switches"
        );
        assert_eq!(
            read_ini_key_value(&lines3, "global_illumination_quality").as_deref(),
            Some("default")
        );

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn gh_detection_and_vise_trainer_guard_roundtrip() {
        let tmp = std::env::temp_dir().join(format!("m0_gh_vise_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        assert!(!is_golden_hour_dir(&tmp));
        assert!(!is_gh_vise_trainer_enabled(&tmp));

        std::fs::write(tmp.join("golden-hour.json"), "{\"version\":\"0.6.8\"}").unwrap();
        assert!(is_golden_hour_dir(&tmp));

        std::fs::write(
            tmp.join("mods.ini"),
            "; Golden Hour mods\nother.mod = 1\ntrainer.vise_menu = 1\n",
        )
        .unwrap();
        assert!(is_gh_vise_trainer_enabled(&tmp));

        let off_msg = set_gh_vise_trainer_enabled(&tmp, false).expect("disable VISE");
        assert!(off_msg.contains("trainer.vise_menu = 0"));
        assert!(!is_gh_vise_trainer_enabled(&tmp));
        let txt = std::fs::read_to_string(tmp.join("mods.ini")).unwrap();
        assert!(txt.contains("other.mod = 1"), "unrelated mods.ini lines must stay intact");

        let on_msg = set_gh_vise_trainer_enabled(&tmp, true).expect("re-enable VISE");
        assert!(on_msg.contains("trainer.vise_menu = 1"));
        assert!(is_gh_vise_trainer_enabled(&tmp));

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn top5_presets_monotonic_fps_and_distinct_tier_upscaler_modes() {
        let mut hw = HardwareProfile::detect_basic();
        hw.gpu_name = "NVIDIA GeForce RTX 4080".into();
        hw.is_nvidia = true;
        hw.is_amd = false;
        hw.is_intel = false;
        hw.vram_mb = 16_384;
        hw.logical_cpus = 16;
        hw.total_ram_mb = 32_768;
        hw.cpu_brand = "AMD Ryzen 7 9800X3D".into();
        hw.display_w = 2560;
        hw.display_h = 1440;
        hw.display_hz = 240;

        let mut c_max_fps = BoostConfig::for_hardware(&hw);
        Top5Preset::MaxFps.apply_to_config(&mut c_max_fps, &hw);
        assert!(!c_max_fps.gh_rt_gi_ultra);
        assert!(!c_max_fps.gh_rr_raw);
        assert!(c_max_fps.gh_rr_coat);
        assert!(!c_max_fps.vodka_ray_reconstruction);
        assert_eq!(c_max_fps.vodka_draw_scale_pct, 75);
        assert_eq!(c_max_fps.vodka_crowd_density_pct, 75);
        assert_eq!(c_max_fps.vodka_traffic_density_pct, 75);
        assert_eq!(
            c_max_fps.f10_picture_target,
            F10PictureTarget::SeriesS1440Quality2xFg,
            "16GB 1440p high-Hz MaxFps must preserve 1440p target instead of forcing 1080p"
        );
        let mut hw_60 = hw.clone();
        hw_60.display_hz = 60;
        let mut c_max_fps_60 = BoostConfig::for_hardware(&hw_60);
        Top5Preset::MaxFps.apply_to_config(&mut c_max_fps_60, &hw_60);
        assert_eq!(
            c_max_fps_60.f10_picture_target,
            F10PictureTarget::SeriesS1440NoFg,
            "60 Hz MaxFps must keep Frame Gen OFF"
        );

        let mut c_perf = BoostConfig::for_hardware(&hw);
        Top5Preset::Performance.apply_to_config(&mut c_perf, &hw);
        assert!(!c_perf.gh_rt_gi_ultra);
        assert!(!c_perf.gh_rr_raw);
        assert_eq!(c_perf.vodka_draw_scale_pct, 85);

        let mut c_bal = BoostConfig::for_hardware(&hw);
        Top5Preset::Balanced.apply_to_config(&mut c_bal, &hw);
        assert_eq!(c_bal.vodka_draw_scale_pct, 100);

        let mut c_ultra = BoostConfig::for_hardware(&hw);
        Top5Preset::TopNotchVisuals.apply_to_config(&mut c_ultra, &hw);
        assert!(c_ultra.ultra_rt_visuals);
        assert!(c_ultra.gh_rr_raw);
        assert!(c_ultra.gh_rr_coat);
        assert!(c_ultra.gh_rt_gi_ultra);

        let e_max_fps = estimate_vram_and_fps(&c_max_fps, &hw, RuntimeTarget::Larp);
        let e_perf = estimate_vram_and_fps(&c_perf, &hw, RuntimeTarget::Larp);
        let e_bal = estimate_vram_and_fps(&c_bal, &hw, RuntimeTarget::Larp);
        let e_ultra = estimate_vram_and_fps(&c_ultra, &hw, RuntimeTarget::Larp);
        assert!(
            e_max_fps.est_fps > e_perf.est_fps
                && e_perf.est_fps > e_bal.est_fps
                && e_bal.est_fps > e_ultra.est_fps,
            "expected monotonic FPS MaxFps({}) > Perf({}) > Balanced({}) > TopNotch({})",
            e_max_fps.est_fps,
            e_perf.est_fps,
            e_bal.est_fps,
            e_ultra.est_fps
        );

        // Verify `apply_gh_settings_preset` writes distinct `upscaler_mode` for MaxFps vs TopNotchVisuals
        let tmp = std::env::temp_dir().join(format!(
            "m0_gh_tier_modes_test_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(tmp.join("bin")).unwrap();
        std::fs::create_dir_all(tmp.join("data").join("7952987A")).unwrap();
        let template = "\
[picture]
; Values: off, dlss, dlss-rr, fsr
upscaler = off
; Values: default, quality, balanced, performance, ultra performance
upscaler_mode = default
; Values: off, 2x, 3x, 4x
frame_generation = off
";
        std::fs::write(tmp.join("bin").join("settings-template.ini"), template).unwrap();

        let settings_path = tmp.join("data").join("7952987A").join("settings.ini");

        apply_gh_settings_preset(RuntimeTarget::Larp, &tmp, Top5Preset::MaxFps, &hw)
            .expect("apply MaxFps");
        let l_maxfps: Vec<String> = std::fs::read_to_string(&settings_path)
            .unwrap()
            .lines()
            .map(str::to_owned)
            .collect();
        let mode_maxfps = read_ini_key_value(&l_maxfps, "upscaler_mode").unwrap();
        let fg_maxfps = read_ini_key_value(&l_maxfps, "frame_generation").unwrap();
        assert_eq!(mode_maxfps, "performance");
        assert_eq!(fg_maxfps, "2x", "16GB RTX 4080 MaxFps should keep 2x FG for high-Hz smoothness");

        apply_gh_settings_preset(RuntimeTarget::Larp, &tmp, Top5Preset::TopNotchVisuals, &hw)
            .expect("apply TopNotchVisuals");
        let l_ultra: Vec<String> = std::fs::read_to_string(&settings_path)
            .unwrap()
            .lines()
            .map(str::to_owned)
            .collect();
        let mode_ultra = read_ini_key_value(&l_ultra, "upscaler_mode").unwrap();
        assert_ne!(
            mode_maxfps, mode_ultra,
            "MaxFps ({mode_maxfps}) and TopNotchVisuals ({mode_ultra}) must write distinct upscaler_mode"
        );

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn larp_v14_inline_values_alias_mapping_and_flat_vodka_downgrade() {
        // --- 1. Realistic Larp v1.4-rc.1 settings.ini (NO bin\settings-template.ini!) ---
        let tmp_larp = std::env::temp_dir().join(format!("m0_larp_v14_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp_larp);
        let larp_ini_path = tmp_larp.join("data").join("7952987A").join("settings.ini");
        std::fs::create_dir_all(larp_ini_path.parent().unwrap()).unwrap();
        let larp_v14_ini = "\
[picture]
; Values: default, off, dlss, fsr. Takes effect at once: the title makes its renderer's resources again. LARP_UPSCALER wins over it.
upscaler = dlss
; Values: default, quality, balanced, performance, ultra performance. Takes effect at once.
upscaler_mode = quality
; Values: default, off, 2x, 3x, 4x. Takes effect at once.
frame_generation = 2x
; Values: default, dlss, fsr. Takes effect at once.
frame_generator = dlss
; Values: default, off, on, boost. Takes effect at once.
reflex = boost
; Values: default, full, 1 level down, 2 levels down. Takes effect at once.
texture_detail = full

[untested]
; Values: default, low, medium, high, ultra. Takes effect at once.
global_illumination_quality = ultra
; Values: default, low, medium, high, ultra. Takes effect at once.
reflection_quality = ultra
; Values: default, low, medium, high, ultra. Takes effect at once.
bvh_quality = ultra
; Values: default, low, medium, high, ultra. Takes effect at once.
rt_directional_shadows = ultra
; Values: default, low, medium, high, ultra. Takes effect at once.
rt_local_shadows = high
; Values: default, off, on. Takes effect at once.
rt_dynamic_shadows = off
; Values: default, 0, 1, 2, 3. Takes effect at once.
directional_screen_space_shadow_quality = 1
; Values: default, 0.25, 0.5, 0.75, 1, 1.5, 2, 4. Takes effect at once.
grass_lod = 1.5
; Values: default, 0.25, 0.5, 0.75, 1, 1.5, 2, 4. Takes effect at once.
object_detail_distance = 1.5
; Values: default, 0, 0.5, 1, 2, 4. Takes effect at once.
small_cull_threshold = 0
; Values: default, 1, 2, 5, 10, 20, 40. Takes effect at once.
texture_upgrades_a_frame = 20
; Values: default, low, medium, high, ultra. Takes effect at once.
people_texture_limit = ultra
; Values: default, off, on. Takes effect at once.
vrs_enabled = off
";
        std::fs::write(&larp_ini_path, larp_v14_ini).unwrap();

        // Ryzen 5 5600X (12 logical threads, non-X3D) + RTX 5060 Ti 16 GB @ 1440p
        let mut hw = HardwareProfile::detect_basic();
        hw.gpu_name = "NVIDIA GeForce RTX 5060 Ti".into();
        hw.is_nvidia = true;
        hw.is_amd = false;
        hw.is_intel = false;
        hw.vram_mb = 16_050;
        hw.logical_cpus = 12;
        hw.total_ram_mb = 32_688;
        hw.cpu_brand = "AMD Ryzen 5 5600X 6-Core Processor".into();
        hw.display_w = 2560;
        hw.display_h = 1440;
        hw.display_hz = 165;

        // Apply TopNotch first, then downgrade to MaxFps
        apply_gh_settings_preset(RuntimeTarget::Larp, &tmp_larp, Top5Preset::TopNotchVisuals, &hw)
            .expect("apply TopNotch on Larp v1.4");
        let after_ultra = std::fs::read_to_string(&larp_ini_path).unwrap();
        let u_lines: Vec<String> = after_ultra.lines().map(str::to_owned).collect();
        assert_eq!(
            read_ini_key_value(&u_lines, "upscaler").as_deref(),
            Some("dlss"),
            "Larp v1.4 without dlss-rr in Values must never write invalid dlss-rr!"
        );
        assert_eq!(read_ini_key_value(&u_lines, "vrs_enabled").as_deref(), Some("off"));

        apply_gh_settings_preset(RuntimeTarget::Larp, &tmp_larp, Top5Preset::MaxFps, &hw)
            .expect("apply MaxFps on Larp v1.4");
        let after_maxfps = std::fs::read_to_string(&larp_ini_path).unwrap();
        let m_lines: Vec<String> = after_maxfps.lines().map(str::to_owned).collect();
        assert_eq!(read_ini_key_value(&m_lines, "upscaler").as_deref(), Some("dlss"));
        assert_eq!(read_ini_key_value(&m_lines, "upscaler_mode").as_deref(), Some("performance"));
        assert_eq!(read_ini_key_value(&m_lines, "vrs_enabled").as_deref(), Some("off"));
        assert_eq!(read_ini_key_value(&m_lines, "texture_detail").as_deref(), Some("1 level down"));
        assert_eq!(read_ini_key_value(&m_lines, "global_illumination_quality").as_deref(), Some("medium"));
        assert_eq!(read_ini_key_value(&m_lines, "reflection_quality").as_deref(), Some("low"));
        assert_eq!(read_ini_key_value(&m_lines, "bvh_quality").as_deref(), Some("low"));
        assert_eq!(read_ini_key_value(&m_lines, "rt_directional_shadows").as_deref(), Some("low"));
        assert_eq!(read_ini_key_value(&m_lines, "rt_local_shadows").as_deref(), Some("low"));
        assert_eq!(read_ini_key_value(&m_lines, "rt_dynamic_shadows").as_deref(), Some("on"));
        assert_eq!(read_ini_key_value(&m_lines, "directional_screen_space_shadow_quality").as_deref(), Some("0"));
        // BUSY keys MUST stay light on MaxFps even on 6-core Ryzen 5600X!
        assert_eq!(read_ini_key_value(&m_lines, "object_detail_distance").as_deref(), Some("0.5"));
        assert_eq!(read_ini_key_value(&m_lines, "grass_lod").as_deref(), Some("0.25"));
        assert_eq!(read_ini_key_value(&m_lines, "small_cull_threshold").as_deref(), Some("4"));
        assert_eq!(read_ini_key_value(&m_lines, "texture_upgrades_a_frame").as_deref(), Some("5"));
        assert_eq!(read_ini_key_value(&m_lines, "people_texture_limit").as_deref(), Some("medium"));
        // Zero dead legacy duplicates written into [picture]!
        assert!(
            read_ini_key_value(&m_lines, "lod_scale").is_none(),
            "must map to object_detail_distance, not dump dead lod_scale"
        );
        assert!(
            read_ini_key_value(&m_lines, "max_tex_upgrades_per_frame").is_none(),
            "must map to texture_upgrades_a_frame, not dump dead max_tex_upgrades_per_frame"
        );
        let _ = std::fs::remove_dir_all(&tmp_larp);

        // --- 2. Flat VODKA settings.ini (no [picture] header) ---
        let tmp_vodka = std::env::temp_dir().join(format!("m0_vodka_flat_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp_vodka);
        let vodka_ini_path = tmp_vodka.join("data").join("7952987A").join("settings.ini");
        std::fs::create_dir_all(vodka_ini_path.parent().unwrap()).unwrap();
        let flat_vodka = "\
upscaler = dlss
upscaler_mode = quality
frame_generation = 2x
frame_generator = dlss
reflex = boost
texture_detail = full
ray_reconstruction = on
global_illumination_quality = ultra
reflection_quality = ultra
bvh_quality = ultra
rt_directional_shadows = ultra
rt_local_shadows = high
rt_dynamic_shadows = off
directional_screen_space_shadow_quality = 1
max_tex_upgrades_per_frame = 20
vrs_enabled = off
";
        std::fs::write(&vodka_ini_path, flat_vodka).unwrap();

        apply_gh_settings_preset(RuntimeTarget::Vodka, &tmp_vodka, Top5Preset::MaxFps, &hw)
            .expect("apply MaxFps on flat VODKA");
        let v_text = std::fs::read_to_string(&vodka_ini_path).unwrap();
        assert!(
            !v_text.contains("[picture]"),
            "flat VODKA settings.ini must not gain a bogus [picture] header"
        );
        let v_lines: Vec<String> = v_text.lines().map(str::to_owned).collect();
        assert_eq!(read_ini_key_value(&v_lines, "upscaler").as_deref(), Some("dlss"));
        assert_eq!(read_ini_key_value(&v_lines, "upscaler_mode").as_deref(), Some("performance"));
        assert_eq!(read_ini_key_value(&v_lines, "global_illumination_quality").as_deref(), Some("medium"));
        assert_eq!(read_ini_key_value(&v_lines, "reflection_quality").as_deref(), Some("low"));
        assert_eq!(read_ini_key_value(&v_lines, "bvh_quality").as_deref(), Some("low"));
        assert_eq!(read_ini_key_value(&v_lines, "vrs_enabled").as_deref(), Some("off"));
        assert_eq!(read_ini_key_value(&v_lines, "rt_dynamic_shadows").as_deref(), Some("on"));
        assert_eq!(read_ini_key_value(&v_lines, "directional_screen_space_shadow_quality").as_deref(), Some("0"));
        assert_eq!(read_ini_key_value(&v_lines, "texture_detail").as_deref(), Some("1 level down"));
        assert_eq!(read_ini_key_value(&v_lines, "ray_reconstruction").as_deref(), Some("off"));
        assert_eq!(read_ini_key_value(&v_lines, "draw_scale").as_deref(), Some("70%"));
        assert_eq!(read_ini_key_value(&v_lines, "crowd_density").as_deref(), Some("75%"));
        assert_eq!(read_ini_key_value(&v_lines, "traffic_density").as_deref(), Some("75%"));
        assert_eq!(read_ini_key_value(&v_lines, "rt_directional_shadows").as_deref(), Some("low"));
        assert_eq!(read_ini_key_value(&v_lines, "rt_local_shadows").as_deref(), Some("low"));
        assert_eq!(read_ini_key_value(&v_lines, "max_tex_upgrades_per_frame").as_deref(), Some("5"));

        // Performance must stay strictly between MaxFps (low/70%) and Balanced (default/100%).
        apply_gh_settings_preset(RuntimeTarget::Vodka, &tmp_vodka, Top5Preset::Performance, &hw)
            .expect("apply Performance on flat VODKA");
        let vp_lines: Vec<String> = std::fs::read_to_string(&vodka_ini_path)
            .unwrap()
            .lines()
            .map(str::to_owned)
            .collect();
        assert_eq!(read_ini_key_value(&vp_lines, "global_illumination_quality").as_deref(), Some("medium"));
        assert_eq!(read_ini_key_value(&vp_lines, "draw_scale").as_deref(), Some("80%"));
        assert_eq!(read_ini_key_value(&vp_lines, "upscaler_mode").as_deref(), Some("balanced"));
        assert_eq!(read_ini_key_value(&vp_lines, "ray_reconstruction").as_deref(), Some("off"));

        // Entry-level GPU (RTX 3060, advisor tier = Light): Balanced must NOT downgrade below Performance!
        let mut hw_3060 = hw.clone();
        hw_3060.gpu_name = "NVIDIA GeForce RTX 3060".into();
        hw_3060.vram_mb = 12_288;
        apply_gh_settings_preset(RuntimeTarget::Vodka, &tmp_vodka, Top5Preset::Balanced, &hw_3060)
            .expect("apply Balanced on RTX 3060");
        let vb_lines: Vec<String> = std::fs::read_to_string(&vodka_ini_path)
            .unwrap()
            .lines()
            .map(str::to_owned)
            .collect();
        assert_eq!(read_ini_key_value(&vb_lines, "global_illumination_quality").as_deref(), Some("default"));
        assert_eq!(read_ini_key_value(&vb_lines, "draw_scale").as_deref(), Some("default"));

        // AMD RX 9000 (RDNA 4) TopNotch must keep `rt_local_shadows = low`.
        let mut hw_rx9 = hw.clone();
        hw_rx9.gpu_name = "AMD Radeon RX 9070 XT".into();
        hw_rx9.is_nvidia = false;
        hw_rx9.is_amd = true;
        apply_gh_settings_preset(RuntimeTarget::Vodka, &tmp_vodka, Top5Preset::TopNotchVisuals, &hw_rx9)
            .expect("apply TopNotch on RX 9070 XT");
        let vr_lines: Vec<String> = std::fs::read_to_string(&vodka_ini_path)
            .unwrap()
            .lines()
            .map(str::to_owned)
            .collect();
        assert_eq!(read_ini_key_value(&vr_lines, "rt_local_shadows").as_deref(), Some("low"));
        let _ = std::fs::remove_dir_all(&tmp_vodka);
    }

    #[test]
    fn bogdy_v311_engine_detection_and_schema_valid_preset_writes() {
        let tmp = std::env::temp_dir().join(format!("m0_bogdy_v311_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let v311_dir = tmp.join("v3.1.1");
        let ini_path = v311_dir.join("data").join("7952987A").join("settings.ini");
        std::fs::create_dir_all(ini_path.parent().unwrap()).unwrap();

        std::fs::write(
            tmp.join("config.json"),
            r#"{"selected":"v3.1.1","previous_engine":"v2.5.0"}"#,
        )
        .unwrap();
        std::fs::write(
            v311_dir.join("build-info.json"),
            r#"{"commit":"0c2129b6","profile":"amd","cpuTarget":"x86-64-v3"}"#,
        )
        .unwrap();

        let (ver, amd_only) = detect_bogdy_engine_info(&v311_dir);
        assert_eq!(ver, "v3.1.1");
        assert!(amd_only, "v3.1.1 with profile=amd must report amd_only=true");

        let bogdy_ini = "\
[picture]
; Values: default, series-s, series-x. Takes effect at the next start.
picture_mode = default
; Values: default, off, fsr. Takes effect at once.
upscaler = fsr
; Values: default, native, ultra quality, high quality, quality, balanced, performance, ultra performance. Takes effect at once.
upscaler_mode = quality
; Values: default, off, 2x, 3x, 4x. Takes effect at once.
frame_generation = 2x
; Values: default, fsr, xess, bogdy. Takes effect at once.
frame_generator = fsr
; Values: default, off, lite, full. Takes effect at once.
ray_tracing = full
; Values: default, full, 1 level down, 2 levels down. Takes effect at once.
texture_detail = full
; Values: default, off, on. Takes effect at once.
ray_reconstruction = on

[untested]
; Values: default, low, medium, high, ultra. Takes effect at once.
global_illumination_quality = ultra
; Values: default, off, on. Takes effect at once.
rt_dynamic_shadows = off
; Values: default, 0, 1, 2, 3. Takes effect at once.
directional_screen_space_shadow_quality = 1
; Values: default, off, on. Takes effect at once.
vrs_enabled = off
";
        std::fs::write(&ini_path, bogdy_ini).unwrap();

        let mut nv_hw = HardwareProfile::detect_basic();
        nv_hw.gpu_name = "NVIDIA GeForce RTX 5060 Ti".into();
        nv_hw.is_nvidia = true;
        nv_hw.is_amd = false;
        nv_hw.vram_mb = 16_050;
        nv_hw.display_w = 2560;
        nv_hw.display_h = 1440;

        apply_gh_settings_preset(RuntimeTarget::Bogdy, &v311_dir, Top5Preset::TopNotchVisuals, &nv_hw)
            .expect("apply TopNotch on Bogdy v3.1.1");
        let l_ultra: Vec<String> = std::fs::read_to_string(&ini_path)
            .unwrap()
            .lines()
            .map(str::to_owned)
            .collect();
        assert_eq!(read_ini_key_value(&l_ultra, "ray_tracing").as_deref(), Some("full"));
        assert_eq!(read_ini_key_value(&l_ultra, "upscaler").as_deref(), Some("fsr"));
        assert_eq!(read_ini_key_value(&l_ultra, "frame_generator").as_deref(), Some("fsr"));
        assert_eq!(read_ini_key_value(&l_ultra, "ray_reconstruction").as_deref(), Some("off"));

        apply_gh_settings_preset(RuntimeTarget::Bogdy, &v311_dir, Top5Preset::MaxFps, &nv_hw)
            .expect("apply MaxFps on Bogdy v3.1.1");
        let l_fast: Vec<String> = std::fs::read_to_string(&ini_path)
            .unwrap()
            .lines()
            .map(str::to_owned)
            .collect();
        assert_eq!(read_ini_key_value(&l_fast, "ray_tracing").as_deref(), Some("lite"));
        assert_eq!(read_ini_key_value(&l_fast, "upscaler").as_deref(), Some("fsr"));
        assert_eq!(read_ini_key_value(&l_fast, "frame_generator").as_deref(), Some("fsr"));
        assert_eq!(read_ini_key_value(&l_fast, "upscaler_mode").as_deref(), Some("performance"));
        assert_eq!(read_ini_key_value(&l_fast, "picture_mode").as_deref(), Some("series-s"));
        assert_eq!(read_ini_key_value(&l_fast, "vrs_enabled").as_deref(), Some("off"));
        assert_eq!(read_ini_key_value(&l_fast, "rt_dynamic_shadows").as_deref(), Some("on"));
        assert_eq!(read_ini_key_value(&l_fast, "directional_screen_space_shadow_quality").as_deref(), Some("0"));

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn reset_to_stock_zero_intervention_restores_all_ports_cleanly() {
        let tmp = std::env::temp_dir().join(format!("m0_reset_stock_r9_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);

        let mut hw = HardwareProfile::detect_basic();
        hw.gpu_name = "NVIDIA GeForce RTX 5060 Ti".into();
        hw.is_nvidia = true;
        hw.is_amd = false;
        hw.vram_mb = 16_050;
        hw.display_w = 2560;
        hw.display_h = 1440;
        hw.display_hz = 165;

        // 1. Larp: preset + undo + options.ini + unrelated user setting preserved
        let larp = tmp.join("Larp");
        std::fs::create_dir_all(larp.join("bin")).unwrap();
        std::fs::create_dir_all(larp.join("data").join("7952987A")).unwrap();
        std::fs::write(larp.join("bin").join("larp.exe"), b"MZ").unwrap();
        let larp_ini = larp.join("data").join("7952987A").join("settings.ini");
        std::fs::write(
            &larp_ini,
            "[picture]\nupscaler = dlss\nupscaler_mode = quality\nframe_generation = 2x\nlanguage = en\n[untested]\nglobal_illumination_quality = ultra\n",
        )
        .unwrap();
        std::fs::write(larp.join("options.ini"), "pipeline_wait_ms = 8\nalias_share = 0\n").unwrap();
        apply_gh_settings_preset(RuntimeTarget::Larp, &larp, Top5Preset::MaxFps, &hw).unwrap();
        assert!(can_undo_gh_preset(RuntimeTarget::Larp, &larp));

        let mut cfg = BoostConfig::for_hardware(&hw);
        cfg.trainer_vk = 0x71; // safe hotkey F2 preserved across Stock reset
        cfg.language = m0_mod_menu::config::Language::Turkish;
        cfg.ultra_rt_visuals = true;
        let log = reset_to_stock_zero_intervention(RuntimeTarget::Larp, Some(&larp), &mut cfg, &hw)
            .expect("reset Larp to stock");
        assert!(!log.is_empty());
        assert!(cfg.is_stock_clean());
        assert!(!cfg.inject_enabled);
        assert_eq!(cfg.trainer_vk, 0x71, "hotkeys must persist across Stock reset");
        assert_eq!(cfg.language, m0_mod_menu::config::Language::Turkish);
        assert!(!can_undo_gh_preset(RuntimeTarget::Larp, &larp));
        let larp_after = std::fs::read_to_string(&larp_ini).unwrap();
        assert!(larp_after.contains("language = en"), "non-graphics keys must stay untouched");
        assert!(larp_after.contains("global_illumination_quality = default"), "{larp_after}");
        assert!(larp_after.contains("upscaler = default"), "{larp_after}");
        let saved_larp_cfg = BoostConfig::load(&larp.join("M0ModMenu"), &hw);
        assert!(saved_larp_cfg.is_stock_clean());
        let opt_after = std::fs::read_to_string(larp.join("options.ini")).unwrap();
        assert!(opt_after.contains("pipeline_wait_ms = default"), "{opt_after}");

        // 2. Bogdy: restores ENV_AMD.ps1 from ENV_AMD.ps1.orig.bak + resets settings.ini
        let bogdy = tmp.join("Bogdy");
        std::fs::create_dir_all(bogdy.join("scripts")).unwrap();
        std::fs::create_dir_all(bogdy.join("data").join("7952987A")).unwrap();
        std::fs::write(bogdy.join("victory-amd.exe"), b"MZ").unwrap();
        std::fs::write(bogdy.join("scripts").join("ENV_AMD.ps1.orig.bak"), "# stock ENV_AMD").unwrap();
        std::fs::write(bogdy.join("scripts").join("ENV_AMD.ps1"), "# M0 patched ENV_AMD").unwrap();
        std::fs::write(
            bogdy.join("data").join("7952987A").join("settings.ini"),
            "[picture]\nupscaler = dlss\nray_tracing = full\n[untested]\nreflection_quality = ultra\n",
        )
        .unwrap();
        let mut b_cfg = BoostConfig::for_hardware(&hw);
        reset_to_stock_zero_intervention(RuntimeTarget::Bogdy, Some(&bogdy), &mut b_cfg, &hw)
            .expect("reset Bogdy to stock");
        assert_eq!(
            std::fs::read_to_string(bogdy.join("scripts").join("ENV_AMD.ps1")).unwrap(),
            "# stock ENV_AMD"
        );
        let b_ini_after =
            std::fs::read_to_string(bogdy.join("data").join("7952987A").join("settings.ini"))
                .unwrap();
        assert!(b_ini_after.contains("ray_tracing = default"), "{b_ini_after}");
        assert!(b_ini_after.contains("reflection_quality = default"), "{b_ini_after}");

        // 3. LMB: strips [raw_block] overrides and keeps game_dir + [overrides]
        let lmb = tmp.join("LMB");
        std::fs::create_dir_all(lmb.join("bin")).unwrap();
        std::fs::write(lmb.join("larp-launcher.exe"), b"MZ").unwrap();
        std::fs::write(lmb.join("bin").join("larp.exe"), b"MZ").unwrap();
        std::fs::write(
            lmb.join("lmb.toml"),
            "[meta]\nschema_version = 1\ngame_dir = 'D:\\Games\\GTA6'\nprofile = \"high_end_pc\"\n\n[graphics]\nrt_ultra = \"crisp\"\nrr_raw = true\nfg_multiplier = \"3x\"\n\n[raw_block]\nbvh_quality = \"ultra+\"\n\n[overrides]\nUSER_KEEP = \"1\"\n",
        )
        .unwrap();
        let mut lmb_cfg = BoostConfig::for_hardware(&hw);
        reset_to_stock_zero_intervention(RuntimeTarget::Lmb, Some(&lmb), &mut lmb_cfg, &hw)
            .expect("reset LMB to stock");
        let lmb_after = std::fs::read_to_string(lmb.join("lmb.toml")).unwrap();
        assert!(!lmb_after.contains("[raw_block]"), "{lmb_after}");
        assert!(!lmb_after.contains("bvh_quality"), "{lmb_after}");
        assert!(lmb_after.contains("USER_KEEP = \"1\""), "{lmb_after}");
        assert!(lmb_after.contains("game_dir = 'D:\\Games\\GTA6'"), "{lmb_after}");
        assert!(lmb_after.contains("rr_raw = false"), "{lmb_after}");
        assert!(lmb_after.contains("fg_multiplier = \"off\""), "{lmb_after}");

        // 4. Direct launch env helpers emit ZERO M0 graphics vars under StockClean
        assert!(
            !ops::vodka_direct_launch_env(&larp, &larp, "{\"launch\":{\"rt\":\"hardware\"}}", &hw)
                .iter()
                .any(|(k, _)| *k == "LARP_RT" || *k == "LARP_DISPLAY_MODE" || *k == "LARP_DLSS_PRESET")
        );
        assert!(
            !ops::bogdy_nvidia_direct_launch_env(&bogdy, &hw)
                .iter()
                .any(|(k, _)| *k == "BOGDY_RT" || *k == "BOGDY_GPU_VENDOR" || *k == "BOGDY_STREAMLINE_DIR")
        );

        // 5. Tequila v1.0.1-rc2 `full_reflections` / `beer_rr` preset sync + reset
        let teq = tmp.join("Tequila");
        std::fs::create_dir_all(teq.join("data").join("7952987A")).unwrap();
        std::fs::write(teq.join("tequila.exe"), b"MZ").unwrap();
        let teq_ini = teq.join("data").join("7952987A").join("settings.ini");
        std::fs::write(
            &teq_ini,
            "[picture]\n; Values: default, off, on\nfull_reflections = default\n; Values: default, off, on\nbeer_rr = default\n; Values: default, off, on, force on\nray_reconstruction = default\n[untested]\nrt_local_shadows = high\n",
        )
        .unwrap();
        apply_gh_settings_preset(RuntimeTarget::Larp, &teq, Top5Preset::TopNotchVisuals, &hw)
            .expect("apply TopNotch on Tequila");
        let teq_hi: Vec<String> = std::fs::read_to_string(&teq_ini)
            .unwrap()
            .lines()
            .map(str::to_owned)
            .collect();
        assert_eq!(read_ini_key_value(&teq_hi, "full_reflections").as_deref(), Some("on"));
        assert_eq!(read_ini_key_value(&teq_hi, "beer_rr").as_deref(), Some("on"));
        apply_gh_settings_preset(RuntimeTarget::Larp, &teq, Top5Preset::MaxFps, &hw)
            .expect("apply MaxFps on Tequila");
        let teq_lo: Vec<String> = std::fs::read_to_string(&teq_ini)
            .unwrap()
            .lines()
            .map(str::to_owned)
            .collect();
        assert_eq!(read_ini_key_value(&teq_lo, "full_reflections").as_deref(), Some("off"));
        assert_eq!(read_ini_key_value(&teq_lo, "beer_rr").as_deref(), Some("off"));
        let mut teq_cfg = BoostConfig::for_hardware(&hw);
        reset_to_stock_zero_intervention(RuntimeTarget::Larp, Some(&teq), &mut teq_cfg, &hw)
            .expect("reset Tequila to stock");
        let teq_reset: Vec<String> = std::fs::read_to_string(&teq_ini)
            .unwrap()
            .lines()
            .map(str::to_owned)
            .collect();
        assert_eq!(read_ini_key_value(&teq_reset, "full_reflections").as_deref(), Some("default"));
        assert_eq!(read_ini_key_value(&teq_reset, "beer_rr").as_deref(), Some("default"));

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn parse_github_and_forgejo_release_json_handles_assets_launcher_skip_and_prerelease() {
        let teq_json = r#"[
          {"tag_name":"v1.0.0","name":"Tequila v1.0.0","draft":false,"prerelease":false,
           "html_url":"https://github.com/recompdev/tequila/releases/tag/v1.0.0",
           "body":"Flagship release\nFixes frame pacing",
           "assets":[
             {"name":"SHA256SUMS.txt","size":85,"browser_download_url":"https://github.com/recompdev/tequila/releases/download/v1.0.0/SHA256SUMS.txt"},
             {"name":"tequila-win64.zip","size":75747711,"browser_download_url":"https://github.com/recompdev/tequila/releases/download/v1.0.0/tequila-win64.zip"}
           ]}
        ]"#;
        assert!(matches!(
            evaluate_port_releases_json(RuntimeTarget::Tequila, Some("v1.0.1-rc2"), teq_json),
            PortUpdateState::UpToDate { .. }
        ));
        assert!(matches!(
            evaluate_port_releases_json(RuntimeTarget::Tequila, Some("v0.8.2"), teq_json),
            PortUpdateState::UpdateAvailable { latest, asset_name, .. }
                if latest == "v1.0.0" && asset_name == "tequila-win64.zip"
        ));

        let vodka_cf_json = r#"[
          {"tag_name":"vodka-continued-1.1.3","name":"Vodka Continued 1.1.3","draft":false,"prerelease":false,
           "html_url":"https://codefloe.com/ClemEsBot1/vodka-continued/releases/tag/vodka-continued-1.1.3",
           "body":"Minor source release","assets":[]},
          {"tag_name":"vodka-continued-1.1.1","name":"Vodka Continued 1.1.1","draft":false,"prerelease":false,
           "html_url":"https://codefloe.com/ClemEsBot1/vodka-continued/releases/tag/vodka-continued-1.1.1",
           "body":"Windows binary build","assets":[
             {"name":"vodka-continued-win64.zip","size":26991184,"browser_download_url":"https://codefloe.com/ClemEsBot1/vodka-continued/releases/download/vodka-continued-1.1.1/vodka-continued-win64.zip"},
             {"name":"SHA256SUMS.txt","size":196,"browser_download_url":"https://codefloe.com/ClemEsBot1/vodka-continued/releases/download/vodka-continued-1.1.1/SHA256SUMS.txt"}
           ]}
        ]"#;
        assert!(matches!(
            evaluate_port_releases_json(RuntimeTarget::Vodka, Some("0.9.2"), vodka_cf_json),
            PortUpdateState::UpdateAvailable { latest, asset_name, sha256sums_url, .. }
                if latest == "vodka-continued-1.1.1"
                    && asset_name == "vodka-continued-win64.zip"
                    && sha256sums_url.is_some()
        ));

        let bogdy_json = r#"[
          {"tag_name":"launcher-v2.11.0","name":"Launcher 2.11.0","draft":false,"prerelease":false,
           "html_url":"https://git.gtahub.st/victory-bogdy/victory-bogdy/releases/tag/launcher-v2.11.0",
           "body":"Launcher","assets":[
             {"name":"VIctory-Bogdy-Launcher.exe","size":20774400,"browser_download_url":"https://git.gtahub.st/victory-bogdy/victory-bogdy/releases/download/launcher-v2.11.0/VIctory-Bogdy-Launcher.exe"}
           ]},
          {"tag_name":"v3.4.1","name":"VIctory Bogdy V3.4.1 (AMD)","draft":false,"prerelease":false,
           "html_url":"https://git.gtahub.st/victory-bogdy/victory-bogdy/releases/tag/v3.4.1",
           "body":"Fixes Radeon stability","assets":[
             {"name":"victory-bogdy-v3.4.1-windows-x64-x86-64-v3.zip.001","size":50331648,"browser_download_url":"https://git.gtahub.st/victory-bogdy/victory-bogdy/releases/download/v3.4.1/victory-bogdy-v3.4.1-windows-x64-x86-64-v3.zip.001"},
             {"name":"victory-amd.exe","size":44835328,"browser_download_url":"https://git.gtahub.st/victory-bogdy/victory-bogdy/releases/download/v3.4.1/victory-amd.exe"},
             {"name":"SHA256SUMS.txt","size":764,"browser_download_url":"https://git.gtahub.st/victory-bogdy/victory-bogdy/releases/download/v3.4.1/SHA256SUMS.txt"}
           ]}
        ]"#;
        assert!(matches!(
            evaluate_port_releases_json(RuntimeTarget::Bogdy, Some("v3.1.1"), bogdy_json),
            PortUpdateState::UpdateAvailable { latest, asset_name, .. }
                if latest == "v3.4.1" && asset_name == "victory-amd.exe"
        ));

        let evil_json = r#"[{"tag_name":"v9.9.9","draft":false,"prerelease":false,"html_url":"https://github.com/MandyFR/mandy/releases/tag/v9.9.9","body":"evil","assets":[{"name":"mandy-win64.zip","size":123,"browser_download_url":"https://evil.example.com/mandy-win64.zip"}]}]"#;
        assert!(matches!(
            evaluate_port_releases_json(RuntimeTarget::Mandy, Some("v2.2.0"), evil_json),
            PortUpdateState::NoAssetRelease { latest, .. } if latest == "v9.9.9"
        ));
    }

    #[test]
    fn port_version_compare_and_host_allowlist_enforce_safety() {
        use std::cmp::Ordering;
        assert_eq!(compare_port_versions("v1.0.1-rc2", "v1.0.0"), Ordering::Greater);
        assert_eq!(compare_port_versions("v1.0.0-rc1", "v1.0.0"), Ordering::Less);
        assert_eq!(compare_port_versions("v1.0.0-rc1", "v1.0.0-rc2"), Ordering::Less);
        assert_eq!(compare_port_versions("0.9.2", "vodka-continued-1.1.1"), Ordering::Less);
        assert_eq!(compare_port_versions("v3.1.1", "v3.4.1"), Ordering::Less);
        assert_eq!(compare_port_versions("v2.5.1", "v2.5.1"), Ordering::Equal);

        assert!(is_trusted_port_https_url("https://api.github.com/repos/recompdev/tequila/releases").is_ok());
        assert!(is_trusted_port_https_url("https://codefloe.com/api/v1/repos/ClemEsBot1/vodka-continued/releases").is_ok());
        assert!(is_trusted_port_https_url("https://git.gtahub.st/api/v1/repos/ClemEsBot1/vodka-continued/releases").is_ok());
        assert!(is_trusted_port_https_url("https://git.gtahub.pk/api/v1/repos/recklessfish/cnf-v2/releases").is_ok());
        assert!(is_trusted_port_https_url("https://victorybogdy.xyz/git/api/v1/repos/victory-bogdy/victory-bogdy/releases").is_ok());
        assert!(is_trusted_port_https_url("https://git.larpcity.xyz/larpcity/larp/releases").is_ok());
        assert!(is_trusted_port_https_url("https://download.visualstudio.microsoft.com/download/VC_redist.x64.exe").is_ok());
        assert!(is_trusted_port_https_url("http://github.com/recompdev/tequila/releases").is_err());
        assert!(is_trusted_port_https_url("https://americaslauncher.org/evil.zip").is_err());
        assert!(is_trusted_port_https_url("https://api.github.com@evil.com/x").is_err());
        assert!(is_trusted_port_https_url("https://github.com/a\nb").is_err());
    }

    #[test]
    fn port_zip_extraction_blocks_zip_slip_and_preserves_user_data() {
        let make_zip = |files: &[(&str, &[u8])]| -> Vec<u8> {
            let mut body = Vec::new();
            let mut cd = Vec::new();
            for &(name, data) in files {
                let offset = body.len() as u32;
                let crc = ops::crc32_ieee(data);
                let sz = data.len() as u32;
                body.extend_from_slice(b"PK\x03\x04");
                body.extend_from_slice(&20u16.to_le_bytes());
                body.extend_from_slice(&0u16.to_le_bytes());
                body.extend_from_slice(&0u16.to_le_bytes());
                body.extend_from_slice(&0u32.to_le_bytes());
                body.extend_from_slice(&crc.to_le_bytes());
                body.extend_from_slice(&sz.to_le_bytes());
                body.extend_from_slice(&sz.to_le_bytes());
                body.extend_from_slice(&(name.len() as u16).to_le_bytes());
                body.extend_from_slice(&0u16.to_le_bytes());
                body.extend_from_slice(name.as_bytes());
                body.extend_from_slice(data);

                cd.extend_from_slice(b"PK\x01\x02");
                cd.extend_from_slice(&20u16.to_le_bytes());
                cd.extend_from_slice(&20u16.to_le_bytes());
                cd.extend_from_slice(&0u16.to_le_bytes());
                cd.extend_from_slice(&0u16.to_le_bytes());
                cd.extend_from_slice(&0u32.to_le_bytes());
                cd.extend_from_slice(&crc.to_le_bytes());
                cd.extend_from_slice(&sz.to_le_bytes());
                cd.extend_from_slice(&sz.to_le_bytes());
                cd.extend_from_slice(&(name.len() as u16).to_le_bytes());
                cd.extend_from_slice(&0u16.to_le_bytes());
                cd.extend_from_slice(&0u16.to_le_bytes());
                cd.extend_from_slice(&0u16.to_le_bytes());
                cd.extend_from_slice(&0u16.to_le_bytes());
                cd.extend_from_slice(&0u32.to_le_bytes());
                cd.extend_from_slice(&offset.to_le_bytes());
                cd.extend_from_slice(name.as_bytes());
            }
            let cd_off = body.len() as u32;
            let cd_sz = cd.len() as u32;
            body.extend_from_slice(&cd);
            body.extend_from_slice(b"PK\x05\x06");
            body.extend_from_slice(&0u16.to_le_bytes());
            body.extend_from_slice(&0u16.to_le_bytes());
            body.extend_from_slice(&(files.len() as u16).to_le_bytes());
            body.extend_from_slice(&(files.len() as u16).to_le_bytes());
            body.extend_from_slice(&cd_sz.to_le_bytes());
            body.extend_from_slice(&cd_off.to_le_bytes());
            body.extend_from_slice(&0u16.to_le_bytes());
            body
        };

        let tmp = std::env::temp_dir().join(format!("m0_port_zip_r11_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let dst = tmp.join("port");
        std::fs::create_dir_all(dst.join("data")).unwrap();
        std::fs::write(dst.join("data").join("save.dat"), b"USER_SAVE").unwrap();
        std::fs::write(dst.join("settings.ini"), b"user=keep").unwrap();

        let good_zip = tmp.join("good.zip");
        std::fs::write(
            &good_zip,
            make_zip(&[
                ("tequila-win64/tequila.exe", b"MZ_NEW"),
                ("tequila-win64/data/save.dat", b"OVERWRITE"),
                ("tequila-win64/settings.ini", b"user=clobber"),
            ]),
        )
        .unwrap();
        let n = extract_port_update_zip_safe(&good_zip, &dst).expect("safe extract");
        assert_eq!(n, 1);
        assert_eq!(std::fs::read(dst.join("tequila.exe")).unwrap(), b"MZ_NEW");
        assert_eq!(std::fs::read(dst.join("data").join("save.dat")).unwrap(), b"USER_SAVE");
        assert_eq!(std::fs::read(dst.join("settings.ini")).unwrap(), b"user=keep");

        let slip_zip = tmp.join("slip.zip");
        std::fs::write(&slip_zip, make_zip(&[("../evil.exe", b"BAD")])).unwrap();
        assert!(extract_port_update_zip_safe(&slip_zip, &dst).is_err());

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn features_hub_and_new_port_targets_report_clean_state() {
        assert_eq!(RuntimeTarget::ALL.len(), 10);
        assert_eq!(PORT_COUNT, 9);
        assert_eq!(RuntimeTarget::Larp.port_index(), Some(0));
        assert_eq!(RuntimeTarget::Leila.port_index(), Some(7));
        assert_eq!(RuntimeTarget::Cnf.port_index(), Some(8));
        assert_eq!(RuntimeTarget::TrainerOnly.port_index(), None);
        assert_eq!(RuntimeTarget::from_cli("tequila"), Some(RuntimeTarget::Tequila));
        assert_eq!(RuntimeTarget::from_cli("suspect"), Some(RuntimeTarget::Suspect));
        assert_eq!(RuntimeTarget::from_cli("mandy"), Some(RuntimeTarget::Mandy));
        assert_eq!(RuntimeTarget::from_cli("leila"), Some(RuntimeTarget::Leila));
        assert_eq!(RuntimeTarget::from_cli("cnf"), Some(RuntimeTarget::Cnf));
        assert_eq!(RuntimeTarget::from_cli("cnf-v2"), Some(RuntimeTarget::Cnf));

        let hw = HardwareProfile::detect_basic();
        let specs = inspect_features_hub(RuntimeTarget::Tequila, None, &hw);
        assert_eq!(specs.len(), FeatureId::ALL.len());
        assert!(specs.iter().any(|s| s.id == FeatureId::VcRedistX64));
        assert!(specs.iter().any(|s| s.id == FeatureId::IntelXess2));
    }

    #[test]
    fn round13_default_install_dir_gtahub_vodka_and_429_detection() {
        let tmp = std::env::temp_dir().join(format!("m0_r13_ports_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let larp = tmp.join("Larp");
        std::fs::create_dir_all(&larp).unwrap();
        let paths = UniversalPaths {
            larp: Some(larp),
            ..UniversalPaths::default()
        };
        assert_eq!(default_port_install_dir(RuntimeTarget::Suspect, &paths), tmp.join("Suspect"));
        assert_eq!(default_port_install_dir(RuntimeTarget::Mandy, &paths), tmp.join("Mandy"));
        assert_eq!(default_port_install_dir(RuntimeTarget::Leila, &paths), tmp.join("Leila"));
        assert_eq!(default_port_install_dir(RuntimeTarget::Vodka, &paths), tmp.join("Vodka"));

        // VODKA Continued now uses official GTAHub mirror + lucia.st CDN (avoiding Codefloe HTTP 429).
        let v_repo = port_upstream_repo(RuntimeTarget::Vodka);
        assert!(v_repo.api_url.contains("git.gtahub.st"));
        assert!(is_trusted_port_https_url("https://git.gtahub.st/ClemEsBot1/vodka-continued/releases/download/vodka-continued-1.1.5/vodka-continued-win64.zip").is_ok());
        assert!(is_trusted_port_https_url("https://lucia.st/git/ClemEsBot1/vodka-continued/vodka-continued-1.1.3/24321/vodka-continued-win64.zip").is_ok());

        // HTTP 429 rate-limit helper catches both raw & friendly errors.
        assert!(is_port_rate_limited_error("codefloe.com returned HTTP 429"));
        assert!(is_port_rate_limited_error("codefloe.com is rate-limiting automated downloads (HTTP 429)"));
        assert!(!is_port_rate_limited_error("api.github.com returned HTTP 404"));

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn round15_port_m0_needs_install_or_refresh_detects_missing_stale_and_current() {
        let tmp = std::env::temp_dir().join(format!("m0_r15_auto_install_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let embedded = ops::embedded_dxgi_bytes();

        // TrainerOnly never needs port auto-install.
        assert!(!port_m0_needs_install_or_refresh(RuntimeTarget::TrainerOnly, &tmp));

        // Missing folder / files -> needs install.
        let lmb = tmp.join("LarpMoreBetter");
        std::fs::create_dir_all(lmb.join("mods")).unwrap();
        assert!(port_m0_needs_install_or_refresh(RuntimeTarget::Lmb, &lmb));

        // Current DLL present, trainer DB missing -> needs install.
        let lmb_dll = lmb.join("mods").join("M0ModMenu.dll");
        std::fs::write(&lmb_dll, embedded).unwrap();
        assert!(port_m0_needs_install_or_refresh(RuntimeTarget::Lmb, &lmb));

        // Trainer DB added, stale DLL -> needs refresh (same length & different length).
        let trainer = lmb.join("M0ModMenu").join("trainer");
        std::fs::create_dir_all(&trainer).unwrap();
        std::fs::write(trainer.join("rvas.json"), b"{}").unwrap();
        std::fs::write(trainer.join("names.json"), b"{}").unwrap();
        std::fs::write(&lmb_dll, b"OLD_STALE_DLL").unwrap();
        assert!(port_m0_needs_install_or_refresh(RuntimeTarget::Lmb, &lmb));
        let mut flipped = embedded.to_vec();
        flipped[0] ^= 0xFF;
        std::fs::write(&lmb_dll, &flipped).unwrap();
        assert!(port_m0_needs_install_or_refresh(RuntimeTarget::Lmb, &lmb));

        // Current embedded DLL + trainer DB -> up to date (false).
        std::fs::write(&lmb_dll, embedded).unwrap();
        assert!(!port_m0_needs_install_or_refresh(RuntimeTarget::Lmb, &lmb));

        // Larp accepts bin\dxgi.dll (and normalizes bin\ subpath when larp.exe exists).
        let larp = tmp.join("Larp");
        std::fs::create_dir_all(larp.join("bin")).unwrap();
        std::fs::create_dir_all(larp.join("M0ModMenu").join("trainer")).unwrap();
        std::fs::write(larp.join("bin").join("larp.exe"), b"MZ").unwrap();
        std::fs::write(larp.join("M0ModMenu").join("trainer").join("rvas.json"), b"{}").unwrap();
        std::fs::write(larp.join("M0ModMenu").join("trainer").join("names.json"), b"{}").unwrap();
        assert!(port_m0_needs_install_or_refresh(RuntimeTarget::Larp, &larp.join("bin")));
        std::fs::write(larp.join("bin").join("dxgi.dll"), embedded).unwrap();
        assert!(!port_m0_needs_install_or_refresh(RuntimeTarget::Larp, &larp.join("bin")));

        // Suspect accepts classic\dxgi.dll or mods\M0ModMenu.dll.
        let suspect = tmp.join("Suspect");
        std::fs::create_dir_all(suspect.join("classic")).unwrap();
        std::fs::create_dir_all(suspect.join("M0ModMenu").join("trainer")).unwrap();
        std::fs::write(suspect.join("M0ModMenu").join("trainer").join("rvas.json"), b"{}").unwrap();
        std::fs::write(suspect.join("M0ModMenu").join("trainer").join("names.json"), b"{}").unwrap();
        assert!(port_m0_needs_install_or_refresh(RuntimeTarget::Suspect, &suspect));
        std::fs::write(suspect.join("classic").join("dxgi.dll"), embedded).unwrap();
        assert!(!port_m0_needs_install_or_refresh(RuntimeTarget::Suspect, &suspect));

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn larpcity_forgejo_updater_selects_vendor_zip_and_reads_build_txt() {
        let repo = port_upstream_repo(RuntimeTarget::Larp);
        assert_eq!(repo.host_kind, RepoHostKind::Forgejo);
        assert_eq!(
            repo.api_url,
            "https://git.larpcity.xyz/api/v1/repos/larpcity/larp/releases?limit=10"
        );
        assert_eq!(
            repo.html_url,
            "https://git.larpcity.xyz/larpcity/larp/releases"
        );
        assert!(is_trusted_port_https_url(repo.api_url).is_ok());
        assert!(is_trusted_port_https_url(
            "https://git.larpcity.xyz/larpcity/larp/releases/download/v1.4.3/larp-v1.4.3-windows-FULL.zip"
        ).is_ok());

        let larp_json = r#"[
          {"tag_name":"v1.4.3","name":"LarpCity v1.4.3 - NVIDIA, AMD, Intel Arc and Linux","draft":false,"prerelease":false,
           "html_url":"https://git.gtahub.st/larpcity/larp/releases/tag/v1.4.3",
           "body":"Multi-vendor release",
           "assets":[
             {"name":"SHA256SUMS.txt","size":420,"browser_download_url":"https://git.gtahub.st/larpcity/larp/releases/download/v1.4.3/SHA256SUMS.txt"},
             {"name":"larp-v1.4.3-linux-linux-FULL.zip","size":200000000,"browser_download_url":"https://git.gtahub.st/larpcity/larp/releases/download/v1.4.3/larp-v1.4.3-linux-linux-FULL.zip"},
             {"name":"larp-v1.4.3-amd-windows-amd-FULL.zip","size":230000000,"browser_download_url":"https://git.gtahub.st/larpcity/larp/releases/download/v1.4.3/larp-v1.4.3-amd-windows-amd-FULL.zip"},
             {"name":"larp-v1.4.3-arc-windows-arc-FULL.zip","size":225000000,"browser_download_url":"https://git.gtahub.st/larpcity/larp/releases/download/v1.4.3/larp-v1.4.3-arc-windows-arc-FULL.zip"},
             {"name":"larp-v1.4.3-windows-FULL.zip","size":240062261,"browser_download_url":"https://git.gtahub.st/larpcity/larp/releases/download/v1.4.3/larp-v1.4.3-windows-FULL.zip"}
           ]}
        ]"#;

        assert!(matches!(
            evaluate_port_releases_json_for_vendor(RuntimeTarget::Larp, Some("v1.4-rc.1"), larp_json, PortGpuVendor::Nvidia),
            PortUpdateState::UpdateAvailable { latest, asset_name, sha256sums_url, .. }
                if latest == "v1.4.3" && asset_name == "larp-v1.4.3-windows-FULL.zip" && sha256sums_url.is_some()
        ));
        assert!(matches!(
            evaluate_port_releases_json_for_vendor(RuntimeTarget::Larp, Some("v1.4-rc.1"), larp_json, PortGpuVendor::Amd),
            PortUpdateState::UpdateAvailable { latest, asset_name, .. }
                if latest == "v1.4.3" && asset_name == "larp-v1.4.3-amd-windows-amd-FULL.zip"
        ));
        assert!(matches!(
            evaluate_port_releases_json_for_vendor(RuntimeTarget::Larp, Some("v1.4-rc.1"), larp_json, PortGpuVendor::Intel),
            PortUpdateState::UpdateAvailable { latest, asset_name, .. }
                if latest == "v1.4.3" && asset_name == "larp-v1.4.3-arc-windows-arc-FULL.zip"
        ));

        let tmp = std::env::temp_dir().join(format!("m0_larpcity_ver_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        std::fs::write(
            tmp.join("BUILD.txt"),
            "LarpCity v1.4-rc.1 - Windows NVIDIA (UPDATE) [Test]\n",
        )
        .unwrap();
        let local_ver = detect_local_port_version(RuntimeTarget::Larp, &tmp);
        assert_eq!(local_ver.as_deref(), Some("v1.4-rc.1"));
        assert_eq!(
            compare_port_versions(local_ver.as_deref().unwrap(), "v1.4.3"),
            std::cmp::Ordering::Less
        );
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn preserved_paths_and_moonshot_admin_and_refresh_future_proofing() {
        // User data & versioned shader caches must always be preserved during port updates.
        assert!(is_preserved_port_rel_path("packs/game.pak"));
        assert!(is_preserved_port_rel_path("cache-v08/pso.bin"));
        assert!(is_preserved_port_rel_path("cache-v09/pso.bin"));
        assert!(is_preserved_port_rel_path("cache-v10/pso.bin"));
        assert!(is_preserved_port_rel_path("screenshots/shot.png"));
        assert!(is_preserved_port_rel_path("suspect-cache/pso.bin"));
        assert!(is_preserved_port_rel_path("env.ini"));
        assert!(is_preserved_port_rel_path("lmb.toml"));
        // Runtime binaries & manifests must still update cleanly.
        assert!(!is_preserved_port_rel_path("tools/larp_runtime.dll"));
        assert!(!is_preserved_port_rel_path("larp-launcher.exe"));
        assert!(!is_preserved_port_rel_path("release-manifest.json"));

        let tmp = std::env::temp_dir().join(format!("m0_lmb_uni_fp_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);

        let moon = tmp.join("moonshot");
        std::fs::create_dir_all(moon.join("tools")).unwrap();
        std::fs::write(moon.join("larp-launcher.exe"), b"MZ").unwrap();
        std::fs::write(
            moon.join("release-manifest.json"),
            r#"{"package_format":"moonshot-v1","version":"0.9.1"}"#,
        )
        .unwrap();
        std::fs::write(moon.join("tools").join("larp_runtime.dll"), b"MZ").unwrap();

        let legacy = tmp.join("legacy");
        std::fs::create_dir_all(legacy.join("bin")).unwrap();
        std::fs::write(legacy.join("lmb.toml"), "[meta]\nprofile = \"ps5_pro\"\n").unwrap();
        std::fs::write(legacy.join("bin").join("larp.exe"), b"MZ").unwrap();

        let mut nv_hw = HardwareProfile::detect_basic();
        nv_hw.is_nvidia = true;

        let moon_paths = UniversalPaths {
            lmb: Some(moon.clone()),
            ..UniversalPaths::default()
        };
        assert!(
            admin_requirement_reason_unprivileged(&moon_paths, &nv_hw, RuntimeTarget::Lmb)
                .is_none()
        );
        let legacy_paths = UniversalPaths {
            lmb: Some(legacy.clone()),
            ..UniversalPaths::default()
        };
        assert!(
            admin_requirement_reason_unprivileged(&legacy_paths, &nv_hw, RuntimeTarget::Lmb)
                .is_some()
        );
        let empty_paths = UniversalPaths::default();
        assert!(
            admin_requirement_reason_unprivileged(&empty_paths, &nv_hw, RuntimeTarget::Lmb)
                .is_some()
        );

        // Fresh Moonshot dir needs install before install_m0_lmb, and does NOT need it after.
        assert!(port_m0_needs_install_or_refresh(RuntimeTarget::Lmb, &moon));
        ops::install_m0_lmb(
            &moon,
            &nv_hw,
            ops::HotkeySettings::default(),
            ops::PresetChoice::KeepCurrent,
        )
        .expect("install_m0_lmb moonshot");
        assert!(!port_m0_needs_install_or_refresh(RuntimeTarget::Lmb, &moon));

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn cnf_v2_forgejo_release_calver_and_7z_asset_selection() {
        let repo = port_upstream_repo(RuntimeTarget::Cnf);
        assert_eq!(repo.host_kind, RepoHostKind::Forgejo);
        assert_eq!(
            repo.api_url,
            "https://git.gtahub.pk/api/v1/repos/recklessfish/cnf-v2/releases?limit=10"
        );
        assert!(is_trusted_port_https_url(repo.api_url).is_ok());

        let cnf_json = r#"[
          {"tag_name":"v2027.01.01.10.14","name":"v2027.01.01.10.14","draft":false,"prerelease":false,
           "html_url":"https://git.gtahub.pk/recklessfish/cnf-v2/releases/tag/v2027.01.01.10.14",
           "body":"cnf D3D12 release",
           "assets":[
             {"name":"cnf-ee424ca0e9.7z","size":226021277,"browser_download_url":"https://git.gtahub.st/recklessfish/cnf-v2/releases/download/v2027.01.01.10.14/cnf-ee424ca0e9.7z"}
           ]}
        ]"#;
        assert_eq!(
            compare_port_versions("v2027.01.01.09.59", "v2027.01.01.10.14"),
            std::cmp::Ordering::Less
        );
        assert_eq!(
            compare_port_versions("v2027.01.01.10.14", "v2027.01.01.10.14"),
            std::cmp::Ordering::Equal
        );
        assert!(matches!(
            evaluate_port_releases_json(RuntimeTarget::Cnf, Some("v2026.12.31.23.00"), cnf_json),
            PortUpdateState::UpdateAvailable { latest, asset_name, .. }
                if latest == "v2027.01.01.10.14" && asset_name == "cnf-ee424ca0e9.7z"
        ));
    }

    #[test]
    fn dlss5_build_status_and_top_notch_opt_out_work_across_ports() {
        let mut nv = HardwareProfile::detect_basic();
        nv.is_nvidia = true;
        nv.is_amd = false;
        nv.is_intel = false;
        nv.vram_mb = 16_384;

        let mut cfg = BoostConfig::for_hardware(&nv);
        Top5Preset::TopNotchVisuals.apply_to_config(&mut cfg, &nv);
        assert!(cfg.ultra_rt_visuals);
        assert_eq!(
            build_dlss5_status(RuntimeTarget::Vodka, &cfg, &nv, false),
            BuildDlss5Status::Enabled
        );
        let vram_on = estimate_vram_and_fps(&cfg, &nv, RuntimeTarget::Vodka).vram_high_gb;

        // Turning DLSS 5 OFF while on Top-Notch keeps Ultra RT ON and lowers VRAM.
        let mut cp = false;
        step_setting(SettingId::Dlss5Neural, 1, &mut cfg, &nv, &mut cp);
        assert!(cfg.ultra_rt_visuals);
        assert!(cfg.dlss5_neural_opt_out);
        assert_eq!(
            build_dlss5_status(RuntimeTarget::Vodka, &cfg, &nv, false),
            BuildDlss5Status::Disabled
        );
        let vram_off = estimate_vram_and_fps(&cfg, &nv, RuntimeTarget::Vodka).vram_high_gb;
        assert!(vram_off < vram_on, "{vram_off} should be < {vram_on}");

        // Re-applying Top-Notch preserves the opt-out flag.
        Top5Preset::TopNotchVisuals.apply_to_config(&mut cfg, &nv);
        assert!(cfg.dlss5_neural_opt_out);
        assert_eq!(
            build_dlss5_status(RuntimeTarget::Vodka, &cfg, &nv, false),
            BuildDlss5Status::Disabled
        );

        // Ports without M0/Larp neural_rendering report UnsupportedBuild.
        assert_eq!(
            build_dlss5_status(RuntimeTarget::Cnf, &cfg, &nv, false),
            BuildDlss5Status::UnsupportedBuild
        );
        assert_eq!(
            build_dlss5_status(RuntimeTarget::Lmb, &cfg, &nv, false),
            BuildDlss5Status::UnsupportedBuild
        );
        assert_eq!(
            build_dlss5_status(RuntimeTarget::Leila, &cfg, &nv, false),
            BuildDlss5Status::UnsupportedBuild
        );
        assert_eq!(
            build_dlss5_status(RuntimeTarget::Bogdy, &cfg, &nv, true),
            BuildDlss5Status::UnsupportedBuild
        );
    }
}
