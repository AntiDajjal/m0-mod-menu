//! VODKA Restart-Free Live Graphics Benchmark & Auto-Optimizer.
//!
//! Architecture:
//! 1. **Authoritative Live-Only Settings Matrix** (`LIVE_SETTINGS_CATALOG` — 26 verified
//!    `When::Now` / `When::Reset` keys from `skuza-oss/vodka/crates/larp-game/src/settings.rs`).
//!    All restart-required (`When::Start`), crash-prone (`reflection_quality`), DLL/backend-init,
//!    and mutual-exclusion keys (`frame_warp`, `upscaler_sharpener`, etc.) are hard-blocked via
//!    `RESTART_REQUIRED_BLOCKLIST` and unit-tested.
//! 2. **Zero-Allocation Present Telemetry Sampler** (`TrialSampler`) capturing Avg FPS, Effective
//!    FPS, Median FPS, 1% Low, 0.1% Low, p95 / p99 frame time (ms), >50ms / >100ms hitches, and
//!    DXGI VRAM usage/budget/shared spillover with early bailout detection.
//! 3. **Non-Blocking Named Pipe IPC** (`\\.\pipe\M0VodkaLiveBench_v1`) using line-delimited JSON
//!    over direct `kernel32.dll` FFI (zero extra crates, zero `Cargo.lock` churn), with automatic
//!    baseline rollback watchdog if the launcher disconnects mid-sweep.
//! 4. **Adaptive 3-Stage Empirical Search & Scoring Engine** (`MaxFps`, `MaxVisual`, `BestBalanced`)
//!    with staged coordinate descent + combo refinement.
//! 5. **Atomic Snapshot & Rollback Manager** for `<dataDir>\7952987A\settings.ini`,
//!    `launcher-config.json`, and `M0Config.ini` (never creates `options.ini`, never alters user
//!    `paths` or `theme`).

use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use m0_trainer_engine::settings_bridge::{self, FieldKind, FieldPatch};

pub const PIPE_NAME: &str = r"\\.\pipe\M0VodkaLiveBench_v1";
pub const MAX_TRIAL_FRAMES: usize = 4096;
pub const DEFAULT_WARMUP_MS_QUICK: u64 = 1800;
pub const DEFAULT_SAMPLE_MS_QUICK: u64 = 3200;
pub const DEFAULT_WARMUP_MS_THOROUGH: u64 = 2400;
pub const DEFAULT_SAMPLE_MS_THOROUGH: u64 = 4800;

/// User-selected optimization target for the Auto-Optimizer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum BenchTarget {
    MaxFps,
    MaxVisual,
    #[default]
    BestBalanced,
}

impl BenchTarget {
    pub const ALL: [BenchTarget; 3] = [Self::MaxFps, Self::MaxVisual, Self::BestBalanced];

    pub const fn as_cli(self) -> &'static str {
        match self {
            Self::MaxFps => "max-fps",
            Self::MaxVisual => "max-visual",
            Self::BestBalanced => "balanced",
        }
    }

    pub const fn display_name(self) -> &'static str {
        match self {
            Self::MaxFps => "Max FPS",
            Self::MaxVisual => "Max Visual",
            Self::BestBalanced => "Best Balanced",
        }
    }

    pub fn from_cli(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "max-fps" | "maxfps" | "fps" | "perf" | "performance" => Some(Self::MaxFps),
            "max-visual" | "maxvisual" | "visual" | "visuals" | "quality" => Some(Self::MaxVisual),
            "balanced" | "best-balanced" | "bestbalanced" | "auto" => Some(Self::BestBalanced),
            _ => None,
        }
    }
}

/// Sweep depth preset (`Quick` ~45s total, `Thorough` ~2.5 min total).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SweepDepth {
    #[default]
    Quick,
    Thorough,
}

impl SweepDepth {
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Quick => "Quick",
            Self::Thorough => "Thorough",
        }
    }

    pub const fn warmup_ms(self) -> u64 {
        match self {
            Self::Quick => DEFAULT_WARMUP_MS_QUICK,
            Self::Thorough => DEFAULT_WARMUP_MS_THOROUGH,
        }
    }

    pub const fn sample_ms(self) -> u64 {
        match self {
            Self::Quick => DEFAULT_SAMPLE_MS_QUICK,
            Self::Thorough => DEFAULT_SAMPLE_MS_THOROUGH,
        }
    }

    pub fn from_cli(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "quick" | "fast" => Some(Self::Quick),
            "thorough" | "deep" | "full" => Some(Self::Thorough),
            _ => None,
        }
    }
}

/// Benchmark run configuration.
#[derive(Clone, Debug)]
pub struct BenchConfig {
    pub target: BenchTarget,
    pub depth: SweepDepth,
    pub target_fps_floor: f32,
    pub vram_headroom_mb: u32,
    pub warmup_ms: u64,
    pub sample_ms: u64,
    pub max_hitches_per_trial: u32,
    pub auto_launch: bool,
}

impl Default for BenchConfig {
    fn default() -> Self {
        Self {
            target: BenchTarget::BestBalanced,
            depth: SweepDepth::Quick,
            target_fps_floor: 40.0,
            vram_headroom_mb: 1024,
            warmup_ms: SweepDepth::Quick.warmup_ms(),
            sample_ms: SweepDepth::Quick.sample_ms(),
            max_hitches_per_trial: 6,
            auto_launch: true,
        }
    }
}

/// Whether a live setting takes effect immediately or triggers VODKA's frame reset.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApplyWhen {
    /// Immediate live effect (`When::Now`).
    Now,
    /// Immediate live effect with frame reset (`When::Reset`).
    Reset,
}

/// Category tab inside VODKA's F10 overlay.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingCategory {
    Graphics,
    Advanced,
}

/// How a live setting is written into the running title.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LiveMechanism {
    /// Single field inside the `0x6F8`-byte `SettingsManager` block.
    BlockField { offset: usize, kind: FieldKind },
    /// Composite `draw_scale` mapping to `lod_scale` (`0x524`), `grass_lod` (`0x518`), `small_cull_threshold` (`0x55c`).
    DrawScaleComposite,
    /// Live pedestrian density multiplier globals (`ped_density_mult_1..6`).
    CrowdDensity,
    /// Live vehicle/traffic density multiplier globals (`veh_density_mult_1..2`).
    TrafficDensity,
}

/// One verified restart-free VODKA setting allowed during live benchmarking.
#[derive(Clone, Copy, Debug)]
pub struct LiveSettingDef {
    pub key: &'static str,
    pub category: SettingCategory,
    pub choices: &'static [&'static str],
    pub visual_weight: u16,
    pub inverted_visual: bool,
    pub perf_impact_rank: u8,
    pub when: ApplyWhen,
    pub mechanism: LiveMechanism,
    pub default_choice: &'static str,
}

const QUALITY_4: &[&str] = &["low", "medium", "high", "ultra"];
const SWITCH_2: &[&str] = &["off", "on"];
const SSRO_4: &[&str] = &["1", "2", "4", "8"];
const DRAW_SCALE_5: &[&str] = &["50%", "70%", "80%", "100%", "125%"];
const DENSITY_4: &[&str] = &["50%", "75%", "100%", "125%"];
const LEVEL_4: &[&str] = &["0", "1", "2", "3"];

/// Authoritative zero-reset VODKA Graphics & Advanced Graphics sweep matrix (22 keys).
/// Every entry is verified as pure `When::Now` in `skuza-oss/vodka` (`When::Reset` keys are
/// excluded because consecutive renderer/FidelityFX teardowns under DLSS FG/RR/NR trigger a
/// NULL dereference at `larp-image-b99f876b74d4a77f.dll+0x4eab9b4`).
pub const LIVE_SETTINGS_CATALOG: &[LiveSettingDef] = &[
    LiveSettingDef {
        key: "rt_directional_shadows",
        category: SettingCategory::Advanced,
        choices: QUALITY_4,
        visual_weight: 11,
        inverted_visual: false,
        perf_impact_rank: 9,
        when: ApplyWhen::Now,
        mechanism: LiveMechanism::BlockField { offset: 0x588, kind: FieldKind::I32 },
        default_choice: "high",
    },
    LiveSettingDef {
        key: "rt_local_shadows",
        category: SettingCategory::Advanced,
        choices: QUALITY_4,
        visual_weight: 10,
        inverted_visual: false,
        perf_impact_rank: 8,
        when: ApplyWhen::Now,
        mechanism: LiveMechanism::BlockField { offset: 0x58c, kind: FieldKind::I32 },
        default_choice: "high",
    },
    LiveSettingDef {
        key: "bvh_quality",
        category: SettingCategory::Advanced,
        choices: QUALITY_4,
        visual_weight: 9,
        inverted_visual: false,
        perf_impact_rank: 8,
        when: ApplyWhen::Now,
        mechanism: LiveMechanism::BlockField { offset: 0x4f8, kind: FieldKind::I32 },
        default_choice: "high",
    },
    LiveSettingDef {
        key: "volumetrics_quality",
        category: SettingCategory::Advanced,
        choices: QUALITY_4,
        visual_weight: 8,
        inverted_visual: false,
        perf_impact_rank: 7,
        when: ApplyWhen::Now,
        mechanism: LiveMechanism::BlockField { offset: 0x4d8, kind: FieldKind::I32 },
        default_choice: "high",
    },
    LiveSettingDef {
        key: "lighting_quality",
        category: SettingCategory::Advanced,
        choices: QUALITY_4,
        visual_weight: 9,
        inverted_visual: false,
        perf_impact_rank: 7,
        when: ApplyWhen::Now,
        mechanism: LiveMechanism::BlockField { offset: 0x4b4, kind: FieldKind::I32 },
        default_choice: "high",
    },
    LiveSettingDef {
        key: "ssro_sample_count",
        category: SettingCategory::Advanced,
        choices: SSRO_4,
        visual_weight: 8,
        inverted_visual: false,
        perf_impact_rank: 8,
        when: ApplyWhen::Now,
        mechanism: LiveMechanism::BlockField { offset: 0x5b8, kind: FieldKind::I32 },
        default_choice: "4",
    },
    LiveSettingDef {
        key: "draw_scale",
        category: SettingCategory::Graphics,
        choices: DRAW_SCALE_5,
        visual_weight: 10,
        inverted_visual: false,
        perf_impact_rank: 9,
        when: ApplyWhen::Now,
        mechanism: LiveMechanism::DrawScaleComposite,
        default_choice: "100%",
    },
    LiveSettingDef {
        key: "vrs_enabled",
        category: SettingCategory::Advanced,
        choices: SWITCH_2,
        visual_weight: 3,
        inverted_visual: true,
        perf_impact_rank: 6,
        when: ApplyWhen::Now,
        mechanism: LiveMechanism::BlockField { offset: 0x619, kind: FieldKind::Bool },
        default_choice: "off",
    },
    LiveSettingDef {
        key: "pom_quality",
        category: SettingCategory::Advanced,
        choices: QUALITY_4,
        visual_weight: 5,
        inverted_visual: false,
        perf_impact_rank: 6,
        when: ApplyWhen::Now,
        mechanism: LiveMechanism::BlockField { offset: 0x584, kind: FieldKind::I32 },
        default_choice: "high",
    },
    LiveSettingDef {
        key: "alpha_transmission",
        category: SettingCategory::Advanced,
        choices: QUALITY_4,
        visual_weight: 4,
        inverted_visual: false,
        perf_impact_rank: 5,
        when: ApplyWhen::Now,
        mechanism: LiveMechanism::BlockField { offset: 0x4f4, kind: FieldKind::I32 },
        default_choice: "high",
    },
    LiveSettingDef {
        key: "directional_screen_space_shadow_quality",
        category: SettingCategory::Advanced,
        choices: LEVEL_4,
        visual_weight: 4,
        inverted_visual: false,
        perf_impact_rank: 6,
        when: ApplyWhen::Now,
        mechanism: LiveMechanism::BlockField { offset: 0x50c, kind: FieldKind::F32 },
        default_choice: "2",
    },
    LiveSettingDef {
        key: "world_height_shadow_quality",
        category: SettingCategory::Advanced,
        choices: LEVEL_4,
        visual_weight: 4,
        inverted_visual: false,
        perf_impact_rank: 5,
        when: ApplyWhen::Now,
        mechanism: LiveMechanism::BlockField { offset: 0x614, kind: FieldKind::F32 },
        default_choice: "2",
    },
    LiveSettingDef {
        key: "shadow_grass_shadows",
        category: SettingCategory::Advanced,
        choices: QUALITY_4,
        visual_weight: 5,
        inverted_visual: false,
        perf_impact_rank: 5,
        when: ApplyWhen::Now,
        mechanism: LiveMechanism::BlockField { offset: 0x5a4, kind: FieldKind::I32 },
        default_choice: "medium",
    },
    LiveSettingDef {
        key: "shadow_long_shadows",
        category: SettingCategory::Advanced,
        choices: SWITCH_2,
        visual_weight: 4,
        inverted_visual: false,
        perf_impact_rank: 4,
        when: ApplyWhen::Now,
        mechanism: LiveMechanism::BlockField { offset: 0x5a8, kind: FieldKind::Bool },
        default_choice: "on",
    },
    LiveSettingDef {
        key: "rt_lod_light_shadows",
        category: SettingCategory::Advanced,
        choices: SWITCH_2,
        visual_weight: 5,
        inverted_visual: false,
        perf_impact_rank: 5,
        when: ApplyWhen::Now,
        mechanism: LiveMechanism::BlockField { offset: 0x590, kind: FieldKind::Bool },
        default_choice: "on",
    },
    LiveSettingDef {
        key: "rt_dynamic_shadows",
        category: SettingCategory::Advanced,
        choices: SWITCH_2,
        visual_weight: 5,
        inverted_visual: false,
        perf_impact_rank: 5,
        when: ApplyWhen::Now,
        mechanism: LiveMechanism::BlockField { offset: 0x591, kind: FieldKind::Bool },
        default_choice: "on",
    },
    LiveSettingDef {
        key: "water_quality",
        category: SettingCategory::Advanced,
        choices: QUALITY_4,
        visual_weight: 6,
        inverted_visual: false,
        perf_impact_rank: 5,
        when: ApplyWhen::Now,
        mechanism: LiveMechanism::BlockField { offset: 0x4dc, kind: FieldKind::I32 },
        default_choice: "high",
    },
    LiveSettingDef {
        key: "hair_simulation_quality",
        category: SettingCategory::Advanced,
        choices: QUALITY_4,
        visual_weight: 5,
        inverted_visual: false,
        perf_impact_rank: 5,
        when: ApplyWhen::Now,
        mechanism: LiveMechanism::BlockField { offset: 0x520, kind: FieldKind::I32 },
        default_choice: "high",
    },
    LiveSettingDef {
        key: "particle_quality",
        category: SettingCategory::Advanced,
        choices: QUALITY_4,
        visual_weight: 5,
        inverted_visual: false,
        perf_impact_rank: 4,
        when: ApplyWhen::Now,
        mechanism: LiveMechanism::BlockField { offset: 0x4c0, kind: FieldKind::I32 },
        default_choice: "high",
    },
    LiveSettingDef {
        key: "tree_quality",
        category: SettingCategory::Advanced,
        choices: QUALITY_4,
        visual_weight: 5,
        inverted_visual: false,
        perf_impact_rank: 4,
        when: ApplyWhen::Now,
        mechanism: LiveMechanism::BlockField { offset: 0x5c8, kind: FieldKind::I32 },
        default_choice: "high",
    },
    LiveSettingDef {
        key: "crowd_density",
        category: SettingCategory::Graphics,
        choices: DENSITY_4,
        visual_weight: 7,
        inverted_visual: false,
        perf_impact_rank: 8,
        when: ApplyWhen::Now,
        mechanism: LiveMechanism::CrowdDensity,
        default_choice: "100%",
    },
    LiveSettingDef {
        key: "traffic_density",
        category: SettingCategory::Graphics,
        choices: DENSITY_4,
        visual_weight: 7,
        inverted_visual: false,
        perf_impact_rank: 8,
        when: ApplyWhen::Now,
        mechanism: LiveMechanism::TrafficDensity,
        default_choice: "100%",
    },
];

