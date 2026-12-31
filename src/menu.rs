//! Menyoo-DX12-inspired menu state machine for `larp-boost-dx12` (`v2.0.1`).
//!
//! 100% tailored to Larp (`larp.exe`, `options.ini`, `data\7952987A\settings.ini`,
//! `series-x.cmd` / `series-s.cmd`, `fix-nvidia-heap.cmd`, `larp zip-logs`, and live F10 sync).

use std::time::{Duration, Instant};

use crate::config::{
    BoostConfig, DELIVER_VEH_VK_CHOICES, HardwareProfile, OPEN_VK_CHOICES, SmartPreset,
    TRAINER_VK_CHOICES, WAYPOINT_VK_CHOICES, resolve_stuff_dir, vk_display_name,
};
use crate::governor;
use crate::injector;
use crate::neural_engine;
use crate::telemetry;

pub const MAX_VISIBLE_ROWS: usize = 12;

// Exact 1920x1080 Vice Glass canvas geometry shared with `render.rs` for pixel-accurate mouse hit-testing.
pub const MENU_X: i32 = 40;
pub const MENU_Y: i32 = 44;
pub const MENU_W: i32 = 548;
pub const MENU_BANNER_H: i32 = 56;
pub const MENU_SUB_H: i32 = 32;
pub const DLSS5_SUBTAB_H: i32 = 34;
pub const MENU_ROW_H: i32 = 40;
pub const INFO_X: i32 = MENU_X + MENU_W + 8;
pub const INFO_W: i32 = 404;

// Interactive AUTO-TUNED / Preset chip at top-right of the compact header bar.
pub const PRESET_CHIP_W: i32 = 100;
pub const PRESET_CHIP_H: i32 = 26;
pub const PRESET_CHIP_X: i32 = MENU_X + MENU_W - PRESET_CHIP_W - 12;
pub const PRESET_CHIP_Y: i32 = MENU_Y + 15;

// Segmented BOOST | TRAINER pill immediately left of the Preset chip.
pub const TAB_BOOST_W: i32 = 72;
pub const TAB_TRAINER_W: i32 = 92;
pub const TAB_SWITCH_H: i32 = 26;
pub const TAB_SWITCH_W: i32 = TAB_BOOST_W + TAB_TRAINER_W;
pub const TAB_SWITCH_X: i32 = PRESET_CHIP_X - TAB_SWITCH_W - 8;
pub const TAB_SWITCH_Y: i32 = MENU_Y + 15;

// Hybrid slider geometry inside rows (right-aligned value + 84px draggable gradient track).
pub const SLIDER_TRACK_W: i32 = 84;
pub const SLIDER_VAL_RESERVE: i32 = 102;

/// Categorized sub-tab labels for `SubmenuId::Dlss5Engine` (eliminating 23-item flat scrolling).
pub const DLSS5_SUBTABS: [&str; 4] = ["Neural Engine", "Boost & FG", "Display & HDR", "Presets"];
/// AMD-tailored sub-tab labels for `SubmenuId::Dlss5Engine` on Radeon GPUs.
pub const AMD_HUB_SUBTABS: [&str; 4] = ["AMD Hub", "FSR & FG", "HDR & Shield", "Profiles"];

// Segregated sub-tab bars for major Built-In GTA VI Trainer pages (Q/E, [/], LT/RT, mouse click).
pub const TRAINER_HOME_SUBTABS: [&str; 4] = ["All", "Player", "Ride & Gun", "World"];
pub const TRAINER_PLAYER_SUBTABS: [&str; 4] =
    ["Vitals & Law", "Superpowers", "Survival", "Camera & Scale"];
pub const TRAINER_VEHICLES_SUBTABS: [&str; 3] = ["Catalog", "Spawn Setup", "Garage & Clean"];
pub const TRAINER_CUSTOMS_SUBTABS: [&str; 4] =
    ["Garage & Tune", "Power & Air", "Paint & Neon", "Doors & Locks"];
pub const TRAINER_WEAPONS_SUBTABS: [&str; 3] = ["Armory & Ammo", "Combat Mods", "Special & Fun"];
pub const TRAINER_TELEPORT_SUBTABS: [&str; 3] = ["Quick & FreeCam", "World Atlas", "Bookmarks"];
pub const TRAINER_WORLD_SUBTABS: [&str; 4] = ["Map & Time", "Weather & Sky", "Physics", "Population"];
pub const TRAINER_PEDS_SUBTABS: [&str; 3] = ["Bodyguards", "Ped Spawner", "World Chaos"];
pub const TRAINER_WARDROBE_SUBTABS: [&str; 4] =
    ["Studios", "Fitting & Rules", "Quick Actions", "Fursuit Mod"];

#[derive(Clone, Debug)]
pub enum DeferredIo {
    None,
    SaveIniSilent(BoostConfig),
    SaveAndSyncOptionsSilent(BoostConfig, HardwareProfile),
    SaveIniWithToast(BoostConfig),
    SaveCustomSlot(BoostConfig, u8),
    LoadCustomSlot(u8, HardwareProfile),
    SyncLarpFiles(BoostConfig, HardwareProfile),
    SyncAndRestartLarp(BoostConfig, HardwareProfile),
    LaunchNvidiaHeapFix,
    ZipSanitizedLogs,
    LaunchNeuralScreen,
    LaunchZroxMod,
    CheckGithubUpdateNow,
    InstallGithubUpdateNow,
    OpenReleasePage(String),
    ApplyAmdF10Profile(bool),
    OptimizeOptiScalerV10(BoostConfig, HardwareProfile),
    DisableLarpF10Fg,
}

/// Returns `Some(2..=6)` whenever Larp's native F10 Frame Generation is active (either live in
/// `settings.ini` / `LARP_FRAME_GENERATION` OR scheduled by the selected F10 picture profile such
/// as Series X Max RT 4x FG), locking M0's built-in DLSS 5 Frame Gen OFF so double-FG can NEVER run.
fn larp_fg_lock_multiplier(cfg: &BoostConfig, hw: &HardwareProfile) -> Option<u32> {
    match injector::live_framegen_state() {
        injector::LarpFgLiveState::Active(m) if m >= 2 => Some(m),
        // Live settings.ini explicitly shows Larp F10 FG is OFF -> unlock immediately even if
        // M0Config.ini still remembers a Series X RT preset (`f10_picture_target=6`)!
        injector::LarpFgLiveState::ExplicitlyOff | injector::LarpFgLiveState::Active(_) => None,
        // No settings.ini on disk yet (fresh install / tests): fall back to configured F10 target.
        injector::LarpFgLiveState::Unknown => cfg.f10_picture_target.expected_larp_fg_mult(cfg, hw),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubmenuId {
    Main,
    Presets,
    Dlss5Engine,
    LiveGovernor,
    EngineSpeedups,
    VramManager,
    VisualsQol,
    PictureStudio,
    HudThemes,
    Diagnostics,

    // Built-In GTA VI 1.0.2.1 Trainer (v4.0.0+)
    TrainerHome,
    TrainerPicture,
    TrainerPresets,
    TrainerPlayer,
    TrainerProfile,
    TrainerProtagSwap,
    TrainerProtagRoster,
    TrainerCustomChars,
    TrainerAnimals,
    TrainerMoney,
    TrainerVehicles,
    TrainerVehicleCustoms,
    TrainerVehicleCustomize,
    TrainerVehicleCustomizeMore,
    TrainerRegisteredVehicles,
    TrainerWeapons,
    TrainerWeaponArmory,
    TrainerWeaponLoadouts,
    TrainerTeleport,
    TrainerWorld,
    TrainerPeds,
    TrainerGoofyHub,
    TrainerChaosRoulette,
    TrainerFloridaMan,
    TrainerCursedRides,
    TrainerBlackMarket,
    TrainerFlashmobArsenal,
    TrainerDisasters,
    TrainerWardrobeHub,
    TrainerClothingTops,
    TrainerClothingBottoms,
    TrainerClothingHeadwear,
    TrainerClothingFootwear,
    TrainerClothingBrowser,
    TrainerOutfitsManager,
    TrainerGroomingStudio,
    TrainerBodyStudio,
    TrainerTattooStudio,
    TrainerEquippedParts,
    TrainerStatus,
}

impl SubmenuId {
    #[inline]
    pub fn is_trainer(self) -> bool {
        matches!(
            self,
            Self::TrainerHome
                | Self::TrainerPicture
                | Self::TrainerPresets
                | Self::TrainerPlayer
                | Self::TrainerProfile
                | Self::TrainerProtagSwap
                | Self::TrainerProtagRoster
                | Self::TrainerCustomChars
                | Self::TrainerAnimals
                | Self::TrainerMoney
                | Self::TrainerVehicles
                | Self::TrainerVehicleCustoms
                | Self::TrainerVehicleCustomize
                | Self::TrainerVehicleCustomizeMore
                | Self::TrainerRegisteredVehicles
                | Self::TrainerWeapons
                | Self::TrainerWeaponArmory
                | Self::TrainerWeaponLoadouts
                | Self::TrainerTeleport
                | Self::TrainerWorld
                | Self::TrainerPeds
                | Self::TrainerGoofyHub
                | Self::TrainerChaosRoulette
                | Self::TrainerFloridaMan
                | Self::TrainerCursedRides
                | Self::TrainerBlackMarket
                | Self::TrainerFlashmobArsenal
                | Self::TrainerDisasters
                | Self::TrainerWardrobeHub
                | Self::TrainerClothingTops
                | Self::TrainerClothingBottoms
                | Self::TrainerClothingHeadwear
                | Self::TrainerClothingFootwear
                | Self::TrainerClothingBrowser
                | Self::TrainerOutfitsManager
                | Self::TrainerGroomingStudio
                | Self::TrainerBodyStudio
                | Self::TrainerTattooStudio
                | Self::TrainerEquippedParts
                | Self::TrainerStatus
        )
    }

    #[inline]
    pub fn is_wardrobe_preview_submenu(self) -> bool {
        matches!(
            self,
            Self::TrainerClothingTops
                | Self::TrainerClothingBottoms
                | Self::TrainerClothingHeadwear
                | Self::TrainerClothingFootwear
                | Self::TrainerClothingBrowser
                | Self::TrainerOutfitsManager
                | Self::TrainerGroomingStudio
                | Self::TrainerTattooStudio
        )
    }

    #[inline]
    pub fn is_root(self) -> bool {
        matches!(self, Self::Main | Self::TrainerHome)
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Main => "M0 MOD MENU",
            Self::Presets => "PRESETS & AUTO",
            Self::Dlss5Engine => "DLSS 5 ENGINE",
            Self::LiveGovernor => "CPU & THREADS",
            Self::EngineSpeedups => "ENGINE & NVME",
            Self::VramManager => "VRAM & RT",
            Self::VisualsQol => "VISUALS & INPUT",
            Self::PictureStudio | Self::TrainerPicture => "PICTURE & VISUALS",
            Self::HudThemes => "HUD & THEMES",
            Self::Diagnostics => "DIAGNOSTICS",
            Self::TrainerHome => "M0 TRAINER",
            Self::TrainerPresets => "TRAINER PRESETS",
            Self::TrainerPlayer => "PLAYER & POWERS",
            Self::TrainerProfile => "CRIMINAL PROFILE",
            Self::TrainerProtagSwap => "PROTAGONIST SWAP",
            Self::TrainerProtagRoster => "STORY ROSTER (312+)",
            Self::TrainerCustomChars => "CUSTOM CHARACTERS",
            Self::TrainerAnimals => "PLAY AS ANIMALS",
            Self::TrainerMoney => "MONEY & CASH",
            Self::TrainerVehicles => "VEHICLE SPAWNER",
            Self::TrainerVehicleCustoms => "VEHICLE CUSTOMS",
            Self::TrainerVehicleCustomize => "CUSTOMIZE THIS CAR",
            Self::TrainerVehicleCustomizeMore => "MORE PARTS",
            Self::TrainerRegisteredVehicles => "MY REGISTERED VEHICLES",
            Self::TrainerWeapons => "WEAPONS & FUN",
            Self::TrainerWeaponArmory => "WEAPON SELECTOR",
            Self::TrainerWeaponLoadouts => "WEAPON LOADOUTS",
            Self::TrainerTeleport => "TELEPORT ATLAS",
            Self::TrainerWorld => "WORLD & WEATHER",
            Self::TrainerPeds => "SQUAD & CHAOS",
            Self::TrainerGoofyHub => "GOOFY & SHADY",
            Self::TrainerChaosRoulette => "CHAOS ROULETTE",
            Self::TrainerFloridaMan => "FLORIDA MAN",
            Self::TrainerCursedRides => "CURSED RIDES",
            Self::TrainerBlackMarket => "SHADY MARKET",
            Self::TrainerFlashmobArsenal => "FLASHMOBS & FUN",
            Self::TrainerDisasters => "DISASTERS",
            Self::TrainerWardrobeHub => "WARDROBE & BODY",
            Self::TrainerClothingTops => "TOPS & OUTERWEAR",
            Self::TrainerClothingBottoms => "BOTTOMS & UNDERWEAR",
            Self::TrainerClothingHeadwear => "HEADWEAR & FACE",
            Self::TrainerClothingFootwear => "FOOTWEAR & GEAR",
            Self::TrainerClothingBrowser => "ALL CLOTHING",
            Self::TrainerOutfitsManager => "OUTFITS & SAVES",
            Self::TrainerGroomingStudio => "HAIR & GROOMING",
            Self::TrainerBodyStudio => "BODY MOD STUDIO",
            Self::TrainerTattooStudio => "TATTOO STUDIO",
            Self::TrainerEquippedParts => "FIT & WORN PARTS",
            Self::TrainerStatus => "TRAINER ENGINE",
        }
    }

    pub fn breadcrumb(self) -> &'static str {
        match self {
            Self::Main => "M0 BOOST HOME  •  [TAB] TRAINER",
            Self::Presets => "AUTO-TUNE, PRESETS & SLOTS",
            Self::Dlss5Engine => "DLSS 5 NEURAL ENGINE",
            Self::LiveGovernor => "CPU & THREAD GOVERNOR",
            Self::EngineSpeedups => "ENGINE & DIRECTSTORAGE",
            Self::VramManager => "VRAM & RAY TRACING",
            Self::VisualsQol => "VISUALS & CONTROLS",
            Self::PictureStudio | Self::TrainerPicture => "NO BLUR, SHARPENING, DE-HAZE & COLOR STUDIO",
            Self::HudThemes => "HUD & THEMES",
            Self::Diagnostics => "HARDWARE & LIVE DIAGNOSTICS",
            Self::TrainerHome => "M0 TRAINER HOME  •  [TAB] BOOST",
            Self::TrainerPresets => "SAVE, LOAD & AUTO-APPLY TRAINER TOGGLES",
            Self::TrainerPlayer => "PLAYER & SUPERPOWERS",
            Self::TrainerProfile => "CRIMINAL PROFILE (TEMPERAMENT) & RELATIONSHIP",
            Self::TrainerProtagSwap => "PROTAGONIST SWAP  •  ALPHA 2.0",
            Self::TrainerProtagRoster => "312+ STORY CHARACTERS  •  ALPHA 2.0",
            Self::TrainerCustomChars => "CUSTOM CHARACTER PACKS & OUTFITS",
            Self::TrainerAnimals => "ANIMAL MORPH, PETS & RIDING",
            Self::TrainerMoney => "STORY MODE CASH",
            Self::TrainerVehicles => "LIVE VEHICLE SPAWNER",
            Self::TrainerVehicleCustoms => "VEHICLE CUSTOMS & MODS",
            Self::TrainerVehicleCustomize => "EVERY PAINT & THIS CAR'S PARTS",
            Self::TrainerVehicleCustomizeMore => "EVERY OTHER PART THIS CAR HAS",
            Self::TrainerRegisteredVehicles => "PERSONAL CARS, BIKES, BOATS & AIRCRAFT",
            Self::TrainerWeapons => "ARSENAL & FUN GUNS",
            Self::TrainerWeaponArmory => "SELECT & EQUIP ANY WEAPON",
            Self::TrainerWeaponLoadouts => "READY-MADE KITS & YOUR OWN LOADOUTS",
            Self::TrainerTeleport => "TELEPORT & WORLD ATLAS",
            Self::TrainerWorld => "TIME, WEATHER & PHYSICS",
            Self::TrainerPeds => "BODYGUARDS, NPCS & CHAOS",
            Self::TrainerGoofyHub => "M0 CHAOS & GOOFY SANDBOX",
            Self::TrainerChaosRoulette => "M0 CHAOS ROULETTE & META",
            Self::TrainerFloridaMan => "FLORIDA MAN & BODY FREAK-SHOW",
            Self::TrainerCursedRides => "CURSED RIDES & CAR MAYHEM",
            Self::TrainerBlackMarket => "SHADY BLACK MARKET & TRIPS",
            Self::TrainerFlashmobArsenal => "DANCE FLASHMOBS & JOKE ARSENAL",
            Self::TrainerDisasters => "RAINBOMIZER & STREET DISASTERS",
            Self::TrainerWardrobeHub => "SEGREGATED CLOTHING, PREVIEW & BODY",
            Self::TrainerClothingTops => "SHIRTS, TEES, JACKETS, HOODIES & DRESSES",
            Self::TrainerClothingBottoms => "PANTS, SHORTS, SKIRTS, BRAS & SWIMWEAR",
            Self::TrainerClothingHeadwear => "HATS, BEANIES, SHADES & MASKS",
            Self::TrainerClothingFootwear => "SNEAKERS, BOOTS, BAGS, WATCHES & GLOVES",
            Self::TrainerClothingBrowser => "ALL 9,987 WARDROBE ITEMS (UNIFIED)",
            Self::TrainerOutfitsManager => "SEGREGATED FULL OUTFITS & SAVED LOOKS",
            Self::TrainerGroomingStudio => "HAIRSTYLES, COLORS & FACIAL HAIR",
            Self::TrainerBodyStudio => "PRESETS, PHYSIQUE & 27-AXIS SCULPTOR",
            Self::TrainerTattooStudio => "1,458 TATTOOS BY AREA & SUB-ZONE",
            Self::TrainerEquippedParts => "FIT ADJUSTMENTS, QUICK CLEAR & WORN PARTS",
            Self::TrainerStatus => "HOOK & ENGINE STATUS",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApplyMode {
    LiveInstant,
    PreDeviceAuto,
    SyncSettings,
    Action,
    Info,
}

impl ApplyMode {
    pub fn badge(self) -> &'static str {
        match self {
            Self::LiveInstant => "LIVE",
            Self::PreDeviceAuto => "AUTO ON LAUNCH",
            Self::SyncSettings => "NEXT LAUNCH",
            Self::Action => "ACTION",
            Self::Info => "STATUS",
        }
    }
}

#[derive(Clone, Debug)]
pub enum ItemRight {
    None,
    Submenu,
    SubmenuBadge(String, bool),
    Toggle(bool),
    Value(String),
    /// Hybrid gradient progress slider (`0.0..=1.0`) + `<` `>` stepper + monospace value readout.
    Slider {
        text: String,
        fraction: f32,
    },
    /// Segmented multi-option enum selector with visual step dots (`index` of `count`).
    Segmented {
        text: String,
        index: usize,
        count: usize,
    },
    StatusOk(String, bool),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemAction {
    None,
    OpenSubmenu(SubmenuId),
    AutoTuneForHardware,
    AutoTuneWithF10Sync,
    ApplyPreset(SmartPreset),
    CycleF10PictureTarget,
    SaveSlot(u8),
    LoadSlot(u8),

    // Built-In DLSS 5 Neural Rendering & FG Engine (v3.1.0)
    ToggleDlss5Enabled,
    CommitDlss5Restart,
    ApplyDlss5Balanced,
    ApplyDlss5MaxFps,
    ApplyDlss5PostNrFg,
    ApplyDlss5CinemaHdr,
    ApplyDlss5LowVramSafe,
    ApplyDlss5CascadeBalanced,
    CycleDlss5CaptureMode,
    CycleDlss5InputCap,
    CycleDlss5Profile,
    CycleDlss5Style,
    CycleDlss5Intensity,
    CycleDlss5LocalTone,
    CycleDlss5LocalStructure,
    CycleDlss5SkinStructure,
    CycleDlss5WorkScale,
    CycleDlss5Interval,
    CycleDlss5NrPasses,
    ToggleDlss5Stabilizer,
    CycleDlss5FgMult,
    ToggleDlss5FgLite,
    DisableLarpF10Fg,
    CycleDlss5SplitWipe,
    CycleDlss5HdrMode,
    CycleDlss5ArchSpoof,
    ToggleDlss5PauseClarity,
    CycleDlss5TransferStrength,
    CycleDlss5ColourStrength,
    ToggleDlss5SkinProtection,
    ToggleDlss5PresrSpatialComp,
    CycleDlss5NrPreset,
    ToggleDlss5PhaseProfiler,
    CycleDlss5LensExposure,
    CycleDlss5LensContrast,
    CycleDlss5LensSaturation,
    CycleDlss5LensWarmth,
    CycleDlss5LensTint,
    CycleDlss5StabStrength,
    ToggleDlss5GpuWaitCapture,
    ToggleDlss5FgUiProtect,

    // Live OS Governor
    ToggleGovernor,
    ToggleAudioGuard,
    ToggleDspReverbBypass,
    CycleRenderPriority,
    CycleDstoragePriority,
    CycleCompilerThrottle,
    CycleProcessPriority,
    ToggleEcoQos,
    ToggleHighResTimer,
    ToggleKeepAwake,
    CycleFpsCap,
    CycleKeepRamGb,

    // Larp Engine & DirectStorage
    ToggleInjectEnabled,
    CyclePipelineWaitMs,
    ToggleKeepDrawnPipelines,
    ToggleKeepWorldLoad,
    ToggleKeepGraphicsPipelines,
    ToggleQuadPrewarm,
    ToggleHostFloatFast,
    ToggleResidencyPriority,
    CycleWaitSpinUs,
    ToggleNvapiCvv,
    ToggleWeatherFix,
    ToggleTextureAtCache,
    ToggleCopyMemo,
    CycleDescriptorStripes,
    CyclePreloadThreads,
    CyclePipelineHoldPrio,
    CycleSubrenderWorkers,
    CycleCoresMode,
    CycleDstorageStaging,
    CycleDstorageWorkers,
    CycleDstorageCacheGb,

    // VRAM & RT
    ToggleAutoVram,
    CycleStreamBudget,
    CycleCardBudget,
    CycleAliasShare,
    CycleKeptMipsMb,
    CycleRtPositionsMb,
    ToggleAmdCrashShield,
    ToggleMemoryOrphans,

    // Visuals, DLSS, HDR & QoL
    CycleNeuralClarity,
    ToggleRsAntiBlur,
    CycleRsMotionSharpness,
    CyclePicturePreset,
    ApplyCrispNoBlurQuick,
    ApplyAutoDayNightQuick,
    ApplyPhotorealOvercastQuick,
    AdjustPicSharpen,
    AdjustPicClarity,
    AdjustPicDehaze,
    AdjustPicBrightness,
    AdjustPicContrast,
    AdjustPicGamma,
    AdjustPicVibrance,
    AdjustPicSaturation,
    AdjustPicTemperature,
    AdjustPicShadowLift,
    AdjustPicVignette,
    TogglePicSplitCompare,
    ResetPictureSettings,
    OptimizeOptiScalerV10,
    CycleDlssPreset,
    CycleShadowReplace,
    ToggleKeepGameTaa,
    CycleReflexMode,
    ToggleReflexSleep,
    ToggleReflex2AntiSmear,
    CycleReflex2DrawAhead,
    ToggleReflex2AllowFg,
    ToggleReflex2TrueKeys,
    ToggleVodkaRayReconstruction,
    ToggleGhRrRaw,
    ToggleGhRrCoat,
    ToggleGhRtGiUltra,
    ToggleGhSkipAimPrefetch,
    ToggleGhWaveFolded,
    ToggleGhD16Bias,
    ToggleGhRecordRoom,
    ToggleGhNativeMenu,
    CycleVodkaSharpener,
    ToggleVodkaAsyncCompute,
    ToggleVodkaVsync,
    ToggleVodkaHidePipelineBanner,
    CycleVodkaDrawScale,
    CycleVodkaCrowdDensity,
    CycleVodkaTrafficDensity,
    CycleDisplayMode,
    CycleBorderlessFlip,
    ToggleNoTearing,
    ToggleHdr,
    ToggleStretch,
    ToggleFgHudless,
    ToggleFgPaceMade,
    ToggleMfgUnlocker,
    ToggleEvenPacing,
    ToggleAmdAntiLag2,
    CycleFsrFgVersion,
    CycleUpscalerChoice,
    CycleFrameGeneratorChoice,
    ToggleFsrAutoExposure,
    ToggleAmdInlineSmallCopies,
    ApplyAmdNrSafeF10,
    ApplyAmdFsr4F10,
    OpenAmdnrPage,
    OpenAmdlss5Page,
    OpenNeuralHubPage,
    OpenFsrSdkPage,
    CyclePromptsMode,
    CycleMouseCamera,
    ToggleKeyboardDriving,
    ToggleFlightMouse,
    ToggleDsTriggers,
    ToggleTrainerCompat,
    ToggleAutoLaunchZrox,
    ToggleLarpPerfBoot,
    LaunchNeuralScreen,
    LaunchZroxMod,

    // HUD & Themes
    ToggleHud,
    ToggleHudSparkline,
    CycleHudCorner,
    CycleUiScale,
    CycleLanguage,
    CycleTheme,
    ToggleImpactCard,
    CycleOpenHotkey,
    CycleTrainerHotkey,
    CycleWaypointHotkey,
    CycleDeliverVehHotkey,
    BindOpenPad,
    BindTrainerPad,
    BindWaypointPad,
    BindDeliverVehPad,
    ToggleAutoCheckUpdates,
    ToggleAutoInstallUpdates,
    ToggleQuickHotkeys,
    ToggleMouseNav,

    // Disk / Restart / Maintenance
    SaveConfig,
    SyncLarpFiles,
    SyncAndRestart,
    LaunchNvidiaHeapFix,
    ZipSanitizedLogs,
    ResetStutters,
    CheckGithubUpdateNow,
    InstallGithubUpdateNow,
    OpenReleasePage,
    OpenSupportPage,

    // Built-In GTA VI Trainer (v4.0.0)
    Trainer(crate::trainer_ui::TrainerAction),
}

impl ItemAction {
    /// True when an `ItemRight::Value` row acts as an action/badge button rather than
    /// a Left/Right stepper (so mouse clicks anywhere on the row pass `delta = 0`,
    /// right-click goes back instead of sending `-1`, and no fake `‹ ... ›` arrows draw).
    pub fn is_non_stepper_button(&self) -> bool {
        matches!(
            self,
            ItemAction::Trainer(
                crate::trainer_ui::TrainerAction::SaveTrainerPresetSlot(_)
                    | crate::trainer_ui::TrainerAction::LoadTrainerPresetSlot(_)
                    | crate::trainer_ui::TrainerAction::SavedLookAction(_)
                    | crate::trainer_ui::TrainerAction::ResetAllVanilla
                    | crate::trainer_ui::TrainerAction::OpenProtagRoster(_)
                    | crate::trainer_ui::TrainerAction::SelectProtagRosterChar(_, _)
                    | crate::trainer_ui::TrainerAction::ApplyCustomCharOutfit(_, _)
                    | crate::trainer_ui::TrainerAction::ApplyNamedOutfit(_)
                    | crate::trainer_ui::TrainerAction::EquipWardrobePart(_, true)
                    | crate::trainer_ui::TrainerAction::UnlockVaultRadio
                    | crate::trainer_ui::TrainerAction::RegisterCurrentVeh
                    | crate::trainer_ui::TrainerAction::DeliverRegisteredVeh(_)
                    | crate::trainer_ui::TrainerAction::WarpRegisteredVeh(_)
                    | crate::trainer_ui::TrainerAction::SetActiveRegisteredVeh(_)
                    | crate::trainer_ui::TrainerAction::UnregisterVeh(_)
                    | crate::trainer_ui::TrainerAction::SetFunGunMode(_)
            )
        )
    }
}

#[derive(Clone, Debug)]
pub struct MenuItem {
    pub label: String,
    pub right: ItemRight,
    pub action: ItemAction,
    pub is_divider: bool,
    pub mode: ApplyMode,
    pub impact: &'static str,
    pub detail: String,
}

impl MenuItem {
    pub(crate) fn divider(title: &str) -> Self {
        Self {
            label: title.to_owned(),
            right: ItemRight::None,
            action: ItemAction::None,
            is_divider: true,
            mode: ApplyMode::Info,
            impact: "",
            detail: String::new(),
        }
    }

    pub(crate) fn submenu(
        label: &str,
        target: SubmenuId,
        mode: ApplyMode,
        impact: &'static str,
        detail: impl Into<String>,
    ) -> Self {
        Self {
            label: label.to_owned(),
            right: ItemRight::Submenu,
            action: ItemAction::OpenSubmenu(target),
            is_divider: false,
            mode,
            impact,
            detail: detail.into(),
        }
    }

    pub(crate) fn submenu_badge(
        label: &str,
        target: SubmenuId,
        badge: impl Into<String>,
        ok: bool,
        mode: ApplyMode,
        impact: &'static str,
        detail: impl Into<String>,
    ) -> Self {
        Self {
            label: label.to_owned(),
            right: ItemRight::SubmenuBadge(badge.into(), ok),
            action: ItemAction::OpenSubmenu(target),
            is_divider: false,
            mode,
            impact,
            detail: detail.into(),
        }
    }

    pub(crate) fn toggle(
        label: &str,
        on: bool,
        action: ItemAction,
        mode: ApplyMode,
        impact: &'static str,
        detail: impl Into<String>,
    ) -> Self {
        Self {
            label: label.to_owned(),
            right: ItemRight::Toggle(on),
            action,
            is_divider: false,
            mode,
            impact,
            detail: detail.into(),
        }
    }

    pub(crate) fn value(
        label: &str,
        val: impl Into<String>,
        action: ItemAction,
        mode: ApplyMode,
        impact: &'static str,
        detail: impl Into<String>,
    ) -> Self {
        Self {
            label: label.to_owned(),
            right: ItemRight::Value(val.into()),
            action,
            is_divider: false,
            mode,
            impact,
            detail: detail.into(),
        }
    }

    pub(crate) fn slider(
        label: &str,
        val: impl Into<String>,
        fraction: f32,
        action: ItemAction,
        mode: ApplyMode,
        impact: &'static str,
        detail: impl Into<String>,
    ) -> Self {
        Self {
            label: label.to_owned(),
            right: ItemRight::Slider {
                text: val.into(),
                fraction: fraction.clamp(0.0, 1.0),
            },
            action,
            is_divider: false,
            mode,
            impact,
            detail: detail.into(),
        }
    }

    pub(crate) fn segmented(
        label: &str,
        val: impl Into<String>,
        index: usize,
        count: usize,
        action: ItemAction,
        mode: ApplyMode,
        impact: &'static str,
        detail: impl Into<String>,
    ) -> Self {
        Self {
            label: label.to_owned(),
            right: ItemRight::Segmented {
                text: val.into(),
                index,
                count: count.max(2),
            },
            action,
            is_divider: false,
            mode,
            impact,
            detail: detail.into(),
        }
    }

    pub(crate) fn action_btn(
        label: &str,
        action: ItemAction,
        mode: ApplyMode,
        impact: &'static str,
        detail: impl Into<String>,
    ) -> Self {
        Self {
            label: label.to_owned(),
            right: ItemRight::None,
            action,
            is_divider: false,
            mode,
            impact,
            detail: detail.into(),
        }
    }

    pub(crate) fn status(
        label: &str,
        val: impl Into<String>,
        ok: bool,
        impact: &'static str,
        detail: impl Into<String>,
    ) -> Self {
        Self {
            label: label.to_owned(),
            right: ItemRight::StatusOk(val.into(), ok),
            action: ItemAction::None,
            is_divider: false,
            mode: ApplyMode::Info,
            impact,
            detail: detail.into(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Toast {
    pub text: String,
    pub accent_ok: bool,
    pub expires_at: Instant,
}

pub struct BoostMenuState {
    pub open: bool,
    pub cfg: BoostConfig,
    pub hw: HardwareProfile,
    pub submenu: SubmenuId,
    pub stack: Vec<(SubmenuId, usize)>,
    pub cursor: usize,
    pub items: Vec<MenuItem>,
    pub dirty_ui: bool,
    pub toast: Option<Toast>,
    pub last_diag_refresh: Instant,
    pub slot_saved: [bool; 5],
    pub restart_needed: bool,
    pub pending_first_boot_tune: bool,
    pub trainer: crate::trainer_ui::TrainerUiState,
    pub ghost_preview_hash: u64,
    pub wardrobe_preview_target: m0_trainer_engine::wardrobe::WardrobePreviewTarget,
    /// Active categorized sub-tab inside `SubmenuId::Dlss5Engine` (`0..=3`).
    pub dlss5_tab: u8,
    /// Active row index while dragging a hybrid slider track with the left mouse button.
    pub dragging_slider_idx: Option<usize>,
    /// Latest canvas pointer coordinates for wheel fine-adjustment & hover cues.
    pub last_mouse_cx: i32,
    pub last_mouse_cy: i32,
}

impl BoostMenuState {
    pub fn new(cfg: BoostConfig, hw: HardwareProfile) -> Self {
        Self::new_with_boot_flag(cfg, hw, false)
    }

    pub fn new_with_boot_flag(
        cfg: BoostConfig,
        hw: HardwareProfile,
        pending_first_boot_tune: bool,
    ) -> Self {
        let mod_only = cfg.mod_menu_only;
        let show_toast = cfg.auto_open_banner_toast;
        let open_name = vk_display_name(cfg.open_vk);
        let trainer_name = vk_display_name(cfg.trainer_vk);
        let wp_name = vk_display_name(cfg.waypoint_vk);
        let stuff = resolve_stuff_dir();
        let slot_saved = [
            BoostConfig::slot_exists(&stuff, 1),
            BoostConfig::slot_exists(&stuff, 2),
            BoostConfig::slot_exists(&stuff, 3),
            BoostConfig::slot_exists(&stuff, 4),
            BoostConfig::slot_exists(&stuff, 5),
        ];
        let mut st = Self {
            open: false,
            cfg,
            hw,
            submenu: if mod_only {
                SubmenuId::TrainerHome
            } else {
                SubmenuId::Main
            },
            stack: Vec::new(),
            cursor: 0,
            items: Vec::new(),
            dirty_ui: true,
            toast: show_toast.then(|| Toast {
                text: if mod_only {
                    if wp_name == "Off" {
                        format!(
                            "M0 v{} F4 Mod Menu Only  •  [{}] GTA VI Trainer",
                            env!("CARGO_PKG_VERSION"),
                            trainer_name,
                        )
                    } else {
                        format!(
                            "M0 v{} F4 Mod Menu Only  •  [{}] Trainer  •  [{}] Waypoint",
                            env!("CARGO_PKG_VERSION"),
                            trainer_name,
                            wp_name,
                        )
                    }
                } else {
                    format!(
                        "M0 Mod Menu v{}  •  [{}] Menu  •  [{}] Trainer  •  [{}] Waypoint",
                        env!("CARGO_PKG_VERSION"),
                        open_name,
                        trainer_name,
                        wp_name,
                    )
                },
                accent_ok: true,
                expires_at: Instant::now() + Duration::from_secs(7),
            }),
            last_diag_refresh: Instant::now(),
            slot_saved,
            restart_needed: false,
            pending_first_boot_tune: pending_first_boot_tune && !mod_only,
            trainer: crate::trainer_ui::TrainerUiState::default(),
            ghost_preview_hash: 0,
            wardrobe_preview_target: m0_trainer_engine::wardrobe::WardrobePreviewTarget::None,
            dlss5_tab: 0,
            dragging_slider_idx: None,
            last_mouse_cx: -1,
            last_mouse_cy: -1,
        };
        st.rebuild_items();
        st
    }

    /// Automatically calibrates M0 Mod Menu on first launch (or when user upgrades/swaps GPU
    /// while using the Smart Auto-Tuned profile) once real DXGI GPU/VRAM info arrives.
    pub fn maybe_apply_first_boot_auto_tune(&mut self) -> bool {
        if self.cfg.mod_menu_only {
            self.pending_first_boot_tune = false;
            return false;
        }
        if self.hw.vram_mb == 0 {
            return false;
        }
        let gpu_changed = self.cfg.active_profile
            == crate::config::ActiveProfile::Template(SmartPreset::SmartBalanced)
            && !self.cfg.auto_tuned_gpu.eq_ignore_ascii_case(&self.hw.gpu_name);
        if !self.pending_first_boot_tune && !gpu_changed {
            return false;
        }
        let was_first_boot = self.pending_first_boot_tune;
        self.pending_first_boot_tune = false;
        let hw_clone = self.hw.clone();
        self.cfg.apply_hardware_auto_tune(&hw_clone);
        if was_first_boot && self.hw.windows_hdr_active {
            self.cfg.hdr_enabled = true;
        }
        let open_name = vk_display_name(self.cfg.open_vk);
        let trainer_name = vk_display_name(self.cfg.trainer_vk);
        if self.cfg.auto_open_banner_toast {
            self.toast = Some(Toast {
                text: format!(
                    "M0 v{} Auto-Tuned: {}  •  [{}] Menu  •  [{}] Trainer",
                    env!("CARGO_PKG_VERSION"),
                    self.hw.hardware_summary(),
                    open_name,
                    trainer_name,
                ),
                accent_ok: true,
                expires_at: Instant::now() + Duration::from_secs(8),
            });
        }
        self.rebuild_items();
        self.dirty_ui = true;
        true
    }

    pub fn needs_restart(&self) -> bool {
        if self.restart_needed {
            return true;
        }
        if injector::is_larp_process() && self.hw.is_nvidia && !injector::cached_nv_heap_status().ok {
            return true;
        }
        false
    }

    pub fn refresh_slot_flags(&mut self) {
        let stuff = resolve_stuff_dir();
        self.slot_saved = [
            BoostConfig::slot_exists(&stuff, 1),
            BoostConfig::slot_exists(&stuff, 2),
            BoostConfig::slot_exists(&stuff, 3),
            BoostConfig::slot_exists(&stuff, 4),
            BoostConfig::slot_exists(&stuff, 5),
        ];
    }

    pub fn push_toast(&mut self, text: impl Into<String>, accent_ok: bool) {
        self.toast = Some(Toast {
            text: text.into(),
            accent_ok,
            expires_at: Instant::now() + Duration::from_secs(4),
        });
        self.dirty_ui = true;
    }

    pub fn toggle_open(&mut self) {
        if self.cfg.mod_menu_only {
            return;
        }
        if self.open && self.submenu.is_trainer() {
            self.switch_mode_tab(false);
            return;
        }
        self.open = !self.open;
        if self.open {
            if self.submenu.is_trainer() {
                self.submenu = SubmenuId::Main;
                self.stack.clear();
                self.cursor = 0;
            }
            injector::invalidate_fg_cache();
            self.refresh_slot_flags();
            self.rebuild_items();
        } else {
            self.sync_vehicle_preview();
            if self.cfg.dlss5_enabled {
                neural_engine::trigger_scene_reset();
            }
        }
        self.dirty_ui = true;
    }

    pub fn toggle_trainer(&mut self) {
        if self.open && self.submenu.is_trainer() {
            self.open = false;
            self.sync_vehicle_preview();
            if self.cfg.dlss5_enabled {
                neural_engine::trigger_scene_reset();
            }
            self.dirty_ui = true;
            return;
        }
        self.open = true;
        self.stack.clear();
        self.submenu = SubmenuId::TrainerHome;
        self.cursor = 0;
        m0_trainer_engine::poll_telemetry_if_due();
        self.rebuild_items();
        self.dirty_ui = true;
    }

    pub fn switch_mode_tab(&mut self, to_trainer: bool) {
        if self.cfg.mod_menu_only && !to_trainer {
            return;
        }
        let cur_is_trainer = self.submenu.is_trainer();
        if cur_is_trainer == to_trainer {
            if !self.submenu.is_root() {
                self.stack.clear();
                self.submenu = if to_trainer {
                    SubmenuId::TrainerHome
                } else {
                    SubmenuId::Main
                };
                self.cursor = 0;
                self.rebuild_items();
                self.dirty_ui = true;
            }
            return;
        }
        self.stack.clear();
        self.submenu = if to_trainer {
            m0_trainer_engine::poll_telemetry_if_due();
            SubmenuId::TrainerHome
        } else {
            self.refresh_slot_flags();
            SubmenuId::Main
        };
        self.cursor = 0;
        self.rebuild_items();
        self.dirty_ui = true;
    }

    pub fn hit_test_mode_tabs(&self, cx: i32, cy: i32) -> Option<bool> {
        if !self.open || !self.cfg.mouse_nav || self.cfg.mod_menu_only {
            return None;
        }
        if cy < TAB_SWITCH_Y - 2 || cy > TAB_SWITCH_Y + TAB_SWITCH_H + 2 {
            return None;
        }
        if cx >= TAB_SWITCH_X && cx < TAB_SWITCH_X + TAB_BOOST_W {
            return Some(false);
        }
        if cx >= TAB_SWITCH_X + TAB_BOOST_W && cx <= TAB_SWITCH_X + TAB_SWITCH_W {
            return Some(true);
        }
        None
    }

    pub fn hit_test_preset_chip(&self, cx: i32, cy: i32) -> bool {
        if !self.open || !self.cfg.mouse_nav || self.submenu.is_trainer() {
            return false;
        }
        cx >= PRESET_CHIP_X
            && cx <= PRESET_CHIP_X + PRESET_CHIP_W
            && cy >= PRESET_CHIP_Y - 2
            && cy <= PRESET_CHIP_Y + PRESET_CHIP_H + 2
    }

    /// Returns the horizontal sub-tab labels for the current submenu, if segregated.
    pub fn active_subtab_labels(&self) -> Option<&'static [&'static str]> {
        match self.submenu {
            SubmenuId::Dlss5Engine => Some(if self.hw.is_amd {
                &AMD_HUB_SUBTABS
            } else {
                &DLSS5_SUBTABS
            }),
            SubmenuId::TrainerHome => Some(&TRAINER_HOME_SUBTABS),
            SubmenuId::TrainerPlayer => Some(&TRAINER_PLAYER_SUBTABS),
            SubmenuId::TrainerVehicles => Some(&TRAINER_VEHICLES_SUBTABS),
            SubmenuId::TrainerVehicleCustoms => Some(&TRAINER_CUSTOMS_SUBTABS),
            SubmenuId::TrainerWeapons => Some(&TRAINER_WEAPONS_SUBTABS),
            SubmenuId::TrainerTeleport => Some(&TRAINER_TELEPORT_SUBTABS),
            SubmenuId::TrainerWorld => Some(&TRAINER_WORLD_SUBTABS),
            SubmenuId::TrainerPeds => Some(&TRAINER_PEDS_SUBTABS),
            SubmenuId::TrainerWardrobeHub => Some(&TRAINER_WARDROBE_SUBTABS),
            _ => None,
        }
    }

    #[inline]
    pub fn has_subtabs(&self) -> bool {
        self.active_subtab_labels().is_some()
    }

    #[inline]
    pub fn has_dlss5_subtabs(&self) -> bool {
        self.submenu == SubmenuId::Dlss5Engine
    }

    pub fn active_subtab(&self) -> u8 {
        match self.submenu {
            SubmenuId::Dlss5Engine => self.dlss5_tab,
            SubmenuId::TrainerHome => self.trainer.home_tab,
            SubmenuId::TrainerPlayer => self.trainer.player_tab,
            SubmenuId::TrainerVehicles => self.trainer.vehicles_tab,
            SubmenuId::TrainerVehicleCustoms => self.trainer.customs_tab,
            SubmenuId::TrainerWeapons => self.trainer.weapons_tab,
            SubmenuId::TrainerTeleport => self.trainer.teleport_tab,
            SubmenuId::TrainerWorld => self.trainer.world_tab,
            SubmenuId::TrainerPeds => self.trainer.peds_tab,
            SubmenuId::TrainerWardrobeHub => self.trainer.wardrobe_tab,
            _ => 0,
        }
    }

    pub fn set_active_subtab(&mut self, tab: u8) {
        let Some(labels) = self.active_subtab_labels() else {
            return;
        };
        let clamped = tab.min(labels.len().saturating_sub(1) as u8);
        let slot: &mut u8 = match self.submenu {
            SubmenuId::Dlss5Engine => &mut self.dlss5_tab,
            SubmenuId::TrainerHome => &mut self.trainer.home_tab,
            SubmenuId::TrainerPlayer => &mut self.trainer.player_tab,
            SubmenuId::TrainerVehicles => &mut self.trainer.vehicles_tab,
            SubmenuId::TrainerVehicleCustoms => &mut self.trainer.customs_tab,
            SubmenuId::TrainerWeapons => &mut self.trainer.weapons_tab,
            SubmenuId::TrainerTeleport => &mut self.trainer.teleport_tab,
            SubmenuId::TrainerWorld => &mut self.trainer.world_tab,
            SubmenuId::TrainerPeds => &mut self.trainer.peds_tab,
            SubmenuId::TrainerWardrobeHub => &mut self.trainer.wardrobe_tab,
            _ => return,
        };
        if *slot != clamped {
            *slot = clamped;
            self.cursor = 0;
            self.dragging_slider_idx = None;
            self.rebuild_items();
            self.snap_cursor_to_selectable(1);
            self.sync_vehicle_preview();
            self.dirty_ui = true;
        }
    }

    /// True when the currently highlighted row consumes Left/Right to step a value,
    /// slider, or segmented selector (so Left/Right adjusts the row instead of cycling inner tabs).
    pub fn selected_consumes_left_right(&self) -> bool {
        let Some(item) = self.items.get(self.cursor) else {
            return false;
        };
        if item.action.is_non_stepper_button() {
            return false;
        }
        matches!(
            item.right,
            ItemRight::Value(_) | ItemRight::Slider { .. } | ItemRight::Segmented { .. }
        )
    }

    /// Handles Left (`-1`) or Right (`+1`) navigation from keyboard or controller:
    /// - Adjusts the selected row when it is a slider, segmented selector, or stepper value.
    /// - Otherwise, when the current page has inner sub-tabs, switches inner tabs (fresh press only).
    /// - Otherwise delegates to `activate(delta)` to preserve existing behavior.
    pub fn navigate_lr(&mut self, delta: i32, allow_tab_repeat: bool) -> DeferredIo {
        if self.has_subtabs() && !self.selected_consumes_left_right() {
            if allow_tab_repeat {
                self.cycle_active_subtab(delta);
            }
            return DeferredIo::None;
        }
        self.activate(delta)
    }

    pub fn cycle_active_subtab(&mut self, delta: i32) {
        let Some(labels) = self.active_subtab_labels() else {
            return;
        };
        let cur = self.active_subtab() as i32;
        let next = (cur + delta).rem_euclid(labels.len() as i32) as u8;
        self.set_active_subtab(next);
    }

    #[inline]
    pub fn body_top_y(&self) -> i32 {
        MENU_Y
            + MENU_BANNER_H
            + MENU_SUB_H
            + if self.has_subtabs() {
                DLSS5_SUBTAB_H
            } else {
                0
            }
            + 3
    }

    pub fn set_dlss5_tab(&mut self, tab: u8) {
        if self.submenu == SubmenuId::Dlss5Engine {
            self.set_active_subtab(tab);
        }
    }

    pub fn cycle_dlss5_tab(&mut self, delta: i32) {
        if self.submenu == SubmenuId::Dlss5Engine {
            self.cycle_active_subtab(delta);
        }
    }

    pub fn hit_test_subtabs(&self, cx: i32, cy: i32) -> Option<u8> {
        if !self.open || !self.cfg.mouse_nav {
            return None;
        }
        let labels = self.active_subtab_labels()?;
        let n = labels.len() as i32;
        if n <= 0 {
            return None;
        }
        let bar_y = MENU_Y + MENU_BANNER_H + MENU_SUB_H;
        if cy < bar_y || cy > bar_y + DLSS5_SUBTAB_H {
            return None;
        }
        let inner_x = MENU_X + 12;
        let inner_w = MENU_W - 24;
        if cx < inner_x || cx >= inner_x + inner_w {
            return None;
        }
        let tab_w = (inner_w / n).max(1);
        let idx = ((cx - inner_x) / tab_w).clamp(0, n - 1) as u8;
        Some(idx)
    }

    pub fn hit_test_dlss5_subtabs(&self, cx: i32, cy: i32) -> Option<u8> {
        if self.submenu == SubmenuId::Dlss5Engine {
            self.hit_test_subtabs(cx, cy)
        } else {
            None
        }
    }

    pub fn selected_item(&self) -> Option<&MenuItem> {
        self.items.get(self.cursor)
    }

    pub fn selected_vehicle_hash(&self) -> Option<u64> {
        match self.selected_item()?.action {
            ItemAction::Trainer(crate::trainer_ui::TrainerAction::SpawnVehicle(h64)) if h64 != 0 => {
                Some(h64)
            }
            _ => None,
        }
    }

    pub fn selected_weapon_hash(&self) -> Option<u32> {
        match self.selected_item()?.action {
            ItemAction::Trainer(crate::trainer_ui::TrainerAction::GiveWeapon(h32, _, _))
                if h32 != 0 =>
            {
                Some(h32)
            }
            _ => None,
        }
    }

    pub fn selected_animal_hash(&self) -> Option<u64> {
        match self.selected_item()?.action {
            ItemAction::Trainer(crate::trainer_ui::TrainerAction::SelectAnimal(h64, _))
                if h64 != 0 =>
            {
                Some(h64)
            }
            ItemAction::Trainer(crate::trainer_ui::TrainerAction::SpawnPed(h64))
                if h64 != 0
                    && m0_trainer_engine::names::lookup_ped(h64).is_some_and(|p| {
                        p.category == m0_trainer_engine::names::PedCatalogCategory::Animal
                    }) =>
            {
                Some(h64)
            }
            _ => None,
        }
    }

    pub fn selected_wardrobe_preview_target(
        &self,
    ) -> m0_trainer_engine::wardrobe::WardrobePreviewTarget {
        use m0_trainer_engine::wardrobe::WardrobePreviewTarget;
        if !self.open || !self.submenu.is_wardrobe_preview_submenu() {
            return WardrobePreviewTarget::None;
        }
        let Some(item) = self.selected_item() else {
            return WardrobePreviewTarget::None;
        };
        match item.action {
            ItemAction::Trainer(crate::trainer_ui::TrainerAction::EquipWardrobePart(
                item_hash,
                is_tattoo,
            )) if item_hash != 0 => WardrobePreviewTarget::Item {
                item_hash,
                var_hash: 0,
                is_tattoo,
                nearest_npc: self.trainer.wardrobe_nearest_npc,
            },
            ItemAction::Trainer(crate::trainer_ui::TrainerAction::ApplyNamedOutfit(outfit_hash))
                if outfit_hash != 0 =>
            {
                WardrobePreviewTarget::Outfit { outfit_hash }
            }
            _ => WardrobePreviewTarget::None,
        }
    }

    pub fn selected_wardrobe_card(&self) -> Option<crate::trainer_ui::WardrobeCardInfo> {
        let item = self.selected_item()?;
        let ItemAction::Trainer(ta) = item.action else {
            return None;
        };
        crate::trainer_ui::build_wardrobe_card_info(ta, &self.trainer)
    }

    pub fn selected_customize_card(&self) -> Option<crate::trainer_ui::CustomizeCardInfo> {
        let item = self.selected_item()?;
        let ItemAction::Trainer(ta) = item.action else {
            return None;
        };
        crate::trainer_ui::build_customize_card_info(&ta, &self.trainer)
    }

    pub fn sync_vehicle_preview(&mut self) {
        let wanted_veh = if self.open {
            self.selected_vehicle_hash().unwrap_or(0)
        } else {
            0
        };
        let wanted_wpn = if self.open && wanted_veh == 0 {
            self.selected_weapon_hash().unwrap_or(0)
        } else {
            0
        };
        let wanted_anml = if self.open && wanted_veh == 0 && wanted_wpn == 0 {
            self.selected_animal_hash().unwrap_or(0)
        } else {
            0
        };
        let customize_veh = if self.open && wanted_veh == 0 && wanted_wpn == 0 && wanted_anml == 0 {
            self.selected_customize_card().map_or(0, |c| c.model_hash64)
        } else {
            0
        };
        let eff_veh = if wanted_veh != 0 { wanted_veh } else { customize_veh };
        if eff_veh != 0 {
            crate::veh_preview::request_vehicle(eff_veh);
        } else if wanted_wpn != 0 {
            crate::veh_preview::request_weapon(wanted_wpn);
        } else if wanted_anml != 0 {
            crate::veh_preview::request_animal(wanted_anml);
        } else {
            crate::veh_preview::clear_request();
        }

        let want_ghost = if self.trainer.veh_ghost_preview {
            wanted_veh
        } else {
            0
        };
        if want_ghost != self.ghost_preview_hash {
            self.ghost_preview_hash = want_ghost;
            if want_ghost != 0 {
                let _ = m0_trainer_engine::enqueue(
                    m0_trainer_engine::MainThreadCmd::SetGhostPreviewTarget {
                        hash64: want_ghost,
                    },
                );
            } else {
                let _ = m0_trainer_engine::enqueue(
                    m0_trainer_engine::MainThreadCmd::ClearGhostVehiclePreview,
                );
            }
        }

        // M0 v1.6.2 Live 3D On-Ped Hover Try-On Preview for ALL wearables, outfits, grooming & tattoos!
        let want_wardrobe = if self.open && self.trainer.wardrobe_live_preview {
            self.selected_wardrobe_preview_target()
        } else {
            m0_trainer_engine::wardrobe::WardrobePreviewTarget::None
        };
        if want_wardrobe != self.wardrobe_preview_target {
            self.wardrobe_preview_target = want_wardrobe;
            if !want_wardrobe.is_none() {
                let _ = m0_trainer_engine::enqueue(
                    m0_trainer_engine::MainThreadCmd::SetWardrobePreviewTarget(want_wardrobe),
                );
            } else if !self.open || !self.submenu.is_wardrobe_preview_submenu() {
                let _ = m0_trainer_engine::enqueue(
                    m0_trainer_engine::MainThreadCmd::RevertWardrobePreview,
                );
            } else {
                let _ = m0_trainer_engine::enqueue(
                    m0_trainer_engine::MainThreadCmd::SetWardrobePreviewTarget(want_wardrobe),
                );
            }
        }
    }

    pub fn visible_window(&self) -> (usize, usize) {
        let total = self.items.len();
        let vis = total.min(MAX_VISIBLE_ROWS);
        let mut start = 0usize;
        if total > MAX_VISIBLE_ROWS {
            let half = MAX_VISIBLE_ROWS / 2;
            if self.cursor > half {
                start = (self.cursor - half).min(total - MAX_VISIBLE_ROWS);
            }
        }
        (start, (start + vis).min(total))
    }

    pub fn hit_test_canvas(&self, cx: i32, cy: i32) -> Option<usize> {
        if !self.open || !self.cfg.mouse_nav {
            return None;
        }
        if cx < MENU_X || cx >= MENU_X + MENU_W {
            return None;
        }
        let body_y = self.body_top_y();
        let (start, end) = self.visible_window();
        let body_h = (end - start) as i32 * MENU_ROW_H;
        if cy < body_y || cy >= body_y + body_h {
            return None;
        }
        let slot = ((cy - body_y) / MENU_ROW_H) as usize;
        let idx = start + slot;
        if idx < end && !self.items[idx].is_divider {
            Some(idx)
        } else {
            None
        }
    }

    pub fn hit_test_back_button(&self, cx: i32, cy: i32) -> bool {
        if !self.open || !self.cfg.mouse_nav || self.submenu.is_root() {
            return false;
        }
        let sub_y = MENU_Y + MENU_BANNER_H;
        cx >= MENU_X + 10
            && cx <= MENU_X + 94
            && cy >= sub_y + 2
            && cy <= sub_y + MENU_SUB_H - 2
    }

    /// Returns `(track_x0, track_x1)` for the hybrid slider bar on row `idx`.
    pub fn slider_track_bounds(&self, idx: usize) -> Option<(i32, i32)> {
        let item = self.items.get(idx)?;
        if !matches!(item.right, ItemRight::Slider { .. }) {
            return None;
        }
        let has_scroll = self.items.len() > MAX_VISIBLE_ROWS;
        let right_pad_x = if has_scroll {
            MENU_X + MENU_W - 22
        } else {
            MENU_X + MENU_W - 16
        };
        let track_x1 = right_pad_x - SLIDER_VAL_RESERVE - 10;
        let track_x0 = track_x1 - SLIDER_TRACK_W;
        Some((track_x0, track_x1))
    }

    /// Hit-tests the draggable hybrid slider track (with 6px horizontal forgiveness).
    pub fn hit_test_slider_track(&self, cx: i32, cy: i32) -> Option<(usize, f32)> {
        let idx = self.hit_test_canvas(cx, cy)?;
        let (tx0, tx1) = self.slider_track_bounds(idx)?;
        if cx >= tx0 - 6 && cx <= tx1 + 6 {
            let frac = ((cx - tx0) as f32 / (tx1 - tx0).max(1) as f32).clamp(0.0, 1.0);
            Some((idx, frac))
        } else {
            None
        }
    }

    /// True if pointer `(cx, cy)` hovers over a right-side value/slider/segmented control
    /// (so mouse-wheel scroll fine-adjusts that control instead of moving the row cursor!).
    pub fn is_hovering_value_control(&self, cx: i32, cy: i32) -> bool {
        let Some(idx) = self.hit_test_canvas(cx, cy) else {
            return false;
        };
        if self.items[idx].action.is_non_stepper_button() {
            return false;
        }
        let is_adjustable = matches!(
            self.items[idx].right,
            ItemRight::Value(_) | ItemRight::Slider { .. } | ItemRight::Segmented { .. }
        );
        is_adjustable && cx >= MENU_X + MENU_W - 210
    }

    /// On a `‹ Value ›` / `Slider` / `Segmented` row, clicking the left portion steps `-1`
    /// and clicking the right portion steps `+1` — intuitive mouse stepper ergonomics!
    pub fn hit_test_value_click_delta(&self, cx: i32, idx: usize) -> i32 {
        if let Some(item) = self.items.get(idx) {
            match item.right {
                ItemRight::Value(_) | ItemRight::Segmented { .. } => {
                    if item.action.is_non_stepper_button() {
                        return 0;
                    }
                    let right_edge = MENU_X + MENU_W - 16;
                    let left_zone_start = right_edge - 188;
                    let split_mid = right_edge - 94;
                    if matches!(
                        item.action,
                        ItemAction::Trainer(
                            crate::trainer_ui::TrainerAction::EquipWardrobePart(_, false)
                        )
                    ) && cx < left_zone_start
                    {
                        return 0;
                    }
                    if cx >= left_zone_start && cx < split_mid {
                        return -1;
                    }
                    return 1;
                }
                ItemRight::Slider { .. } => {
                    let right_edge = MENU_X + MENU_W - 16;
                    let val_left = right_edge - SLIDER_VAL_RESERVE;
                    let split_mid = val_left + SLIDER_VAL_RESERVE / 2;
                    if cx >= val_left && cx < split_mid {
                        return -1;
                    }
                    return 1;
                }
                _ => {}
            }
        }
        0
    }

    /// Directly snaps a hybrid slider action to `frac` (`0.0..=1.0`) for smooth drag scrubbing.
    pub fn set_slider_fraction(&mut self, idx: usize, frac: f32) -> DeferredIo {
        let Some(action) = self.items.get(idx).map(|it| it.action) else {
            return DeferredIo::None;
        };
        if self.cfg.picture.preset == crate::config::PicturePreset::AutoDayNight
            && matches!(
                action,
                ItemAction::AdjustPicSharpen
                    | ItemAction::AdjustPicClarity
                    | ItemAction::AdjustPicDehaze
                    | ItemAction::AdjustPicBrightness
                    | ItemAction::AdjustPicContrast
                    | ItemAction::AdjustPicGamma
                    | ItemAction::AdjustPicVibrance
                    | ItemAction::AdjustPicSaturation
                    | ItemAction::AdjustPicTemperature
                    | ItemAction::AdjustPicShadowLift
                    | ItemAction::AdjustPicVignette
            )
        {
            self.cfg.picture = self
                .cfg
                .picture
                .resolve_effective(m0_trainer_engine::cached_world_clock_hm());
        }
        self.cursor = idx;
        let f = frac.clamp(0.0, 1.0);
        let pick_u32 = |vals: &[u32]| -> u32 {
            let i = (f * (vals.len() - 1) as f32).round() as usize;
            vals[i.min(vals.len() - 1)]
        };
        let pick_i32 = |vals: &[i32]| -> i32 {
            let i = (f * (vals.len() - 1) as f32).round() as usize;
            vals[i.min(vals.len() - 1)]
        };
        let mut wake_dlss5 = false;
        let mut wake_gov = false;
        let mut changed = false;
        match action {
            ItemAction::CycleDlss5Intensity => {
                let v = pick_u32(&[30, 50, 70, 85, 100]);
                if self.cfg.dlss5_intensity_pct != v {
                    self.cfg.dlss5_intensity_pct = v;
                    wake_dlss5 = true;
                    changed = true;
                }
            }
            ItemAction::CycleDlss5LocalTone => {
                let v = pick_u32(&[0, 25, 50, 75, 90, 120, 150]);
                if self.cfg.dlss5_local_tone_pct != v {
                    self.cfg.dlss5_local_tone_pct = v;
                    wake_dlss5 = true;
                    changed = true;
                }
            }
            ItemAction::CycleDlss5LocalStructure => {
                let v = pick_u32(&[25, 50, 75, 100, 125, 150, 175]);
                if self.cfg.dlss5_local_structure_pct != v {
                    self.cfg.dlss5_local_structure_pct = v;
                    wake_dlss5 = true;
                    changed = true;
                }
            }
            ItemAction::CycleDlss5SkinStructure => {
                let v = pick_i32(&[-100, 50, 100, 150]);
                if self.cfg.dlss5_skin_structure_pct != v {
                    self.cfg.dlss5_skin_structure_pct = v;
                    wake_dlss5 = true;
                    changed = true;
                }
            }
            ItemAction::CycleDlss5WorkScale => {
                let v = pick_u32(&[50, 55, 60, 65, 75, 85, 100]);
                if self.cfg.dlss5_work_scale_pct != v {
                    self.cfg.dlss5_work_scale_pct = v;
                    wake_dlss5 = true;
                    changed = true;
                }
            }
            ItemAction::CycleDlss5TransferStrength => {
                let v = pick_u32(&[50, 75, 100, 115, 125, 140, 150]);
                if self.cfg.dlss5_transfer_strength_pct != v {
                    self.cfg.dlss5_transfer_strength_pct = v;
                    wake_dlss5 = true;
                    changed = true;
                }
            }
            ItemAction::CycleDlss5ColourStrength => {
                let v = pick_u32(&[0, 50, 75, 100, 125, 150]);
                if self.cfg.dlss5_colour_strength_pct != v {
                    self.cfg.dlss5_colour_strength_pct = v;
                    wake_dlss5 = true;
                    changed = true;
                }
            }
            ItemAction::CycleDlss5InputCap => {
                let v = pick_u32(&[0, 30, 45, 60, 90, 120]);
                if self.cfg.dlss5_input_cap != v {
                    self.cfg.dlss5_input_cap = v;
                    wake_dlss5 = true;
                    changed = true;
                }
            }
            ItemAction::CycleDlss5SplitWipe => {
                let v = pick_u32(&[0, 25, 50, 75]);
                if self.cfg.dlss5_split_pct != v {
                    self.cfg.dlss5_split_pct = v;
                    wake_dlss5 = true;
                    changed = true;
                }
            }
            ItemAction::CycleDlss5LensExposure => {
                let v = (((f * 20.0).round() as i32) as f32 * 0.05 - 0.50).clamp(-0.50, 0.50);
                if (self.cfg.dlss5_lens_exposure - v).abs() > 0.005 {
                    self.cfg.dlss5_lens_exposure = (v * 100.0).round() / 100.0;
                    wake_dlss5 = true;
                    changed = true;
                }
            }
            ItemAction::CycleDlss5LensContrast => {
                let v = (0.50 + ((f * 20.0).round() as i32) as f32 * 0.05).clamp(0.50, 1.50);
                if (self.cfg.dlss5_lens_contrast - v).abs() > 0.005 {
                    self.cfg.dlss5_lens_contrast = (v * 100.0).round() / 100.0;
                    wake_dlss5 = true;
                    changed = true;
                }
            }
            ItemAction::CycleDlss5LensSaturation => {
                let v = (((f * 30.0).round() as i32) as f32 * 0.05).clamp(0.00, 1.50);
                if (self.cfg.dlss5_lens_saturation - v).abs() > 0.005 {
                    self.cfg.dlss5_lens_saturation = (v * 100.0).round() / 100.0;
                    wake_dlss5 = true;
                    changed = true;
                }
            }
            ItemAction::CycleDlss5LensWarmth => {
                let v = (((f * 20.0).round() as i32) as f32 * 0.05 - 0.50).clamp(-0.50, 0.50);
                if (self.cfg.dlss5_lens_warmth - v).abs() > 0.005 {
                    self.cfg.dlss5_lens_warmth = (v * 100.0).round() / 100.0;
                    wake_dlss5 = true;
                    changed = true;
                }
            }
            ItemAction::CycleDlss5LensTint => {
                let v = (((f * 20.0).round() as i32) as f32 * 0.05 - 0.50).clamp(-0.50, 0.50);
                if (self.cfg.dlss5_lens_tint - v).abs() > 0.005 {
                    self.cfg.dlss5_lens_tint = (v * 100.0).round() / 100.0;
                    wake_dlss5 = true;
                    changed = true;
                }
            }
            ItemAction::CycleDlss5StabStrength => {
                let v = ((f * 20.0).round() as u32 * 5).min(100);
                if self.cfg.dlss5_stab_strength_pct != v {
                    self.cfg.dlss5_stab_strength_pct = v;
                    wake_dlss5 = true;
                    changed = true;
                }
            }
            ItemAction::CycleFpsCap => {
                let v = pick_u32(&[0, 30, 40, 45, 50, 60, 72, 90, 120, 144, 165, 240]);
                if self.cfg.fps_cap != v {
                    self.cfg.fps_cap = v;
                    wake_gov = true;
                    changed = true;
                }
            }
            ItemAction::Trainer(ta) => {
                if crate::trainer_ui::set_trainer_slider_fraction(ta, f, &mut self.trainer) {
                    self.rebuild_items();
                    self.dirty_ui = true;
                }
                return DeferredIo::None;
            }
            ItemAction::CycleRsMotionSharpness => {
                let v = pick_u32(&[25, 35, 45, 60, 75, 90, 100]);
                if self.cfg.rs_motion_sharpness_pct != v {
                    self.cfg.rs_motion_sharpness_pct = v;
                    changed = true;
                }
            }
            ItemAction::AdjustPicSharpen => {
                let v = ((f * 20.0).round() as u8 * 5).min(100);
                if self.cfg.picture.sharpen_pct != v {
                    self.cfg.picture.sharpen_pct = v;
                    self.cfg.picture.preset = if self.cfg.picture.is_neutral() {
                        crate::config::PicturePreset::Off
                    } else {
                        crate::config::PicturePreset::Custom
                    };
                    changed = true;
                }
            }
            ItemAction::AdjustPicClarity => {
                let v = ((f * 20.0).round() as u8 * 5).min(100);
                if self.cfg.picture.clarity_pct != v {
                    self.cfg.picture.clarity_pct = v;
                    self.cfg.picture.preset = if self.cfg.picture.is_neutral() {
                        crate::config::PicturePreset::Off
                    } else {
                        crate::config::PicturePreset::Custom
                    };
                    changed = true;
                }
            }
            ItemAction::AdjustPicDehaze => {
                let v = ((f * 20.0).round() as u8 * 5).min(100);
                if self.cfg.picture.dehaze_pct != v {
                    self.cfg.picture.dehaze_pct = v;
                    self.cfg.picture.preset = if self.cfg.picture.is_neutral() {
                        crate::config::PicturePreset::Off
                    } else {
                        crate::config::PicturePreset::Custom
                    };
                    changed = true;
                }
            }
            ItemAction::AdjustPicBrightness => {
                let v = (((f * 30.0).round() as i32 * 2) - 30).clamp(-30, 30) as i8;
                if self.cfg.picture.brightness_pct != v {
                    self.cfg.picture.brightness_pct = v;
                    self.cfg.picture.preset = if self.cfg.picture.is_neutral() {
                        crate::config::PicturePreset::Off
                    } else {
                        crate::config::PicturePreset::Custom
                    };
                    changed = true;
                }
            }
            ItemAction::AdjustPicContrast => {
                let v = (((f * 35.0).round() as i32 * 2) - 30).clamp(-30, 40) as i8;
                if self.cfg.picture.contrast_pct != v {
                    self.cfg.picture.contrast_pct = v;
                    self.cfg.picture.preset = if self.cfg.picture.is_neutral() {
                        crate::config::PicturePreset::Off
                    } else {
                        crate::config::PicturePreset::Custom
                    };
                    changed = true;
                }
            }
            ItemAction::AdjustPicGamma => {
                let v = (70 + (f * 14.0).round() as u8 * 5).clamp(70, 140);
                if self.cfg.picture.gamma_pct != v {
                    self.cfg.picture.gamma_pct = v;
                    self.cfg.picture.preset = if self.cfg.picture.is_neutral() {
                        crate::config::PicturePreset::Off
                    } else {
                        crate::config::PicturePreset::Custom
                    };
                    changed = true;
                }
            }
            ItemAction::AdjustPicVibrance => {
                let v = (((f * 20.0).round() as i32 * 5) - 40).clamp(-40, 60) as i8;
                if self.cfg.picture.vibrance_pct != v {
                    self.cfg.picture.vibrance_pct = v;
                    self.cfg.picture.preset = if self.cfg.picture.is_neutral() {
                        crate::config::PicturePreset::Off
                    } else {
                        crate::config::PicturePreset::Custom
                    };
                    changed = true;
                }
            }
            ItemAction::AdjustPicSaturation => {
                let v = (((f * 20.0).round() as i32 * 5) - 50).clamp(-50, 50) as i8;
                if self.cfg.picture.saturation_pct != v {
                    self.cfg.picture.saturation_pct = v;
                    self.cfg.picture.preset = if self.cfg.picture.is_neutral() {
                        crate::config::PicturePreset::Off
                    } else {
                        crate::config::PicturePreset::Custom
                    };
                    changed = true;
                }
            }
            ItemAction::AdjustPicTemperature => {
                let v = (((f * 12.0).round() as i32 * 5) - 30).clamp(-30, 30) as i8;
                if self.cfg.picture.temperature_pct != v {
                    self.cfg.picture.temperature_pct = v;
                    self.cfg.picture.preset = if self.cfg.picture.is_neutral() {
                        crate::config::PicturePreset::Off
                    } else {
                        crate::config::PicturePreset::Custom
                    };
                    changed = true;
                }
            }
            ItemAction::AdjustPicShadowLift => {
                let v = (((f * 12.0).round() as i32 * 5) - 20).clamp(-20, 40) as i8;
                if self.cfg.picture.shadow_lift_pct != v {
                    self.cfg.picture.shadow_lift_pct = v;
                    self.cfg.picture.preset = if self.cfg.picture.is_neutral() {
                        crate::config::PicturePreset::Off
                    } else {
                        crate::config::PicturePreset::Custom
                    };
                    changed = true;
                }
            }
            ItemAction::AdjustPicVignette => {
                let v = (((f * 18.0).round() as i32 * 5) - 40).clamp(-40, 50) as i8;
                if self.cfg.picture.vignette_pct != v {
                    self.cfg.picture.vignette_pct = v;
                    self.cfg.picture.preset = if self.cfg.picture.is_neutral() {
                        crate::config::PicturePreset::Off
                    } else {
                        crate::config::PicturePreset::Custom
                    };
                    changed = true;
                }
            }
            _ => return DeferredIo::None,
        }
        if !changed {
            return DeferredIo::None;
        }
        if wake_gov {
            governor::update_config(&self.cfg);
        }
        if wake_dlss5 {
            injector::enforce_live_dlss5_fg_exclusion(&self.cfg, &self.hw);
            if self.cfg.dlss5_enabled {
                neural_engine::mark_boot_ready_and_start(&self.cfg);
            } else {
                neural_engine::update_config(&self.cfg);
            }
        }
        self.rebuild_items();
        self.dirty_ui = true;
        DeferredIo::SaveIniSilent(self.cfg.clone())
    }

    pub fn is_inside_menu_card(&self, cx: i32, cy: i32) -> bool {
        if !self.open {
            return false;
        }
        let (start, end) = self.visible_window();
        let total_h = (self.body_top_y() - MENU_Y) + (end - start) as i32 * MENU_ROW_H + 38;
        let in_main =
            cx >= MENU_X && cx <= MENU_X + MENU_W && cy >= MENU_Y && cy <= MENU_Y + total_h;
        let in_impact = self.cfg.show_impact_card
            && self.selected_item().is_some()
            && cx >= INFO_X
            && cx <= INFO_X + INFO_W
            && cy >= MENU_Y
            && cy <= MENU_Y + 520;
        in_main || in_impact
    }

    pub fn on_mouse_hover(&mut self, cx: i32, cy: i32) -> DeferredIo {
        self.last_mouse_cx = cx;
        self.last_mouse_cy = cy;
        if let Some(drag_idx) = self.dragging_slider_idx
            && let Some((tx0, tx1)) = self.slider_track_bounds(drag_idx)
        {
            let frac = ((cx - tx0) as f32 / (tx1 - tx0).max(1) as f32).clamp(0.0, 1.0);
            return self.set_slider_fraction(drag_idx, frac);
        }
        if let Some(idx) = self.hit_test_canvas(cx, cy)
            && idx != self.cursor
        {
            self.cursor = idx;
            self.sync_vehicle_preview();
            self.dirty_ui = true;
        }
        DeferredIo::None
    }

    pub fn on_mouse_up(&mut self) {
        self.dragging_slider_idx = None;
    }

    pub fn selectable_counts(&self) -> (usize, usize) {
        let mut total = 0usize;
        let mut current = 0usize;
        for (i, item) in self.items.iter().enumerate() {
            if !item.is_divider {
                total += 1;
                if i == self.cursor {
                    current = total;
                }
            }
        }
        (current, total)
    }

    pub fn move_cursor(&mut self, delta: i32) {
        if self.items.is_empty() {
            return;
        }
        let len = self.items.len() as i32;
        let step = if delta >= 0 { 1 } else { -1 };
        let mut idx = (self.cursor as i32).clamp(0, len - 1);
        for _ in 0..len {
            idx = (idx + step).rem_euclid(len);
            if !self.items[idx as usize].is_divider {
                self.cursor = idx as usize;
                self.sync_vehicle_preview();
                self.dirty_ui = true;
                return;
            }
        }
    }

    pub fn move_page(&mut self, down: bool) {
        let steps = (MAX_VISIBLE_ROWS / 2).max(3);
        let len = self.items.len();
        if len == 0 {
            return;
        }
        let mut idx = self.cursor;
        for _ in 0..steps {
            if down {
                if idx + 1 >= len {
                    break;
                }
                idx += 1;
            } else {
                if idx == 0 {
                    break;
                }
                idx -= 1;
            }
            if !self.items[idx].is_divider {
                self.cursor = idx;
            }
        }
        self.sync_vehicle_preview();
        self.dirty_ui = true;
    }

    pub fn move_edge(&mut self, to_end: bool) {
        if self.items.is_empty() {
            return;
        }
        if to_end {
            if let Some(i) = self.items.iter().rposition(|it| !it.is_divider) {
                self.cursor = i;
                self.sync_vehicle_preview();
                self.dirty_ui = true;
            }
        } else if let Some(i) = self.items.iter().position(|it| !it.is_divider) {
            self.cursor = i;
            self.sync_vehicle_preview();
            self.dirty_ui = true;
        }
    }

    pub fn go_back(&mut self) {
        let was_wardrobe_preview = self.submenu.is_wardrobe_preview_submenu();
        if let Some((prev_sub, prev_cur)) = self.stack.pop() {
            self.submenu = prev_sub;
            self.cursor = prev_cur;
            if was_wardrobe_preview && !prev_sub.is_wardrobe_preview_submenu() {
                self.wardrobe_preview_target =
                    m0_trainer_engine::wardrobe::WardrobePreviewTarget::None;
                let _ = m0_trainer_engine::enqueue(
                    m0_trainer_engine::MainThreadCmd::RevertWardrobePreview,
                );
            }
            self.rebuild_items();
            self.sync_vehicle_preview();
            self.dirty_ui = true;
        } else {
            self.open = false;
            self.sync_vehicle_preview();
            self.dirty_ui = true;
        }
    }

    pub fn cycle_quick_preset(&mut self) -> DeferredIo {
        let len = SmartPreset::CYCLE_ORDER.len();
        let mut cur_idx = match self.cfg.active_profile {
            crate::config::ActiveProfile::Template(p) => SmartPreset::CYCLE_ORDER
                .iter()
                .position(|&x| x == p)
                .map(|i| (i + 1) % len)
                .unwrap_or(0),
            _ => 0,
        };
        if !self.hw.is_nvidia && SmartPreset::CYCLE_ORDER[cur_idx] == SmartPreset::Dlss5Neural {
            cur_idx = (cur_idx + 1) % len;
        }
        let next_preset = SmartPreset::CYCLE_ORDER[cur_idx];
        self.cfg.apply_preset(next_preset, &self.hw);
        self.restart_needed = true;
        governor::update_config(&self.cfg);
        if self.cfg.dlss5_enabled {
            neural_engine::mark_boot_ready_and_start(&self.cfg);
        } else {
            neural_engine::update_config(&self.cfg);
        }
        self.rebuild_items();
        self.push_toast(
            format!(
                "Preset: {} — options.ini synced (Restart if engine switches changed)!",
                next_preset.name()
            ),
            true,
        );
        let io = DeferredIo::SaveAndSyncOptionsSilent(self.cfg.clone(), self.hw.clone());
        self.cfg.clear_vodka_sync();
        io
    }

    pub fn activate(&mut self, delta: i32) -> DeferredIo {
        let Some((action, item_mode)) = self.items.get(self.cursor).map(|it| (it.action, it.mode))
        else {
            return DeferredIo::None;
        };
        let mut save_auto = false;
        let mut sync_vodka_settings = false;
        let mut wake_gov = false;
        let mut wake_dlss5 = false;
        let mut custom_tweaked = false;
        let mut io = DeferredIo::None;

        match action {
            ItemAction::None => return DeferredIo::None,
            ItemAction::OpenSubmenu(target) => {
                if delta != 0 {
                    return DeferredIo::None;
                }
                self.stack.push((self.submenu, self.cursor));
                self.submenu = target;
                self.cursor = 0;
                if target == SubmenuId::TrainerWardrobeHub || target.is_wardrobe_preview_submenu() {
                    if target == SubmenuId::TrainerGroomingStudio {
                        m0_trainer_engine::hook::set_grooming_allow_cross_rig(
                            self.trainer.grooming_all_rigs,
                        );
                    }
                    if m0_trainer_engine::status().attached {
                        let _ = m0_trainer_engine::enqueue(
                            m0_trainer_engine::MainThreadCmd::RefreshActivePedMetaType,
                        );
                    }
                } else if target == SubmenuId::TrainerVehicleCustomize {
                    if m0_trainer_engine::status().attached {
                        let _ = m0_trainer_engine::enqueue(
                            m0_trainer_engine::MainThreadCmd::CustomizeRescan,
                        );
                    }
                } else if target == SubmenuId::TrainerEquippedParts
                    && m0_trainer_engine::status().attached
                {
                    let _ = m0_trainer_engine::enqueue(
                        m0_trainer_engine::MainThreadCmd::InspectEquippedMetaPedParts {
                            nearest_npc: self.trainer.wardrobe_nearest_npc,
                        },
                    );
                } else if target == SubmenuId::TrainerMoney
                    && m0_trainer_engine::status().attached
                {
                    let _ = m0_trainer_engine::enqueue(
                        m0_trainer_engine::MainThreadCmd::RefreshCashBalances,
                    );
                } else if target == SubmenuId::TrainerProfile
                    && m0_trainer_engine::status().attached
                {
                    let _ = m0_trainer_engine::enqueue(
                        m0_trainer_engine::MainThreadCmd::RefreshWave6Status,
                    );
                }
                self.refresh_slot_flags();
                self.rebuild_items();
                self.dirty_ui = true;
                return DeferredIo::None;
            }
            ItemAction::AutoTuneForHardware => {
                if delta != 0 {
                    return DeferredIo::None;
                }
                let hw_clone = self.hw.clone();
                self.cfg.apply_hardware_auto_tune(&hw_clone);
                self.restart_needed = true;
                save_auto = true;
                wake_gov = true;
                wake_dlss5 = true;
                self.push_toast(
                    format!(
                        "M0 Auto-Tuned for {} ({}) — synced options.ini!",
                        self.hw.hardware_summary(),
                        self.hw.recommended_upscaler().to_ascii_uppercase(),
                    ),
                    true,
                );
            }
            ItemAction::AutoTuneWithF10Sync => {
                if delta != 0 {
                    return DeferredIo::None;
                }
                let hw_clone = self.hw.clone();
                self.cfg.apply_hardware_auto_tune_with_f10(&hw_clone);
                self.restart_needed = true;
                wake_gov = true;
                wake_dlss5 = true;
                let f10_name = self.cfg.f10_picture_target.name();
                let fg_mult = self.cfg.effective_max_fg_mult(&hw_clone);
                self.push_toast(
                    format!(
                        "Auto-Optimized PC + F10 ({}, {} / {}x {} FG) — click Apply & Restart Larp!",
                        f10_name,
                        hw_clone.recommended_upscaler().to_ascii_uppercase(),
                        fg_mult.min(3),
                        hw_clone.recommended_frame_generator().to_ascii_uppercase(),
                    ),
                    true,
                );
                io = DeferredIo::SyncLarpFiles(self.cfg.clone(), hw_clone);
            }
            ItemAction::ApplyPreset(preset) => {
                if delta != 0 {
                    return DeferredIo::None;
                }
                self.cfg.apply_preset(preset, &self.hw);
                self.restart_needed = true;
                save_auto = true;
                wake_gov = true;
                wake_dlss5 = true;
                self.push_toast(
                    format!(
                        "Template '{}' selected — click 'Sync & Restart Larp Now' to apply!",
                        preset.name()
                    ),
                    true,
                );
            }
            ItemAction::CycleF10PictureTarget => {
                let d = if delta == 0 { 1 } else { delta };
                self.cfg.f10_picture_target = self.cfg.f10_picture_target.next(d);
                if self.cfg.f10_picture_target.enables_larp_fg() && self.cfg.dlss5_fg_mult >= 2 {
                    self.cfg.dlss5_fg_mult = 0;
                    self.push_toast(
                        "Larp F10 FG target selected — DLSS 5 FG auto-locked OFF to prevent double-FG conflict.",
                        true,
                    );
                }
                self.restart_needed = true;
                custom_tweaked = true;
                save_auto = true;
            }
            ItemAction::SaveSlot(slot) => {
                if delta != 0 {
                    return DeferredIo::None;
                }
                self.cfg.active_profile = crate::config::ActiveProfile::CustomSlot(slot);
                io = DeferredIo::SaveCustomSlot(self.cfg.clone(), slot);
            }
            ItemAction::LoadSlot(slot) => {
                if delta != 0 {
                    return DeferredIo::None;
                }
                io = DeferredIo::LoadCustomSlot(slot, self.hw.clone());
            }

            // --- Built-In DLSS 5 Neural Rendering & FG Engine (v3.1.0) ---
            ItemAction::ToggleDlss5Enabled => {
                if !self.cfg.dlss5_enabled && neural_engine::resolve_runtime_dir().is_none() {
                    self.push_toast(
                        "DLSS 5 add-on not installed — open M0-Mod-Menu-Larp.exe and click 'DOWNLOAD DLSS 5' (1-click GitHub download)!",
                        false,
                    );
                } else {
                    self.cfg.dlss5_enabled = !self.cfg.dlss5_enabled;
                    wake_dlss5 = true;
                    save_auto = true;
                    let on = self.cfg.dlss5_enabled;
                    if on && (self.hw.vram_mb == 0 || self.hw.vram_mb <= 18_432) {
                        self.cfg.vodka_ray_reconstruction = false;
                        self.cfg.vodka_async_compute = false;
                        self.cfg.mark_vodka_sync(
                            crate::config::VodkaSyncMask::RAY_RECON
                                .union(crate::config::VodkaSyncMask::LAUNCHER_ASYNC),
                        );
                        sync_vodka_settings = true;
                    }
                    if on && self.cfg.dlss5_fg_mult >= 2 {
                        self.cfg.mark_vodka_sync(crate::config::VodkaSyncMask::REFLEX);
                        sync_vodka_settings = true;
                    }
                    if self.cfg.dlss5_pause_clarity
                        && self.cfg.vodka_sharpener == crate::config::VodkaSharpenerMode::Rcas
                    {
                        sync_vodka_settings = true;
                    }
                    let restart_env_needed = on
                        && (std::env::var("LARP_ASYNC_COMPUTE")
                            .ok()
                            .is_some_and(|v| v.trim() == "1")
                            || std::env::var("LARP_FILLED_LEVELS")
                                .ok()
                                .is_some_and(|v| v.trim() == "1"));
                    self.push_toast(
                        if on && restart_env_needed {
                            "DLSS 5 STARTING (RR/Async Compute/VRAM set OFF — restart game once if stuttering!)"
                        } else if on {
                            "DLSS 5 Neural Engine STARTING — DDA 10-bit FP16 + Anti-EcoQoS!"
                        } else {
                            "DLSS 5 Neural Engine STOPPED"
                        },
                        true,
                    );
                }
            }
            ItemAction::CommitDlss5Restart => {
                if delta != 0 {
                    return DeferredIo::None;
                }
                neural_engine::commit_pending_restarts();
                self.push_toast(
                    "Applying batched DLSS 5 worker changes (single reload)...",
                    true,
                );
            }
            ItemAction::ApplyDlss5PostNrFg => {
                if delta != 0 {
                    return DeferredIo::None;
                }
                // Exact 1:1 match to classic smooth external NeuralScreen (Faithful + Natural Style + Full Quality 2x FG)
                self.cfg.dlss5_enabled = true;
                self.cfg.dlss5_capture_mode = crate::config::Dlss5CaptureMode::DdaDisplay;
                self.cfg.dlss5_input_cap = 0;
                self.cfg.apply_dlss5_profile(crate::config::Dlss5Profile::Faithful);
                self.cfg.dlss5_style = crate::config::Dlss5Style::Natural;
                self.cfg.dlss5_nr_interval = 1;
                self.cfg.dlss5_stabilizer = true;
                let is_legacy_nv_no_dlssg = self.hw.is_nvidia
                    && matches!(
                        self.hw.gpu_arch,
                        crate::config::GpuArch::NvidiaAmpere | crate::config::GpuArch::NvidiaTuring
                    );
                let larp_fg_lock = larp_fg_lock_multiplier(&self.cfg, &self.hw);
                self.cfg.dlss5_fg_mult = if is_legacy_nv_no_dlssg || larp_fg_lock.is_some() {
                    0
                } else {
                    2
                };
                self.cfg.dlss5_fg_lite = false;
                self.cfg.dlss5_split_pct = 0;
                self.cfg.dlss5_hdr_mode = crate::config::Dlss5HdrMode::Auto;
                self.cfg.dlss5_pause_clarity = true;
                self.cfg.vodka_ray_reconstruction = false;
                self.cfg.vodka_async_compute = false;
                self.cfg.mark_vodka_sync(
                    crate::config::VodkaSyncMask::RAY_RECON
                        .union(crate::config::VodkaSyncMask::LAUNCHER_ASYNC),
                );
                sync_vodka_settings = true;
                wake_dlss5 = true;
                save_auto = true;
                if is_legacy_nv_no_dlssg {
                    self.push_toast(
                        "Classic Smooth NR active (RTX 30/20: DLSS-G Off — pair with Larp F10 FSR FG!)",
                        true,
                    );
                } else if let Some(f10_fg) = larp_fg_lock {
                    self.push_toast(
                        format!("Classic Smooth NR active (DLSS 5 FG locked OFF while Larp {f10_fg}x FG is ON!)"),
                        true,
                    );
                } else {
                    self.push_toast("Classic Smooth ACTIVE (DDA 10-bit + Every-Frame NR + Headroom 2x FG!)", true);
                }
            }
            ItemAction::ApplyDlss5Balanced => {
                if delta != 0 {
                    return DeferredIo::None;
                }
                let is_legacy_nv_no_dlssg = self.hw.is_nvidia
                    && matches!(
                        self.hw.gpu_arch,
                        crate::config::GpuArch::NvidiaAmpere | crate::config::GpuArch::NvidiaTuring
                    );
                let larp_fg_lock = larp_fg_lock_multiplier(&self.cfg, &self.hw);
                self.cfg.dlss5_enabled = true;
                self.cfg.dlss5_capture_mode = crate::config::Dlss5CaptureMode::DdaDisplay;
                self.cfg.dlss5_input_cap = 0;
                self.cfg.apply_dlss5_profile(crate::config::Dlss5Profile::Natural);
                self.cfg.dlss5_nr_interval = 1;
                self.cfg.dlss5_stabilizer = true;
                self.cfg.dlss5_fg_mult = if is_legacy_nv_no_dlssg || larp_fg_lock.is_some() {
                    0
                } else {
                    2
                };
                self.cfg.dlss5_fg_lite = false;
                self.cfg.dlss5_split_pct = 0;
                self.cfg.dlss5_hdr_mode = crate::config::Dlss5HdrMode::Auto;
                self.cfg.dlss5_pause_clarity = true;
                self.cfg.vodka_ray_reconstruction = false;
                self.cfg.vodka_async_compute = false;
                self.cfg.mark_vodka_sync(
                    crate::config::VodkaSyncMask::RAY_RECON
                        .union(crate::config::VodkaSyncMask::LAUNCHER_ASYNC),
                );
                sync_vodka_settings = true;
                wake_dlss5 = true;
                save_auto = true;
                if is_legacy_nv_no_dlssg {
                    self.push_toast(
                        "DLSS 5 Natural NR active (RTX 30/20: DLSS-G Off — pair with Larp F10 FSR FG!)",
                        true,
                    );
                } else if let Some(f10_fg) = larp_fg_lock {
                    self.push_toast(
                        format!("DLSS 5 Natural NR active (DLSS 5 FG locked OFF while Larp {f10_fg}x FG is ON!)"),
                        true,
                    );
                } else {
                    self.push_toast("DLSS 5 Natural + 2x FG active (DDA 10-bit + Every-Frame NR + Headroom FG!)", true);
                }
            }
            ItemAction::ApplyDlss5MaxFps => {
                if delta != 0 {
                    return DeferredIo::None;
                }
                // NR-Only mode: ideal when keeping Larp's F10 HUD-Free FG active (zero double-FG!)
                self.cfg.dlss5_enabled = true;
                self.cfg.dlss5_capture_mode = crate::config::Dlss5CaptureMode::DdaDisplay;
                self.cfg.dlss5_input_cap = 0;
                self.cfg.apply_dlss5_profile(crate::config::Dlss5Profile::Faithful);
                self.cfg.dlss5_style = crate::config::Dlss5Style::Natural;
                self.cfg.dlss5_nr_interval = 1;
                self.cfg.dlss5_stabilizer = true;
                self.cfg.dlss5_fg_mult = 0;
                self.cfg.dlss5_fg_lite = false;
                self.cfg.dlss5_split_pct = 0;
                self.cfg.dlss5_hdr_mode = crate::config::Dlss5HdrMode::Auto;
                self.cfg.dlss5_pause_clarity = true;
                self.cfg.vodka_ray_reconstruction = false;
                self.cfg.vodka_async_compute = false;
                self.cfg.mark_vodka_sync(
                    crate::config::VodkaSyncMask::RAY_RECON
                        .union(crate::config::VodkaSyncMask::LAUNCHER_ASYNC),
                );
                sync_vodka_settings = true;
                wake_dlss5 = true;
                save_auto = true;
                self.push_toast("DLSS 5 NR-Only active (DDA 10-bit + Game-Synced — zero double-FG with F10!)", true);
            }
            ItemAction::ApplyDlss5CinemaHdr => {
                if delta != 0 {
                    return DeferredIo::None;
                }
                let is_legacy_nv_no_dlssg = self.hw.is_nvidia
                    && matches!(
                        self.hw.gpu_arch,
                        crate::config::GpuArch::NvidiaAmpere | crate::config::GpuArch::NvidiaTuring
                    );
                let larp_fg_lock = larp_fg_lock_multiplier(&self.cfg, &self.hw);
                self.cfg.dlss5_enabled = true;
                self.cfg.dlss5_capture_mode = crate::config::Dlss5CaptureMode::DdaDisplay;
                self.cfg.dlss5_input_cap = 0;
                self.cfg.apply_dlss5_profile(crate::config::Dlss5Profile::Cinematic);
                self.cfg.dlss5_nr_interval = 1;
                self.cfg.dlss5_stabilizer = true;
                self.cfg.dlss5_fg_mult = if is_legacy_nv_no_dlssg || larp_fg_lock.is_some() {
                    0
                } else {
                    2
                };
                self.cfg.dlss5_fg_lite = false;
                self.cfg.dlss5_split_pct = 0;
                self.cfg.dlss5_hdr_mode = crate::config::Dlss5HdrMode::Auto;
                self.cfg.dlss5_pause_clarity = true;
                self.cfg.vodka_ray_reconstruction = false;
                self.cfg.vodka_async_compute = false;
                self.cfg.mark_vodka_sync(
                    crate::config::VodkaSyncMask::RAY_RECON
                        .union(crate::config::VodkaSyncMask::LAUNCHER_ASYNC),
                );
                sync_vodka_settings = true;
                wake_dlss5 = true;
                save_auto = true;
                if is_legacy_nv_no_dlssg {
                    self.push_toast(
                        "DLSS 5 Cinema HDR NR active (RTX 30/20: DLSS-G Off — pair with Larp F10 FSR FG!)",
                        true,
                    );
                } else if let Some(f10_fg) = larp_fg_lock {
                    self.push_toast(
                        format!("DLSS 5 Cinema HDR NR active (DLSS 5 FG locked OFF while Larp {f10_fg}x FG is ON!)"),
                        true,
                    );
                } else {
                    self.push_toast(
                        format!(
                            "DLSS 5 Cinema HDR + 2x FG active (DDA 10-bit + {}% Boost!)",
                            self.cfg.dlss5_work_scale_pct
                        ),
                        true,
                    );
                }
            }
            ItemAction::ApplyDlss5LowVramSafe => {
                self.cfg.dlss5_enabled = true;
                self.cfg.dlss5_capture_mode = crate::config::Dlss5CaptureMode::DdaDisplay;
                self.cfg.apply_dlss5_profile(crate::config::Dlss5Profile::Natural);
                self.cfg.dlss5_work_scale_pct = 55;
                self.cfg.dlss5_nr_interval = 2;
                self.cfg.dlss5_nr_passes = 1;
                self.cfg.dlss5_stabilizer = false;
                self.cfg.dlss5_fg_mult = 0;
                self.cfg.dlss5_fg_lite = false;
                self.cfg.dlss5_pause_clarity = false;
                self.cfg.dlss5_transfer_strength_pct = 100;
                self.cfg.dlss5_colour_strength_pct = 100;
                self.cfg.dlss5_skin_protection = true;
                self.cfg.vodka_ray_reconstruction = false;
                self.cfg.vodka_async_compute = false;
                self.cfg.mark_vodka_sync(
                    crate::config::VodkaSyncMask::RAY_RECON
                        .union(crate::config::VodkaSyncMask::LAUNCHER_ASYNC),
                );
                wake_dlss5 = true;
                sync_vodka_settings = true;
                save_auto = true;
                self.push_toast(
                    "DLSS 5 Low VRAM (16 GB Safe) active: 55% + 2x Interval + 1x Pass + NS_STAB Off + FG Off",
                    true,
                );
            }
            ItemAction::ApplyDlss5CascadeBalanced => {
                if delta != 0 {
                    return DeferredIo::None;
                }
                let is_legacy_nv_no_dlssg = self.hw.is_nvidia
                    && matches!(
                        self.hw.gpu_arch,
                        crate::config::GpuArch::NvidiaAmpere | crate::config::GpuArch::NvidiaTuring
                    );
                let larp_fg_lock = larp_fg_lock_multiplier(&self.cfg, &self.hw);
                let locked_12g = self.hw.vram_mb > 0 && self.hw.vram_mb <= 12_288;
                self.cfg.dlss5_enabled = true;
                self.cfg.dlss5_capture_mode = crate::config::Dlss5CaptureMode::DdaDisplay;
                self.cfg.dlss5_input_cap = 0;
                self.cfg.apply_dlss5_profile(crate::config::Dlss5Profile::CascadeBalanced);
                self.cfg.dlss5_nr_interval = 1;
                self.cfg.dlss5_nr_passes = if locked_12g { 1 } else { 2 };
                self.cfg.dlss5_stabilizer = true;
                self.cfg.dlss5_fg_mult = if is_legacy_nv_no_dlssg || larp_fg_lock.is_some() {
                    0
                } else {
                    2
                };
                self.cfg.dlss5_fg_lite = false;
                self.cfg.dlss5_split_pct = 0;
                self.cfg.dlss5_hdr_mode = crate::config::Dlss5HdrMode::Auto;
                self.cfg.dlss5_pause_clarity = true;
                self.cfg.vodka_ray_reconstruction = false;
                self.cfg.vodka_async_compute = false;
                self.cfg.mark_vodka_sync(
                    crate::config::VodkaSyncMask::RAY_RECON
                        .union(crate::config::VodkaSyncMask::LAUNCHER_ASYNC),
                );
                sync_vodka_settings = true;
                wake_dlss5 = true;
                save_auto = true;
                self.push_toast(
                    if locked_12g {
                        "DLSS 5 Cascade Balanced active (1x Pass <=12GB Safe + Damped Structure)"
                    } else {
                        "DLSS 5 Cascade Balanced active (2x Pass + Damped 0.55 Structure + 1.00x Color)"
                    },
                    true,
                );
            }
            ItemAction::CycleDlss5CaptureMode => {
                let d = if delta == 0 { 1 } else { delta };
                self.cfg.dlss5_capture_mode = self.cfg.dlss5_capture_mode.next(d);
                wake_dlss5 = true;
                save_auto = true;
                if self.cfg.dlss5_capture_mode == crate::config::Dlss5CaptureMode::WgcWindow
                    && crate::injector::is_vodka_process()
                {
                    self.push_toast(
                        "VODKA note: WGC shares DWM & drops to 8-bit SDR — DDA 10-bit recommended!",
                        true,
                    );
                }
            }
            ItemAction::CycleDlss5InputCap => {
                let d = if delta == 0 { 1 } else { delta };
                let vals = [0u32, 30, 45, 60, 90, 120];
                let pos = vals
                    .iter()
                    .position(|&v| v == self.cfg.dlss5_input_cap)
                    .unwrap_or(3) as i32;
                self.cfg.dlss5_input_cap =
                    vals[(pos + d).rem_euclid(vals.len() as i32) as usize];
                wake_dlss5 = true;
                save_auto = true;
                if self.cfg.dlss5_input_cap == 30 {
                    self.push_toast(
                        "30 FPS input cap adds judder on high-Hz displays — 60 FPS recommended!",
                        true,
                    );
                }
            }
            ItemAction::CycleDlss5Profile => {
                let d = if delta == 0 { 1 } else { delta };
                let next = self.cfg.dlss5_profile.next(d);
                self.cfg.apply_dlss5_profile(next);
                wake_dlss5 = true;
                save_auto = true;
            }
            ItemAction::CycleDlss5Style => {
                let d = if delta == 0 { 1 } else { delta };
                self.cfg.dlss5_style = self.cfg.dlss5_style.next(d);
                wake_dlss5 = true;
                save_auto = true;
            }
            ItemAction::CycleDlss5Intensity => {
                let d = if delta == 0 { 1 } else { delta };
                let vals = [30u32, 50, 70, 85, 100];
                let pos = vals
                    .iter()
                    .position(|&v| v == self.cfg.dlss5_intensity_pct)
                    .unwrap_or(4) as i32;
                self.cfg.dlss5_intensity_pct =
                    vals[(pos + d).rem_euclid(vals.len() as i32) as usize];
                wake_dlss5 = true;
                save_auto = true;
            }
            ItemAction::CycleDlss5LocalTone => {
                let d = if delta == 0 { 1 } else { delta };
                let vals = [0u32, 25, 50, 75, 90, 120, 150];
                let pos = vals
                    .iter()
                    .position(|&v| v == self.cfg.dlss5_local_tone_pct)
                    .unwrap_or(2) as i32;
                self.cfg.dlss5_local_tone_pct =
                    vals[(pos + d).rem_euclid(vals.len() as i32) as usize];
                wake_dlss5 = true;
                save_auto = true;
            }
            ItemAction::CycleDlss5LocalStructure => {
                let d = if delta == 0 { 1 } else { delta };
                let vals = [25u32, 50, 75, 100, 125, 150, 175];
                let pos = vals
                    .iter()
                    .position(|&v| v == self.cfg.dlss5_local_structure_pct)
                    .unwrap_or(3) as i32;
                self.cfg.dlss5_local_structure_pct =
                    vals[(pos + d).rem_euclid(vals.len() as i32) as usize];
                wake_dlss5 = true;
                save_auto = true;
            }
            ItemAction::CycleDlss5SkinStructure => {
                let d = if delta == 0 { 1 } else { delta };
                let vals = [-100i32, 50, 100, 150];
                let pos = vals
                    .iter()
                    .position(|&v| v == self.cfg.dlss5_skin_structure_pct)
                    .unwrap_or(0) as i32;
                self.cfg.dlss5_skin_structure_pct =
                    vals[(pos + d).rem_euclid(vals.len() as i32) as usize];
                wake_dlss5 = true;
                save_auto = true;
            }
            ItemAction::CycleDlss5WorkScale => {
                let d = if delta == 0 { 1 } else { delta };
                let vals = [50u32, 55, 60, 65, 75, 85, 100];
                let pos = vals
                    .iter()
                    .position(|&v| v == self.cfg.dlss5_work_scale_pct)
                    .unwrap_or(2) as i32;
                self.cfg.dlss5_work_scale_pct =
                    vals[(pos + d).rem_euclid(vals.len() as i32) as usize];
                wake_dlss5 = true;
                save_auto = true;
            }
            ItemAction::CycleDlss5Interval => {
                let d = if delta == 0 { 1 } else { delta };
                let vals = [1u32, 2, 3];
                let pos = vals
                    .iter()
                    .position(|&v| v == self.cfg.dlss5_nr_interval)
                    .unwrap_or(0) as i32;
                self.cfg.dlss5_nr_interval =
                    vals[(pos + d).rem_euclid(vals.len() as i32) as usize];
                wake_dlss5 = true;
                save_auto = true;
            }
            ItemAction::CycleDlss5NrPasses => {
                let d = if delta == 0 { 1 } else { delta };
                if self.hw.vram_mb > 0 && self.hw.vram_mb <= 12_288 {
                    self.cfg.dlss5_nr_passes = 1;
                    self.push_toast(
                        "2x/3x Cascade locked on <= 12 GB GPUs to prevent VRAM spillover",
                        false,
                    );
                } else {
                    let vals = [1u32, 2, 3];
                    let pos = vals
                        .iter()
                        .position(|&v| v == self.cfg.dlss5_nr_passes.clamp(1, 3))
                        .unwrap_or(0) as i32;
                    self.cfg.dlss5_nr_passes =
                        vals[(pos + d).rem_euclid(vals.len() as i32) as usize];
                    wake_dlss5 = true;
                    save_auto = true;
                }
            }
            ItemAction::ToggleDlss5Stabilizer => {
                self.cfg.dlss5_stabilizer = !self.cfg.dlss5_stabilizer;
                wake_dlss5 = true;
                save_auto = true;
            }
            ItemAction::CycleDlss5FgMult => {
                if let Some(larp_fg) = larp_fg_lock_multiplier(&self.cfg, &self.hw) {
                    self.cfg.dlss5_fg_mult = 0;
                    wake_dlss5 = true;
                    save_auto = true;
                    self.push_toast(
                        format!(
                            "Locked: Larp F10 {larp_fg}x Frame Gen is ON — turn Larp FG OFF first to unlock DLSS 5 FG!"
                        ),
                        false,
                    );
                } else {
                    let prev_fg = self.cfg.dlss5_fg_mult;
                    let d = if delta == 0 { 1 } else { delta };
                    let vals = [0u32, 2, 3, 4, 5, 6];
                    let pos = vals
                        .iter()
                        .position(|&v| v == prev_fg)
                        .unwrap_or(0) as i32;
                    let next_fg = vals[(pos + d).rem_euclid(vals.len() as i32) as usize];
                    self.cfg.dlss5_fg_mult = next_fg;
                    wake_dlss5 = true;
                    save_auto = true;
                    let is_legacy_nv_no_dlssg = self.hw.is_nvidia
                        && matches!(
                            self.hw.gpu_arch,
                            crate::config::GpuArch::NvidiaAmpere | crate::config::GpuArch::NvidiaTuring
                        );
                    if next_fg >= 2 && is_legacy_nv_no_dlssg {
                        self.push_toast(
                            "RTX 30/20 note: DLSS-G requires RTX 40/50 OFA — keep Off & use F10 FSR FG!",
                            false,
                        );
                    } else if prev_fg < 2 && next_fg >= 2 {
                        self.cfg.mark_vodka_sync(crate::config::VodkaSyncMask::REFLEX);
                        sync_vodka_settings = true;
                        let mut scaled_down = false;
                        if self.hw.vram_mb == 0 || self.hw.vram_mb <= 18_432 {
                            self.cfg.vodka_ray_reconstruction = false;
                            self.cfg.vodka_async_compute = false;
                            self.cfg.mark_vodka_sync(
                                crate::config::VodkaSyncMask::RAY_RECON
                                    .union(crate::config::VodkaSyncMask::LAUNCHER_ASYNC),
                            );
                            let target_scale = self.hw.recommended_dlss5_work_scale_pct().min(75);
                            if self.cfg.dlss5_work_scale_pct > target_scale {
                                self.cfg.dlss5_work_scale_pct = target_scale;
                                scaled_down = true;
                            }
                        }
                        if scaled_down {
                            self.push_toast(
                                format!(
                                    "DLSS 5 {next_fg}x FG ON — auto-tuned Work Scale to {}% + game headroom cap for smooth pacing!",
                                    self.cfg.dlss5_work_scale_pct
                                ),
                                true,
                            );
                        }
                    }
                }
            }
            ItemAction::ToggleDlss5FgLite => {
                if let Some(larp_fg) = larp_fg_lock_multiplier(&self.cfg, &self.hw) {
                    self.push_toast(
                        format!(
                            "Locked while Larp F10 {larp_fg}x Frame Gen is ON — turn Larp FG OFF first!"
                        ),
                        false,
                    );
                } else {
                    self.cfg.dlss5_fg_lite = !self.cfg.dlss5_fg_lite;
                    wake_dlss5 = true;
                    save_auto = true;
                }
            }
            ItemAction::DisableLarpF10Fg => {
                if delta != 0 {
                    return DeferredIo::None;
                }
                io = DeferredIo::DisableLarpF10Fg;
            }
            ItemAction::CycleDlss5SplitWipe => {
                let d = if delta == 0 { 1 } else { delta };
                let vals = [0u32, 25, 50, 75];
                let pos = vals
                    .iter()
                    .position(|&v| v == self.cfg.dlss5_split_pct)
                    .unwrap_or(0) as i32;
                self.cfg.dlss5_split_pct =
                    vals[(pos + d).rem_euclid(vals.len() as i32) as usize];
                wake_dlss5 = true;
                save_auto = true;
            }
            ItemAction::CycleDlss5HdrMode => {
                let d = if delta == 0 { 1 } else { delta };
                self.cfg.dlss5_hdr_mode = self.cfg.dlss5_hdr_mode.next(d);
                wake_dlss5 = true;
                save_auto = true;
            }
            ItemAction::CycleDlss5ArchSpoof => {
                let d = if delta == 0 { 1 } else { delta };
                self.cfg.dlss5_arch_spoof = self.cfg.dlss5_arch_spoof.next(d);
                wake_dlss5 = true;
                save_auto = true;
                let active = self.cfg.resolve_dlss5_arch_spoof(&self.hw);
                self.push_toast(
                    format!(
                        "DLSS 5 Arch Spoof: {} (NS_ARCH_SPOOF={})",
                        self.cfg.dlss5_arch_spoof.name(),
                        if active { "1" } else { "0" }
                    ),
                    true,
                );
            }
            ItemAction::ToggleDlss5PauseClarity => {
                self.cfg.dlss5_pause_clarity = !self.cfg.dlss5_pause_clarity;
                if self.cfg.dlss5_enabled
                    && self.cfg.vodka_sharpener == crate::config::VodkaSharpenerMode::Rcas
                {
                    sync_vodka_settings = true;
                }
                wake_dlss5 = true;
                save_auto = true;
            }
            ItemAction::CycleDlss5TransferStrength => {
                let d = if delta == 0 { 1 } else { delta };
                let vals = [50u32, 75, 100, 115, 125, 140, 150];
                let pos = vals
                    .iter()
                    .position(|&v| v == self.cfg.dlss5_transfer_strength_pct)
                    .unwrap_or(2) as i32;
                self.cfg.dlss5_transfer_strength_pct =
                    vals[(pos + d).rem_euclid(vals.len() as i32) as usize];
                wake_dlss5 = true;
                save_auto = true;
            }
            ItemAction::CycleDlss5ColourStrength => {
                let d = if delta == 0 { 1 } else { delta };
                let vals = [0u32, 50, 75, 100, 125, 150];
                let pos = vals
                    .iter()
                    .position(|&v| v == self.cfg.dlss5_colour_strength_pct)
                    .unwrap_or(3) as i32;
                self.cfg.dlss5_colour_strength_pct =
                    vals[(pos + d).rem_euclid(vals.len() as i32) as usize];
                wake_dlss5 = true;
                save_auto = true;
            }
            ItemAction::ToggleDlss5SkinProtection => {
                self.cfg.dlss5_skin_protection = !self.cfg.dlss5_skin_protection;
                wake_dlss5 = true;
                save_auto = true;
            }
            ItemAction::ToggleDlss5PresrSpatialComp => {
                self.cfg.dlss5_presr_spatial_comp = !self.cfg.dlss5_presr_spatial_comp;
                wake_dlss5 = true;
                sync_vodka_settings = true;
                save_auto = true;
                self.push_toast(
                    format!(
                        "PreSR Spatial Compression: {} (applied to OptiScaler.ini on launch/Sync)",
                        if self.cfg.dlss5_presr_spatial_comp { "ON" } else { "OFF" }
                    ),
                    true,
                );
            }
            ItemAction::CycleDlss5NrPreset => {
                let d = if delta == 0 { 1 } else { delta };
                self.cfg.dlss5_nr_preset = self.cfg.dlss5_nr_preset.next(d);
                wake_dlss5 = true;
                save_auto = true;
            }
            ItemAction::ToggleDlss5PhaseProfiler => {
                self.cfg.dlss5_phase_profiler = !self.cfg.dlss5_phase_profiler;
                wake_dlss5 = true;
                save_auto = true;
            }
            ItemAction::CycleDlss5LensExposure => {
                let d = if delta == 0 { 1 } else { delta };
                let next = ((self.cfg.dlss5_lens_exposure + d as f32 * 0.05) * 100.0).round() / 100.0;
                self.cfg.dlss5_lens_exposure = next.clamp(-0.50, 0.50);
                wake_dlss5 = true;
                save_auto = true;
            }
            ItemAction::CycleDlss5LensContrast => {
                let d = if delta == 0 { 1 } else { delta };
                let next = ((self.cfg.dlss5_lens_contrast + d as f32 * 0.05) * 100.0).round() / 100.0;
                self.cfg.dlss5_lens_contrast = next.clamp(0.50, 1.50);
                wake_dlss5 = true;
                save_auto = true;
            }
            ItemAction::CycleDlss5LensSaturation => {
                let d = if delta == 0 { 1 } else { delta };
                let next = ((self.cfg.dlss5_lens_saturation + d as f32 * 0.05) * 100.0).round() / 100.0;
                self.cfg.dlss5_lens_saturation = next.clamp(0.00, 1.50);
                wake_dlss5 = true;
                save_auto = true;
            }
            ItemAction::CycleDlss5LensWarmth => {
                let d = if delta == 0 { 1 } else { delta };
                let next = ((self.cfg.dlss5_lens_warmth + d as f32 * 0.05) * 100.0).round() / 100.0;
                self.cfg.dlss5_lens_warmth = next.clamp(-0.50, 0.50);
                wake_dlss5 = true;
                save_auto = true;
            }
            ItemAction::CycleDlss5LensTint => {
                let d = if delta == 0 { 1 } else { delta };
                let next = ((self.cfg.dlss5_lens_tint + d as f32 * 0.05) * 100.0).round() / 100.0;
                self.cfg.dlss5_lens_tint = next.clamp(-0.50, 0.50);
                wake_dlss5 = true;
                save_auto = true;
            }
            ItemAction::CycleDlss5StabStrength => {
                let d = if delta == 0 { 1 } else { delta };
                let next = (self.cfg.dlss5_stab_strength_pct as i32 + d * 5).clamp(0, 100) as u32;
                self.cfg.dlss5_stab_strength_pct = next;
                wake_dlss5 = true;
                save_auto = true;
            }
            ItemAction::ToggleDlss5GpuWaitCapture => {
                self.cfg.dlss5_gpu_wait_capture = !self.cfg.dlss5_gpu_wait_capture;
                wake_dlss5 = true;
                save_auto = true;
            }
            ItemAction::ToggleDlss5FgUiProtect => {
                self.cfg.dlss5_fg_ui_protect = !self.cfg.dlss5_fg_ui_protect;
                wake_dlss5 = true;
                save_auto = true;
            }

            // --- Live OS Governor ---
            ItemAction::ToggleGovernor => {
                self.cfg.governor_enabled = !self.cfg.governor_enabled;
                custom_tweaked = true;
                wake_gov = true;
                save_auto = true;
            }
            ItemAction::ToggleAudioGuard => {
                self.cfg.audio_guard_xma = !self.cfg.audio_guard_xma;
                custom_tweaked = true;
                wake_gov = true;
                save_auto = true;
            }
            ItemAction::ToggleDspReverbBypass => {
                self.cfg.dsp_reverb_bypass = !self.cfg.dsp_reverb_bypass;
                custom_tweaked = true;
                save_auto = true;
            }
            ItemAction::CycleRenderPriority => {
                let d = if delta == 0 { 1 } else { delta };
                let vals = [-1i32, 0, 1, 2];
                let pos = vals
                    .iter()
                    .position(|&v| v == self.cfg.render_thread_priority)
                    .unwrap_or(2) as i32;
                self.cfg.render_thread_priority =
                    vals[(pos + d).rem_euclid(vals.len() as i32) as usize];
                custom_tweaked = true;
                wake_gov = true;
                save_auto = true;
            }
            ItemAction::CycleDstoragePriority => {
                let d = if delta == 0 { 1 } else { delta };
                let vals = [-1i32, 0, 1];
                let pos = vals
                    .iter()
                    .position(|&v| v == self.cfg.dstorage_thread_priority)
                    .unwrap_or(1) as i32;
                self.cfg.dstorage_thread_priority =
                    vals[(pos + d).rem_euclid(vals.len() as i32) as usize];
                custom_tweaked = true;
                wake_gov = true;
                save_auto = true;
            }
            ItemAction::CycleCompilerThrottle => {
                let d = if delta == 0 { 1 } else { delta };
                self.cfg.compiler_throttle = self.cfg.compiler_throttle.next(d);
                custom_tweaked = true;
                wake_gov = true;
                save_auto = true;
            }
            ItemAction::CycleProcessPriority => {
                let d = if delta == 0 { 1 } else { delta };
                self.cfg.process_priority = self.cfg.process_priority.next(d);
                custom_tweaked = true;
                wake_gov = true;
                save_auto = true;
            }
            ItemAction::ToggleEcoQos => {
                self.cfg.disable_eco_qos = !self.cfg.disable_eco_qos;
                custom_tweaked = true;
                wake_gov = true;
                save_auto = true;
            }
            ItemAction::ToggleHighResTimer => {
                self.cfg.high_res_timer_1ms = !self.cfg.high_res_timer_1ms;
                custom_tweaked = true;
                wake_gov = true;
                save_auto = true;
            }
            ItemAction::ToggleKeepAwake => {
                self.cfg.keep_awake = !self.cfg.keep_awake;
                custom_tweaked = true;
                wake_gov = true;
                save_auto = true;
            }
            ItemAction::CycleFpsCap => {
                let d = if delta == 0 { 1 } else { delta };
                let caps = [0u32, 24, 30, 40, 45, 60, 90, 120, 144];
                let pos = caps
                    .iter()
                    .position(|&c| c == self.cfg.fps_cap)
                    .unwrap_or(0) as i32;
                self.cfg.fps_cap = caps[(pos + d).rem_euclid(caps.len() as i32) as usize];
                custom_tweaked = true;
                wake_gov = true;
                save_auto = true;
            }
            ItemAction::CycleKeepRamGb => {
                let d = if delta == 0 { 1 } else { delta };
                let opts = [0u32, 8, 12, 16, 20];
                let pos = opts
                    .iter()
                    .position(|&g| g == self.cfg.keep_ram_gb)
                    .unwrap_or(0) as i32;
                self.cfg.keep_ram_gb = opts[(pos + d).rem_euclid(opts.len() as i32) as usize];
                custom_tweaked = true;
                wake_gov = true;
                save_auto = true;
            }

            // --- Larp Engine & DirectStorage ---
            ItemAction::ToggleInjectEnabled => {
                self.cfg.inject_enabled = !self.cfg.inject_enabled;
                custom_tweaked = true;
                save_auto = true;
            }
            ItemAction::CyclePipelineWaitMs => {
                let d = if delta == 0 { 1 } else { delta };
                let vals = [0u32, 4, 8, 12, 16];
                let pos = vals
                    .iter()
                    .position(|&v| v == self.cfg.pipeline_wait_ms)
                    .unwrap_or(2) as i32;
                self.cfg.pipeline_wait_ms = vals[(pos + d).rem_euclid(vals.len() as i32) as usize];
                custom_tweaked = true;
                save_auto = true;
            }
            ItemAction::ToggleKeepDrawnPipelines => {
                self.cfg.keep_drawn_pipelines = !self.cfg.keep_drawn_pipelines;
                custom_tweaked = true;
                save_auto = true;
            }
            ItemAction::ToggleKeepWorldLoad => {
                self.cfg.keep_world_load = !self.cfg.keep_world_load;
                custom_tweaked = true;
                save_auto = true;
            }
            ItemAction::ToggleKeepGraphicsPipelines => {
                self.cfg.keep_graphics_pipelines = !self.cfg.keep_graphics_pipelines;
                custom_tweaked = true;
                save_auto = true;
            }
            ItemAction::ToggleQuadPrewarm => {
                self.cfg.quad_prewarm = !self.cfg.quad_prewarm;
                custom_tweaked = true;
                save_auto = true;
            }
            ItemAction::ToggleHostFloatFast => {
                self.cfg.host_float_fast = !self.cfg.host_float_fast;
                custom_tweaked = true;
                save_auto = true;
            }
            ItemAction::ToggleResidencyPriority => {
                self.cfg.residency_priority = !self.cfg.residency_priority;
                custom_tweaked = true;
                save_auto = true;
            }
            ItemAction::CycleWaitSpinUs => {
                let d = if delta == 0 { 1 } else { delta };
                let vals = [0u32, 50, 100, 200];
                let pos = vals
                    .iter()
                    .position(|&v| v == self.cfg.wait_spin_us)
                    .unwrap_or(0) as i32;
                self.cfg.wait_spin_us = vals[(pos + d).rem_euclid(vals.len() as i32) as usize];
                custom_tweaked = true;
                save_auto = true;
            }
            ItemAction::ToggleNvapiCvv => {
                self.cfg.nvapi_cvv = !self.cfg.nvapi_cvv;
                custom_tweaked = true;
                save_auto = true;
            }
            ItemAction::ToggleWeatherFix => {
                self.cfg.weather_fix = !self.cfg.weather_fix;
                self.cfg
                    .mark_vodka_sync(crate::config::VodkaSyncMask::LAUNCHER_WEATHER);
                custom_tweaked = true;
                save_auto = true;
            }
            ItemAction::ToggleTextureAtCache => {
                self.cfg.texture_at_cache = !self.cfg.texture_at_cache;
                custom_tweaked = true;
                save_auto = true;
            }
            ItemAction::ToggleCopyMemo => {
                self.cfg.copy_memo = !self.cfg.copy_memo;
                custom_tweaked = true;
                save_auto = true;
            }
            ItemAction::CycleDescriptorStripes => {
                let d = if delta == 0 { 1 } else { delta };
                self.cfg.descriptor_stripes = self.cfg.descriptor_stripes.next(d);
                custom_tweaked = true;
                save_auto = true;
            }
            ItemAction::CyclePreloadThreads => {
                let d = if delta == 0 { 1 } else { delta };
                self.cfg.preload_threads = self.cfg.preload_threads.next(d);
                custom_tweaked = true;
                save_auto = true;
            }
            ItemAction::CyclePipelineHoldPrio => {
                let d = if delta == 0 { 1 } else { delta };
                self.cfg.pipeline_hold_prio = self.cfg.pipeline_hold_prio.next(d);
                custom_tweaked = true;
                save_auto = true;
            }
            ItemAction::CycleSubrenderWorkers => {
                let d = if delta == 0 { 1 } else { delta };
                self.cfg.subrender_workers = self.cfg.subrender_workers.next(d);
                self.cfg
                    .mark_vodka_sync(crate::config::VodkaSyncMask::LAUNCHER_SUBRENDER);
                custom_tweaked = true;
                save_auto = true;
            }
            ItemAction::CycleCoresMode => {
                let d = if delta == 0 { 1 } else { delta };
                self.cfg.cores_mode = self.cfg.cores_mode.next(d);
                custom_tweaked = true;
                save_auto = true;
            }
            ItemAction::CycleDstorageStaging => {
                let d = if delta == 0 { 1 } else { delta };
                let vals = [32u32, 64, 128, 256, 512];
                let pos = vals
                    .iter()
                    .position(|&v| v == self.cfg.dstorage_staging_mb)
                    .unwrap_or(1) as i32;
                self.cfg.dstorage_staging_mb =
                    vals[(pos + d).rem_euclid(vals.len() as i32) as usize];
                custom_tweaked = true;
                save_auto = true;
            }
            ItemAction::CycleDstorageWorkers => {
                let d = if delta == 0 { 1 } else { delta };
                let vals = [0u32, 4, 6, 8, 12, 16];
                let pos = vals
                    .iter()
                    .position(|&v| v == self.cfg.dstorage_workers)
                    .unwrap_or(0) as i32;
                self.cfg.dstorage_workers = vals[(pos + d).rem_euclid(vals.len() as i32) as usize];
                custom_tweaked = true;
                save_auto = true;
            }
            ItemAction::CycleDstorageCacheGb => {
                let d = if delta == 0 { 1 } else { delta };
                let vals = [32u32, 64, 128, 256];
                let pos = vals
                    .iter()
                    .position(|&v| v == self.cfg.dstorage_cache_gb)
                    .unwrap_or(1) as i32;
                self.cfg.dstorage_cache_gb =
                    vals[(pos + d).rem_euclid(vals.len() as i32) as usize];
                self.cfg
                    .mark_vodka_sync(crate::config::VodkaSyncMask::LAUNCHER_BUDGETS);
                custom_tweaked = true;
                save_auto = true;
            }

            // --- VRAM & RT ---
            ItemAction::ToggleAutoVram => {
                self.cfg.auto_vram_tuning = !self.cfg.auto_vram_tuning;
                self.cfg
                    .mark_vodka_sync(crate::config::VodkaSyncMask::LAUNCHER_BUDGETS);
                custom_tweaked = true;
                save_auto = true;
            }
            ItemAction::CycleStreamBudget => {
                let d = if delta == 0 { 1 } else { delta };
                let vals = [0u32, 1500, 2000, 2500, 3000, 4000, 5000, 6000];
                let pos = vals
                    .iter()
                    .position(|&v| v == self.cfg.stream_budget_mb)
                    .unwrap_or(0) as i32;
                self.cfg.stream_budget_mb = vals[(pos + d).rem_euclid(vals.len() as i32) as usize];
                self.cfg.auto_vram_tuning = false;
                self.cfg
                    .mark_vodka_sync(crate::config::VodkaSyncMask::LAUNCHER_BUDGETS);
                custom_tweaked = true;
                save_auto = true;
            }
            ItemAction::CycleCardBudget => {
                let d = if delta == 0 { 1 } else { delta };
                let vals = [0u32, 6144, 8192, 10240, 12288, 14336];
                let pos = vals
                    .iter()
                    .position(|&v| v == self.cfg.card_budget_mb)
                    .unwrap_or(0) as i32;
                self.cfg.card_budget_mb = vals[(pos + d).rem_euclid(vals.len() as i32) as usize];
                self.cfg
                    .mark_vodka_sync(crate::config::VodkaSyncMask::LAUNCHER_BUDGETS);
                custom_tweaked = true;
                save_auto = true;
            }
            ItemAction::CycleAliasShare => {
                let d = if delta == 0 { 1 } else { delta };
                self.cfg.alias_share = self.cfg.alias_share.next(d);
                self.cfg.auto_vram_tuning = false;
                custom_tweaked = true;
                save_auto = true;
            }
            ItemAction::CycleKeptMipsMb => {
                let d = if delta == 0 { 1 } else { delta };
                let vals: &[u32] = if !self.hw.is_amd && self.hw.vram_mb >= 14_500 {
                    &[0, 512, 768, 1024, 1536, 2048, 3072, 4096]
                } else {
                    &[0, 512, 768, 1024, 1536, 2048]
                };
                let pos = vals
                    .iter()
                    .position(|&v| v == self.cfg.kept_mips_mb)
                    .unwrap_or(0) as i32;
                self.cfg.kept_mips_mb = vals[(pos + d).rem_euclid(vals.len() as i32) as usize];
                self.cfg.auto_vram_tuning = false;
                self.cfg
                    .mark_vodka_sync(crate::config::VodkaSyncMask::LAUNCHER_BUDGETS);
                custom_tweaked = true;
                save_auto = true;
            }
            ItemAction::CycleRtPositionsMb => {
                let d = if delta == 0 { 1 } else { delta };
                let vals = [0u32, 512, 1024, 1536, 2048, 3072, 4095];
                let pos = vals
                    .iter()
                    .position(|&v| v == self.cfg.rt_positions_mb)
                    .unwrap_or(0) as i32;
                self.cfg.rt_positions_mb = vals[(pos + d).rem_euclid(vals.len() as i32) as usize];
                self.cfg.auto_vram_tuning = false;
                custom_tweaked = true;
                save_auto = true;
            }
            ItemAction::ToggleAmdCrashShield => {
                self.cfg.amd_crash_shield = !self.cfg.amd_crash_shield;
                custom_tweaked = true;
                save_auto = true;
                let on = self.cfg.amd_crash_shield;
                self.push_toast(
                    if on {
                        "AMD Crash Shield ON (1-Queue + Non-Sparse RT) — Click 'Apply & Restart Larp'!"
                    } else {
                        "AMD Crash Shield OFF — Click 'Apply & Restart Larp' for default async queues."
                    },
                    true,
                );
            }
            ItemAction::ToggleMemoryOrphans => {
                self.cfg.memory_orphans = !self.cfg.memory_orphans;
                custom_tweaked = true;
                save_auto = true;
            }

            // --- Visuals, DLSS, HDR & QoL ---
            ItemAction::CycleNeuralClarity => {
                let d = if delta == 0 { 1 } else { delta };
                self.cfg.neural_clarity = self.cfg.neural_clarity.next(d);
                self.cfg
                    .mark_vodka_sync(crate::config::VodkaSyncMask::SHARPENING);
                custom_tweaked = true;
                save_auto = true;
            }
            ItemAction::ToggleRsAntiBlur => {
                self.cfg.rs_anti_blur = !self.cfg.rs_anti_blur;
                self.cfg
                    .mark_vodka_sync(crate::config::VodkaSyncMask::ANTI_BLUR);
                custom_tweaked = true;
                save_auto = true;
                let on = self.cfg.rs_anti_blur;
                self.push_toast(
                    if on {
                        "RS Camera Anti-Blur ON (Live Motion-Adaptive Luma RCAS + 0.00ms idle)"
                    } else {
                        "RS Camera Anti-Blur OFF"
                    },
                    true,
                );
            }
            ItemAction::CycleRsMotionSharpness => {
                let d = if delta == 0 { 1 } else { delta };
                let vals = [25u32, 35, 45, 60, 75, 90, 100];
                let pos = vals
                    .iter()
                    .position(|&v| v == self.cfg.rs_motion_sharpness_pct)
                    .unwrap_or(2) as i32;
                self.cfg.rs_motion_sharpness_pct =
                    vals[(pos + d).rem_euclid(vals.len() as i32) as usize];
                custom_tweaked = true;
                save_auto = true;
            }
            ItemAction::CyclePicturePreset => {
                let d = if delta == 0 { 1 } else { delta };
                let next = self.cfg.picture.preset.next_selectable(d);
                self.cfg.picture.apply_preset(next);
                if next == crate::config::PicturePreset::CrispNoBlur
                    || next == crate::config::PicturePreset::PhotorealOvercast
                {
                    self.cfg.rs_anti_blur = true;
                    self.cfg
                        .mark_vodka_sync(crate::config::VodkaSyncMask::ANTI_BLUR);
                }
                self.push_toast(format!("Picture Preset: {}", next.name()), true);
                save_auto = true;
            }
            ItemAction::ApplyCrispNoBlurQuick => {
                if delta != 0 {
                    return DeferredIo::None;
                }
                self.cfg
                    .picture
                    .apply_preset(crate::config::PicturePreset::CrispNoBlur);
                self.cfg.rs_anti_blur = true;
                self.cfg.rs_motion_sharpness_pct = 55;
                self.cfg
                    .mark_vodka_sync(crate::config::VodkaSyncMask::ANTI_BLUR);
                self.push_toast(
                    "No Blur + Sharp APPLIED (RCAS 60% + Clarity 45% + De-Haze 20% + Anti-Vignette)!",
                    true,
                );
                save_auto = true;
            }
            ItemAction::ApplyAutoDayNightQuick => {
                if delta != 0 {
                    return DeferredIo::None;
                }
                self.cfg
                    .picture
                    .apply_preset(crate::config::PicturePreset::AutoDayNight);
                self.push_toast(
                    "Auto Day/Night APPLIED (Day: Cinema HDR • Night: Night Clarity • Smooth Dawn/Dusk Blend)!",
                    true,
                );
                save_auto = true;
            }
            ItemAction::ApplyPhotorealOvercastQuick => {
                if delta != 0 {
                    return DeferredIo::None;
                }
                self.cfg
                    .picture
                    .apply_preset(crate::config::PicturePreset::PhotorealOvercast);
                self.cfg.rs_anti_blur = true;
                self.cfg.rs_motion_sharpness_pct = 100;
                self.cfg
                    .mark_vodka_sync(crate::config::VodkaSyncMask::ANTI_BLUR);
                let weathers = m0_trainer_engine::weathers();
                let picked = weathers
                    .iter()
                    .find(|w| {
                        w.short_name.eq_ignore_ascii_case("OVERCAST")
                            || w.name.eq_ignore_ascii_case("Overcast")
                    })
                    .or_else(|| {
                        weathers.iter().find(|w| {
                            w.short_name.eq_ignore_ascii_case("HEAVYCLOUDS")
                                || w.name.eq_ignore_ascii_case("Heavy Clouds")
                        })
                    })
                    .or_else(|| {
                        weathers.iter().find(|w| {
                            w.short_name.eq_ignore_ascii_case("CLOUDS")
                                || w.name.eq_ignore_ascii_case("Clouds")
                        })
                    });
                if let Some(w) = picked {
                    let _ = m0_trainer_engine::enqueue(
                        m0_trainer_engine::MainThreadCmd::ForceWeather {
                            prev: w.id,
                            next: w.id,
                            interp: 0.0,
                            lock: false,
                        },
                    );
                    self.push_toast(
                        "Photoreal Overcast APPLIED (Cool Real-Life Grade + Anti-Blur + Overcast Sky)!",
                        true,
                    );
                } else {
                    self.push_toast(
                        "Photoreal Overcast APPLIED (Cool Real-Life Grade + Anti-Blur)!",
                        true,
                    );
                }
                save_auto = true;
            }
            ItemAction::AdjustPicSharpen => {
                if self.cfg.picture.preset == crate::config::PicturePreset::AutoDayNight {
                    self.cfg.picture = self
                        .cfg
                        .picture
                        .resolve_effective(m0_trainer_engine::cached_world_clock_hm());
                }
                let d = if delta == 0 { 1 } else { delta };
                let next = (self.cfg.picture.sharpen_pct as i32 + d * 5).clamp(0, 100) as u8;
                self.cfg.picture.sharpen_pct = next;
                self.cfg.picture.preset = if self.cfg.picture.is_neutral() {
                    crate::config::PicturePreset::Off
                } else {
                    crate::config::PicturePreset::Custom
                };
                save_auto = true;
            }
            ItemAction::AdjustPicClarity => {
                let d = if delta == 0 { 1 } else { delta };
                let next = (self.cfg.picture.clarity_pct as i32 + d * 5).clamp(0, 100) as u8;
                self.cfg.picture.clarity_pct = next;
                self.cfg.picture.preset = if self.cfg.picture.is_neutral() {
                    crate::config::PicturePreset::Off
                } else {
                    crate::config::PicturePreset::Custom
                };
                save_auto = true;
            }
            ItemAction::AdjustPicDehaze => {
                let d = if delta == 0 { 1 } else { delta };
                let next = (self.cfg.picture.dehaze_pct as i32 + d * 5).clamp(0, 100) as u8;
                self.cfg.picture.dehaze_pct = next;
                self.cfg.picture.preset = if self.cfg.picture.is_neutral() {
                    crate::config::PicturePreset::Off
                } else {
                    crate::config::PicturePreset::Custom
                };
                save_auto = true;
            }
            ItemAction::AdjustPicBrightness => {
                let d = if delta == 0 { 1 } else { delta };
                let next = (self.cfg.picture.brightness_pct as i32 + d * 2).clamp(-30, 30) as i8;
                self.cfg.picture.brightness_pct = next;
                self.cfg.picture.preset = if self.cfg.picture.is_neutral() {
                    crate::config::PicturePreset::Off
                } else {
                    crate::config::PicturePreset::Custom
                };
                save_auto = true;
            }
            ItemAction::AdjustPicContrast => {
                let d = if delta == 0 { 1 } else { delta };
                let next = (self.cfg.picture.contrast_pct as i32 + d * 2).clamp(-30, 40) as i8;
                self.cfg.picture.contrast_pct = next;
                self.cfg.picture.preset = if self.cfg.picture.is_neutral() {
                    crate::config::PicturePreset::Off
                } else {
                    crate::config::PicturePreset::Custom
                };
                save_auto = true;
            }
            ItemAction::AdjustPicGamma => {
                let d = if delta == 0 { 1 } else { delta };
                let next = (self.cfg.picture.gamma_pct as i32 + d * 5).clamp(70, 140) as u8;
                self.cfg.picture.gamma_pct = next;
                self.cfg.picture.preset = if self.cfg.picture.is_neutral() {
                    crate::config::PicturePreset::Off
                } else {
                    crate::config::PicturePreset::Custom
                };
                save_auto = true;
            }
            ItemAction::AdjustPicVibrance => {
                let d = if delta == 0 { 1 } else { delta };
                let next = (self.cfg.picture.vibrance_pct as i32 + d * 5).clamp(-40, 60) as i8;
                self.cfg.picture.vibrance_pct = next;
                self.cfg.picture.preset = if self.cfg.picture.is_neutral() {
                    crate::config::PicturePreset::Off
                } else {
                    crate::config::PicturePreset::Custom
                };
                save_auto = true;
            }
            ItemAction::AdjustPicSaturation => {
                let d = if delta == 0 { 1 } else { delta };
                let next = (self.cfg.picture.saturation_pct as i32 + d * 5).clamp(-50, 50) as i8;
                self.cfg.picture.saturation_pct = next;
                self.cfg.picture.preset = if self.cfg.picture.is_neutral() {
                    crate::config::PicturePreset::Off
                } else {
                    crate::config::PicturePreset::Custom
                };
                save_auto = true;
            }
            ItemAction::AdjustPicTemperature => {
                let d = if delta == 0 { 1 } else { delta };
                let next = (self.cfg.picture.temperature_pct as i32 + d * 5).clamp(-30, 30) as i8;
                self.cfg.picture.temperature_pct = next;
                self.cfg.picture.preset = if self.cfg.picture.is_neutral() {
                    crate::config::PicturePreset::Off
                } else {
                    crate::config::PicturePreset::Custom
                };
                save_auto = true;
            }
            ItemAction::AdjustPicShadowLift => {
                let d = if delta == 0 { 1 } else { delta };
                let next = (self.cfg.picture.shadow_lift_pct as i32 + d * 5).clamp(-20, 40) as i8;
                self.cfg.picture.shadow_lift_pct = next;
                self.cfg.picture.preset = if self.cfg.picture.is_neutral() {
                    crate::config::PicturePreset::Off
                } else {
                    crate::config::PicturePreset::Custom
                };
                save_auto = true;
            }
            ItemAction::AdjustPicVignette => {
                let d = if delta == 0 { 1 } else { delta };
                let next = (self.cfg.picture.vignette_pct as i32 + d * 5).clamp(-40, 50) as i8;
                self.cfg.picture.vignette_pct = next;
                self.cfg.picture.preset = if self.cfg.picture.is_neutral() {
                    crate::config::PicturePreset::Off
                } else {
                    crate::config::PicturePreset::Custom
                };
                save_auto = true;
            }
            ItemAction::TogglePicSplitCompare => {
                self.cfg.picture.split_compare = !self.cfg.picture.split_compare;
                let on = self.cfg.picture.split_compare;
                self.push_toast(
                    if on {
                        "Split Compare ON — Left = Vanilla  |  Right = Picture Settings"
                    } else {
                        "Split Compare OFF (Full Screen)"
                    },
                    true,
                );
                save_auto = true;
            }
            ItemAction::ResetPictureSettings => {
                if delta != 0 {
                    return DeferredIo::None;
                }
                self.cfg.picture = crate::config::PictureSettings::default();
                self.cfg.neural_clarity = crate::config::NeuralClarityMode::Off;
                self.cfg
                    .mark_vodka_sync(crate::config::VodkaSyncMask::SHARPENING);
                self.push_toast("Picture Settings reset to Vanilla (0.00ms GPU overhead)", true);
                save_auto = true;
            }
            ItemAction::OptimizeOptiScalerV10 => {
                io = DeferredIo::OptimizeOptiScalerV10(self.cfg.clone(), self.hw.clone());
            }
            ItemAction::CycleDlssPreset => {
                let d = if delta == 0 { 1 } else { delta };
                self.cfg.dlss_preset = self.cfg.dlss_preset.next(d);
                self.cfg
                    .mark_vodka_sync(crate::config::VodkaSyncMask::LAUNCHER_DLSS_PRESET);
                custom_tweaked = true;
                save_auto = true;
            }
            ItemAction::CycleShadowReplace => {
                let d = if delta == 0 { 1 } else { delta };
                self.cfg.nvidia_shadow_replace = self.cfg.nvidia_shadow_replace.next(d);
                custom_tweaked = true;
                save_auto = true;
            }
            ItemAction::ToggleKeepGameTaa => {
                self.cfg.keep_game_taa = !self.cfg.keep_game_taa;
                custom_tweaked = true;
                save_auto = true;
            }
            ItemAction::CycleReflexMode => {
                if !self.hw.is_nvidia {
                    self.push_toast(
                        "NVIDIA Reflex is NVIDIA-only (use Anti-Lag 2 on AMD).",
                        false,
                    );
                    return DeferredIo::None;
                }
                let d = if delta == 0 { 1 } else { delta };
                self.cfg.reflex_mode = self
                    .cfg
                    .reflex_mode
                    .next_for_hw(d, self.hw.supports_reflex2());
                self.cfg.enforce_reflex2_mutual_exclusion(&self.hw);
                crate::telemetry::set_reflex2_active(
                    self.hw.supports_reflex2()
                        && self.cfg.reflex_mode
                            == crate::config::ReflexMode::Reflex2FrameWarp,
                );
                self.cfg.mark_vodka_sync(crate::config::VodkaSyncMask::REFLEX);
                custom_tweaked = true;
                save_auto = true;
                sync_vodka_settings = true;
                let msg = match self.cfg.reflex_mode {
                    crate::config::ReflexMode::Reflex2FrameWarp => {
                        "Reflex 2 (Frame Warp) ON — FG, MFG Unlocker, V-Sync & FPS cap cleared! Restart to apply."
                    }
                    crate::config::ReflexMode::Reflex1 => "Reflex 1 (Low Latency + PCL) active.",
                    crate::config::ReflexMode::Off => "NVIDIA Reflex OFF.",
                };
                self.push_toast(msg, true);
            }
            ItemAction::ToggleReflexSleep => {
                self.cfg.reflex_sleep = !self.cfg.reflex_sleep;
                custom_tweaked = true;
                save_auto = true;
            }
            ItemAction::ToggleReflex2AntiSmear => {
                self.cfg.reflex2_anti_smear = !self.cfg.reflex2_anti_smear;
                self.cfg.mark_vodka_sync(crate::config::VodkaSyncMask::REFLEX);
                custom_tweaked = true;
                save_auto = true;
                sync_vodka_settings = true;
            }
            ItemAction::CycleReflex2DrawAhead => {
                const STEPS: [u32; 6] = [0, 40, 70, 100, 150, 200];
                let d = if delta == 0 { 1 } else { delta };
                let idx = STEPS
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, v)| v.abs_diff(self.cfg.reflex2_draw_ahead_pct))
                    .map(|(i, _)| i)
                    .unwrap_or(2);
                let next_i = (idx as isize + d as isize).rem_euclid(STEPS.len() as isize) as usize;
                self.cfg.reflex2_draw_ahead_pct = STEPS[next_i];
                self.cfg.mark_vodka_sync(crate::config::VodkaSyncMask::REFLEX);
                custom_tweaked = true;
                save_auto = true;
                sync_vodka_settings = true;
            }
            ItemAction::ToggleReflex2AllowFg => {
                self.cfg.reflex2_allow_fg = !self.cfg.reflex2_allow_fg;
                self.cfg.enforce_reflex2_mutual_exclusion(&self.hw);
                self.cfg.mark_vodka_sync(crate::config::VodkaSyncMask::REFLEX);
                custom_tweaked = true;
                save_auto = true;
                sync_vodka_settings = true;
                let msg = if self.cfg.reflex2_allow_fg {
                    "Frame Warp + FG Coexistence ON (for patched vodka-fw builds) — restart/sync F10 to apply."
                } else {
                    "Frame Warp + FG Coexistence OFF (stock safety lock restored)."
                };
                self.push_toast(msg, true);
            }
            ItemAction::ToggleReflex2TrueKeys => {
                self.cfg.reflex2_truekeys = !self.cfg.reflex2_truekeys;
                self.cfg.mark_vodka_sync(crate::config::VodkaSyncMask::REFLEX);
                custom_tweaked = true;
                save_auto = true;
                sync_vodka_settings = true;
            }
            ItemAction::ToggleVodkaRayReconstruction => {
                self.cfg.vodka_ray_reconstruction = !self.cfg.vodka_ray_reconstruction;
                self.cfg
                    .mark_vodka_sync(crate::config::VodkaSyncMask::RAY_RECON);
                custom_tweaked = true;
                save_auto = true;
                sync_vodka_settings = true;
            }
            ItemAction::ToggleGhRrRaw => {
                self.cfg.gh_rr_raw = !self.cfg.gh_rr_raw;
                custom_tweaked = true;
                save_auto = true;
            }
            ItemAction::ToggleGhRrCoat => {
                self.cfg.gh_rr_coat = !self.cfg.gh_rr_coat;
                custom_tweaked = true;
                save_auto = true;
            }
            ItemAction::ToggleGhRtGiUltra => {
                self.cfg.gh_rt_gi_ultra = !self.cfg.gh_rt_gi_ultra;
                custom_tweaked = true;
                save_auto = true;
            }
            ItemAction::ToggleGhSkipAimPrefetch => {
                self.cfg.gh_skip_aim_prefetch = !self.cfg.gh_skip_aim_prefetch;
                custom_tweaked = true;
                save_auto = true;
            }
            ItemAction::ToggleGhWaveFolded => {
                self.cfg.gh_wave_folded = !self.cfg.gh_wave_folded;
                custom_tweaked = true;
                save_auto = true;
            }
            ItemAction::ToggleGhD16Bias => {
                self.cfg.gh_d16_bias = !self.cfg.gh_d16_bias;
                custom_tweaked = true;
                save_auto = true;
            }
            ItemAction::ToggleGhRecordRoom => {
                self.cfg.gh_record_room = !self.cfg.gh_record_room;
                custom_tweaked = true;
                save_auto = true;
            }
            ItemAction::ToggleGhNativeMenu => {
                self.cfg.gh_native_menu = !self.cfg.gh_native_menu;
                custom_tweaked = true;
                save_auto = true;
            }
            ItemAction::CycleVodkaSharpener => {
                self.cfg.vodka_sharpener = self.cfg.vodka_sharpener.next();
                self.cfg
                    .mark_vodka_sync(crate::config::VodkaSyncMask::SHARPENER);
                custom_tweaked = true;
                save_auto = true;
                sync_vodka_settings = true;
            }
            ItemAction::ToggleVodkaAsyncCompute => {
                self.cfg.vodka_async_compute = !self.cfg.vodka_async_compute;
                self.cfg
                    .mark_vodka_sync(crate::config::VodkaSyncMask::LAUNCHER_ASYNC);
                custom_tweaked = true;
                save_auto = true;
                sync_vodka_settings = true;
            }
            ItemAction::ToggleVodkaVsync => {
                self.cfg.vodka_vsync = !self.cfg.vodka_vsync;
                self.cfg
                    .mark_vodka_sync(crate::config::VodkaSyncMask::LAUNCHER_VSYNC);
                custom_tweaked = true;
                save_auto = true;
                sync_vodka_settings = true;
            }
            ItemAction::ToggleVodkaHidePipelineBanner => {
                self.cfg.vodka_hide_pipeline_banner = !self.cfg.vodka_hide_pipeline_banner;
                self.cfg
                    .mark_vodka_sync(crate::config::VodkaSyncMask::LAUNCHER_BANNER);
                custom_tweaked = true;
                save_auto = true;
                sync_vodka_settings = true;
            }
            ItemAction::CycleVodkaDrawScale => {
                let d = if delta == 0 { 1 } else { delta };
                let vals = [50u32, 60, 70, 80, 90, 100];
                let pos = vals
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, v)| v.abs_diff(self.cfg.vodka_draw_scale_pct))
                    .map(|(i, _)| i)
                    .unwrap_or(vals.len() - 1) as i32;
                self.cfg.vodka_draw_scale_pct =
                    vals[(pos + d).rem_euclid(vals.len() as i32) as usize];
                self.cfg
                    .mark_vodka_sync(crate::config::VodkaSyncMask::DENSITY_SCALE);
                custom_tweaked = true;
                save_auto = true;
                sync_vodka_settings = true;
            }
            ItemAction::CycleVodkaCrowdDensity => {
                let d = if delta == 0 { 1 } else { delta };
                let vals = [50u32, 65, 75, 85, 100];
                let pos = vals
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, v)| v.abs_diff(self.cfg.vodka_crowd_density_pct))
                    .map(|(i, _)| i)
                    .unwrap_or(vals.len() - 1) as i32;
                self.cfg.vodka_crowd_density_pct =
                    vals[(pos + d).rem_euclid(vals.len() as i32) as usize];
                self.cfg
                    .mark_vodka_sync(crate::config::VodkaSyncMask::DENSITY_SCALE);
                custom_tweaked = true;
                save_auto = true;
                sync_vodka_settings = true;
            }
            ItemAction::CycleVodkaTrafficDensity => {
                let d = if delta == 0 { 1 } else { delta };
                let vals = [50u32, 65, 75, 85, 100];
                let pos = vals
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, v)| v.abs_diff(self.cfg.vodka_traffic_density_pct))
                    .map(|(i, _)| i)
                    .unwrap_or(vals.len() - 1) as i32;
                self.cfg.vodka_traffic_density_pct =
                    vals[(pos + d).rem_euclid(vals.len() as i32) as usize];
                self.cfg
                    .mark_vodka_sync(crate::config::VodkaSyncMask::DENSITY_SCALE);
                custom_tweaked = true;
                save_auto = true;
                sync_vodka_settings = true;
            }
            ItemAction::CycleDisplayMode => {
                let d = if delta == 0 { 1 } else { delta };
                self.cfg.display_mode = self.cfg.display_mode.next(d);
                custom_tweaked = true;
                save_auto = true;
            }
            ItemAction::CycleBorderlessFlip => {
                let d = if delta == 0 { 1 } else { delta };
                self.cfg.borderless_flip = self.cfg.borderless_flip.next(d);
                custom_tweaked = true;
                save_auto = true;
            }
            ItemAction::ToggleNoTearing => {
                self.cfg.no_tearing = !self.cfg.no_tearing;
                self.cfg
                    .mark_vodka_sync(crate::config::VodkaSyncMask::LAUNCHER_TEARING);
                custom_tweaked = true;
                save_auto = true;
            }
            ItemAction::ToggleHdr => {
                self.cfg.hdr_enabled = !self.cfg.hdr_enabled;
                custom_tweaked = true;
                save_auto = true;
                if self.cfg.hdr_enabled {
                    let wst = crate::hdr_ctl::cached_windows_hdr_status();
                    let (msg, ok) = if wst.queried && !wst.hdr_supported {
                        (
                            "Native HDR10 ON — Monitor does not advertise Windows HDR support!",
                            false,
                        )
                    } else if wst.wcg_acm_active {
                        (
                            "Native HDR10 ON — Apply & Restart Larp (Tip: disable Win11 ACM in Color Mgmt if HDR reverts)",
                            true,
                        )
                    } else {
                        (
                            "Native HDR10 ON — M0 auto-enables Windows HDR on Restart & restores SDR on exit!",
                            true,
                        )
                    };
                    self.push_toast(msg, ok);
                } else {
                    self.push_toast(
                        "Native HDR10 OFF — Click 'Apply & Restart Larp' to return to SDR.",
                        true,
                    );
                }
            }
            ItemAction::ToggleStretch => {
                self.cfg.stretch_aspect = !self.cfg.stretch_aspect;
                custom_tweaked = true;
                save_auto = true;
            }
            ItemAction::ToggleFgHudless => {
                self.cfg.fg_hudless = !self.cfg.fg_hudless;
                custom_tweaked = true;
                save_auto = true;
            }
            ItemAction::ToggleFgPaceMade => {
                self.cfg.fg_pace_made = !self.cfg.fg_pace_made;
                custom_tweaked = true;
                save_auto = true;
            }
            ItemAction::ToggleMfgUnlocker => {
                self.cfg.mfg_unlocker = !self.cfg.mfg_unlocker;
                self.cfg
                    .mark_vodka_sync(crate::config::VodkaSyncMask::LAUNCHER_MFG);
                let stepped_back_reflex2 = self.cfg.mfg_unlocker
                    && !self.cfg.reflex2_allow_fg
                    && self.cfg.reflex_mode == crate::config::ReflexMode::Reflex2FrameWarp;
                if stepped_back_reflex2 {
                    self.cfg.reflex_mode = crate::config::ReflexMode::Reflex1;
                    self.cfg.mark_vodka_sync(crate::config::VodkaSyncMask::REFLEX);
                    crate::telemetry::set_reflex2_active(false);
                    sync_vodka_settings = true;
                }
                custom_tweaked = true;
                save_auto = true;
                let msg = if self.cfg.mfg_unlocker {
                    if stepped_back_reflex2 {
                        "RTX 40 MFG Unlocker ON — Reflex 2 stepped back to Reflex 1 to prevent NGX conflict!"
                    } else if self.hw.supports_ada_builtin_mfg_unlock() {
                        "RTX 40 MFG Unlocker ON (LARP_MFG_UNLOCKER=1) — Apply & Restart Larp for native 3x–6x DLSS MFG!"
                    } else if self.hw.supports_dlss_mfg() {
                        "RTX 50 Blackwell already supports native 2x–6x MFG without unlocker."
                    } else if self.hw.is_nvidia {
                        "MFG Unlocker ON — RTX 20/30 requires Streamline DLLs + external mfg\\winmm.dll beside larp.exe."
                    } else {
                        "MFG Unlocker is NVIDIA-only (safely ignored on AMD/Intel)."
                    }
                } else {
                    "RTX 40 MFG Unlocker OFF — Click 'Apply & Restart Larp' to return to stock 2x cap."
                };
                self.push_toast(msg, true);
            }
            ItemAction::ToggleEvenPacing => {
                self.cfg.even_pacing = !self.cfg.even_pacing;
                custom_tweaked = true;
                save_auto = true;
            }
            ItemAction::ToggleAmdAntiLag2 => {
                self.cfg.amd_antilag2 = !self.cfg.amd_antilag2;
                custom_tweaked = true;
                save_auto = true;
            }
            ItemAction::CycleFsrFgVersion => {
                let d = if delta == 0 { 1 } else { delta };
                self.cfg.fsr_fg_version = self.cfg.fsr_fg_version.next(d);
                custom_tweaked = true;
                save_auto = true;
            }
            ItemAction::CycleUpscalerChoice => {
                let d = if delta == 0 { 1 } else { delta };
                self.cfg.upscaler_choice = self
                    .cfg
                    .upscaler_choice
                    .next_for_vendor(d, self.hw.supports_dlss());
                custom_tweaked = true;
                save_auto = true;
            }
            ItemAction::CycleFrameGeneratorChoice => {
                let d = if delta == 0 { 1 } else { delta };
                self.cfg.frame_generator_choice = self
                    .cfg
                    .frame_generator_choice
                    .next_for_vendor(d, self.hw.supports_dlss_fg());
                custom_tweaked = true;
                save_auto = true;
            }
            ItemAction::ToggleFsrAutoExposure => {
                self.cfg.fsr_auto_exposure = !self.cfg.fsr_auto_exposure;
                custom_tweaked = true;
                save_auto = true;
            }
            ItemAction::ToggleAmdInlineSmallCopies => {
                self.cfg.amd_inline_small_copies = !self.cfg.amd_inline_small_copies;
                custom_tweaked = true;
                save_auto = true;
            }
            ItemAction::ApplyAmdNrSafeF10 => {
                if delta != 0 {
                    return DeferredIo::None;
                }
                self.cfg.upscaler_choice = crate::config::UpscalerChoiceMode::Fsr;
                self.cfg.amd_antilag2 = true;
                self.cfg.neural_clarity = crate::config::NeuralClarityMode::Off;
                self.cfg.mark_vodka_sync(crate::config::VodkaSyncMask::ALL);
                self.restart_needed = true;
                io = DeferredIo::ApplyAmdF10Profile(true);
            }
            ItemAction::ApplyAmdFsr4F10 => {
                if delta != 0 {
                    return DeferredIo::None;
                }
                self.cfg.upscaler_choice = crate::config::UpscalerChoiceMode::Fsr;
                self.cfg.frame_generator_choice = crate::config::FrameGeneratorChoiceMode::Fsr;
                self.cfg.amd_antilag2 = true;
                self.cfg.mark_vodka_sync(crate::config::VodkaSyncMask::ALL);
                self.restart_needed = true;
                io = DeferredIo::ApplyAmdF10Profile(false);
            }
            ItemAction::OpenAmdnrPage => {
                if delta != 0 {
                    return DeferredIo::None;
                }
                self.push_toast("Opening 3zwr1/AMD-NR---OptiScaler (AMDNR 0.3.5.8.30) Releases...", true);
                io = DeferredIo::OpenReleasePage(crate::amd_support::AMDNR_RELEASES_URL.to_owned());
            }
            ItemAction::OpenAmdlss5Page => {
                if delta != 0 {
                    return DeferredIo::None;
                }
                self.push_toast("Opening Wehaveall/AMDLSS5 GitHub Releases...", true);
                io = DeferredIo::OpenReleasePage(crate::amd_support::AMDLSS5_RELEASES_URL.to_owned());
            }
            ItemAction::OpenNeuralHubPage => {
                if delta != 0 {
                    return DeferredIo::None;
                }
                self.push_toast("Opening danielblnc/DLSS-NR-on-AMD (NeuralHub) Releases...", true);
                io = DeferredIo::OpenReleasePage(crate::amd_support::NEURALHUB_RELEASES_URL.to_owned());
            }
            ItemAction::OpenFsrSdkPage => {
                if delta != 0 {
                    return DeferredIo::None;
                }
                self.push_toast("Opening official AMD FidelityFX SDK v2.4.0 (FSR 4.1.2)...", true);
                io = DeferredIo::OpenReleasePage(crate::amd_support::FSR_SDK_REPO_URL.to_owned());
            }
            ItemAction::CyclePromptsMode => {
                let d = if delta == 0 { 1 } else { delta };
                self.cfg.prompts_mode = self.cfg.prompts_mode.next(d);
                custom_tweaked = true;
                save_auto = true;
            }
            ItemAction::CycleMouseCamera => {
                let d = if delta == 0 { 1 } else { delta };
                self.cfg.mouse_camera = self.cfg.mouse_camera.next(d);
                custom_tweaked = true;
                save_auto = true;
            }
            ItemAction::ToggleKeyboardDriving => {
                self.cfg.keyboard_driving = !self.cfg.keyboard_driving;
                custom_tweaked = true;
                save_auto = true;
            }
            ItemAction::ToggleFlightMouse => {
                self.cfg.flight_mouse = !self.cfg.flight_mouse;
                custom_tweaked = true;
                save_auto = true;
            }
            ItemAction::ToggleDsTriggers => {
                self.cfg.ds_triggers = !self.cfg.ds_triggers;
                self.cfg
                    .mark_vodka_sync(crate::config::VodkaSyncMask::LAUNCHER_DS_TRIGGERS);
                custom_tweaked = true;
                save_auto = true;
            }
            ItemAction::ToggleTrainerCompat => {
                self.cfg.trainer_compat = !self.cfg.trainer_compat;
                custom_tweaked = true;
                save_auto = true;
            }
            ItemAction::ToggleAutoLaunchZrox => {
                self.cfg.auto_launch_zrox = !self.cfg.auto_launch_zrox;
                save_auto = true;
            }
            ItemAction::ToggleLarpPerfBoot => {
                self.cfg.larp_perf_overlay_boot = !self.cfg.larp_perf_overlay_boot;
                self.cfg
                    .mark_vodka_sync(crate::config::VodkaSyncMask::LAUNCHER_PERF);
                custom_tweaked = true;
                save_auto = true;
            }
            ItemAction::LaunchNeuralScreen => {
                if delta != 0 {
                    return DeferredIo::None;
                }
                io = DeferredIo::LaunchNeuralScreen;
            }
            ItemAction::LaunchZroxMod => {
                if delta != 0 {
                    return DeferredIo::None;
                }
                io = DeferredIo::LaunchZroxMod;
            }

            // --- HUD & Themes ---
            ItemAction::ToggleHud => {
                self.cfg.hud_enabled = !self.cfg.hud_enabled;
                save_auto = true;
            }
            ItemAction::ToggleHudSparkline => {
                self.cfg.hud_sparkline = !self.cfg.hud_sparkline;
                save_auto = true;
            }
            ItemAction::CycleHudCorner => {
                let d = if delta == 0 { 1 } else { delta };
                self.cfg.hud_corner = self.cfg.hud_corner.next(d);
                save_auto = true;
            }
            ItemAction::CycleUiScale => {
                let d = if delta == 0 { 1 } else { delta };
                self.cfg.ui_scale = self.cfg.ui_scale.next(d);
                save_auto = true;
            }
            ItemAction::CycleLanguage => {
                let d = if delta == 0 { 1 } else { delta };
                self.cfg.language = self.cfg.language.next(d);
                save_auto = true;
            }
            ItemAction::CycleTheme => {
                let d = if delta == 0 { 1 } else { delta };
                self.cfg.theme = self.cfg.theme.next(d);
                save_auto = true;
            }
            ItemAction::ToggleImpactCard => {
                self.cfg.show_impact_card = !self.cfg.show_impact_card;
                save_auto = true;
            }
            ItemAction::CycleOpenHotkey => {
                let d = if delta == 0 { 1 } else { delta };
                let choices: Vec<u32> = OPEN_VK_CHOICES
                    .iter()
                    .copied()
                    .filter(|&k| {
                        k != self.cfg.trainer_vk
                            && k != self.cfg.waypoint_vk
                            && k != self.cfg.deliver_veh_vk
                    })
                    .collect();
                if !choices.is_empty() {
                    let pos = choices
                        .iter()
                        .position(|&v| v == self.cfg.open_vk)
                        .unwrap_or(0) as i32;
                    self.cfg.open_vk =
                        choices[(pos + d).rem_euclid(choices.len() as i32) as usize];
                }
                save_auto = true;
            }
            ItemAction::CycleTrainerHotkey => {
                let d = if delta == 0 { 1 } else { delta };
                let choices: Vec<u32> = TRAINER_VK_CHOICES
                    .iter()
                    .copied()
                    .filter(|&k| {
                        k != self.cfg.open_vk
                            && k != self.cfg.waypoint_vk
                            && k != self.cfg.deliver_veh_vk
                    })
                    .collect();
                if !choices.is_empty() {
                    let pos = choices
                        .iter()
                        .position(|&v| v == self.cfg.trainer_vk)
                        .unwrap_or(0) as i32;
                    self.cfg.trainer_vk =
                        choices[(pos + d).rem_euclid(choices.len() as i32) as usize];
                }
                save_auto = true;
            }
            ItemAction::CycleWaypointHotkey => {
                let d = if delta == 0 { 1 } else { delta };
                let choices: Vec<u32> = WAYPOINT_VK_CHOICES
                    .iter()
                    .copied()
                    .filter(|&k| {
                        k == 0
                            || (k != self.cfg.open_vk
                                && k != self.cfg.trainer_vk
                                && k != self.cfg.deliver_veh_vk)
                    })
                    .collect();
                if !choices.is_empty() {
                    let pos = choices
                        .iter()
                        .position(|&v| v == self.cfg.waypoint_vk)
                        .unwrap_or(0) as i32;
                    self.cfg.waypoint_vk =
                        choices[(pos + d).rem_euclid(choices.len() as i32) as usize];
                }
                save_auto = true;
            }
            ItemAction::CycleDeliverVehHotkey => {
                let d = if delta == 0 { 1 } else { delta };
                let choices: Vec<u32> = DELIVER_VEH_VK_CHOICES
                    .iter()
                    .copied()
                    .filter(|&k| {
                        k == 0
                            || (k != self.cfg.open_vk
                                && k != self.cfg.trainer_vk
                                && k != self.cfg.waypoint_vk)
                    })
                    .collect();
                if !choices.is_empty() {
                    let pos = choices
                        .iter()
                        .position(|&v| v == self.cfg.deliver_veh_vk)
                        .unwrap_or(0) as i32;
                    self.cfg.deliver_veh_vk =
                        choices[(pos + d).rem_euclid(choices.len() as i32) as usize];
                }
                save_auto = true;
            }
            ItemAction::BindOpenPad => {
                if delta == 0 {
                    crate::set_pad_capture_slot(1);
                    self.push_toast(
                        "Press & release Controller / DualShock buttons (Esc = cancel, Backspace = Off)...",
                        true,
                    );
                } else {
                    let choices: Vec<u32> = crate::gamepad::OPEN_PAD_CHOICES
                        .iter()
                        .copied()
                        .filter(|&m| m == 0 || m != self.cfg.deliver_veh_pad)
                        .collect();
                    self.cfg.open_pad = crate::gamepad::cycle_pad_choice(
                        self.cfg.open_pad,
                        delta,
                        &choices,
                        self.cfg.trainer_pad,
                        self.cfg.waypoint_pad,
                    );
                    save_auto = true;
                }
            }
            ItemAction::BindTrainerPad => {
                if delta == 0 {
                    crate::set_pad_capture_slot(2);
                    self.push_toast(
                        "Press & release Controller / DualShock buttons for Trainer (Esc = cancel, Backspace = Off)...",
                        true,
                    );
                } else {
                    let choices: Vec<u32> = crate::gamepad::TRAINER_PAD_CHOICES
                        .iter()
                        .copied()
                        .filter(|&m| m == 0 || m != self.cfg.deliver_veh_pad)
                        .collect();
                    self.cfg.trainer_pad = crate::gamepad::cycle_pad_choice(
                        self.cfg.trainer_pad,
                        delta,
                        &choices,
                        self.cfg.open_pad,
                        self.cfg.waypoint_pad,
                    );
                    save_auto = true;
                }
            }
            ItemAction::BindWaypointPad => {
                if delta == 0 {
                    crate::set_pad_capture_slot(3);
                    self.push_toast(
                        "Press & release Controller / DualShock buttons for Waypoint (Esc = cancel, Backspace = Off)...",
                        true,
                    );
                } else {
                    let choices: Vec<u32> = crate::gamepad::WAYPOINT_PAD_CHOICES
                        .iter()
                        .copied()
                        .filter(|&m| m == 0 || m != self.cfg.deliver_veh_pad)
                        .collect();
                    self.cfg.waypoint_pad = crate::gamepad::cycle_pad_choice(
                        self.cfg.waypoint_pad,
                        delta,
                        &choices,
                        self.cfg.open_pad,
                        self.cfg.trainer_pad,
                    );
                    save_auto = true;
                }
            }
            ItemAction::BindDeliverVehPad => {
                if delta == 0 {
                    crate::set_pad_capture_slot(4);
                    self.push_toast(
                        "Press & release Controller / DualShock buttons for Registered Ride (Esc = cancel, Backspace = Off)...",
                        true,
                    );
                } else {
                    let choices: Vec<u32> = crate::gamepad::DELIVER_VEH_PAD_CHOICES
                        .iter()
                        .copied()
                        .filter(|&m| m == 0 || m != self.cfg.waypoint_pad)
                        .collect();
                    self.cfg.deliver_veh_pad = crate::gamepad::cycle_pad_choice(
                        self.cfg.deliver_veh_pad,
                        delta,
                        &choices,
                        self.cfg.open_pad,
                        self.cfg.trainer_pad,
                    );
                    save_auto = true;
                }
            }
            ItemAction::ToggleAutoCheckUpdates => {
                self.cfg.auto_check_updates = !self.cfg.auto_check_updates;
                save_auto = true;
            }
            ItemAction::ToggleAutoInstallUpdates => {
                self.cfg.auto_install_updates = !self.cfg.auto_install_updates;
                save_auto = true;
            }
            ItemAction::ToggleQuickHotkeys => {
                self.cfg.quick_hotkeys = !self.cfg.quick_hotkeys;
                save_auto = true;
            }
            ItemAction::ToggleMouseNav => {
                self.cfg.mouse_nav = !self.cfg.mouse_nav;
                save_auto = true;
            }

            // --- Deferred Disk / Restart / Maintenance ---
            ItemAction::SaveConfig => {
                if delta != 0 {
                    return DeferredIo::None;
                }
                io = DeferredIo::SaveIniWithToast(self.cfg.clone());
            }
            ItemAction::SyncLarpFiles => {
                if delta != 0 {
                    return DeferredIo::None;
                }
                io = DeferredIo::SyncLarpFiles(self.cfg.clone(), self.hw.clone());
            }
            ItemAction::SyncAndRestart => {
                if delta != 0 {
                    return DeferredIo::None;
                }
                io = DeferredIo::SyncAndRestartLarp(self.cfg.clone(), self.hw.clone());
            }
            ItemAction::LaunchNvidiaHeapFix => {
                if delta != 0 {
                    return DeferredIo::None;
                }
                io = DeferredIo::LaunchNvidiaHeapFix;
            }
            ItemAction::ZipSanitizedLogs => {
                if delta != 0 {
                    return DeferredIo::None;
                }
                io = DeferredIo::ZipSanitizedLogs;
            }
            ItemAction::ResetStutters => {
                if delta != 0 {
                    return DeferredIo::None;
                }
                telemetry::reset_stutter_counters();
                self.push_toast("Reset stutter & hitch counters", true);
            }
            ItemAction::CheckGithubUpdateNow => {
                if delta != 0 {
                    return DeferredIo::None;
                }
                self.push_toast("Checking GitHub (AntiDajjal/m0-mod-menu) for updates...", true);
                io = DeferredIo::CheckGithubUpdateNow;
            }
            ItemAction::InstallGithubUpdateNow => {
                if delta != 0 {
                    return DeferredIo::None;
                }
                self.push_toast("Checking & auto-updating M0 Mod Menu (SHA-256 verified)...", true);
                io = DeferredIo::InstallGithubUpdateNow;
            }
            ItemAction::OpenReleasePage => {
                if delta != 0 {
                    return DeferredIo::None;
                }
                let url = match crate::updater::current_state() {
                    crate::updater::UpdateState::UpdateAvailable { html_url, .. } => html_url,
                    _ => crate::updater::RELEASES_PAGE_URL.to_owned(),
                };
                io = DeferredIo::OpenReleasePage(url);
            }
            ItemAction::OpenSupportPage => {
                if delta != 0 {
                    return DeferredIo::None;
                }
                self.push_toast(
                    format!(
                        "Opening {}'s support page ({})...",
                        crate::updater::CREATOR_NAME,
                        crate::updater::SUPPORT_URL
                    ),
                    true,
                );
                io = DeferredIo::OpenReleasePage(crate::updater::SUPPORT_URL.to_owned());
            }

            // --- Built-In GTA VI Trainer (v4.0.0) ---
            ItemAction::Trainer(crate::trainer_ui::TrainerAction::OpenProtagRoster(lead)) => {
                if delta != 0 {
                    return DeferredIo::None;
                }
                self.trainer.protag_roster_lead = lead.min(1);
                self.trainer.protag_roster_page = 0;
                self.stack.push((self.submenu, self.cursor));
                self.submenu = SubmenuId::TrainerProtagRoster;
                self.cursor = 0;
                self.rebuild_items();
                self.dirty_ui = true;
                return DeferredIo::None;
            }
            ItemAction::Trainer(
                ta @ crate::trainer_ui::TrainerAction::SpawnVehicle(_),
            ) if delta == 0
                && self.trainer.veh_open_customize
                && m0_trainer_engine::status().attached =>
            {
                // Spawn, then open "Customize This Car" (it fills in as soon as the car exists).
                if let Some((msg, ok)) =
                    crate::trainer_ui::execute_trainer_action(ta, 0, &mut self.trainer)
                {
                    self.push_toast(msg, ok);
                }
                self.stack.push((self.submenu, self.cursor));
                self.submenu = SubmenuId::TrainerVehicleCustomize;
                self.cursor = 0;
                self.rebuild_items();
                self.dirty_ui = true;
                return DeferredIo::None;
            }
            ItemAction::Trainer(ta) => {
                if let Some((msg, ok)) =
                    crate::trainer_ui::execute_trainer_action(ta, delta, &mut self.trainer)
                {
                    self.push_toast(msg, ok);
                }
                self.rebuild_items();
                self.dirty_ui = true;
                return DeferredIo::None;
            }
        }

        if custom_tweaked {
            self.cfg.mark_custom_tweak();
            if matches!(item_mode, ApplyMode::PreDeviceAuto | ApplyMode::SyncSettings) {
                self.restart_needed = true;
            }
        }
        self.cfg.sanitize_guardrails();
        if wake_gov {
            governor::update_config(&self.cfg);
        }
        if wake_dlss5 {
            injector::enforce_live_dlss5_fg_exclusion(&self.cfg, &self.hw);
            if self.cfg.dlss5_enabled {
                neural_engine::mark_boot_ready_and_start(&self.cfg);
            } else {
                neural_engine::update_config(&self.cfg);
            }
        }
        if save_auto && matches!(io, DeferredIo::None) {
            if sync_vodka_settings
                || matches!(
                    action,
                    ItemAction::ApplyPreset(_) | ItemAction::AutoTuneForHardware
                )
                || matches!(item_mode, ApplyMode::SyncSettings | ApplyMode::PreDeviceAuto)
            {
                io = DeferredIo::SaveAndSyncOptionsSilent(self.cfg.clone(), self.hw.clone());
            } else {
                io = DeferredIo::SaveIniSilent(self.cfg.clone());
            }
        }
        if matches!(
            io,
            DeferredIo::SaveAndSyncOptionsSilent(..)
                | DeferredIo::SyncLarpFiles(..)
                | DeferredIo::SyncAndRestartLarp(..)
        ) {
            self.cfg.clear_vodka_sync();
        }
        self.rebuild_items();
        self.dirty_ui = true;
        io
    }

    pub fn tick_periodic(&mut self) {
        if let Some((text, ok)) = crate::trainer_ui::finish_pending_save_look(&mut self.trainer) {
            self.push_toast(text, ok);
            if ok
                && matches!(
                    self.submenu,
                    SubmenuId::TrainerOutfitsManager
                        | SubmenuId::TrainerBodyStudio
                        | SubmenuId::TrainerEquippedParts
                )
            {
                self.rebuild_items();
            }
            self.dirty_ui = true;
        }
        if let Some(tag) = crate::updater::take_update_applied_notice() {
            self.push_toast(
                format!(
                    "M0 {tag} auto-installed (SHA-256 verified)! Active next launch or Apply & Restart Larp."
                ),
                true,
            );
            if self.open && self.submenu == SubmenuId::Diagnostics {
                self.rebuild_items();
            }
        }
        if let Some((tag, _)) = crate::updater::take_new_update_notice() {
            self.push_toast(
                format!(
                    "M0 Update {tag} available on GitHub! Open Diagnostics -> Download & Install M0 Update."
                ),
                true,
            );
        }
        if let Some(ref toast) = self.toast
            && Instant::now() >= toast.expires_at
        {
            self.toast = None;
            self.dirty_ui = true;
        }
        if self.open && self.submenu.is_trainer() {
            m0_trainer_engine::poll_telemetry_if_due();
            if crate::veh_preview::take_newly_ready() {
                self.dirty_ui = true;
            }
            if self.last_diag_refresh.elapsed() >= Duration::from_millis(700) {
                self.last_diag_refresh = Instant::now();
                // Only live-status submenus need periodic 700 ms rebuilds; static catalog/wardrobe/outfit
                // browsers (`TrainerOutfitsManager`, `TrainerClothing*`, `TrainerGroomingStudio`,
                // `TrainerTattooStudio`) already rebuild synchronously on user navigation/actions and
                // must never run heavy list rebuilds on the D3D12 `Present()` render thread.
                if matches!(
                    self.submenu,
                    SubmenuId::TrainerHome
                        | SubmenuId::TrainerPresets
                        | SubmenuId::TrainerProfile
                        | SubmenuId::TrainerMoney
                        | SubmenuId::TrainerProtagSwap
                        | SubmenuId::TrainerProtagRoster
                        | SubmenuId::TrainerCustomChars
                        | SubmenuId::TrainerAnimals
                        | SubmenuId::TrainerStatus
                        | SubmenuId::TrainerVehicles
                        | SubmenuId::TrainerVehicleCustoms
                        | SubmenuId::TrainerVehicleCustomize
                        | SubmenuId::TrainerVehicleCustomizeMore
                        | SubmenuId::TrainerRegisteredVehicles
                        | SubmenuId::TrainerWeapons
                        | SubmenuId::TrainerWeaponArmory
                        | SubmenuId::TrainerWeaponLoadouts
                        | SubmenuId::TrainerPeds
                        | SubmenuId::TrainerGoofyHub
                        | SubmenuId::TrainerChaosRoulette
                        | SubmenuId::TrainerEquippedParts
                        | SubmenuId::TrainerBodyStudio
                ) || (self.submenu == SubmenuId::TrainerPicture
                    && self.cfg.picture.preset == crate::config::PicturePreset::AutoDayNight)
                {
                    self.rebuild_items();
                }
                self.dirty_ui = true;
            }
        } else if self.open
            && (matches!(self.submenu, SubmenuId::Diagnostics | SubmenuId::Dlss5Engine)
                || (self.submenu == SubmenuId::PictureStudio
                    && self.cfg.picture.preset == crate::config::PicturePreset::AutoDayNight))
            && self.last_diag_refresh.elapsed()
                >= if self.submenu == SubmenuId::Dlss5Engine {
                    Duration::from_millis(350)
                } else {
                    Duration::from_secs(1)
                }
        {
            self.last_diag_refresh = Instant::now();
            self.rebuild_items();
            self.dirty_ui = true;
        }
    }

    fn snap_cursor_to_selectable(&mut self, dir: i32) {
        if self.items.is_empty() {
            self.cursor = 0;
            return;
        }
        if self.cursor >= self.items.len() {
            self.cursor = self.items.len() - 1;
        }
        if !self.items[self.cursor].is_divider {
            return;
        }
        let step = if dir >= 0 { 1 } else { -1 };
        let len = self.items.len() as i32;
        let mut idx = (self.cursor as i32).clamp(0, len - 1);
        for _ in 0..len {
            if !self.items[idx as usize].is_divider {
                self.cursor = idx as usize;
                return;
            }
            idx = (idx + step).rem_euclid(len);
        }
    }

    pub fn rebuild_items(&mut self) {
        let c = &self.cfg;
        let hw = &self.hw;
        let slot_tag = |idx: usize| if self.slot_saved[idx] { "SAVED" } else { "EMPTY" };

        self.items = match self.submenu {
            SubmenuId::Main => {
                let ns = neural_engine::snapshot();
                let larp_root = crate::config::resolve_larp_root();
                let (dlss5_label, dlss5_badge, dlss5_on, dlss5_impact, dlss5_detail) = if hw.is_amd {
                    let amd_nr = crate::amd_support::detect_amd_neural_backend(&larp_root);
                    let fsr_st = crate::amd_support::detect_fsr_runtime(&larp_root);
                    let (badge, ok) = if amd_nr.is_installed() {
                        (amd_nr.short_badge(), true)
                    } else if fsr_st.is_latest_sdk_240() {
                        ("FSR 4.1.2", true)
                    } else if fsr_st.is_ready() {
                        ("FSR OK", true)
                    } else {
                        ("AMD HUB", false)
                    };
                    (
                        "AMD DLSS 5 & FSR 4.1 Hub",
                        badge,
                        ok,
                        "AMDLSS5 / NeuralHub coexistence + FSR 4.1.2 SDK 2.4.0",
                        "Live AMD NR backend detector, FSR 4.1.2 / FG 4.0.2 status, NR-safe F10 profile & links.",
                    )
                } else {
                    let on = c.dlss5_enabled || ns.phase == neural_engine::EnginePhase::Active;
                    let badge = if ns.phase == neural_engine::EnginePhase::Active {
                        "ON"
                    } else if c.dlss5_enabled {
                        "ARMED"
                    } else {
                        "OFF"
                    };
                    (
                        "DLSS 5 Neural Engine",
                        badge,
                        on,
                        "Built-in DLSS 5 NR + 3x FG (Shift+Insert)",
                        "Headless 10-bit DDA capture, NVOFA motion, and 60 FPS pacer.",
                    )
                };
                let tr_st = m0_trainer_engine::status();
                let (tr_badge, tr_ok) = if tr_st.active_cheats > 0 {
                    (format!("{} ON", tr_st.active_cheats), true)
                } else if tr_st.attached {
                    ("LIVE".to_owned(), true)
                } else if tr_st.rvas_loaded {
                    ("READY".to_owned(), true)
                } else {
                    ("SETUP".to_owned(), false)
                };
                vec![
                    MenuItem::submenu_badge(
                        "Auto-Tune & Presets",
                        SubmenuId::Presets,
                        hw.vram_tier().short_label(),
                        hw.vram_mb > 0,
                        ApplyMode::Action,
                        "Auto-tunes for your PC + Max RT Series X/S 2K & 4K + 5 slots",
                        format!(
                            "Active: {} • Detected: {}.",
                            if matches!(
                                c.active_profile,
                                crate::config::ActiveProfile::Template(
                                    crate::config::SmartPreset::StockClean
                                )
                            ) {
                                "STOCK (0 M0 GFX)"
                            } else {
                                c.active_profile.badge()
                            },
                            hw.hardware_summary()
                        ),
                    ),
                    MenuItem::submenu_badge(
                        dlss5_label,
                        SubmenuId::Dlss5Engine,
                        dlss5_badge,
                        dlss5_on,
                        ApplyMode::LiveInstant,
                        dlss5_impact,
                        dlss5_detail,
                    ),
                    MenuItem::submenu(
                        "CPU & Thread Governor",
                        SubmenuId::LiveGovernor,
                        ApplyMode::LiveInstant,
                        "Live thread priority, EcoQoS, 1ms timer, FPS cap",
                        "Tunes Larp audio, frame pacer, DirectStorage, and compiler threads live.",
                    ),
                    MenuItem::submenu(
                        "Larp Engine & Storage",
                        SubmenuId::EngineSpeedups,
                        ApplyMode::SyncSettings,
                        "Shader hitches, Hot Drawn PSOs, v1.2.4 caches",
                        "Controls pipeline wait cap, drawn PSO residency, lookup caches, and NVMe.",
                    ),
                    MenuItem::submenu(
                        "VRAM & Ray Tracing",
                        SubmenuId::VramManager,
                        ApplyMode::SyncSettings,
                        "Live VRAM monitor, mip cap, and sparse RT pool",
                        "Balances GPU streaming, alias pools, kept mips, and DXR triangle memory.",
                    ),
                    MenuItem::submenu_badge(
                        "Visuals & Controls",
                        SubmenuId::VisualsQol,
                        if !c.picture.is_neutral() {
                            c.picture.preset.name().to_ascii_uppercase()
                        } else {
                            "LIVE".to_owned()
                        },
                        !c.picture.is_neutral(),
                        ApplyMode::LiveInstant,
                        if hw.is_amd {
                            "Picture Settings (No Blur / Sharpen), FSR 4.1.2, Anti-Lag 2 & HDR"
                        } else {
                            "Picture Settings (No Blur / Sharpen), DLSS M/K, Shadow Fix & HDR"
                        },
                        "Live No-Blur, Sharpness, De-Haze, Color grading, upscaler, HDR & controls.",
                    ),
                    MenuItem::submenu(
                        "HUD & Themes",
                        SubmenuId::HudThemes,
                        ApplyMode::LiveInstant,
                        "FPS HUD, frametime graph, themes, and hotkeys",
                        "Customize overlay corner, glass theme, info card, and mouse navigation.",
                    ),
                    MenuItem::submenu(
                        "Diagnostics",
                        SubmenuId::Diagnostics,
                        ApplyMode::Info,
                        if hw.is_amd {
                            "Live bottleneck check, FSR 4.1.2, and switches"
                        } else {
                            "Live bottleneck check, NVIDIA heap, and switches"
                        },
                        "Inspect active v1.2.4 switches, thread priorities, and zip logs.",
                    ),
                    MenuItem::divider("QUICK ACTIONS"),
                    MenuItem::submenu_badge(
                        &format!("M0 GTA VI Trainer [{}]", vk_display_name(c.trainer_vk)),
                        SubmenuId::TrainerHome,
                        tr_badge,
                        tr_ok,
                        ApplyMode::LiveInstant,
                        "Built-in Trainer, Vehicle Showroom & Protagonist Swap",
                        "All-in-one trainer with live 2D vehicle renders & crash-shielded swap.",
                    ),
                    MenuItem::action_btn(
                        "Apply & Restart Larp",
                        ItemAction::SyncAndRestart,
                        ApplyMode::SyncSettings,
                        "Saves options.ini / F10 settings and relaunches",
                        "Writes safe backups and cleanly restarts Series X or Series S.",
                    ),
                ]
            }

            SubmenuId::Presets => {
                let larp_root = crate::config::resolve_larp_root();
                let runtime_tag = if hw.is_nvidia {
                    let nv = injector::detect_nvidia_dlss_runtime(&larp_root);
                    let mfg_ready = c.effective_max_fg_mult(hw) >= 3;
                    nv.short_badge(mfg_ready).to_owned()
                } else if hw.is_amd {
                    crate::amd_support::detect_fsr_runtime(&larp_root).short_badge()
                } else {
                    hw.recommended_upscaler().to_ascii_uppercase()
                };
                let rec_f10 = hw.recommended_f10_target_for_cfg(c);
                let rec_fg_label = if let Some(m) = rec_f10.expected_larp_fg_mult(c, hw) {
                    format!("{}x {} FG", m, hw.recommended_frame_generator().to_ascii_uppercase())
                } else {
                    "No FG (60Hz Panel)".to_owned()
                };
                let rec_res_label = match hw.display_res_tier() {
                    1080 => "1080p",
                    2160 => "4K",
                    _ => "1440p",
                };
                let mut preset_items = vec![
                MenuItem::status(
                    "Detected PC",
                    hw.tuning_tier_label(),
                    hw.vram_mb > 0,
                    "Auto-detected via DXGI, CPUID, Display API & Larp Modules",
                    format!(
                        "{} • {} • Rec: {}.",
                        hw.hardware_summary(),
                        runtime_tag,
                        rec_f10.name(),
                    ),
                ),
                MenuItem::action_btn(
                    "Auto-Optimize PC + F10 Settings",
                    ItemAction::AutoTuneWithF10Sync,
                    ApplyMode::SyncSettings,
                    "1-click Auto-Tune for BOTH options.ini AND Larp F10 settings.ini!",
                    format!(
                        "Sets optimal F10 ({}, {}, {}, Reflex/Anti-Lag) + VRAM/CPU tuning & backs up settings.ini.",
                        rec_f10.name(),
                        runtime_tag,
                        rec_fg_label,
                    ),
                ),
                MenuItem::action_btn(
                    "Re-Detect & Auto-Tune (Keep F10)",
                    ItemAction::AutoTuneForHardware,
                    ApplyMode::Action,
                    "Calibrates VRAM, CPU threads & options.ini without editing F10",
                    format!(
                        "Auto-tunes for {} ({}G VRAM, {}T, {}G RAM) while keeping your current F10 settings.",
                        hw.short_gpu_name(),
                        hw.vram_gb_rounded(),
                        hw.logical_cpus,
                        hw.total_ram_gb_rounded(),
                    ),
                ),
                MenuItem::status(
                    "Active Profile",
                    c.active_profile.badge(),
                    true,
                    "Switches to CUSTOM when you tweak any knob",
                    format!("F10 Sync: {}.", c.f10_picture_target.name()),
                ),
                MenuItem::divider("QUICK PRESETS"),
                MenuItem::action_btn(
                    "Smart Auto-Tuned",
                    ItemAction::ApplyPreset(SmartPreset::SmartBalanced),
                    ApplyMode::Action,
                    "Hardware-calibrated defaults — keeps current F10 picture",
                    format!(
                        "Tuned for {} ({}G VRAM, {}T CPU, {}G RAM): {} alias, {} DS workers.",
                        hw.short_gpu_name(),
                        hw.vram_gb_rounded(),
                        hw.logical_cpus,
                        hw.total_ram_gb_rounded(),
                        hw.recommended_alias_share().name(),
                        if hw.recommended_dstorage_workers() == 0 {
                            "Auto".to_owned()
                        } else {
                            hw.recommended_dstorage_workers().to_string()
                        }
                    ),
                ),
                MenuItem::action_btn(
                    "Max FPS (Series S 1440p)",
                    ItemAction::ApplyPreset(SmartPreset::MaxFpsSeriesS),
                    ApplyMode::Action,
                    "Highest base FPS — ideal for 6-8 core CPUs & 8-12 GB GPUs",
                    format!(
                        "Series S {} Quality + {} + Crisp clarity.",
                        if rec_res_label == "1080p" || (hw.vram_mb > 0 && hw.vram_mb < 11_500) { "1080p" } else { "1440p" },
                        if hw.is_low_refresh_panel() { "No FG (60Hz)".to_owned() } else { format!("2x {} FG", hw.recommended_frame_generator().to_ascii_uppercase()) },
                    ),
                ),
                MenuItem::action_btn(
                    "Series X Balanced (1440p)",
                    ItemAction::ApplyPreset(SmartPreset::SeriesXBalanced),
                    ApplyMode::Action,
                    "Monitor-scaled Series X RT Quality",
                    format!(
                        "Scales to your display ({}) & VRAM: {} Quality, {}, Natural clarity.",
                        if hw.vram_mb > 0 && hw.vram_mb < 10_500 { "1080p" } else if rec_res_label == "4K" && hw.vram_mb >= 14_500 { "4K" } else { rec_res_label },
                        hw.recommended_upscaler().to_ascii_uppercase(),
                        if hw.is_low_refresh_panel() { "No FG (60Hz)".to_owned() } else { format!("2x {} FG", hw.recommended_frame_generator().to_ascii_uppercase()) },
                    ),
                ),
                MenuItem::divider("MAX RT — SERIES X & S (2K & 4K)"),
                MenuItem::action_btn(
                    "Max RT — Series X (2K / 1440p)",
                    ItemAction::ApplyPreset(SmartPreset::MaxRtDlss5CitySafe),
                    ApplyMode::Action,
                    "Full Series X RT at 2K (1440p) + sparse RT pool + city-safe",
                    format!(
                        "2560x1440 {} Quality, {}x {} FG, keeps all patched RT shaders & trims city draw calls.",
                        hw.recommended_upscaler().to_ascii_uppercase(),
                        c.effective_max_fg_mult(hw),
                        hw.recommended_frame_generator().to_ascii_uppercase()
                    ),
                ),
                MenuItem::action_btn(
                    "Max RT — Series S (2K / 1440p)",
                    ItemAction::ApplyPreset(SmartPreset::MaxRtSeriesS2k),
                    ApplyMode::Action,
                    "High-FPS Series S Max RT at 2K (1440p) + city-safe tuning",
                    format!(
                        "2560x1440 Series S {} Quality, {}x {} FG, lighter CPU/VRAM load with full RT Realism clarity.",
                        hw.recommended_upscaler().to_ascii_uppercase(),
                        c.effective_max_fg_mult(hw).min(3),
                        hw.recommended_frame_generator().to_ascii_uppercase()
                    ),
                ),
                MenuItem::action_btn(
                    "Max RT — Series X (4K / 2160p)",
                    ItemAction::ApplyPreset(SmartPreset::MaxRtSeriesX4k),
                    ApplyMode::Action,
                    "Flagship Series X Max RT at 4K (2160p) + sparse RT pool",
                    format!(
                        "3840x2160 Series X {} Quality, {}x {} FG, full patched RT shaders & city-safe draw calls.",
                        hw.recommended_upscaler().to_ascii_uppercase(),
                        c.effective_max_fg_mult(hw),
                        hw.recommended_frame_generator().to_ascii_uppercase()
                    ),
                ),
                MenuItem::action_btn(
                    "Max RT — Series S (4K / 2160p)",
                    ItemAction::ApplyPreset(SmartPreset::MaxRtSeriesS4k),
                    ApplyMode::Action,
                    "Crisp 4K (2160p) Series S Max RT with lighter base GPU load",
                    format!(
                        "3840x2160 Series S {} Quality, {}x {} FG, 4K sharpness with smoother base FPS & RT Realism.",
                        hw.recommended_upscaler().to_ascii_uppercase(),
                        c.effective_max_fg_mult(hw).min(3),
                        hw.recommended_frame_generator().to_ascii_uppercase()
                    ),
                ),
                MenuItem::divider("MORE PRESETS"),
                MenuItem::action_btn(
                    "Max Visuals (4K + High FG)",
                    ItemAction::ApplyPreset(SmartPreset::MaxVisualsRt),
                    ApplyMode::Action,
                    "Series X 4K output for 16-24 GB+ GPUs (clean stock culling)",
                    format!(
                        "Monitor/VRAM-scaled {} Quality, {}, dedicated VRAM pools & Cinematic clarity.",
                        hw.recommended_upscaler().to_ascii_uppercase(),
                        if hw.is_low_refresh_panel() { "No FG (60Hz)".to_owned() } else { format!("{}x {} FG", c.effective_max_fg_mult(hw).min(3), hw.recommended_frame_generator().to_ascii_uppercase()) },
                    ),
                ),
                MenuItem::action_btn(
                    "PS5 Pro Quality (12 GB+ RT)",
                    ItemAction::ApplyPreset(SmartPreset::Ps5ProQuality),
                    ApplyMode::Action,
                    "VIctory Bogdy V3 PS5 Pro RT/High preset (12 GB+ VRAM recommended)",
                    "Series X Hardware RT, High/Ultra shadows & BVH, VRS off, Medium volumetrics, 16x Aniso & Weather Fix.",
                ),
                MenuItem::action_btn(
                    "Low-VRAM Safe (6-12 GB)",
                    ItemAction::ApplyPreset(SmartPreset::LowVramSafe),
                    ApplyMode::Action,
                    "Prevents PCIe spillover on 6-12 GB cards",
                    "Series S 1080p, 2500 MB stream budget, shared alias pools & 512 MiB mips.",
                ),
                ];
                if hw.is_nvidia {
                    preset_items.push(MenuItem::action_btn(
                        "DLSS 5 Neural (No F10 FG)",
                        ItemAction::ApplyPreset(SmartPreset::Dlss5Neural),
                        ApplyMode::Action,
                        "NVIDIA-only DLSS 5 NeuralScreen (disables F10 FG & tweaks)",
                        "Enables DLSS 5 Neural scaled to your display (1080p/2K/4K) with F10 Frame Gen, Reflex 2, and extra post-processing off.",
                    ));
                }
                preset_items.extend([
                MenuItem::action_btn(
                    "Stock Clean (0 M0 Gfx / A/B)",
                    ItemAction::ApplyPreset(SmartPreset::StockClean),
                    ApplyMode::Action,
                    "Zero M0 graphics tweaks — keeps [F4] Trainer & [Insert] Menu",
                    "Restores stock priorities and disables all M0 graphics/env/INI overrides.",
                ),
                MenuItem::divider("CUSTOM SLOTS (1-5)"),
                MenuItem::value(
                    "F10 Picture Sync",
                    c.f10_picture_target.name(),
                    ItemAction::CycleF10PictureTarget,
                    ApplyMode::SyncSettings,
                    "Optional F10 settings.ini sync on Apply",
                    "Leave on Keep Current F10 to manage picture settings yourself in F10.",
                ),
                MenuItem::action_btn(
                    "Load Slot #1 (Unleashed)",
                    ItemAction::LoadSlot(1),
                    ApplyMode::Action,
                    "Restores saved slot_1.ini",
                    format!("Status: {}.", slot_tag(0)),
                ),
                MenuItem::action_btn(
                    "Save -> Slot #1",
                    ItemAction::SaveSlot(1),
                    ApplyMode::Action,
                    "Saves current settings to slot_1.ini",
                    format!("Current slot status: {}.", slot_tag(0)),
                ),
                MenuItem::action_btn(
                    "Load Slot #2 (Locked Pace)",
                    ItemAction::LoadSlot(2),
                    ApplyMode::Action,
                    "Restores saved slot_2.ini",
                    format!("Status: {}.", slot_tag(1)),
                ),
                MenuItem::action_btn(
                    "Save -> Slot #2",
                    ItemAction::SaveSlot(2),
                    ApplyMode::Action,
                    "Saves current settings to slot_2.ini",
                    format!("Current slot status: {}.", slot_tag(1)),
                ),
                MenuItem::action_btn(
                    "Load Slot #3 (Series S)",
                    ItemAction::LoadSlot(3),
                    ApplyMode::Action,
                    "Restores saved slot_3.ini",
                    format!("Status: {}.", slot_tag(2)),
                ),
                MenuItem::action_btn(
                    "Save -> Slot #3",
                    ItemAction::SaveSlot(3),
                    ApplyMode::Action,
                    "Saves current settings to slot_3.ini",
                    format!("Current slot status: {}.", slot_tag(2)),
                ),
                MenuItem::action_btn(
                    "Load Slot #4 (Max RT - X)",
                    ItemAction::LoadSlot(4),
                    ApplyMode::Action,
                    "Restores Series X Max RT slot_4.ini",
                    format!("Status: {}.", slot_tag(3)),
                ),
                MenuItem::action_btn(
                    "Save -> Slot #4",
                    ItemAction::SaveSlot(4),
                    ApplyMode::Action,
                    "Saves current settings to slot_4.ini",
                    format!("Current slot status: {}.", slot_tag(3)),
                ),
                MenuItem::action_btn(
                    "Load Slot #5 (Max RT - S)",
                    ItemAction::LoadSlot(5),
                    ApplyMode::Action,
                    "Restores Series S Max RT slot_5.ini",
                    format!("Status: {}.", slot_tag(4)),
                ),
                MenuItem::action_btn(
                    "Save -> Slot #5",
                    ItemAction::SaveSlot(5),
                    ApplyMode::Action,
                    "Saves current settings to slot_5.ini",
                    format!("Current slot status: {}.", slot_tag(4)),
                ),
                MenuItem::divider("APPLY CHANGES"),
                MenuItem::action_btn(
                    "Sync Only (Next Launch)",
                    ItemAction::SyncLarpFiles,
                    ApplyMode::SyncSettings,
                    "Writes options.ini without restarting now",
                    "Changes take effect the next time you start Larp.",
                ),
                MenuItem::action_btn(
                    "Apply & Restart Larp",
                    ItemAction::SyncAndRestart,
                    ApplyMode::SyncSettings,
                    "Writes configs and restarts Larp cleanly",
                    "Applies all engine, VRAM, and picture changes immediately.",
                ),
            ]);
            preset_items
            }

            SubmenuId::Dlss5Engine if hw.is_amd => {
                let larp_root = crate::config::resolve_larp_root();
                let amd_nr = crate::amd_support::detect_amd_neural_backend(&larp_root);
                let amdnr_st = crate::amd_support::inspect_amdnr_install(&larp_root);
                let fsr_st = crate::amd_support::detect_fsr_runtime(&larp_root);
                let f10_fg = injector::active_framegen_multiplier().unwrap_or(1);
                let amd_fg_conflict = amd_nr.is_installed() && f10_fg >= 2;
                let fsr_tier = crate::amd_support::recommended_fsr_tier_label(hw);

                match self.dlss5_tab {
                    // Tab 0: AMD Neural Engine & FSR 4.1.2 Hub
                    0 => {
                        let backend_detail = if amd_nr == crate::amd_support::AmdNeuralBackend::AmdnrOptiScaler {
                            format!(
                                "{} • {} • {}",
                                amd_nr.display_name(),
                                amdnr_st.active_runtimes_summary(),
                                amd_nr.hotkey_hint()
                            )
                        } else {
                            format!("{} • {}", amd_nr.display_name(), amd_nr.hotkey_hint())
                        };
                        let mut rows = vec![
                            MenuItem::status(
                                "AMD DLSS 5 Backend",
                                amd_nr.short_badge(),
                                amd_nr.is_installed(),
                                if amd_nr == crate::amd_support::AmdNeuralBackend::AmdnrOptiScaler {
                                    "AMDNR 0.3.5.8.30 detected (Mochi 0.1.1 / lmxxf / XeFG 6x)"
                                } else if amd_nr.is_installed() {
                                    "Detected in Larp\\bin — coexists cleanly with M0 dxgi.dll"
                                } else {
                                    "Optional AMD DLSS 5 add-on (AMDNR 0.3.5.8.30 / AMDLSS5 / NeuralHub)"
                                },
                                backend_detail,
                            ),
                            MenuItem::status(
                                "AMD FSR Runtime",
                                fsr_st.short_badge(),
                                fsr_st.is_ready(),
                                if fsr_st.is_latest_sdk_240() {
                                    "Official AMD FidelityFX SDK v2.4.0 (FSR 4.1.2 + FG 4.0.2)"
                                } else if fsr_st.is_ready() {
                                    "Update to FSR 4.1.2 + FG 4.0.2 in M0-Mod-Menu-Larp.exe"
                                } else {
                                    "Click 'Download FSR 4.1.2' in M0-Mod-Menu-Larp.exe"
                                },
                                fsr_st.detail_line(),
                            ),
                            MenuItem::status(
                                "Radeon Compatibility",
                                format!("{} • {fsr_tier}", hw.gpu_arch.short_name()),
                                true,
                                "RDNA 4 / RDNA 3 / RDNA 2 support matrix",
                                crate::amd_support::amd_arch_support_summary(hw),
                            ),
                        ];
                        if amdnr_st.has_dual_proxy_conflict {
                            rows.push(MenuItem::status(
                                "Dual Proxy Conflict",
                                format!("{} PROXIES", amdnr_st.proxy_count),
                                false,
                                "Multiple OptiScaler proxies in Larp\\bin! Keep ONLY ONE (or use AMDNR Anywhere)",
                                "AMDNR 0.3.5.8 FAQ: having 2+ OptiScaler proxy DLLs (e.g. dxgi.dll + d3d12.dll/version.dll) causes hooks to collide or crash.",
                            ));
                        }
                        rows.extend([
                            MenuItem::value(
                                "Built-In Neural Clarity",
                                c.neural_clarity.name(),
                                ItemAction::CycleNeuralClarity,
                                ApplyMode::LiveInstant,
                                "Zero-cost DX12 sharpening fallback (keep Off with AMDNR / AMDLSS5)",
                                "Built-in M0 HLSL clarity shader works on all AMD cards; keep Off when AMDNR/AMDLSS5/NeuralHub runs.",
                            ),
                            MenuItem::divider("OFFICIAL AMD DLSS 5 & FSR DOWNLOADS"),
                            MenuItem::action_btn(
                                "Apply AMD NR-Safe F10 Profile",
                                ItemAction::ApplyAmdNrSafeF10,
                                ApplyMode::SyncSettings,
                                "Sets FSR Quality, Sharpening OFF & F10 FG OFF for AMDNR / AMDLSS5 / NeuralHub",
                                "Prevents neural sharpening halos and double Frame Generation when running AMDNR 0.3.5.8, AMDLSS5, or NeuralHub.",
                            ),
                            MenuItem::action_btn(
                                "Tune AMDNR / OptiScaler INI",
                                ItemAction::OptimizeOptiScalerV10,
                                ApplyMode::SyncSettings,
                                "NR-Safe Sharpening OFF + Dxgi=auto + XeFG 6x (RDNA 3/4) / FSRFG Set B",
                                "Tunes Larp\\bin\\OptiScaler.ini for AMDNR 0.3.5.8.30 without overwriting Mochi/lmxxf/NeuralHub keys.",
                            ),
                            MenuItem::action_btn(
                                "Open AMDNR 0.3.5.8.30 (Mochi 0.1.1 + XeFG 6x)",
                                ItemAction::OpenAmdnrPage,
                                ApplyMode::Action,
                                "3zwr1/AMD-NR---OptiScaler — Mochi 0.1.1 ACO/HLSL, FSR 4.1.2 Fast, XeFG 6x & Anywhere",
                                "Opens official AMDNR 0.3.5.8.30 GitHub Releases (or 1-click SHA-256 download in M0-Mod-Menu-Larp.exe -> Settings).",
                            ),
                            MenuItem::action_btn(
                                "Open AMDLSS5 Releases (RX 9000/7000)",
                                ItemAction::OpenAmdlss5Page,
                                ApplyMode::Action,
                                "Wehaveall/AMDLSS5 v2.5 — Vulkan NR + Neural Apex 2x-6x FG",
                                "Opens official AMDLSS5 GitHub Releases. Uses version.dll (M0 dxgi.dll imports version.dll cleanly!).",
                            ),
                            MenuItem::action_btn(
                                "Open NeuralHub Releases (RX 9000/7000/6000)",
                                ItemAction::OpenNeuralHubPage,
                                ApplyMode::Action,
                                "danielblnc/DLSS-NR-on-AMD v0.9 — D3D12 + RDNA 2 HIP NR/FG",
                                "Opens official NeuralHub GitHub Releases. M0 hooks the real swapchain without wrapping (coexists cleanly!).",
                            ),
                        ]);
                        rows
                    }
                    // Tab 1: Boost & AMD Frame Gen / FSR Controls
                    1 => vec![
                        MenuItem::status(
                            "Frame Gen Sync",
                            if amd_fg_conflict {
                                format!("CONFLICT: F10 {}x + AMD NR!", f10_fg)
                            } else if f10_fg >= 2 {
                                format!("F10 {}x FSR FG Active", f10_fg)
                            } else if amd_nr.is_installed() {
                                "F10 Off (Apex / NR FG Ready)".into()
                            } else {
                                "F10 FG Off".into()
                            },
                            !amd_fg_conflict,
                            if amd_fg_conflict {
                                "Conflict: turn Larp F10 Frame Gen OFF when using AMDNR XeFG / AMDLSS5 Apex / NeuralHub FG"
                            } else {
                                "Clean — never stack two Frame Generators at once"
                            },
                            "Use either AMDNR XeFG 6x / AMDLSS5 Apex / NeuralHub FG (F10 FG OFF) or Larp native FSR-FG 4.0.2 / 3.1.6.",
                        ),
                        MenuItem::value(
                            "Upscaler Backend",
                            c.upscaler_choice.name(),
                            ItemAction::CycleUpscalerChoice,
                            ApplyMode::SyncSettings,
                            "Auto / AMD FSR (4.1.2 / 3.1.6) / DittoSR / Off",
                            "Sets LARP_UPSCALER cleanly. Keep Auto or FSR for AMDLSS5 & NeuralHub.",
                        ),
                        MenuItem::value(
                            "Frame Gen Backend",
                            c.frame_generator_choice.name(),
                            ItemAction::CycleFrameGeneratorChoice,
                            ApplyMode::SyncSettings,
                            "Auto / AMD FSR FG (4.0.2) / Larp MVFG / DittoSR",
                            "Sets LARP_FRAME_GENERATOR for Larp's F10 Frame Generation.",
                        ),
                        MenuItem::value(
                            "AMD FSR FG Version",
                            c.fsr_fg_version.name(),
                            ItemAction::CycleFsrFgVersion,
                            ApplyMode::SyncSettings,
                            "Auto = 4.0.2 (SDK 2.4); pin 3.1.6 or 3.1 if RX 9000 FG glitches",
                            "Sets LARP_FSR_FG_VERSION & fsr_fg_version in options.ini.",
                        ),
                        MenuItem::toggle(
                            "FSR Auto-Exposure",
                            c.fsr_auto_exposure,
                            ItemAction::ToggleFsrAutoExposure,
                            ApplyMode::SyncSettings,
                            "Turn OFF if FSR causes brightness pumping at night",
                            "OFF sets LARP_FSR_AUTO_EXPOSURE=0 to disable FFX_UPSCALE_ENABLE_AUTO_EXPOSURE.",
                        ),
                        MenuItem::toggle(
                            "AMD Anti-Lag 2",
                            c.amd_antilag2,
                            ItemAction::ToggleAmdAntiLag2,
                            ApplyMode::SyncSettings,
                            "Recommended ON on AMD (auto-pauses during Frame Gen)",
                            "Sets LARP_ANTILAG2=1 on LarpCity AMD builds to reduce input latency.",
                        ),
                        MenuItem::toggle(
                            "Even Frame Pacing",
                            c.even_pacing,
                            ItemAction::ToggleEvenPacing,
                            ApplyMode::SyncSettings,
                            "Prevents catch-up judder after late frames under FG",
                            "Sets LARP_EVEN_PACING=1 so frames stay evenly spaced.",
                        ),
                    ],
                    // Tab 2: Display, HDR & Stability
                    2 => vec![
                        MenuItem::toggle(
                            "Native HDR10",
                            c.hdr_enabled,
                            ItemAction::ToggleHdr,
                            ApplyMode::SyncSettings,
                            "Auto-engages Win11 HDR at boot & restores SDR on exit",
                            "Sets LARP_HDR=1 + DARNER_HDR=1 before CreateDXGIFactory.",
                        ),
                        MenuItem::value(
                            "Borderless Flip",
                            c.borderless_flip.name(),
                            ItemAction::CycleBorderlessFlip,
                            ApplyMode::SyncSettings,
                            "Auto works great; Composed fixes high-Hz DSC blackouts",
                            "Selects Auto, DWM Composed, or Exact VRR direct flip.",
                        ),
                        MenuItem::toggle(
                            "Disable Borderless Tearing",
                            c.no_tearing,
                            ItemAction::ToggleNoTearing,
                            ApplyMode::SyncSettings,
                            "Fixes borderless tear bands (leave OFF for FreeSync / VRR)",
                            "Sets LARP_NO_TEARING=1 to disable ALLOW_TEARING on borderless flip.",
                        ),
                        MenuItem::toggle(
                            "AMD Crash Shield (1-Queue + RT)",
                            c.amd_crash_shield,
                            ItemAction::ToggleAmdCrashShield,
                            ApplyMode::SyncSettings,
                            "Enable if RX 6000/7000/9000 hits DEVICE_REMOVED after 10-20 min",
                            "Sets LARP_ONE_QUEUE=1 + LARP_RT_WHOLE=1 to prevent RDNA async-compute & sparse RT faults.",
                        ),
                        MenuItem::toggle(
                            "AMD UMA Small Copies",
                            c.amd_inline_small_copies,
                            ItemAction::ToggleAmdInlineSmallCopies,
                            ApplyMode::SyncSettings,
                            "Opt-in for Ryzen AI / APU / handheld UMA GPUs only",
                            "Sets LARP_INLINE_SMALL_COPIES=1 (keep OFF on discrete RX 6000/7000/9000 cards).",
                        ),
                    ],
                    // Tab 3: AMD Quick Presets & Links
                    _ => vec![
                        MenuItem::action_btn(
                            "AMD NR-Safe (AMDNR / AMDLSS5 / NeuralHub)",
                            ItemAction::ApplyAmdNrSafeF10,
                            ApplyMode::SyncSettings,
                            "FSR Quality + Sharpening OFF + F10 FG OFF + Anti-Lag 2 ON",
                            "Recommended baseline before enabling AMDNR 0.3.5.8 (Mochi 0.1.1 / XeFG 6x), AMDLSS5 Apex, or NeuralHub.",
                        ),
                        MenuItem::action_btn(
                            "Pure FSR 4.1.2 Quality + 2x FSR FG",
                            ItemAction::ApplyAmdFsr4F10,
                            ApplyMode::SyncSettings,
                            "Best native AMD experience without third-party NR mods",
                            "Writes FSR Quality + 2x FSR FG + Anti-Lag 2 ON to F10 settings.ini (install SDK 2.4.0 via Setup EXE).",
                        ),
                        MenuItem::action_btn(
                            "Open AMD FidelityFX SDK v2.4.0",
                            ItemAction::OpenFsrSdkPage,
                            ApplyMode::Action,
                            "Official MIT AMD FSR 4.1.2 + FSR 3.1.6 + FG 4.0.2 release",
                            "Or click 'Download FSR 4.1.2' in M0-Mod-Menu-Larp.exe for 1-click SHA-256 verified install.",
                        ),
                        MenuItem::divider("SYSTEM RESET"),
                        MenuItem::action_btn(
                            "Reset to Hardware Auto-Tune",
                            ItemAction::AutoTuneForHardware,
                            ApplyMode::Action,
                            "Recalibrates all boost & VRAM settings for your Radeon GPU",
                            format!(
                                "Restores AMD-calibrated defaults for {} ({}G VRAM).",
                                hw.short_gpu_name(),
                                hw.vram_gb_rounded()
                            ),
                        ),
                    ],
                }
            }

            SubmenuId::Dlss5Engine => {
                let ns = neural_engine::snapshot();
                let larp_fg_lock = larp_fg_lock_multiplier(c, hw);
                let f10_fg = larp_fg_lock.unwrap_or(1);
                let fg_locked = larp_fg_lock.is_some();
                let fg_conflict = c.dlss5_fg_mult >= 2 && fg_locked;
                let is_legacy_nv_no_dlssg = hw.is_nvidia
                    && matches!(
                        hw.gpu_arch,
                        crate::config::GpuArch::NvidiaAmpere | crate::config::GpuArch::NvidiaTuring
                    );
                let legacy_fg_warn = is_legacy_nv_no_dlssg && c.dlss5_fg_mult >= 2 && !fg_locked;
                let low_base_fps_warn = ns.low_base_fps_warning && c.dlss5_fg_mult >= 2 && !fg_locked;
                let status_val = if !ns.runtime_found {
                    "ADD-ON REQUIRED".to_owned()
                } else if ns.optiscaler_presr_live {
                    if c.dlss5_enabled {
                        format!(
                            "PRESR LIVE ({}x @ {}%)",
                            c.dlss5_nr_passes.clamp(1, 3),
                            c.dlss5_work_scale_pct
                        )
                    } else {
                        "PRESR READY (OFF)".to_owned()
                    }
                } else {
                    match ns.phase {
                        neural_engine::EnginePhase::Active => {
                            if ns.fg_live_mult >= 2 && ns.fg_fps > 0.5 {
                                format!(
                                    "ON {:.0}nr / {:.0}fg ({}x)",
                                    ns.nr_fps, ns.fg_fps, ns.fg_live_mult
                                )
                            } else if ns.nr_fps > 0.5 {
                                format!(
                                    "ON {:.1} FPS ({})",
                                    ns.nr_fps,
                                    if ns.nvofa_active { "NVOFA" } else { "NR" }
                                )
                            } else {
                                "ACTIVE (NVOFA)".into()
                            }
                        }
                        neural_engine::EnginePhase::Off => "READY (OFF)".to_owned(),
                        other => other.label().to_owned(),
                    }
                };
                let status_ok = matches!(
                    ns.phase,
                    neural_engine::EnginePhase::Active
                        | neural_engine::EnginePhase::Off
                        | neural_engine::EnginePhase::PausedAltTab
                        | neural_engine::EnginePhase::Starting
                        | neural_engine::EnginePhase::Reconfiguring
                        | neural_engine::EnginePhase::Stopping
                );
                let f10_status_txt = if fg_locked {
                    format!("Larp {}x FG ON (NS FG Locked)", f10_fg)
                } else if legacy_fg_warn {
                    "RTX 30/20: Set NS FG Off".into()
                } else if low_base_fps_warn {
                    format!("LOW BASE {:.0} FPS (<35) — Use F10 FG!", ns.nr_fps)
                } else if is_legacy_nv_no_dlssg {
                    "NR Ready (Use F10 FSR FG)".into()
                } else {
                    "Larp FG Off (NS FG Unlocked)".into()
                };
                let open_key = crate::config::vk_display_name(c.open_vk);
                let runtime_detail = if let Some(ref dir) = ns.runtime_dir {
                    if ns.optiscaler_presr_live {
                        format!(
                            "{} | Transfer {:.2}x | Colour {:.2}x | {}",
                            ns.last_status,
                            (c.dlss5_transfer_strength_pct as f32) / 100.0,
                            (c.dlss5_colour_strength_pct as f32) / 100.0,
                            dir.display()
                        )
                    } else {
                        format!(
                            "{} | Work {}x{} | {} | {}",
                            ns.last_status,
                            ns.work_w,
                            ns.work_h,
                            if ns.hdr_active { "HDR10" } else { "SDR" },
                            dir.display()
                        )
                    }
                } else {
                    "Click 'DOWNLOAD DLSS 5' in M0-Mod-Menu-Larp.exe to auto-download & install into Larp\\M0ModMenu\\neural\\ (built-in Neural Clarity works without it).".to_owned()
                };
                let frac_of_u32 = |val: u32, vals: &[u32]| -> f32 {
                    let pos = vals.iter().position(|&v| v == val).unwrap_or(0);
                    pos as f32 / (vals.len() - 1).max(1) as f32
                };
                let frac_of_i32 = |val: i32, vals: &[i32]| -> f32 {
                    let pos = vals.iter().position(|&v| v == val).unwrap_or(0);
                    pos as f32 / (vals.len() - 1).max(1) as f32
                };
                let fg_idx = if fg_locked {
                    0
                } else {
                    [0u32, 2, 3, 4, 5, 6]
                        .iter()
                        .position(|&v| v == c.dlss5_fg_mult)
                        .unwrap_or(0)
                };
                let interval_idx = match c.dlss5_nr_interval {
                    2 => 1,
                    3 => 2,
                    _ => 0,
                };
                let vram_12gb_gated = self.hw.vram_mb > 0 && self.hw.vram_mb <= 12_288;
                let passes_idx = if vram_12gb_gated {
                    0
                } else {
                    (c.dlss5_nr_passes.clamp(1, 3) - 1) as usize
                };
                let cap_idx = match c.dlss5_capture_mode {
                    crate::config::Dlss5CaptureMode::DdaDisplay => 0,
                    crate::config::Dlss5CaptureMode::WgcWindow => 1,
                };
                let prof_idx = c.dlss5_profile as usize;
                let style_idx = c.dlss5_style as usize;
                let hdr_idx = c.dlss5_hdr_mode as usize;
                let pending_reload = !ns.optiscaler_presr_live && neural_engine::has_pending_restart();
                let mut dlss5_rows = match self.dlss5_tab {
                    // Tab 0: Neural Engine (Relighting, Strength, Cadence & Stabilizer)
                    0 => vec![
                        MenuItem::toggle(
                            "DLSS 5 Neural Engine",
                            c.dlss5_enabled && ns.runtime_found,
                            ItemAction::ToggleDlss5Enabled,
                            ApplyMode::LiveInstant,
                            if ns.runtime_found {
                                "Toggle live anytime with Shift+Menu hotkey"
                            } else {
                                "Requires optional NeuralScreen add-on (built-in Neural Clarity works free!)"
                            },
                            format!(
                                "Headless 10-bit FP16 DDA engine with Anti-EcoQoS and 2s Alt-Tab pause (Quick toggle: Shift+{open_key})."
                            ),
                        ),
                        MenuItem::status(
                            "Engine Status",
                            status_val,
                            status_ok && ns.runtime_found,
                            if ns.runtime_found {
                                "DLSS 5 Neural runtime detected & ready"
                            } else {
                                "Optional external add-on not installed (HLSL Clarity active)"
                            },
                            runtime_detail,
                        ),
                        MenuItem::segmented(
                            "Look Profile",
                            c.dlss5_profile.name(),
                            prof_idx,
                            5,
                            ItemAction::CycleDlss5Profile,
                            ApplyMode::LiveInstant,
                            "Faithful, Natural, Cinematic, Overdrive, Cascade Balanced",
                            "Sets calibrated Style, Intensity, Tone, Structure, and Skin live.",
                        ),
                        MenuItem::segmented(
                            "Look Style",
                            c.dlss5_style.name(),
                            style_idx,
                            3,
                            ItemAction::CycleDlss5Style,
                            ApplyMode::LiveInstant,
                            "Changes neural relighting model live in 0ms",
                            "Switch between Sharp, Natural, and Cinematic neural models.",
                        ),
                        MenuItem::slider(
                            "Intensity",
                            format!("{}%", c.dlss5_intensity_pct),
                            frac_of_u32(c.dlss5_intensity_pct, &[30, 50, 70, 85, 100]),
                            ItemAction::CycleDlss5Intensity,
                            ApplyMode::LiveInstant,
                            "Overall DLSS 5 neural blend (70% = clean)",
                            "Lower for subtle realism, raise to 100% for maximum relighting.",
                        ),
                        MenuItem::slider(
                            "Local Tone",
                            format!("{:.2}", c.dlss5_local_tone_pct as f32 / 100.0),
                            frac_of_u32(c.dlss5_local_tone_pct, &[0, 25, 50, 75, 90, 120, 150]),
                            ItemAction::CycleDlss5LocalTone,
                            ApplyMode::LiveInstant,
                            "Shadow and highlight depth (0.25-0.50 ideal)",
                            "Lower keeps nights punchy; higher lifts shadows dramatically.",
                        ),
                        MenuItem::slider(
                            "Local Structure",
                            format!("{:.2}", c.dlss5_local_structure_pct as f32 / 100.0),
                            frac_of_u32(
                                c.dlss5_local_structure_pct,
                                &[25, 50, 75, 100, 125, 150, 175],
                            ),
                            ItemAction::CycleDlss5LocalStructure,
                            ApplyMode::LiveInstant,
                            "Material and micro-surface detail (0.75-1.00)",
                            "Sharpens roads, walls, foliage, and reflections via neural pass.",
                        ),
                        MenuItem::slider(
                            "Skin Structure",
                            if c.dlss5_skin_structure_pct < 0 {
                                "Off".into()
                            } else {
                                format!("{:.2}", c.dlss5_skin_structure_pct as f32 / 100.0)
                            },
                            frac_of_i32(c.dlss5_skin_structure_pct, &[-100, 50, 100, 150]),
                            ItemAction::CycleDlss5SkinStructure,
                            ApplyMode::LiveInstant,
                            "Portrait and cutscene skin texture detail",
                            "Off leaves faces natural; 1.00+ sharpens close-up skin detail.",
                        ),
                        MenuItem::segmented(
                            "NR Interval",
                            match c.dlss5_nr_interval {
                                2 => "Every 2nd",
                                3 => "Every 3rd",
                                _ => "Every Frame",
                            },
                            interval_idx,
                            3,
                            ItemAction::CycleDlss5Interval,
                            ApplyMode::LiveInstant,
                            "Every Frame is cleanest; 2nd Frame boosts FPS",
                            "Carries neural edits via NVOFA motion between full evaluations.",
                        ),
                        MenuItem::segmented(
                            "NR Passes",
                            if vram_12gb_gated {
                                "1x (12GB Safe)"
                            } else if c.dlss5_nr_passes >= 3 {
                                "3x Deep"
                            } else if c.dlss5_nr_passes == 2 {
                                "2x Cascade"
                            } else {
                                "1x Fast"
                            },
                            passes_idx,
                            3,
                            ItemAction::CycleDlss5NrPasses,
                            ApplyMode::LiveInstant,
                            if vram_12gb_gated {
                                "Auto-locked to 1x on <= 12 GB VRAM GPUs"
                            } else if c.dlss5_nr_passes >= 3 {
                                "Maximum 3-pass relighting (zeros LocalTone on passes 2-3)"
                            } else if c.dlss5_nr_passes == 2 {
                                "Stronger 2x cascade (zero color-shift on pass 2)"
                            } else {
                                "Single NR pass — lowest VRAM & fastest frame pacing"
                            },
                            "Controls serial NR cascade passes (1..=3). Passes 2-3 keep LocalTone=0 for strong detail with zero exposure blowout.",
                        ),
                        MenuItem::segmented(
                            "NR Model Preset",
                            c.dlss5_nr_preset.name(),
                            c.dlss5_nr_preset as usize,
                            3,
                            ItemAction::CycleDlss5NrPreset,
                            ApplyMode::LiveInstant,
                            "Preset B (FP8) speeds up NR 310.9.16.0 cascades; Auto picks default",
                            "Controls NS_NR_PRESET / OptiScaler ModelPreset & Pass2/Pass3Preset (A Original vs B FP8).",
                        ),
                        MenuItem::toggle(
                            "Temporal Stabilizer",
                            c.dlss5_stabilizer,
                            ItemAction::ToggleDlss5Stabilizer,
                            ApplyMode::LiveInstant,
                            if c.dlss5_fg_mult >= 2 {
                                "ON cuts shimmer; toggle OFF if FG trails or ghosts"
                            } else {
                                "Recommended ON — cuts shimmer by ~45%"
                            },
                            "Stabilizes neural residuals via NVOFA (`NS_STAB`); disable if stacking with FG looks soft.",
                        ),
                    ],
                    // Tab 1: Boost & Frame Gen
                    1 => {
                        let mut tab1 = vec![
                        MenuItem::status(
                            "Frame Gen Sync",
                            f10_status_txt,
                            !fg_conflict && !legacy_fg_warn && !low_base_fps_warn,
                            if fg_locked {
                                "Clean — DLSS 5 FG auto-locked OFF while Larp F10 FG is active"
                            } else if legacy_fg_warn {
                                "Requires RTX 40/50 hardware — keep NS FG Off on RTX 30/20"
                            } else if low_base_fps_warn {
                                "LOW BASE FPS (<35) — Use Native Streamline F10 FG + DLSS 5 NR-Only!"
                            } else {
                                "Clean — Larp F10 Frame Gen is OFF (DLSS 5 FG unlocked)"
                            },
                            if fg_locked {
                                "Larp's native HUD-free F10 Frame Generation is active, so built-in DLSS 5 FG is hard-locked OFF to guarantee zero double-FG conflict or blurry pacing."
                            } else if low_base_fps_warn {
                                "Base framerate is below 35 FPS. Desktop-capture DLSS-G lacks real depth/motion vectors and will ghost/blur here — turn DLSS 5 FG Off (NR-Only) and use native Streamline F10 FG instead."
                            } else if is_legacy_nv_no_dlssg {
                                "RTX 30/20 supports DLSS 5 Neural Rendering (set Work Scale 55-65% Boost) — keep NS DLSS-G Off and use Larp F10 FSR FG if needed."
                            } else {
                                "Use either DLSS 5 2x-6x FG (with F10 FG Off) or Larp F10 FG (with NR Only)."
                            },
                        ),
                        MenuItem::segmented(
                            "Capture Backend",
                            c.dlss5_capture_mode.name(),
                            cap_idx,
                            2,
                            ItemAction::CycleDlss5CaptureMode,
                            ApplyMode::LiveInstant,
                            "DDA 10-bit is smoothest; use WGC only for OBS",
                            "DDA captures 10-bit FP16 synced to DWM. WGC allows OBS overlay capture.",
                        ),
                        MenuItem::slider(
                            "Input Frame Cap",
                            if c.dlss5_input_cap == 0 {
                                "Uncapped".into()
                            } else if c.dlss5_fg_mult >= 2 {
                                format!("{} FPS (Bypassed by FG)", c.dlss5_input_cap)
                            } else {
                                format!("{} FPS", c.dlss5_input_cap)
                            },
                            frac_of_u32(c.dlss5_input_cap, &[0, 30, 45, 60, 90, 120]),
                            ItemAction::CycleDlss5InputCap,
                            ApplyMode::LiveInstant,
                            "NR-Only input cap (automatically bypassed when DLSS 5 FG is ON)",
                            "When FG is active, DDA drives FgPresenter directly while M0's automatic game headroom cap preserves GPU headroom.",
                        ),
                        MenuItem::slider(
                            "Work Scale",
                            if c.dlss5_work_scale_pct >= 100 {
                                "100% Native".into()
                            } else {
                                format!("{}% Boost", c.dlss5_work_scale_pct)
                            },
                            frac_of_u32(c.dlss5_work_scale_pct, &[50, 55, 60, 65, 75, 85, 100]),
                            ItemAction::CycleDlss5WorkScale,
                            ApplyMode::LiveInstant,
                            "55-60% Boost = crisp 1:1 text + ~40% lower NR VRAM",
                            "Adds the neural delta onto your native frame so UI stays 1:1 sharp.",
                        ),
                        MenuItem::slider(
                            "Transfer Strength",
                            format!(
                                "{}% ({:.2}x)",
                                c.dlss5_transfer_strength_pct,
                                (c.dlss5_transfer_strength_pct as f32) / 100.0
                            ),
                            frac_of_u32(
                                c.dlss5_transfer_strength_pct,
                                &[50, 75, 100, 115, 125, 140, 150],
                            ),
                            ItemAction::CycleDlss5TransferStrength,
                            ApplyMode::LiveInstant,
                            "Above 100% extrapolates lighting punch (Overdrive)",
                            "Drives PreSR TransferStrength live in OptiScaler v0.8.93 and NS_NR_RESIDUAL_STRENGTH in NeuralScreen.",
                        ),
                        MenuItem::slider(
                            "Colour Strength",
                            format!("{:.2}x", (c.dlss5_colour_strength_pct as f32) / 100.0),
                            frac_of_u32(
                                c.dlss5_colour_strength_pct,
                                &[0, 50, 75, 100, 125, 150],
                            ),
                            ItemAction::CycleDlss5ColourStrength,
                            ApplyMode::LiveInstant,
                            "Splits color saturation from light transfer (OptiScaler PreSR)",
                            "Adjusts OptiScaler PreSR [DlssNr] ColourStrength live (200ms hot-reload, zero restart).",
                        ),
                        MenuItem::segmented(
                            "DLSS 5 Frame Gen",
                            if fg_locked {
                                format!("LOCKED (F10 {}x)", f10_fg)
                            } else if c.dlss5_fg_mult < 2 {
                                "Off".into()
                            } else {
                                format!("{}x DLSS-G", c.dlss5_fg_mult)
                            },
                            fg_idx,
                            6,
                            ItemAction::CycleDlss5FgMult,
                            ApplyMode::LiveInstant,
                            if fg_locked {
                                "Locked — turn Larp F10 Frame Gen OFF to unlock DLSS 5 FG"
                            } else if legacy_fg_warn {
                                "Requires RTX 40/50 hardware — set Off on RTX 30/20 (use F10 FSR FG)"
                            } else if low_base_fps_warn {
                                "LOW BASE FPS (<35) — Switch to Off (NR-Only) + Native F10 FG!"
                            } else if is_legacy_nv_no_dlssg {
                                "RTX 40/50 only — clean OFF on RTX 30/20 (pair NR with F10 FSR FG)"
                            } else {
                                "Post-NR DLSS-G 2x-6x ready — Larp Frame Gen is OFF"
                            },
                            if fg_locked {
                                "Hard-locked OFF while Larp's native F10 Frame Gen is active so double frame generation can never conflict or smear motion. Turn Larp F10 Frame Gen OFF first to unlock."
                            } else if low_base_fps_warn {
                                "Real FPS is under 35 FPS; external DLSS-G uses flat 0.5 depth & coarse NVOFA motion, which smears fast pans. Set this Off and use Native Streamline F10 FG for sharpest motion!"
                            } else if is_legacy_nv_no_dlssg {
                                "DLSS-G requires RTX 40/50 Optical Flow hardware. Keep Off on RTX 30/20 (DLSS 5 NR still works with 55-65% Work Scale!)."
                            } else {
                                "Generates frames after DLSS 5 NR on a dedicated present queue."
                            },
                        ),
                        MenuItem::toggle(
                            "FG Lite (Preset C)",
                            !fg_locked && c.dlss5_fg_lite,
                            ItemAction::ToggleDlss5FgLite,
                            ApplyMode::LiveInstant,
                            if fg_locked {
                                "Locked while Larp F10 Frame Gen is active"
                            } else if c.dlss5_fg_lite {
                                "ON = Preset C Lite (trades motion clarity for GPU headroom)"
                            } else {
                                "Recommended OFF — Full Quality DLSS-G (sharpest motion)"
                            },
                            "Opt-in only: Preset C Lite relaxes blending for GPU headroom at the cost of extra ghosting/blur.",
                        ),
                        MenuItem::toggle(
                            "FG HUD Protection",
                            !fg_locked && c.dlss5_fg_ui_protect,
                            ItemAction::ToggleDlss5FgUiProtect,
                            ApplyMode::LiveInstant,
                            "Opt-in: copies real bottom-left minimap pixels into generated FG frames",
                            "Off by default to prevent rectangular cutout artifacts over the scene. When ON, sends the minimap UIRC region to NeuralScreen v2.7.1 without covering the center crosshair.",
                        ),
                        ];
                        if fg_locked {
                            tab1.push(MenuItem::action_btn(
                                "Turn Off Larp F10 FG (Unlock DLSS 5 FG)",
                                ItemAction::DisableLarpF10Fg,
                                ApplyMode::SyncSettings,
                                "Sets F10 frame_generation = off so you can use DLSS 5 FG instead",
                                "Switches Larp native F10 Frame Gen OFF cleanly so built-in DLSS 5 FG unlocks with zero double-FG conflict.",
                            ));
                        }
                        tab1.extend([
                        MenuItem::segmented(
                            "RTX 40/30 Arch Spoof",
                            c.dlss5_arch_spoof.name(),
                            c.dlss5_arch_spoof as usize,
                            3,
                            ItemAction::CycleDlss5ArchSpoof,
                            ApplyMode::LiveInstant,
                            if hw.needs_dlss5_arch_spoof() {
                                "Auto = ON (NS_ARCH_SPOOF=1) for RTX 40 Ada / RTX 30 DLSS 5"
                            } else {
                                "Auto = OFF on native RTX 50 Blackwell (zero patch)"
                            },
                            "Enables DLSS 5 Neural Rendering & Post-NR FG on RTX 40-series (Ada) and RTX 30 cards inside the isolated worker.",
                        ),
                        MenuItem::slider(
                            "Split Comparison",
                            if c.dlss5_split_pct == 0 {
                                "Off".into()
                            } else {
                                format!("{}% Split", c.dlss5_split_pct)
                            },
                            frac_of_u32(c.dlss5_split_pct, &[0, 25, 50, 75]),
                            ItemAction::CycleDlss5SplitWipe,
                            ApplyMode::LiveInstant,
                            "Live Before / After divider on screen",
                            "Left shows raw Larp; right shows DLSS 5 Neural Rendering.",
                        ),
                        ]);
                        tab1
                    }
                    // Tab 2: Display & HDR
                    2 => vec![
                        MenuItem::segmented(
                            "HDR10 Mode",
                            c.dlss5_hdr_mode.name(),
                            hdr_idx,
                            3,
                            ItemAction::CycleDlss5HdrMode,
                            ApplyMode::LiveInstant,
                            "Keep Auto to match Larp's live SDR/HDR10 swapchain",
                            "Controls DLSS 5 worker color space only (enable Native HDR10 in Visuals & Controls to engage monitor HDR).",
                        ),
                        MenuItem::toggle(
                            "Skin Protection",
                            c.dlss5_skin_protection,
                            ItemAction::ToggleDlss5SkinProtection,
                            ApplyMode::LiveInstant,
                            "Protects Lucia/Jason skin while boosting street/foliage detail",
                            "Enables OptiScaler PreSR [DlssNr] SkinProtection live so high Environment/LocalStructure never makes faces waxy.",
                        ),
                        MenuItem::toggle(
                            "PreSR Spatial Comp",
                            c.dlss5_presr_spatial_comp,
                            ItemAction::ToggleDlss5PresrSpatialComp,
                            ApplyMode::LiveInstant,
                            "Foveated peripheral NR compression (saves PreSR VRAM on launch)",
                            "Enables OptiScaler [DlssNr] SpatialCompression (80% sharp center, compressed edges) in OptiScaler.ini.",
                        ),
                        MenuItem::toggle(
                            "Auto-Pause Clarity",
                            c.dlss5_pause_clarity,
                            ItemAction::ToggleDlss5PauseClarity,
                            ApplyMode::LiveInstant,
                            "Recommended ON — avoids double post-processing & pauses RCAS",
                            "Pauses HLSL Clarity and VODKA RCAS while DLSS 5 runs and restores them when off.",
                        ),
                        MenuItem::slider(
                            "Stabilizer Strength",
                            format!("{}%", c.dlss5_stab_strength_pct.min(100)),
                            (c.dlss5_stab_strength_pct.min(100) as f32 / 100.0).clamp(0.0, 1.0),
                            ItemAction::CycleDlss5StabStrength,
                            ApplyMode::LiveInstant,
                            "50-65% = crisp fast movement | 80-100% = max static de-shimmer",
                            "Controls NS_STAB_STRENGTH inside stabilizer.inl; lower values prevent camera-pan ghosting.",
                        ),
                        MenuItem::toggle(
                            "GPU Capture Wait (DDA)",
                            c.dlss5_gpu_wait_capture,
                            ItemAction::ToggleDlss5GpuWaitCapture,
                            ApplyMode::LiveInstant,
                            "Recommended ON — async GPU fence sync for DDA (prevents CPU capture stall)",
                            "Sets NS_GPU_WAIT_CAPTURE=1 on DDA Display capture so the worker thread never CPU-stalls waiting for D3D11 copy.",
                        ),
                        MenuItem::toggle(
                            "Phase Profiler (NS_PHASE)",
                            c.dlss5_phase_profiler,
                            ItemAction::ToggleDlss5PhaseProfiler,
                            ApplyMode::LiveInstant,
                            "Enables NS_PHASE=1 GPU stage timing logs for diagnostics",
                            "Logs per-stage NeuralScreen timings to help diagnose capture, NR, or FG stalls.",
                        ),
                        MenuItem::slider(
                            "Lens Exposure",
                            format!("{:+.2}", c.dlss5_lens_exposure),
                            ((c.dlss5_lens_exposure + 0.50) / 1.00).clamp(0.0, 1.0),
                            ItemAction::CycleDlss5LensExposure,
                            ApplyMode::LiveInstant,
                            "Zero-cost LENS brightness offset (-0.50 to +0.50)",
                            "Adjusts scene exposure inside NeuralScreen's post-NR pass live with 0 extra VRAM.",
                        ),
                        MenuItem::slider(
                            "Lens Contrast",
                            format!("{:.2}x", c.dlss5_lens_contrast),
                            ((c.dlss5_lens_contrast - 0.50) / 1.00).clamp(0.0, 1.0),
                            ItemAction::CycleDlss5LensContrast,
                            ApplyMode::LiveInstant,
                            "Zero-cost LENS contrast curve (0.50x to 1.50x; 1.00x = neutral)",
                            "Adds clean punch or softens harsh shadows via the LENS wire command.",
                        ),
                        MenuItem::slider(
                            "Lens Saturation",
                            format!("{:.2}x", c.dlss5_lens_saturation),
                            (c.dlss5_lens_saturation / 1.50).clamp(0.0, 1.0),
                            ItemAction::CycleDlss5LensSaturation,
                            ApplyMode::LiveInstant,
                            "Zero-cost LENS color saturation (0.00x to 1.50x; 1.00x = neutral)",
                            "Balances Leonida daylight vibrance or neon nightlife saturation live.",
                        ),
                        MenuItem::slider(
                            "Lens Warmth",
                            format!("{:+.2}", c.dlss5_lens_warmth),
                            ((c.dlss5_lens_warmth + 0.50) / 1.00).clamp(0.0, 1.0),
                            ItemAction::CycleDlss5LensWarmth,
                            ApplyMode::LiveInstant,
                            "Zero-cost LENS temperature (-0.50 cool to +0.50 golden warm)",
                            "Shifts white-balance warmth live without recompiling HLSL shaders.",
                        ),
                        MenuItem::slider(
                            "Lens Tint",
                            format!("{:+.2}", c.dlss5_lens_tint),
                            ((c.dlss5_lens_tint + 0.50) / 1.00).clamp(0.0, 1.0),
                            ItemAction::CycleDlss5LensTint,
                            ApplyMode::LiveInstant,
                            "Zero-cost LENS green-magenta tint (-0.50 to +0.50)",
                            "Fine-tunes green/magenta color cast live in NeuralScreen's LENS stage.",
                        ),
                    ],
                    // Tab 3: Presets & Quick Reset
                    _ => vec![
                        MenuItem::action_btn(
                            "Classic Smooth (2x FG)",
                            ItemAction::ApplyDlss5PostNrFg,
                            ApplyMode::LiveInstant,
                            if !is_legacy_nv_no_dlssg && f10_fg >= 2 {
                                "DDA 10-bit + Your Scale + Faithful + 2x FG (turn F10 FG OFF)"
                            } else {
                                "DDA 10-bit + Your Scale + Every-Frame NR + Faithful + 2x FG"
                            },
                            if is_legacy_nv_no_dlssg {
                                "Applies DDA 10-bit + 60 Cap + Faithful NR (auto-keeps DLSS-G Off on RTX 30/20)."
                            } else {
                                "Balanced NeuralScreen tuning with Every-Frame NR & Full-Quality 2x FG at your chosen Work Scale. Keep F10 FG OFF."
                            },
                        ),
                        MenuItem::action_btn(
                            "Natural + 2x FG",
                            ItemAction::ApplyDlss5Balanced,
                            ApplyMode::LiveInstant,
                            if !is_legacy_nv_no_dlssg && f10_fg >= 2 {
                                "Stronger Natural look + Your Scale + 2x FG (turn F10 FG OFF)"
                            } else {
                                "Stronger Natural look + DDA 10-bit + Your Scale + 2x FG"
                            },
                            if is_legacy_nv_no_dlssg {
                                "Full 100% Natural relighting at your Work Scale (auto-keeps DLSS-G Off on RTX 30/20)."
                            } else {
                                "Full 100% Natural relighting with Every-Frame NR & 2x FG at your chosen Work Scale. Keep F10 FG OFF."
                            },
                        ),
                        MenuItem::action_btn(
                            "NR Only (Keep F10 FG)",
                            ItemAction::ApplyDlss5MaxFps,
                            ApplyMode::LiveInstant,
                            "Sharpest option: pairs DLSS 5 NR with Native Streamline F10 FG",
                            "DDA 10-bit + Every-Frame relighting at your Work Scale with DLSS 5 FG off — uses native engine depth & motion vectors.",
                        ),
                        MenuItem::action_btn(
                            "Low VRAM (16 GB Safe)",
                            ItemAction::ApplyDlss5LowVramSafe,
                            ApplyMode::LiveInstant,
                            "55% Boost + 2x Interval + 1x Pass + NS_STAB Off + FG Off",
                            "Cuts NeuralScreen VRAM & GPU load while keeping Clarity sharpening active on 12-16 GB cards.",
                        ),
                        MenuItem::action_btn(
                            "Cascade Balanced (2x Pass)",
                            ItemAction::ApplyDlss5CascadeBalanced,
                            ApplyMode::LiveInstant,
                            "Natural + 2x Cascade + Damped 0.55 Structure (keeps your Scale)",
                            "Calibrated 2-pass cascade preset that prevents over-sharpening while maximizing relighting punch.",
                        ),
                        MenuItem::action_btn(
                            "Cinema HDR (Auto + 2x)",
                            ItemAction::ApplyDlss5CinemaHdr,
                            ApplyMode::LiveInstant,
                            if !is_legacy_nv_no_dlssg && f10_fg >= 2 {
                                "Richer lighting + Your Scale + Auto HDR10 (turn F10 FG OFF)"
                            } else {
                                "Richer lighting + Your Scale + Auto HDR10"
                            },
                            if is_legacy_nv_no_dlssg {
                                "Cinematic relighting with Auto HDR10 at your Work Scale (auto-keeps DLSS-G Off on RTX 30/20)."
                            } else {
                                "Cinematic relighting with safe 2x DLSS-G at your chosen Work Scale."
                            },
                        ),
                        MenuItem::divider("SYSTEM RESET"),
                        MenuItem::action_btn(
                            "Reset to Hardware Auto-Tune",
                            ItemAction::AutoTuneForHardware,
                            ApplyMode::Action,
                            "Recalibrates all boost & VRAM settings for your GPU/CPU/RAM",
                            format!(
                                "Restores hardware-calibrated defaults for {} ({}G VRAM).",
                                hw.short_gpu_name(),
                                hw.vram_gb_rounded()
                            ),
                        ),
                    ],
                };
                if pending_reload && dlss5_rows.len() < MAX_VISIBLE_ROWS {
                    dlss5_rows.insert(
                        0,
                        MenuItem::action_btn(
                            "Apply Pending Worker Reload",
                            ItemAction::CommitDlss5Restart,
                            ApplyMode::LiveInstant,
                            "Commits batched Interval / HDR / Capture changes in 1 reload",
                            "Cold-restart settings are batched while browsing this menu so cycling options never stalls NGX.",
                        ),
                    );
                }
                dlss5_rows
            }

            SubmenuId::LiveGovernor => vec![
                MenuItem::toggle(
                    "Live OS Governor",
                    c.governor_enabled,
                    ItemAction::ToggleGovernor,
                    ApplyMode::LiveInstant,
                    "Master switch — cleanly reverts all threads on OFF",
                    "Tunes Larp thread priorities in background at 0.00ms Present cost.",
                ),
                MenuItem::toggle(
                    "Audio Guard (XMA +2)",
                    c.audio_guard_xma,
                    ItemAction::ToggleAudioGuard,
                    ApplyMode::LiveInstant,
                    "Stops voice/radio crackle + locks audio heap",
                    "Pins XMA audio thread to Highest (+2) and enables audio RAM lock.",
                ),
                MenuItem::toggle(
                    "DSP Reverb Bypass (v1.2.6)",
                    c.dsp_reverb_bypass,
                    ItemAction::ToggleDspReverbBypass,
                    ApplyMode::PreDeviceAuto,
                    "Sets LARP_DSP_REVERB=0 to cut CPU audio stutter",
                    "Bypasses CPU convolution reverb (LarpCity v1.2.6-rc.2+). Slightly drier sound; off by default.",
                ),
                MenuItem::value(
                    "Render Thread Priority",
                    format!("{:+}", c.render_thread_priority),
                    ItemAction::CycleRenderPriority,
                    ApplyMode::LiveInstant,
                    "Recommended: +1 for smoother frame pacing",
                    "Boosts frame pacer, relay, texture, and main game threads live.",
                ),
                MenuItem::value(
                    "DirectStorage Priority",
                    format!("{:+}", c.dstorage_thread_priority),
                    ItemAction::CycleDstoragePriority,
                    ApplyMode::LiveInstant,
                    "0 or +1 reduces texture pop-in while driving",
                    "Adjusts NVMe decompression thread priority independently.",
                ),
                MenuItem::value(
                    "Shader Compiler Prio",
                    c.compiler_throttle.name(),
                    ItemAction::CycleCompilerThrottle,
                    ApplyMode::LiveInstant,
                    "Lowest (-2) for driving; Warmup (+1) for builds",
                    "Controls background shader compiler thread priority live.",
                ),
                MenuItem::divider("PROCESS & PACING"),
                MenuItem::value(
                    "Process Priority",
                    c.process_priority.name(),
                    ItemAction::CycleProcessPriority,
                    ApplyMode::LiveInstant,
                    "Above Normal keeps background apps off game cores",
                    "Sets larp.exe Windows CPU priority class safely.",
                ),
                MenuItem::toggle(
                    "Disable Win11 EcoQoS",
                    c.disable_eco_qos,
                    ItemAction::ToggleEcoQos,
                    ApplyMode::LiveInstant,
                    "Stops Windows 11 down-clocking game threads",
                    "Opts larp.exe out of power throttling and coarse timer demotion.",
                ),
                MenuItem::toggle(
                    "1ms System Timer",
                    c.high_res_timer_1ms,
                    ItemAction::ToggleHighResTimer,
                    ApplyMode::LiveInstant,
                    "Sharper Frame Gen pacing (1ms vs 15.6ms sleeps)",
                    "Enables 1ms Windows timer resolution for tighter frame delivery.",
                ),
                MenuItem::toggle(
                    "Keep Display Awake",
                    c.keep_awake,
                    ItemAction::ToggleKeepAwake,
                    ApplyMode::LiveInstant,
                    "Prevents monitor sleep during controller play",
                    "Keeps Windows display and system awake while Larp is open.",
                ),
                MenuItem::value(
                    "Base FPS Limiter",
                    if c.fps_cap == 0 {
                        "Off".into()
                    } else {
                        format!("{} FPS", c.fps_cap)
                    },
                    ItemAction::CycleFpsCap,
                    ApplyMode::LiveInstant,
                    "Auto-scales with F10 Frame Gen (2x-6x)",
                    "Locks flat base frametimes using hybrid sleep + micro-spin.",
                ),
                MenuItem::value(
                    "RAM Floor Guard",
                    if c.keep_ram_gb == 0 {
                        "Off".into()
                    } else {
                        format!("{} GB", c.keep_ram_gb)
                    },
                    ItemAction::CycleKeepRamGb,
                    ApplyMode::LiveInstant,
                    "12 GB stops Windows paging game assets on 32 GB RAM",
                    "Holds a safe working-set floor to prevent sudden disk paging hitches.",
                ),
            ],

            SubmenuId::EngineSpeedups => {
                let mut items = vec![
                    MenuItem::toggle(
                        "Switch Injector",
                        c.inject_enabled,
                        ItemAction::ToggleInjectEnabled,
                        ApplyMode::PreDeviceAuto,
                        "Applies safe Larp v1.3.1 defaults automatically on start",
                        "Keeps engine switches active even when launching outside scripts.",
                    ),
                    MenuItem::divider("LARP v1.3.1 SPEEDUPS"),
                ];
                if !hw.is_amd {
                    items.push(MenuItem::toggle(
                        "NVIDIA Host Float Fast",
                        c.host_float_fast,
                        ItemAction::ToggleHostFloatFast,
                        ApplyMode::SyncSettings,
                        "v1.3.1 — native FMax/FMin/med3/legacy_mul shader speedup",
                        "Sets LARP_HOST_FLOAT=1 on NVIDIA GPUs for faster translated shaders.",
                    ));
                }
                items.extend([
                    MenuItem::toggle(
                        "WDDM Residency Priority",
                        c.residency_priority,
                        ItemAction::ToggleResidencyPriority,
                        ApplyMode::SyncSettings,
                        "v1.3.1 — keeps top mips & RTs hot in VRAM (no forced alias eviction)",
                        "Sets LARP_RESIDENCY_PRIORITY=1 (+ LARP_RESIDENCY_ALIAS_POOL=1 only when Shared Alias Mode is enabled).",
                    ),
                    MenuItem::toggle(
                        "Keep Graphics PSOs",
                        c.keep_graphics_pipelines,
                        ItemAction::ToggleKeepGraphicsPipelines,
                        ApplyMode::SyncSettings,
                        "v1.3.1 — keeps graphics pipelines resident (64 GB+ RAM ONLY)",
                        "Sets LARP_KEEP_GRAPHICS_PIPELINES=1 & [layer] keep_graphics_pipelines=on. Auto-blocked under 64 GB RAM to prevent 26+ GB commit & driver crashes.",
                    ),
                    MenuItem::toggle(
                        "Quad Mask Prewarm",
                        c.quad_prewarm,
                        ItemAction::ToggleQuadPrewarm,
                        ApplyMode::SyncSettings,
                        "v1.3.1 opt-in — prewarms triangle quad masks (2x live PSOs)",
                        "Sets LARP_QUAD_PREWARM=1. Leave OFF unless you have 64 GB+ RAM; doubling live PSOs can stress NVIDIA D3D12 background shader threads.",
                    ),
                    MenuItem::value(
                        "Wait Spin Polling",
                        if c.wait_spin_us == 0 {
                            "Off".into()
                        } else {
                            format!("{} us", c.wait_spin_us)
                        },
                        ItemAction::CycleWaitSpinUs,
                        ApplyMode::SyncSettings,
                        "v1.3.1 — 50 us cuts Windows thread-wake latency (8+ threads)",
                        "Sets LARP_WAIT_SPIN_US for non-alertable single-object title waits.",
                    ),
                    MenuItem::toggle(
                        "Weather Stuck Fix (1.0.2.1)",
                        c.weather_fix,
                        ItemAction::ToggleWeatherFix,
                        ApplyMode::SyncSettings,
                        "v1.3.1 — clears expired weather holds & stuck weather locks",
                        "Sets LARP_WEATHER_FIX=1 and weather_fix = on in F10 settings.ini.",
                    ),
                ]);
                if !hw.is_amd {
                    items.push(MenuItem::toggle(
                        "NVAPI CPU-Visible VRAM",
                        c.nvapi_cvv,
                        ItemAction::ToggleNvapiCvv,
                        ApplyMode::SyncSettings,
                        "v1.3.1 — ReBAR CVV for RTX 20 Turing or Windows 10",
                        "Sets LARP_CVV=1 (only needed when D3D12 GPU_UPLOAD is unavailable).",
                    ));
                }
                items.extend([
                MenuItem::divider("SHADERS & CPU PIPELINE"),
                MenuItem::value(
                    "Pipeline Wait Cap",
                    if c.pipeline_wait_ms == 0 {
                        "Off".into()
                    } else {
                        format!("{} ms", c.pipeline_wait_ms)
                    },
                    ItemAction::CyclePipelineWaitMs,
                    ApplyMode::SyncSettings,
                    "Recommended: 8 ms — stops shader hitches driving",
                    "Caps per-frame blocking on late graphics pipelines.",
                ),
                MenuItem::toggle(
                    "Hot Drawn PSOs",
                    c.keep_drawn_pipelines,
                    ItemAction::ToggleKeepDrawnPipelines,
                    ApplyMode::SyncSettings,
                    "Recommended ON — zero repeat shader hitches",
                    "Keeps drawn pipelines resident in RAM with 4 GB headroom OOM guard.",
                ),
                MenuItem::toggle(
                    "Keep World-Load PSOs",
                    c.keep_world_load,
                    ItemAction::ToggleKeepWorldLoad,
                    ApplyMode::SyncSettings,
                    "v1.2.4 opt-in — eliminates 1.6s world-entry hitch",
                    "Keeps up to 256 world-load pipelines resident (4 GB commit-headroom guard).",
                ),
                MenuItem::toggle(
                    "Texture Lookup Cache",
                    c.texture_at_cache,
                    ItemAction::ToggleTextureAtCache,
                    ApplyMode::SyncSettings,
                    "v1.2.0 opt-in — cuts texture lock contention",
                    "Per-thread 16K texture cache (~1 MB/thread). Safe to A/B test on Windows.",
                ),
                MenuItem::toggle(
                    "Shadow Copy Memo",
                    c.copy_memo,
                    ItemAction::ToggleCopyMemo,
                    ApplyMode::SyncSettings,
                    "v1.2.0 opt-in — caches shadow buffer lookups",
                    "64-slot per-list weak memo for repeated draws. Safe to A/B test.",
                ),
                MenuItem::value(
                    "Descriptor Lock Stripes",
                    c.descriptor_stripes.name(),
                    ItemAction::CycleDescriptorStripes,
                    ApplyMode::SyncSettings,
                    "v1.2.4 — reduces descriptor-heap lock contention",
                    "Scales descriptor slot locks from 64 to 1,024 or 16,384 (takes effect on restart).",
                ),
                MenuItem::value(
                    "Preload Workers",
                    c.preload_threads.name(),
                    ItemAction::CyclePreloadThreads,
                    ApplyMode::SyncSettings,
                    "Auto scales smartly by CPU and RAM",
                    "Full cores on menu warmup, lighter count in-world.",
                ),
                MenuItem::value(
                    "Menu Compile Priority",
                    c.pipeline_hold_prio.name(),
                    ItemAction::CyclePipelineHoldPrio,
                    ApplyMode::SyncSettings,
                    "Normal speeds up first-launch shader builds",
                    "Drops automatically to Below Normal once you enter the world.",
                ),
                MenuItem::value(
                    "Subrender Workers",
                    c.subrender_workers.name(),
                    ItemAction::CycleSubrenderWorkers,
                    ApplyMode::SyncSettings,
                    "Expands console recording threads up to 8",
                    "Compare Auto (8) vs 6 on 6-core CPUs for best 1% lows.",
                ),
                MenuItem::value(
                    "CPU Core Placement",
                    c.cores_mode.name(),
                    ItemAction::CycleCoresMode,
                    ApplyMode::SyncSettings,
                    "Fast = best CCD/P-cores; First CCD = Ryzen 9; Free = OS",
                    "Updated in LarpCity v1.2.4 with First CCD mode for symmetric multi-CCD Ryzen.",
                ),
                MenuItem::divider("DIRECTSTORAGE NVME"),
                MenuItem::value(
                    "Staging Buffer",
                    format!("{} MiB", c.dstorage_staging_mb),
                    ItemAction::CycleDstorageStaging,
                    ApplyMode::SyncSettings,
                    "64-256 MiB ideal on 32 GB RAM + NVMe SSD",
                    "Speeds up world streaming bursts while driving fast.",
                ),
                MenuItem::value(
                    "DirectStorage Workers",
                    if c.dstorage_workers == 0 {
                        "Auto".into()
                    } else {
                        format!("{} Workers", c.dstorage_workers)
                    },
                    ItemAction::CycleDstorageWorkers,
                    ApplyMode::SyncSettings,
                    "4-6 workers reduces CPU contention on 6-core rigs",
                    "Controls parallel DirectStorage asset decompression threads.",
                ),
                MenuItem::value(
                    "Disk Cache Cap",
                    format!("{} GB", c.dstorage_cache_gb),
                    ItemAction::CycleDstorageCacheGb,
                    ApplyMode::SyncSettings,
                    "Prevents decoded cache from filling your SSD",
                    "Caps Larp\\cache\\dstorage size (64-128 GB ideal).",
                ),
                MenuItem::divider("GOLDEN HOUR / FRONTIER FIXES"),
                MenuItem::toggle(
                    "Skip Aim Zoom Prefetch",
                    c.gh_skip_aim_prefetch,
                    ItemAction::ToggleGhSkipAimPrefetch,
                    ApplyMode::SyncSettings,
                    "LARP_SKIP_AIM_PREFETCH — reduces zoom-in/out frame spikes",
                    "Disables extra prefetch bursts when aiming or releasing zoom (takes effect on restart).",
                ),
                MenuItem::toggle(
                    "Wave-Folded Fog/Sky Fix",
                    c.gh_wave_folded,
                    ItemAction::ToggleGhWaveFolded,
                    ApplyMode::SyncSettings,
                    "LARP_WAVE_FOLDED — fixes dark/white blocks in fog/sky",
                    "Prevents wave-folding artifacts on 32-lane NVIDIA hosts (takes effect on restart).",
                ),
                MenuItem::toggle(
                    "D16 Headlight Shadow Fix",
                    c.gh_d16_bias,
                    ItemAction::ToggleGhD16Bias,
                    ApplyMode::SyncSettings,
                    "LARP_D16_BIAS — removes shadow ripples on headlights",
                    "Applies depth bias correction for ring-shaped car headlight ripples (next launch).",
                ),
                MenuItem::toggle(
                    "40K Draw Record Room",
                    c.gh_record_room,
                    ItemAction::ToggleGhRecordRoom,
                    ApplyMode::SyncSettings,
                    "LARP_RECORD_ROOM — prevents crowded 0xC0000005 crashes",
                    "Expands draw record pool to 40,000 entries for dense scenes (next launch).",
                ),
                MenuItem::toggle(
                    "Native F10 Pause Menu",
                    c.gh_native_menu,
                    ItemAction::ToggleGhNativeMenu,
                    ApplyMode::SyncSettings,
                    "LARP_NATIVE_MENU — Golden Hour F10 inside Pause Settings",
                    "Keep ON for Golden Hour's native Pause Settings integration (next launch).",
                ),
                ]);
                items
            }

            SubmenuId::VramManager => {
                let t = telemetry::latest();
                let eff_stream = if c.auto_vram_tuning {
                    hw.recommended_stream_budget_mb()
                } else {
                    c.stream_budget_mb
                };
                let eff_alias = if c.auto_vram_tuning {
                    hw.recommended_alias_share()
                } else {
                    c.alias_share
                };
                let eff_kept_mips = if c.auto_vram_tuning {
                    hw.recommended_kept_mips_mb()
                } else {
                    c.kept_mips_mb
                };
                let eff_rt_pos = if c.auto_vram_tuning {
                    hw.recommended_rt_positions_mb()
                } else {
                    c.rt_positions_mb
                };
                vec![
                    MenuItem::status(
                        "Local VRAM",
                        if t.vram_budget_mb > 0 {
                            format!("{} / {} MB", t.vram_used_mb, t.vram_budget_mb)
                        } else {
                            format!("{} MB GPU", hw.vram_mb)
                        },
                        t.vram_budget_mb == 0
                            || (t.vram_used_mb as f32 / t.vram_budget_mb as f32) < 0.90,
                        "Keep below budget to avoid PCIe stutters",
                        "Live GPU dedicated memory usage from DXGI.",
                    ),
                    MenuItem::status(
                        "Shared PC RAM",
                        format!("{} MB", t.shared_vram_mb),
                        t.shared_vram_mb < 1024,
                        "Target under 512 MB for clean 1% lows",
                        "Spillover into system RAM. Lower stream budget if over 1 GB.",
                    ),
                    MenuItem::divider("MEMORY & RAY TRACING"),
                    MenuItem::toggle(
                        "Auto-Scale by GPU",
                        c.auto_vram_tuning,
                        ItemAction::ToggleAutoVram,
                        ApplyMode::SyncSettings,
                        "Picks optimal VRAM pools for your card",
                        format!(
                            "Auto: stream={}, alias={} ({} MB GPU).",
                            if eff_stream == 0 {
                                "Full".to_owned()
                            } else {
                                format!("{eff_stream} MB")
                            },
                            eff_alias.name(),
                            hw.vram_mb
                        ),
                    ),
                    MenuItem::value(
                        "Stream Budget",
                        if eff_stream == 0 {
                            "Full (Auto)".into()
                        } else {
                            format!("{} MB", eff_stream)
                        },
                        ItemAction::CycleStreamBudget,
                        ApplyMode::SyncSettings,
                        "Full on 16 GB; 2500-3000 MB on 8-12 GB cards",
                        "Limits streamed texture memory via --stream-budget.",
                    ),
                    MenuItem::value(
                        "Card Budget",
                        if c.card_budget_mb == 0 {
                            "Auto (DXGI)".into()
                        } else {
                            format!("{} MB", c.card_budget_mb)
                        },
                        ItemAction::CycleCardBudget,
                        ApplyMode::SyncSettings,
                        "Leave Auto unless sharing GPU with heavy apps",
                        "Overrides total VRAM reported to Larp.",
                    ),
                    MenuItem::value(
                        "Alias Pool Mode",
                        eff_alias.name(),
                        ItemAction::CycleAliasShare,
                        ApplyMode::SyncSettings,
                        "Dedicated on 16 GB+; Shared on 8-12 GB",
                        "Dedicated avoids alias copy stalls on large VRAM cards.",
                    ),
                    MenuItem::value(
                        "Kept Texture Mips",
                        if eff_kept_mips == 0 {
                            "Auto".into()
                        } else {
                            format!("{} MiB", eff_kept_mips)
                        },
                        ItemAction::CycleKeptMipsMb,
                        ApplyMode::SyncSettings,
                        if hw.is_amd {
                            "AMD RDNA safe cap prevents 15-min VRAM eviction crashes"
                        } else if hw.vram_mb >= 14_500 {
                            "Auto on 16 GB; 2048-4096 MiB caches more mipmaps"
                        } else {
                            "Auto on 16 GB; 512 MiB relieves 8-12 GB pressure"
                        },
                        if !hw.is_amd && hw.vram_mb >= 14_500 {
                            "Caps cached texture mip-level store (up to 4096 MiB)."
                        } else {
                            "Caps cached texture mip-level store (v1.1.9+)."
                        },
                    ),
                    MenuItem::value(
                        "RT Positions Pool",
                        if eff_rt_pos == 0 {
                            "Default (512M)".into()
                        } else {
                            format!("{} MiB", eff_rt_pos)
                        },
                        ItemAction::CycleRtPositionsMb,
                        ApplyMode::SyncSettings,
                        if hw.is_amd {
                            "1024 MiB conservative pool avoids AMD sparse RT faults"
                        } else {
                            "1536-2048 MiB sparse pool prevents RT overflow"
                        },
                        "Commits physical VRAM only for active ray-traced triangles.",
                    ),
                    MenuItem::toggle(
                        "AMD Crash Shield (1-Queue + RT)",
                        c.amd_crash_shield,
                        ItemAction::ToggleAmdCrashShield,
                        ApplyMode::SyncSettings,
                        if hw.is_amd {
                            "Enable if RX 6000/7000/9000 crashes after 10-20 min"
                        } else {
                            "AMD RDNA stability mode (keep OFF on NVIDIA/Intel)"
                        },
                        "Sets LARP_ONE_QUEUE=1 + LARP_RT_WHOLE=1 to stop RDNA 3 async-compute & sparse RT page faults.",
                    ),
                    MenuItem::toggle(
                        "Early Orphan Release",
                        c.memory_orphans,
                        ItemAction::ToggleMemoryOrphans,
                        ApplyMode::SyncSettings,
                        "Experimental RAM trimmer (keep OFF normally)",
                        "Frees idle host copies after 8 frames when needed.",
                    ),
                    MenuItem::divider("GOLDEN HOUR RT & RR"),
                    MenuItem::toggle(
                        "Raw RR Reflections",
                        c.gh_rr_raw,
                        ItemAction::ToggleGhRrRaw,
                        ApplyMode::SyncSettings,
                        "LARP_RR_RAW — Foxhound raw per-pixel RR reflections",
                        "Emits LARP_RR_RAW=1 when Ray Reconstruction is enabled, or 0 to disable (next launch).",
                    ),
                    MenuItem::toggle(
                        "RR Clear Coat / Wet Film",
                        c.gh_rr_coat,
                        ItemAction::ToggleGhRrCoat,
                        ApplyMode::SyncSettings,
                        "LARP_RR_COAT — clear coat & wet film roughness guides",
                        "Keeps wet-surface roughness guides active for Ray Reconstruction (next launch).",
                    ),
                    MenuItem::toggle(
                        "RT GI Ultra Tier",
                        c.gh_rt_gi_ultra,
                        ItemAction::ToggleGhRtGiUltra,
                        ApplyMode::SyncSettings,
                        "LARP_RT_GI_ULTRA — true GI Ultra (OFF holds at High)",
                        "Allows true Ultra RT Global Illumination tier on Golden Hour / Frontier (next launch).",
                    ),
                ]
            }

            SubmenuId::VisualsQol => {
                let win_hdr = crate::hdr_ctl::cached_windows_hdr_status();
                let sc_hdr = crate::neural_engine::swapchain_is_hdr();
                let hdr_impact = if sc_hdr {
                    "Live SwapChain: HDR10 ACTIVE (10-bit PQ Rec.2020)"
                } else if win_hdr.queried && !win_hdr.hdr_supported {
                    "Monitor does not advertise Windows HDR support"
                } else if c.hdr_enabled && win_hdr.wcg_acm_active {
                    "Win11 ACM active — Restart Larp (or disable ACM in Color Mgmt)"
                } else if c.hdr_enabled && win_hdr.hdr_active {
                    "Windows HDR ON — Click Apply & Restart Larp to engage HDR10!"
                } else if c.hdr_enabled {
                    "Auto-enables Windows HDR on Restart & restores SDR on exit"
                } else {
                    "Auto-enables Windows HDR at boot (bypasses Win+Alt+B revert!)"
                };
                let opti_st = crate::injector::detect_optiscaler_v10(
                    &crate::config::resolve_larp_root(),
                );
                let mut items = vec![
                    MenuItem::submenu_badge(
                        "Picture & Visual Settings",
                        SubmenuId::PictureStudio,
                        if !c.picture.is_neutral() {
                            c.picture.preset.name().to_ascii_uppercase()
                        } else if c.rs_anti_blur {
                            "ANTI-BLUR".to_owned()
                        } else {
                            "OFF".to_owned()
                        },
                        !c.picture.is_neutral() || c.rs_anti_blur,
                        ApplyMode::LiveInstant,
                        "Live No Blur, Sharpening, De-Haze, Brightness, Contrast, Vibrance & Vignette",
                        "Real-time GPU picture studio (SDR, HDR10 & scRGB) with live 50% Before/After split — works on ALL PC ports!",
                    ),
                    MenuItem::toggle(
                        "RS Camera Anti-Blur (RCAS)",
                        c.rs_anti_blur,
                        ItemAction::ToggleRsAntiBlur,
                        ApplyMode::LiveInstant,
                        "OptiScaler v10 Motion-Adaptive Luma RCAS (0.00ms idle!) + F10 anti-blur",
                        "Engages 5-tap Luma-Only RCAS ONLY during RS/mouse camera pans, disables double TAA, and clears motion-blur/vignette/film-grain in F10.",
                    ),
                    MenuItem::value(
                        "RS Motion Sharpness",
                        format!("{}%", c.rs_motion_sharpness_pct),
                        ItemAction::CycleRsMotionSharpness,
                        ApplyMode::LiveInstant,
                        "45% default — raise to 60-75% if fast RS turns still look soft",
                        "Peak Luma-Only RCAS boost applied dynamically during Right-Stick / mouse camera turns.",
                    ),
                    MenuItem::value(
                        "Neural Clarity (Always-On)",
                        c.neural_clarity.name(),
                        ItemAction::CycleNeuralClarity,
                        ApplyMode::LiveInstant,
                        "Recommended Off for max FPS (uses zero-copy native sharpening + RS Anti-Blur)",
                        "Optional always-on DX12 contrast/clarity pass across SDR & HDR10 (auto-pauses in DLSS 5).",
                    ),
                    MenuItem::action_btn(
                        if opti_st.is_amdnr {
                            "Tune AMDNR 0.3.5.8 INI [Found]"
                        } else if opti_st.is_installed() {
                            "Tune OptiScaler v10 INI [Found]"
                        } else {
                            "Create Tuned OptiScaler v10 INI"
                        },
                        ItemAction::OptimizeOptiScalerV10,
                        ApplyMode::SyncSettings,
                        if opti_st.is_amdnr {
                            "AMDNR NR-Safe: Sharpening OFF + Dxgi=auto + XeFG 6x / FSRFG Set B + 16x AF"
                        } else {
                            "OptiSharpen FP16 + RS MotionSharp + FSRFG Set B + 16x AF + -0.5 MipBias"
                        },
                        "Writes Larp v1.3.1-optimized Larp\\bin\\OptiScaler.ini (auto-detects AMDNR 0.3.5.8 vs standard OptiScaler v10).",
                    ),
                    MenuItem::value(
                        "Upscaler Backend",
                        c.upscaler_choice.name(),
                        ItemAction::CycleUpscalerChoice,
                        ApplyMode::SyncSettings,
                        if hw.is_amd {
                            "Auto = AMD FSR 4.1.2 / 3.1.6 (also supports DittoSR or Off)"
                        } else {
                            "Auto = DLSS on RTX / FSR on AMD (supports DittoSR & Off)"
                        },
                        "Sets LARP_UPSCALER to select FSR 4.1.2, DittoSR, DLSS, or Title TAA2.",
                    ),
                    MenuItem::value(
                        "Frame Gen Backend",
                        c.frame_generator_choice.name(),
                        ItemAction::CycleFrameGeneratorChoice,
                        ApplyMode::SyncSettings,
                        if hw.is_amd {
                            "Auto = AMD FSR FG (4.0.2 / 3.1.6); also Larp MVFG & DittoSR"
                        } else {
                            "Auto = DLSS on RTX 40/50, FSR on RTX 20/30; also MVFG & DittoSR"
                        },
                        "Sets LARP_FRAME_GENERATOR for Larp's F10 Frame Generation.",
                    ),
                ];
                if !hw.is_amd {
                    items.push(MenuItem::value(
                        "DLSS Model Preset",
                        c.dlss_preset.name(),
                        ItemAction::CycleDlssPreset,
                        ApplyMode::SyncSettings,
                        "K = sharpest RS motion (Quality/Bal) • M/L = Perf • Auto = OptiScaler",
                        "Preset K eliminates Preset M's aggressive temporal blur during Right-Stick camera turns.",
                    ));
                    items.push(MenuItem::value(
                        "NVIDIA Shadow Fix",
                        c.nvidia_shadow_replace.name(),
                        ItemAction::CycleShadowReplace,
                        ApplyMode::SyncSettings,
                        "Auto = fast -O3 on 621.47+ & auto -Od ONLY on buggy 616-620 drivers!",
                        "Never force -Od on 621.47+ — Auto gives full GPU shadow FPS on modern RTX 50 drivers.",
                    ));
                }
                items.push(MenuItem::toggle(
                    "Keep Game TAA",
                    c.keep_game_taa,
                    ItemAction::ToggleKeepGameTaa,
                    ApplyMode::SyncSettings,
                    "Recommended OFF — prevents double blur with FSR / DLSS",
                    "Larp v1.1.10+ automatically disables game TAA when DLSS/FSR runs.",
                ));
                items.push(MenuItem::toggle(
                    "FSR Auto-Exposure",
                    c.fsr_auto_exposure,
                    ItemAction::ToggleFsrAutoExposure,
                    ApplyMode::SyncSettings,
                    "ON (Default) — turn OFF if FSR causes brightness pumping at night",
                    "OFF sets LARP_FSR_AUTO_EXPOSURE=0 to clear FFX_UPSCALE_ENABLE_AUTO_EXPOSURE (AMD FSR only).",
                ));
                if hw.is_nvidia {
                    let nv_rt = crate::injector::detect_nvidia_dlss_runtime(
                        &crate::config::resolve_larp_root(),
                    );
                    let supports_r2 = hw.supports_reflex2();
                    let seg_count = if supports_r2 { 3 } else { 2 };
                    let seg_idx = if supports_r2 {
                        c.reflex_mode as usize
                    } else {
                        usize::from(c.reflex_mode != crate::config::ReflexMode::Off)
                    };
                    let reflex_impact = if !supports_r2 {
                        "Reflex 1 + PCL (Reflex 2 Frame Warp requires RTX)"
                    } else if c.reflex_mode == crate::config::ReflexMode::Reflex2FrameWarp {
                        if nv_rt.has_latewarp_dlls() && (nv_rt.host_latewarp_advertised || nv_rt.is_vodka_fw_patched) {
                            if c.reflex2_allow_fg {
                                "Reflex 2 READY (Host + FG Coexistence ON)"
                            } else {
                                "Reflex 2 READY (FG, MFG Unlocker & V-Sync auto-disabled)"
                            }
                        } else if nv_rt.dlss_present && nv_rt.latewarp_ngx_present {
                            "VODKA NGX Frame Warp READY (dlss\\nvngx_latewarp.dll)"
                        } else if nv_rt.has_latewarp_dlls() {
                            "Latewarp DLLs staged (waiting for Larp/VODKA host Latewarp build)"
                        } else {
                            "Put nvngx_latewarp.dll in dlss\\ (or streamline\\ via Setup/Booster)"
                        }
                    } else {
                        nv_rt.reflex2_status_badge()
                    };
                    items.push(MenuItem::segmented(
                        "NVIDIA Reflex Mode",
                        c.reflex_mode.name(),
                        seg_idx,
                        seg_count,
                        ItemAction::CycleReflexMode,
                        ApplyMode::SyncSettings,
                        reflex_impact,
                        "Syncs frame_warp = on + LARP_REFLEX2=1 (uses VODKA dlss\\nvngx_latewarp.dll or Streamline Latewarp).",
                    ));
                    if supports_r2 && c.reflex_mode == crate::config::ReflexMode::Reflex2FrameWarp {
                        items.push(MenuItem::toggle(
                            "Frame Warp Anti-Smear",
                            c.reflex2_anti_smear,
                            ItemAction::ToggleReflex2AntiSmear,
                            ApplyMode::SyncSettings,
                            "Fixes character outline ghosting & top/bottom edge bands (vodka-fw)",
                            "Sets LARP_FRAME_WARP_ORBIT=0 and LARP_FRAME_WARP_PITCH=0 for patched vodka-fw builds (harmless on stock).",
                        ));
                        items.push(MenuItem::slider(
                            "Frame Warp Draw Ahead",
                            if c.reflex2_draw_ahead_pct == 0 {
                                "Off".into()
                            } else {
                                format!("{:.1}x", (c.reflex2_draw_ahead_pct.min(200) as f32) / 100.0)
                            },
                            (c.reflex2_draw_ahead_pct.min(200) as f32) / 200.0,
                            ItemAction::CycleReflex2DrawAhead,
                            ApplyMode::SyncSettings,
                            "Pre-turns render camera ahead of fast pans (0.7x default)",
                            "Syncs frame_warp_ahead in settings.ini + LARP_FRAME_WARP_AHEAD (vodka-fw builds).",
                        ));
                        items.push(MenuItem::toggle(
                            "Allow Frame Gen w/ Warp",
                            c.reflex2_allow_fg,
                            ItemAction::ToggleReflex2AllowFg,
                            ApplyMode::SyncSettings,
                            "Opt-in for patched vodka-fw builds only (keeps 2x/4x FG unlocked)",
                            "Stock VODKA smears Frame Gen + Frame Warp together; only enable if using patched vodka-fw.",
                        ));
                        items.push(MenuItem::toggle(
                            "TrueKeys Mouse Sync",
                            c.reflex2_truekeys,
                            ItemAction::ToggleReflex2TrueKeys,
                            ApplyMode::SyncSettings,
                            "Enables frame_warp_truekeys = on in VODKA settings.ini",
                            "Needed only when using the FiveNine/truekeys mouse-look mod with VODKA Frame Warp.",
                        ));
                    }
                }
                if !hw.is_amd {
                    items.push(MenuItem::toggle(
                        "Reflex CPU Sleep",
                        c.reflex_sleep,
                        ItemAction::ToggleReflexSleep,
                        ApplyMode::SyncSettings,
                        "ON = lowest input lag; OFF = skip pre-tick sleep (#4642)",
                        "Keeps Streamline latency markers active either way (OFF sets LARP_REFLEX_SLEEP=0).",
                    ));
                }
                items.extend([
                MenuItem::divider("DISPLAY & FRAME GEN"),
                MenuItem::value(
                    "Display Mode",
                    c.display_mode.name(),
                    ItemAction::CycleDisplayMode,
                    ApplyMode::SyncSettings,
                    "Borderless is best for overlays and Alt-Tab",
                    "Alt+Enter also toggles fullscreen live in Larp.",
                ),
                MenuItem::value(
                    "Borderless Flip",
                    c.borderless_flip.name(),
                    ItemAction::CycleBorderlessFlip,
                    ApplyMode::SyncSettings,
                    "Auto works great; Composed fixes 300Hz DSC blackouts",
                    "Selects Auto, DWM Composed, or Exact VRR direct flip.",
                ),
                MenuItem::toggle(
                    "Disable Borderless Tearing",
                    c.no_tearing,
                    ItemAction::ToggleNoTearing,
                    ApplyMode::SyncSettings,
                    "v1.2.4 — fixes borderless tear bands (leave OFF for VRR)",
                    "Sets LARP_NO_TEARING=1 to disable ALLOW_TEARING on borderless flip.",
                ),
                MenuItem::toggle(
                    "Native HDR10",
                    c.hdr_enabled,
                    ItemAction::ToggleHdr,
                    ApplyMode::SyncSettings,
                    hdr_impact,
                    "Auto-engages Win11 Display HDR (SET_HDR_STATE) before Larp boots + injects LARP_HDR=1; restores SDR on exit.",
                ),
                MenuItem::toggle(
                    "Ultrawide Stretch",
                    c.stretch_aspect,
                    ItemAction::ToggleStretch,
                    ApplyMode::SyncSettings,
                    "Keep OFF on 16:9 monitors",
                    "Removes pillarbars on ultrawide displays.",
                ),
                MenuItem::toggle(
                    "HUD-Free Frame Gen",
                    c.fg_hudless,
                    ItemAction::ToggleFgHudless,
                    ApplyMode::SyncSettings,
                    "Recommended ON — keeps UI & minimap sharp",
                    "Excludes HUD elements from Larp F10 Frame Generation.",
                ),
                MenuItem::toggle(
                    "Smooth FG Make Pacing",
                    c.fg_pace_made,
                    ItemAction::ToggleFgPaceMade,
                    ApplyMode::SyncSettings,
                    "Recommended ON — cuts Frame Gen judder",
                    "Paces generated frames from GPU completion instead of title Present.",
                ),
                ]);
                if !hw.is_amd {
                    items.push(MenuItem::toggle(
                        "RTX 40 MFG Unlocker (3x-6x)",
                        c.mfg_unlocker,
                        ItemAction::ToggleMfgUnlocker,
                        ApplyMode::SyncSettings,
                        if hw.supports_ada_builtin_mfg_unlock() {
                            "ON — Larp v1.2.4 built-in Ada gate patch unlocks 3x-6x DLSS MFG (zero DLLs)"
                        } else if hw.supports_dlss_mfg() {
                            "Not needed on RTX 50 Blackwell (native 2x-6x MFG)"
                        } else if hw.is_nvidia {
                            "RTX 20/30 needs Streamline DLLs + mfg\\winmm.dll beside larp.exe"
                        } else {
                            "NVIDIA RTX 40 only (safely ignored on AMD/Intel)"
                        },
                        "Sets LARP_MFG_UNLOCKER=1 + applies our in-memory sm_89 temporal midpoint PTX fix on nvngx_dlssg.dll (310.7–310.9+) so 3x/4x/6x frames interpolate at true 1/4, 2/4, 3/4 timestamps instead of duplicated t=0.5 midpoints.",
                    ));
                }
                items.extend([
                MenuItem::toggle(
                    "Even Frame Pacing (v1.2.4)",
                    c.even_pacing,
                    ItemAction::ToggleEvenPacing,
                    ApplyMode::SyncSettings,
                    "Prevents catch-up judder after late frames under FG",
                    "Sets LARP_EVEN_PACING=1 so frames stay at least one interval apart.",
                ),
                MenuItem::toggle(
                    "AMD Anti-Lag 2",
                    c.amd_antilag2,
                    ItemAction::ToggleAmdAntiLag2,
                    ApplyMode::SyncSettings,
                    if hw.is_amd {
                        "v1.2.4-amd — driver low-latency pacing (auto-off during FG)"
                    } else {
                        "AMD Radeon driver only (ignored on NVIDIA/Intel)"
                    },
                    "Sets LARP_ANTILAG2=1 on AMD Radeon GPUs to pace ticks right before input.",
                ),
                MenuItem::value(
                    "AMD FSR FG Version",
                    c.fsr_fg_version.name(),
                    ItemAction::CycleFsrFgVersion,
                    ApplyMode::SyncSettings,
                    if hw.is_amd {
                        "Auto = 4.0.2 (SDK 2.4); pin 3.1.6 or 3.1 if RX 9000 FG glitches"
                    } else {
                        "Applies when using FSR Frame Gen (Auto / 4.0.2 / 3.1.6 / 3.1)"
                    },
                    "Sets LARP_FSR_FG_VERSION & fsr_fg_version in options.ini (SDK 2.4.0).",
                ),
                ]);
                if hw.is_amd {
                    items.push(MenuItem::toggle(
                        "AMD UMA Small Copies",
                        c.amd_inline_small_copies,
                        ItemAction::ToggleAmdInlineSmallCopies,
                        ApplyMode::SyncSettings,
                        "Opt-in for Ryzen AI / APU / handheld UMA GPUs only",
                        "Sets LARP_INLINE_SMALL_COPIES=1 (keep OFF on discrete RX 6000/7000/9000 GPUs).",
                    ));
                }
                items.extend([
                MenuItem::divider("CONTROLS & MODS"),
                MenuItem::value(
                    "Button Prompts",
                    c.prompts_mode.name(),
                    ItemAction::CyclePromptsMode,
                    ApplyMode::SyncSettings,
                    "Auto detects DualSense; choose Keys for PC",
                    "Controls on-screen controller or keyboard icons.",
                ),
                MenuItem::value(
                    "Mouse Camera",
                    c.mouse_camera.name(),
                    ItemAction::CycleMouseCamera,
                    ApplyMode::SyncSettings,
                    "Auto uses raw 1:1 Direct mouse camera",
                    "Switch to Classic Stick only if you want console smoothing.",
                ),
                MenuItem::toggle(
                    "Keyboard Driving",
                    c.keyboard_driving,
                    ItemAction::ToggleKeyboardDriving,
                    ApplyMode::SyncSettings,
                    "W/S gas & brake, Shift/Ctrl lean, LMB/RMB",
                    "Also toggleable live inside Larp F10 Controls.",
                ),
                MenuItem::toggle(
                    "Mouse Aircraft Flight",
                    c.flight_mouse,
                    ItemAction::ToggleFlightMouse,
                    ApplyMode::SyncSettings,
                    "v1.2.0 — mouse steers pitch & roll in aircraft",
                    "Uses mouse for flight pitch/roll in pilot seat when flight keys are bound.",
                ),
                MenuItem::toggle(
                    "DualSense Triggers",
                    c.ds_triggers,
                    ItemAction::ToggleDsTriggers,
                    ApplyMode::SyncSettings,
                    "Native PS5 adaptive trigger resistance",
                    "Supports DualSense over USB and Bluetooth.",
                ),
                MenuItem::toggle(
                    "External Trainer Share",
                    c.trainer_compat,
                    ItemAction::ToggleTrainerCompat,
                    ApplyMode::SyncSettings,
                    "Optional shared input page for external tools",
                    "Not required for our built-in [F4] GTA VI Trainer.",
                ),
                MenuItem::toggle(
                    "F9 Perf Panel Boot",
                    c.larp_perf_overlay_boot,
                    ItemAction::ToggleLarpPerfBoot,
                    ApplyMode::SyncSettings,
                    "Opens Larp F9 stats automatically on launch",
                    "Keep OFF to toggle F9 manually when needed.",
                ),
                ]);
                if crate::injector::is_vodka_process() {
                    let draw_badge = if c.vodka_draw_scale_pct >= 96 {
                        "100% (Default)".to_owned()
                    } else {
                        format!("{}%", c.vodka_draw_scale_pct)
                    };
                    let crowd_badge = if c.vodka_crowd_density_pct >= 93 {
                        "100% (Default)".to_owned()
                    } else {
                        format!("{}%", c.vodka_crowd_density_pct)
                    };
                    let traffic_badge = if c.vodka_traffic_density_pct >= 93 {
                        "100% (Default)".to_owned()
                    } else {
                        format!("{}%", c.vodka_traffic_density_pct)
                    };
                    items.extend([
                        MenuItem::divider("VODKA SETTINGS & SYNC"),
                        MenuItem::toggle(
                            "VODKA Ray Reconstruction",
                            c.vodka_ray_reconstruction,
                            ItemAction::ToggleVodkaRayReconstruction,
                            ApplyMode::SyncSettings,
                            "Requires nvngx_dlssd.dll (synced to settings.ini -> next launch)",
                            "Enables VODKA native DLSS Ray Reconstruction denoiser for reflections & shadows.",
                        ),
                        MenuItem::value(
                            "VODKA DLSS Sharpener",
                            if c.dlss5_enabled
                                && c.dlss5_pause_clarity
                                && c.vodka_sharpener == crate::config::VodkaSharpenerMode::Rcas
                            {
                                "Paused (DLSS 5)"
                            } else {
                                c.vodka_sharpener.name()
                            },
                            ItemAction::CycleVodkaSharpener,
                            ApplyMode::LiveInstant,
                            if c.dlss5_enabled
                                && c.dlss5_pause_clarity
                                && c.vodka_sharpener == crate::config::VodkaSharpenerMode::Rcas
                            {
                                "RCAS paused while DLSS 5 active"
                            } else {
                                "RCAS (anti-ringing denoise, default) vs CAS (micro-contrast)"
                            },
                            "Syncs VODKA upscaler_sharpener in settings.ini (rcas | cas).",
                        ),
                        MenuItem::value(
                            "VODKA Draw Distance",
                            draw_badge,
                            ItemAction::CycleVodkaDrawScale,
                            ApplyMode::LiveInstant,
                            "Lower to 70-80% in dense city areas to reduce CPU draw calls",
                            "Syncs VODKA draw_scale in settings.ini (50%..100%).",
                        ),
                        MenuItem::value(
                            "VODKA Crowd Density",
                            crowd_badge,
                            ItemAction::CycleVodkaCrowdDensity,
                            ApplyMode::LiveInstant,
                            "Lower to 65-75% to cut CPU pedestrian & scenario simulation load",
                            "Syncs VODKA crowd_density in settings.ini (50%..100%).",
                        ),
                        MenuItem::value(
                            "VODKA Traffic Density",
                            traffic_badge,
                            ItemAction::CycleVodkaTrafficDensity,
                            ApplyMode::LiveInstant,
                            "Lower to 65-75% to cut CPU vehicle simulation & draw load",
                            "Syncs VODKA traffic_density in settings.ini (50%..100%).",
                        ),
                        MenuItem::toggle(
                            "VODKA Async Compute",
                            c.vodka_async_compute,
                            ItemAction::ToggleVodkaAsyncCompute,
                            ApplyMode::SyncSettings,
                            "Syncs LARP_ASYNC_COMPUTE & launcher-config.json (Next Launch)",
                            "Runs eligible compute workloads on VODKA's async compute queue.",
                        ),
                        MenuItem::toggle(
                            "VODKA VSync",
                            c.vodka_vsync,
                            ItemAction::ToggleVodkaVsync,
                            ApplyMode::SyncSettings,
                            "Syncs LARP_VSYNC & launcher-config.json (Next Launch)",
                            "Forces explicit VSync pacing in VODKA (disable when using Allow Tearing VRR).",
                        ),
                        MenuItem::toggle(
                            "VODKA Hide Pipeline Banner",
                            c.vodka_hide_pipeline_banner,
                            ItemAction::ToggleVodkaHidePipelineBanner,
                            ApplyMode::SyncSettings,
                            "Syncs LARP_HIDE_PIPELINE_BANNER & launcher-config.json (Next Launch)",
                            "Hides VODKA's shader/pipeline warm-up banner overlay.",
                        ),
                    ]);
                }
                items
            }

            SubmenuId::HudThemes => {
                let pad_kind = crate::detected_controller_kind();
                let ps_labels = pad_kind.is_playstation()
                    || c.prompts_mode == crate::config::PromptsModeOpt::PlayStation;
                let cap_slot = crate::pad_capture_slot();
                let cap_hold = crate::pad_capture_hold_mask();
                let fmt_pad_slot = |slot: u8, mask: u32| -> String {
                    if cap_slot == slot {
                        if cap_hold != 0 {
                            format!(
                                "Hold: {}...",
                                crate::gamepad::pad_bind_display_name(cap_hold, ps_labels)
                            )
                        } else {
                            "Press Pad / DS4...".to_owned()
                        }
                    } else {
                        crate::gamepad::pad_bind_display_name(mask, ps_labels)
                    }
                };
                let pad_badge = pad_kind.badge();
                vec![
                MenuItem::toggle(
                    "Telemetry HUD",
                    c.hud_enabled,
                    ItemAction::ToggleHud,
                    ApplyMode::LiveInstant,
                    "Toggle live anytime with Ctrl+Insert",
                    "Shows FPS, 1% low, VRAM/RAM bars, and active DLSS 5 readout.",
                ),
                MenuItem::toggle(
                    "Frametime Graph",
                    c.hud_sparkline,
                    ItemAction::ToggleHudSparkline,
                    ApplyMode::LiveInstant,
                    "72-frame live trace to spot micro-stutters",
                    "Displays live frame pacing bars inside the HUD.",
                ),
                MenuItem::value(
                    "HUD Corner",
                    c.hud_corner.name(),
                    ItemAction::CycleHudCorner,
                    ApplyMode::LiveInstant,
                    "Keep clear of minimap or F9 panel",
                    "Moves HUD between all four corners live.",
                ),
                MenuItem::value(
                    "Menu UI Scale",
                    c.ui_scale.name(),
                    ItemAction::CycleUiScale,
                    ApplyMode::LiveInstant,
                    "Auto compacts on 4K & preserves aspect on ultrawide",
                    "Resize menu & HUD live (50% 1:1 4K to 115%) with exact mouse clicks and corner-pinned HUD.",
                ),
                MenuItem::value(
                    "Language / Dil / 语言",
                    c.language.name(),
                    ItemAction::CycleLanguage,
                    ApplyMode::LiveInstant,
                    "Switch UI language live (English / Türkçe / 简体中文)",
                    "Saved to M0Config.ini and preserved across presets and auto-tune.",
                ),
                MenuItem::value(
                    "Menu Theme",
                    c.theme.name(),
                    ItemAction::CycleTheme,
                    ApplyMode::LiveInstant,
                    "5 signature high-contrast glass themes",
                    "M0 Neon, Cyan Cyber, Vice Magenta, Midnight Violet, Emerald Stealth.",
                ),
                MenuItem::toggle(
                    "Side Info Card",
                    c.show_impact_card,
                    ItemAction::ToggleImpactCard,
                    ApplyMode::LiveInstant,
                    "Shows short description for highlighted option",
                    "Turn OFF for an ultra-minimal single-column menu.",
                ),
                MenuItem::divider("NAVIGATION & HOTKEYS"),
                MenuItem::value(
                    "Menu Hotkey",
                    vk_display_name(c.open_vk),
                    ItemAction::CycleOpenHotkey,
                    ApplyMode::LiveInstant,
                    "Default: Insert (also configurable in M0 Setup EXE)",
                    "Opens M0 Boost menu. Gamepad LB + D-Pad Right always works too.",
                ),
                MenuItem::value(
                    "Trainer Hotkey",
                    vk_display_name(c.trainer_vk),
                    ItemAction::CycleTrainerHotkey,
                    ApplyMode::LiveInstant,
                    "Default: F4 (opens Built-In GTA VI Trainer directly)",
                    "Also configurable in M0-Mod-Menu-Larp.exe before launching.",
                ),
                MenuItem::value(
                    "Waypoint TP Hotkey",
                    vk_display_name(c.waypoint_vk),
                    ItemAction::CycleWaypointHotkey,
                    ApplyMode::LiveInstant,
                    "Default: F6 (instant teleport to map waypoint, or Off)",
                    "Works anytime in-world even with the menu closed.",
                ),
                MenuItem::value(
                    "Registered Ride Hotkey",
                    vk_display_name(c.deliver_veh_vk),
                    ItemAction::CycleDeliverVehHotkey,
                    ApplyMode::LiveInstant,
                    "Default: Off (pick F11, F12, etc. to summon your active ride)",
                    "Summons your active registered vehicle ahead of you anytime in-world.",
                ),
                MenuItem::value(
                    "Menu Controller",
                    fmt_pad_slot(1, c.open_pad),
                    ItemAction::BindOpenPad,
                    ApplyMode::LiveInstant,
                    "Enter/Cross to assign any Xbox or DualShock combo; Left/Right presets",
                    format!(
                        "Detected: {pad_badge}. Supports Xbox XInput, DualShock 4 & DualSense (USB/BT). Hold 2 buttons (e.g. L1+R1, L3+R3) or press Touchpad/Mute."
                    ),
                ),
                MenuItem::value(
                    "Trainer Controller",
                    fmt_pad_slot(2, c.trainer_pad),
                    ItemAction::BindTrainerPad,
                    ApplyMode::LiveInstant,
                    "Enter/Cross to assign Trainer button combo; Left/Right presets",
                    format!(
                        "Detected: {pad_badge}. Opens Built-In GTA VI Trainer directly from Xbox, DualShock 4 or DualSense (Backspace = Off)."
                    ),
                ),
                MenuItem::value(
                    "Waypoint Controller",
                    fmt_pad_slot(3, c.waypoint_pad),
                    ItemAction::BindWaypointPad,
                    ApplyMode::LiveInstant,
                    "Enter/Cross to assign Waypoint TP combo; Left/Right presets",
                    format!(
                        "Detected: {pad_badge}. Instant map waypoint teleport (default L1/LB + D-Left is GTA radio-safe; Backspace = Off)."
                    ),
                ),
                MenuItem::value(
                    "Registered Ride Controller",
                    fmt_pad_slot(4, c.deliver_veh_pad),
                    ItemAction::BindDeliverVehPad,
                    ApplyMode::LiveInstant,
                    "Enter/Cross to assign Xbox or DualShock combo for Registered Ride",
                    format!(
                        "Detected: {pad_badge}. Summons your active registered vehicle anytime in-world (Backspace = Off)."
                    ),
                ),
                MenuItem::toggle(
                    "Auto-Check GitHub Updates",
                    c.auto_check_updates,
                    ItemAction::ToggleAutoCheckUpdates,
                    ApplyMode::LiveInstant,
                    "Checks AntiDajjal/m0-mod-menu on launch (non-blocking)",
                    "Quietly checks for newer releases on GitHub; safe when offline.",
                ),
                MenuItem::toggle(
                    "Auto-Install M0 Updates",
                    c.auto_install_updates,
                    ItemAction::ToggleAutoInstallUpdates,
                    ApplyMode::LiveInstant,
                    "Auto-downloads & SHA-256 verifies new M0 releases",
                    "Live-swaps dxgi.dll + trainer DB in background (activates next launch).",
                ),
                MenuItem::toggle(
                    "Quick Chords",
                    c.quick_hotkeys,
                    ItemAction::ToggleQuickHotkeys,
                    ApplyMode::LiveInstant,
                    "Ctrl=HUD | Alt=Preset | Shift=DLSS 5",
                    "Combine with your Menu Hotkey for 1-press toggles.",
                ),
                MenuItem::toggle(
                    "Mouse Navigation",
                    c.mouse_nav,
                    ItemAction::ToggleMouseNav,
                    ApplyMode::LiveInstant,
                    "Hover, Left/Right click, Wheel — zero camera spin",
                    "Click Back pill or arrow halves to adjust values fast.",
                ),
                MenuItem::action_btn(
                    "Reset Stutter Stats",
                    ItemAction::ResetStutters,
                    ApplyMode::LiveInstant,
                    "Clears >50ms stutter and hitch counters",
                    "Useful before a fresh driving test.",
                ),
            ]
            }

            SubmenuId::Diagnostics => {
                let gov = governor::snapshot();
                let rep = injector::latest_report();
                let tel = telemetry::latest();
                let nv = injector::cached_nv_heap_status();
                let audit = injector::audit_live_switches_for(hw);
                let larp_root = crate::config::resolve_larp_root();
                let fsr_st = crate::amd_support::detect_fsr_runtime(&larp_root);
                let amd_nr = crate::amd_support::detect_amd_neural_backend(&larp_root);

                let upd = crate::updater::current_state();
                let (upd_detail, upd_ok) = match &upd {
                    crate::updater::UpdateState::UpToDate { latest_tag } => (
                        format!("Running v{} (latest on GitHub: {latest_tag}).", env!("CARGO_PKG_VERSION")),
                        true,
                    ),
                    crate::updater::UpdateState::UpdateAvailable { latest_tag, .. } => (
                        format!("New release {latest_tag} is available on GitHub! Click 'Download & Install M0 Update' below."),
                        false,
                    ),
                    crate::updater::UpdateState::Downloading {
                        latest_tag,
                        done_bytes,
                        total_bytes,
                        stage,
                    } => {
                        let mb = *done_bytes as f64 / (1024.0 * 1024.0);
                        let tot = *total_bytes as f64 / (1024.0 * 1024.0);
                        let info = if *total_bytes > 0 {
                            format!("{stage} M0 {latest_tag} ({mb:.1} / {tot:.1} MB, SHA-256 verified)...")
                        } else {
                            format!("{stage} M0 {latest_tag} from GitHub...")
                        };
                        (info, true)
                    }
                    crate::updater::UpdateState::UpdateApplied { latest_tag, .. } => (
                        format!("M0 {latest_tag} installed (SHA-256 verified)! Active on next launch or Apply & Restart Larp."),
                        true,
                    ),
                    crate::updater::UpdateState::Checking => (
                        "Contacting api.github.com/repos/AntiDajjal/m0-mod-menu...".into(),
                        true,
                    ),
                    crate::updater::UpdateState::Offline(err) => (
                        format!("Offline ({err}). Click Check for Updates Now to retry."),
                        true,
                    ),
                    crate::updater::UpdateState::Idle => (
                        "Auto-update check disabled in HUD & Themes (click Check Now below).".into(),
                        true,
                    ),
                };

                let mut rows = vec![
                    MenuItem::status(
                        "GitHub Update",
                        upd.short_badge(),
                        upd_ok,
                        "Auto-checks AntiDajjal/m0-mod-menu releases",
                        upd_detail,
                    ),
                    MenuItem::status(
                        "Detected Hardware",
                        hw.tuning_tier_label(),
                        hw.vram_mb > 0,
                        "Auto-detected GPU, CPU, RAM & Display",
                        format!(
                            "{} | {} | Rec: {}",
                            hw.short_cpu_name(),
                            hw.hardware_summary(),
                            hw.recommended_console_hint()
                        ),
                    ),
                    MenuItem::status(
                        "Auto-Tune Profile",
                        format!(
                            "{} + {} FG",
                            hw.recommended_upscaler().to_ascii_uppercase(),
                            hw.recommended_frame_generator().to_ascii_uppercase()
                        ),
                        true,
                        "Vendor-safe tuning (NVIDIA / AMD / Intel)",
                        format!(
                            "Vendor: {} ({}) | Max Native FG: {}x | Console Rec: {}",
                            hw.gpu_vendor.name(),
                            hw.gpu_arch.short_name(),
                            hw.max_native_fg_mult(),
                            hw.recommended_console_tier()
                        ),
                    ),
                    MenuItem::status(
                        "Bottleneck Advisor",
                        tel.bottleneck.badge,
                        matches!(
                            tel.bottleneck.severity,
                            telemetry::BottleneckSeverity::Optimal
                                | telemetry::BottleneckSeverity::Info
                        ),
                        "Real-time GPU, VRAM, and RAM check",
                        tel.bottleneck.detail.clone(),
                    ),
                    if hw.is_amd {
                        MenuItem::status(
                            "AMD FSR & Neural",
                            if amd_nr.is_installed() {
                                format!("{} • {}", fsr_st.short_badge(), amd_nr.short_badge())
                            } else {
                                fsr_st.short_badge()
                            },
                            fsr_st.is_ready(),
                            if fsr_st.is_latest_sdk_240() {
                                "AMD FidelityFX SDK v2.4.0 (FSR 4.1.2 + FG 4.0.2)"
                            } else {
                                "Install/update FSR 4.1.2 via M0-Mod-Menu-Larp.exe"
                            },
                            format!("{} | {}", fsr_st.detail_line(), amd_nr.display_name()),
                        )
                    } else {
                        MenuItem::status(
                            "NVIDIA Shader Heap",
                            nv.label.clone(),
                            nv.ok,
                            "2048 MiB prevents Device Removed (0x887A0005)",
                            if nv.ok {
                                "NVIDIA shader heap profile is healthy."
                            } else {
                                "Still at 512 MiB — click Fix NVIDIA Shader Heap below."
                            },
                        )
                    },
                    MenuItem::status(
                        "M0 Proxy Hook",
                        format!(
                            "{}/{} ({} set)",
                            if rep.phase_a_ran { "A:OK" } else { "A:--" },
                            if rep.phase_b_ran { "B:OK" } else { "B:--" },
                            rep.injected.len()
                        ),
                        rep.phase_b_ran || !rep.is_larp_host,
                        "Update-proof Larp\\bin\\dxgi.dll hook",
                        format!(
                            "Console: {} | Set: {} | Preserved: {} | Warnings: {}",
                            injector::current_console_tier(),
                            rep.injected.len(),
                            rep.preserved_existing.len(),
                            rep.warnings.len()
                        ),
                    ),
                    MenuItem::status(
                        "OS Thread Governor",
                        format!("{} | {} tuned", gov.process_prio_label, gov.tuned_threads),
                        gov.active,
                        "Live thread priority tuning status",
                        format!(
                            "Audio {} | Render {} | DS {} | Shaders {} | 1ms: {}",
                            gov.audio_threads,
                            gov.render_threads,
                            gov.dstorage_threads,
                            gov.compiler_threads,
                            if gov.timer_1ms_active { "ON" } else { "OFF" },
                        ),
                    ),
                ];

                if !rep.warnings.is_empty() {
                    rows.push(MenuItem::divider("WARNINGS"));
                    for w in rep.warnings.iter().take(3) {
                        rows.push(MenuItem::status(
                            "Warning",
                            "FIX",
                            false,
                            "Use Apply & Restart Larp to resolve",
                            w.clone(),
                        ));
                    }
                }

                rows.push(MenuItem::divider("ACTIVE SWITCHES"));
                for a in audit.into_iter().take(20) {
                    rows.push(MenuItem::status(
                        a.label,
                        a.live_value,
                        a.optimal,
                        a.key,
                        if a.optimal {
                            "Active and optimal.".to_owned()
                        } else {
                            "Enable in menu, then Apply & Restart Larp.".to_owned()
                        },
                    ));
                }

                if !gov.named_threads.is_empty() {
                    rows.push(MenuItem::divider("TUNED THREADS"));
                    for th in gov.named_threads.iter().take(8) {
                        rows.push(MenuItem::status(
                            &th.name,
                            format!("{} ({:+})", th.role, th.priority),
                            true,
                            "Managed live by Boost Governor",
                            format!("TID {} — Priority {:+}.", th.tid, th.priority),
                        ));
                    }
                }

                rows.push(MenuItem::divider("UPDATES & MAINTENANCE"));
                if let crate::updater::UpdateState::UpdateApplied { ref latest_tag, .. } = upd {
                    let restart_lbl = format!("Restart Larp to Load {latest_tag}");
                    rows.push(MenuItem::action_btn(
                        &restart_lbl,
                        ItemAction::SyncAndRestart,
                        ApplyMode::Action,
                        "Cleanly restarts Larp into the newly installed M0 version",
                        "dxgi.dll + trainer DB are already swapped & SHA-256 verified.",
                    ));
                } else {
                    rows.push(MenuItem::action_btn(
                        "Download & Install M0 Update",
                        ItemAction::InstallGithubUpdateNow,
                        ApplyMode::Action,
                        "1-click SHA-256 verified auto-update (dxgi.dll + trainer DB)",
                        "Downloads latest release in background and live-swaps cleanly without losing settings.",
                    ));
                }
                rows.push(MenuItem::action_btn(
                    "Check GitHub for Updates Now",
                    ItemAction::CheckGithubUpdateNow,
                    ApplyMode::Action,
                    "Queries AntiDajjal/m0-mod-menu/releases/latest",
                    "Runs non-blocking HTTPS check via Windows WinHTTP.",
                ));
                rows.push(MenuItem::action_btn(
                    "Open GitHub Releases Page",
                    ItemAction::OpenReleasePage,
                    ApplyMode::Action,
                    "Opens M0 Mod Menu downloads in your browser",
                    "Download the latest M0-Mod-Menu-Larp.exe with 1 click.",
                ));
                rows.push(MenuItem::action_btn(
                    "Support Creator — Moiz Chouhan",
                    ItemAction::OpenSupportPage,
                    ApplyMode::Action,
                    "buymeacoffee.com/m012",
                    "Created by Moiz Chouhan. Opens Buy Me a Coffee in your browser to support M0 Mod Menu development.",
                ));
                if hw.is_amd {
                    rows.push(MenuItem::action_btn(
                        "Open AMD FidelityFX SDK 2.4",
                        ItemAction::OpenFsrSdkPage,
                        ApplyMode::Action,
                        "Official MIT FSR 4.1.2 + FSR-FG 4.0.2 GitHub page",
                        "Opens GPUOpen FidelityFX SDK v2.4.0 (or install with 1 click in M0-Mod-Menu-Larp.exe).",
                    ));
                } else {
                    rows.push(MenuItem::action_btn(
                        "Fix NVIDIA Shader Heap",
                        ItemAction::LaunchNvidiaHeapFix,
                        ApplyMode::Action,
                        "Sets 2048 MiB heap via Admin prompt",
                        "Runs Larp\\fix-nvidia-heap.cmd once to stop 0x887A0005 crashes.",
                    ));
                }
                rows.push(MenuItem::action_btn(
                    "Zip Sanitized Logs",
                    ItemAction::ZipSanitizedLogs,
                    ApplyMode::Action,
                    "Creates clean log archive for bug reports",
                    "Runs larp.exe zip-logs with your Windows username stripped.",
                ));
                rows
            }

            SubmenuId::PictureStudio | SubmenuId::TrainerPicture => {
                self.build_picture_studio_items()
            }

            sub if sub.is_trainer() => {
                crate::trainer_ui::build_trainer_items(sub, &self.trainer, self.cfg.language)
            }
            _ => Vec::new(),
        };
        self.snap_cursor_to_selectable(1);
        self.sync_vehicle_preview();
    }

    fn build_picture_studio_items(&self) -> Vec<MenuItem> {
        let c = &self.cfg;
        let clock_hm = m0_trainer_engine::cached_world_clock_hm();
        let p = c.picture.resolve_effective(clock_hm);
        let is_auto_dn = c.picture.preset == crate::config::PicturePreset::AutoDayNight;
        let preset_val = if is_auto_dn {
            crate::config::PictureSettings::auto_phase_label(clock_hm).to_owned()
        } else {
            c.picture.preset.name().to_owned()
        };
        let preset_detail = if is_auto_dn {
            if let Some((h, m)) = clock_hm {
                let pct = (crate::config::PictureSettings::night_blend_factor(h, m) * 100.0)
                    .round() as u32;
                format!(
                    "Live clock {h:02}:{m:02} (Night blend {pct}%) — Cinema HDR by day (06:30-18:30), Night Clarity at night (19:30-05:30)."
                )
            } else {
                "Waiting for live world clock — using Day Cinema HDR until game world loads, then auto-blends to Night Clarity at night.".to_owned()
            }
        } else {
            "Zero restart — works live in SDR, HDR10 & scRGB across Darner, Victory, Foxhunter, Vodka & Larp.".to_owned()
        };
        let fmt_signed = |v: i8| -> String {
            if v > 0 {
                format!("+{v}%")
            } else {
                format!("{v}%")
            }
        };
        let vig_label = if p.vignette_pct < 0 {
            format!("Anti {}%", -p.vignette_pct)
        } else if p.vignette_pct > 0 {
            format!("+{}% Cinema", p.vignette_pct)
        } else {
            "0% (Off)".to_owned()
        };
        let temp_label = if p.temperature_pct < 0 {
            format!("{}% Cool", p.temperature_pct)
        } else if p.temperature_pct > 0 {
            format!("+{}% Warm", p.temperature_pct)
        } else {
            "0% (Neutral)".to_owned()
        };
        vec![
            MenuItem::value(
                "Picture Preset",
                preset_val,
                ItemAction::CyclePicturePreset,
                ApplyMode::LiveInstant,
                "Instant curated looks: Auto (Day/Night), No Blur + Sharp, Natural, Vivid Leonida, Cinema HDR, Night Clarity, Photoreal Overcast",
                preset_detail,
            ),
            MenuItem::action_btn(
                "1-Click Auto Day/Night (Cinema <-> Night)",
                ItemAction::ApplyAutoDayNightQuick,
                ApplyMode::LiveInstant,
                "Daytime: Cinema HDR  |  Nighttime: Night Clarity  |  Smooth 1h Dawn/Dusk Blend",
                "Reads GTA VI's live in-game clock lock-free — automatically shifts from Cinema HDR in daylight to Night Clarity after sunset.",
            ),
            MenuItem::action_btn(
                "1-Click No Blur + Sharp Look",
                ItemAction::ApplyCrispNoBlurQuick,
                ApplyMode::LiveInstant,
                "Eliminates TAA/motion softness with Luma RCAS 60% + Clarity 45% + De-Haze 20% + Anti-Vignette",
                "Also enables Motion-Adaptive Camera Anti-Blur (0 halos, zero chroma fringing on neon & hair).",
            ),
            MenuItem::action_btn(
                "1-Click Photoreal Overcast (Real-Life)",
                ItemAction::ApplyPhotorealOvercastQuick,
                ApplyMode::LiveInstant,
                "Desaturated cool slate grade + Clarity 55% + Anti-Blur 100% + shifts sky to Overcast",
                "Matches diffuse real-camera overcast lighting so glossy car paint, wet concrete & taillights pop naturally.",
            ),
            MenuItem::toggle(
                "Before / After Split Compare",
                p.split_compare,
                ItemAction::TogglePicSplitCompare,
                ApplyMode::LiveInstant,
                "50% vertical split wipe: Left = Vanilla  |  Right = M0 Picture Settings",
                "Preview your exact sharpening, de-blur, and color changes side-by-side live in-world.",
            ),
            MenuItem::divider("NO BLUR & SHARPENING"),
            MenuItem::toggle(
                "Camera Anti-Blur (No Motion Blur)",
                c.rs_anti_blur,
                ItemAction::ToggleRsAntiBlur,
                ApplyMode::LiveInstant,
                "Dynamic 5-tap Luma RCAS during fast camera turns + clears F10 blur/grain",
                "Sharpens automatically while panning mouse or right-stick so motion stays razor-clear (0.00ms idle).",
            ),
            MenuItem::slider(
                "Motion Anti-Blur Strength",
                format!("{}%", c.rs_motion_sharpness_pct),
                (c.rs_motion_sharpness_pct.saturating_sub(25) as f32) / 75.0,
                ItemAction::CycleRsMotionSharpness,
                ApplyMode::LiveInstant,
                "Peak Luma-Only RCAS strength during fast camera pans (45–60% recommended)",
                "Drag slider or press Left/Right to tune motion anti-blur strength live.",
            ),
            MenuItem::slider(
                "Sharpening (Luma RCAS)",
                format!("{}%", p.sharpen_pct),
                (p.sharpen_pct as f32) / 100.0,
                ItemAction::AdjustPicSharpen,
                ApplyMode::LiveInstant,
                "Halo-free luminance-only adaptive sharpening (0% = Off, 40–65% = Crisp)",
                "Sharpens luminance only so neon signs, hair, foliage & car chrome never get colored ringing.",
            ),
            MenuItem::slider(
                "De-Blur & Micro-Clarity",
                format!("{}%", p.clarity_pct),
                (p.clarity_pct as f32) / 100.0,
                ItemAction::AdjustPicClarity,
                ApplyMode::LiveInstant,
                "Wide 2px local-structure detail recovery that cuts TAA softness & boosts RT reflections",
                "Restores crisp pavement, clothing fabric, and specular gleam without blowing highlights.",
            ),
            MenuItem::slider(
                "De-Haze (Clear Milky Fog)",
                format!("{}%", p.dehaze_pct),
                (p.dehaze_pct as f32) / 100.0,
                ItemAction::AdjustPicDehaze,
                ApplyMode::LiveInstant,
                "Cuts washed-out grey atmospheric haze & restores crisp distant skylines",
                "Uses a highlight- and black-protected dark-channel veil filter so shadows never crush.",
            ),
            MenuItem::divider("COLOR, TONE & VIGNETTE"),
            MenuItem::slider(
                "Brightness / Exposure",
                fmt_signed(p.brightness_pct),
                (p.brightness_pct as f32 + 30.0) / 60.0,
                ItemAction::AdjustPicBrightness,
                ApplyMode::LiveInstant,
                "Highlight-protected scene brightness (-30% to +30%)",
                "Lifts dark interiors or tames bright midday glare while protecting sky/neon highlights.",
            ),
            MenuItem::slider(
                "Contrast",
                fmt_signed(p.contrast_pct),
                (p.contrast_pct as f32 + 30.0) / 70.0,
                ItemAction::AdjustPicContrast,
                ApplyMode::LiveInstant,
                "Perceptual contrast around mid-grey (-30% to +40%)",
                "Adds punch and depth to flat daytime lighting or softens harsh contrast.",
            ),
            MenuItem::slider(
                "Gamma",
                format!("{:.2}", (p.gamma_pct as f32) * 0.01),
                (p.gamma_pct as f32 - 70.0) / 70.0,
                ItemAction::AdjustPicGamma,
                ApplyMode::LiveInstant,
                "Midtone gamma curve (0.70 rich darks — 1.00 neutral — 1.40 bright midtones)",
                "Fine-tunes display gamma live across SDR and HDR10 displays.",
            ),
            MenuItem::slider(
                "Vibrance (Skin-Safe)",
                fmt_signed(p.vibrance_pct),
                (p.vibrance_pct as f32 + 40.0) / 100.0,
                ItemAction::AdjustPicVibrance,
                ApplyMode::LiveInstant,
                "Smart perceptual color boost that enriches muted tones without oversaturating skin",
                "Great for Leonida ocean turquoise, sunsets, and neon nights without sunburnt skin.",
            ),
            MenuItem::slider(
                "Saturation",
                fmt_signed(p.saturation_pct),
                (p.saturation_pct as f32 + 50.0) / 100.0,
                ItemAction::AdjustPicSaturation,
                ApplyMode::LiveInstant,
                "Master color saturation (-50% cinematic muted to +50% vivid)",
                "Linear master color intensity adjustment applied cleanly after vibrance.",
            ),
            MenuItem::slider(
                "Color Temperature",
                temp_label,
                (p.temperature_pct as f32 + 30.0) / 60.0,
                ItemAction::AdjustPicTemperature,
                ApplyMode::LiveInstant,
                "White-balanced cool blue (-30%) to golden Vice sunset (+30%)",
                "Shifts color warmth while preserving overall scene luminance.",
            ),
            MenuItem::slider(
                "Shadow Lift / Black Depth",
                fmt_signed(p.shadow_lift_pct),
                (p.shadow_lift_pct as f32 + 20.0) / 60.0,
                ItemAction::AdjustPicShadowLift,
                ApplyMode::LiveInstant,
                "Negative = deeper OLED blacks  |  Positive = brighter shadow detail (contact-anchored)",
                "Reveals dark alley/interior detail without turning true blacks milky grey.",
            ),
            MenuItem::slider(
                "Vignette / Anti-Vignette",
                vig_label,
                (p.vignette_pct as f32 + 40.0) / 90.0,
                ItemAction::AdjustPicVignette,
                ApplyMode::LiveInstant,
                "Negative removes GTA's dark screen edges (Anti-Vignette); positive adds Cinema vignette",
                "Set to -15% .. -30% to remove dark corner shading around the edges of your screen.",
            ),
            MenuItem::divider("IN-GAME VISION FX & RESET"),
            MenuItem::toggle(
                "Night Vision Goggles FX",
                self.trainer.nightvision_on,
                ItemAction::Trainer(crate::trainer_ui::TrainerAction::ToggleNightvisionFx),
                ApplyMode::LiveInstant,
                "Native green night-vision shader pass (0 performance cost)",
                "Toggles GTA VI's built-in night vision post-FX live.",
            ),
            MenuItem::toggle(
                "Thermal Vision FX",
                self.trainer.thermal_on,
                ItemAction::Trainer(crate::trainer_ui::TrainerAction::ToggleThermalFx),
                ApplyMode::LiveInstant,
                "Native heat-signature predator vision",
                "Spot NPCs and animals cleanly through foliage and dark interiors.",
            ),
            MenuItem::action_btn(
                "Reset Picture Settings (Vanilla)",
                ItemAction::ResetPictureSettings,
                ApplyMode::LiveInstant,
                "Resets all Picture sliders back to neutral (literal 0.00ms GPU cost)",
                "Instantly disables all custom sharpening, de-haze, grading, and split compare.",
            ),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::ActiveProfile;

    #[test]
    fn tweaking_knob_flips_profile_to_custom_and_hit_test_works() {
        let hw = HardwareProfile::default();
        let cfg = BoostConfig::for_hardware(&hw);
        let mut menu = BoostMenuState::new(cfg, hw);
        menu.toggle_open();
        assert_eq!(
            menu.cfg.active_profile,
            ActiveProfile::Template(SmartPreset::SmartBalanced)
        );

        let row0_y = MENU_Y + MENU_BANNER_H + MENU_SUB_H + 10;
        assert_eq!(menu.hit_test_canvas(MENU_X + 50, row0_y), Some(0));

        menu.cursor = 1;
        let _ = menu.activate(0);
        assert_eq!(menu.submenu, SubmenuId::Dlss5Engine);
        menu.go_back();
        menu.cursor = 2;
        let _ = menu.activate(0);
        assert_eq!(menu.submenu, SubmenuId::LiveGovernor);
        menu.cursor = 1;
        let _ = menu.activate(0);
        assert_eq!(menu.cfg.active_profile, ActiveProfile::Custom);
    }

    #[test]
    fn built_in_trainer_tabs_and_menus_work() {
        let hw = HardwareProfile::default();
        let cfg = BoostConfig::for_hardware(&hw);
        let mut menu = BoostMenuState::new(cfg, hw);
        menu.toggle_trainer();
        assert!(menu.open);
        assert_eq!(menu.submenu, SubmenuId::TrainerHome);
        assert!(menu.submenu.is_trainer());
        assert!(menu.submenu.is_root());
        assert!(!menu.items.is_empty());

        // Header tab hit-testing
        assert_eq!(
            menu.hit_test_mode_tabs(TAB_SWITCH_X + 10, TAB_SWITCH_Y + 10),
            Some(false)
        );
        assert_eq!(
            menu.hit_test_mode_tabs(TAB_SWITCH_X + TAB_BOOST_W + 10, TAB_SWITCH_Y + 10),
            Some(true)
        );

        // Switching to Boost tab returns to Main
        menu.switch_mode_tab(false);
        assert_eq!(menu.submenu, SubmenuId::Main);
        assert!(!menu.submenu.is_trainer());

        // Switching back to Trainer opens TrainerHome, entering Player opens TrainerPlayer
        menu.switch_mode_tab(true);
        assert_eq!(menu.submenu, SubmenuId::TrainerHome);
        menu.cursor = 0;
        let _ = menu.activate(0);
        assert_eq!(menu.submenu, SubmenuId::TrainerPlayer);
        assert!(!menu.submenu.is_root());
        menu.go_back();
        assert_eq!(menu.submenu, SubmenuId::TrainerHome);

        // Entering Play As Animals on TrainerHome opens TrainerAnimals cleanly
        let anim_idx = menu
            .items
            .iter()
            .position(|i| i.label == "Play As Animals")
            .expect("Play As Animals row on TrainerHome");
        menu.cursor = anim_idx;
        let _ = menu.activate(0);
        assert_eq!(menu.submenu, SubmenuId::TrainerAnimals);
        assert!(menu.items.iter().any(|i| i.label.contains("Restore Human")));
        assert!(menu.items.iter().any(|i| i.label.contains("Smooth Animal Controls")));
        assert!(menu.items.iter().any(|i| i.label.contains("Animal Jump [Space / X]")));
        menu.go_back();
        assert_eq!(menu.submenu, SubmenuId::TrainerHome);

        // Opening Weapons & Fun Guns -> row 0 opens Weapon Selector (Armory), go_back returns to TrainerWeapons
        let wep_idx = menu
            .items
            .iter()
            .position(|i| i.label == "Weapons & Fun Guns")
            .expect("Weapons & Fun Guns row on TrainerHome");
        menu.cursor = wep_idx;
        let _ = menu.activate(0);
        assert_eq!(menu.submenu, SubmenuId::TrainerWeapons);
        menu.cursor = 0;
        let _ = menu.activate(0);
        assert_eq!(menu.submenu, SubmenuId::TrainerWeaponArmory);
        assert!(menu.items.iter().any(|i| i.label == "Weapon Category"));
        menu.go_back();
        assert_eq!(menu.submenu, SubmenuId::TrainerWeapons);
    }

    #[test]
    fn vice_glass_dlss5_subtabs_sliders_and_preset_chip_work() {
        let hw = HardwareProfile::default();
        let cfg = BoostConfig::for_hardware(&hw);
        let mut menu = BoostMenuState::new(cfg, hw);
        menu.open = true;

        // Interactive top-right preset chip hit-test & quick cycle
        assert!(menu.hit_test_preset_chip(PRESET_CHIP_X + 12, PRESET_CHIP_Y + 8));
        let _ = menu.cycle_quick_preset();

        // Enter DLSS 5 Engine and verify 4 categorized sub-tabs eliminate 23-row flat scrolling
        menu.submenu = SubmenuId::Dlss5Engine;
        for tab in 0..DLSS5_SUBTABS.len() as u8 {
            menu.set_dlss5_tab(tab);
            assert_eq!(menu.dlss5_tab, tab);
            assert!(
                menu.items.len() <= 12,
                "tab {tab} should stay compact (got {} items)",
                menu.items.len()
            );
        }

        // Tab 0 (Neural Engine): verify Local Tone slider responds to set_slider_fraction
        menu.set_dlss5_tab(0);
        let tone_idx = menu
            .items
            .iter()
            .position(|it| it.action == ItemAction::CycleDlss5LocalTone)
            .expect("Local Tone slider row");
        assert!(matches!(menu.items[tone_idx].right, ItemRight::Slider { .. }));
        let _ = menu.set_slider_fraction(tone_idx, 0.5);
        assert_eq!(menu.cfg.dlss5_local_tone_pct, 75);
        let _ = menu.set_slider_fraction(tone_idx, 1.0);
        assert_eq!(menu.cfg.dlss5_local_tone_pct, 150);

        // Tab 1 (Boost & FG): verify Work Scale slider + DLSS 5 Frame Gen segmented selector
        menu.set_dlss5_tab(1);
        let scale_idx = menu
            .items
            .iter()
            .position(|it| it.action == ItemAction::CycleDlss5WorkScale)
            .expect("Work Scale slider row");
        let _ = menu.set_slider_fraction(scale_idx, 0.0);
        assert_eq!(menu.cfg.dlss5_work_scale_pct, 50);
        let fg_idx = menu
            .items
            .iter()
            .position(|it| it.action == ItemAction::CycleDlss5FgMult)
            .expect("DLSS 5 Frame Gen row");
        assert!(matches!(menu.items[fg_idx].right, ItemRight::Segmented { .. }));
    }

    #[test]
    fn dlss5_fg_warning_clears_when_f10_off_and_rtx30_shows_accurate_hardware_guidance() {
        use crate::config::DxgiGpuInfo;
        use crate::render::is_advisory_impact;

        // 1. Advisory classifier: positive tips & F10-OFF states MUST NOT trigger amber warning!
        assert!(!is_advisory_impact("Post-NR DLSS-G 2x-6x ready — Larp Frame Gen is OFF"));
        assert!(!is_advisory_impact("RTX 40/50 only — clean OFF on RTX 30/20 (pair NR with F10 FSR FG)"));
        assert!(!is_advisory_impact("Recommended ON — avoids double post-processing"));
        assert!(!is_advisory_impact("Writes options.ini without restarting now"));
        assert!(!is_advisory_impact("DDA 10-bit + 60 Cap + Faithful + Full 3x FG"));

        // Real conflicts / hardware requirements / action-needed advisories MUST trigger amber warning.
        assert!(is_advisory_impact("Conflict: turn Larp F10 Frame Gen OFF"));
        assert!(is_advisory_impact("Post-NR DLSS-G 2x-6x (turn F10 FG OFF before enabling)"));
        assert!(is_advisory_impact("Requires RTX 40/50 hardware — set Off on RTX 30/20 (use F10 FSR FG)"));
        assert!(is_advisory_impact("Win11 ACM active — Restart Larp (or disable ACM in Color Mgmt)"));

        // 2. RTX 3060 Ti (Ampere) with F10 FG OFF:
        //    - When DLSS 5 Frame Gen is Off -> ZERO amber advisory on DLSS 5 Frame Gen or Frame Gen Sync!
        //    - When DLSS 5 Frame Gen is 2x -> warns accurately about RTX 40/50 hardware, NEVER blames F10 FG!
        let mut hw30 = HardwareProfile::default();
        hw30.update_gpu_full(DxgiGpuInfo {
            name: "NVIDIA GeForce RTX 3060 Ti".into(),
            vendor_id: 0x10DE,
            device_id: 0x2489,
            vram_mb: 8192,
        });
        let mut cfg30 = BoostConfig::for_hardware(&hw30);
        cfg30.dlss5_fg_mult = 0;
        let mut menu30 = BoostMenuState::new(cfg30, hw30);
        menu30.submenu = SubmenuId::Dlss5Engine;
        menu30.set_dlss5_tab(1);
        let fg_row_off = menu30
            .items
            .iter()
            .find(|i| i.action == ItemAction::CycleDlss5FgMult)
            .expect("DLSS 5 Frame Gen row");
        assert!(
            !is_advisory_impact(fg_row_off.impact),
            "RTX 30 with DLSS 5 FG Off must not show warning: {}",
            fg_row_off.impact
        );
        let sync_row_off = menu30
            .items
            .iter()
            .find(|i| i.label == "Frame Gen Sync")
            .expect("Frame Gen Sync row");
        assert!(!is_advisory_impact(sync_row_off.impact));

        // Flipping DLSS 5 FG to 2x on RTX 30 warns about RTX 40/50 hardware (not "turn F10 FG OFF").
        menu30.cfg.dlss5_fg_mult = 2;
        menu30.rebuild_items();
        let fg_row_2x = menu30
            .items
            .iter()
            .find(|i| i.action == ItemAction::CycleDlss5FgMult)
            .expect("DLSS 5 Frame Gen row");
        assert!(is_advisory_impact(fg_row_2x.impact));
        assert!(fg_row_2x.impact.contains("Requires RTX 40/50"));
        assert!(!fg_row_2x.impact.contains("turn F10 FG OFF"));

        // Presets on RTX 30 auto-keep dlss5_fg_mult = 0 instead of forcing 3x DLSS-G.
        menu30.set_dlss5_tab(3);
        let preset_idx = menu30
            .items
            .iter()
            .position(|i| i.action == ItemAction::ApplyDlss5PostNrFg)
            .expect("Classic Smooth preset row");
        menu30.cursor = preset_idx;
        let _ = menu30.activate(0);
        assert_eq!(menu30.cfg.dlss5_fg_mult, 0);

        // 3. RTX 4090 (Ada) with F10 FG OFF and DLSS 5 FG 2x: NO false "turn F10 FG OFF" warning!
        let mut hw40 = HardwareProfile::default();
        hw40.update_gpu_full(DxgiGpuInfo {
            name: "NVIDIA GeForce RTX 4090".into(),
            vendor_id: 0x10DE,
            device_id: 0x2684,
            vram_mb: 24576,
        });
        let mut cfg40 = BoostConfig::for_hardware(&hw40);
        cfg40.dlss5_fg_mult = 2;
        let mut menu40 = BoostMenuState::new(cfg40, hw40);
        menu40.submenu = SubmenuId::Dlss5Engine;
        menu40.set_dlss5_tab(1);
        let fg_row_40 = menu40
            .items
            .iter()
            .find(|i| i.action == ItemAction::CycleDlss5FgMult)
            .expect("DLSS 5 Frame Gen row");
        assert!(
            !is_advisory_impact(fg_row_40.impact),
            "RTX 40 with F10 FG Off must show calm ready pill, got: {}",
            fg_row_40.impact
        );

        // 4. Series X Max RT profile enables Larp native 4x FG on RTX 50 Blackwell -> MUST auto-zero
        //    any saved DLSS 5 FG, lock CycleDlss5FgMult + DLSS 5 presets OFF, and expose 1-click unlock!
        let mut hw50 = HardwareProfile {
            display_w: 2560,
            display_h: 1440,
            display_hz: 165,
            ..HardwareProfile::default()
        };
        hw50.update_gpu_full(DxgiGpuInfo {
            name: "NVIDIA GeForce RTX 5060 Ti".into(),
            vendor_id: 0x10DE,
            device_id: 0x2D04,
            vram_mb: 16_384,
        });
        let mut cfg50 = BoostConfig::for_hardware(&hw50);
        cfg50.dlss5_fg_mult = 6; // stale 6x DLSS 5 FG from old INI
        cfg50.apply_preset(SmartPreset::MaxRtDlss5CitySafe, &hw50);
        assert_eq!(
            cfg50.dlss5_fg_mult, 0,
            "Series X Max RT (4x Larp FG) MUST zero out stale DLSS 5 FG!"
        );
        let mut menu50 = BoostMenuState::new(cfg50, hw50);
        menu50.submenu = SubmenuId::Dlss5Engine;
        menu50.set_dlss5_tab(1);
        let fg_idx50 = menu50
            .items
            .iter()
            .position(|i| i.action == ItemAction::CycleDlss5FgMult)
            .expect("DLSS 5 Frame Gen row");
        assert!(
            matches!(
                &menu50.items[fg_idx50].right,
                ItemRight::Segmented { text, index: 0, .. } if text.contains("LOCKED (F10 4x)")
            ),
            "Expected LOCKED (F10 4x), got {:?}",
            menu50.items[fg_idx50].right
        );
        assert!(
            menu50
                .items
                .iter()
                .any(|i| i.action == ItemAction::DisableLarpF10Fg),
            "Must offer 1-click Disable Larp F10 FG unlock button while locked"
        );
        // Attempting to cycle DLSS 5 FG while locked MUST keep dlss5_fg_mult == 0!
        menu50.cursor = fg_idx50;
        let _ = menu50.activate(1);
        assert_eq!(menu50.cfg.dlss5_fg_mult, 0);

        // Clicking a 1-click DLSS 5 preset while locked MUST keep dlss5_fg_mult == 0 (NR-Only)!
        menu50.set_dlss5_tab(3);
        let p_idx50 = menu50
            .items
            .iter()
            .position(|i| i.action == ItemAction::ApplyDlss5PostNrFg)
            .expect("Classic Smooth preset row");
        menu50.cursor = p_idx50;
        let _ = menu50.activate(0);
        assert_eq!(menu50.cfg.dlss5_fg_mult, 0);

        // Switching F10 target to KeepUserCurrent unlocks DLSS 5 FG, then cycling back to an
        // F10 FG target automatically locks DLSS 5 FG back to 0!
        menu50.cfg.f10_picture_target = crate::config::F10PictureTarget::KeepUserCurrent;
        menu50.cfg.dlss5_fg_mult = 4;
        menu50.cfg.sanitize_guardrails();
        assert_eq!(menu50.cfg.dlss5_fg_mult, 4);
        menu50.submenu = SubmenuId::Presets;
        menu50.rebuild_items();
        let f10_idx = menu50
            .items
            .iter()
            .position(|i| i.action == ItemAction::CycleF10PictureTarget)
            .expect("F10 Picture Target row");
        menu50.cursor = f10_idx;
        let _ = menu50.activate(1);
        assert!(menu50.cfg.f10_picture_target.enables_larp_fg());
        assert_eq!(menu50.cfg.dlss5_fg_mult, 0);

        // Live Larp F10 toggle OFF (`LARP_FRAME_GENERATION=off` / `settings.ini frame_generation = off`)
        // MUST immediately unlock DLSS 5 FG EVEN WHEN `f10_picture_target` is still Series X Max RT!
        menu50.cfg.apply_preset(SmartPreset::MaxRtDlss5CitySafe, &menu50.hw);
        unsafe {
            std::env::set_var("LARP_FRAME_GENERATION", "off");
        }
        injector::invalidate_fg_cache();
        menu50.submenu = SubmenuId::Dlss5Engine;
        menu50.set_dlss5_tab(1);
        let fg_idx_unlocked = menu50
            .items
            .iter()
            .position(|i| i.action == ItemAction::CycleDlss5FgMult)
            .expect("DLSS 5 FG row");
        assert!(
            matches!(
                &menu50.items[fg_idx_unlocked].right,
                ItemRight::Segmented { text, .. } if !text.contains("LOCKED")
            ),
            "Expected UNLOCKED when live Larp FG is off, got {:?}",
            menu50.items[fg_idx_unlocked].right
        );
        menu50.cursor = fg_idx_unlocked;
        let _ = menu50.activate(1);
        assert!(
            menu50.cfg.dlss5_fg_mult >= 2,
            "Cycling DLSS 5 FG after turning Larp FG OFF must unlock and enable DLSS 5 FG!"
        );
        unsafe {
            std::env::remove_var("LARP_FRAME_GENERATION");
        }
        injector::invalidate_fg_cache();
    }

    #[test]
    fn amd_radeon_hub_and_vendor_aware_menus_keep_nvidia_intact() {
        use crate::config::DxgiGpuInfo;

        // 1. AMD Radeon RX 9070 XT
        let mut hw_amd = HardwareProfile::default();
        hw_amd.update_gpu_full(DxgiGpuInfo {
            name: "AMD Radeon RX 9070 XT".into(),
            vendor_id: 0x1002,
            device_id: 0x7550,
            vram_mb: 16_384,
        });
        let cfg_amd = BoostConfig::for_hardware(&hw_amd);
        let mut menu_amd = BoostMenuState::new(cfg_amd, hw_amd);
        menu_amd.open = true;

        // Main menu displays AMD DLSS 5 & FSR 4.1 Hub entry
        assert!(
            menu_amd.items.iter().any(|i| i.label == "AMD DLSS 5 & FSR 4.1 Hub"),
            "Main menu on AMD must label hub AMD DLSS 5 & FSR 4.1 Hub"
        );

        // AMD Hub has 4 compact sub-tabs with zero NVIDIA-only knobs
        menu_amd.submenu = SubmenuId::Dlss5Engine;
        for tab in 0..AMD_HUB_SUBTABS.len() as u8 {
            menu_amd.set_dlss5_tab(tab);
            assert!(
                menu_amd.items.len() <= 12,
                "AMD hub tab {tab} exceeded 12 rows ({})",
                menu_amd.items.len()
            );
            assert!(
                !menu_amd.items.iter().any(|i| i.label.contains("RTX 40/30")),
                "AMD hub tab {tab} must not show NVIDIA Arch Spoof"
            );
        }
        menu_amd.set_dlss5_tab(0);
        assert!(menu_amd.items.iter().any(|i| i.label == "AMD DLSS 5 Backend"));
        assert!(menu_amd.items.iter().any(|i| i.label == "AMD FSR Runtime"));
        assert!(menu_amd.items.iter().any(|i| i.action == ItemAction::ApplyAmdNrSafeF10));
        assert!(menu_amd.items.iter().any(|i| i.action == ItemAction::OptimizeOptiScalerV10));
        assert!(menu_amd.items.iter().any(|i| i.action == ItemAction::OpenAmdnrPage));
        assert!(menu_amd.items.iter().any(|i| i.action == ItemAction::OpenAmdlss5Page));
        assert!(menu_amd.items.iter().any(|i| i.action == ItemAction::OpenNeuralHubPage));

        menu_amd.set_dlss5_tab(1);
        assert!(menu_amd.items.iter().any(|i| i.action == ItemAction::CycleUpscalerChoice));
        assert!(menu_amd.items.iter().any(|i| i.action == ItemAction::CycleFrameGeneratorChoice));
        assert!(menu_amd.items.iter().any(|i| i.action == ItemAction::CycleFsrFgVersion));
        assert!(menu_amd.items.iter().any(|i| i.action == ItemAction::ToggleFsrAutoExposure));
        assert!(menu_amd.items.iter().any(|i| i.action == ItemAction::ToggleAmdAntiLag2));

        // Visuals & Controls on AMD hides NVIDIA-only rows and exposes FSR controls
        menu_amd.submenu = SubmenuId::VisualsQol;
        menu_amd.rebuild_items();
        assert!(menu_amd.items.iter().any(|i| i.action == ItemAction::CycleUpscalerChoice));
        assert!(menu_amd.items.iter().any(|i| i.action == ItemAction::CycleFsrFgVersion));
        assert!(!menu_amd.items.iter().any(|i| i.action == ItemAction::CycleDlssPreset));
        assert!(!menu_amd.items.iter().any(|i| i.action == ItemAction::CycleShadowReplace));

        // Diagnostics on AMD shows AMD FSR & Neural and SDK link instead of NVIDIA Shader Heap
        menu_amd.submenu = SubmenuId::Diagnostics;
        menu_amd.rebuild_items();
        assert!(menu_amd.items.iter().any(|i| i.label == "AMD FSR & Neural"));
        assert!(menu_amd.items.iter().any(|i| i.action == ItemAction::OpenFsrSdkPage));
        assert!(!menu_amd.items.iter().any(|i| i.label == "NVIDIA Shader Heap"));

        // 2. NVIDIA RTX 5080 stays 100% intact
        let mut hw_nv = HardwareProfile::default();
        hw_nv.update_gpu_full(DxgiGpuInfo {
            name: "NVIDIA GeForce RTX 5080".into(),
            vendor_id: 0x10DE,
            device_id: 0x2C02,
            vram_mb: 16_384,
        });
        let cfg_nv = BoostConfig::for_hardware(&hw_nv);
        let mut menu_nv = BoostMenuState::new(cfg_nv, hw_nv);
        menu_nv.submenu = SubmenuId::VisualsQol;
        menu_nv.rebuild_items();
        assert!(menu_nv.items.iter().any(|i| i.action == ItemAction::CycleDlssPreset));
        assert!(menu_nv.items.iter().any(|i| i.action == ItemAction::CycleShadowReplace));

        menu_nv.submenu = SubmenuId::Diagnostics;
        menu_nv.rebuild_items();
        assert!(menu_nv.items.iter().any(|i| i.label == "NVIDIA Shader Heap"));
    }

    #[test]
    fn dlss5_presets_preserve_work_scale_and_expose_nr_passes_and_low_vram() {
        use crate::config::DxgiGpuInfo;

        let mut hw5060 = HardwareProfile::default();
        hw5060.update_gpu_full(DxgiGpuInfo {
            name: "NVIDIA GeForce RTX 5060 Ti".into(),
            vendor_id: 0x10DE,
            device_id: 0x2D04,
            vram_mb: 16_050,
        });
        let mut cfg = BoostConfig::for_hardware(&hw5060);
        // Hardware default calibrates 16 GB to 60% Work Scale + Natural profile + 1x NR pass.
        assert_eq!(cfg.dlss5_work_scale_pct, 60);
        assert_eq!(cfg.dlss5_profile, crate::config::Dlss5Profile::Natural);
        assert_eq!(cfg.dlss5_style, crate::config::Dlss5Style::Natural);
        assert_eq!(cfg.dlss5_nr_passes, 1);

        cfg.dlss5_work_scale_pct = 55;
        let mut menu = BoostMenuState::new(cfg, hw5060);
        menu.open = true;
        menu.submenu = SubmenuId::Dlss5Engine;
        menu.set_dlss5_tab(3);
        assert!(menu.items.len() <= 12, "Tab 3 must stay compact");

        // Quick-pick presets must NOT clobber user's chosen Work Scale back to 75%.
        for action in [
            ItemAction::ApplyDlss5PostNrFg,
            ItemAction::ApplyDlss5Balanced,
            ItemAction::ApplyDlss5MaxFps,
            ItemAction::ApplyDlss5CinemaHdr,
            ItemAction::ApplyDlss5CascadeBalanced,
        ] {
            let idx = menu
                .items
                .iter()
                .position(|i| i.action == action)
                .expect("quick-pick preset row");
            menu.cursor = idx;
            let _ = menu.activate(0);
            assert_eq!(
                menu.cfg.dlss5_work_scale_pct, 55,
                "{action:?} must preserve user dlss5_work_scale_pct"
            );
        }

        // Reset scale to 85% and test Low VRAM (16 GB Safe) preset on Tab 3.
        menu.cfg.dlss5_work_scale_pct = 85;
        let low_idx = menu
            .items
            .iter()
            .position(|i| i.action == ItemAction::ApplyDlss5LowVramSafe)
            .expect("Low VRAM (16 GB Safe) button");
        menu.cursor = low_idx;
        let _ = menu.activate(0);
        assert!(menu.cfg.dlss5_enabled);
        assert_eq!(menu.cfg.dlss5_work_scale_pct, 55);
        assert_eq!(menu.cfg.dlss5_nr_interval, 2);
        assert_eq!(menu.cfg.dlss5_nr_passes, 1);
        assert!(!menu.cfg.dlss5_stabilizer);
        assert_eq!(menu.cfg.dlss5_fg_mult, 0);
        assert!(!menu.cfg.dlss5_pause_clarity);
        assert!(!menu.cfg.vodka_ray_reconstruction);
        assert!(!menu.cfg.vodka_async_compute);

        // Tab 0 exposes NR Passes (1x -> 2x -> 3x -> 1x) and stays <= 12 rows.
        menu.set_dlss5_tab(0);
        assert!(menu.items.len() <= 12, "Tab 0 must stay compact");
        let pass_idx = menu
            .items
            .iter()
            .position(|i| i.action == ItemAction::CycleDlss5NrPasses)
            .expect("NR Passes row on Tab 0");
        menu.cursor = pass_idx;
        let _ = menu.activate(1);
        assert_eq!(menu.cfg.dlss5_nr_passes, 2);
        let _ = menu.activate(1);
        assert_eq!(menu.cfg.dlss5_nr_passes, 3);
        let _ = menu.activate(1);
        assert_eq!(menu.cfg.dlss5_nr_passes, 1);

        // NR Model Preset cycles Auto -> Preset A -> Preset B on Tab 0.
        let preset_idx = menu
            .items
            .iter()
            .position(|i| i.action == ItemAction::CycleDlss5NrPreset)
            .expect("NR Model Preset row on Tab 0");
        menu.cursor = preset_idx;
        let _ = menu.activate(1);
        assert_eq!(menu.cfg.dlss5_nr_preset, crate::config::Dlss5NrPreset::OriginalA);
        let _ = menu.activate(1);
        assert_eq!(menu.cfg.dlss5_nr_preset, crate::config::Dlss5NrPreset::OptimizedB);
        let _ = menu.activate(1);
        assert_eq!(menu.cfg.dlss5_nr_preset, crate::config::Dlss5NrPreset::Auto);

        // Tab 1 exposes Transfer Strength (>100% Overdrive) & Colour Strength and stays <= 12 rows.
        menu.set_dlss5_tab(1);
        assert!(menu.items.len() <= 12, "Tab 1 must stay compact ({})", menu.items.len());
        let xform_idx = menu
            .items
            .iter()
            .position(|i| i.action == ItemAction::CycleDlss5TransferStrength)
            .expect("Transfer Strength row on Tab 1");
        menu.cursor = xform_idx;
        let _ = menu.activate(1);
        assert_eq!(menu.cfg.dlss5_transfer_strength_pct, 115);

        // Tab 2 exposes Skin Protection, PreSR Spatial Comp, Phase Profiler & 5 LENS sliders (<= 12 rows).
        menu.set_dlss5_tab(2);
        assert!(menu.items.len() <= 12, "Tab 2 must stay compact ({})", menu.items.len());
        assert!(menu.items.iter().any(|i| i.action == ItemAction::ToggleDlss5SkinProtection));
        assert!(menu.items.iter().any(|i| i.action == ItemAction::ToggleDlss5PresrSpatialComp));
        assert!(menu.items.iter().any(|i| i.action == ItemAction::ToggleDlss5PhaseProfiler));
        assert!(menu.items.iter().any(|i| i.action == ItemAction::ToggleDlss5GpuWaitCapture));
        let stab_idx = menu
            .items
            .iter()
            .position(|i| i.action == ItemAction::CycleDlss5StabStrength)
            .expect("Stabilizer Strength slider on Tab 2");
        let _ = menu.set_slider_fraction(stab_idx, 0.50);
        assert_eq!(menu.cfg.dlss5_stab_strength_pct, 50);

        menu.set_dlss5_tab(1);
        assert!(menu.items.len() <= 12, "Tab 1 must stay compact ({})", menu.items.len());
        assert!(menu.items.iter().any(|i| i.action == ItemAction::ToggleDlss5FgUiProtect));
        menu.set_dlss5_tab(2);
        let exp_idx = menu
            .items
            .iter()
            .position(|i| i.action == ItemAction::CycleDlss5LensExposure)
            .expect("Lens Exposure slider on Tab 2");
        let _ = menu.set_slider_fraction(exp_idx, 0.75);
        assert!((menu.cfg.dlss5_lens_exposure - 0.25).abs() < 0.01);
        let sat_idx = menu
            .items
            .iter()
            .position(|i| i.action == ItemAction::CycleDlss5LensSaturation)
            .expect("Lens Saturation slider on Tab 2");
        let _ = menu.set_slider_fraction(sat_idx, 1.0);
        assert!((menu.cfg.dlss5_lens_saturation - 1.50).abs() < 0.01);

        // Tab 3 Cascade Balanced sets 2x Cascade + damped 0.55 structure cleanly.
        menu.set_dlss5_tab(3);
        let cb_idx = menu
            .items
            .iter()
            .position(|i| i.action == ItemAction::ApplyDlss5CascadeBalanced)
            .expect("Cascade Balanced button on Tab 3");
        menu.cursor = cb_idx;
        let _ = menu.activate(0);
        assert_eq!(menu.cfg.dlss5_profile, crate::config::Dlss5Profile::CascadeBalanced);
        assert_eq!(menu.cfg.dlss5_nr_passes, 2);
        assert_eq!(menu.cfg.dlss5_local_structure_pct, 55);

        // 12 GB GPU locks NR Passes to 1x and defaults to 55% Work Scale.
        let mut hw12 = HardwareProfile::default();
        hw12.update_gpu_full(DxgiGpuInfo {
            name: "NVIDIA GeForce RTX 4070".into(),
            vendor_id: 0x10DE,
            device_id: 0x2786,
            vram_mb: 12_288,
        });
        let cfg12 = BoostConfig::for_hardware(&hw12);
        assert_eq!(cfg12.dlss5_work_scale_pct, 55);
        let mut menu12 = BoostMenuState::new(cfg12, hw12);
        menu12.open = true;
        menu12.submenu = SubmenuId::Dlss5Engine;
        menu12.rebuild_items();
        menu12.set_dlss5_tab(0);
        let pass12 = menu12
            .items
            .iter()
            .position(|i| i.action == ItemAction::CycleDlss5NrPasses)
            .unwrap();
        menu12.cursor = pass12;
        let _ = menu12.activate(1);
        assert_eq!(menu12.cfg.dlss5_nr_passes, 1);
    }

    #[test]
    fn goofy_and_shady_hub_navigation_and_submenus_stay_compact() {
        let assets_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("assets")
            .join("trainer");
        let _ = m0_trainer_engine::names::reload(&assets_dir);

        let hw = HardwareProfile::default();
        let cfg = BoostConfig::for_hardware(&hw);
        let mut menu = BoostMenuState::new(cfg, hw);
        menu.open = true;
        menu.submenu = SubmenuId::TrainerHome;
        menu.rebuild_items();

        // 1. Goofy & Shady Mods hub entry exists on TrainerHome.
        let hub_pos = menu
            .items
            .iter()
            .position(|it| it.action == ItemAction::OpenSubmenu(SubmenuId::TrainerGoofyHub))
            .expect("TrainerHome must contain Goofy & Shady Mods entry");
        menu.cursor = hub_pos;
        let _ = menu.activate(0);
        assert_eq!(menu.submenu, SubmenuId::TrainerGoofyHub);
        assert!(menu.submenu.is_trainer());
        assert!(
            menu.items.len() >= 10 && menu.items.len() <= 16,
            "TrainerGoofyHub should be compact (10..=16 rows), got {}",
            menu.items.len()
        );

        // 2. Enter all 6 pillar submenus, assert non-empty compact structure + clean go_back()!
        let pillars = [
            SubmenuId::TrainerChaosRoulette,
            SubmenuId::TrainerFloridaMan,
            SubmenuId::TrainerCursedRides,
            SubmenuId::TrainerBlackMarket,
            SubmenuId::TrainerFlashmobArsenal,
            SubmenuId::TrainerDisasters,
        ];
        for pillar in pillars {
            assert!(pillar.is_trainer());
            let idx = menu
                .items
                .iter()
                .position(|it| it.action == ItemAction::OpenSubmenu(pillar))
                .unwrap_or_else(|| panic!("Goofy Hub missing pillar {pillar:?}"));
            menu.cursor = idx;
            let _ = menu.activate(0);
            assert_eq!(menu.submenu, pillar);
            assert!(
                menu.items.len() >= 8 && menu.items.len() <= 28,
                "pillar {pillar:?} should stay scannable (8..=28 rows), got {}",
                menu.items.len()
            );
            // Turkish & Simplified Chinese titles & breadcrumbs must never be empty!
            assert!(!crate::i18n::submenu_title(pillar, crate::config::Language::Turkish).is_empty());
            assert!(
                !crate::i18n::submenu_breadcrumb(pillar, crate::config::Language::Turkish)
                    .is_empty()
            );
            assert!(!crate::i18n::submenu_title(pillar, crate::config::Language::Chinese).is_empty());
            assert!(
                !crate::i18n::submenu_breadcrumb(pillar, crate::config::Language::Chinese)
                    .is_empty()
            );

            menu.go_back();
            assert_eq!(menu.submenu, SubmenuId::TrainerGoofyHub);
        }

        // 3. Back from TrainerGoofyHub returns cleanly to TrainerHome.
        menu.go_back();
        assert_eq!(menu.submenu, SubmenuId::TrainerHome);
    }

    #[test]
    fn wardrobe_and_body_studio_navigation_filters_and_pagination_work() {
        let assets_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("assets")
            .join("trainer");
        let loaded = m0_trainer_engine::names::reload(&assets_dir);
        assert!(loaded > 1000, "expected full names.json, got {loaded}");

        let hw = HardwareProfile::default();
        let cfg = BoostConfig::for_hardware(&hw);
        let mut menu = BoostMenuState::new(cfg, hw);
        menu.open = true;
        menu.submenu = SubmenuId::TrainerHome;
        menu.rebuild_items();

        // 1. Enter Wardrobe & Body Studio from TrainerHome.
        let hub_pos = menu
            .items
            .iter()
            .position(|it| it.action == ItemAction::OpenSubmenu(SubmenuId::TrainerWardrobeHub))
            .expect("TrainerHome must contain Wardrobe & Body Studio");
        menu.cursor = hub_pos;
        let _ = menu.activate(0);
        assert_eq!(menu.submenu, SubmenuId::TrainerWardrobeHub);
        assert!(menu.submenu.is_trainer());

        // 2. Visit all 10 segregated studio submenus and verify catalogs + previews + Turkish i18n.
        let studios = [
            SubmenuId::TrainerClothingTops,
            SubmenuId::TrainerClothingBottoms,
            SubmenuId::TrainerClothingHeadwear,
            SubmenuId::TrainerClothingFootwear,
            SubmenuId::TrainerClothingBrowser,
            SubmenuId::TrainerOutfitsManager,
            SubmenuId::TrainerGroomingStudio,
            SubmenuId::TrainerTattooStudio,
            SubmenuId::TrainerBodyStudio,
            SubmenuId::TrainerEquippedParts,
        ];
        for studio in studios {
            assert!(studio.is_trainer());
            let idx = menu
                .items
                .iter()
                .position(|it| it.action == ItemAction::OpenSubmenu(studio))
                .unwrap_or_else(|| panic!("Wardrobe Hub missing {studio:?}"));
            menu.cursor = idx;
            let _ = menu.activate(0);
            assert_eq!(menu.submenu, studio);
            assert!(!menu.items.is_empty());
            assert!(!crate::i18n::submenu_title(studio, crate::config::Language::Turkish).is_empty());
            assert!(
                !crate::i18n::submenu_breadcrumb(studio, crate::config::Language::Turkish)
                    .is_empty()
            );
            assert!(!crate::i18n::submenu_title(studio, crate::config::Language::Chinese).is_empty());
            assert!(
                !crate::i18n::submenu_breadcrumb(studio, crate::config::Language::Chinese)
                    .is_empty()
            );

            // Verify Studio Preview Card + Live 3D Hover Preview Target work on every preview browser!
            if studio.is_wardrobe_preview_submenu() {
                if let Some(first_item_idx) = menu.items.iter().position(|it| {
                    matches!(
                        it.action,
                        ItemAction::Trainer(
                            crate::trainer_ui::TrainerAction::EquipWardrobePart(_, _)
                                | crate::trainer_ui::TrainerAction::ApplyNamedOutfit(_)
                        )
                    )
                }) {
                    menu.cursor = first_item_idx;
                    let target = menu.selected_wardrobe_preview_target();
                    assert!(!target.is_none(), "{studio:?} must emit live 3D preview target");
                    let card = menu
                        .selected_wardrobe_card()
                        .unwrap_or_else(|| panic!("{studio:?} must emit Studio Preview Card"));
                    assert!(!card.dept_label.is_empty());
                    assert!(!card.rig_badge.is_empty());
                }
            }

            // Verify Headwear department separates Beanies/Caps/Shades cleanly & filters styles!
            if studio == SubmenuId::TrainerClothingHeadwear {
                let slot_idx = menu
                    .items
                    .iter()
                    .position(|it| {
                        it.action
                            == ItemAction::Trainer(
                                crate::trainer_ui::TrainerAction::CycleDeptSlot(2),
                            )
                    })
                    .expect("Headwear slot cycler missing");
                menu.cursor = slot_idx;
                let _ = menu.activate(1); // Hats & Headwear
                assert_eq!(menu.trainer.headwear_slot_idx, 1);
                let style_idx = menu
                    .items
                    .iter()
                    .position(|it| {
                        it.action
                            == ItemAction::Trainer(
                                crate::trainer_ui::TrainerAction::CycleDeptStyle(2),
                            )
                    })
                    .expect("Headwear style sub-filter missing");
                menu.cursor = style_idx;
                let _ = menu.activate(1);
                assert_eq!(menu.trainer.headwear_style_idx, 1);
            }

            // Verify Tattoo Studio major body area segregation!
            if studio == SubmenuId::TrainerTattooStudio {
                let area_idx = menu
                    .items
                    .iter()
                    .position(|it| {
                        it.action
                            == ItemAction::Trainer(
                                crate::trainer_ui::TrainerAction::CycleTattooArea,
                            )
                    })
                    .expect("Tattoo Major Body Area cycler missing");
                menu.cursor = area_idx;
                let _ = menu.activate(1); // Arms & Hands
                assert_eq!(menu.trainer.tattoo_area_idx, 1);
            }

            // Verify Body Studio has all 27 granular morph sliders and mouse-drag slider updates!
            if studio == SubmenuId::TrainerBodyStudio {
                let morph_rows = menu
                    .items
                    .iter()
                    .filter(|it| {
                        matches!(
                            it.action,
                            ItemAction::Trainer(crate::trainer_ui::TrainerAction::AdjustBodyMorph(_))
                        )
                    })
                    .count();
                assert_eq!(morph_rows, 27, "expected all 27 granular body morph sliders");

                let fat_idx = menu
                    .items
                    .iter()
                    .position(|it| {
                        it.action
                            == ItemAction::Trainer(crate::trainer_ui::TrainerAction::AdjustBodyFat)
                    })
                    .expect("Body Fat slider missing");
                let _ = menu.set_slider_fraction(fat_idx, 0.75);
                assert!(menu.trainer.body_fat > 1.0, "dragging Body Fat slider must update state");

                let h_idx = menu
                    .items
                    .iter()
                    .position(|it| {
                        it.action
                            == ItemAction::Trainer(
                                crate::trainer_ui::TrainerAction::AdjustBodyHeightCm,
                            )
                    })
                    .expect("Height slider missing");
                let _ = menu.set_slider_fraction(h_idx, 1.0);
                assert_eq!(menu.trainer.body_height_cm, 230);
            }

            // Verify Clothing Studio paginates cleanly across 9,987 items (<= 30 rows per page).
            if studio == SubmenuId::TrainerClothingBrowser {
                assert!(
                    menu.items.len() <= 30,
                    "Clothing browser page should stay compact, got {}",
                    menu.items.len()
                );
                let page_idx = menu
                    .items
                    .iter()
                    .position(|it| {
                        it.action
                            == ItemAction::Trainer(
                                crate::trainer_ui::TrainerAction::CycleClothingPage,
                            )
                    })
                    .expect("Clothing pagination row missing");
                menu.cursor = page_idx;
                let _ = menu.activate(1);
                assert_eq!(menu.trainer.clothing_page, 1);
            }

            menu.go_back();
            assert_eq!(menu.submenu, SubmenuId::TrainerWardrobeHub);
        }

        menu.go_back();
        assert_eq!(menu.submenu, SubmenuId::TrainerHome);

        // Verify direct Hair & Barber Salon shortcut on TrainerHome + Cross-Rig toggle in salon.
        let salon_idx = menu
            .items
            .iter()
            .position(|it| it.action == ItemAction::OpenSubmenu(SubmenuId::TrainerGroomingStudio))
            .expect("TrainerHome must expose Hair & Barber Salon shortcut");
        menu.cursor = salon_idx;
        let _ = menu.activate(0);
        assert_eq!(menu.submenu, SubmenuId::TrainerGroomingStudio);
        assert!(menu.trainer.grooming_all_rigs);
        assert!(m0_trainer_engine::hook::grooming_allow_cross_rig());

        let toggle_idx = menu
            .items
            .iter()
            .position(|it| {
                it.action
                    == ItemAction::Trainer(crate::trainer_ui::TrainerAction::ToggleGroomingAllRigs)
            })
            .expect("TrainerGroomingStudio must expose ToggleGroomingAllRigs");
        menu.cursor = toggle_idx;
        let _ = menu.activate(0);
        assert!(!menu.trainer.grooming_all_rigs);
        assert!(!m0_trainer_engine::hook::grooming_allow_cross_rig());
        let _ = menu.activate(0);
        assert!(menu.trainer.grooming_all_rigs);
        assert!(m0_trainer_engine::hook::grooming_allow_cross_rig());
        if let Some(first_hair) = menu.items.iter().position(|it| {
            matches!(
                it.action,
                ItemAction::Trainer(crate::trainer_ui::TrainerAction::EquipWardrobePart(_, false))
            )
        }) {
            menu.cursor = first_hair;
            assert!(!menu.selected_wardrobe_preview_target().is_none());
        }
    }

    #[test]
    fn wardrobe_strict_rig_segregation_and_style_extractor() {
        let _ = m0_trainer_engine::names::reload(std::path::Path::new("assets/trainer"));
        assert_eq!(
            crate::trainer_ui::extract_wardrobe_style("Black Beanie Hat #01"),
            "Beanie Hat"
        );
        assert_eq!(
            crate::trainer_ui::extract_wardrobe_style("Dark Blue Pullover Hoodie #04"),
            "Pullover Hoodie"
        );
        assert_eq!(
            crate::trainer_ui::extract_wardrobe_style("Bikini Bra #03"),
            "Bikini Bra"
        );

        // Female+Unisex filter (Lucia Strict Active Rig) must NEVER contain Male-only items!
        let f_items = m0_trainer_engine::names::wardrobe_items_filtered("f+u", false);
        assert!(!f_items.is_empty());
        assert!(
            f_items.iter().all(|it| it.gender != "M"),
            "Female+Unisex catalog must never leak Male items onto Lucia"
        );

        // Male+Unisex filter (Jason Strict Active Rig) must NEVER contain Female-only items!
        let m_items = m0_trainer_engine::names::wardrobe_items_filtered("m+u", false);
        assert!(!m_items.is_empty());
        assert!(
            m_items.iter().all(|it| it.gender != "F"),
            "Male+Unisex catalog must never leak Female items onto Jason"
        );

        // Tattoo major area mapping covers all 5 anatomical groups cleanly.
        assert_eq!(crate::trainer_ui::tattoo_zone_major_area("Left Arm & Hand"), 1);
        assert_eq!(crate::trainer_ui::tattoo_zone_major_area("Chest & Collar"), 2);
        assert_eq!(crate::trainer_ui::tattoo_zone_major_area("Back"), 2);
        assert_eq!(crate::trainer_ui::tattoo_zone_major_area("Right Leg & Ankle"), 3);
        assert_eq!(crate::trainer_ui::tattoo_zone_major_area("Head & Face"), 4);
        assert_eq!(crate::trainer_ui::tattoo_zone_major_area("Neck"), 4);
        assert_eq!(crate::trainer_ui::tattoo_zone_major_area("Misc"), 5);
    }

    #[test]
    fn protag_swap_alpha20_segregated_roster_navigation() {
        let hw = HardwareProfile::default();
        let cfg = BoostConfig::for_hardware(&hw);
        let mut menu = BoostMenuState::new(cfg, hw);
        menu.open = true;
        menu.submenu = SubmenuId::TrainerHome;
        menu.rebuild_items();
        assert_eq!(menu.submenu, SubmenuId::TrainerHome);

        // 1. Open Protagonist Swap submenu from TrainerHome.
        let pswap_pos = menu
            .items
            .iter()
            .position(|it| it.action == ItemAction::OpenSubmenu(SubmenuId::TrainerProtagSwap))
            .expect("TrainerHome must contain Protagonist Swap entry");
        menu.cursor = pswap_pos;
        let _ = menu.activate(0);
        assert_eq!(menu.submenu, SubmenuId::TrainerProtagSwap);

        // 2. Open the 312+ Story Roster picker for Jason directly.
        let jason_roster_pos = menu
            .items
            .iter()
            .position(|it| {
                it.action == ItemAction::Trainer(crate::trainer_ui::TrainerAction::OpenProtagRoster(1))
            })
            .expect("TrainerProtagSwap must contain Jason Story Roster button");
        menu.cursor = jason_roster_pos;
        let _ = menu.activate(0);
        assert_eq!(menu.submenu, SubmenuId::TrainerProtagRoster);
        assert_eq!(menu.trainer.protag_roster_lead, 1);
        assert!(!crate::i18n::submenu_title(
            SubmenuId::TrainerProtagRoster,
            crate::config::Language::Turkish
        )
        .is_empty());
        assert!(!crate::i18n::submenu_breadcrumb(
            SubmenuId::TrainerProtagRoster,
            crate::config::Language::Turkish
        )
        .is_empty());

        // 3. Cycle through all 6 segregated roster groups and verify pagination stays compact.
        let grp_pos = menu
            .items
            .iter()
            .position(|it| {
                it.action
                    == ItemAction::Trainer(crate::trainer_ui::TrainerAction::CycleProtagRosterGroup)
            })
            .expect("Roster Group stepper missing");
        for expected_grp in 1..crate::trainer_ui::PROTAG_ROSTER_GROUPS.len() {
            menu.cursor = grp_pos;
            let _ = menu.activate(1);
            assert_eq!(menu.trainer.protag_roster_group, expected_grp);
            assert!(
                menu.items.len() <= 24,
                "Roster page should stay compact (<= 24 rows), got {}",
                menu.items.len()
            );
        }

        // 4. On "All 312+ Characters" (group 5), page forward cleanly.
        let page_pos = menu
            .items
            .iter()
            .position(|it| {
                it.action
                    == ItemAction::Trainer(crate::trainer_ui::TrainerAction::CycleProtagRosterPage)
            })
            .expect("Roster Page stepper missing");
        menu.cursor = page_pos;
        let _ = menu.activate(1);
        assert_eq!(menu.trainer.protag_roster_page, 1);

        // 5. Back returns cleanly to TrainerProtagSwap -> TrainerHome.
        menu.go_back();
        assert_eq!(menu.submenu, SubmenuId::TrainerProtagSwap);
        menu.go_back();
        assert_eq!(menu.submenu, SubmenuId::TrainerHome);
    }

    static GLOBAL_TRAINER_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[test]
    fn burka_hijab_mode_toggles_cycles_and_mutually_excludes_nudist_city() {
        let _guard = GLOBAL_TRAINER_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        use m0_trainer_engine as eng;
        use m0_trainer_engine::hook;
        use m0_trainer_engine::wardrobe;

        // Ensure a clean starting baseline for Chase & Lioness and Nudist loops.
        eng::set_loop_ex(hook::LOOP_EX_BURKA_MODE, false);
        eng::set_loop_ex(hook::LOOP_EX_STRIP_WORLD_NPCS, false);
        hook::set_burka_mode_style(wardrobe::FURSUIT_STYLE_MIX);
        hook::set_burka_mode_scope(wardrobe::FURSUIT_SCOPE_ALL_FEMALES);

        let hw = HardwareProfile::default();
        let cfg = BoostConfig::for_hardware(&hw);
        let mut menu = BoostMenuState::new(cfg, hw);
        menu.open = true;

        // 1. Verify Wardrobe Hub exposes Burka / Hijab Mode controls on Fursuit Mod tab.
        menu.submenu = SubmenuId::TrainerWardrobeHub;
        menu.set_active_subtab(3);
        menu.rebuild_items();
        let toggle_pos = menu
            .items
            .iter()
            .position(|it| it.action == ItemAction::Trainer(crate::trainer_ui::TrainerAction::ToggleBurkaMode))
            .expect("TrainerWardrobeHub must expose ToggleBurkaMode");
        let style_pos = menu
            .items
            .iter()
            .position(|it| it.action == ItemAction::Trainer(crate::trainer_ui::TrainerAction::CycleBurkaStyle))
            .expect("TrainerWardrobeHub must expose CycleBurkaStyle");
        let scope_pos = menu
            .items
            .iter()
            .position(|it| it.action == ItemAction::Trainer(crate::trainer_ui::TrainerAction::CycleBurkaScope))
            .expect("TrainerWardrobeHub must expose CycleBurkaScope");
        assert!(
            menu.items.iter().any(|it| {
                it.action == ItemAction::Trainer(crate::trainer_ui::TrainerAction::ApplyBurkaPlayerNow)
            }),
            "TrainerWardrobeHub must expose ApplyBurkaPlayerNow"
        );
        assert!(
            menu.items.iter().any(|it| {
                it.action == ItemAction::Trainer(crate::trainer_ui::TrainerAction::ApplyBurkaNearbyNow)
            }),
            "TrainerWardrobeHub must expose ApplyBurkaNearbyNow"
        );

        // 2. Toggle Burka Mode ON while Nudist City is ON -> Nudist City must auto-disable!
        eng::set_loop_ex(hook::LOOP_EX_STRIP_WORLD_NPCS, true);
        menu.cursor = toggle_pos;
        let _ = menu.activate(0);
        assert!(eng::is_loop_ex(hook::LOOP_EX_BURKA_MODE));
        assert!(
            !eng::is_loop_ex(hook::LOOP_EX_STRIP_WORLD_NPCS),
            "Enabling Burka Mode must auto-disable Nudist City"
        );

        // 3. Cycle through all 3 Chase & Lioness styles and wrap cleanly (0 -> 1 -> 2 -> 0).
        for expected in [1u8, 2, 0] {
            menu.cursor = style_pos;
            let _ = menu.activate(1);
            assert_eq!(hook::burka_mode_style(), expected);
        }

        // 4. Cycle through all 4 scopes and wrap cleanly (0 -> 1 -> 2 -> 3 -> 0).
        for expected in [1u8, 2, 3, 0] {
            menu.cursor = scope_pos;
            let _ = menu.activate(1);
            assert_eq!(hook::burka_mode_scope(), expected);
        }

        // 5. Switch to Florida Man / Chaos Crowd submenu and enable Nudist City -> Burka Mode must auto-disable!
        menu.submenu = SubmenuId::TrainerFloridaMan;
        menu.rebuild_items();
        assert!(
            menu.items.iter().any(|it| {
                it.action == ItemAction::Trainer(crate::trainer_ui::TrainerAction::ToggleBurkaMode)
            }),
            "TrainerFloridaMan must also expose ToggleBurkaMode"
        );
        let nudist_pos = menu
            .items
            .iter()
            .position(|it| it.action == ItemAction::Trainer(crate::trainer_ui::TrainerAction::ToggleNudistCity))
            .expect("TrainerFloridaMan must expose ToggleNudistCity");
        menu.cursor = nudist_pos;
        let _ = menu.activate(0);
        assert!(eng::is_loop_ex(hook::LOOP_EX_STRIP_WORLD_NPCS));
        assert!(
            !eng::is_loop_ex(hook::LOOP_EX_BURKA_MODE),
            "Enabling Nudist City must auto-disable Burka Mode"
        );

        // Cleanly restore static flags so other tests see untouched defaults.
        eng::set_loop_ex(hook::LOOP_EX_BURKA_MODE, false);
        eng::set_loop_ex(hook::LOOP_EX_STRIP_WORLD_NPCS, false);
        hook::set_burka_mode_style(wardrobe::FURSUIT_STYLE_MIX);
        hook::set_burka_mode_scope(wardrobe::FURSUIT_SCOPE_ALL_FEMALES);
    }

    #[test]
    fn wardrobe_live_preview_enabled_by_default_and_toggles_cleanly() {
        let _ = m0_trainer_engine::names::reload(std::path::Path::new("assets/trainer"));
        let hw = HardwareProfile::default();
        let cfg = BoostConfig::for_hardware(&hw);
        let mut menu = BoostMenuState::new(cfg, hw);
        menu.open = true;

        // Default is live 3D on-ped hover try-on preview ON!
        assert!(
            menu.trainer.wardrobe_live_preview,
            "wardrobe_live_preview must default to true (live 3D try-on on hover)"
        );

        menu.submenu = SubmenuId::TrainerClothingTops;
        menu.rebuild_items();
        let item_idx = menu
            .items
            .iter()
            .position(|it| {
                matches!(
                    it.action,
                    ItemAction::Trainer(crate::trainer_ui::TrainerAction::EquipWardrobePart(_, false))
                )
            })
            .expect("Tops department must list wearable items");

        // Hovering an item sets wardrobe_preview_target AND renders the right-hand Studio card
        // with live preview active.
        menu.cursor = item_idx;
        menu.sync_vehicle_preview();
        assert!(
            !menu.wardrobe_preview_target.is_none(),
            "hovering a wardrobe item with default settings must activate live 3D try-on preview"
        );
        let card = menu
            .selected_wardrobe_card()
            .expect("2D Studio swatch card must render on hover");
        assert_ne!(card.live_preview_state, 0);

        // Clicking the garment name (left side) must return delta=0 (equip default colorway),
        // while clicking the right-hand arrows returns -1 / +1!
        assert_eq!(menu.hit_test_value_click_delta(MENU_X + 60, item_idx), 0);
        let right_edge = MENU_X + MENU_W - 16;
        assert_eq!(menu.hit_test_value_click_delta(right_edge - 150, item_idx), -1);
        assert_eq!(menu.hit_test_value_click_delta(right_edge - 20, item_idx), 1);

        // Toggling live preview OFF clears preview targets while keeping the 2D Studio card.
        menu.trainer.wardrobe_live_preview = false;
        menu.sync_vehicle_preview();
        assert!(menu.wardrobe_preview_target.is_none());
        let card_off = menu
            .selected_wardrobe_card()
            .expect("2D Studio swatch card must still render when live preview is off");
        assert_eq!(card_off.live_preview_state, 0);
    }

    #[test]
    fn trainer_presets_submenu_capture_and_apply_roundtrip() {
        let _guard = GLOBAL_TRAINER_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        use m0_trainer_engine as eng;
        use m0_trainer_engine::hook;

        let hw = HardwareProfile::default();
        let cfg = BoostConfig::for_hardware(&hw);
        let mut menu = BoostMenuState::new(cfg, hw);
        menu.open = true;
        menu.submenu = SubmenuId::TrainerHome;
        menu.rebuild_items();

        // TrainerHome must expose Trainer Presets & Auto-Load prominently!
        let pr_idx = menu
            .items
            .iter()
            .position(|it| it.action == ItemAction::OpenSubmenu(SubmenuId::TrainerPresets))
            .expect("TrainerHome must include Trainer Presets & Auto-Load");
        menu.cursor = pr_idx;
        let _ = menu.activate(0);
        assert_eq!(menu.submenu, SubmenuId::TrainerPresets);
        assert!(menu.items.iter().any(|it| {
            it.action
                == ItemAction::Trainer(crate::trainer_ui::TrainerAction::QuickSaveAutoloadSlot1)
        }));

        // Apply built-in Immortal Free-Roam Pack, capture it, clear, then re-apply cleanly!
        let preset = eng::presets::TrainerPreset::immortal_freeroam_preset();
        let on = crate::trainer_ui::apply_trainer_preset(&mut menu.trainer, &preset);
        assert!(on >= 16);
        assert!(eng::is_loop(hook::LOOP_PLAYER_GOD));
        assert!(eng::is_loop(hook::LOOP_NEVER_WANTED));
        assert!(eng::is_loop(hook::LOOP_INF_AMMO));
        assert!(eng::is_loop_ex(hook::LOOP_EX_DISABLE_VEH_CAM_AUTOCENTER));

        let captured = crate::trainer_ui::capture_trainer_preset(&menu.trainer, "Captured");
        assert_eq!(captured.loop_mask, preset.loop_mask);
        assert_eq!(captured.loop_mask_ex, preset.loop_mask_ex);

        // Clean up static loop bits so other tests see untouched defaults.
        let empty = eng::presets::TrainerPreset::default();
        let _ = crate::trainer_ui::apply_trainer_preset(&mut menu.trainer, &empty);
        assert!(!eng::is_loop(hook::LOOP_PLAYER_GOD));
        assert!(!eng::is_loop(hook::LOOP_NEVER_WANTED));
        assert!(!eng::is_loop_ex(hook::LOOP_EX_DISABLE_VEH_CAM_AUTOCENTER));
    }

    #[test]
    fn quicksave_blocks_empty_slot_and_reset_all_clears_autoload_and_persist_swap() {
        let _guard = GLOBAL_TRAINER_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        use crate::trainer_ui::{TrainerAction, TrainerUiState, execute_trainer_action};
        use m0_trainer_engine as eng;
        use m0_trainer_engine::hook;

        let prev_dir = eng::config::resolve_stuff_dir();
        let dir = std::env::temp_dir().join("m0_trainer_ui_autosave_guard_test");
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::create_dir_all(&dir);
        eng::config::set_stuff_dir(dir.clone());
        eng::protag_swap::init(&dir);
        eng::reset_all_to_vanilla();
        let _ = eng::delete_trainer_preset_slot(1);
        let _ = eng::set_trainer_autoload_slot(0);

        let mut tr = TrainerUiState::default();

        // 1. Quick-Save with 0 active toggles MUST refuse and keep auto-load OFF (0).
        let res = execute_trainer_action(TrainerAction::QuickSaveAutoloadSlot1, 0, &mut tr)
            .expect("quicksave returns status message");
        assert!(!res.1, "expected 0-toggle QuickSave to fail, got: {}", res.0);
        assert_eq!(eng::trainer_autoload_slot(), 0);
        assert!(eng::load_trainer_preset_slot(1).is_none());

        // 2. Enabling at least 1 toggle allows Quick-Save + Auto-Load Slot #1, and ResetAllVanilla
        //    MUST clear auto-load back to 0, disable persist_swap, and clear cutscene mask lock!
        eng::set_loop(hook::LOOP_PLAYER_GOD, true);
        let saved = execute_trainer_action(TrainerAction::QuickSaveAutoloadSlot1, 0, &mut tr)
            .expect("quicksave with active toggle returns status");
        assert!(saved.1, "expected 1-toggle QuickSave to succeed, got: {}", saved.0);
        assert_eq!(eng::trainer_autoload_slot(), 1);

        let toggled = execute_trainer_action(TrainerAction::ToggleProtagPersistSwap, 0, &mut tr)
            .expect("toggle persist swap");
        assert!(toggled.1);
        assert!(eng::protag_swap::persist_swap());

        let masks_on = execute_trainer_action(TrainerAction::ToggleKeepCutsceneMasks, 0, &mut tr)
            .expect("toggle keep cutscene masks");
        assert!(masks_on.1);
        assert!(eng::is_loop_ex(hook::LOOP_EX_KEEP_CUTSCENE_MASKS));

        let reset = execute_trainer_action(TrainerAction::ResetAllVanilla, 0, &mut tr)
            .expect("reset all vanilla");
        assert!(reset.1);
        assert_eq!(eng::trainer_autoload_slot(), 0);
        assert!(!eng::protag_swap::persist_swap());
        assert!(!eng::is_loop_ex(hook::LOOP_EX_KEEP_CUTSCENE_MASKS));

        let _ = eng::delete_trainer_preset_slot(1);
        eng::config::set_stuff_dir(prev_dir);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn spawner_catalogs_paginate_cleanly_without_180_item_truncation() {
        use crate::trainer_ui::{SPAWNER_PAGE_SIZE, TrainerAction};
        let hw = HardwareProfile::default();
        let cfg = BoostConfig::for_hardware(&hw);
        let mut menu = BoostMenuState::new(cfg, hw);
        menu.open = true;

        // 1. World Atlas pagination (names.json has 200+ locations)
        let _ = m0_trainer_engine::names::reload(&std::path::PathBuf::from("assets/trainer"));
        menu.submenu = SubmenuId::TrainerTeleport;
        menu.set_active_subtab(1);
        menu.rebuild_items();
        let atlas_count = m0_trainer_engine::locations().len();
        if atlas_count > SPAWNER_PAGE_SIZE {
            let page_idx = menu
                .items
                .iter()
                .position(|it| it.action == ItemAction::Trainer(TrainerAction::CycleAtlasPage))
                .expect("World Atlas > 50 spots must show Atlas Page selector");
            menu.cursor = page_idx;
            let _ = menu.activate(1);
            assert_eq!(menu.trainer.atlas_page, 1);
            let _ = menu.activate(-1);
            assert_eq!(menu.trainer.atlas_page, 0);
        }

        // 2. Ped Filter reset clears ped_page back to 0 cleanly
        menu.submenu = SubmenuId::TrainerPeds;
        menu.set_active_subtab(1);
        menu.trainer.ped_page = 7;
        menu.rebuild_items();
        let filt_idx = menu
            .items
            .iter()
            .position(|it| it.action == ItemAction::Trainer(TrainerAction::CyclePedFilter))
            .expect("TrainerPeds must expose Ped Filter");
        menu.cursor = filt_idx;
        let _ = menu.activate(1);
        assert_eq!(menu.trainer.ped_page, 0);
    }

    #[test]
    fn f4_reset_all_mods_resets_loops_swaps_morphs_and_ui_to_vanilla() {
        let _guard = GLOBAL_TRAINER_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        use crate::trainer_ui::{TrainerAction, total_active_mods_count};
        use m0_trainer_engine as eng;
        use m0_trainer_engine::hook;

        let hw = HardwareProfile::default();
        let cfg = BoostConfig::for_hardware(&hw);
        let mut menu = BoostMenuState::new(cfg, hw);
        menu.open = true;
        menu.submenu = SubmenuId::TrainerHome;

        // Turn on a broad mix of mods: loops, Burka Mode, Protagonist Swap (Chase), body morphs,
        // Rainbomizer, Vision FX, Wave Survival, Walk Style, Gravity & Map Reveal.
        eng::set_loop(hook::LOOP_PLAYER_GOD, true);
        eng::set_loop(hook::LOOP_SUPER_RUN, true);
        eng::set_loop_ex(hook::LOOP_EX_BURKA_MODE, true);
        let chase_idx = eng::protag_swap::roster(1)
            .iter()
            .position(|c| c.id == "chase")
            .expect("chase in roster");
        let _ = eng::protag_swap::set_character(1, chase_idx);
        assert!(eng::protag_swap::has_active_swap());

        menu.trainer.body_fat = 0.25;
        menu.trainer.body_muscle = 0.55;
        menu.trainer.body_height_cm = 185;
        menu.trainer.body_morph_values.insert(0xacc9_e540, 0.45);
        menu.trainer.rainbo_traffic = true;
        menu.trainer.rainbo_peds_on = true;
        menu.trainer.rainbo_sky_on = true;
        menu.trainer.nightvision_on = true;
        menu.trainer.wave_survival_on = true;
        menu.trainer.walk_style_idx = 3;
        menu.trainer.gravity_idx = 2;
        menu.trainer.reveal_map = true;
        assert!(total_active_mods_count(&menu.trainer) >= 10);

        menu.rebuild_items();
        let reset_idx = menu
            .items
            .iter()
            .position(|it| it.action == ItemAction::Trainer(TrainerAction::ResetAllVanilla))
            .expect("F4 TrainerHome must expose Reset All Mods");
        assert_eq!(menu.items[reset_idx].label, "Reset All Mods");

        menu.cursor = reset_idx;
        let _ = menu.activate(0);

        // Verify EVERY mod, swap, morph & UI toggle returned cleanly to stock vanilla!
        assert_eq!(hook::active_loop_mask(), 0);
        assert_eq!(hook::active_loop_mask_ex(), 0);
        assert!(!eng::protag_swap::has_active_swap());
        assert_eq!(eng::protag_swap::character(1).id, "jason");
        assert_eq!(eng::protag_swap::wardrobe(1), eng::protag_swap::Wardrobe::On);
        assert_eq!(menu.trainer.body_fat, 0.0);
        assert_eq!(menu.trainer.body_muscle, 0.0);
        assert_eq!(menu.trainer.body_height_cm, 180);
        assert!(menu.trainer.body_morph_values.is_empty());
        assert!(!menu.trainer.rainbo_traffic);
        assert!(!menu.trainer.rainbo_peds_on);
        assert!(!menu.trainer.rainbo_sky_on);
        assert!(!menu.trainer.nightvision_on);
        assert!(!menu.trainer.wave_survival_on);
        assert_eq!(menu.trainer.walk_style_idx, 0);
        assert_eq!(menu.trainer.gravity_idx, 0);
        assert!(!menu.trainer.reveal_map);
        assert_eq!(total_active_mods_count(&menu.trainer), 0);
    }

    #[test]
    fn f4_mod_menu_only_blocks_boost_and_insert_while_keeping_trainer_active() {
        let mut hw = HardwareProfile::default();
        hw.update_gpu("NVIDIA GeForce RTX 4070 Ti".into(), 12_288);
        let mut cfg = BoostConfig::for_hardware(&hw);
        cfg.mod_menu_only = true;
        cfg.hud_enabled = true;

        let mut menu = BoostMenuState::new_with_boot_flag(cfg, hw, true);
        assert!(!menu.open);
        assert_eq!(menu.submenu, SubmenuId::TrainerHome);
        assert!(!menu.pending_first_boot_tune);
        assert!(!menu.maybe_apply_first_boot_auto_tune());

        // [Insert] toggle_open must be completely ignored in F4-Only mode
        menu.toggle_open();
        assert!(!menu.open);

        // [F4] toggle_trainer opens TrainerHome cleanly
        menu.toggle_trainer();
        assert!(menu.open);
        assert_eq!(menu.submenu, SubmenuId::TrainerHome);

        // Tab / mode switch to Boost & mouse clicks on header tabs must be blocked
        menu.switch_mode_tab(false);
        assert_eq!(menu.submenu, SubmenuId::TrainerHome);
        assert_eq!(menu.hit_test_mode_tabs(TAB_SWITCH_X + 10, TAB_SWITCH_Y + 10), None);

        // Pressing [F4] again closes Trainer cleanly
        menu.toggle_trainer();
        assert!(!menu.open);
    }

    #[test]
    fn trainer_v173_profile_world_map_grooming_lock_and_money_are_exposed() {
        let mut hw = HardwareProfile::default();
        hw.update_gpu("NVIDIA GeForce RTX 4070 Ti".into(), 12_288);
        let cfg = BoostConfig::for_hardware(&hw);
        let mut menu = BoostMenuState::new_with_boot_flag(cfg, hw, true);
        menu.toggle_trainer();
        assert_eq!(menu.submenu, SubmenuId::TrainerHome);

        // 1. Criminal Profile & Relationship is visible from TrainerHome and opens cleanly
        assert!(
            menu.items
                .iter()
                .any(|it| it.action == ItemAction::OpenSubmenu(SubmenuId::TrainerProfile)),
            "TrainerHome must expose Criminal Profile & Relationship"
        );
        menu.submenu = SubmenuId::TrainerProfile;
        menu.rebuild_items();
        assert!(menu.items.iter().any(|it| {
            it.action == ItemAction::Trainer(crate::trainer_ui::TrainerAction::CycleProfileTier)
        }));
        assert!(menu.items.iter().any(|it| {
            it.action == ItemAction::Trainer(crate::trainer_ui::TrainerAction::CycleRelationshipTier)
        }));
        let score_idx = menu
            .items
            .iter()
            .position(|it| {
                it.action == ItemAction::Trainer(crate::trainer_ui::TrainerAction::AdjustProfileScore)
            })
            .expect("Exact Profile Score slider missing");
        let _ = menu.set_slider_fraction(score_idx, 1.0);
        assert_eq!(menu.trainer.profile_raw_score, 500.0);

        // 2. World, Time & Weather directly exposes Reveal Full Map (No Fog) & Reset Fog
        menu.submenu = SubmenuId::TrainerWorld;
        menu.rebuild_items();
        assert!(menu.items.iter().any(|it| {
            it.action == ItemAction::Trainer(crate::trainer_ui::TrainerAction::ToggleRevealFullMap)
        }));
        assert!(menu.items.iter().any(|it| {
            it.action == ItemAction::Trainer(crate::trainer_ui::TrainerAction::ResetMapFogOfWarNow)
        }));

        // 3. Hair & Grooming exposes Lock Hair & Beard + Snapshot Current Barber
        menu.submenu = SubmenuId::TrainerGroomingStudio;
        menu.rebuild_items();
        assert!(menu.items.iter().any(|it| {
            it.action == ItemAction::Trainer(crate::trainer_ui::TrainerAction::ToggleLockGrooming)
        }));
        assert!(menu.items.iter().any(|it| {
            it.action == ItemAction::Trainer(crate::trainer_ui::TrainerAction::SnapshotLockedGroomingNow)
        }));

        // 4. Money & Cash exposes live balances row & 4th account Both (Cash + BuckMe)
        menu.submenu = SubmenuId::TrainerMoney;
        menu.rebuild_items();
        assert!(
            menu.items
                .iter()
                .any(|it| it.label.contains("Live Story Balances")),
            "TrainerMoney must display live Story Mode balances"
        );
        assert_eq!(crate::trainer_ui::CASH_ACCOUNTS.len(), 4);
        assert!(crate::trainer_ui::CASH_ACCOUNTS[1].contains("BuckMe"));
        assert!(crate::trainer_ui::CASH_ACCOUNTS[3].contains("Both"));

        // 5. Vehicle Spawner exposes selective Spawn With Alarm Disabled toggle (ON by default) on Spawn Setup tab
        menu.submenu = SubmenuId::TrainerVehicles;
        menu.set_active_subtab(1);
        menu.rebuild_items();
        let alarm_idx = menu
            .items
            .iter()
            .position(|it| {
                it.action
                    == ItemAction::Trainer(crate::trainer_ui::TrainerAction::ToggleVehDisableAlarm)
            })
            .expect("Vehicle Spawner must expose Spawn With Alarm Disabled toggle");
        assert!(menu.trainer.veh_disable_alarm);
        menu.cursor = alarm_idx;
        let _ = menu.activate(0);
        assert!(!menu.trainer.veh_disable_alarm);
        let _ = menu.activate(0);
        assert!(menu.trainer.veh_disable_alarm);
    }

    #[test]
    fn picture_and_visual_settings_studio_works_in_both_boost_and_trainer_only() {
        use crate::config::{NeuralClarityMode, PicturePreset};

        let mut hw = HardwareProfile::default();
        hw.update_gpu("AMD Radeon RX 7900 XTX".into(), 24_576);
        let mut cfg = BoostConfig::for_hardware(&hw);
        cfg.mod_menu_only = true;
        cfg.rs_anti_blur = false;

        // Neutral default -> literal 0.00ms GPU cost!
        assert!(cfg.picture.is_neutral());
        assert!(crate::compute_picture_and_motion_params(
            cfg.picture,
            NeuralClarityMode::Off,
            false,
            45,
            0,
        )
        .is_none());

        let mut menu = BoostMenuState::new(cfg, hw.clone());
        menu.toggle_trainer();
        assert_eq!(menu.submenu, SubmenuId::TrainerHome);

        // TrainerHome exposes Picture & Visual Settings even in Trainer-Only mode!
        let pic_idx = menu
            .items
            .iter()
            .position(|it| it.action == ItemAction::OpenSubmenu(SubmenuId::TrainerPicture))
            .expect("TrainerHome must expose Picture & Visual Settings");
        menu.cursor = pic_idx;
        let _ = menu.activate(0);
        assert_eq!(menu.submenu, SubmenuId::TrainerPicture);
        assert!(menu.submenu.is_trainer());

        // 1-click No Blur + Sharp Look populates RCAS/Clarity/De-Haze/Anti-Vignette + RS Anti-Blur
        let quick_idx = menu
            .items
            .iter()
            .position(|it| it.action == ItemAction::ApplyCrispNoBlurQuick)
            .expect("1-Click No Blur + Sharp Look button missing");
        menu.cursor = quick_idx;
        let _ = menu.activate(0);
        assert_eq!(menu.cfg.picture.preset, PicturePreset::CrispNoBlur);
        assert_eq!(menu.cfg.picture.sharpen_pct, 60);
        assert_eq!(menu.cfg.picture.clarity_pct, 45);
        assert_eq!(menu.cfg.picture.dehaze_pct, 20);
        assert_eq!(menu.cfg.picture.vignette_pct, -15);
        assert!(menu.cfg.rs_anti_blur);

        // 1-click Photoreal Overcast applies cool desaturated real-life grade + Anti-Blur 100%
        let photo_idx = menu
            .items
            .iter()
            .position(|it| it.action == ItemAction::ApplyPhotorealOvercastQuick)
            .expect("1-Click Photoreal Overcast button missing");
        menu.cursor = photo_idx;
        let _ = menu.activate(0);
        assert_eq!(menu.cfg.picture.preset, PicturePreset::PhotorealOvercast);
        assert_eq!(menu.cfg.picture.saturation_pct, -28);
        assert_eq!(menu.cfg.picture.temperature_pct, -14);
        assert_eq!(menu.cfg.picture.clarity_pct, 55);
        assert_eq!(menu.cfg.picture.vignette_pct, 18);
        assert!(menu.cfg.rs_anti_blur);
        assert_eq!(menu.cfg.rs_motion_sharpness_pct, 100);

        // Re-apply CrispNoBlur before scrubbing slider check
        menu.cursor = quick_idx;
        let _ = menu.activate(0);

        // Slider scrubbing switches preset to Custom & updates shader params immediately
        let vib_idx = menu
            .items
            .iter()
            .position(|it| it.action == ItemAction::AdjustPicVibrance)
            .expect("Vibrance slider missing");
        let _ = menu.set_slider_fraction(vib_idx, 1.0);
        assert_eq!(menu.cfg.picture.vibrance_pct, 60);
        assert_eq!(menu.cfg.picture.preset, PicturePreset::Custom);

        let params = crate::compute_picture_and_motion_params(
            menu.cfg.picture,
            NeuralClarityMode::Off,
            menu.cfg.rs_anti_blur,
            menu.cfg.rs_motion_sharpness_pct,
            0,
        )
        .expect("Active PictureSettings must produce shader params");
        assert!((params[0] - 0.60).abs() < 1e-4);
        assert!((params[3] - 0.60).abs() < 1e-4);
        assert!((params[9] - 0.20).abs() < 1e-4);
        assert!((params[10] + 0.15).abs() < 1e-4);

        // INI roundtrip preserves all PictureSettings fields cleanly
        let dir = std::env::temp_dir().join(format!("m0_pic_cfg_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        menu.cfg.save(&dir).unwrap();
        let loaded = BoostConfig::load(&dir, &hw);
        assert_eq!(loaded.picture, menu.cfg.picture);
        let _ = std::fs::remove_dir_all(&dir);

        // Reset restores neutral 0.00ms state
        let rst_idx = menu
            .items
            .iter()
            .position(|it| it.action == ItemAction::ResetPictureSettings)
            .expect("Reset Picture Settings button missing");
        menu.cursor = rst_idx;
        let _ = menu.activate(0);
        assert!(menu.cfg.picture.is_neutral());
        assert_eq!(menu.cfg.picture.preset, PicturePreset::Off);
    }

    #[test]
    fn reflex2_menu_rtx_gating_and_mfg_mutual_exclusion() {
        let mut hw_rtx = HardwareProfile::default();
        hw_rtx.update_gpu_full(crate::config::DxgiGpuInfo {
            name: "NVIDIA GeForce RTX 4090".into(),
            vendor_id: 0x10DE,
            device_id: 0x2684,
            vram_mb: 24_576,
        });
        let mut cfg = BoostConfig::for_hardware(&hw_rtx);
        cfg.mfg_unlocker = true;
        let mut menu = BoostMenuState::new(cfg, hw_rtx.clone());
        menu.submenu = SubmenuId::VisualsQol;
        menu.rebuild_items();

        let idx = menu
            .items
            .iter()
            .position(|i| i.action == ItemAction::CycleReflexMode)
            .expect("NVIDIA Reflex Mode must appear on RTX");
        menu.cursor = idx;
        let _ = menu.activate(1);
        assert_eq!(
            menu.cfg.reflex_mode,
            crate::config::ReflexMode::Reflex2FrameWarp
        );
        assert!(!menu.cfg.mfg_unlocker);
        assert!(menu.items.iter().any(|i| i.action == ItemAction::ToggleReflex2AntiSmear));
        assert!(menu.items.iter().any(|i| i.action == ItemAction::CycleReflex2DrawAhead));
        assert!(menu.items.iter().any(|i| i.action == ItemAction::ToggleReflex2AllowFg));
        assert!(menu.items.iter().any(|i| i.action == ItemAction::ToggleReflex2TrueKeys));

        // Enabling MfgUnlocker steps Reflex 2 cleanly back to Reflex 1.
        let mfg_idx = menu
            .items
            .iter()
            .position(|i| i.action == ItemAction::ToggleMfgUnlocker)
            .expect("ToggleMfgUnlocker missing");
        menu.cursor = mfg_idx;
        let _ = menu.activate(0);
        assert!(menu.cfg.mfg_unlocker);
        assert_eq!(menu.cfg.reflex_mode, crate::config::ReflexMode::Reflex1);

        // AMD Radeon hides NVIDIA Reflex Mode completely.
        let mut hw_amd = HardwareProfile::default();
        hw_amd.update_gpu_full(crate::config::DxgiGpuInfo {
            name: "AMD Radeon RX 7900 XT".into(),
            vendor_id: 0x1002,
            device_id: 0x744C,
            vram_mb: 20_480,
        });
        let mut menu_amd = BoostMenuState::new(BoostConfig::for_hardware(&hw_amd), hw_amd);
        menu_amd.submenu = SubmenuId::VisualsQol;
        menu_amd.rebuild_items();
        assert!(!menu_amd
            .items
            .iter()
            .any(|i| i.action == ItemAction::CycleReflexMode));
    }

    #[test]
    fn dlss5_neural_preset_visible_only_on_nvidia() {
        let mut hw_nv = HardwareProfile::default();
        hw_nv.update_gpu_full(crate::config::DxgiGpuInfo {
            name: "NVIDIA GeForce RTX 5060 Ti".into(),
            vendor_id: 0x10DE,
            device_id: 0x2D04,
            vram_mb: 16_300,
        });
        let mut menu_nv = BoostMenuState::new(BoostConfig::for_hardware(&hw_nv), hw_nv);
        menu_nv.submenu = SubmenuId::Presets;
        menu_nv.rebuild_items();
        assert!(menu_nv
            .items
            .iter()
            .any(|i| i.action == ItemAction::ApplyPreset(SmartPreset::Dlss5Neural)));

        let mut hw_amd = HardwareProfile::default();
        hw_amd.update_gpu_full(crate::config::DxgiGpuInfo {
            name: "AMD Radeon RX 7900 XT".into(),
            vendor_id: 0x1002,
            device_id: 0x744C,
            vram_mb: 20_480,
        });
        let mut menu_amd = BoostMenuState::new(BoostConfig::for_hardware(&hw_amd), hw_amd);
        menu_amd.submenu = SubmenuId::Presets;
        menu_amd.rebuild_items();
        assert!(!menu_amd
            .items
            .iter()
            .any(|i| i.action == ItemAction::ApplyPreset(SmartPreset::Dlss5Neural)));

        let mut hw_intel = HardwareProfile::default();
        hw_intel.update_gpu_full(crate::config::DxgiGpuInfo {
            name: "Intel(R) Arc(TM) A770 Graphics".into(),
            vendor_id: 0x8086,
            device_id: 0x56A0,
            vram_mb: 16_384,
        });
        let mut menu_intel = BoostMenuState::new(BoostConfig::for_hardware(&hw_intel), hw_intel);
        menu_intel.submenu = SubmenuId::Presets;
        menu_intel.rebuild_items();
        assert!(!menu_intel
            .items
            .iter()
            .any(|i| i.action == ItemAction::ApplyPreset(SmartPreset::Dlss5Neural)));
    }

    #[test]
    fn kept_mips_mb_cycles_up_to_3072_and_4096() {
        let mut hw = HardwareProfile::default();
        hw.update_gpu_full(crate::config::DxgiGpuInfo {
            name: "NVIDIA GeForce RTX 5060 Ti".into(),
            vendor_id: 0x10DE,
            device_id: 0x2D04,
            vram_mb: 16_050,
        });
        let mut cfg = BoostConfig::for_hardware(&hw);
        cfg.kept_mips_mb = 2048;
        let mut menu = BoostMenuState::new(cfg, hw);
        menu.submenu = SubmenuId::VramManager;
        menu.rebuild_items();
        let idx = menu
            .items
            .iter()
            .position(|i| i.action == ItemAction::CycleKeptMipsMb)
            .expect("CycleKeptMipsMb missing");
        menu.cursor = idx;
        let _ = menu.activate(1);
        assert_eq!(menu.cfg.kept_mips_mb, 3072);
        let _ = menu.activate(1);
        assert_eq!(menu.cfg.kept_mips_mb, 4096);
        let _ = menu.activate(1);
        assert_eq!(menu.cfg.kept_mips_mb, 0);

        // 8 GB NVIDIA & AMD RDNA cards stay capped at 2048 MiB.
        for (name, vid, did, vram) in [
            ("NVIDIA GeForce RTX 4060", 0x10DEu32, 0x2882u32, 8_192u32),
            ("AMD Radeon RX 9070 XT", 0x1002u32, 0x7550u32, 16_384u32),
        ] {
            let mut hw_cap = HardwareProfile::default();
            hw_cap.update_gpu_full(crate::config::DxgiGpuInfo {
                name: name.into(),
                vendor_id: vid,
                device_id: did,
                vram_mb: vram,
            });
            let mut cfg_cap = BoostConfig::for_hardware(&hw_cap);
            cfg_cap.kept_mips_mb = 2048;
            let mut menu_cap = BoostMenuState::new(cfg_cap, hw_cap);
            menu_cap.submenu = SubmenuId::VramManager;
            menu_cap.rebuild_items();
            let idx_cap = menu_cap
                .items
                .iter()
                .position(|i| i.action == ItemAction::CycleKeptMipsMb)
                .expect("CycleKeptMipsMb missing");
            menu_cap.cursor = idx_cap;
            let _ = menu_cap.activate(1);
            assert_eq!(menu_cap.cfg.kept_mips_mb, 0, "{name} must wrap at 2048 MiB");
        }
    }

    #[test]
    fn trainer_preset_mouse_clicks_save_load_and_protect_autoload() {
        let _guard = GLOBAL_TRAINER_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        use crate::trainer_ui::TrainerAction;
        use m0_trainer_engine as eng;
        use m0_trainer_engine::hook;

        let prev_dir = eng::config::resolve_stuff_dir();
        let dir = std::env::temp_dir().join("m0_trainer_preset_mouse_click_test");
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::create_dir_all(&dir);
        eng::config::set_stuff_dir(dir.clone());
        eng::protag_swap::init(&dir);
        eng::reset_all_to_vanilla();
        for s in 1..=eng::presets::TRAINER_PRESET_SLOTS as u8 {
            let _ = eng::delete_trainer_preset_slot(s);
        }
        let _ = eng::set_trainer_autoload_slot(0);

        let hw = HardwareProfile::default();
        let cfg = BoostConfig::for_hardware(&hw);
        let mut menu = BoostMenuState::new(cfg, hw);
        menu.open = true;

        // Enable a toggle and navigate to Trainer Presets.
        eng::set_loop(hook::LOOP_PLAYER_GOD, true);
        eng::set_loop(hook::LOOP_INF_AMMO, true);
        menu.submenu = SubmenuId::TrainerPresets;
        menu.rebuild_items();

        let right_edge = MENU_X + MENU_W - 16;
        let test_xs = [MENU_X + 60, right_edge - 150, right_edge - 20];

        // 1. Clicking anywhere on Save Current Settings -> Slot #2 must return delta = 0,
        //    write slot_2.json, and auto-arm Auto-Load Slot #2 when Auto-Load was OFF (0).
        let save2_idx = menu
            .items
            .iter()
            .position(|it| it.action == ItemAction::Trainer(TrainerAction::SaveTrainerPresetSlot(2)))
            .expect("SaveTrainerPresetSlot(2) row missing");
        for cx in test_xs {
            assert_eq!(menu.hit_test_value_click_delta(cx, save2_idx), 0);
            assert!(menu.items[save2_idx].action.is_non_stepper_button());
        }
        menu.cursor = save2_idx;
        let d = menu.hit_test_value_click_delta(right_edge - 150, save2_idx);
        let _ = menu.activate(d);
        let saved2 = eng::load_trainer_preset_slot(2).expect("mouse click must persist slot_2.json");
        assert!(saved2.active_toggle_count() >= 2);
        assert_eq!(
            eng::trainer_autoload_slot(),
            2,
            "first SaveTrainerPresetSlot with active toggles must arm autoload"
        );

        // 2. Clicking the left half of Load Preset Slot #2 badge must return delta = 0 (Load),
        //    NOT delete slot_2.json or clear autoload.json!
        eng::reset_all_to_vanilla();
        assert!(!eng::is_loop(hook::LOOP_PLAYER_GOD));
        // Re-save slot 2 with the captured preset since reset_all_to_vanilla cleared autoload=0;
        // re-enable autoload=2 to simulate user launching and loading.
        let _ = eng::save_trainer_preset_slot(2, &saved2);
        let _ = eng::set_trainer_autoload_slot(2);
        menu.rebuild_items();
        let load2_idx = menu
            .items
            .iter()
            .position(|it| it.action == ItemAction::Trainer(TrainerAction::LoadTrainerPresetSlot(2)))
            .expect("LoadTrainerPresetSlot(2) row missing");
        for cx in test_xs {
            assert_eq!(menu.hit_test_value_click_delta(cx, load2_idx), 0);
        }
        menu.cursor = load2_idx;
        let d_left_badge = menu.hit_test_value_click_delta(right_edge - 150, load2_idx);
        let _ = menu.activate(d_left_badge);
        assert!(
            eng::is_loop(hook::LOOP_PLAYER_GOD),
            "left-side mouse click on Load Preset Slot #2 must load toggles"
        );
        assert!(eng::load_trainer_preset_slot(2).is_some());
        assert_eq!(eng::trainer_autoload_slot(), 2);

        // 3. Explicit keyboard Left (delta = -1) requires 2 presses to delete:
        //    1st press warns & preserves slot, 2nd press within confirm window deletes.
        let _ = menu.activate(-1);
        assert!(
            eng::load_trainer_preset_slot(2).is_some(),
            "single accidental Left tap must not wipe preset slot"
        );
        let _ = menu.activate(-1);
        assert!(
            eng::load_trainer_preset_slot(2).is_none(),
            "second Left press must delete preset slot"
        );
        assert_eq!(eng::trainer_autoload_slot(), 0);

        // 4. TrainerHome ResetAllVanilla, ProtagSwap OpenProtagRoster, etc. all return mouse delta = 0.
        eng::set_loop(hook::LOOP_PLAYER_GOD, true);
        menu.submenu = SubmenuId::TrainerHome;
        menu.rebuild_items();
        let reset_idx = menu
            .items
            .iter()
            .position(|it| it.action == ItemAction::Trainer(TrainerAction::ResetAllVanilla))
            .expect("TrainerHome ResetAllVanilla missing");
        assert_eq!(menu.hit_test_value_click_delta(right_edge - 150, reset_idx), 0);
        menu.cursor = reset_idx;
        let _ = menu.activate(menu.hit_test_value_click_delta(right_edge - 150, reset_idx));
        assert!(!eng::is_loop(hook::LOOP_PLAYER_GOD));

        menu.submenu = SubmenuId::TrainerProtagSwap;
        menu.rebuild_items();
        let roster_idx = menu
            .items
            .iter()
            .position(|it| it.action == ItemAction::Trainer(TrainerAction::OpenProtagRoster(0)))
            .expect("OpenProtagRoster(0) missing");
        assert_eq!(menu.hit_test_value_click_delta(right_edge - 20, roster_idx), 0);

        eng::reset_all_to_vanilla();
        eng::config::set_stuff_dir(prev_dir);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn v2_0_7_patch_hardening_regression_checks() {
        let _guard = GLOBAL_TRAINER_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        use crate::config::Language;
        use m0_trainer_engine as eng;
        use m0_trainer_engine::hook;

        eng::reset_all_to_vanilla();

        // 1. UnlockVaultRadio must be a non-stepper button (mouse clicks yield delta == 0)
        //    and right-clicking/go_back navigates cleanly:
        //    TrainerVehicleCustomizeMore -> TrainerVehicleCustomize -> TrainerVehicleCustoms -> TrainerHome.
        let hw = HardwareProfile::default();
        let cfg = BoostConfig::for_hardware(&hw);
        let mut menu = BoostMenuState::new(cfg, hw);
        menu.open = true;
        menu.submenu = SubmenuId::TrainerHome;
        menu.rebuild_items();
        let customs_idx = menu
            .items
            .iter()
            .position(|it| it.action == ItemAction::OpenSubmenu(SubmenuId::TrainerVehicleCustoms))
            .expect("TrainerVehicleCustoms entry missing in TrainerHome");
        menu.cursor = customs_idx;
        let _ = menu.activate(0);
        assert_eq!(menu.submenu, SubmenuId::TrainerVehicleCustoms);

        let right_edge = MENU_X + MENU_W - 14;
        let vault_idx = menu
            .items
            .iter()
            .position(|it| {
                it.action == ItemAction::Trainer(crate::trainer_ui::TrainerAction::UnlockVaultRadio)
            })
            .expect("UnlockVaultRadio row missing in TrainerVehicleCustoms");
        for cx in [
            MENU_X + 60,
            right_edge - 210,
            right_edge - 150,
            right_edge - 60,
            right_edge - 18,
        ] {
            assert_eq!(
                menu.hit_test_value_click_delta(cx, vault_idx),
                0,
                "UnlockVaultRadio click at x={cx} must yield delta=0"
            );
        }

        let cust_idx = menu
            .items
            .iter()
            .position(|it| {
                it.action == ItemAction::OpenSubmenu(SubmenuId::TrainerVehicleCustomize)
            })
            .expect("TrainerVehicleCustomize entry missing in TrainerVehicleCustoms");
        menu.cursor = cust_idx;
        let _ = menu.activate(0);
        assert_eq!(menu.submenu, SubmenuId::TrainerVehicleCustomize);
        assert!(
            menu.items.iter().any(|it| {
                it.action
                    == ItemAction::Trainer(crate::trainer_ui::TrainerAction::CustomizeRescan)
            }),
            "CustomizeRescan row missing in offline TrainerVehicleCustomize"
        );

        menu.go_back();
        assert_eq!(menu.submenu, SubmenuId::TrainerVehicleCustoms);
        menu.go_back();
        assert_eq!(menu.submenu, SubmenuId::TrainerHome);

        menu.submenu = SubmenuId::TrainerVehicleCustomizeMore;
        menu.rebuild_items();
        assert!(
            !menu.items.is_empty(),
            "TrainerVehicleCustomizeMore must render offline fallback row"
        );

        // 2. Customize This Car & More Parts localized titles + breadcrumbs in English, Turkish, Chinese.
        for lang in [Language::English, Language::Turkish, Language::Chinese] {
            assert!(!crate::i18n::submenu_title(SubmenuId::TrainerVehicleCustomize, lang).is_empty());
            assert!(
                !crate::i18n::submenu_title(SubmenuId::TrainerVehicleCustomizeMore, lang).is_empty()
            );
            assert!(
                !crate::i18n::submenu_breadcrumb(SubmenuId::TrainerVehicleCustomize, lang)
                    .is_empty()
            );
            assert!(
                !crate::i18n::submenu_breadcrumb(SubmenuId::TrainerVehicleCustomizeMore, lang)
                    .is_empty()
            );
        }

        // 3. Vehicle Spawner exact class filtering: "Sports" != "Sports Classics", and "Trucks" matches truck models.
        let sample = vec![
            eng::CheatVehicleEntry {
                name: "Adder".into(),
                model_name: "adder".into(),
                category: "Sports".into(),
                has_display_name: true,
                hash64: 1,
            },
            eng::CheatVehicleEntry {
                name: "Z-Type".into(),
                model_name: "ztype".into(),
                category: "Sports Classics".into(),
                has_display_name: true,
                hash64: 2,
            },
            eng::CheatVehicleEntry {
                name: "Phantom".into(),
                model_name: "phantom".into(),
                category: "Commercial".into(),
                has_display_name: true,
                hash64: 3,
            },
            eng::CheatVehicleEntry {
                name: "Tailgater".into(),
                model_name: "tailgater".into(),
                category: "Sedans".into(),
                has_display_name: true,
                hash64: 4,
            },
            eng::CheatVehicleEntry {
                name: "Freight Truck".into(),
                model_name: "freight".into(),
                category: "Trains".into(),
                has_display_name: true,
                hash64: 5,
            },
        ];
        assert!(crate::trainer_ui::spawner_matches_class(&sample[0], "Sports"));
        assert!(!crate::trainer_ui::spawner_matches_class(&sample[1], "Sports"));
        assert!(crate::trainer_ui::spawner_matches_class(&sample[1], "Sports Classics"));
        assert!(crate::trainer_ui::spawner_matches_class(&sample[2], "Trucks"));
        assert!(!crate::trainer_ui::spawner_matches_class(&sample[3], "Trucks"));
        assert!(!crate::trainer_ui::spawner_matches_class(&sample[4], "Trucks"));
        assert!(crate::trainer_ui::spawner_classes(&sample).iter().any(|c| c == "Trucks"));

        // 4. Locking Criminal Profile rejects CycleProfileTier and AdjustProfileScore changes.
        menu.submenu = SubmenuId::TrainerProfile;
        menu.rebuild_items();
        let before_tier = menu.trainer.profile_tier_idx;
        let before_score = menu.trainer.profile_raw_score;
        eng::set_loop_ex(hook::LOOP_EX_LOCK_TEMPERAMENT, true);
        let locked_tier_res = crate::trainer_ui::execute_trainer_action(
            crate::trainer_ui::TrainerAction::CycleProfileTier,
            1,
            &mut menu.trainer,
        );
        assert!(matches!(locked_tier_res, Some((_, false))));
        assert_eq!(menu.trainer.profile_tier_idx, before_tier);
        let locked_score_res = crate::trainer_ui::execute_trainer_action(
            crate::trainer_ui::TrainerAction::AdjustProfileScore,
            1,
            &mut menu.trainer,
        );
        assert!(matches!(locked_score_res, Some((_, false))));
        assert_eq!(menu.trainer.profile_raw_score, before_score);
        eng::set_loop_ex(hook::LOOP_EX_LOCK_TEMPERAMENT, false);

        // 5. Vehicle door open/close commands & Slam Stance & Customs tooltips regression checks.
        assert!(matches!(
            crate::trainer_ui::vehicle_doors_all_cmd(true),
            eng::MainThreadCmd::VehicleDoors {
                mode: hook::VEH_DOOR_MODE_OPEN,
                door_idx: -1,
            }
        ));
        assert!(matches!(
            crate::trainer_ui::vehicle_doors_all_cmd(false),
            eng::MainThreadCmd::VehicleDoors {
                mode: hook::VEH_DOOR_MODE_SHUT,
                door_idx: -1,
            }
        ));
        let slam_on = crate::trainer_ui::execute_trainer_action(
            crate::trainer_ui::TrainerAction::ToggleVehSlamStance,
            0,
            &mut menu.trainer,
        );
        assert!(matches!(slam_on, Some((_, true))));
        assert!(eng::is_loop_ex(hook::LOOP_EX_VEH_SLAM_STANCE));
        assert!(hook::veh_slam_z() < -0.1);
        let slam_off = crate::trainer_ui::execute_trainer_action(
            crate::trainer_ui::TrainerAction::ToggleVehSlamStance,
            0,
            &mut menu.trainer,
        );
        assert!(matches!(slam_off, Some((_, true))));
        assert!(!eng::is_loop_ex(hook::LOOP_EX_VEH_SLAM_STANCE));
        assert!((hook::veh_slam_z() - 0.0).abs() < 1e-6);

        menu.submenu = SubmenuId::TrainerVehicleCustoms;
        menu.set_active_subtab(1);
        menu.rebuild_items();
        let fly_item = menu
            .items
            .iter()
            .find(|it| it.label == "Flying Car")
            .expect("Flying Car row present");
        assert!(fly_item.impact.contains("Space/Ctrl"));
        let jump_item = menu
            .items
            .iter()
            .find(|it| it.label == "Car Jump")
            .expect("Car Jump row present");
        assert!(jump_item.impact.contains("Space / RB"));
        let brake_item = menu
            .items
            .iter()
            .find(|it| it.label == "Super Brake")
            .expect("Super Brake row present");
        assert!(brake_item.impact.contains("LT+A"));

        eng::reset_all_to_vanilla();
    }

    #[test]
    fn customize_part_classification_and_preview_card_work() {
        use crate::trainer_ui::{
            CustomizeEmblem, CustomizeZone, TrainerAction, build_customize_card_info,
            classify_customize_part,
        };

        assert_eq!(
            classify_customize_part("Spoiler"),
            (CustomizeZone::Rear, CustomizeEmblem::Spoiler)
        );
        assert_eq!(
            classify_customize_part("Front Bumper"),
            (CustomizeZone::Front, CustomizeEmblem::Bumper)
        );
        assert_eq!(
            classify_customize_part("Rear Exhaust"),
            (CustomizeZone::Rear, CustomizeEmblem::Exhaust)
        );
        assert_eq!(
            classify_customize_part("Wheels"),
            (CustomizeZone::Wheels, CustomizeEmblem::Wheels)
        );
        assert_eq!(
            classify_customize_part("Engine"),
            (CustomizeZone::Hood, CustomizeEmblem::Engine)
        );
        assert_eq!(
            classify_customize_part("Livery"),
            (CustomizeZone::Livery, CustomizeEmblem::Livery)
        );

        let hw = HardwareProfile::default();
        let cfg = BoostConfig::for_hardware(&hw);
        let mut menu = BoostMenuState::new(cfg, hw);
        menu.open = true;
        menu.trainer.paint_primary_idx = 2;
        menu.trainer.neon_color_idx = 4;

        let primary_card =
            build_customize_card_info(&TrainerAction::CyclePrimaryPaint, &menu.trainer)
                .expect("CyclePrimaryPaint produces preview card");
        assert_eq!(primary_card.zone, CustomizeZone::FullBody);
        assert!(primary_card.swatch_rgb.is_some());
        assert_eq!(primary_card.neighbor_swatches.len(), 5);
        assert!(primary_card.neighbor_swatches.iter().any(|(_, sel)| *sel));

        let neon_card = build_customize_card_info(&TrainerAction::CycleNeonColor, &menu.trainer)
            .expect("CycleNeonColor produces preview card");
        assert_eq!(neon_card.zone, CustomizeZone::Underbody);
        assert_eq!(neon_card.emblem, CustomizeEmblem::Neon);
        assert!(neon_card.swatch_rgb.is_some());

        menu.submenu = SubmenuId::TrainerVehicleCustomize;
        menu.rebuild_items();
        menu.cursor = menu
            .items
            .iter()
            .position(|it| {
                matches!(
                    it.action,
                    ItemAction::Trainer(TrainerAction::CustomizeRescan)
                )
            })
            .expect("Customize submenu must expose CustomizeRescan row");
        assert!(
            menu.selected_vehicle_hash().is_none(),
            "Customize submenu must never activate 3D Ghost Vehicle Preview"
        );
        let sel_card = menu.selected_customize_card();
        assert!(
            sel_card.is_some(),
            "Customize submenu Rescan row must yield studio preview card"
        );

        let mut renderer = crate::render::BoostRenderer::new();
        let dirty_custom = renderer.render(&menu);
        assert!(
            !dirty_custom.is_empty(),
            "Customize submenu preview card must render non-empty dirty rect"
        );
        assert!(renderer.pixels.iter().any(|&p| p != 0));

        menu.submenu = SubmenuId::TrainerVehicleCustoms;
        menu.set_active_subtab(2);
        menu.rebuild_items();
        if let Some(p_idx) = menu.items.iter().position(|it| {
            matches!(
                it.action,
                ItemAction::Trainer(TrainerAction::CyclePrimaryPaint)
            )
        }) {
            menu.cursor = p_idx;
            assert!(menu.selected_customize_card().is_some());
            let dirty_paint = renderer.render(&menu);
            assert!(!dirty_paint.is_empty());
            assert!(renderer.pixels.iter().any(|&p| p != 0));
        }
    }

    #[test]
    fn auto_day_night_quick_button_and_live_clock_mirror_params() {
        use crate::config::{HardwareProfile, NeuralClarityMode, PicturePreset};

        let hw = HardwareProfile::default();
        let mut cfg = BoostConfig::for_hardware(&hw);
        cfg.neural_clarity = NeuralClarityMode::Off;
        cfg.rs_anti_blur = false;

        let mut menu = BoostMenuState::new(cfg, hw);
        menu.submenu = SubmenuId::TrainerPicture;
        menu.rebuild_items();
        let idx = menu
            .items
            .iter()
            .position(|it| it.action == ItemAction::ApplyAutoDayNightQuick)
            .expect("Auto Day/Night quick button must exist in TrainerPicture");
        menu.cursor = idx;
        let _ = menu.activate(0);
        assert_eq!(menu.cfg.picture.preset, PicturePreset::AutoDayNight);

        m0_trainer_engine::hook::store_cached_world_clock_hm(12, 0);
        crate::sync_mirrors(&menu);
        let p_day = crate::neural_clarity_params().expect("Day AutoDayNight params active");

        m0_trainer_engine::hook::store_cached_world_clock_hm(23, 0);
        let p_night = crate::neural_clarity_params().expect("Night AutoDayNight params active");
        assert!(
            p_night[2] > p_day[2] && p_night[4] > p_day[4] && p_night[10] < p_day[10],
            "Night Clarity must lift shadows/brightness & remove vignette vs Day Cinema: day={p_day:?} night={p_night:?}"
        );
        m0_trainer_engine::hook::store_cached_world_clock_hm(-1, -1);
    }

    #[test]
    fn trainer_segregated_subtabs_and_navigation_work() {
        let hw = HardwareProfile::default();
        let cfg = BoostConfig::for_hardware(&hw);
        let mut menu = BoostMenuState::new(cfg, hw);
        menu.open = true;

        let expected: &[(SubmenuId, usize)] = &[
            (SubmenuId::TrainerHome, 4),
            (SubmenuId::TrainerPlayer, 4),
            (SubmenuId::TrainerVehicles, 3),
            (SubmenuId::TrainerVehicleCustoms, 4),
            (SubmenuId::TrainerWeapons, 3),
            (SubmenuId::TrainerTeleport, 3),
            (SubmenuId::TrainerWorld, 4),
            (SubmenuId::TrainerPeds, 3),
            (SubmenuId::TrainerWardrobeHub, 4),
        ];

        let mut renderer = crate::render::BoostRenderer::new();
        for &(sub, tab_count) in expected {
            menu.stack.clear();
            if sub != SubmenuId::TrainerHome {
                menu.stack.push((SubmenuId::TrainerHome, 0));
            }
            menu.submenu = sub;
            menu.set_active_subtab(0);
            menu.rebuild_items();
            assert!(menu.has_subtabs(), "{sub:?} must expose sub-tab bar");
            let labels = menu.active_subtab_labels().expect("subtab labels");
            assert_eq!(labels.len(), tab_count, "{sub:?} tab count mismatch");

            let bar_y = MENU_Y + MENU_BANNER_H + MENU_SUB_H + 10;
            let inner_x = MENU_X + 12;
            let tab_w = (MENU_W - 24) / tab_count as i32;
            for t in 0..tab_count {
                let cx = inner_x + t as i32 * tab_w + tab_w / 2;
                assert_eq!(
                    menu.hit_test_subtabs(cx, bar_y),
                    Some(t as u8),
                    "{sub:?} hit_test_subtabs failed for tab {t}"
                );
            }

            for t in 0..tab_count {
                assert_eq!(menu.active_subtab(), t as u8);
                assert!(!menu.items.is_empty(), "{sub:?} tab {t} must not be empty");
                assert!(
                    !menu.items[menu.cursor].is_divider,
                    "{sub:?} tab {t} cursor landed on a divider"
                );
                let dirty = renderer.render(&menu);
                assert!(!dirty.is_empty(), "{sub:?} tab {t} failed to render");
                menu.cycle_active_subtab(1);
            }
            assert_eq!(menu.active_subtab(), 0);
            menu.cycle_active_subtab(-1);
            assert_eq!(menu.active_subtab(), (tab_count - 1) as u8);
            menu.set_active_subtab(0);
        }

        menu.submenu = SubmenuId::TrainerWeapons;
        menu.set_active_subtab(2);
        assert!(menu.items.iter().any(|it| matches!(
            it.action,
            ItemAction::Trainer(crate::trainer_ui::TrainerAction::SetFunGunMode(1))
        )));
        let _ = crate::trainer_ui::execute_trainer_action(
            crate::trainer_ui::TrainerAction::SetFunGunMode(1),
            0,
            &mut menu.trainer,
        );
        assert_eq!(menu.trainer.fun_gun_idx, 1);
        let _ = crate::trainer_ui::execute_trainer_action(
            crate::trainer_ui::TrainerAction::SetFunGunMode(0),
            0,
            &mut menu.trainer,
        );
        assert_eq!(menu.trainer.fun_gun_idx, 0);

        // Left/Right switches inner tabs on non-stepper rows (submenu/toggle/action), fresh press only,
        // while still stepping segmented/value/slider controls on adjustable rows.
        menu.submenu = SubmenuId::TrainerHome;
        menu.set_active_subtab(0);
        menu.rebuild_items();
        menu.cursor = 0;
        menu.snap_cursor_to_selectable(1);
        assert!(!menu.selected_consumes_left_right());
        let _ = menu.navigate_lr(1, false);
        assert_eq!(menu.active_subtab(), 0, "held repeat must not strobe inner tabs");
        let _ = menu.navigate_lr(1, true);
        assert_eq!(menu.active_subtab(), 1);
        let _ = menu.navigate_lr(-1, true);
        assert_eq!(menu.active_subtab(), 0);
        let _ = menu.navigate_lr(-1, true);
        assert_eq!(menu.active_subtab(), 3);

        menu.submenu = SubmenuId::TrainerVehicleCustoms;
        menu.set_active_subtab(1);
        menu.rebuild_items();
        let pwr_idx = menu
            .items
            .iter()
            .position(|it| {
                it.action == ItemAction::Trainer(crate::trainer_ui::TrainerAction::CycleVehPowerMult)
            })
            .expect("Power Multiplier row missing");
        menu.cursor = pwr_idx;
        assert!(menu.selected_consumes_left_right());
        let prev_pwr = menu.trainer.veh_power_idx;
        let _ = menu.navigate_lr(1, true);
        assert_eq!(menu.active_subtab(), 1, "Left/Right on stepper must not switch tabs");
        assert_ne!(menu.trainer.veh_power_idx, prev_pwr, "Left/Right on stepper must adjust value");

        // Headlights & High Beams toggles exposed in Vehicle Customs > Controls tab (tab 3).
        menu.set_active_subtab(3);
        assert!(menu.items.iter().any(|it| {
            it.action == ItemAction::Trainer(crate::trainer_ui::TrainerAction::ToggleVehHeadlights)
        }));
        assert!(menu.items.iter().any(|it| {
            it.action == ItemAction::Trainer(crate::trainer_ui::TrainerAction::ToggleVehHighBeams)
        }));

        // Registered Ride keyboard + controller hotkey rows exposed in HudThemes.
        menu.submenu = SubmenuId::HudThemes;
        menu.rebuild_items();
        assert!(
            menu.items
                .iter()
                .any(|it| it.action == ItemAction::CycleDeliverVehHotkey)
        );
        assert!(
            menu.items
                .iter()
                .any(|it| it.action == ItemAction::BindDeliverVehPad)
        );
        m0_trainer_engine::reset_all_to_vanilla();
    }
}