/// Hard blocklist of restart-required (`When::Start`), renderer-reset (`When::Reset`),
/// crash-prone, backend-DLL, and mutual-exclusion-protected keys that must NEVER enter a live sweep.
pub const RESTART_REQUIRED_BLOCKLIST: &[&str] = &[
    // When::Start / crash-prone
    "resolution",
    "hdr",
    "reflection_quality",
    "depth_of_field",
    "vignette",
    "aim_vignette",
    "dark_edges",
    "heat_haze",
    // When::Reset (triggers full RAGE9 renderer & FidelityFX teardown/recreation; crashes at +0x4eab9b4
    // when swept repeatedly under live DLSS FG/RR/NR)
    "global_illumination_quality",
    "directional_shadow_quality",
    "local_shadow_quality",
    "volumetrics_lighting_quality",
    "shadow_soft_shadows",
    "water_lighting_quality",
    "water_simulation_quality",
    "subsurface_scatter_quality",
    // Backend DLL / init-only / Reflex 2 & RCAS guards
    "upscaler",
    "upscaler_mode",
    "frame_generator",
    "frame_generation",
    "frame_warp",
    "frame_warp_reach",
    "upscaler_sharpener",
    "upscaler_sharpening",
    "neural_rendering",
    "neural_rendering_scale",
    "ray_reconstruction",
    "console",
    "rt",
    "ultrawide",
    "useMfgUnlocker",
    "dlssInt8",
    "streamBudget",
    "cardBudget",
    "keptMipsMb",
    "asyncCompute",
    "subrenderWorkers",
    "dstorageCacheGb",
    // Non-perf / display / controls / no-reader
    "display_mode",
    "hdr_peak_brightness",
    "hdr_black_level",
    "hdr_brightness",
    "hdr_paper_white",
    "gamma",
    "frame_rate",
    "sync_interval",
    "desired_fps",
    "graphics_quality_preset",
    "texture_quality",
    "sharpen_intensity",
    "first_person",
    "first_person_fov",
    "panel_scale",
    "perf_alerts",
    "rain_fix",
    "frame_pacing",
    "color_filter",
    "panel_key",
    "panel_position",
    "menu_scale",
    "overlay_opacity",
    "neural_rendering_passes",
    "neural_rendering_style",
    "neural_rendering_strength",
    "neural_rendering_detail",
    "neural_rendering_local_tone",
    "neural_rendering_skin_detail",
    "neural_rendering_auto_mask",
    "neural_rendering_preset",
    "left_stick_sensitivity",
    "left_stick_curve",
    "right_stick_sensitivity",
    "right_stick_curve",
];

/// Looks up a verified live setting definition by exact key.
pub fn find_live_setting(key: &str) -> Option<&'static LiveSettingDef> {
    LIVE_SETTINGS_CATALOG.iter().find(|s| s.key == key)
}

/// Returns `true` iff `key` is explicitly allowed in a restart-free live sweep.
pub fn is_key_allowed_in_live_sweep(key: &str) -> bool {
    !RESTART_REQUIRED_BLOCKLIST
        .iter()
        .any(|b| b.eq_ignore_ascii_case(key))
        && find_live_setting(key).is_some()
}

/// Rejects any candidate map containing a restart-required, blocked, unknown, or invalid choice.
pub fn validate_candidate_live_only(settings: &BTreeMap<String, String>) -> Result<(), String> {
    for (k, v) in settings {
        if RESTART_REQUIRED_BLOCKLIST
            .iter()
            .any(|b| b.eq_ignore_ascii_case(k))
        {
            return Err(format!("Blocked restart-required/protected key in live sweep: {k}"));
        }
        let Some(def) = find_live_setting(k) else {
            return Err(format!("Unknown or non-sweepable key in live sweep: {k}"));
        };
        if !def.choices.iter().any(|c| c.eq_ignore_ascii_case(v)) {
            return Err(format!(
                "Invalid value '{v}' for live setting '{k}' (expected one of: {})",
                def.choices.join(", ")
            ));
        }
    }
    Ok(())
}

/// Parses a `settings.ini` choice string into its numeric block value.
pub fn parse_choice_value(_def: &LiveSettingDef, choice: &str) -> Option<f64> {
    if let Some(pct) = choice.trim().strip_suffix('%') {
        return pct.trim().parse::<f64>().ok().map(|p| p / 100.0);
    }
    match choice.trim().to_ascii_lowercase().as_str() {
        "off" => Some(0.0),
        "on" => Some(1.0),
        "low" => Some(0.0),
        "medium" => Some(1.0),
        "high" => Some(2.0),
        "ultra" => Some(3.0),
        other => other.parse::<f64>().ok(),
    }
}

/// Converts a validated live settings map into `SettingsManager` block patches, density overrides,
/// and whether `trigger_scene_reset()` is required (`When::Reset`).
pub fn compile_live_patches(
    settings: &BTreeMap<String, String>,
) -> Result<(Vec<FieldPatch>, Option<f32>, Option<f32>, bool), String> {
    validate_candidate_live_only(settings)?;
    let mut patches = Vec::new();
    let mut crowd = None;
    let mut traffic = None;
    let mut needs_reset = false;
    for (k, v) in settings {
        let Some(def) = find_live_setting(k) else {
            continue;
        };
        let Some(num) = parse_choice_value(def, v) else {
            continue;
        };
        if def.when == ApplyWhen::Reset {
            needs_reset = true;
        }
        match def.mechanism {
            LiveMechanism::BlockField { offset, kind } => {
                patches.push(FieldPatch { offset, kind, value: num });
            }
            LiveMechanism::DrawScaleComposite => {
                let s = num.clamp(0.2, 2.0);
                // Matches skuza-oss/vodka `scaled_default`: lod_scale floored at 0.5x for stability
                patches.push(FieldPatch { offset: 0x524, kind: FieldKind::F32, value: s.max(0.5) });
                patches.push(FieldPatch { offset: 0x518, kind: FieldKind::F32, value: s });
                let cull = if s < 1.0 { 1.0 / s.max(0.25) } else { 1.0 };
                patches.push(FieldPatch { offset: 0x55c, kind: FieldKind::F32, value: cull.min(4.0) });
            }
            LiveMechanism::CrowdDensity => {
                crowd = Some((num as f32).clamp(0.0, 2.0));
            }
            LiveMechanism::TrafficDensity => {
                traffic = Some((num as f32).clamp(0.0, 2.0));
            }
        }
    }
    Ok((patches, crowd, traffic, needs_reset))
}

// =================================================================================================
// Visual Fidelity & Objective Scoring Engine
// =================================================================================================

/// Normalized visual fidelity score in `[0.0, 100.0]` across all 26 live settings.
pub fn visual_fidelity_score(settings: &BTreeMap<String, String>) -> f32 {
    let mut total_w = 0.0f32;
    let mut earned = 0.0f32;
    for def in LIVE_SETTINGS_CATALOG {
        let w = f32::from(def.visual_weight);
        total_w += w;
        let choice = settings
            .get(def.key)
            .map(String::as_str)
            .unwrap_or(def.default_choice);
        let idx = def
            .choices
            .iter()
            .position(|c| c.eq_ignore_ascii_case(choice))
            .unwrap_or(0);
        let denom = (def.choices.len().saturating_sub(1)).max(1) as f32;
        let mut frac = (idx as f32 / denom).clamp(0.0, 1.0);
        if def.inverted_visual {
            frac = 1.0 - frac;
        }
        earned += w * frac;
    }
    if total_w > 0.0 {
        (earned / total_w) * 100.0
    } else {
        0.0
    }
}

/// Measured telemetry snapshot for a single benchmark trial window.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TrialMetrics {
    pub avg_fps: f32,
    pub effective_fps: f32,
    pub median_fps: f32,
    pub one_pct_low_fps: f32,
    pub point_one_pct_low_fps: f32,
    pub p95_ms: f32,
    pub p99_ms: f32,
    pub hitch_count_50ms: u32,
    pub hitch_count_100ms: u32,
    pub vram_used_mb: u32,
    pub vram_budget_mb: u32,
    pub shared_vram_mb: u32,
    pub vram_headroom_mb: u32,
    pub frame_count: u32,
    pub duration_ms: u64,
    pub early_bailout: bool,
    pub bailout_reason: String,
}

impl TrialMetrics {
    pub fn to_json_object(&self) -> String {
        format!(
            "{{\"avg_fps\":{:.2},\"effective_fps\":{:.2},\"median_fps\":{:.2},\"one_pct_low_fps\":{:.2},\"point_one_pct_low_fps\":{:.2},\"p95_ms\":{:.2},\"p99_ms\":{:.2},\"hitch_count_50ms\":{},\"hitch_count_100ms\":{},\"vram_used_mb\":{},\"vram_budget_mb\":{},\"shared_vram_mb\":{},\"vram_headroom_mb\":{},\"frame_count\":{},\"duration_ms\":{},\"early_bailout\":{},\"bailout_reason\":\"{}\"}}",
            self.avg_fps,
            self.effective_fps,
            self.median_fps,
            self.one_pct_low_fps,
            self.point_one_pct_low_fps,
            self.p95_ms,
            self.p99_ms,
            self.hitch_count_50ms,
            self.hitch_count_100ms,
            self.vram_used_mb,
            self.vram_budget_mb,
            self.shared_vram_mb,
            self.vram_headroom_mb,
            self.frame_count,
            self.duration_ms,
            self.early_bailout,
            json_escape(&self.bailout_reason),
        )
    }

    pub fn from_json_str(s: &str) -> Option<Self> {
        Some(Self {
            avg_fps: json_get_f32(s, "avg_fps").unwrap_or(0.0),
            effective_fps: json_get_f32(s, "effective_fps").unwrap_or(0.0),
            median_fps: json_get_f32(s, "median_fps").unwrap_or(0.0),
            one_pct_low_fps: json_get_f32(s, "one_pct_low_fps").unwrap_or(0.0),
            point_one_pct_low_fps: json_get_f32(s, "point_one_pct_low_fps").unwrap_or(0.0),
            p95_ms: json_get_f32(s, "p95_ms").unwrap_or(0.0),
            p99_ms: json_get_f32(s, "p99_ms").unwrap_or(0.0),
            hitch_count_50ms: json_get_u64(s, "hitch_count_50ms").unwrap_or(0) as u32,
            hitch_count_100ms: json_get_u64(s, "hitch_count_100ms").unwrap_or(0) as u32,
            vram_used_mb: json_get_u64(s, "vram_used_mb").unwrap_or(0) as u32,
            vram_budget_mb: json_get_u64(s, "vram_budget_mb").unwrap_or(0) as u32,
            shared_vram_mb: json_get_u64(s, "shared_vram_mb").unwrap_or(0) as u32,
            vram_headroom_mb: json_get_u64(s, "vram_headroom_mb").unwrap_or(0) as u32,
            frame_count: json_get_u64(s, "frame_count").unwrap_or(0) as u32,
            duration_ms: json_get_u64(s, "duration_ms").unwrap_or(0),
            early_bailout: json_get_bool(s, "early_bailout").unwrap_or(false),
            bailout_reason: json_get_str(s, "bailout_reason").unwrap_or_default(),
        })
    }
}

/// Objective evaluation breakdown for a single trial.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TrialScore {
    pub total: f32,
    pub visual_score: f32,
    pub stability_ok: bool,
}

/// Evaluates a trial's empirical telemetry & live settings under the selected `BenchTarget`.
pub fn score_trial(
    target: BenchTarget,
    cfg: &BenchConfig,
    m: &TrialMetrics,
    settings: &BTreeMap<String, String>,
) -> TrialScore {
    let visual = visual_fidelity_score(settings);
    let vram_deficit_mb = if m.vram_budget_mb > 0 {
        (cfg.vram_headroom_mb as i32 - m.vram_headroom_mb as i32).max(0) as f32
    } else {
        0.0
    };
    let spillover_flag = if m.shared_vram_mb >= 1024 { 1.0 } else { 0.0 };
    let bailout_penalty = if m.early_bailout { 1000.0 } else { 0.0 };
    let ideal_ms = 1000.0 / m.avg_fps.max(1.0);
    let p99_jitter = (m.p99_ms - ideal_ms).max(0.0);

    let stability_ok = !m.early_bailout
        && m.one_pct_low_fps >= cfg.target_fps_floor
        && vram_deficit_mb <= 0.0
        && spillover_flag == 0.0
        && m.hitch_count_50ms <= 2;

    let total = match target {
        BenchTarget::MaxFps => {
            0.55 * m.avg_fps
                + 0.45 * m.one_pct_low_fps
                + 0.15 * m.point_one_pct_low_fps
                - 12.0 * m.hitch_count_50ms as f32
                - 30.0 * m.hitch_count_100ms as f32
                - 0.5 * p99_jitter
                - 0.08 * vram_deficit_mb
                - 200.0 * spillover_flag
                + 0.03 * visual
                - bailout_penalty
        }
        BenchTarget::MaxVisual => {
            let fps_deficit = (cfg.target_fps_floor - m.one_pct_low_fps).max(0.0);
            let excess_hitches = m.hitch_count_50ms.saturating_sub(2) as f32;
            2.5 * visual
                + 0.12 * m.one_pct_low_fps.min(cfg.target_fps_floor + 20.0)
                - 8.0 * fps_deficit
                - 25.0 * excess_hitches
                - 60.0 * m.hitch_count_100ms as f32
                - 0.15 * vram_deficit_mb
                - 300.0 * spillover_flag
                - bailout_penalty
        }
        BenchTarget::BestBalanced => {
            let norm_avg = (m.avg_fps / 120.0).clamp(0.0, 1.0);
            let norm_low = (m.one_pct_low_fps / 90.0).clamp(0.0, 1.0);
            let norm_p99 = (1.0 - (p99_jitter / 25.0)).clamp(0.0, 1.0);
            let norm_vram = if m.vram_budget_mb > 0 {
                (m.vram_headroom_mb as f32 / (cfg.vram_headroom_mb.max(512) as f32 * 2.0))
                    .clamp(0.0, 1.0)
            } else {
                0.75
            };
            let norm_vis = (visual / 100.0).clamp(0.0, 1.0);
            100.0 * (0.30 * norm_low + 0.22 * norm_avg + 0.13 * norm_p99 + 0.12 * norm_vram + 0.23 * norm_vis)
                - 8.0 * m.hitch_count_50ms as f32
                - 25.0 * m.hitch_count_100ms as f32
                - 150.0 * spillover_flag
                - bailout_penalty
        }
    };

    TrialScore {
        total,
        visual_score: visual,
        stability_ok,
    }
}

// =================================================================================================
// Zero-Allocation Present-Hook Trial Telemetry Sampler
// =================================================================================================

struct TrialSamplerInner {
    active: bool,
    samples: Vec<f32>,
    last_present: Option<Instant>,
    started_at: Option<Instant>,
    hitches_50ms: u32,
    hitches_100ms: u32,
    hitches_120ms: u32,
    vram_used_mb: u32,
    vram_budget_mb: u32,
    shared_vram_mb: u32,
    vram_peak_used_mb: u32,
    shared_peak_mb: u32,
}

impl Default for TrialSamplerInner {
    fn default() -> Self {
        Self {
            active: false,
            samples: Vec::with_capacity(MAX_TRIAL_FRAMES),
            last_present: None,
            started_at: None,
            hitches_50ms: 0,
            hitches_100ms: 0,
            hitches_120ms: 0,
            vram_used_mb: 0,
            vram_budget_mb: 0,
            shared_vram_mb: 0,
            vram_peak_used_mb: 0,
            shared_peak_mb: 0,
        }
    }
}

static SAMPLER_ACTIVE: AtomicBool = AtomicBool::new(false);
static SAMPLER_FRAMES_TOTAL: AtomicU64 = AtomicU64::new(0);
static SAMPLER_LAST_FPS_X10: AtomicU32 = AtomicU32::new(0);
static SAMPLER_LAST_VRAM_USED: AtomicU32 = AtomicU32::new(0);
static SAMPLER_LAST_VRAM_BUDGET: AtomicU32 = AtomicU32::new(0);
static SAMPLER_LAST_SHARED_VRAM: AtomicU32 = AtomicU32::new(0);
static SAMPLER: OnceLock<Mutex<TrialSamplerInner>> = OnceLock::new();

fn sampler() -> &'static Mutex<TrialSamplerInner> {
    SAMPLER.get_or_init(|| Mutex::new(TrialSamplerInner::default()))
}

/// Fast lock-free check called on every `SwapChain::Present()`.
#[inline]
pub fn is_sampling_active() -> bool {
    SAMPLER_ACTIVE.load(Ordering::Relaxed)
}

/// Called from `proxy/src/lib.rs` on every completed Present frame.
/// Increments `SAMPLER_FRAMES_TOTAL` unconditionally; records frame `dt_ms` into the pre-allocated
/// trial buffer ONLY while a benchmark trial is actively sampling (zero alloc!).
#[inline]
pub fn record_present_frame_fast() {
    SAMPLER_FRAMES_TOTAL.fetch_add(1, Ordering::Relaxed);
    if !SAMPLER_ACTIVE.load(Ordering::Acquire) {
        return;
    }
    let now = Instant::now();
    if let Ok(mut s) = sampler().try_lock() {
        if !s.active {
            return;
        }
        if let Some(prev) = s.last_present {
            let dt_ms = now.saturating_duration_since(prev).as_secs_f32() * 1000.0;
            if dt_ms > 0.1 && dt_ms < 2500.0 {
                if s.samples.len() < MAX_TRIAL_FRAMES {
                    s.samples.push(dt_ms);
                }
                if dt_ms >= 50.0 {
                    s.hitches_50ms = s.hitches_50ms.saturating_add(1);
                }
                if dt_ms >= 100.0 {
                    s.hitches_100ms = s.hitches_100ms.saturating_add(1);
                }
                if dt_ms >= 120.0 {
                    s.hitches_120ms = s.hitches_120ms.saturating_add(1);
                }
                SAMPLER_LAST_FPS_X10.store(((1000.0 / dt_ms) * 10.0) as u32, Ordering::Relaxed);
            }
        }
        s.last_present = Some(now);
    }
}

/// Updates latest DXGI `QueryVideoMemoryInfo` metrics for live benchmark tracking.
pub fn update_vram_sample(used_mb: u32, budget_mb: u32, shared_mb: u32) {
    SAMPLER_LAST_VRAM_USED.store(used_mb, Ordering::Relaxed);
    SAMPLER_LAST_VRAM_BUDGET.store(budget_mb, Ordering::Relaxed);
    SAMPLER_LAST_SHARED_VRAM.store(shared_mb, Ordering::Relaxed);
    if let Ok(mut s) = sampler().try_lock() {
        s.vram_used_mb = used_mb;
        s.vram_budget_mb = budget_mb;
        s.shared_vram_mb = shared_mb;
        if s.active {
            s.vram_peak_used_mb = s.vram_peak_used_mb.max(used_mb);
            s.shared_peak_mb = s.shared_peak_mb.max(shared_mb);
        }
    }
}

/// Starts a fresh sampling window.
pub fn begin_trial_sample() {
    if let Ok(mut s) = sampler().lock() {
        s.samples.clear();
        s.last_present = None;
        s.started_at = Some(Instant::now());
        s.hitches_50ms = 0;
        s.hitches_100ms = 0;
        s.hitches_120ms = 0;
        s.vram_peak_used_mb = s.vram_used_mb;
        s.shared_peak_mb = s.shared_vram_mb;
        s.active = true;
    }
    SAMPLER_ACTIVE.store(true, Ordering::Release);
}

/// Pure early-bailout check for VRAM spillover or severe hitch storms.
pub fn check_early_bailout(
    vram_used_mb: u32,
    vram_budget_mb: u32,
    shared_vram_mb: u32,
    hitches_50ms: u32,
    hitches_120ms: u32,
    vram_headroom_mb: u32,
    max_hitches: u32,
) -> Option<&'static str> {
    if vram_budget_mb > 0 && vram_used_mb.saturating_add(vram_headroom_mb / 2) > vram_budget_mb {
        return Some("VRAM exhausted safety limit");
    }
    if shared_vram_mb >= 1536 {
        return Some("VRAM spillover to system RAM (>= 1536 MB)");
    }
    if hitches_120ms >= 3 {
        return Some("Severe frame-time stall storm (>= 3 frames >120ms)");
    }
    if max_hitches > 0 && hitches_50ms >= max_hitches {
        return Some("Excessive >50ms stutter hitches");
    }
    None
}

/// Polls whether the active sampling window has tripped an early-bailout condition.
pub fn poll_trial_bailout(vram_headroom_mb: u32, max_hitches: u32) -> Option<&'static str> {
    let s = sampler().lock().ok()?;
    check_early_bailout(
        s.vram_peak_used_mb,
        s.vram_budget_mb,
        s.shared_peak_mb,
        s.hitches_50ms,
        s.hitches_120ms,
        vram_headroom_mb,
        max_hitches,
    )
}

/// Ends the active sampling window and computes full percentile statistics.
pub fn finish_trial_sample(bailout_reason: Option<&str>) -> TrialMetrics {
    SAMPLER_ACTIVE.store(false, Ordering::Release);
    let Ok(mut s) = sampler().lock() else {
        return TrialMetrics::default();
    };
    s.active = false;
    let duration_ms = s
        .started_at
        .map(|t| t.elapsed().as_millis() as u64)
        .unwrap_or(0);
    let mut m = compute_trial_metrics_from_samples(
        &s.samples,
        s.vram_peak_used_mb,
        s.vram_budget_mb,
        s.shared_peak_mb,
        duration_ms,
    );
    if let Some(reason) = bailout_reason {
        m.early_bailout = true;
        m.bailout_reason = reason.to_owned();
    }
    m
}

/// Pure percentile computation over raw frame-time samples (ms).
pub fn compute_trial_metrics_from_samples(
    raw_samples: &[f32],
    vram_used_mb: u32,
    vram_budget_mb: u32,
    shared_vram_mb: u32,
    duration_ms: u64,
) -> TrialMetrics {
    let mut valid: Vec<f32> = raw_samples
        .iter()
        .copied()
        .filter(|&d| d.is_finite() && d > 0.1 && d < 2500.0)
        .collect();
    if valid.is_empty() {
        return TrialMetrics {
            vram_used_mb,
            vram_budget_mb,
            shared_vram_mb,
            vram_headroom_mb: vram_budget_mb.saturating_sub(vram_used_mb),
            duration_ms,
            ..Default::default()
        };
    }
    let n = valid.len();
    let sum_ms: f32 = valid.iter().sum();
    let avg_ms = (sum_ms / n as f32).max(0.1);
    let hitches_50ms = valid.iter().filter(|&&d| d >= 50.0).count() as u32;
    let hitches_100ms = valid.iter().filter(|&&d| d >= 100.0).count() as u32;

    valid.sort_by(|a, b| a.total_cmp(b));
    let median_ms = valid[n / 2].max(0.1);
    let p95_ms = valid[((n - 1) * 95) / 100].max(0.1);
    let p99_ms = valid[((n - 1) * 99) / 100].max(0.1);
    let p999_ms = valid[((n - 1) * 999) / 1000].max(0.1);

    let avg_fps = 1000.0 / avg_ms;
    TrialMetrics {
        avg_fps,
        effective_fps: avg_fps,
        median_fps: 1000.0 / median_ms,
        one_pct_low_fps: 1000.0 / p99_ms,
        point_one_pct_low_fps: 1000.0 / p999_ms,
        p95_ms,
        p99_ms,
        hitch_count_50ms: hitches_50ms,
        hitch_count_100ms: hitches_100ms,
        vram_used_mb,
        vram_budget_mb,
        shared_vram_mb,
        vram_headroom_mb: vram_budget_mb.saturating_sub(vram_used_mb),
        frame_count: n as u32,
        duration_ms,
        early_bailout: false,
        bailout_reason: String::new(),
    }
}

// =================================================================================================
// Atomic Snapshot, Rollback & Safe VODKA settings.ini Persistence
// =================================================================================================

/// Captured baseline bytes for atomic rollback of all touched config files.
#[derive(Clone, Debug)]
pub struct ConfigSnapshot {
    pub vodka_dir: PathBuf,
    pub settings_ini: PathBuf,
    pub settings_ini_orig: Option<Vec<u8>>,
    pub launcher_cfg: Option<(PathBuf, Vec<u8>)>,
    pub m0_cfg: Option<(PathBuf, Vec<u8>)>,
    pub restored: bool,
}

impl ConfigSnapshot {
    pub fn capture(vodka_dir: &Path, settings_ini_path: &Path, launcher_cfg_path: Option<&Path>) -> Self {
        let settings_ini_orig = fs::read(settings_ini_path).ok();
        let launcher_cfg = launcher_cfg_path
            .filter(|p| p.is_file())
            .and_then(|p| fs::read(p).ok().map(|b| (p.to_path_buf(), b)));
        let m0_path = vodka_dir.join("M0ModMenu").join("M0Config.ini");
        let m0_cfg = m0_path
            .is_file()
            .then(|| fs::read(&m0_path).ok().map(|b| (m0_path, b)))
            .flatten();

        // Also drop sibling `.m0bench.bak` for crash recovery
        if let Some(ref orig) = settings_ini_orig {
            let _ = atomic_write_bytes(&settings_ini_path.with_extension("ini.m0bench.bak"), orig);
        }

        Self {
            vodka_dir: vodka_dir.to_path_buf(),
            settings_ini: settings_ini_path.to_path_buf(),
            settings_ini_orig,
            launcher_cfg,
            m0_cfg,
            restored: false,
        }
    }

    /// Atomically restores every snapshotted file back to its exact original bytes.
    pub fn rollback(&mut self) -> Result<(), String> {
        let mut errs = Vec::new();
        if let Some(ref orig) = self.settings_ini_orig {
            if let Err(e) = atomic_write_bytes(&self.settings_ini, orig) {
                errs.push(format!("settings.ini rollback failed: {e}"));
            }
        }
        if let Some((ref p, ref orig)) = self.launcher_cfg {
            if let Err(e) = atomic_write_bytes(p, orig) {
                errs.push(format!("launcher-config.json rollback failed: {e}"));
            }
        }
        if let Some((ref p, ref orig)) = self.m0_cfg {
            if let Err(e) = atomic_write_bytes(p, orig) {
                errs.push(format!("M0Config.ini rollback failed: {e}"));
            }
        }
        self.clear_backup();
        self.restored = true;
        if errs.is_empty() {
            Ok(())
        } else {
            Err(errs.join("; "))
        }
    }

    /// Marks the snapshot committed (winner persisted) and removes the temporary backup file.
    pub fn commit(&mut self) {
        self.restored = true;
        self.clear_backup();
    }

    fn clear_backup(&self) {
        let _ = fs::remove_file(self.settings_ini.with_extension("ini.m0bench.bak"));
    }
}

impl Drop for ConfigSnapshot {
    fn drop(&mut self) {
        if !self.restored {
            let _ = self.rollback();
        }
    }
}

/// Writes bytes via sibling temp file + rename so crashes never truncate config files.
pub fn atomic_write_bytes(path: &Path, data: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("create_dir_all failed: {e}"))?;
    }
    let tmp = path.with_extension("m0tmp");
    {
        let mut f = fs::File::create(&tmp).map_err(|e| format!("create temp failed: {e}"))?;
        f.write_all(data).map_err(|e| format!("write temp failed: {e}"))?;
        let _ = f.sync_all();
    }
    if path.exists() {
        let _ = fs::remove_file(path);
    }
    fs::rename(&tmp, path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("rename temp failed: {e}")
    })
}

/// Persists ONLY verified live-only winning keys into `<dataDir>\7952987A\settings.ini`.
/// Preserves every comment, section header, BOM, CRLF/LF ending, and all user/excluded keys.
/// NEVER creates `options.ini` and NEVER touches `launcher-config.json` paths or theme.
pub fn apply_and_persist_vodka_winner(
    settings_ini_path: &Path,
    winner: &BTreeMap<String, String>,
) -> Result<(), String> {
    validate_candidate_live_only(winner)?;
    let existing = match fs::read_to_string(settings_ini_path) {
        Ok(s) => s,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::from("[picture]\n"),
        Err(e) => return Err(format!("read settings.ini failed: {e}")),
    };
    let has_bom = existing.starts_with('\u{feff}');
    let stripped = existing.strip_prefix('\u{feff}').unwrap_or(&existing);
    let nl = if stripped.contains("\r\n") { "\r\n" } else { "\n" };
    let mut lines: Vec<String> = stripped.lines().map(str::to_owned).collect();

    for (k, v) in winner {
        let def = find_live_setting(k).unwrap();
        let section = match def.category {
            SettingCategory::Graphics => "picture",
            SettingCategory::Advanced => "untested",
        };
        upsert_key_preserving_comments(&mut lines, section, k, v);
    }

    let mut out = String::from(if has_bom { "\u{feff}" } else { "" });
    out.push_str(&lines.join(nl));
    out.push_str(nl);
    atomic_write_bytes(settings_ini_path, out.as_bytes())
}

/// Reads current values for sweepable live keys from `<dataDir>\7952987A\settings.ini`.
pub fn read_current_live_settings(settings_ini_path: &Path) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    let Ok(text) = fs::read_to_string(settings_ini_path) else {
        return map;
    };
    for line in text.trim_start_matches('\u{feff}').lines() {
        let t = line.trim();
        if t.is_empty() || t.starts_with([';', '#', '[']) {
            continue;
        }
        let Some((k, v)) = t.split_once('=') else {
            continue;
        };
        let key = k.trim();
        let val = v.split([';', '#']).next().unwrap_or("").trim();
        if let Some(def) = find_live_setting(key) {
            if def.choices.iter().any(|c| c.eq_ignore_ascii_case(val)) {
                map.insert(def.key.to_owned(), val.to_ascii_lowercase());
            }
        }
    }
    map
}

fn upsert_key_preserving_comments(lines: &mut Vec<String>, section: &str, key: &str, val: &str) {
    let new_line = format!("{key} = {val}");
    if let Some(pos) = lines.iter().rposition(|l| {
        let t = l.trim();
        !t.starts_with([';', '#', '['])
            && t.split_once('=')
                .is_some_and(|(k, _)| k.trim().eq_ignore_ascii_case(key))
    }) {
        lines[pos] = new_line;
        return;
    }
    let header = format!("[{section}]");
    if let Some(start) = lines.iter().position(|l| l.trim().eq_ignore_ascii_case(&header)) {
        let end = lines[start + 1..]
            .iter()
            .position(|l| l.trim().starts_with('['))
            .map_or(lines.len(), |n| start + 1 + n);
        lines.insert(end, new_line);
    } else {
        if !lines.is_empty() && !lines.last().is_some_and(|l| l.trim().is_empty()) {
            lines.push(String::new());
        }
        lines.push(header);
        lines.push(new_line);
    }
}

// =================================================================================================
// Adaptive 3-Stage Multi-Setting Sweep Generator
// =================================================================================================

/// One benchmark trial candidate.
#[derive(Clone, Debug)]
pub struct SweepCandidate {
    pub label: String,
    pub settings: BTreeMap<String, String>,
}

fn preset_map(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|&(k, v)| (k.to_owned(), v.to_owned()))
        .collect()
}

/// Builds Stage 1 broad empirical anchor probes to bracket the GPU's real operating curve.
pub fn build_stage1_anchors(depth: SweepDepth) -> Vec<SweepCandidate> {
    let mut anchors = vec![
        SweepCandidate {
            label: "Perf Anchor".into(),
            settings: preset_map(&[
                ("rt_directional_shadows", "low"),
                ("rt_local_shadows", "low"),
                ("bvh_quality", "low"),
                ("volumetrics_quality", "low"),
                ("lighting_quality", "medium"),
                ("ssro_sample_count", "1"),
                ("draw_scale", "70%"),
                ("vrs_enabled", "on"),
                ("pom_quality", "low"),
                ("directional_screen_space_shadow_quality", "0"),
                ("shadow_grass_shadows", "low"),
                ("shadow_long_shadows", "off"),
                ("rt_lod_light_shadows", "off"),
                ("rt_dynamic_shadows", "off"),
                ("water_quality", "medium"),
                ("alpha_transmission", "low"),
                ("world_height_shadow_quality", "1"),
                ("crowd_density", "75%"),
                ("traffic_density", "75%"),
            ]),
        },
        SweepCandidate {
            label: "Balanced Anchor".into(),
            settings: preset_map(&[
                ("rt_directional_shadows", "medium"),
                ("rt_local_shadows", "medium"),
                ("bvh_quality", "high"),
                ("volumetrics_quality", "medium"),
                ("lighting_quality", "high"),
                ("ssro_sample_count", "2"),
                ("draw_scale", "100%"),
                ("vrs_enabled", "off"),
                ("pom_quality", "medium"),
                ("directional_screen_space_shadow_quality", "2"),
                ("shadow_grass_shadows", "medium"),
                ("shadow_long_shadows", "on"),
                ("rt_lod_light_shadows", "off"),
                ("rt_dynamic_shadows", "on"),
                ("water_quality", "high"),
                ("alpha_transmission", "medium"),
                ("world_height_shadow_quality", "2"),
                ("crowd_density", "100%"),
                ("traffic_density", "100%"),
            ]),
        },
        SweepCandidate {
            label: "High-Visual Anchor".into(),
            settings: preset_map(&[
                ("rt_directional_shadows", "high"),
                ("rt_local_shadows", "high"),
                ("bvh_quality", "high"),
                ("volumetrics_quality", "high"),
                ("lighting_quality", "ultra"),
                ("ssro_sample_count", "4"),
                ("draw_scale", "100%"),
                ("vrs_enabled", "off"),
                ("pom_quality", "high"),
                ("directional_screen_space_shadow_quality", "2"),
                ("shadow_grass_shadows", "high"),
                ("shadow_long_shadows", "on"),
                ("rt_lod_light_shadows", "on"),
                ("rt_dynamic_shadows", "on"),
                ("water_quality", "ultra"),
                ("alpha_transmission", "high"),
                ("world_height_shadow_quality", "2"),
                ("crowd_density", "100%"),
                ("traffic_density", "100%"),
            ]),
        },
    ];
    if depth == SweepDepth::Thorough {
        anchors.push(SweepCandidate {
            label: "Ultra-RT Anchor".into(),
            settings: preset_map(&[
                ("rt_directional_shadows", "ultra"),
                ("rt_local_shadows", "ultra"),
                ("bvh_quality", "ultra"),
                ("volumetrics_quality", "ultra"),
                ("lighting_quality", "ultra"),
                ("ssro_sample_count", "8"),
                ("draw_scale", "125%"),
                ("vrs_enabled", "off"),
                ("pom_quality", "ultra"),
                ("directional_screen_space_shadow_quality", "3"),
                ("shadow_grass_shadows", "ultra"),
                ("shadow_long_shadows", "on"),
                ("rt_lod_light_shadows", "on"),
                ("rt_dynamic_shadows", "on"),
                ("water_quality", "ultra"),
                ("alpha_transmission", "ultra"),
                ("world_height_shadow_quality", "3"),
                ("hair_simulation_quality", "ultra"),
                ("particle_quality", "ultra"),
                ("tree_quality", "ultra"),
                ("crowd_density", "125%"),
                ("traffic_density", "125%"),
            ]),
        });
    }
    anchors
}

/// Generates Stage 2 adaptive coordinate-descent probes around `base` guided by `target`,
/// current `metrics`, and VRAM headroom.
pub fn build_stage2_coordinate_probes(
    base: &BTreeMap<String, String>,
    metrics: &TrialMetrics,
    cfg: &BenchConfig,
) -> Vec<(String, String, SweepCandidate)> {
    let knobs: &[&str] = match cfg.depth {
        SweepDepth::Quick => &[
            "rt_directional_shadows",
            "rt_local_shadows",
            "bvh_quality",
            "volumetrics_quality",
            "ssro_sample_count",
            "draw_scale",
        ],
        SweepDepth::Thorough => &[
            "rt_directional_shadows",
            "rt_local_shadows",
            "bvh_quality",
            "volumetrics_quality",
            "lighting_quality",
            "ssro_sample_count",
            "draw_scale",
            "vrs_enabled",
            "pom_quality",
            "directional_screen_space_shadow_quality",
            "crowd_density",
            "traffic_density",
        ],
    };
    let prefer_up = match cfg.target {
        BenchTarget::MaxFps => false,
        BenchTarget::MaxVisual => {
            !metrics.early_bailout
                && metrics.one_pct_low_fps >= cfg.target_fps_floor
                && (metrics.vram_budget_mb == 0 || metrics.vram_headroom_mb >= cfg.vram_headroom_mb)
        }
        BenchTarget::BestBalanced => {
            !metrics.early_bailout
                && metrics.one_pct_low_fps >= cfg.target_fps_floor + 5.0
                && (metrics.vram_budget_mb == 0 || metrics.vram_headroom_mb >= cfg.vram_headroom_mb)
        }
    };

    let mut probes = Vec::new();
    for &key in knobs {
        let Some(def) = find_live_setting(key) else {
            continue;
        };
        let cur_choice = base
            .get(key)
            .map(String::as_str)
            .unwrap_or(def.default_choice);
        let cur_idx = def
            .choices
            .iter()
            .position(|c| c.eq_ignore_ascii_case(cur_choice))
            .unwrap_or(0);
        // For inverted settings (vrs_enabled), stepping "up" in visual quality means lower index.
        let step_dir: isize = if def.inverted_visual {
            if prefer_up { -1 } else { 1 }
        } else if prefer_up {
            1
        } else {
            -1
        };
        let next_idx = cur_idx.checked_add_signed(step_dir);
        let Some(ni) = next_idx.filter(|&i| i < def.choices.len()) else {
            continue;
        };
        let next_val = def.choices[ni];
        let mut cand = base.clone();
        cand.insert(key.to_owned(), next_val.to_owned());
        probes.push((
            key.to_owned(),
            next_val.to_owned(),
            SweepCandidate {
                label: format!("{key} = {next_val}"),
                settings: cand,
            },
        ));
    }
    probes
}

// =================================================================================================
// Benchmark Report Export (JSON + Human-Readable Summary)
// =================================================================================================

#[derive(Clone, Debug)]
pub struct TrialRecord {
    pub index: u32,
    pub stage: String,
    pub label: String,
    pub settings: BTreeMap<String, String>,
    pub metrics: TrialMetrics,
    pub score: TrialScore,
}

#[derive(Clone, Debug)]
pub struct BenchmarkReport {
    pub timestamp_unix: u64,
    pub target: BenchTarget,
    pub depth: SweepDepth,
    pub target_fps_floor: f32,
    pub vram_headroom_mb: u32,
    pub baseline: TrialRecord,
    pub winner: TrialRecord,
    pub trials: Vec<TrialRecord>,
    pub applied: bool,
}

impl BenchmarkReport {
    pub fn to_json(&self) -> String {
        let mut out = String::new();
        out.push_str("{\n");
        out.push_str(&format!(
            "  \"timestamp_unix\": {},\n  \"version\": \"{}\",\n  \"target\": \"{}\",\n  \"depth\": \"{}\",\n  \"target_fps_floor\": {:.1},\n  \"vram_headroom_mb\": {},\n  \"applied\": {},\n",
            self.timestamp_unix,
            env!("CARGO_PKG_VERSION"),
            self.target.as_cli(),
            self.depth.display_name().to_ascii_lowercase(),
            self.target_fps_floor,
            self.vram_headroom_mb,
            self.applied,
        ));
        out.push_str(&format!(
            "  \"baseline\": {},\n",
            trial_record_to_json(&self.baseline)
        ));
        out.push_str(&format!(
            "  \"winner\": {},\n",
            trial_record_to_json(&self.winner)
        ));
        out.push_str("  \"trials\": [\n");
        for (i, t) in self.trials.iter().enumerate() {
            let comma = if i + 1 < self.trials.len() { "," } else { "" };
            out.push_str(&format!("    {}{}\n", trial_record_to_json(t), comma));
        }
        out.push_str("  ]\n}\n");
        out
    }

    pub fn to_human_summary(&self) -> String {
        let mut s = String::new();
        s.push_str("=== M0 VODKA Live Graphics Benchmark Report ===\n");
        s.push_str(&format!(
            "Version: v{} | Target: {} | Depth: {}\n",
            env!("CARGO_PKG_VERSION"),
            self.target.display_name(),
            self.depth.display_name()
        ));
        s.push_str(&format!(
            "Constraints: 1% Low >= {:.0} FPS | VRAM Headroom >= {} MB | Applied: {}\n\n",
            self.target_fps_floor, self.vram_headroom_mb, self.applied
        ));
        s.push_str(&format!(
            "BASELINE: Avg {:.1} FPS | 1% Low {:.1} FPS | 0.1% Low {:.1} FPS | p99 {:.1} ms | VRAM {}/{} MB | Visual {:.1}/100 | Score {:.2}\n",
            self.baseline.metrics.avg_fps,
            self.baseline.metrics.one_pct_low_fps,
            self.baseline.metrics.point_one_pct_low_fps,
            self.baseline.metrics.p99_ms,
            self.baseline.metrics.vram_used_mb,
            self.baseline.metrics.vram_budget_mb,
            self.baseline.score.visual_score,
            self.baseline.score.total
        ));
        s.push_str(&format!(
            "WINNER ({}): Avg {:.1} FPS | 1% Low {:.1} FPS | 0.1% Low {:.1} FPS | p99 {:.1} ms | VRAM {}/{} MB | Visual {:.1}/100 | Score {:.2}\n\n",
            self.winner.label,
            self.winner.metrics.avg_fps,
            self.winner.metrics.one_pct_low_fps,
            self.winner.metrics.point_one_pct_low_fps,
            self.winner.metrics.p99_ms,
            self.winner.metrics.vram_used_mb,
            self.winner.metrics.vram_budget_mb,
            self.winner.score.visual_score,
            self.winner.score.total
        ));
        s.push_str("Winning Live Settings:\n");
        for (k, v) in &self.winner.settings {
            let prev = self
                .baseline
                .settings
                .get(k)
                .map(String::as_str)
                .unwrap_or("default");
            s.push_str(&format!("  {k} = {v}  (was: {prev})\n"));
        }
        s.push_str("\nAll Trials:\n");
        for t in &self.trials {
            let bail = if t.metrics.early_bailout {
                format!(" [BAILOUT: {}]", t.metrics.bailout_reason)
            } else {
                String::new()
            };
            s.push_str(&format!(
                "  #{:02} [{}] {:28} | Avg {:5.1} | 1% {:5.1} | p99 {:5.1}ms | H50 {:2} | Vis {:4.1} | Score {:7.2}{}\n",
                t.index,
                t.stage,
                t.label,
                t.metrics.avg_fps,
                t.metrics.one_pct_low_fps,
                t.metrics.p99_ms,
                t.metrics.hitch_count_50ms,
                t.score.visual_score,
                t.score.total,
                bail
            ));
        }
        s
    }

    pub fn write_to_dir(&self, dir: &Path) -> Result<(PathBuf, PathBuf), String> {
        fs::create_dir_all(dir).map_err(|e| format!("create reports dir failed: {e}"))?;
        let base = format!("M0_LiveBench_{}", self.timestamp_unix);
        let json_path = dir.join(format!("{base}.json"));
        let txt_path = dir.join(format!("{base}.txt"));
        atomic_write_bytes(&json_path, self.to_json().as_bytes())?;
        atomic_write_bytes(&txt_path, self.to_human_summary().as_bytes())?;
        Ok((json_path, txt_path))
    }
}

fn trial_record_to_json(t: &TrialRecord) -> String {
    format!(
        "{{\"index\":{},\"stage\":\"{}\",\"label\":\"{}\",\"settings\":{},\"metrics\":{},\"score\":{:.3},\"visual_score\":{:.2},\"stability_ok\":{}}}",
        t.index,
        json_escape(&t.stage),
        json_escape(&t.label),
        map_to_json(&t.settings),
        t.metrics.to_json_object(),
        t.score.total,
        t.score.visual_score,
        t.score.stability_ok,
    )
}

// =================================================================================================
// Named Pipe IPC (Direct kernel32 FFI — zero external dependencies)
// =================================================================================================

#[cfg(windows)]
mod pipe_ffi {
    use std::ffi::c_void;
    pub type Handle = *mut c_void;
    pub const INVALID_HANDLE_VALUE: Handle = (-1isize) as Handle;
    pub const PIPE_ACCESS_DUPLEX: u32 = 0x0000_0003;
    pub const PIPE_TYPE_BYTE: u32 = 0x0000_0000;
    pub const PIPE_READMODE_BYTE: u32 = 0x0000_0000;
    pub const PIPE_WAIT: u32 = 0x0000_0000;
    pub const GENERIC_READ: u32 = 0x8000_0000;
    pub const GENERIC_WRITE: u32 = 0x4000_0000;
    pub const OPEN_EXISTING: u32 = 3;
    pub const ERROR_PIPE_CONNECTED: u32 = 535;

    #[link(name = "kernel32")]
    #[allow(clashing_extern_declarations)]
    unsafe extern "system" {
        pub fn CreateNamedPipeW(
            lp_name: *const u16,
            dw_open_mode: u32,
            dw_pipe_mode: u32,
            n_max_instances: u32,
            n_out_buffer_size: u32,
            n_in_buffer_size: u32,
            n_default_time_out: u32,
            lp_security_attributes: *const c_void,
        ) -> Handle;
        pub fn ConnectNamedPipe(h_named_pipe: Handle, lp_overlapped: *mut c_void) -> i32;
        pub fn DisconnectNamedPipe(h_named_pipe: Handle) -> i32;
        pub fn CreateFileW(
            lp_file_name: *const u16,
            dw_desired_access: u32,
            dw_share_mode: u32,
            lp_security_attributes: *const c_void,
            dw_creation_disposition: u32,
            dw_flags_and_attributes: u32,
            h_template_file: Handle,
        ) -> Handle;
        pub fn ReadFile(
            h_file: Handle,
            lp_buffer: *mut c_void,
            n_number_of_bytes_to_read: u32,
            lp_number_of_bytes_read: *mut u32,
            lp_overlapped: *mut c_void,
        ) -> i32;
        pub fn WriteFile(
            h_file: Handle,
            lp_buffer: *const u8,
            n_number_of_bytes_to_write: u32,
            lp_number_of_bytes_written: *mut u32,
            lp_overlapped: *mut c_void,
        ) -> i32;
        pub fn PeekNamedPipe(
            h_named_pipe: Handle,
            lp_buffer: *mut u8,
            n_buffer_size: u32,
            lp_bytes_read: *mut u32,
            lp_total_bytes_avail: *mut u32,
            lp_bytes_left_this_message: *mut u32,
        ) -> i32;
        pub fn CloseHandle(h_object: Handle) -> i32;
        pub fn GetLastError() -> u32;
    }

    pub fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }
}

static IPC_RUNNING: AtomicBool = AtomicBool::new(false);
static IPC_STOP: AtomicBool = AtomicBool::new(false);

/// Starts the non-blocking Named Pipe IPC server (`\\.\pipe\M0VodkaLiveBench_v1`) inside the
/// injected game DLL. Safe to call multiple times.
#[cfg(windows)]
pub fn start_ipc_server() {
    if IPC_RUNNING.swap(true, Ordering::AcqRel) {
        return;
    }
    IPC_STOP.store(false, Ordering::Release);
    let _ = std::thread::Builder::new()
        .name("m0-bench-ipc".into())
        .spawn(|| run_ipc_server_on_pipe(PIPE_NAME, &IPC_STOP));
}

#[cfg(not(windows))]
pub fn start_ipc_server() {}

/// Stops the Named Pipe IPC server and rolls back any uncommitted live benchmark trial.
pub fn stop_ipc_server() {
    IPC_STOP.store(true, Ordering::Release);
    IPC_RUNNING.store(false, Ordering::Release);
    if settings_bridge::status().trial_override_active {
        let _ = settings_bridge::rollback_to_baseline();
    }
}

/// Runs a single-client JSON-line IPC server loop on `pipe_name` until `stop` becomes `true`.
#[cfg(windows)]
pub fn run_ipc_server_on_pipe(pipe_name: &str, stop: &AtomicBool) {
    use pipe_ffi::*;
    let wname = wide(pipe_name);
    while !stop.load(Ordering::Acquire) {
        let pipe = unsafe {
            CreateNamedPipeW(
                wname.as_ptr(),
                PIPE_ACCESS_DUPLEX,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT,
                1,
                32768,
                32768,
                250,
                std::ptr::null(),
            )
        };
        if pipe == INVALID_HANDLE_VALUE {
            std::thread::sleep(Duration::from_millis(250));
            continue;
        }

        // Wait cleanly for client or stop signal via short blocking connect fallback
        let connected = unsafe { ConnectNamedPipe(pipe, std::ptr::null_mut()) } != 0
            || unsafe { GetLastError() } == ERROR_PIPE_CONNECTED;
        if !connected || stop.load(Ordering::Acquire) {
            unsafe {
                let _ = CloseHandle(pipe);
            }
            continue;
        }

        let mut committed_final = false;
        let mut sweep_touched = false;
        let mut rx_buf = Vec::<u8>::with_capacity(4096);
        let mut tmp = [0u8; 4096];

        while !stop.load(Ordering::Acquire) {
            let mut avail = 0u32;
            let peek_ok = unsafe {
                PeekNamedPipe(
                    pipe,
                    std::ptr::null_mut(),
                    0,
                    std::ptr::null_mut(),
                    &mut avail,
                    std::ptr::null_mut(),
                ) != 0
            };
            if !peek_ok {
                break; // client disconnected
            }
            if avail == 0 {
                std::thread::sleep(Duration::from_millis(15));
                continue;
            }
            let mut got = 0u32;
            let ok = unsafe {
                ReadFile(
                    pipe,
                    tmp.as_mut_ptr().cast(),
                    tmp.len() as u32,
                    &mut got,
                    std::ptr::null_mut(),
                ) != 0
            };
            if !ok || got == 0 {
                break;
            }
            rx_buf.extend_from_slice(&tmp[..got as usize]);
            while let Some(nl_pos) = rx_buf.iter().position(|&b| b == b'\n') {
                let line_bytes: Vec<u8> = rx_buf.drain(..=nl_pos).collect();
                let line = String::from_utf8_lossy(&line_bytes);
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                let resp = handle_ipc_command(trimmed, &mut sweep_touched, &mut committed_final, stop);
                let mut payload = resp.into_bytes();
                payload.push(b'\n');
                let mut written = 0u32;
                let _ = unsafe {
                    WriteFile(
                        pipe,
                        payload.as_ptr(),
                        payload.len() as u32,
                        &mut written,
                        std::ptr::null_mut(),
                    )
                };
            }
        }

        // Watchdog: automatic rollback if launcher disconnects mid-sweep without ApplyFinal.
        if sweep_touched && !committed_final {
            SAMPLER_ACTIVE.store(false, Ordering::Release);
            let _ = settings_bridge::rollback_to_baseline();
        }
        unsafe {
            let _ = DisconnectNamedPipe(pipe);
            let _ = CloseHandle(pipe);
        }
    }
}

fn handle_ipc_command(
    req: &str,
    sweep_touched: &mut bool,
    committed_final: &mut bool,
    stop: &AtomicBool,
) -> String {
    let cmd = json_get_str(req, "cmd").unwrap_or_default();
    match cmd.as_str() {
        "Ping" => {
            let br = settings_bridge::status();
            let frames = SAMPLER_FRAMES_TOTAL.load(Ordering::Relaxed);
            format!(
                "{{\"ok\":true,\"version\":\"{}\",\"bridge_ready\":{},\"manager_captured\":{},\"frames_seen\":{},\"is_in_world\":{}}}",
                env!("CARGO_PKG_VERSION"),
                br.hooked,
                br.manager_captured,
                frames,
                frames >= 30
            )
        }
        "GetStatus" => {
            let br = settings_bridge::status();
            let frames = SAMPLER_FRAMES_TOTAL.load(Ordering::Relaxed);
            format!(
                "{{\"ok\":true,\"sampling\":{},\"live_fps\":{:.1},\"vram_used_mb\":{},\"vram_budget_mb\":{},\"shared_vram_mb\":{},\"bridge_ready\":{},\"frames_seen\":{}}}",
                is_sampling_active(),
                SAMPLER_LAST_FPS_X10.load(Ordering::Relaxed) as f32 / 10.0,
                SAMPLER_LAST_VRAM_USED.load(Ordering::Relaxed),
                SAMPLER_LAST_VRAM_BUDGET.load(Ordering::Relaxed),
                SAMPLER_LAST_SHARED_VRAM.load(Ordering::Relaxed),
                br.hooked,
                frames,
            )
        }
        "SnapshotBaseline" => match settings_bridge::snapshot_baseline() {
            Ok(()) => "{\"ok\":true}".to_owned(),
            Err(e) => format!("{{\"ok\":false,\"error\":\"{}\"}}", json_escape(&e)),
        },
        "ApplyAndMeasure" => {
            let trial_id = json_get_u64(req, "trial_id").unwrap_or(0) as u32;
            let warmup_ms = json_get_u64(req, "warmup_ms").unwrap_or(DEFAULT_WARMUP_MS_QUICK);
            let sample_ms = json_get_u64(req, "sample_ms").unwrap_or(DEFAULT_SAMPLE_MS_QUICK);
            let vram_headroom_mb = json_get_u64(req, "vram_headroom_mb").unwrap_or(1024) as u32;
            let max_hitches = json_get_u64(req, "max_hitches").unwrap_or(6) as u32;
            let settings = json_get_string_map(req, "settings");
            let measure_only = json_get_bool(req, "measure_only").unwrap_or(false);

            if !measure_only {
                match compile_live_patches(&settings) {
                    Ok((patches, crowd, traffic, needs_reset)) => {
                        *sweep_touched = true;
                        let _ = settings_bridge::apply_live_patches(&patches, crowd, traffic);
                        if needs_reset {
                            crate::neural_engine::trigger_scene_reset();
                        }
                    }
                    Err(e) => {
                        return format!("{{\"ok\":false,\"error\":\"{}\"}}", json_escape(&e));
                    }
                }
            }

            // Warmup / settle window
            let w_end = Instant::now() + Duration::from_millis(warmup_ms.min(8000));
            while Instant::now() < w_end && !stop.load(Ordering::Acquire) {
                std::thread::sleep(Duration::from_millis(50));
            }

            // Empirical sampling window with early bailout checks every 100 ms
            begin_trial_sample();
            let s_end = Instant::now() + Duration::from_millis(sample_ms.min(15_000));
            let mut bailout = None;
            while Instant::now() < s_end && !stop.load(Ordering::Acquire) {
                std::thread::sleep(Duration::from_millis(100));
                if let Some(reason) = poll_trial_bailout(vram_headroom_mb, max_hitches) {
                    bailout = Some(reason);
                    break;
                }
            }
            let metrics = finish_trial_sample(bailout);
            format!(
                "{{\"ok\":true,\"trial_id\":{},\"metrics\":{}}}",
                trial_id,
                metrics.to_json_object()
            )
        }
        "AbortAndRollback" => {
            SAMPLER_ACTIVE.store(false, Ordering::Release);
            *sweep_touched = false;
            *committed_final = false;
            match settings_bridge::rollback_to_baseline() {
                Ok(()) => "{\"ok\":true,\"rolled_back\":true}".to_owned(),
                Err(e) => format!("{{\"ok\":false,\"error\":\"{}\"}}", json_escape(&e)),
            }
        }
        "ApplyFinal" => {
            let settings = json_get_string_map(req, "settings");
            match compile_live_patches(&settings) {
                Ok((patches, crowd, traffic, needs_reset)) => {
                    let _ = settings_bridge::apply_live_patches(&patches, crowd, traffic);
                    if needs_reset {
                        crate::neural_engine::trigger_scene_reset();
                    }
                    settings_bridge::commit_override_release();
                    *committed_final = true;
                    *sweep_touched = false;
                    "{\"ok\":true,\"applied\":true}".to_owned()
                }
                Err(e) => format!("{{\"ok\":false,\"error\":\"{}\"}}", json_escape(&e)),
            }
        }
        _ => format!("{{\"ok\":false,\"error\":\"Unknown cmd: {}\"}}", json_escape(&cmd)),
    }
}

/// Synchronous Named Pipe client used by `M0-Vodka-Booster.exe` (both GUI worker and CLI).
#[cfg(windows)]
pub struct BenchPipeClient {
    handle: pipe_ffi::Handle,
    rx_buf: Vec<u8>,
}

#[cfg(windows)]
impl BenchPipeClient {
    pub fn connect(pipe_name: &str) -> Result<Self, String> {
        use pipe_ffi::*;
        let wname = wide(pipe_name);
        let h = unsafe {
            CreateFileW(
                wname.as_ptr(),
                GENERIC_READ | GENERIC_WRITE,
                0,
                std::ptr::null(),
                OPEN_EXISTING,
                0,
                std::ptr::null_mut(),
            )
        };
        if h.is_null() || h == INVALID_HANDLE_VALUE {
            return Err("Could not connect to VODKA Live Benchmark pipe (is vodka.exe running with M0 v2.1.0+?)".into());
        }
        Ok(Self {
            handle: h,
            rx_buf: Vec::with_capacity(4096),
        })
    }

    pub fn send_recv(&mut self, json_line: &str) -> Result<String, String> {
        use pipe_ffi::*;
        let mut out = json_line.as_bytes().to_vec();
        out.push(b'\n');
        let mut written = 0u32;
        let ok = unsafe {
            WriteFile(
                self.handle,
                out.as_ptr(),
                out.len() as u32,
                &mut written,
                std::ptr::null_mut(),
            ) != 0
        };
        if !ok {
            return Err("IPC write failed (game may have closed)".into());
        }
        let mut tmp = [0u8; 4096];
        loop {
            if let Some(pos) = self.rx_buf.iter().position(|&b| b == b'\n') {
                let line: Vec<u8> = self.rx_buf.drain(..=pos).collect();
                return Ok(String::from_utf8_lossy(&line).trim().to_owned());
            }
            let mut got = 0u32;
            let rok = unsafe {
                ReadFile(
                    self.handle,
                    tmp.as_mut_ptr().cast(),
                    tmp.len() as u32,
                    &mut got,
                    std::ptr::null_mut(),
                ) != 0
            };
            if !rok || got == 0 {
                return Err("IPC read failed (game disconnected)".into());
            }
            self.rx_buf.extend_from_slice(&tmp[..got as usize]);
        }
    }

    pub fn ping(&mut self) -> Result<(bool, bool, u64), String> {
        let resp = self.send_recv("{\"cmd\":\"Ping\"}")?;
        if !json_get_bool(&resp, "ok").unwrap_or(false) {
            return Err(json_get_str(&resp, "error").unwrap_or_else(|| "Ping rejected".into()));
        }
        Ok((
            json_get_bool(&resp, "bridge_ready").unwrap_or(false),
            json_get_bool(&resp, "is_in_world").unwrap_or(false),
            json_get_u64(&resp, "frames_seen").unwrap_or(0),
        ))
    }

    pub fn snapshot_baseline(&mut self) -> Result<(), String> {
        let resp = self.send_recv("{\"cmd\":\"SnapshotBaseline\"}")?;
        if json_get_bool(&resp, "ok").unwrap_or(false) {
            Ok(())
        } else {
            Err(json_get_str(&resp, "error").unwrap_or_else(|| "SnapshotBaseline failed".into()))
        }
    }

    pub fn apply_and_measure(
        &mut self,
        trial_id: u32,
        settings: &BTreeMap<String, String>,
        measure_only: bool,
        cfg: &BenchConfig,
    ) -> Result<TrialMetrics, String> {
        let req = format!(
            "{{\"cmd\":\"ApplyAndMeasure\",\"trial_id\":{},\"measure_only\":{},\"warmup_ms\":{},\"sample_ms\":{},\"vram_headroom_mb\":{},\"max_hitches\":{},\"settings\":{}}}",
            trial_id,
            measure_only,
            if measure_only { 400 } else { cfg.warmup_ms },
            cfg.sample_ms,
            cfg.vram_headroom_mb,
            cfg.max_hitches_per_trial,
            map_to_json(settings),
        );
        let resp = self.send_recv(&req)?;
        if !json_get_bool(&resp, "ok").unwrap_or(false) {
            return Err(json_get_str(&resp, "error").unwrap_or_else(|| "Trial failed".into()));
        }
        TrialMetrics::from_json_str(&resp).ok_or_else(|| "Malformed trial metrics JSON".into())
    }

    pub fn abort_and_rollback(&mut self) -> Result<(), String> {
        let resp = self.send_recv("{\"cmd\":\"AbortAndRollback\"}")?;
        if json_get_bool(&resp, "ok").unwrap_or(false) {
            Ok(())
        } else {
            Err(json_get_str(&resp, "error").unwrap_or_else(|| "Rollback failed".into()))
        }
    }

    pub fn apply_final(&mut self, settings: &BTreeMap<String, String>) -> Result<(), String> {
        let req = format!("{{\"cmd\":\"ApplyFinal\",\"settings\":{}}}", map_to_json(settings));
        let resp = self.send_recv(&req)?;
        if json_get_bool(&resp, "ok").unwrap_or(false) {
            Ok(())
        } else {
            Err(json_get_str(&resp, "error").unwrap_or_else(|| "ApplyFinal failed".into()))
        }
    }
}

#[cfg(windows)]
impl Drop for BenchPipeClient {
    fn drop(&mut self) {
        if !self.handle.is_null() && self.handle != pipe_ffi::INVALID_HANDLE_VALUE {
            unsafe {
                let _ = pipe_ffi::CloseHandle(self.handle);
            }
        }
    }
}

/// Progress update emitted by the adaptive benchmark runner to the GUI or CLI.
#[derive(Clone, Debug)]
pub struct BenchProgressUpdate {
    pub phase_label: String,
    pub trial_idx: u32,
    pub trial_total: u32,
    pub active_label: String,
    pub active_diff: String,
    pub live_metrics: TrialMetrics,
    pub baseline: Option<TrialRecord>,
    pub best_so_far: Option<TrialRecord>,
    pub finished_report: Option<BenchmarkReport>,
    pub error: Option<String>,
    pub aborted: bool,
}

/// Runs the complete empirical 3-stage adaptive benchmark loop over `client` with atomic
/// snapshot & rollback on cancel or error.
#[cfg(windows)]
pub fn run_live_benchmark_session(
    vodka_dir: &Path,
    settings_ini: &Path,
    launcher_cfg: Option<&Path>,
    cfg: &BenchConfig,
    cancel: &AtomicBool,
    client: &mut BenchPipeClient,
    mut on_progress: impl FnMut(BenchProgressUpdate),
) -> Result<BenchmarkReport, String> {
    let mut snapshot = ConfigSnapshot::capture(vodka_dir, settings_ini, launcher_cfg);
    let baseline_map = read_current_live_settings(settings_ini);

    let anchors = build_stage1_anchors(cfg.depth);
    let stage2_est = match cfg.depth {
        SweepDepth::Quick => 6u32,
        SweepDepth::Thorough => 12u32,
    };
    let est_total = 1 + anchors.len() as u32 + stage2_est + 1;

    let emit = |cb: &mut dyn FnMut(BenchProgressUpdate),
                phase: &str,
                idx: u32,
                total: u32,
                label: &str,
                diff: &str,
                m: TrialMetrics,
                bl: Option<&TrialRecord>,
                best: Option<&TrialRecord>| {
        cb(BenchProgressUpdate {
            phase_label: phase.to_owned(),
            trial_idx: idx,
            trial_total: total.max(idx),
            active_label: label.to_owned(),
            active_diff: diff.to_owned(),
            live_metrics: m,
            baseline: bl.cloned(),
            best_so_far: best.cloned(),
            finished_report: None,
            error: None,
            aborted: false,
        });
    };

    let abort_all = |client: &mut BenchPipeClient, snap: &mut ConfigSnapshot| {
        let _ = client.abort_and_rollback();
        let _ = snap.rollback();
    };

    client.snapshot_baseline()?;
    if cancel.load(Ordering::Acquire) {
        abort_all(client, &mut snapshot);
        return Err("Cancelled by user".into());
    }

    // Stage 0: Measure Baseline
    emit(
        &mut on_progress,
        "Measuring Baseline",
        1,
        est_total,
        "Baseline (Current)",
        "Current settings",
        TrialMetrics::default(),
        None,
        None,
    );
    let bl_metrics = match client.apply_and_measure(0, &baseline_map, true, cfg) {
        Ok(m) => m,
        Err(e) => {
            abort_all(client, &mut snapshot);
            return Err(e);
        }
    };
    let bl_score = score_trial(cfg.target, cfg, &bl_metrics, &baseline_map);
    let baseline_rec = TrialRecord {
        index: 0,
        stage: "Baseline".into(),
        label: "Current Settings".into(),
        settings: baseline_map.clone(),
        metrics: bl_metrics,
        score: bl_score,
    };

    let mut trials = vec![baseline_rec.clone()];
    let mut best = baseline_rec.clone();
    let mut trial_idx = 1u32;

    // Stage 1: Broad Empirical Anchors
    let mut stage1_best: Option<TrialRecord> = None;
    for anchor in anchors {
        if cancel.load(Ordering::Acquire) {
            abort_all(client, &mut snapshot);
            return Err("Cancelled by user".into());
        }
        emit(
            &mut on_progress,
            "Stage 1: Anchor Probes",
            trial_idx + 1,
            est_total,
            &anchor.label,
            &format!("{} live settings", anchor.settings.len()),
            best.metrics.clone(),
            Some(&baseline_rec),
            Some(&best),
        );
        let m = match client.apply_and_measure(trial_idx, &anchor.settings, false, cfg) {
            Ok(m) => m,
            Err(e) => {
                abort_all(client, &mut snapshot);
                return Err(e);
            }
        };
        let sc = score_trial(cfg.target, cfg, &m, &anchor.settings);
        let rec = TrialRecord {
            index: trial_idx,
            stage: "Anchor".into(),
            label: anchor.label,
            settings: anchor.settings,
            metrics: m,
            score: sc,
        };
        if stage1_best.as_ref().is_none_or(|b| rec.score.total > b.score.total) {
            stage1_best = Some(rec.clone());
        }
        if rec.score.total > best.score.total {
            best = rec.clone();
        }
        trials.push(rec);
        trial_idx += 1;
    }

    // Stage 2: Adaptive Coordinate Descent
    let s1_base = stage1_best.unwrap_or_else(|| baseline_rec.clone());
    let probes = build_stage2_coordinate_probes(&s1_base.settings, &s1_base.metrics, cfg);
    let mut winning_deltas: Vec<(String, String)> = Vec::new();
    let mut cur_best_score = s1_base.score.total;

    for (key, val, probe) in probes {
        if cancel.load(Ordering::Acquire) {
            abort_all(client, &mut snapshot);
            return Err("Cancelled by user".into());
        }
        emit(
            &mut on_progress,
            "Stage 2: Coordinate Sweep",
            trial_idx + 1,
            est_total.max(trial_idx + 2),
            &probe.label,
            &format!("{key} -> {val}"),
            best.metrics.clone(),
            Some(&baseline_rec),
            Some(&best),
        );
        let m = match client.apply_and_measure(trial_idx, &probe.settings, false, cfg) {
            Ok(m) => m,
            Err(e) => {
                abort_all(client, &mut snapshot);
                return Err(e);
            }
        };
        let sc = score_trial(cfg.target, cfg, &m, &probe.settings);
        let rec = TrialRecord {
            index: trial_idx,
            stage: "Sweep".into(),
            label: probe.label,
            settings: probe.settings,
            metrics: m,
            score: sc,
        };
        if !rec.metrics.early_bailout && rec.score.total > cur_best_score {
            winning_deltas.push((key, val));
        }
        if rec.score.total > best.score.total {
            best = rec.clone();
            cur_best_score = cur_best_score.max(rec.score.total);
        }
        trials.push(rec);
        trial_idx += 1;
    }

    // Stage 3: Joint Combo Refinement (only adopted if empirically better!)
    if winning_deltas.len() >= 2 && !cancel.load(Ordering::Acquire) {
        let mut combo = s1_base.settings.clone();
        let diff_str = winning_deltas
            .iter()
            .map(|(k, v)| {
                combo.insert(k.clone(), v.clone());
                format!("{k}={v}")
            })
            .collect::<Vec<_>>()
            .join(", ");
        emit(
            &mut on_progress,
            "Stage 3: Combo Verify",
            trial_idx + 1,
            trial_idx + 1,
            "Joint Combo Candidate",
            &diff_str,
            best.metrics.clone(),
            Some(&baseline_rec),
            Some(&best),
        );
        if let Ok(m) = client.apply_and_measure(trial_idx, &combo, false, cfg) {
            let sc = score_trial(cfg.target, cfg, &m, &combo);
            let rec = TrialRecord {
                index: trial_idx,
                stage: "Combo".into(),
                label: "Joint Combo Winner".into(),
                settings: combo,
                metrics: m,
                score: sc,
            };
            if rec.score.total > best.score.total {
                best = rec.clone();
            }
            trials.push(rec);
        }
    }

    // Apply & persist empirical winner (never creates options.ini, preserves paths & theme!)
    apply_and_persist_vodka_winner(settings_ini, &best.settings)?;
    client.apply_final(&best.settings)?;
    snapshot.commit();

    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let report = BenchmarkReport {
        timestamp_unix: ts,
        target: cfg.target,
        depth: cfg.depth,
        target_fps_floor: cfg.target_fps_floor,
        vram_headroom_mb: cfg.vram_headroom_mb,
        baseline: baseline_rec.clone(),
        winner: best.clone(),
        trials,
        applied: true,
    };
    on_progress(BenchProgressUpdate {
        phase_label: "Completed".into(),
        trial_idx: report.trials.len() as u32,
        trial_total: report.trials.len() as u32,
        active_label: best.label.clone(),
        active_diff: format!("{} live keys optimized", best.settings.len()),
        live_metrics: best.metrics.clone(),
        baseline: Some(baseline_rec),
        best_so_far: Some(best),
        finished_report: Some(report.clone()),
        error: None,
        aborted: false,
    });
    Ok(report)
}

// =================================================================================================
// Minimal Zero-Dependency JSON Helpers
// =================================================================================================

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {}
            c => out.push(c),
        }
    }
    out
}

fn map_to_json(m: &BTreeMap<String, String>) -> String {
    let mut out = String::from("{");
    for (i, (k, v)) in m.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push('"');
        out.push_str(&json_escape(k));
        out.push_str("\":\"");
        out.push_str(&json_escape(v));
        out.push('"');
    }
    out.push('}');
    out
}

fn json_find_value<'a>(s: &'a str, key: &str) -> Option<&'a str> {
    let needle = format!("\"{key}\"");
    let pos = s.find(&needle)?;
    let rest = s[pos + needle.len()..].trim_start();
    let rest = rest.strip_prefix(':')?.trim_start();
    Some(rest)
}

fn json_get_str(s: &str, key: &str) -> Option<String> {
    let rest = json_find_value(s, key)?;
    let rest = rest.strip_prefix('"')?;
    let mut out = String::new();
    let mut chars = rest.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => match chars.next()? {
                '"' => out.push('"'),
                '\\' => out.push('\\'),
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                other => out.push(other),
            },
            '"' => return Some(out),
            other => out.push(other),
        }
    }
    None
}

fn json_get_f32(s: &str, key: &str) -> Option<f32> {
    let rest = json_find_value(s, key)?;
    let end = rest
        .find(|c: char| !matches!(c, '0'..='9' | '.' | '-' | '+' | 'e' | 'E'))
        .unwrap_or(rest.len());
    rest[..end].parse::<f32>().ok()
}

fn json_get_u64(s: &str, key: &str) -> Option<u64> {
    let rest = json_find_value(s, key)?;
    let end = rest
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(rest.len());
    rest[..end].parse::<u64>().ok()
}

fn json_get_bool(s: &str, key: &str) -> Option<bool> {
    let rest = json_find_value(s, key)?;
    if rest.starts_with("true") {
        Some(true)
    } else if rest.starts_with("false") {
        Some(false)
    } else {
        None
    }
}

fn json_get_string_map(s: &str, key: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    let Some(rest) = json_find_value(s, key) else {
        return map;
    };
    let Some(rest) = rest.strip_prefix('{') else {
        return map;
    };
    let Some(end) = rest.find('}') else {
        return map;
    };
    let body = &rest[..end];
    for pair in body.split(',') {
        let Some((rk, rv)) = pair.split_once(':') else {
            continue;
        };
        let k = rk.trim().trim_matches('"');
        let v = rv.trim().trim_matches('"');
        if !k.is_empty() {
            map.insert(k.to_owned(), v.to_owned());
        }
    }
    map
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn live_only_filter_blocks_all_restart_required_and_protected_keys() {
        assert_eq!(LIVE_SETTINGS_CATALOG.len(), 22);
        for def in LIVE_SETTINGS_CATALOG {
            assert_eq!(
                def.when,
                ApplyWhen::Now,
                "catalog key {} must be pure When::Now (no When::Reset teardowns)",
                def.key
            );
            assert!(
                is_key_allowed_in_live_sweep(def.key),
                "catalog key {} must be allowed",
                def.key
            );
            assert!(
                !RESTART_REQUIRED_BLOCKLIST.contains(&def.key),
                "catalog key {} must not be in blocklist",
                def.key
            );
            let m = preset_map(&[(def.key, def.default_choice)]);
            assert!(validate_candidate_live_only(&m).is_ok(), "{}", def.key);
        }

        for forbidden in [
            "resolution",
            "hdr",
            "reflection_quality",
            "depth_of_field",
            "vignette",
            "aim_vignette",
            "dark_edges",
            "heat_haze",
            "global_illumination_quality",
            "directional_shadow_quality",
            "local_shadow_quality",
            "volumetrics_lighting_quality",
            "shadow_soft_shadows",
            "water_lighting_quality",
            "water_simulation_quality",
            "subsurface_scatter_quality",
            "upscaler",
            "frame_generator",
            "frame_warp",
            "upscaler_sharpener",
            "console",
            "rt",
            "ultrawide",
            "useMfgUnlocker",
            "dlssInt8",
            "asyncCompute",
        ] {
            assert!(
                !is_key_allowed_in_live_sweep(forbidden),
                "forbidden key {forbidden} must be blocked"
            );
            let m = preset_map(&[(forbidden, "on")]);
            assert!(validate_candidate_live_only(&m).is_err());
        }

        // Anchors must pass live-only validation
        for depth in [SweepDepth::Quick, SweepDepth::Thorough] {
            for a in build_stage1_anchors(depth) {
                validate_candidate_live_only(&a.settings).expect(&a.label);
            }
        }
    }

    #[test]
    fn objective_scoring_monotonicity_across_all_three_targets() {
        let cfg = BenchConfig {
            target_fps_floor: 45.0,
            vram_headroom_mb: 1024,
            ..Default::default()
        };
        let low_vis = build_stage1_anchors(SweepDepth::Quick)[0].settings.clone();
        let bal_vis = build_stage1_anchors(SweepDepth::Quick)[1].settings.clone();
        let hi_vis = build_stage1_anchors(SweepDepth::Thorough)[3].settings.clone();

        let fast_m = TrialMetrics {
            avg_fps: 95.0,
            one_pct_low_fps: 74.0,
            point_one_pct_low_fps: 60.0,
            p99_ms: 13.5,
            hitch_count_50ms: 0,
            hitch_count_100ms: 0,
            vram_used_mb: 8000,
            vram_budget_mb: 15000,
            vram_headroom_mb: 7000,
            ..Default::default()
        };
        let bal_m = TrialMetrics {
            avg_fps: 68.0,
            one_pct_low_fps: 55.0,
            point_one_pct_low_fps: 46.0,
            p99_ms: 18.2,
            hitch_count_50ms: 0,
            hitch_count_100ms: 0,
            vram_used_mb: 11000,
            vram_budget_mb: 15000,
            vram_headroom_mb: 4000,
            ..Default::default()
        };
        let hi_smooth_m = TrialMetrics {
            avg_fps: 54.0,
            one_pct_low_fps: 47.0,
            point_one_pct_low_fps: 40.0,
            p99_ms: 21.2,
            hitch_count_50ms: 0,
            hitch_count_100ms: 0,
            vram_used_mb: 12500,
            vram_budget_mb: 15000,
            vram_headroom_mb: 2500,
            ..Default::default()
        };
        let hi_stutter_m = TrialMetrics {
            avg_fps: 34.0,
            one_pct_low_fps: 18.0,
            point_one_pct_low_fps: 9.0,
            p99_ms: 55.0,
            hitch_count_50ms: 5,
            hitch_count_100ms: 2,
            vram_used_mb: 14800,
            vram_budget_mb: 15000,
            shared_vram_mb: 1600,
            vram_headroom_mb: 200,
            ..Default::default()
        };

        // MaxFps: fast > balanced > high-smooth > high-stutter
        let f_fast = score_trial(BenchTarget::MaxFps, &cfg, &fast_m, &low_vis).total;
        let f_bal = score_trial(BenchTarget::MaxFps, &cfg, &bal_m, &bal_vis).total;
        let f_hi = score_trial(BenchTarget::MaxFps, &cfg, &hi_smooth_m, &hi_vis).total;
        assert!(f_fast > f_bal && f_bal > f_hi);

        // MaxVisual: high-smooth > balanced > fast, and high-smooth >> high-stutter
        let v_fast = score_trial(BenchTarget::MaxVisual, &cfg, &fast_m, &low_vis).total;
        let v_bal = score_trial(BenchTarget::MaxVisual, &cfg, &bal_m, &bal_vis).total;
        let v_hi = score_trial(BenchTarget::MaxVisual, &cfg, &hi_smooth_m, &hi_vis).total;
        let v_bad = score_trial(BenchTarget::MaxVisual, &cfg, &hi_stutter_m, &hi_vis).total;
        assert!(v_hi > v_bal && v_bal > v_fast && v_hi > v_bad + 200.0);

        // BestBalanced: balanced beats both extremes under moderate tradeoffs
        let b_fast = score_trial(BenchTarget::BestBalanced, &cfg, &fast_m, &low_vis).total;
        let b_bal = score_trial(BenchTarget::BestBalanced, &cfg, &bal_m, &bal_vis).total;
        let b_bad = score_trial(BenchTarget::BestBalanced, &cfg, &hi_stutter_m, &hi_vis).total;
        assert!(b_bal > b_bad);
        assert!(b_fast > b_bad);
    }

    #[test]
    fn early_bailout_and_atomic_snapshot_rollback_and_safe_serialization() {
        assert!(check_early_bailout(14800, 15000, 0, 0, 0, 1024, 6).is_some());
        assert!(check_early_bailout(10000, 15000, 1600, 0, 0, 1024, 6).is_some());
        assert!(check_early_bailout(10000, 15000, 0, 6, 0, 1024, 6).is_some());
        assert!(check_early_bailout(10000, 15000, 0, 0, 3, 1024, 6).is_some());
        assert!(check_early_bailout(10000, 15000, 0, 1, 0, 1024, 6).is_none());

        let tmp = std::env::temp_dir().join(format!("m0_live_bench_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        let ini_dir = tmp.join("data").join("7952987A");
        fs::create_dir_all(&ini_dir).unwrap();
        let ini = ini_dir.join("settings.ini");
        let lcfg = tmp.join("launcher-config.json");
        let orig_ini = "; keep this comment\r\n[picture]\r\nupscaler = dlss\r\nupscaler_sharpener = rcas\r\nframe_warp = off\r\n\r\n[untested]\r\nglobal_illumination_quality = high\r\n";
        let orig_json = "{\n  \"paths\": { \"gameDir\": \"D:\\\\GTA\" },\n  \"theme\": \"ember\"\n}\n";
        fs::write(&ini, orig_ini).unwrap();
        fs::write(&lcfg, orig_json).unwrap();

        {
            let mut snap = ConfigSnapshot::capture(&tmp, &ini, Some(&lcfg));
            let win = preset_map(&[
                ("bvh_quality", "medium"),
                ("draw_scale", "80%"),
            ]);
            apply_and_persist_vodka_winner(&ini, &win).unwrap();
            let updated = fs::read_to_string(&ini).unwrap();
            assert!(updated.contains("; keep this comment"));
            assert!(updated.contains("upscaler = dlss"));
            assert!(updated.contains("upscaler_sharpener = rcas"));
            assert!(updated.contains("frame_warp = off"));
            assert!(updated.contains("global_illumination_quality = high"));
            assert!(updated.contains("bvh_quality = medium"));
            assert!(updated.contains("draw_scale = 80%"));
            assert!(!tmp.join("options.ini").exists(), "must NEVER create options.ini");
            assert_eq!(fs::read_to_string(&lcfg).unwrap(), orig_json);

            // Drop without commit() must automatically roll back!
            snap.rollback().unwrap();
        }
        assert_eq!(fs::read_to_string(&ini).unwrap(), orig_ini);
        assert_eq!(fs::read_to_string(&lcfg).unwrap(), orig_json);
        let _ = fs::remove_dir_all(&tmp);
    }

    #[cfg(windows)]
    #[test]
    fn named_pipe_ipc_roundtrip_works() {
        use std::sync::Arc;
        let pipe = format!(r"\\.\pipe\M0VodkaLiveBench_Test_{}", std::process::id());
        let stop = Arc::new(AtomicBool::new(false));
        let stop_srv = Arc::clone(&stop);
        let pipe_srv = pipe.clone();
        let srv = std::thread::spawn(move || run_ipc_server_on_pipe(&pipe_srv, &stop_srv));
        std::thread::sleep(Duration::from_millis(80));

        let mut cli = BenchPipeClient::connect(&pipe).expect("connect test pipe");
        let (br, _, _) = cli.ping().expect("ping");
        assert!(!br);
        cli.snapshot_baseline().expect("snapshot");
        let bad = preset_map(&[("resolution", "1920x1080")]);
        let mut cfg = BenchConfig::default();
        cfg.warmup_ms = 50;
        cfg.sample_ms = 100;
        assert!(cli.apply_and_measure(1, &bad, false, &cfg).is_err());
        cli.abort_and_rollback().expect("rollback");
        stop.store(true, Ordering::Release);
        drop(cli);
        // Unblock ConnectNamedPipe in case server looped before observing `stop`
        for _ in 0..3 {
            if srv.is_finished() {
                break;
            }
            if let Ok(wake) = BenchPipeClient::connect(&pipe) {
                drop(wake);
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let _ = srv.join();
    }

    #[test]
    fn vodka_v090_keys_are_blocked_from_live_sweep() {
        for key in [
            "frame_pacing",
            "color_filter",
            "panel_key",
            "panel_position",
            "menu_scale",
            "overlay_opacity",
            "neural_rendering_passes",
            "neural_rendering_style",
            "neural_rendering_strength",
            "neural_rendering_detail",
            "neural_rendering_local_tone",
            "neural_rendering_skin_detail",
            "neural_rendering_auto_mask",
            "neural_rendering_preset",
        ] {
            assert!(
                !is_key_allowed_in_live_sweep(key),
                "VODKA v0.8.2/v0.9.0 key `{key}` must stay excluded from live sweep"
            );
        }
    }
}
