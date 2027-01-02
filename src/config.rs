//! M0 Mod Menu — Persistent configuration (`Larp\M0ModMenu\M0Config.ini`), active profile tracking
//! (`Template` vs `Custom` vs `Slot 1..5`), 5 user-saveable custom preset slots, universal PC
//! hardware auto-detection & auto-tuning (NVIDIA Blackwell/Ada/Ampere/Turing, AMD RDNA, Intel Arc,
//! VRAM tiers, CPU core/hybrid topology, system RAM, monitor resolution/Hz), atomic Windows file
//! replacement, and signature neon-glass visual themes.

use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Rgba {
    pub const fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeId {
    M0Neon = 0,
    CyanCyber = 1,
    ViceMagenta = 2,
    MidnightViolet = 3,
    EmeraldStealth = 4,
}

impl ThemeId {
    pub const ALL: [ThemeId; 5] = [
        ThemeId::M0Neon,
        ThemeId::CyanCyber,
        ThemeId::ViceMagenta,
        ThemeId::MidnightViolet,
        ThemeId::EmeraldStealth,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::M0Neon => "M0 Neon",
            Self::CyanCyber => "Cyan Cyber",
            Self::ViceMagenta => "Vice Magenta",
            Self::MidnightViolet => "Midnight Violet",
            Self::EmeraldStealth => "Emerald Stealth",
        }
    }

    pub fn from_name(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "cyan" | "cyan cyber" | "1" => Self::CyanCyber,
            "vice" | "vice magenta" | "magenta" | "2" => Self::ViceMagenta,
            "violet" | "midnight violet" | "3" => Self::MidnightViolet,
            "emerald" | "emerald stealth" | "green" | "4" => Self::EmeraldStealth,
            _ => Self::M0Neon,
        }
    }

    pub fn next(self, delta: i32) -> Self {
        let idx = (self as i32 + delta).rem_euclid(Self::ALL.len() as i32) as usize;
        Self::ALL[idx]
    }

    pub fn palette(self) -> ThemePalette {
        match self {
            Self::M0Neon => ThemePalette {
                banner_left: Rgba::new(0, 174, 232, 246),
                banner_right: Rgba::new(222, 26, 142, 246),
                accent: Rgba::new(24, 224, 255, 255),
                accent_dim: Rgba::new(28, 56, 86, 224),
                selection_bg: Rgba::new(240, 249, 255, 246),
                selection_text: Rgba::new(9, 13, 24, 255),
                body_bg: Rgba::new(8, 10, 18, 232),
                card_bg: Rgba::new(10, 12, 22, 236),
                footer_bg: Rgba::new(194, 28, 132, 242),
                border: Rgba::new(52, 198, 242, 185),
            },
            Self::CyanCyber => ThemePalette {
                banner_left: Rgba::new(0, 148, 224, 245),
                banner_right: Rgba::new(20, 226, 206, 245),
                accent: Rgba::new(36, 218, 248, 255),
                accent_dim: Rgba::new(14, 72, 98, 220),
                selection_bg: Rgba::new(236, 248, 255, 244),
                selection_text: Rgba::new(8, 16, 24, 255),
                body_bg: Rgba::new(8, 12, 18, 226),
                card_bg: Rgba::new(10, 15, 23, 232),
                footer_bg: Rgba::new(14, 152, 214, 240),
                border: Rgba::new(42, 188, 230, 180),
            },
            Self::ViceMagenta => ThemePalette {
                banner_left: Rgba::new(214, 28, 134, 245),
                banner_right: Rgba::new(112, 54, 242, 245),
                accent: Rgba::new(255, 86, 182, 255),
                accent_dim: Rgba::new(92, 22, 68, 220),
                selection_bg: Rgba::new(255, 240, 249, 244),
                selection_text: Rgba::new(24, 8, 22, 255),
                body_bg: Rgba::new(12, 8, 18, 228),
                card_bg: Rgba::new(16, 10, 24, 234),
                footer_bg: Rgba::new(196, 36, 144, 240),
                border: Rgba::new(238, 86, 184, 185),
            },
            Self::MidnightViolet => ThemePalette {
                banner_left: Rgba::new(72, 46, 204, 245),
                banner_right: Rgba::new(148, 72, 248, 245),
                accent: Rgba::new(172, 122, 255, 255),
                accent_dim: Rgba::new(50, 32, 108, 220),
                selection_bg: Rgba::new(242, 238, 255, 244),
                selection_text: Rgba::new(14, 10, 28, 255),
                body_bg: Rgba::new(9, 8, 18, 228),
                card_bg: Rgba::new(12, 11, 24, 234),
                footer_bg: Rgba::new(98, 56, 214, 240),
                border: Rgba::new(150, 108, 246, 185),
            },
            Self::EmeraldStealth => ThemePalette {
                banner_left: Rgba::new(12, 142, 92, 245),
                banner_right: Rgba::new(42, 214, 148, 245),
                accent: Rgba::new(66, 236, 166, 255),
                accent_dim: Rgba::new(14, 72, 52, 220),
                selection_bg: Rgba::new(236, 255, 246, 244),
                selection_text: Rgba::new(6, 22, 14, 255),
                body_bg: Rgba::new(7, 13, 11, 226),
                card_bg: Rgba::new(9, 17, 14, 232),
                footer_bg: Rgba::new(18, 152, 98, 240),
                border: Rgba::new(58, 210, 148, 180),
            },
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ThemePalette {
    pub banner_left: Rgba,
    pub banner_right: Rgba,
    pub accent: Rgba,
    pub accent_dim: Rgba,
    pub selection_bg: Rgba,
    pub selection_text: Rgba,
    pub body_bg: Rgba,
    pub card_bg: Rgba,
    pub footer_bg: Rgba,
    pub border: Rgba,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    English = 0,
    Turkish = 1,
    Chinese = 2,
}

impl Language {
    pub const ALL: [Language; 3] = [Language::English, Language::Turkish, Language::Chinese];

    pub fn name(self) -> &'static str {
        match self {
            Self::English => "English",
            Self::Turkish => "Türkçe",
            Self::Chinese => "简体中文",
        }
    }

    pub fn ini_val(self) -> &'static str {
        match self {
            Self::English => "en",
            Self::Turkish => "tr",
            Self::Chinese => "zh-cn",
        }
    }

    pub fn from_name(s: &str) -> Self {
        match s.trim().to_lowercase().as_str() {
            "tr" | "turkish" | "türkçe" | "turkce" | "1" => Self::Turkish,
            "zh" | "zh-cn" | "zh_cn" | "cn" | "chinese" | "简体中文" | "中文" | "2" => {
                Self::Chinese
            }
            _ => Self::English,
        }
    }

    pub fn next(self, delta: i32) -> Self {
        let idx = (self as i32 + delta).rem_euclid(Self::ALL.len() as i32) as usize;
        Self::ALL[idx]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HudCorner {
    BottomLeft = 0,
    TopRight = 1,
    BottomRight = 2,
    TopLeft = 3,
}

impl HudCorner {
    pub const ALL: [HudCorner; 4] = [
        HudCorner::BottomLeft,
        HudCorner::TopRight,
        HudCorner::BottomRight,
        HudCorner::TopLeft,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::BottomLeft => "Bottom-Left",
            Self::TopRight => "Top-Right",
            Self::BottomRight => "Bottom-Right",
            Self::TopLeft => "Top-Left",
        }
    }

    pub fn from_name(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "top-right" | "topright" | "1" => Self::TopRight,
            "bottom-right" | "bottomright" | "2" => Self::BottomRight,
            "top-left" | "topleft" | "3" => Self::TopLeft,
            _ => Self::BottomLeft,
        }
    }

    pub fn next(self, delta: i32) -> Self {
        let idx = (self as i32 + delta).rem_euclid(Self::ALL.len() as i32) as usize;
        Self::ALL[idx]
    }
}

/// Resolution-aware in-game overlay UI scale (auto-compacts on 4K displays and preserves aspect
/// ratio on 21:9 / 32:9 ultrawide monitors while keeping HUD & toasts anchored to screen corners).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiScaleMode {
    Auto = 0,
    Scale50 = 1,
    Scale65 = 2,
    Scale75 = 3,
    Scale85 = 4,
    Scale100 = 5,
    Scale115 = 6,
}

impl UiScaleMode {
    pub const ALL: [UiScaleMode; 7] = [
        UiScaleMode::Auto,
        UiScaleMode::Scale50,
        UiScaleMode::Scale65,
        UiScaleMode::Scale75,
        UiScaleMode::Scale85,
        UiScaleMode::Scale100,
        UiScaleMode::Scale115,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Auto => "Auto (4K Fit)",
            Self::Scale50 => "50% (1:1 4K)",
            Self::Scale65 => "65% Compact",
            Self::Scale75 => "75% Sleek",
            Self::Scale85 => "85% Medium",
            Self::Scale100 => "100% Default",
            Self::Scale115 => "115% Large",
        }
    }

    pub fn ini_val(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Scale50 => "50",
            Self::Scale65 => "65",
            Self::Scale75 => "75",
            Self::Scale85 => "85",
            Self::Scale100 => "100",
            Self::Scale115 => "115",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "50" | "50%" | "1" => Self::Scale50,
            "65" | "65%" | "2" => Self::Scale65,
            "75" | "75%" | "3" => Self::Scale75,
            "85" | "85%" | "4" => Self::Scale85,
            "100" | "100%" | "5" => Self::Scale100,
            "115" | "115%" | "6" => Self::Scale115,
            _ => Self::Auto,
        }
    }

    pub fn next(self, delta: i32) -> Self {
        let idx = (self as i32 + delta).rem_euclid(Self::ALL.len() as i32) as usize;
        Self::ALL[idx]
    }

    /// Relative scale multiplier applied on top of uniform `min(back_w/1920, back_h/1080)`.
    /// On 4K+ (`back_h >= 1800`, e.g. `3840x2160` or `5120x2160`), `Auto` automatically uses `0.75`
    /// so the menu never looks oversized, while 1440p ultrawide (`3440x1440`) stays crisp at `1.0`.
    pub fn effective_factor(self, _back_w: u32, back_h: u32) -> f32 {
        match self {
            Self::Auto => {
                if back_h >= 1800 {
                    0.75
                } else {
                    1.0
                }
            }
            Self::Scale50 => 0.50,
            Self::Scale65 => 0.65,
            Self::Scale75 => 0.75,
            Self::Scale85 => 0.85,
            Self::Scale100 => 1.00,
            Self::Scale115 => 1.15,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProcessPrio {
    Normal = 0,
    AboveNormal = 1,
    High = 2,
}

impl ProcessPrio {
    pub fn name(self) -> &'static str {
        match self {
            Self::Normal => "Normal",
            Self::AboveNormal => "Above Normal",
            Self::High => "High",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "high" | "2" => Self::High,
            "normal" | "0" => Self::Normal,
            _ => Self::AboveNormal,
        }
    }

    pub fn next(self, delta: i32) -> Self {
        let v = (self as i32 + delta).rem_euclid(3);
        match v {
            0 => Self::Normal,
            2 => Self::High,
            _ => Self::AboveNormal,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompilerThrottle {
    Off = 0,
    BelowNormal = 1,
    Lowest = 2,
    WarmupBoost = 3,
}

impl CompilerThrottle {
    pub fn name(self) -> &'static str {
        match self {
            Self::Off => "Auto",
            Self::BelowNormal => "Below (-1)",
            Self::Lowest => "Lowest (-2)",
            Self::WarmupBoost => "Warmup (+1)",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "below" | "belownormal" | "1" => Self::BelowNormal,
            "lowest" | "2" => Self::Lowest,
            "warmup" | "boost" | "warmupboost" | "3" => Self::WarmupBoost,
            _ => Self::Off,
        }
    }

    pub fn next(self, delta: i32) -> Self {
        let v = (self as i32 + delta).rem_euclid(4);
        match v {
            1 => Self::BelowNormal,
            2 => Self::Lowest,
            3 => Self::WarmupBoost,
            _ => Self::Off,
        }
    }
}

/// Larp CPU affinity mode (`LARP_CORES`: `fast`, `free`, `title`, `ccd`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoresMode {
    Fast = 0,
    Free = 1,
    Title = 2,
    Ccd = 3,
}

impl CoresMode {
    pub fn name(self) -> &'static str {
        match self {
            Self::Fast => "Fast Cores",
            Self::Free => "OS Scheduler",
            Self::Title => "Console Masks",
            Self::Ccd => "First CCD",
        }
    }

    pub fn env_val(self) -> &'static str {
        match self {
            Self::Fast => "fast",
            Self::Free => "free",
            Self::Title => "title",
            Self::Ccd => "ccd",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "free" | "1" => Self::Free,
            "title" | "2" => Self::Title,
            "ccd" | "first ccd" | "3" => Self::Ccd,
            _ => Self::Fast,
        }
    }

    pub fn next(self, delta: i32) -> Self {
        match (self as i32 + delta).rem_euclid(4) {
            1 => Self::Free,
            2 => Self::Title,
            3 => Self::Ccd,
            _ => Self::Fast,
        }
    }
}

/// LarpCity v1.2.4 descriptor-heap lock striping (`LARP_DESCRIPTOR_STRIPES`: 0=64, 1=1024, 2=16384).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DescriptorStripesMode {
    Default64 = 0,
    Medium1024 = 1,
    High16384 = 2,
}

impl DescriptorStripesMode {
    pub fn name(self) -> &'static str {
        match self {
            Self::Default64 => "Default (64)",
            Self::Medium1024 => "1024 Locks",
            Self::High16384 => "16384 Locks",
        }
    }

    pub fn env_val(self) -> Option<&'static str> {
        match self {
            Self::Default64 => None,
            Self::Medium1024 => Some("1"),
            Self::High16384 => Some("2"),
        }
    }

    pub fn ini_val(self) -> &'static str {
        match self {
            Self::Default64 => "0",
            Self::Medium1024 => "1",
            Self::High16384 => "2",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "1" | "1024" | "medium" => Self::Medium1024,
            "2" | "16384" | "high" => Self::High16384,
            _ => Self::Default64,
        }
    }

    pub fn next(self, delta: i32) -> Self {
        match (self as i32 + delta).rem_euclid(3) {
            1 => Self::Medium1024,
            2 => Self::High16384,
            _ => Self::Default64,
        }
    }
}

/// LarpCity FSR Frame Generation version pin (`LARP_FSR_FG_VERSION` / `fsr_fg_version`).
/// Supports AMD FidelityFX SDK v2.4.0 (`4.0.2`, `3.1.6`) as well as older SDKs (`4.0.1`, `4.0`, `3.1`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FsrFgVersionMode {
    Auto = 0,
    V402 = 1,
    V401 = 2,
    V40 = 3,
    V316 = 4,
    V31 = 5,
}

impl FsrFgVersionMode {
    pub fn name(self) -> &'static str {
        match self {
            Self::Auto => "Auto (Newest)",
            Self::V402 => "4.0.2 (SDK 2.4)",
            Self::V401 => "4.0.1",
            Self::V40 => "4.0",
            Self::V316 => "3.1.6 (Compat)",
            Self::V31 => "3.1 (RX 9000 Fix)",
        }
    }

    pub fn env_val(self) -> Option<&'static str> {
        match self {
            Self::Auto => None,
            Self::V402 => Some("4.0.2"),
            Self::V401 => Some("4.0.1"),
            Self::V40 => Some("4.0"),
            Self::V316 => Some("3.1.6"),
            Self::V31 => Some("3.1"),
        }
    }

    pub fn ini_val(self) -> &'static str {
        self.env_val().unwrap_or("default")
    }

    pub fn from_str(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "4.0.2" | "v402" => Self::V402,
            "4.0.1" | "v401" => Self::V401,
            "4.0" | "4" | "v40" | "2" => Self::V40,
            "3.1.6" | "v316" => Self::V316,
            "3.1" | "3" | "v31" | "1" => Self::V31,
            _ => Self::Auto,
        }
    }

    pub fn next(self, delta: i32) -> Self {
        match (self as i32 + delta).rem_euclid(6) {
            1 => Self::V402,
            2 => Self::V401,
            3 => Self::V40,
            4 => Self::V316,
            5 => Self::V31,
            _ => Self::Auto,
        }
    }
}

/// LarpCity upscaler backend selection (`LARP_UPSCALER`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpscalerChoiceMode {
    Auto = 0,
    Fsr = 1,
    DittoSr = 2,
    Dlss = 3,
    Off = 4,
}

impl UpscalerChoiceMode {
    pub fn name(self) -> &'static str {
        match self {
            Self::Auto => "Auto (GPU)",
            Self::Fsr => "AMD FSR (4.1 / 3.1)",
            Self::DittoSr => "DittoSR",
            Self::Dlss => "NVIDIA DLSS",
            Self::Off => "Off (Title TAA2)",
        }
    }

    pub fn env_val(self) -> Option<&'static str> {
        match self {
            Self::Auto => None,
            Self::Fsr => Some("fsr"),
            Self::DittoSr => Some("dittosr"),
            Self::Dlss => Some("dlss"),
            Self::Off => Some("off"),
        }
    }

    pub fn ini_val(self) -> &'static str {
        self.env_val().unwrap_or("auto")
    }

    pub fn from_str(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "fsr" | "2" => Self::Fsr,
            "dittosr" | "ditto" | "3" => Self::DittoSr,
            "dlss" | "1" => Self::Dlss,
            "off" | "0" | "taa" | "taa2" => Self::Off,
            _ => Self::Auto,
        }
    }

    pub fn next_for_vendor(self, delta: i32, is_nvidia: bool) -> Self {
        let opts: &[Self] = if is_nvidia {
            &[Self::Auto, Self::Dlss, Self::Fsr, Self::DittoSr, Self::Off]
        } else {
            &[Self::Auto, Self::Fsr, Self::DittoSr, Self::Off]
        };
        let pos = opts.iter().position(|&x| x == self).unwrap_or(0) as i32;
        opts[(pos + delta).rem_euclid(opts.len() as i32) as usize]
    }
}

/// LarpCity / VODKA Frame Generator backend selection (`LARP_FRAME_GENERATOR`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameGeneratorChoiceMode {
    Auto = 0,
    Fsr = 1,
    Mvfg = 2,
    Ditto = 3,
    Dlss = 4,
    Xess = 5,
}

impl FrameGeneratorChoiceMode {
    pub fn name(self) -> &'static str {
        match self {
            Self::Auto => "Auto (GPU)",
            Self::Fsr => "AMD FSR FG",
            Self::Mvfg => "Larp MVFG (Any GPU)",
            Self::Ditto => "DittoSR FG",
            Self::Dlss => "NVIDIA DLSS-G",
            Self::Xess => "Intel XeSS 3 FG",
        }
    }

    pub fn env_val(self) -> Option<&'static str> {
        match self {
            Self::Auto => None,
            Self::Fsr => Some("fsr"),
            Self::Mvfg => Some("mvfg"),
            Self::Ditto => Some("ditto"),
            Self::Dlss => Some("dlss"),
            Self::Xess => Some("xess"),
        }
    }

    pub fn ini_val(self) -> &'static str {
        self.env_val().unwrap_or("auto")
    }

    pub fn from_str(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "fsr" | "2" => Self::Fsr,
            "mvfg" | "3" => Self::Mvfg,
            "ditto" | "dittosr" | "4" => Self::Ditto,
            "dlss" | "dlssg" | "1" => Self::Dlss,
            "xess" | "xefg" | "5" => Self::Xess,
            _ => Self::Auto,
        }
    }

    pub fn next_for_vendor(self, delta: i32, supports_dlss_fg: bool) -> Self {
        let opts: &[Self] = if supports_dlss_fg {
            &[
                Self::Auto,
                Self::Dlss,
                Self::Xess,
                Self::Fsr,
                Self::Mvfg,
                Self::Ditto,
            ]
        } else {
            &[Self::Auto, Self::Xess, Self::Fsr, Self::Mvfg, Self::Ditto]
        };
        let pos = opts.iter().position(|&x| x == self).unwrap_or(0) as i32;
        opts[(pos + delta).rem_euclid(opts.len() as i32) as usize]
    }
}

/// Larp parallel render-phase recording threads (`LARP_SUBRENDER_WORKERS`: 2..8).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubrenderWorkersMode {
    Auto = 0,
    Five = 1,
    Six = 2,
    Seven = 3,
    Eight = 4,
    Two = 5,
    Three = 6,
    Four = 7,
}

impl SubrenderWorkersMode {
    pub fn name(self) -> &'static str {
        match self {
            Self::Auto => "Auto (8)",
            Self::Two => "2 (6C Safe)",
            Self::Three => "3 (6C Fit)",
            Self::Four => "4 Workers",
            Self::Five => "5 (Stock)",
            Self::Six => "6 Workers",
            Self::Seven => "7 Workers",
            Self::Eight => "8 (Max)",
        }
    }

    pub fn env_val(self) -> Option<&'static str> {
        match self {
            Self::Auto => None,
            Self::Two => Some("2"),
            Self::Three => Some("3"),
            Self::Four => Some("4"),
            Self::Five => Some("5"),
            Self::Six => Some("6"),
            Self::Seven => Some("7"),
            Self::Eight => Some("8"),
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "2" | "two" => Self::Two,
            "3" | "three" => Self::Three,
            "4" | "four" => Self::Four,
            "5" | "five" => Self::Five,
            "6" | "six" => Self::Six,
            "7" | "seven" => Self::Seven,
            "8" | "eight" => Self::Eight,
            _ => Self::Auto,
        }
    }

    pub fn next(self, delta: i32) -> Self {
        const ORDER: &[SubrenderWorkersMode] = &[
            SubrenderWorkersMode::Auto,
            SubrenderWorkersMode::Two,
            SubrenderWorkersMode::Three,
            SubrenderWorkersMode::Four,
            SubrenderWorkersMode::Five,
            SubrenderWorkersMode::Six,
            SubrenderWorkersMode::Seven,
            SubrenderWorkersMode::Eight,
        ];
        let pos = ORDER.iter().position(|&x| x == self).unwrap_or(0) as i32;
        ORDER[(pos + delta).rem_euclid(ORDER.len() as i32) as usize]
    }
}

/// Larp pipeline compiler worker setting (`LARP_PRELOAD_THREADS`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreloadThreadsMode {
    Auto = 0,
    Low = 1,
    Medium = 2,
    High = 3,
    Max = 4,
    Fixed2 = 5,
    Fixed4 = 6,
}

impl PreloadThreadsMode {
    pub fn name(self) -> &'static str {
        match self {
            Self::Auto => "Auto (Smart)",
            Self::Low => "Low (25%)",
            Self::Medium => "Medium (50%)",
            Self::High => "High (75%)",
            Self::Max => "Max (100%)",
            Self::Fixed2 => "2 Workers",
            Self::Fixed4 => "4 Workers",
        }
    }

    pub fn env_val(self) -> Option<&'static str> {
        match self {
            Self::Auto => None,
            Self::Low => Some("low"),
            Self::Medium => Some("medium"),
            Self::High => Some("high"),
            Self::Max => Some("max"),
            Self::Fixed2 => Some("2"),
            Self::Fixed4 => Some("4"),
        }
    }

    pub fn ini_val(self) -> &'static str {
        self.env_val().unwrap_or("auto")
    }

    pub fn from_str(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "auto" | "default" => Self::Auto,
            "low" => Self::Low,
            "medium" | "med" => Self::Medium,
            "high" => Self::High,
            "max" | "full" => Self::Max,
            "2" => Self::Fixed2,
            "4" => Self::Fixed4,
            _ => Self::Auto,
        }
    }

    pub fn next(self, delta: i32) -> Self {
        match (self as i32 + delta).rem_euclid(7) {
            0 => Self::Auto,
            1 => Self::Low,
            2 => Self::Medium,
            3 => Self::High,
            4 => Self::Max,
            5 => Self::Fixed2,
            _ => Self::Fixed4,
        }
    }
}

/// Larp VRAM alias pool sharing (`LARP_ALIAS_SHARE`: auto / 1 / 0).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AliasShareMode {
    Auto = 0,
    Shared = 1,
    Dedicated = 2,
}

impl AliasShareMode {
    pub fn name(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::Shared => "Shared",
            Self::Dedicated => "Dedicated",
        }
    }

    pub fn env_val(self) -> Option<&'static str> {
        match self {
            Self::Auto => None,
            Self::Shared => Some("1"),
            Self::Dedicated => Some("0"),
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "1" | "shared" | "on" => Self::Shared,
            "0" | "dedicated" | "off" => Self::Dedicated,
            _ => Self::Auto,
        }
    }

    pub fn next(self, delta: i32) -> Self {
        match (self as i32 + delta).rem_euclid(3) {
            1 => Self::Shared,
            2 => Self::Dedicated,
            _ => Self::Auto,
        }
    }
}

/// NVIDIA NGX DLSS model preset (`LARP_DLSS_PRESET`, Larp v1.3.1 accepts A..O / 0..15).
/// `ModelK` (DLSS 4 Transformer) delivers crispest Right-Stick camera motion on Quality/Balanced/DLAA
/// with far less temporal ghosting/blur than `ModelM` (which targets Performance/Ultra-Performance).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DlssPresetMode {
    ModelK = 0,
    ModelM = 1,
    ModelL = 2,
    ModelJ = 3,
    ModelF = 4,
    ModelE = 5,
    Auto = 6,
}

impl DlssPresetMode {
    pub fn name(self) -> &'static str {
        match self {
            Self::ModelK => "K (DLSS 4 Sharp)",
            Self::ModelM => "M (DLSS 4.5 Perf)",
            Self::ModelL => "L (DLSS 4.5 UPerf)",
            Self::ModelJ => "J (DLSS 4 Alt)",
            Self::ModelF => "F (DLSS 3.7 CNN)",
            Self::ModelE => "E (DLSS 3 CNN)",
            Self::Auto => "Auto (NGX / Opti)",
        }
    }

    pub fn env_val(self) -> &'static str {
        match self {
            Self::ModelK => "k",
            Self::ModelM => "m",
            Self::ModelL => "l",
            Self::ModelJ => "j",
            Self::ModelF => "f",
            Self::ModelE => "e",
            Self::Auto => "default",
        }
    }

    /// Returns `None` for `Auto` so `LARP_DLSS_PRESET` stays unset (ideal for OptiScaler or stock NGX).
    pub fn env_val_opt(self) -> Option<&'static str> {
        match self {
            Self::Auto => None,
            other => Some(other.env_val()),
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "k" | "11" => Self::ModelK,
            "m" | "13" => Self::ModelM,
            "l" | "12" => Self::ModelL,
            "j" | "10" => Self::ModelJ,
            "f" | "6" => Self::ModelF,
            "e" | "5" => Self::ModelE,
            "auto" | "default" | "0" => Self::Auto,
            _ => Self::ModelK,
        }
    }

    pub fn next(self, delta: i32) -> Self {
        match (self as i32 + delta).rem_euclid(7) {
            1 => Self::ModelM,
            2 => Self::ModelL,
            3 => Self::ModelJ,
            4 => Self::ModelF,
            5 => Self::ModelE,
            6 => Self::Auto,
            _ => Self::ModelK,
        }
    }
}

/// Larp startup window mode (`LARP_DISPLAY_MODE`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DisplayModeOpt {
    Borderless = 0,
    Fullscreen = 1,
    Windowed = 2,
}

impl DisplayModeOpt {
    pub fn name(self) -> &'static str {
        match self {
            Self::Borderless => "Borderless",
            Self::Fullscreen => "Fullscreen",
            Self::Windowed => "Windowed",
        }
    }

    pub fn env_val(self) -> &'static str {
        match self {
            Self::Borderless => "borderless",
            Self::Fullscreen => "fullscreen",
            Self::Windowed => "windowed",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "fullscreen" | "1" => Self::Fullscreen,
            "windowed" | "2" => Self::Windowed,
            _ => Self::Borderless,
        }
    }

    pub fn next(self, delta: i32) -> Self {
        match (self as i32 + delta).rem_euclid(3) {
            1 => Self::Fullscreen,
            2 => Self::Windowed,
            _ => Self::Borderless,
        }
    }
}

/// Larp in-game button prompt style (`LARP_PROMPTS`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PromptsModeOpt {
    Auto = 0,
    Keys = 1,
    PlayStation = 2,
    Xbox = 3,
}

impl PromptsModeOpt {
    pub fn name(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::Keys => "PC Keys",
            Self::PlayStation => "PlayStation",
            Self::Xbox => "Xbox",
        }
    }

    pub fn env_val(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Keys => "keys",
            Self::PlayStation => "playstation",
            Self::Xbox => "xbox",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "keys" | "keycaps" | "kb" | "1" => Self::Keys,
            "playstation" | "ps" | "dualsense" | "2" => Self::PlayStation,
            "xbox" | "3" => Self::Xbox,
            _ => Self::Auto,
        }
    }

    pub fn next(self, delta: i32) -> Self {
        match (self as i32 + delta).rem_euclid(4) {
            1 => Self::Keys,
            2 => Self::PlayStation,
            3 => Self::Xbox,
            _ => Self::Auto,
        }
    }
}

/// Larp v1.1.8 borderless presentation flip mode (`LARP_BORDERLESS_COMPOSED` / `LARP_BORDERLESS_EXACT`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BorderlessFlipMode {
    Auto = 0,
    ComposedDsc = 1,
    ExactVrr = 2,
}

impl BorderlessFlipMode {
    pub fn name(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::ComposedDsc => "Composed (DSC)",
            Self::ExactVrr => "Exact (VRR)",
        }
    }

    pub fn ini_val(self) -> &'static str {
        match self {
            Self::Auto => "default",
            Self::ComposedDsc => "composed",
            Self::ExactVrr => "exact",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "composed" | "dsc" | "1" => Self::ComposedDsc,
            "exact" | "vrr" | "2" => Self::ExactVrr,
            _ => Self::Auto,
        }
    }

    pub fn next(self, delta: i32) -> Self {
        match (self as i32 + delta).rem_euclid(3) {
            1 => Self::ComposedDsc,
            2 => Self::ExactVrr,
            _ => Self::Auto,
        }
    }
}

/// NVIDIA Reflex latency / Frame Warp mode (`LARP_REFLEX` / `LARP_REFLEX2` / `LARP_LATEWARP`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReflexMode {
    Off = 0,
    Reflex1 = 1,
    Reflex2FrameWarp = 2,
}

impl ReflexMode {
    pub fn name(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Reflex1 => "Reflex 1 (Low Latency)",
            Self::Reflex2FrameWarp => "Reflex 2 (Frame Warp)",
        }
    }

    pub fn ini_val(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Reflex1 => "reflex1",
            Self::Reflex2FrameWarp => "reflex2",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "off" | "0" | "disabled" => Self::Off,
            "reflex2" | "2" | "latewarp" | "framewarp" | "frame_warp" => Self::Reflex2FrameWarp,
            "reflex1" | "1" | "on" | "boost" => Self::Reflex1,
            _ => Self::Reflex1,
        }
    }

    pub fn next_for_hw(self, delta: i32, supports_reflex2: bool) -> Self {
        let opts: &[Self] = if supports_reflex2 {
            &[Self::Off, Self::Reflex1, Self::Reflex2FrameWarp]
        } else {
            &[Self::Off, Self::Reflex1]
        };
        let pos = opts.iter().position(|&x| x == self).unwrap_or(0) as i32;
        opts[(pos + delta).rem_euclid(opts.len() as i32) as usize]
    }
}

/// Larp v1.1.7/v1.1.8 menu-hold pipeline compiler priority (`LARP_PIPELINE_HOLD_PRIORITY`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PipelineHoldPrioMode {
    Below = 0,
    Normal = 1,
}

impl PipelineHoldPrioMode {
    pub fn name(self) -> &'static str {
        match self {
            Self::Below => "Below (Smooth PC)",
            Self::Normal => "Normal (+3% Warmup)",
        }
    }

    pub fn env_val(self) -> Option<&'static str> {
        match self {
            Self::Below => None,
            Self::Normal => Some("normal"),
        }
    }

    pub fn ini_val(self) -> &'static str {
        match self {
            Self::Below => "default",
            Self::Normal => "normal",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "normal" | "1" => Self::Normal,
            _ => Self::Below,
        }
    }

    pub fn next(self, delta: i32) -> Self {
        match (self as i32 + delta).rem_euclid(2) {
            1 => Self::Normal,
            _ => Self::Below,
        }
    }
}

/// Live zero-restart DX12 RT-aware post-process clarity shader (SDR + HDR10 + scRGB):
/// range-clamped zero-overshoot detail filter + 2px local structure micro-contrast +
/// RT contact-shadow anchor + specular reflection preservation + perceptual vibrance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NeuralClarityMode {
    Off = 0,
    Natural = 1,
    Crisp = 2,
    Cinematic = 3,
    UltraDetail = 4,
    RtRealism = 5,
}

impl NeuralClarityMode {
    pub fn name(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Natural => "Natural",
            Self::Crisp => "Crisp",
            Self::Cinematic => "Cinematic",
            Self::UltraDetail => "Ultra Detail",
            Self::RtRealism => "RT Realism",
        }
    }

    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Natural,
            2 => Self::Crisp,
            3 => Self::Cinematic,
            4 => Self::UltraDetail,
            5 => Self::RtRealism,
            _ => Self::Off,
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "1" | "natural" => Self::Natural,
            "2" | "crisp" => Self::Crisp,
            "3" | "cinematic" => Self::Cinematic,
            "4" | "ultra" | "ultradetail" => Self::UltraDetail,
            "5" | "rt" | "rtrealism" | "raytracing" => Self::RtRealism,
            _ => Self::Off,
        }
    }

    pub fn next(self, delta: i32) -> Self {
        Self::from_u8((self as i32 + delta).rem_euclid(6) as u8)
    }

    /// `(detail_sharpen, local_structure_contrast, shadow_lift, vibrance)`.
    pub fn shader_params(self) -> Option<[f32; 4]> {
        match self {
            Self::Off => None,
            Self::Natural => Some([0.36, 0.22, 0.055, 0.10]),
            Self::Crisp => Some([0.56, 0.34, 0.075, 0.14]),
            Self::Cinematic => Some([0.42, 0.40, 0.090, 0.22]),
            Self::UltraDetail => Some([0.72, 0.44, 0.060, 0.12]),
            // Tuned specifically for Larp v1.1.8 hardware RT: crisp reflections & deep RTGI
            // contact shadows (restrained shadow lift so shadows stay rich, zero haze!).
            Self::RtRealism => Some([0.54, 0.48, 0.045, 0.18]),
        }
    }
}

/// Curated live DX12 Picture & Visual presets (works across SDR, HDR10 & scRGB on ALL PC ports,
/// in both Full Booster mode and `[F4]` Trainer-Only mode!).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PicturePreset {
    Off = 0,
    Natural = 1,
    CrispNoBlur = 2,
    VividLeonida = 3,
    CinemaHdr = 4,
    NightClarity = 5,
    Custom = 6,
    AutoDayNight = 7,
    PhotorealOvercast = 8,
}

impl PicturePreset {
    pub fn name(self) -> &'static str {
        match self {
            Self::Off => "Off (Vanilla)",
            Self::Natural => "Natural",
            Self::CrispNoBlur => "No Blur + Sharp",
            Self::VividLeonida => "Vivid Leonida",
            Self::CinemaHdr => "Cinema HDR",
            Self::NightClarity => "Night Clarity",
            Self::Custom => "Custom",
            Self::AutoDayNight => "Auto (Day/Night)",
            Self::PhotorealOvercast => "Photoreal Overcast",
        }
    }

    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Natural,
            2 => Self::CrispNoBlur,
            3 => Self::VividLeonida,
            4 => Self::CinemaHdr,
            5 => Self::NightClarity,
            6 => Self::Custom,
            7 => Self::AutoDayNight,
            8 => Self::PhotorealOvercast,
            _ => Self::Off,
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "1" | "natural" => Self::Natural,
            "2" | "crisp" | "noblur" | "crispnoblur" | "no blur + sharp" => Self::CrispNoBlur,
            "3" | "vivid" | "vividleonida" | "vivid leonida" => Self::VividLeonida,
            "4" | "cinema" | "cinemahdr" | "cinema hdr" => Self::CinemaHdr,
            "5" | "night" | "nightclarity" | "night clarity" => Self::NightClarity,
            "6" | "custom" => Self::Custom,
            "7" | "auto" | "autodaynight" | "auto day/night" | "auto (day/night)" | "day/night" => {
                Self::AutoDayNight
            }
            "8" | "photoreal" | "overcast" | "photorealovercast" | "photoreal overcast"
            | "reallife" | "real-life" => Self::PhotorealOvercast,
            _ => Self::Off,
        }
    }

    pub fn next_selectable(self, delta: i32) -> Self {
        const ORDER: [PicturePreset; 8] = [
            PicturePreset::Off,
            PicturePreset::AutoDayNight,
            PicturePreset::Natural,
            PicturePreset::CrispNoBlur,
            PicturePreset::VividLeonida,
            PicturePreset::CinemaHdr,
            PicturePreset::NightClarity,
            PicturePreset::PhotorealOvercast,
        ];
        let base = ORDER.iter().position(|&p| p == self).unwrap_or(0) as i32;
        ORDER[(base + delta).rem_euclid(ORDER.len() as i32) as usize]
    }
}

/// Real-time DX12 Picture & Visual Settings (0 restart, 0.00ms GPU cost when neutral!).
/// Runs identically across SDR, HDR10 (PQ Rec.2020), and scRGB (FP16) on Larp, Darner,
/// Victory, Foxhunter, Vodka, Clancy, and all DX12 GTA VI PC ports.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PictureSettings {
    pub preset: PicturePreset,
    /// Static Luma-Only RCAS sharpening (`0..=100`, zero chroma halos).
    pub sharpen_pct: u8,
    /// Wide 2px micro-contrast / De-Blur detail recovery (`0..=100`).
    pub clarity_pct: u8,
    /// Atmospheric De-Haze / milky fog clearer (`0..=100`).
    pub dehaze_pct: u8,
    /// Highlight-protected exposure / brightness (`-30..=30`).
    pub brightness_pct: i8,
    /// Perceptual S-curve contrast (`-30..=40`).
    pub contrast_pct: i8,
    /// Gamma curve percentage (`70..=140`, `100` = neutral `1.00`).
    pub gamma_pct: u8,
    /// Skin-safe perceptual vibrance (`-40..=60`).
    pub vibrance_pct: i8,
    /// Master color saturation (`-50..=50`).
    pub saturation_pct: i8,
    /// Color temperature / warmth (`-30..=30`, negative cool cyan, positive Vice gold).
    pub temperature_pct: i8,
    /// Shadow lift / deep black anchor (`-20..=40`).
    pub shadow_lift_pct: i8,
    /// Vignette (`-40..=50`; negative removes dark screen-edge vignette, positive adds Cinema vignette).
    pub vignette_pct: i8,
    /// Live 50% Before / After split-screen wipe preview.
    pub split_compare: bool,
}

impl Default for PictureSettings {
    fn default() -> Self {
        Self::from_preset(PicturePreset::Off)
    }
}

impl PictureSettings {
    pub const fn from_preset(preset: PicturePreset) -> Self {
        match preset {
            PicturePreset::Off | PicturePreset::Custom => Self {
                preset,
                sharpen_pct: 0,
                clarity_pct: 0,
                dehaze_pct: 0,
                brightness_pct: 0,
                contrast_pct: 0,
                gamma_pct: 100,
                vibrance_pct: 0,
                saturation_pct: 0,
                temperature_pct: 0,
                shadow_lift_pct: 0,
                vignette_pct: 0,
                split_compare: false,
            },
            PicturePreset::Natural => Self {
                preset,
                sharpen_pct: 30,
                clarity_pct: 20,
                dehaze_pct: 10,
                brightness_pct: 0,
                contrast_pct: 4,
                gamma_pct: 100,
                vibrance_pct: 12,
                saturation_pct: 0,
                temperature_pct: 0,
                shadow_lift_pct: 5,
                vignette_pct: 0,
                split_compare: false,
            },
            PicturePreset::CrispNoBlur => Self {
                preset,
                sharpen_pct: 60,
                clarity_pct: 45,
                dehaze_pct: 20,
                brightness_pct: 0,
                contrast_pct: 6,
                gamma_pct: 100,
                vibrance_pct: 10,
                saturation_pct: 0,
                temperature_pct: 0,
                shadow_lift_pct: 4,
                vignette_pct: -15,
                split_compare: false,
            },
            PicturePreset::VividLeonida => Self {
                preset,
                sharpen_pct: 40,
                clarity_pct: 30,
                dehaze_pct: 20,
                brightness_pct: 2,
                contrast_pct: 10,
                gamma_pct: 100,
                vibrance_pct: 28,
                saturation_pct: 8,
                temperature_pct: 8,
                shadow_lift_pct: 5,
                vignette_pct: -10,
                split_compare: false,
            },
            PicturePreset::CinemaHdr | PicturePreset::AutoDayNight => Self {
                preset,
                sharpen_pct: 35,
                clarity_pct: 35,
                dehaze_pct: 15,
                brightness_pct: 0,
                contrast_pct: 14,
                gamma_pct: 95,
                vibrance_pct: 16,
                saturation_pct: 0,
                temperature_pct: 6,
                shadow_lift_pct: -6,
                vignette_pct: 12,
                split_compare: false,
            },
            PicturePreset::NightClarity => Self {
                preset,
                sharpen_pct: 45,
                clarity_pct: 35,
                dehaze_pct: 25,
                brightness_pct: 8,
                contrast_pct: 6,
                gamma_pct: 110,
                vibrance_pct: 14,
                saturation_pct: 0,
                temperature_pct: 0,
                shadow_lift_pct: 22,
                vignette_pct: -20,
                split_compare: false,
            },
            PicturePreset::PhotorealOvercast => Self {
                preset,
                sharpen_pct: 40,
                clarity_pct: 55,
                dehaze_pct: 25,
                brightness_pct: 4,
                contrast_pct: 16,
                gamma_pct: 96,
                vibrance_pct: -15,
                saturation_pct: -28,
                temperature_pct: -14,
                shadow_lift_pct: -8,
                vignette_pct: 18,
                split_compare: false,
            },
        }
    }

    pub fn apply_preset(&mut self, preset: PicturePreset) {
        let keep_split = self.split_compare;
        *self = Self::from_preset(preset);
        self.split_compare = if preset == PicturePreset::Off {
            false
        } else {
            keep_split
        };
    }

    pub fn night_blend_factor(hour: u8, minute: u8) -> f32 {
        let mins = (hour.min(23) as f32) * 60.0 + (minute.min(59) as f32);
        if (390.0..=1110.0).contains(&mins) {
            0.0
        } else if mins > 1110.0 && mins < 1170.0 {
            let t = ((mins - 1110.0) / 60.0).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        } else if (330.0..390.0).contains(&mins) {
            let t = ((390.0 - mins) / 60.0).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        } else {
            1.0
        }
    }

    pub fn auto_phase_label(clock_hm: Option<(u8, u8)>) -> &'static str {
        let Some((h, m)) = clock_hm else {
            return "Auto (Day Cinema)";
        };
        let t = Self::night_blend_factor(h, m);
        if t <= 0.01 {
            "Auto • Day Cinema"
        } else if t >= 0.99 {
            "Auto • Night Clarity"
        } else if h >= 12 {
            "Auto • Dusk Blend"
        } else {
            "Auto • Dawn Blend"
        }
    }

    pub fn resolve_effective(&self, clock_hm: Option<(u8, u8)>) -> Self {
        if self.preset != PicturePreset::AutoDayNight {
            return *self;
        }
        let t = clock_hm
            .map(|(h, m)| Self::night_blend_factor(h, m))
            .unwrap_or(0.0);
        let day = Self::from_preset(PicturePreset::CinemaHdr);
        let night = Self::from_preset(PicturePreset::NightClarity);
        let lerp_u8 = |a: u8, b: u8| -> u8 {
            ((a as f32) + ((b as f32) - (a as f32)) * t).round().clamp(0.0, 255.0) as u8
        };
        let lerp_i8 = |a: i8, b: i8| -> i8 {
            ((a as f32) + ((b as f32) - (a as f32)) * t).round().clamp(-128.0, 127.0) as i8
        };
        let mut out = Self {
            preset: PicturePreset::AutoDayNight,
            sharpen_pct: lerp_u8(day.sharpen_pct, night.sharpen_pct),
            clarity_pct: lerp_u8(day.clarity_pct, night.clarity_pct),
            dehaze_pct: lerp_u8(day.dehaze_pct, night.dehaze_pct),
            brightness_pct: lerp_i8(day.brightness_pct, night.brightness_pct),
            contrast_pct: lerp_i8(day.contrast_pct, night.contrast_pct),
            gamma_pct: lerp_u8(day.gamma_pct, night.gamma_pct),
            vibrance_pct: lerp_i8(day.vibrance_pct, night.vibrance_pct),
            saturation_pct: lerp_i8(day.saturation_pct, night.saturation_pct),
            temperature_pct: lerp_i8(day.temperature_pct, night.temperature_pct),
            shadow_lift_pct: lerp_i8(day.shadow_lift_pct, night.shadow_lift_pct),
            vignette_pct: lerp_i8(day.vignette_pct, night.vignette_pct),
            split_compare: self.split_compare,
        };
        out.clamp_all();
        out
    }

    pub fn clamp_all(&mut self) {
        self.sharpen_pct = self.sharpen_pct.min(100);
        self.clarity_pct = self.clarity_pct.min(100);
        self.dehaze_pct = self.dehaze_pct.min(100);
        self.brightness_pct = self.brightness_pct.clamp(-30, 30);
        self.contrast_pct = self.contrast_pct.clamp(-30, 40);
        self.gamma_pct = self.gamma_pct.clamp(70, 140);
        self.vibrance_pct = self.vibrance_pct.clamp(-40, 60);
        self.saturation_pct = self.saturation_pct.clamp(-50, 50);
        self.temperature_pct = self.temperature_pct.clamp(-30, 30);
        self.shadow_lift_pct = self.shadow_lift_pct.clamp(-20, 40);
        self.vignette_pct = self.vignette_pct.clamp(-40, 50);
    }

    pub fn is_neutral(&self) -> bool {
        self.sharpen_pct == 0
            && self.clarity_pct == 0
            && self.dehaze_pct == 0
            && self.brightness_pct == 0
            && self.contrast_pct == 0
            && self.gamma_pct == 100
            && self.vibrance_pct == 0
            && self.saturation_pct == 0
            && self.temperature_pct == 0
            && self.shadow_lift_pct == 0
            && self.vignette_pct == 0
    }

    /// Converts live picture settings into the 12-float HLSL constant buffer layout:
    /// `[sharpen, clarity, shadow_lift, vibrance, brightness, contrast, gamma, saturation,
    ///   temperature, dehaze, vignette, split_x]`.
    pub fn to_shader_params(&self) -> [f32; 12] {
        [
            (self.sharpen_pct as f32) * 0.01,
            (self.clarity_pct as f32) * 0.006,
            (self.shadow_lift_pct as f32) * 0.0045,
            (self.vibrance_pct as f32) * 0.01,
            (self.brightness_pct as f32) * 0.01,
            (self.contrast_pct as f32) * 0.01,
            (self.gamma_pct as f32) * 0.01,
            (self.saturation_pct as f32) * 0.01,
            (self.temperature_pct as f32) * 0.01,
            (self.dehaze_pct as f32) * 0.01,
            (self.vignette_pct as f32) * 0.01,
            if self.split_compare { 0.5 } else { 0.0 },
        ]
    }
}

/// Built-in DLSS 5 Neural Rendering profile presets (exact NeuralScreen calibrated sets).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dlss5Profile {
    Faithful = 0,
    Natural = 1,
    Cinematic = 2,
    Overdrive = 3,
    CascadeBalanced = 4,
}

impl Dlss5Profile {
    pub fn name(self) -> &'static str {
        match self {
            Self::Faithful => "Faithful",
            Self::Natural => "Natural",
            Self::Cinematic => "Cinematic",
            Self::Overdrive => "Overdrive",
            Self::CascadeBalanced => "Cascade Balanced",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "0" | "faithful" => Self::Faithful,
            "2" | "cinematic" | "strong" => Self::Cinematic,
            "3" | "overdrive" | "extreme" => Self::Overdrive,
            "4" | "cascade" | "cascadebalanced" | "cascade balanced" | "cascade bal." => {
                Self::CascadeBalanced
            }
            _ => Self::Natural,
        }
    }

    pub fn next(self, delta: i32) -> Self {
        match (self as i32 + delta).rem_euclid(5) {
            0 => Self::Faithful,
            2 => Self::Cinematic,
            3 => Self::Overdrive,
            4 => Self::CascadeBalanced,
            _ => Self::Natural,
        }
    }

    /// `(style, intensity_pct, local_tone_pct, local_structure_pct, skin_structure_pct)`.
    pub fn defaults(self) -> (Dlss5Style, u32, u32, u32, i32) {
        match self {
            Self::Faithful => (Dlss5Style::Default, 70, 25, 75, -100),
            Self::Natural => (Dlss5Style::Natural, 100, 70, 120, 50),
            Self::Cinematic => (Dlss5Style::Cinematic, 100, 115, 155, 100),
            Self::Overdrive => (Dlss5Style::Cinematic, 100, 150, 150, 150),
            Self::CascadeBalanced => (Dlss5Style::Natural, 100, 75, 55, 50),
        }
    }
}

/// DLSS 5 Neural Rendering model preset (`NS_NR_PRESET` / OptiScaler `ModelPreset`).
///
/// `Auto` (0) lets NeuralScreen/NR decide; `OriginalA` (1) forces Preset A; `OptimizedB` (2)
/// forces NR 310.9.16.0 Preset B (FP8 faster model for 2x/3x cascades & Ada/Blackwell).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dlss5NrPreset {
    Auto = 0,
    OriginalA = 1,
    OptimizedB = 2,
}

impl Dlss5NrPreset {
    pub fn name(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::OriginalA => "Preset A (Orig)",
            Self::OptimizedB => "Preset B (FP8)",
        }
    }

    pub fn ini_val(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::OriginalA => "a",
            Self::OptimizedB => "b",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "1" | "a" | "originala" | "preset a" | "preset a (orig)" => Self::OriginalA,
            "2" | "b" | "optimizedb" | "fp8" | "preset b" | "preset b (fp8)" => Self::OptimizedB,
            _ => Self::Auto,
        }
    }

    pub fn next(self, delta: i32) -> Self {
        match (self as i32 + delta).rem_euclid(3) {
            1 => Self::OriginalA,
            2 => Self::OptimizedB,
            _ => Self::Auto,
        }
    }
}

/// Built-in DLSS 5 Neural Rendering look style (`DLSSNR.Style`: 0=Default, 1=Natural, 2=Cinematic).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dlss5Style {
    Default = 0,
    Natural = 1,
    Cinematic = 2,
}

impl Dlss5Style {
    pub fn name(self) -> &'static str {
        match self {
            Self::Default => "Sharp",
            Self::Natural => "Natural",
            Self::Cinematic => "Cinematic",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "0" | "default" => Self::Default,
            "2" | "cinematic" => Self::Cinematic,
            _ => Self::Natural,
        }
    }

    pub fn next(self, delta: i32) -> Self {
        match (self as i32 + delta).rem_euclid(3) {
            0 => Self::Default,
            2 => Self::Cinematic,
            _ => Self::Natural,
        }
    }
}

/// Built-in DLSS 5 HDR10 handling mode (`NS_HDR`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dlss5HdrMode {
    Auto = 0,
    ForceHdr10 = 1,
    ForceSdr = 2,
}

impl Dlss5HdrMode {
    pub fn name(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::ForceHdr10 => "Force HDR10",
            Self::ForceSdr => "Force SDR",
        }
    }

    pub fn ini_val(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::ForceHdr10 => "hdr10",
            Self::ForceSdr => "sdr",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "1" | "hdr" | "hdr10" | "force_hdr10" => Self::ForceHdr10,
            "2" | "sdr" | "force_sdr" => Self::ForceSdr,
            _ => Self::Auto,
        }
    }

    pub fn next(self, delta: i32) -> Self {
        match (self as i32 + delta).rem_euclid(3) {
            1 => Self::ForceHdr10,
            2 => Self::ForceSdr,
            _ => Self::Auto,
        }
    }
}

/// Built-in DLSS 5 GPU architecture spoof mode (`NS_ARCH_SPOOF`) for RTX 40 (Ada) & RTX 30 cards.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dlss5ArchSpoofMode {
    /// Automatic: ON (`NS_ARCH_SPOOF=1`) for RTX 40 / 30 / 20 NVIDIA GPUs, OFF (`0`) for native RTX 50 Blackwell.
    Auto = 0,
    /// Force `NS_ARCH_SPOOF=1` inside the isolated DLSS 5 worker.
    ForceOn = 1,
    /// Force `NS_ARCH_SPOOF=0` (native GPU architecture reported).
    ForceOff = 2,
}

impl Dlss5ArchSpoofMode {
    pub fn name(self) -> &'static str {
        match self {
            Self::Auto => "Auto (RTX 40/30)",
            Self::ForceOn => "Force ON",
            Self::ForceOff => "Force OFF",
        }
    }

    pub fn ini_val(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::ForceOn => "on",
            Self::ForceOff => "off",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "1" | "on" | "true" | "force_on" => Self::ForceOn,
            "2" | "0" | "off" | "false" | "force_off" => Self::ForceOff,
            _ => Self::Auto,
        }
    }

    pub fn next(self, delta: i32) -> Self {
        match (self as i32 + delta).rem_euclid(3) {
            1 => Self::ForceOn,
            2 => Self::ForceOff,
            _ => Self::Auto,
        }
    }
}

/// Built-in DLSS 5 capture backend (`DDA1` hardware-paced 10-bit FP16 vs `WGCW` per-window).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dlss5CaptureMode {
    DdaDisplay = 0,
    WgcWindow = 1,
}

impl Dlss5CaptureMode {
    pub fn name(self) -> &'static str {
        match self {
            Self::DdaDisplay => "DDA 10-bit",
            Self::WgcWindow => "Window WGC",
        }
    }

    pub fn ini_val(self) -> &'static str {
        match self {
            Self::DdaDisplay => "dda",
            Self::WgcWindow => "wgc",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "1" | "wgc" | "window" => Self::WgcWindow,
            _ => Self::DdaDisplay,
        }
    }

    pub fn next(self, delta: i32) -> Self {
        match (self as i32 + delta).rem_euclid(2) {
            1 => Self::WgcWindow,
            _ => Self::DdaDisplay,
        }
    }
}

/// Larp v1.1.12 NVIDIA 616-620 shadow shader replacement (`LARP_NVIDIA_SHADOW_REPLACE`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShadowReplaceMode {
    Auto = 0,
    BlackwellOd = 1,
    FullO3 = 2,
    Off = 3,
}

impl ShadowReplaceMode {
    pub fn name(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::BlackwellOd => "RTX 50 (-Od)",
            Self::FullO3 => "Full (-O3)",
            Self::Off => "Off",
        }
    }

    pub fn env_val(self) -> Option<&'static str> {
        match self {
            Self::Auto => None,
            Self::BlackwellOd => Some("od"),
            Self::FullO3 => Some("o3"),
            Self::Off => Some("0"),
        }
    }

    pub fn ini_val(self) -> &'static str {
        self.env_val().unwrap_or("default")
    }

    pub fn from_str(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "od" | "1" => Self::BlackwellOd,
            "o3" | "2" => Self::FullO3,
            "0" | "off" | "3" => Self::Off,
            _ => Self::Auto,
        }
    }

    pub fn next(self, delta: i32) -> Self {
        match (self as i32 + delta).rem_euclid(4) {
            1 => Self::BlackwellOd,
            2 => Self::FullO3,
            3 => Self::Off,
            _ => Self::Auto,
        }
    }
}

/// Larp v1.1.10+ Mouse camera mode (`LARP_MOUSE_CAMERA`: default is Direct 1:1!).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseCameraMode {
    AutoDirect = 0,
    ForceDirect = 1,
    ClassicStick = 2,
}

impl MouseCameraMode {
    pub fn name(self) -> &'static str {
        match self {
            Self::AutoDirect => "Auto (Direct)",
            Self::ForceDirect => "Force Direct",
            Self::ClassicStick => "Classic Stick",
        }
    }

    pub fn env_val(self) -> Option<&'static str> {
        match self {
            Self::AutoDirect => None,
            Self::ForceDirect => Some("direct"),
            Self::ClassicStick => Some("stick"),
        }
    }

    pub fn ini_val(self) -> &'static str {
        self.env_val().unwrap_or("default")
    }

    pub fn from_str(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "direct" | "1" | "true" | "on" => Self::ForceDirect,
            "stick" | "2" | "classic" => Self::ClassicStick,
            _ => Self::AutoDirect,
        }
    }

    pub fn next(self, delta: i32) -> Self {
        match (self as i32 + delta).rem_euclid(3) {
            1 => Self::ForceDirect,
            2 => Self::ClassicStick,
            _ => Self::AutoDirect,
        }
    }
}

/// Curated built-in smart templates tailored for Larp.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SmartPreset {
    SmartBalanced,
    MaxFpsSeriesS,
    SeriesXBalanced,
    MaxRtDlss5CitySafe,
    MaxRtSeriesS2k,
    MaxRtSeriesX4k,
    MaxRtSeriesS4k,
    MaxVisualsRt,
    Ps5ProQuality,
    LowVramSafe,
    Dlss5Neural,
    StockClean,
}

impl SmartPreset {
    pub const CYCLE_ORDER: [SmartPreset; 12] = [
        SmartPreset::SmartBalanced,
        SmartPreset::MaxFpsSeriesS,
        SmartPreset::SeriesXBalanced,
        SmartPreset::MaxRtDlss5CitySafe,
        SmartPreset::MaxRtSeriesS2k,
        SmartPreset::MaxRtSeriesX4k,
        SmartPreset::MaxRtSeriesS4k,
        SmartPreset::MaxVisualsRt,
        SmartPreset::Ps5ProQuality,
        SmartPreset::LowVramSafe,
        SmartPreset::Dlss5Neural,
        SmartPreset::StockClean,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::SmartBalanced => "Smart Auto-Tuned",
            Self::MaxFpsSeriesS => "Max FPS (Series S 1440p)",
            Self::SeriesXBalanced => "Series X Balanced (1440p)",
            Self::MaxRtDlss5CitySafe => "Max RT — Series X (2K / 1440p)",
            Self::MaxRtSeriesS2k => "Max RT — Series S (2K / 1440p)",
            Self::MaxRtSeriesX4k => "Max RT — Series X (4K / 2160p)",
            Self::MaxRtSeriesS4k => "Max RT — Series S (4K / 2160p)",
            Self::MaxVisualsRt => "Top-Notch Visuals (Ultra RT + Cinema)",
            Self::Ps5ProQuality => "PS5 Pro Quality (12 GB+ RT)",
            Self::LowVramSafe => "Low-VRAM Safe (8-12 GB)",
            Self::Dlss5Neural => "DLSS 5 Neural (No F10 FG)",
            Self::StockClean => "Stock Clean (A/B Compare)",
        }
    }

    pub fn short_tag(self) -> &'static str {
        match self {
            Self::SmartBalanced => "AUTO-TUNED",
            Self::MaxFpsSeriesS => "MAX FPS (S)",
            Self::SeriesXBalanced => "SERIES X BAL",
            Self::MaxRtDlss5CitySafe => "MAX RT X 2K",
            Self::MaxRtSeriesS2k => "MAX RT S 2K",
            Self::MaxRtSeriesX4k => "MAX RT X 4K",
            Self::MaxRtSeriesS4k => "MAX RT S 4K",
            Self::MaxVisualsRt => "TOP VISUALS",
            Self::Ps5ProQuality => "PS5 PRO",
            Self::LowVramSafe => "LOW VRAM",
            Self::Dlss5Neural => "DLSS 5 NEURAL",
            Self::StockClean => "STOCK A/B",
        }
    }
}

/// Tracks whether the user is running a built-in template, a custom tweak, or a saved slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActiveProfile {
    Template(SmartPreset),
    Custom,
    CustomSlot(u8), // 1..=5
}

impl ActiveProfile {
    pub fn badge(self) -> &'static str {
        match self {
            Self::Template(p) => p.short_tag(),
            Self::Custom => "CUSTOM",
            Self::CustomSlot(1) => "CUSTOM #1",
            Self::CustomSlot(2) => "CUSTOM #2",
            Self::CustomSlot(3) => "CUSTOM #3",
            Self::CustomSlot(4) => "CUSTOM #4",
            Self::CustomSlot(_) => "CUSTOM #5",
        }
    }

    pub fn to_ini_str(self) -> &'static str {
        match self {
            Self::Template(SmartPreset::SmartBalanced) => "smart_auto",
            Self::Template(SmartPreset::MaxFpsSeriesS) => "max_fps_s",
            Self::Template(SmartPreset::SeriesXBalanced) => "series_x_bal",
            Self::Template(SmartPreset::MaxRtDlss5CitySafe) => "max_rt_x_2k",
            Self::Template(SmartPreset::MaxRtSeriesS2k) => "max_rt_s_2k",
            Self::Template(SmartPreset::MaxRtSeriesX4k) => "max_rt_x_4k",
            Self::Template(SmartPreset::MaxRtSeriesS4k) => "max_rt_s_4k",
            Self::Template(SmartPreset::MaxVisualsRt) => "max_4k_rt",
            Self::Template(SmartPreset::Ps5ProQuality) => "ps5_pro",
            Self::Template(SmartPreset::LowVramSafe) => "low_vram",
            Self::Template(SmartPreset::Dlss5Neural) => "dlss5_neural",
            Self::Template(SmartPreset::StockClean) => "stock_clean",
            Self::Custom => "custom",
            Self::CustomSlot(1) => "slot_1",
            Self::CustomSlot(2) => "slot_2",
            Self::CustomSlot(3) => "slot_3",
            Self::CustomSlot(4) => "slot_4",
            Self::CustomSlot(_) => "slot_5",
        }
    }

    pub fn from_ini_str(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "smart_auto" => Self::Template(SmartPreset::SmartBalanced),
            "max_fps_s" => Self::Template(SmartPreset::MaxFpsSeriesS),
            "series_x_bal" => Self::Template(SmartPreset::SeriesXBalanced),
            "max_rt_dlss5" | "max_rt_x_2k" => Self::Template(SmartPreset::MaxRtDlss5CitySafe),
            "max_rt_s_2k" => Self::Template(SmartPreset::MaxRtSeriesS2k),
            "max_rt_x_4k" => Self::Template(SmartPreset::MaxRtSeriesX4k),
            "max_rt_s_4k" => Self::Template(SmartPreset::MaxRtSeriesS4k),
            "max_4k_rt" => Self::Template(SmartPreset::MaxVisualsRt),
            "ps5_pro" | "ps5" | "ps5-pro" => Self::Template(SmartPreset::Ps5ProQuality),
            "low_vram" => Self::Template(SmartPreset::LowVramSafe),
            "dlss5_neural" => Self::Template(SmartPreset::Dlss5Neural),
            "stock_clean" => Self::Template(SmartPreset::StockClean),
            "slot_1" => Self::CustomSlot(1),
            "slot_2" => Self::CustomSlot(2),
            "slot_3" => Self::CustomSlot(3),
            "slot_4" => Self::CustomSlot(4),
            "slot_5" => Self::CustomSlot(5),
            _ => Self::Custom,
        }
    }
}

/// Optional Larp F10 `data\7952987A\settings.ini` + launcher console tier sync target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum F10PictureTarget {
    KeepUserCurrent = 0,
    SeriesS1080Quality2xFg = 1,
    SeriesS1440Quality2xFg = 2,
    SeriesX1440Quality2xFg = 3,
    SeriesX4kQuality3xFg = 4,
    SeriesX1440Balanced3xFg = 5,
    SeriesX1440MaxRtDlss5 = 6,
    SeriesS1440MaxRtDlss5 = 7,
    SeriesX4kMaxRtDlss5 = 8,
    SeriesS4kMaxRtDlss5 = 9,
    SeriesX1080Quality2xFg = 10,
    SeriesX1440Dlss5NoFg = 11,
    SeriesS1080NoFg = 12,
    SeriesS1440NoFg = 13,
    SeriesX1080NoFg = 14,
    SeriesX1440NoFg = 15,
    SeriesX4kNoFg = 16,
    SeriesX1080Dlss5NoFg = 17,
    SeriesX4kDlss5NoFg = 18,
}

impl F10PictureTarget {
    pub const CYCLE_ORDER: [F10PictureTarget; 19] = [
        F10PictureTarget::KeepUserCurrent,
        F10PictureTarget::SeriesS1080Quality2xFg,
        F10PictureTarget::SeriesS1080NoFg,
        F10PictureTarget::SeriesS1440Quality2xFg,
        F10PictureTarget::SeriesS1440NoFg,
        F10PictureTarget::SeriesS1440MaxRtDlss5,
        F10PictureTarget::SeriesS4kMaxRtDlss5,
        F10PictureTarget::SeriesX1080Quality2xFg,
        F10PictureTarget::SeriesX1080NoFg,
        F10PictureTarget::SeriesX1440Quality2xFg,
        F10PictureTarget::SeriesX1440NoFg,
        F10PictureTarget::SeriesX1440Balanced3xFg,
        F10PictureTarget::SeriesX1440MaxRtDlss5,
        F10PictureTarget::SeriesX4kQuality3xFg,
        F10PictureTarget::SeriesX4kNoFg,
        F10PictureTarget::SeriesX4kMaxRtDlss5,
        F10PictureTarget::SeriesX1080Dlss5NoFg,
        F10PictureTarget::SeriesX1440Dlss5NoFg,
        F10PictureTarget::SeriesX4kDlss5NoFg,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::KeepUserCurrent => "Keep Current F10",
            Self::SeriesS1080NoFg => "Series S 1080p (No FG)",
            Self::SeriesS1080Quality2xFg => "Series S 1080p + 2x FG",
            Self::SeriesS1440NoFg => "Series S 2K (No FG)",
            Self::SeriesS1440Quality2xFg => "Series S 2K + 2x FG",
            Self::SeriesX1080NoFg => "Series X 1080p (No FG)",
            Self::SeriesX1080Quality2xFg => "Series X 1080p + 2x FG",
            Self::SeriesX1440NoFg => "Series X 2K (No FG)",
            Self::SeriesX1440Quality2xFg => "Series X 2K + 2x FG",
            Self::SeriesX4kNoFg => "Series X 4K (No FG)",
            Self::SeriesX4kQuality3xFg => "Series X 4K + 3x FG",
            Self::SeriesX1440Balanced3xFg => "Series X 2K Bal 3x",
            Self::SeriesX1440MaxRtDlss5 => "Series X 2K MaxRT",
            Self::SeriesS1440MaxRtDlss5 => "Series S 2K MaxRT",
            Self::SeriesX4kMaxRtDlss5 => "Series X 4K MaxRT",
            Self::SeriesS4kMaxRtDlss5 => "Series S 4K MaxRT",
            Self::SeriesX1080Dlss5NoFg => "Series X 1080p DLSS5 (No FG)",
            Self::SeriesX1440Dlss5NoFg => "Series X 2K DLSS5 (No FG)",
            Self::SeriesX4kDlss5NoFg => "Series X 4K DLSS5 (No FG)",
        }
    }

    pub fn target_console(self) -> Option<&'static str> {
        match self {
            Self::KeepUserCurrent => None,
            Self::SeriesS1080NoFg
            | Self::SeriesS1080Quality2xFg
            | Self::SeriesS1440NoFg
            | Self::SeriesS1440Quality2xFg
            | Self::SeriesS1440MaxRtDlss5
            | Self::SeriesS4kMaxRtDlss5 => Some("series-s"),
            Self::SeriesX1080NoFg
            | Self::SeriesX1080Quality2xFg
            | Self::SeriesX1440NoFg
            | Self::SeriesX1440Quality2xFg
            | Self::SeriesX1440Balanced3xFg
            | Self::SeriesX1440MaxRtDlss5
            | Self::SeriesX4kMaxRtDlss5
            | Self::SeriesX4kNoFg
            | Self::SeriesX4kQuality3xFg
            | Self::SeriesX1080Dlss5NoFg
            | Self::SeriesX1440Dlss5NoFg
            | Self::SeriesX4kDlss5NoFg => Some("series-x"),
        }
    }

    pub fn is_series_s(self) -> bool {
        self.target_console() == Some("series-s")
    }

    pub fn target_resolution(self) -> Option<&'static str> {
        match self {
            Self::KeepUserCurrent => None,
            Self::SeriesS1080NoFg
            | Self::SeriesS1080Quality2xFg
            | Self::SeriesX1080NoFg
            | Self::SeriesX1080Quality2xFg
            | Self::SeriesX1080Dlss5NoFg => Some("1920x1080"),
            Self::SeriesS1440NoFg
            | Self::SeriesS1440Quality2xFg
            | Self::SeriesX1440NoFg
            | Self::SeriesX1440Quality2xFg
            | Self::SeriesX1440Balanced3xFg
            | Self::SeriesX1440MaxRtDlss5
            | Self::SeriesS1440MaxRtDlss5
            | Self::SeriesX1440Dlss5NoFg => Some("2560x1440"),
            Self::SeriesX4kNoFg
            | Self::SeriesX4kQuality3xFg
            | Self::SeriesX4kMaxRtDlss5
            | Self::SeriesS4kMaxRtDlss5
            | Self::SeriesX4kDlss5NoFg => Some("3840x2160"),
        }
    }

    pub fn is_dlss5_no_fg(self) -> bool {
        matches!(
            self,
            Self::SeriesX1080Dlss5NoFg | Self::SeriesX1440Dlss5NoFg | Self::SeriesX4kDlss5NoFg
        )
    }

    /// True whenever this F10 picture profile enables Larp's native F10 Frame Generation (`2x`..`4x`).
    pub fn enables_larp_fg(self) -> bool {
        !matches!(
            self,
            Self::KeepUserCurrent
                | Self::SeriesS1080NoFg
                | Self::SeriesS1440NoFg
                | Self::SeriesX1080NoFg
                | Self::SeriesX1440NoFg
                | Self::SeriesX4kNoFg
                | Self::SeriesX1080Dlss5NoFg
                | Self::SeriesX1440Dlss5NoFg
                | Self::SeriesX4kDlss5NoFg
        )
    }

    /// Expected Larp native F10 Frame Generation multiplier (`2`, `3`, or `4`) for this target on `hw`.
    pub fn expected_larp_fg_mult(self, cfg: &BoostConfig, hw: &HardwareProfile) -> Option<u32> {
        if !self.enables_larp_fg() {
            return None;
        }
        let fg_max = if cfg.frame_generator_choice == FrameGeneratorChoiceMode::Fsr
            || (cfg.frame_generator_choice == FrameGeneratorChoiceMode::Xess && !hw.is_intel)
            || (!hw.supports_dlss_fg()
                && cfg.frame_generator_choice == FrameGeneratorChoiceMode::Auto)
        {
            2
        } else {
            cfg.effective_max_fg_mult(hw)
        };
        let mfg_boost_on_high_hz = hw.is_nvidia && fg_max >= 3 && hw.display_hz >= 120;
        let m2 = if mfg_boost_on_high_hz { 3 } else { 2 };
        let m3 = if fg_max >= 3 { 3 } else { 2 };
        let m4 = if fg_max >= 4 { 4 } else if fg_max >= 3 { 3 } else { 2 };
        Some(match self {
            Self::KeepUserCurrent
            | Self::SeriesS1080NoFg
            | Self::SeriesS1440NoFg
            | Self::SeriesX1080NoFg
            | Self::SeriesX1440NoFg
            | Self::SeriesX4kNoFg
            | Self::SeriesX1080Dlss5NoFg
            | Self::SeriesX1440Dlss5NoFg
            | Self::SeriesX4kDlss5NoFg => return None,
            Self::SeriesS1080Quality2xFg
            | Self::SeriesS1440Quality2xFg
            | Self::SeriesX1080Quality2xFg
            | Self::SeriesX1440Quality2xFg => m2,
            Self::SeriesX1440Balanced3xFg
            | Self::SeriesS1440MaxRtDlss5
            | Self::SeriesS4kMaxRtDlss5
            | Self::SeriesX4kQuality3xFg => m3,
            Self::SeriesX1440MaxRtDlss5 | Self::SeriesX4kMaxRtDlss5 => m4,
        })
    }

    pub fn from_u32(v: u32) -> Self {
        match v {
            1 => Self::SeriesS1080Quality2xFg,
            2 => Self::SeriesS1440Quality2xFg,
            3 => Self::SeriesX1440Quality2xFg,
            4 => Self::SeriesX4kQuality3xFg,
            5 => Self::SeriesX1440Balanced3xFg,
            6 => Self::SeriesX1440MaxRtDlss5,
            7 => Self::SeriesS1440MaxRtDlss5,
            8 => Self::SeriesX4kMaxRtDlss5,
            9 => Self::SeriesS4kMaxRtDlss5,
            10 => Self::SeriesX1080Quality2xFg,
            11 => Self::SeriesX1440Dlss5NoFg,
            12 => Self::SeriesS1080NoFg,
            13 => Self::SeriesS1440NoFg,
            14 => Self::SeriesX1080NoFg,
            15 => Self::SeriesX1440NoFg,
            16 => Self::SeriesX4kNoFg,
            17 => Self::SeriesX1080Dlss5NoFg,
            18 => Self::SeriesX4kDlss5NoFg,
            _ => Self::KeepUserCurrent,
        }
    }

    pub fn next(self, delta: i32) -> Self {
        let pos = Self::CYCLE_ORDER
            .iter()
            .position(|&x| x == self)
            .unwrap_or(0) as i32;
        Self::CYCLE_ORDER[(pos + delta).rem_euclid(Self::CYCLE_ORDER.len() as i32) as usize]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GpuVendor {
    Unknown,
    Nvidia,
    Amd,
    Intel,
}

impl GpuVendor {
    pub fn name(self) -> &'static str {
        match self {
            Self::Nvidia => "NVIDIA",
            Self::Amd => "AMD",
            Self::Intel => "Intel",
            Self::Unknown => "DX12",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GpuArch {
    Generic,
    NvidiaBlackwell, // RTX 50 series (DLSS 4.5 + 2x-6x MFG + -Od shadow fix)
    NvidiaAda,       // RTX 40 series (DLSS 4.5 + 2x DLSS-G)
    NvidiaAmpere,    // RTX 30 series (DLSS 4.5 SR + FSR FG)
    NvidiaTuring,    // RTX 20 / GTX 16 series
    NvidiaLegacy,    // GTX 10 / older
    AmdRdna4,        // RX 9000 series
    AmdRdna3,        // RX 7000 series
    AmdRdna2,        // RX 6000 series
    IntelArc,        // Intel Arc A/B series
}

impl GpuArch {
    pub fn short_name(self) -> &'static str {
        match self {
            Self::NvidiaBlackwell => "Blackwell",
            Self::NvidiaAda => "Ada",
            Self::NvidiaAmpere => "Ampere",
            Self::NvidiaTuring => "Turing",
            Self::NvidiaLegacy => "Pascal",
            Self::AmdRdna4 => "RDNA 4",
            Self::AmdRdna3 => "RDNA 3",
            Self::AmdRdna2 => "RDNA 2",
            Self::IntelArc => "Arc",
            Self::Generic => "DX12",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum VramTier {
    Unknown,
    Entry,        // < 7.5 GB (e.g., 6 GB)
    Standard8G,   // 7.5..10.5 GB (e.g., 8 GB)
    Mid12G,       // 10.5..14.5 GB (e.g., 10-12 GB)
    High16G,      // 14.5..19.5 GB (e.g., 16 GB)
    Ultra20GPlus, // >= 19.5 GB (e.g., 20-32 GB)
}

impl VramTier {
    pub fn short_label(self) -> &'static str {
        match self {
            Self::Unknown => "AUTO",
            Self::Entry => "ENTRY 6G",
            Self::Standard8G => "STD 8G",
            Self::Mid12G => "MID 12G",
            Self::High16G => "HIGH 16G",
            Self::Ultra20GPlus => "ULTRA 20G+",
        }
    }
}

#[derive(Clone, Debug)]
pub struct DxgiGpuInfo {
    pub name: String,
    pub vendor_id: u32,
    pub device_id: u32,
    pub vram_mb: u32,
}

#[derive(Clone, Debug)]
pub struct HardwareProfile {
    pub logical_cpus: u32,
    pub cpu_brand: String,
    pub total_ram_mb: u64,
    pub gpu_name: String,
    pub gpu_vendor_id: u32,
    pub gpu_device_id: u32,
    pub gpu_vendor: GpuVendor,
    pub gpu_arch: GpuArch,
    pub vram_mb: u32,
    pub is_nvidia: bool,
    pub is_amd: bool,
    pub is_intel: bool,
    pub is_ryzen_or_amd_cpu: bool,
    pub is_intel_hybrid_cpu: bool,
    pub display_w: u32,
    pub display_h: u32,
    pub display_hz: u32,
    pub windows_hdr_active: bool,
    pub hdr_supported: bool,
}

impl Default for HardwareProfile {
    fn default() -> Self {
        Self {
            logical_cpus: 12,
            cpu_brand: "Generic x86_64 CPU".into(),
            total_ram_mb: 16_384,
            gpu_name: "Unknown DX12 GPU".into(),
            gpu_vendor_id: 0,
            gpu_device_id: 0,
            gpu_vendor: GpuVendor::Unknown,
            gpu_arch: GpuArch::Generic,
            vram_mb: 0,
            is_nvidia: false,
            is_amd: false,
            is_intel: false,
            is_ryzen_or_amd_cpu: false,
            is_intel_hybrid_cpu: false,
            display_w: 1920,
            display_h: 1080,
            display_hz: 60,
            windows_hdr_active: false,
            hdr_supported: false,
        }
    }
}

fn classify_gpu(name: &str, vendor_id: u32) -> (GpuVendor, GpuArch) {
    let low = name.to_ascii_lowercase();
    let vendor = match vendor_id {
        0x10DE => GpuVendor::Nvidia,
        0x1002 => GpuVendor::Amd,
        0x8086 => GpuVendor::Intel,
        _ => {
            if low.contains("nvidia")
                || low.contains("geforce")
                || low.contains("rtx")
                || low.contains("gtx")
                || low.contains("quadro")
            {
                GpuVendor::Nvidia
            } else if low.contains("amd") || low.contains("radeon") {
                GpuVendor::Amd
            } else if low.contains("intel") || low.contains("arc") {
                GpuVendor::Intel
            } else {
                GpuVendor::Unknown
            }
        }
    };
    let arch = match vendor {
        GpuVendor::Nvidia => {
            if low.contains("rtx 50")
                || low.contains("rtx pro 6000")
                || low.contains("rtx pro 5000")
                || low.contains("blackwell")
            {
                GpuArch::NvidiaBlackwell
            } else if low.contains("rtx 40") || low.contains("ada") {
                GpuArch::NvidiaAda
            } else if low.contains("rtx 30") || low.contains("rtx a") {
                GpuArch::NvidiaAmpere
            } else if low.contains("rtx 20") || low.contains("gtx 16") {
                GpuArch::NvidiaTuring
            } else if low.contains("gtx") {
                GpuArch::NvidiaLegacy
            } else {
                GpuArch::NvidiaAmpere
            }
        }
        GpuVendor::Amd => {
            if low.contains("rx 90")
                || low.contains("rx 9")
                || low.contains("9070")
                || low.contains("9060")
                || low.contains("rdna 4")
                || low.contains("rdna4")
            {
                GpuArch::AmdRdna4
            } else if low.contains("rx 7")
                || low.contains("7900")
                || low.contains("7800")
                || low.contains("7700")
                || low.contains("7600")
                || low.contains("890m")
                || low.contains("880m")
                || low.contains("8060s")
                || low.contains("8050s")
                || low.contains("rdna 3")
                || low.contains("rdna3")
            {
                GpuArch::AmdRdna3
            } else if low.contains("rx 6")
                || low.contains("6950")
                || low.contains("6900")
                || low.contains("6800")
                || low.contains("6750")
                || low.contains("6700")
                || low.contains("6650")
                || low.contains("6600")
                || low.contains("6500")
                || low.contains("6400")
                || low.contains("rdna 2")
                || low.contains("rdna2")
            {
                GpuArch::AmdRdna2
            } else {
                GpuArch::Generic
            }
        }
        GpuVendor::Intel => {
            if low.contains("arc") {
                GpuArch::IntelArc
            } else {
                GpuArch::Generic
            }
        }
        GpuVendor::Unknown => GpuArch::Generic,
    };
    (vendor, arch)
}

impl HardwareProfile {
    /// Fast, zero-DXGI-recursion hardware probe safe to run during `dxgi.dll` early initialization.
    pub fn detect_basic() -> Self {
        let logical_cpus = std::thread::available_parallelism()
            .map(|n| n.get() as u32)
            .unwrap_or(8);

        let total_ram_mb = query_total_ram_mb();
        let cpu_brand = detect_cpu_brand();
        let is_ryzen_or_amd_cpu = detect_amd_cpu();
        let is_intel_hybrid_cpu = !is_ryzen_or_amd_cpu && detect_intel_hybrid_cpu();
        let (display_w, display_h, display_hz) = query_primary_display_mode();
        let win_hdr = crate::hdr_ctl::cached_windows_hdr_status();

        Self {
            logical_cpus,
            cpu_brand,
            total_ram_mb,
            gpu_name: "Detecting GPU...".into(),
            gpu_vendor_id: 0,
            gpu_device_id: 0,
            gpu_vendor: GpuVendor::Unknown,
            gpu_arch: GpuArch::Generic,
            vram_mb: 0,
            is_nvidia: false,
            is_amd: false,
            is_intel: false,
            is_ryzen_or_amd_cpu,
            is_intel_hybrid_cpu,
            display_w,
            display_h,
            display_hz,
            windows_hdr_active: win_hdr.hdr_active,
            hdr_supported: win_hdr.hdr_supported,
        }
    }

    /// Standalone DXGI adapter probe loading System32 `dxgi.dll` dynamically so it never
    /// creates a static `CreateDXGIFactory1` import conflict with our `dxgi.dll` proxy crate.
    #[cfg(windows)]
    pub fn probe_dxgi_now(&mut self) -> bool {
        use std::ffi::c_void;
        use windows::Win32::Graphics::Dxgi::IDXGIFactory1;
        use windows::core::{GUID, HRESULT, Interface};
        use windows_sys::Win32::System::LibraryLoader::{
            GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
        };
        type CreateFac1Fn = unsafe extern "system" fn(*const GUID, *mut *mut c_void) -> HRESULT;
        let wide: Vec<u16> = "dxgi.dll\0".encode_utf16().collect();
        let h = unsafe { LoadLibraryExW(wide.as_ptr(), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32) };
        if h.is_null() {
            return false;
        }
        let Some(proc) = (unsafe { GetProcAddress(h, b"CreateDXGIFactory1\0".as_ptr()) }) else {
            return false;
        };
        let create_fn: CreateFac1Fn = unsafe {
            std::mem::transmute::<unsafe extern "system" fn() -> isize, CreateFac1Fn>(proc)
        };
        let mut fac_raw: *mut c_void = std::ptr::null_mut();
        if unsafe { create_fn(&IDXGIFactory1::IID, &mut fac_raw) }.is_err() || fac_raw.is_null() {
            return false;
        }
        let fac = unsafe { IDXGIFactory1::from_raw(fac_raw) };
        let mut best: Option<DxgiGpuInfo> = None;
        for i in 0..8u32 {
            let Ok(ad) = (unsafe { fac.EnumAdapters1(i) }) else {
                break;
            };
            let Ok(desc) = (unsafe { ad.GetDesc1() }) else {
                continue;
            };
            if (desc.Flags & 2) != 0 {
                // Skip software WARP adapter
                continue;
            }
            let vram_mb = (desc.DedicatedVideoMemory / (1024 * 1024)) as u32;
            if best.as_ref().is_none_or(|b| vram_mb > b.vram_mb) {
                let end = desc
                    .Description
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(desc.Description.len());
                let name = String::from_utf16_lossy(&desc.Description[..end]);
                best = Some(DxgiGpuInfo {
                    name,
                    vendor_id: desc.VendorId,
                    device_id: desc.DeviceId,
                    vram_mb,
                });
            }
        }
        if let Some(info) = best {
            self.update_gpu_full(info);
            true
        } else {
            false
        }
    }

    #[cfg(not(windows))]
    pub fn probe_dxgi_now(&mut self) -> bool {
        false
    }

    pub fn update_gpu_full(&mut self, info: DxgiGpuInfo) {
        let (vendor, arch) = classify_gpu(&info.name, info.vendor_id);
        self.gpu_vendor_id = info.vendor_id;
        self.gpu_device_id = info.device_id;
        self.gpu_vendor = vendor;
        self.gpu_arch = arch;
        self.is_nvidia = vendor == GpuVendor::Nvidia;
        self.is_amd = vendor == GpuVendor::Amd;
        self.is_intel = vendor == GpuVendor::Intel;
        self.gpu_name = info.name.trim().to_owned();
        self.vram_mb = info.vram_mb;
    }

    pub fn update_gpu(&mut self, name: String, vram_mb: u32) {
        self.update_gpu_full(DxgiGpuInfo {
            name,
            vendor_id: 0,
            device_id: 0,
            vram_mb,
        });
    }

    pub fn vram_tier(&self) -> VramTier {
        if self.vram_mb == 0 {
            VramTier::Unknown
        } else if self.vram_mb >= 19_500 {
            VramTier::Ultra20GPlus
        } else if self.vram_mb >= 14_500 {
            VramTier::High16G
        } else if self.vram_mb >= 10_500 {
            VramTier::Mid12G
        } else if self.vram_mb >= 7_500 {
            VramTier::Standard8G
        } else {
            VramTier::Entry
        }
    }

    pub fn vram_gb_rounded(&self) -> u32 {
        (self.vram_mb + 512) / 1024
    }

    pub fn total_ram_gb_rounded(&self) -> u64 {
        (self.total_ram_mb + 512) / 1024
    }

    pub fn short_gpu_name(&self) -> String {
        let mut s = self.gpu_name.trim().to_owned();
        for prefix in [
            "NVIDIA GeForce ",
            "NVIDIA ",
            "AMD Radeon(TM) ",
            "AMD Radeon ",
            "Intel(R) ",
            "Intel ",
        ] {
            if let Some(rest) = s.strip_prefix(prefix) {
                s = rest.to_owned();
                break;
            }
        }
        if s.chars().count() > 26 {
            s = s.chars().take(26).collect();
        }
        s
    }

    pub fn short_cpu_name(&self) -> String {
        let mut s = self
            .cpu_brand
            .replace("(R)", "")
            .replace("(TM)", "")
            .replace("Processor", "")
            .replace("CPU", "");
        if let Some(idx) = s.find(" 6-Core") {
            s.truncate(idx);
        } else if let Some(idx) = s.find(" 8-Core") {
            s.truncate(idx);
        } else if let Some(idx) = s.find(" 12-Core") {
            s.truncate(idx);
        } else if let Some(idx) = s.find(" 16-Core") {
            s.truncate(idx);
        } else if let Some(idx) = s.find(" @") {
            s.truncate(idx);
        }
        let collapsed = s.split_whitespace().collect::<Vec<_>>().join(" ");
        if collapsed.is_empty() {
            format!("{}T CPU", self.logical_cpus)
        } else {
            collapsed
        }
    }

    pub fn tuning_tier_label(&self) -> String {
        format!(
            "{} • {}",
            self.vram_tier().short_label(),
            self.gpu_arch.short_name().to_ascii_uppercase()
        )
    }

    pub fn hardware_summary(&self) -> String {
        let vram_s = if self.vram_mb > 0 {
            format!("{}G", self.vram_gb_rounded())
        } else {
            "?G".into()
        };
        format!(
            "{} {} • {}T • {}G RAM • {}p@{}Hz",
            self.short_gpu_name(),
            vram_s,
            self.logical_cpus,
            self.total_ram_gb_rounded(),
            self.display_h,
            self.display_hz
        )
    }

    pub fn supports_dlss(&self) -> bool {
        self.is_nvidia
            && matches!(
                self.gpu_arch,
                GpuArch::NvidiaBlackwell
                    | GpuArch::NvidiaAda
                    | GpuArch::NvidiaAmpere
                    | GpuArch::NvidiaTuring
            )
    }

    pub fn supports_dlss_fg(&self) -> bool {
        self.is_nvidia && matches!(self.gpu_arch, GpuArch::NvidiaBlackwell | GpuArch::NvidiaAda)
    }

    pub fn supports_dlss_mfg(&self) -> bool {
        self.is_nvidia && self.gpu_arch == GpuArch::NvidiaBlackwell
    }

    /// True on NVIDIA RTX GPUs (Turing/Ampere/Ada/Blackwell) capable of Reflex 2 Frame Warp (`kFeatureLatewarp`).
    pub fn supports_reflex2(&self) -> bool {
        self.is_nvidia && self.supports_dlss()
    }

    /// True on AMD Radeon RX 9000 (RDNA 4), RX 7000 / Ryzen AI (RDNA 3/3.5), and RX 6000 (RDNA 2),
    /// all of which support official AMD FSR 4.1.2 ML upscaling with FidelityFX SDK v2.4.0!
    pub fn supports_fsr4_ml(&self) -> bool {
        self.is_amd
            && matches!(
                self.gpu_arch,
                GpuArch::AmdRdna4 | GpuArch::AmdRdna3 | GpuArch::AmdRdna2
            )
    }

    pub fn recommended_upscaler(&self) -> &'static str {
        if self.supports_dlss() { "dlss" } else { "fsr" }
    }

    pub fn recommended_frame_generator(&self) -> &'static str {
        if self.supports_dlss_fg() { "dlss" } else { "fsr" }
    }

    pub fn max_native_fg_mult(&self) -> u32 {
        if self.supports_dlss_mfg() { 4 } else { 2 }
    }

    /// True on RTX 40-series (Ada Lovelace) where Larp v1.2.4's built-in `LARP_MFG_UNLOCKER=1`
    /// unlocks native 2x–6x DLSS Multi-Frame Generation with zero external DLLs.
    pub fn supports_ada_builtin_mfg_unlock(&self) -> bool {
        self.is_nvidia && self.gpu_arch == GpuArch::NvidiaAda
    }

    /// True when the isolated DLSS 5 headless worker needs `NS_ARCH_SPOOF=1` to enable
    /// `nvngx_dlssnr.dll` + `nvngx_dlssg.dll` on pre-Blackwell NVIDIA GPUs (RTX 40 / 30 / 20).
    pub fn needs_dlss5_arch_spoof(&self) -> bool {
        self.is_nvidia && self.gpu_arch != GpuArch::NvidiaBlackwell
    }

    pub fn recommended_console_tier(&self) -> &'static str {
        if self.vram_mb > 0 && self.vram_mb < 10_500 {
            "series-s"
        } else if self.logical_cpus <= 8 && self.vram_mb < 14_500 {
            "series-s"
        } else {
            "series-x"
        }
    }

    pub fn recommended_console_hint(&self) -> &'static str {
        match (self.vram_tier(), self.logical_cpus) {
            (VramTier::Ultra20GPlus, 12..) => "Series X 4K/1440p (Max RT)",
            (VramTier::Ultra20GPlus, _) => "Series X 1440p (CPU-Friendly)",
            (VramTier::High16G, 10..) => "Series X 1440p (Full RT)",
            (VramTier::High16G, _) => "Series S 1440p (CPU-Friendly)",
            (VramTier::Mid12G, 12..) => "Series X 1440p / Series S",
            (VramTier::Mid12G, _) => "Series S 1440p (High FPS)",
            (VramTier::Standard8G | VramTier::Entry, _) => "Series S 1080p (VRAM-Safe)",
            (VramTier::Unknown, _) => "Auto-Detecting GPU",
        }
    }

    /// Recommended Larp `--stream-budget <MB>` (`0` = `default` matching stock LarpCity on all
    /// 8 GB+ GPUs so RAGE9 never evicts high-res textures down to low-res mips; only bounded on
    /// sub-6 GB Entry GPUs where hardware cannot fit the console streaming pool).
    pub fn recommended_stream_budget_mb(&self) -> u32 {
        match self.vram_tier() {
            VramTier::Entry => 2000,
            _ => 0,
        }
    }

    /// Recommended Larp `LARP_ALIAS_SHARE` based on VRAM tier & vendor.
    /// Uses `Dedicated` (`0`) on 16 GB+ NVIDIA/Intel and `Auto` (unset — stock LarpCity behavior)
    /// on 8–12 GB NVIDIA/Intel and 12 GB+ AMD so VRAM heap aliasing never forces textures from
    /// high quality down to low quality. Only enables `Shared` (`1`) on Entry (< 6 GB) or 8 GB AMD.
    pub fn recommended_alias_share(&self) -> AliasShareMode {
        if self.is_amd {
            return match self.vram_tier() {
                VramTier::Entry | VramTier::Standard8G => AliasShareMode::Shared,
                _ => AliasShareMode::Auto,
            };
        }
        match self.vram_tier() {
            VramTier::High16G | VramTier::Ultra20GPlus => AliasShareMode::Dedicated,
            VramTier::Entry => AliasShareMode::Shared,
            VramTier::Unknown | VramTier::Standard8G | VramTier::Mid12G => AliasShareMode::Auto,
        }
    }

    /// Recommended Larp `LARP_KEPT_MIPS_MB` (`0` = Auto / unset on all 8 GB+ GPUs so LarpCity
    /// never caps or evicts resident high-res mipmaps; only capped on < 6 GB Entry GPUs).
    pub fn recommended_kept_mips_mb(&self) -> u32 {
        match self.vram_tier() {
            VramTier::Entry => 512,
            _ => 0,
        }
    }

    /// Recommended sparse DXR ray-tracing positions pool (`LARP_RT_POSITIONS_MB`).
    pub fn recommended_rt_positions_mb(&self) -> u32 {
        if self.is_amd {
            // Keep sparse RT triangle buffer conservative on AMD RDNA to prevent sparse page faults.
            return match self.vram_tier() {
                VramTier::Ultra20GPlus | VramTier::High16G => 1024,
                _ => 0,
            };
        }
        if self.vram_mb >= 23_000 {
            3072
        } else {
            match self.vram_tier() {
                VramTier::Ultra20GPlus => 2048,
                VramTier::High16G => 1024,
                VramTier::Mid12G => 1024,
                VramTier::Standard8G | VramTier::Entry | VramTier::Unknown => 0,
            }
        }
    }

    /// Recommended Larp `LARP_DSTORAGE_STAGING_MB` based on system RAM, CPU thread count & GPU vendor.
    pub fn recommended_dstorage_staging_mb(&self) -> u32 {
        let base = if self.total_ram_mb >= 56_000 {
            256
        } else if self.total_ram_mb >= 28_000 {
            128
        } else if self.total_ram_mb >= 20_000 {
            64
        } else {
            32
        };
        if self.is_amd || self.logical_cpus <= 12 {
            base.min(64)
        } else {
            base
        }
    }

    /// Recommended default Neural Clarity mode: `Off` on ALL GPUs so we never pay a per-frame
    /// full-res `CopyResource` + 9-tap pixel shader tax on Present(). Static sharpness is handled
    /// at zero extra copy cost by Larp's native `upscaler_sharpening`, while `rs_anti_blur`
    /// dynamically activates lightweight 5-tap Luma-Only RCAS ONLY during RS/mouse camera pans.
    pub fn recommended_neural_clarity(&self) -> NeuralClarityMode {
        NeuralClarityMode::Off
    }

    /// Recommended `LARP_DSTORAGE_WORKERS` (`0` = Auto on 16T+, capped to `2` on <=12T CPUs to cut oversubscription).
    pub fn recommended_dstorage_workers(&self) -> u32 {
        if self.logical_cpus >= 16 {
            0
        } else if self.logical_cpus >= 13 {
            4
        } else {
            2
        }
    }

    /// Recommended DirectStorage SSD cache cap (`LARP_DSTORAGE_CACHE_GB`).
    pub fn recommended_dstorage_cache_gb(&self) -> u32 {
        if self.total_ram_mb >= 28_000 && self.vram_mb >= 19_500 {
            256
        } else {
            64
        }
    }

    /// Minimum installed system RAM (MiB) required by Larp v1.3.1 for `LARP_KEEP_GRAPHICS_PIPELINES=1`
    /// (`larp.exe` docs: *"Enable only on PCs with 64 GB or more of installed system RAM and sufficient
    /// commit headroom."*). Enabling on 32 GB PCs bloats process commit past 26 GB and amplifies
    /// NVIDIA `nvwgf2umx.dll` `SetPipelineState` `_purecall()` (`0xC0000409`) driver races.
    pub const KEEP_GRAPHICS_PIPELINES_MIN_RAM_MB: u64 = 58_000;

    /// Recommended safe RAM working-set floor (never starves Windows, `nvgpucomp64.dll`, or DLSS 5!).
    pub fn recommended_keep_ram_gb(&self) -> u32 {
        if self.total_ram_mb >= 56_000 {
            16
        } else if self.total_ram_mb >= 28_000 {
            8
        } else if self.total_ram_mb >= 20_000 {
            4
        } else {
            0
        }
    }

    /// Protects <=8-thread CPUs from shader compiler saturation during driving.
    pub fn recommended_compiler_throttle(&self) -> CompilerThrottle {
        if self.logical_cpus <= 8 {
            CompilerThrottle::BelowNormal
        } else {
            CompilerThrottle::Off
        }
    }

    /// Limits command-list recording thread thrash on <=12-thread CPUs while keeping
    /// Tequila `Ememas07#20` parity (`8` workers) on 16–23T CPUs when async compute is off.
    pub fn recommended_subrender_workers(&self) -> SubrenderWorkersMode {
        if self.logical_cpus <= 8 {
            SubrenderWorkersMode::Two
        } else if self.logical_cpus <= 12 {
            SubrenderWorkersMode::Three
        } else {
            SubrenderWorkersMode::Auto
        }
    }

    /// Tequila `Ememas07#20`: optimal classic subrender worker count (`8` on 16–23T CPUs
    /// when async compute is off; safe `5` on <=12T CPUs).
    pub fn tequila_auto_subrender_workers(&self, async_compute_on: bool) -> u32 {
        if self.logical_cpus > 0 && self.logical_cpus <= 12 {
            5
        } else if (16..=23).contains(&self.logical_cpus) && !async_compute_on {
            8
        } else {
            8
        }
    }

    /// Single-CCD pinning for AMD Ryzen & P-core pinning for Intel Hybrid CPUs; OS Free otherwise.
    pub fn recommended_cores_mode(&self) -> CoresMode {
        if self.is_ryzen_or_amd_cpu || self.is_intel_hybrid_cpu {
            CoresMode::Fast
        } else {
            CoresMode::Free
        }
    }

    /// Vendor-safe NVIDIA 616-620 shadow shader replacement mode.
    /// Always `Auto` on NVIDIA so Larp v1.3.x keeps fast `-O3` optimized shadow shaders on
    /// current 621.47+ Blackwell drivers and automatically selects `-Od` ONLY on buggy 616-620!
    pub fn recommended_shadow_replace(&self) -> ShadowReplaceMode {
        if !self.is_nvidia {
            ShadowReplaceMode::Off
        } else {
            ShadowReplaceMode::Auto
        }
    }

    /// Recommended Larp v1.3.1 non-alertable single-object wait spin (`LARP_WAIT_SPIN_US`).
    pub fn recommended_wait_spin_us(&self) -> u32 {
        if self.logical_cpus >= 16 {
            25
        } else if self.logical_cpus >= 12 {
            10
        } else {
            0
        }
    }

    /// Recommended `LARP_PIPELINE_WAIT_MS` kept well below a 16.6 ms 60 FPS frame budget.
    pub fn recommended_pipeline_wait_ms(&self) -> u32 {
        if self.logical_cpus <= 12 { 3 } else { 4 }
    }

    /// VRAM-aware default DLSS 5 Neural Rendering work scale (%).
    /// Because `NS_NR_RESIDUAL=1` composites only the downscaled neural delta back onto the
    /// native backbuffer, 55-60% keeps text/HUD 1:1 sharp while cutting NR activation VRAM ~35-45%.
    pub fn recommended_dlss5_work_scale_pct(&self) -> u32 {
        match self.vram_tier() {
            VramTier::Entry | VramTier::Standard8G | VramTier::Mid12G => 55,
            VramTier::High16G => 60,
            VramTier::Ultra20GPlus | VramTier::Unknown => 75,
        }
    }

    /// Recommended DLSS 5 NR cascade passes (`1 = Low VRAM/Fast`, `2 = Strong Relighting Cascade`).
    /// Auto-gated to `1` on <= 12 GiB GPUs inside `NeuralParams::from_config()`.
    pub fn recommended_dlss5_nr_passes(&self) -> u32 {
        1
    }

    /// Normalized monitor resolution height tier (`1080`, `1440`, or `2160`).
    pub fn display_res_tier(&self) -> u32 {
        if self.display_h > 0 && self.display_h <= 1250 {
            1080
        } else if self.display_h >= 2000 {
            2160
        } else {
            1440
        }
    }

    /// True when the active display refreshes at `<= 75 Hz`, where Frame Generation adds
    /// latency and GPU cost without meaningful headroom over native 60 FPS.
    pub fn is_low_refresh_panel(&self) -> bool {
        self.display_hz > 0 && self.display_hz <= 75
    }

    /// True on AMD Radeon RX 9000 (RDNA 4) cards (used for clean RT local shadows & FSR FG proxy).
    pub fn is_amd_rx_9000(&self) -> bool {
        if !self.is_amd {
            return false;
        }
        let g = self.gpu_name.to_ascii_lowercase();
        g.contains("9060")
            || g.contains("9070")
            || g.contains("9080")
            || g.contains("9090")
            || g.contains("rx 90")
            || g.contains("rdna 4")
    }

    /// True on AMD Radeon RX 7000 (RDNA 3) or RX 9000 (RDNA 4) cards where Tequila v1.0.1-rc2
    /// holds `rt_local_shadows = low` to avoid `DXGI_ERROR_DEVICE_HUNG` (`Ememas07#73`).
    pub fn needs_amd_rt_local_shadows_low(&self) -> bool {
        if !self.is_amd {
            return false;
        }
        if self.is_amd_rx_9000() {
            return true;
        }
        let g = self.gpu_name.to_ascii_lowercase();
        g.contains("7600")
            || g.contains("7700")
            || g.contains("7800")
            || g.contains("7900")
            || g.contains("rx 7")
            || g.contains("rdna 3")
    }

    /// True when detected VRAM is strictly below 12 GiB using `ps5.rs` rounding (`(mb + 512) / 1024`).
    /// Unknown VRAM (`0`) returns `false` so warnings never fire blindly.
    pub fn is_under_12gb_vram(&self) -> bool {
        self.vram_mb > 0 && (self.vram_mb + 512) / 1024 < 12
    }

    /// Updates `(display_w, display_h, display_hz, windows_hdr_active, hdr_supported)` for the
    /// monitor actually hosting `hwnd` (multi-monitor aware). Returns `true` when any field changed.
    pub fn update_display_for_hwnd(&mut self, hwnd: usize) -> bool {
        if hwnd == 0 {
            return false;
        }
        crate::hdr_ctl::set_active_hwnd(hwnd);
        let mut changed = false;
        if let Some((w, h, hz)) = query_display_mode_for_hwnd(hwnd)
            && (self.display_w != w || self.display_h != h || self.display_hz != hz)
        {
            self.display_w = w;
            self.display_h = h;
            self.display_hz = hz;
            changed = true;
        }
        let hdr = crate::hdr_ctl::query_display_hdr_status_for_hwnd(hwnd);
        if hdr.queried
            && (self.windows_hdr_active != hdr.hdr_active
                || self.hdr_supported != hdr.hdr_supported)
        {
            self.windows_hdr_active = hdr.hdr_active;
            self.hdr_supported = hdr.hdr_supported;
            changed = true;
        }
        changed
    }

    /// Recommended F10 resolution + console tier when user chooses Auto-Tune F10 Sync.
    pub fn recommended_f10_target(&self) -> F10PictureTarget {
        let res = self.display_res_tier();
        let low_hz = self.is_low_refresh_panel();
        match self.vram_tier() {
            VramTier::Ultra20GPlus => match res {
                2160 => {
                    if low_hz {
                        F10PictureTarget::SeriesX4kNoFg
                    } else {
                        F10PictureTarget::SeriesX4kQuality3xFg
                    }
                }
                1080 => {
                    if low_hz {
                        F10PictureTarget::SeriesX1080NoFg
                    } else {
                        F10PictureTarget::SeriesX1080Quality2xFg
                    }
                }
                _ => {
                    if low_hz {
                        F10PictureTarget::SeriesX1440NoFg
                    } else {
                        F10PictureTarget::SeriesX1440Quality2xFg
                    }
                }
            },
            VramTier::High16G => match res {
                2160 => {
                    if low_hz {
                        if self.logical_cpus <= 8 {
                            F10PictureTarget::SeriesS1440NoFg
                        } else {
                            F10PictureTarget::SeriesX4kNoFg
                        }
                    } else if self.logical_cpus <= 8 {
                        F10PictureTarget::SeriesS1440Quality2xFg
                    } else {
                        F10PictureTarget::SeriesX4kQuality3xFg
                    }
                }
                1080 => {
                    if self.logical_cpus <= 8 {
                        if low_hz {
                            F10PictureTarget::SeriesS1080NoFg
                        } else {
                            F10PictureTarget::SeriesS1080Quality2xFg
                        }
                    } else if low_hz {
                        F10PictureTarget::SeriesX1080NoFg
                    } else {
                        F10PictureTarget::SeriesX1080Quality2xFg
                    }
                }
                _ => {
                    if self.logical_cpus <= 8 {
                        if low_hz {
                            F10PictureTarget::SeriesS1440NoFg
                        } else {
                            F10PictureTarget::SeriesS1440Quality2xFg
                        }
                    } else if low_hz {
                        F10PictureTarget::SeriesX1440NoFg
                    } else {
                        F10PictureTarget::SeriesX1440Quality2xFg
                    }
                }
            },
            VramTier::Mid12G => {
                if res == 1080 {
                    if low_hz {
                        F10PictureTarget::SeriesS1080NoFg
                    } else {
                        F10PictureTarget::SeriesS1080Quality2xFg
                    }
                } else if low_hz {
                    F10PictureTarget::SeriesS1440NoFg
                } else {
                    F10PictureTarget::SeriesS1440Quality2xFg
                }
            }
            VramTier::Standard8G | VramTier::Entry => {
                if low_hz {
                    F10PictureTarget::SeriesS1080NoFg
                } else {
                    F10PictureTarget::SeriesS1080Quality2xFg
                }
            }
            VramTier::Unknown => F10PictureTarget::KeepUserCurrent,
        }
    }

    /// Hardware + MFG-aware F10 profile chosen by 1-click "Auto-Optimize PC + F10 Settings".
    /// Respects the user's active console tier (`series-x` stays `series-x`, avoiding silent
    /// downgrades to `series-s.cmd` which hits LarpCity's upstream Series S Combat Focus green
    /// artifact bug #3729!).
    pub fn recommended_f10_target_for_console(
        &self,
        cfg: &BoostConfig,
        active_console: &str,
    ) -> F10PictureTarget {
        let prefer_series_s = active_console.eq_ignore_ascii_case("series-s");
        let low_hz = self.is_low_refresh_panel();
        let res = self.display_res_tier();
        let base = match self.recommended_f10_target() {
            F10PictureTarget::SeriesX1440Quality2xFg
                if !low_hz && cfg.effective_max_fg_mult(self) >= 3 =>
            {
                F10PictureTarget::SeriesX1440Balanced3xFg
            }
            F10PictureTarget::KeepUserCurrent => {
                if prefer_series_s {
                    match (res, low_hz) {
                        (1080, true) => F10PictureTarget::SeriesS1080NoFg,
                        (1080, false) => F10PictureTarget::SeriesS1080Quality2xFg,
                        (_, true) => F10PictureTarget::SeriesS1440NoFg,
                        (_, false) => F10PictureTarget::SeriesS1440Quality2xFg,
                    }
                } else {
                    match (res, low_hz) {
                        (1080, true) => F10PictureTarget::SeriesX1080NoFg,
                        (1080, false) => F10PictureTarget::SeriesX1080Quality2xFg,
                        (_, true) => F10PictureTarget::SeriesX1440NoFg,
                        (_, false) => F10PictureTarget::SeriesX1440Quality2xFg,
                    }
                }
            }
            other => other,
        };
        if !prefer_series_s {
            // Keep Series X users on Series X so Auto-Optimize never silently switches them to Series S.
            match base {
                F10PictureTarget::SeriesS1080NoFg => F10PictureTarget::SeriesX1080NoFg,
                F10PictureTarget::SeriesS1440NoFg => F10PictureTarget::SeriesX1440NoFg,
                F10PictureTarget::SeriesS1080Quality2xFg => F10PictureTarget::SeriesX1080Quality2xFg,
                F10PictureTarget::SeriesS1440Quality2xFg => {
                    if !low_hz && cfg.effective_max_fg_mult(self) >= 3 {
                        F10PictureTarget::SeriesX1440Balanced3xFg
                    } else {
                        F10PictureTarget::SeriesX1440Quality2xFg
                    }
                }
                other => other,
            }
        } else {
            match base {
                F10PictureTarget::SeriesX1080NoFg => F10PictureTarget::SeriesS1080NoFg,
                F10PictureTarget::SeriesX1440NoFg | F10PictureTarget::SeriesX4kNoFg => {
                    F10PictureTarget::SeriesS1440NoFg
                }
                F10PictureTarget::SeriesX1080Quality2xFg => F10PictureTarget::SeriesS1080Quality2xFg,
                F10PictureTarget::SeriesX1440Quality2xFg
                | F10PictureTarget::SeriesX1440Balanced3xFg
                | F10PictureTarget::SeriesX4kQuality3xFg => {
                    F10PictureTarget::SeriesS1440Quality2xFg
                }
                other => other,
            }
        }
    }

    pub fn recommended_f10_target_for_cfg(&self, cfg: &BoostConfig) -> F10PictureTarget {
        self.recommended_f10_target_for_console(cfg, crate::injector::current_console_tier())
    }
}

#[cfg(windows)]
fn query_display_mode_for_device(device_ptr: *const u16) -> Option<(u32, u32, u32)> {
    use windows_sys::Win32::Graphics::Gdi::{
        DEVMODEW, ENUM_CURRENT_SETTINGS, EnumDisplaySettingsW,
    };
    let mut dm: DEVMODEW = unsafe { std::mem::zeroed() };
    dm.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
    if unsafe { EnumDisplaySettingsW(device_ptr, ENUM_CURRENT_SETTINGS, &mut dm) } != 0
        && dm.dmPelsWidth >= 640
        && dm.dmPelsHeight >= 480
    {
        let hz = if dm.dmDisplayFrequency >= 24 {
            dm.dmDisplayFrequency
        } else {
            60
        };
        return Some((dm.dmPelsWidth, dm.dmPelsHeight, hz));
    }
    None
}

#[cfg(windows)]
fn query_display_mode_for_hwnd(hwnd: usize) -> Option<(u32, u32, u32)> {
    let dev = crate::hdr_ctl::monitor_gdi_device_for_hwnd(hwnd)?;
    query_display_mode_for_device(dev.as_ptr())
}

#[cfg(not(windows))]
fn query_display_mode_for_hwnd(_hwnd: usize) -> Option<(u32, u32, u32)> {
    None
}

#[cfg(windows)]
fn query_primary_display_mode() -> (u32, u32, u32) {
    query_display_mode_for_device(std::ptr::null()).unwrap_or((1920, 1080, 60))
}

#[cfg(not(windows))]
fn query_primary_display_mode() -> (u32, u32, u32) {
    (1920, 1080, 60)
}

fn detect_cpu_brand() -> String {
    #[cfg(target_arch = "x86_64")]
    {
        let max_ext = std::arch::x86_64::__cpuid(0x8000_0000).eax;
        if max_ext >= 0x8000_0004 {
            let mut bytes = [0u8; 48];
            for (i, leaf) in [0x8000_0002u32, 0x8000_0003, 0x8000_0004]
                .iter()
                .enumerate()
            {
                let r = std::arch::x86_64::__cpuid(*leaf);
                let off = i * 16;
                bytes[off..off + 4].copy_from_slice(&r.eax.to_le_bytes());
                bytes[off + 4..off + 8].copy_from_slice(&r.ebx.to_le_bytes());
                bytes[off + 8..off + 12].copy_from_slice(&r.ecx.to_le_bytes());
                bytes[off + 12..off + 16].copy_from_slice(&r.edx.to_le_bytes());
            }
            let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
            let s = String::from_utf8_lossy(&bytes[..end]).trim().to_owned();
            if !s.is_empty() {
                return s;
            }
        }
    }
    std::env::var("PROCESSOR_IDENTIFIER").unwrap_or_else(|_| "x86_64 CPU".into())
}

fn detect_intel_hybrid_cpu() -> bool {
    #[cfg(target_arch = "x86_64")]
    {
        let max_leaf = std::arch::x86_64::__cpuid(0).eax;
        if max_leaf >= 7 {
            let r = std::arch::x86_64::__cpuid_count(7, 0);
            // CPUID.07H:EDX[15] = Hybrid architecture (Intel 12th/13th/14th/Core Ultra P+E cores)
            return (r.edx & (1 << 15)) != 0;
        }
    }
    false
}

#[cfg(windows)]
fn query_total_ram_mb() -> u64 {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut ms = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..unsafe { std::mem::zeroed() }
    };
    if unsafe { GlobalMemoryStatusEx(&mut ms) } != 0 {
        ms.ullTotalPhys / (1024 * 1024)
    } else {
        16_384
    }
}

#[cfg(not(windows))]
fn query_total_ram_mb() -> u64 {
    16_384
}

fn detect_amd_cpu() -> bool {
    if let Ok(id) = std::env::var("PROCESSOR_IDENTIFIER") {
        let u = id.to_ascii_uppercase();
        if u.contains("AMD") || u.contains("AUTHENTICAMD") {
            return true;
        }
    }
    #[cfg(target_arch = "x86_64")]
    {
        let res = std::arch::x86_64::__cpuid(0);
        let mut vendor = [0u8; 12];
        vendor[0..4].copy_from_slice(&res.ebx.to_le_bytes());
        vendor[4..8].copy_from_slice(&res.edx.to_le_bytes());
        vendor[8..12].copy_from_slice(&res.ecx.to_le_bytes());
        if &vendor == b"AuthenticAMD" {
            return true;
        }
    }
    false
}

pub fn atomic_write_text(path: &Path, content: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = path.with_file_name(format!(
        "{}.{}.tmp",
        path.file_name().unwrap_or_default().to_string_lossy(),
        std::process::id()
    ));
    {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(content.as_bytes())?;
        f.sync_all()?;
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::Storage::FileSystem::{
            MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH, MoveFileExW,
        };
        let src_w: Vec<u16> = tmp
            .as_os_str()
            .to_string_lossy()
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let dst_w: Vec<u16> = path
            .as_os_str()
            .to_string_lossy()
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let ok = unsafe {
            MoveFileExW(
                src_w.as_ptr(),
                dst_w.as_ptr(),
                MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
            ) != 0
        };
        if !ok {
            let err = std::io::Error::last_os_error();
            let _ = std::fs::remove_file(&tmp);
            return Err(err);
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        std::fs::rename(&tmp, path)
    }
}

/// Runtime dirty-bitmask of VODKA `settings.ini` / `launcher-config.json` groups
/// explicitly modified by a user toggle, preset apply, or first-boot auto-tune so
/// `KeepUserCurrent` never silently clobbers untouched F10 / VODKA Launcher preferences.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VodkaSyncMask(pub u32);

impl VodkaSyncMask {
    pub const NONE: Self = Self(0);
    pub const ANTI_BLUR: Self = Self(1 << 0);
    pub const SHARPENING: Self = Self(1 << 1);
    pub const SHARPENER: Self = Self(1 << 2);
    pub const RAY_RECON: Self = Self(1 << 3);
    pub const DENSITY_SCALE: Self = Self(1 << 4);
    pub const REFLEX: Self = Self(1 << 5);
    pub const FIRST_BOOT_OR_PRESET: Self = Self(1 << 6);
    pub const LAUNCHER_BUDGETS: Self = Self(1 << 7);
    pub const LAUNCHER_DLSS_PRESET: Self = Self(1 << 8);
    pub const LAUNCHER_SUBRENDER: Self = Self(1 << 9);
    pub const LAUNCHER_VSYNC: Self = Self(1 << 10);
    pub const LAUNCHER_TEARING: Self = Self(1 << 11);
    pub const LAUNCHER_ASYNC: Self = Self(1 << 12);
    pub const LAUNCHER_BANNER: Self = Self(1 << 13);
    pub const LAUNCHER_WEATHER: Self = Self(1 << 14);
    pub const LAUNCHER_DS_TRIGGERS: Self = Self(1 << 15);
    pub const LAUNCHER_PERF: Self = Self(1 << 16);
    pub const LAUNCHER_MFG: Self = Self(1 << 17);
    pub const CULL_HAIR_FUR_DEFAULTS: Self = Self(1 << 18);
    pub const ALL: Self = Self(0x0007_FFFF);

    #[inline]
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    #[inline]
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    #[inline]
    pub fn insert(&mut self, other: Self) {
        self.0 |= other.0;
    }

    #[inline]
    pub fn clear(&mut self) {
        self.0 = 0;
    }
}

#[derive(Clone, Debug)]
pub struct BoostConfig {
    pub active_profile: ActiveProfile,
    pub f10_picture_target: F10PictureTarget,
    pub auto_tuned_gpu: String,
    pub auto_tuned_vram_mb: u32,

    // --- UI & Input ---
    pub open_vk: u32,
    pub trainer_vk: u32,
    pub waypoint_vk: u32,
    pub deliver_veh_vk: u32,
    /// Unified Controller / DualShock / DualSense hotkey bitmasks (`0` = Off).
    pub open_pad: u32,
    pub trainer_pad: u32,
    pub waypoint_pad: u32,
    pub deliver_veh_pad: u32,
    pub auto_check_updates: bool,
    pub auto_install_updates: bool,
    /// When `true`, M0 injects ONLY the `[F4]` GTA VI Trainer / Mod Menu and disables all
    /// performance tweaks (`options.ini`/env injection, live governor, DLSS 5, Neural Clarity,
    /// telemetry HUD, FPS cap, and `[Insert]` Boost menu — keeping `[Insert]` free for OptiScaler/ReShade).
    pub mod_menu_only: bool,
    pub quick_hotkeys: bool,
    pub mouse_nav: bool,
    /// Win32 IAT input hooks (`GetAsyncKeyState` / `GetKeyState` / `GetRawInputData`).
    /// Default `true` (isolates GTA VI phone/camera). Set `input_hooks=0` in `M0Config.ini`
    /// as a zero-detour polled-input fallback if a third-party overlay conflicts.
    pub input_hooks: bool,
    pub language: Language,
    pub theme: ThemeId,
    pub hud_enabled: bool,
    pub hud_sparkline: bool,
    pub hud_corner: HudCorner,
    pub ui_scale: UiScaleMode,
    pub show_impact_card: bool,
    pub auto_open_banner_toast: bool,

    // --- Live OS & Larp Thread Governor ---
    pub governor_enabled: bool,
    pub audio_guard_xma: bool,
    pub dsp_reverb_bypass: bool,
    pub render_thread_priority: i32,
    pub dstorage_thread_priority: i32,
    pub compiler_throttle: CompilerThrottle,
    pub process_priority: ProcessPrio,
    pub disable_eco_qos: bool,
    pub high_res_timer_1ms: bool,
    pub keep_awake: bool,
    pub fps_cap: u32,
    pub keep_ram_gb: u32,

    // --- Larp Engine & Streaming Speedups (Real LARP_* switches) ---
    pub inject_enabled: bool,
    pub pipeline_wait_ms: u32,
    pub keep_drawn_pipelines: bool, // v1.1.11+ Hot Drawn PSO residency (drawn-pipelines.txt)
    pub keep_world_load: bool,      // v1.2.4 opt-in keep up to 256 world-load PSOs (LARP_KEEP_WORLD_LOAD)
    pub keep_graphics_pipelines: bool, // v1.3.1 opt-in keep graphics PSOs resident (LARP_KEEP_GRAPHICS_PIPELINES)
    pub quad_prewarm: bool,         // v1.3.1 opt-in quad mask triangle PSO prewarm (LARP_QUAD_PREWARM)
    pub host_float_fast: bool,      // v1.3.1 NVIDIA opt-in native FMax/FMin/med3/legacy_mul (LARP_HOST_FLOAT=1)
    pub residency_priority: bool,   // v1.3.1 WDDM tiered VRAM residency + shared alias priority (LARP_RESIDENCY_*)
    pub wait_spin_us: u32,          // v1.3.1 opt-in non-alertable wait spin in microseconds (LARP_WAIT_SPIN_US)
    pub nvapi_cvv: bool,            // v1.3.1 opt-in NVAPI CPU-Visible VRAM (LARP_CVV=1, Turing/Win10 ReBAR)
    pub weather_fix: bool,          // v1.3.1 build 1.0.2.1 stuck weather hold/lock fix (LARP_WEATHER_FIX=1)
    pub texture_at_cache: bool,     // v1.2.0 opt-in per-thread 16K texture lookup cache
    pub copy_memo: bool,            // v1.2.0 opt-in per-list 64-slot weak shadow lookup memo
    pub descriptor_stripes: DescriptorStripesMode, // v1.2.4 descriptor-heap lock striping (0/1/2)
    pub preload_threads: PreloadThreadsMode,
    pub pipeline_hold_prio: PipelineHoldPrioMode,
    pub subrender_workers: SubrenderWorkersMode,
    pub cores_mode: CoresMode,
    pub dstorage_staging_mb: u32,
    pub dstorage_workers: u32, // 0 = Auto (logical cores)
    pub dstorage_cache_gb: u32,

    // --- Larp VRAM, RT & Memory Budgets ---
    pub auto_vram_tuning: bool,
    pub stream_budget_mb: u32, // 0 = default
    pub card_budget_mb: u32,   // 0 = default
    pub alias_share: AliasShareMode,
    pub kept_mips_mb: u32,     // 0 = Auto (v1.1.9+ LARP_KEPT_MIPS_MB)
    pub rt_positions_mb: u32,  // 0 = default (sparse reserved pool up to 4095 MiB)
    pub amd_crash_shield: bool, // LARP_ONE_QUEUE=1 + LARP_RT_WHOLE=1 (RDNA 2/3/4 stability shield)
    pub memory_orphans: bool,

    // --- Visuals, DLSS, HDR & QoL ---
    pub neural_clarity: NeuralClarityMode,
    /// Live DX12 Picture & Visual Settings (No Blur, Sharpness, De-Haze, Brightness, Contrast,
    /// Gamma, Vibrance, Saturation, Warmth, Shadow Lift, Anti-Vignette & Split Compare — works in
    /// both Full Booster AND `[F4]` Trainer-Only across ALL GTA VI PC ports!).
    pub picture: PictureSettings,
    /// OptiScaler v10-style Motion-Adaptive Luma RCAS + F10 anti-blur (disables double TAA,
    /// caps residual motion blur/vignette/film grain, and sharpens ONLY during RS/mouse pans -> 0.00ms idle!).
    pub rs_anti_blur: bool,
    /// Peak Luma-Only RCAS strength (`0..=100`, default `45`) during fast Right-Stick / mouse turns.
    pub rs_motion_sharpness_pct: u32,
    pub dlss_preset: DlssPresetMode,
    pub nvidia_shadow_replace: ShadowReplaceMode, // v1.1.12 Blackwell -Od / Ada -O3 shadow fix
    pub keep_game_taa: bool,                      // false = v1.1.10+ auto-bypass double TAA
    pub reflex_mode: ReflexMode,                    // NVIDIA Reflex 1 / Reflex 2 (Frame Warp) / Off
    pub reflex_sleep: bool,                       // false = default (LARP_REFLEX_SLEEP=0, skips #4642 pre-tick sleep); true = sleep
    pub reflex2_allow_fg: bool,                   // false = lock Larp FG/MFG off under Reflex 2; true = allow FG on patched vodka-fw builds
    pub reflex2_anti_smear: bool,                 // true = LARP_FRAME_WARP_ORBIT=0 + LARP_FRAME_WARP_PITCH=0 (vodka-fw anti-smear/bands)
    pub reflex2_draw_ahead_pct: u32,              // 0 = Off, 40..=200 (default 70 -> 0.7) for vodka-fw LARP_FRAME_WARP_AHEAD / frame_warp_ahead
    pub reflex2_truekeys: bool,                   // true = frame_warp_truekeys = on in settings.ini (FiveNine truekeys kbm mod)
    pub display_mode: DisplayModeOpt,
    pub borderless_flip: BorderlessFlipMode,
    pub no_tearing: bool,                         // v1.2.4 opt-in LARP_NO_TEARING=1 (fixes borderless tear bands)
    pub hdr_enabled: bool,
    pub stretch_aspect: bool,
    pub prompts_mode: PromptsModeOpt,
    pub mouse_camera: MouseCameraMode,
    pub keyboard_driving: bool,
    pub flight_mouse: bool, // v1.2.0 pilot-seat mouse flight (LARP_FLIGHT_MOUSE)
    pub fg_hudless: bool,
    pub fg_pace_made: bool, // ON by default; false = LARP_FG_PACE_MADE=0
    pub mfg_unlocker: bool, // Larp v1.2.4 built-in Ada MFG Unlocker (LARP_MFG_UNLOCKER=1 -> 2x-6x on RTX 40)
    pub even_pacing: bool,  // v1.2.4-amd opt-in LARP_EVEN_PACING=1 (anti-catch-up pacing)
    pub amd_antilag2: bool, // v1.2.4-amd AMD-only LARP_ANTILAG2=1
    pub fsr_fg_version: FsrFgVersionMode, // v1.2.4-amd LARP_FSR_FG_VERSION / fsr_fg_version (4.0.2 / 3.1.6 / 3.1)
    pub upscaler_choice: UpscalerChoiceMode, // LARP_UPSCALER (Auto / FSR / DittoSR / DLSS / Off)
    pub frame_generator_choice: FrameGeneratorChoiceMode, // LARP_FRAME_GENERATOR (Auto / FSR / MVFG / Ditto / DLSS)
    pub fsr_auto_exposure: bool, // true = default (unset); false = LARP_FSR_AUTO_EXPOSURE=0
    pub amd_inline_small_copies: bool, // false = default; true = LARP_INLINE_SMALL_COPIES=1 (UMA / Ryzen AI APUs)
    pub ds_triggers: bool,
    pub trainer_compat: bool,
    pub auto_launch_zrox: bool,
    pub larp_perf_overlay_boot: bool,

    // --- Built-In Headless DLSS 5 Neural Rendering & FG Engine (v3.1.0) ---
    pub dlss5_enabled: bool,
    /// When `true`, explicitly disables `neural_rendering` / DLSS 5 even when using Top-Notch Visuals.
    pub dlss5_neural_opt_out: bool,
    pub dlss5_capture_mode: Dlss5CaptureMode, // DDA1 10-bit FP16 (default, fastest) vs WGCW
    pub dlss5_input_cap: u32,                 // 0 = Game-Synced/Uncapped (default), 30/45/60/90/120
    pub dlss5_profile: Dlss5Profile,
    pub dlss5_style: Dlss5Style,
    pub dlss5_intensity_pct: u32,
    pub dlss5_local_tone_pct: u32,
    pub dlss5_local_structure_pct: u32,
    pub dlss5_skin_structure_pct: i32, // -100 = Off (-1.0)
    pub dlss5_work_scale_pct: u32,     // 50..=100 (Boost Matched Residual Composite when <100)
    pub dlss5_nr_interval: u32,        // 1..=3 (2/3 = reproject between NR frames!)
    pub dlss5_nr_passes: u32,          // 1..=3 (1 = Low VRAM/Fast, 2 = Cascade, 3 = Deep Multipass)
    pub dlss5_stabilizer: bool,        // Temporal Edit Stabilizer
    pub dlss5_fg_mult: u32,            // 0 = Off, 2..=6 = Built-in DLSS-G post-NR FG
    pub dlss5_fg_lite: bool,           // false = Full Quality DLSS-G (default!); true = Preset C Lite
    pub dlss5_split_pct: u32,          // 0 = Off, 25/50/75 = Live Before/After Split Wipe
    pub dlss5_hdr_mode: Dlss5HdrMode,  // Auto-Match Larp SwapChain HDR10/SDR
    pub dlss5_arch_spoof: Dlss5ArchSpoofMode, // Auto = NS_ARCH_SPOOF=1 on RTX 40/30, 0 on RTX 50 Blackwell
    pub dlss5_pause_clarity: bool,     // Auto-pause HLSL Clarity while real DLSS 5 NR runs
    pub dlss5_transfer_strength_pct: u32, // 50..=150 (100 = 1.0x; >100 = Overdrive light/detail transfer)
    pub dlss5_colour_strength_pct: u32,   // 0..=150 (OptiScaler PreSR [DlssNr] ColourStrength)
    pub dlss5_skin_protection: bool,      // OptiScaler PreSR [DlssNr] SkinProtection
    pub dlss5_presr_spatial_comp: bool,   // OptiScaler PreSR [DlssNr] SpatialCompression (80/90 foveated)
    pub dlss5_nr_preset: Dlss5NrPreset,   // NR model preset (`NS_NR_PRESET` / OptiScaler `ModelPreset`)
    pub dlss5_phase_profiler: bool,       // `NS_PHASE=1` GPU phase telemetry logging
    pub dlss5_lens_exposure: f32,         // VideoLensCmd `-0.50..=0.50`
    pub dlss5_lens_contrast: f32,         // VideoLensCmd `0.50..=1.50` (1.0 = neutral)
    pub dlss5_lens_saturation: f32,       // VideoLensCmd `0.00..=1.50` (1.0 = neutral)
    pub dlss5_lens_warmth: f32,           // VideoLensCmd `-0.50..=0.50`
    pub dlss5_lens_tint: f32,             // VideoLensCmd `-0.50..=0.50`
    pub dlss5_stab_strength_pct: u32,     // `NS_STAB_STRENGTH` `0..=100` (60 default = crisp fast movement)
    pub dlss5_gpu_wait_capture: bool,     // `NS_GPU_WAIT_CAPTURE=1` (async GPU fence wait — avoids CPU DDA stall under heavy GPU load)
    pub dlss5_fg_ui_protect: bool,        // `UIRC` static HUD protection rects during DLSS-G FG

    // --- VODKA Edition Additional Settings (`settings.ini` + `launcher-config.json`) ---
    pub vodka_ray_reconstruction: bool,
    pub ultra_rt_visuals: bool,
    pub ps5_pro_quality: bool,
    pub vodka_sharpener: VodkaSharpenerMode,
    pub vodka_async_compute: bool,
    pub vodka_vsync: bool,
    pub vodka_hide_pipeline_banner: bool,
    pub vodka_draw_scale_pct: u32,
    pub vodka_crowd_density_pct: u32,
    pub vodka_traffic_density_pct: u32,
    /// VIctory Bogdy NVIDIA Streamline crash shield (bypasses `sl.dlss_g.dll` swapchain hook
    /// while keeping native NGX DLSS upscaling, NVAPI Reflex, and FSR 2x FG available).
    pub bogdy_streamline_shield: bool,
    // --- Golden Hour v0.6.8 / Frontier `LARP_*` Switches (all default ON) ---
    pub gh_rr_raw: bool,
    pub gh_rr_coat: bool,
    pub gh_rt_gi_ultra: bool,
    pub gh_skip_aim_prefetch: bool,
    pub gh_wave_folded: bool,
    pub gh_d16_bias: bool,
    pub gh_record_room: bool,
    pub gh_native_menu: bool,
    /// Runtime-only dirty bitmask of VODKA groups explicitly changed in M0.
    /// Never serialized to `M0Config.ini`.
    pub vodka_sync_mask: VodkaSyncMask,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum GhPresetTier {
    Light = 0,
    Balanced = 1,
    High = 2,
    Max = 3,
}

impl GhPresetTier {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Light => "Light",
            Self::Balanced => "Balanced",
            Self::High => "High",
            Self::Max => "Max",
        }
    }

    pub const fn down(self) -> Self {
        match self {
            Self::Light | Self::Balanced => Self::Light,
            Self::High => Self::Balanced,
            Self::Max => Self::High,
        }
    }
}

#[derive(Clone, Debug)]
pub struct GoldenHourAdvice {
    pub tier: GhPresetTier,
    pub reasons: Vec<String>,
    pub upscaler: &'static str,
    pub upscaler_mode: &'static str,
    pub frame_generation: &'static str,
    pub limit_busy_rows: bool,
}

/// Returns `(upscaler, upscaler_mode, frame_generation)` tailored to any requested
/// Golden Hour preset tier and the user's hardware profile (exact `fit(tier, pc)` logic).
pub fn golden_hour_fit_for_tier(
    tier: GhPresetTier,
    hw: &HardwareProfile,
) -> (&'static str, &'static str, &'static str) {
    let low = hw.gpu_name.to_ascii_lowercase();
    let is_nvidia = hw.is_nvidia || hw.gpu_vendor == GpuVendor::Nvidia;
    let is_rtx40_50 = is_nvidia
        && (matches!(hw.gpu_arch, GpuArch::NvidiaBlackwell | GpuArch::NvidiaAda)
            || low.contains("rtx 50")
            || low.contains("rtx 40"));
    let is_blackwell = is_nvidia
        && (hw.gpu_arch == GpuArch::NvidiaBlackwell
            || low.contains("rtx 50")
            || low.contains("blackwell"));
    let pixels = (hw.display_w as u64) * (hw.display_h as u64);
    let is_4k = pixels >= 7_000_000;
    let is_1440p = !is_4k && pixels >= 3_200_000;

    let upscaler = if is_nvidia {
        if is_rtx40_50 && (hw.vram_mb == 0 || hw.vram_mb >= 7_500) {
            "dlss-rr"
        } else {
            "dlss"
        }
    } else {
        "fsr"
    };

    let upscaler_mode = if is_4k {
        match tier {
            GhPresetTier::Light => "performance",
            GhPresetTier::Balanced => "balanced",
            GhPresetTier::High | GhPresetTier::Max => "quality",
        }
    } else if is_1440p {
        match tier {
            GhPresetTier::Light => "balanced",
            GhPresetTier::Balanced | GhPresetTier::High => "quality",
            GhPresetTier::Max => "ultra quality",
        }
    } else {
        match tier {
            GhPresetTier::Light => "balanced",
            GhPresetTier::Balanced | GhPresetTier::High => "quality",
            GhPresetTier::Max => "ultra quality",
        }
    };

    let frame_generation = match tier {
        GhPresetTier::Light => "off",
        GhPresetTier::Max if is_blackwell => "3x",
        GhPresetTier::Balanced | GhPresetTier::High | GhPresetTier::Max => "2x",
    };

    (upscaler, upscaler_mode, frame_generation)
}

/// Golden Hour v0.6.8 smart preset advisor matching GPU speed-class, laptop/4K step-downs,
/// VRAM caps, RR denoiser compatibility, and CPU/RAM busy-row limits.
pub fn golden_hour_preset_advice(hw: &HardwareProfile) -> GoldenHourAdvice {
    let low = hw.gpu_name.to_ascii_lowercase();
    let is_laptop = low.contains("laptop")
        || low.contains("mobile")
        || low.contains("max-q")
        || low.contains("maxq")
        || low.contains("notebook");
    let is_4k = (hw.display_w as u64) * (hw.display_h as u64) >= 7_000_000;
    let cpu_is_x3d = hw.cpu_brand.to_ascii_lowercase().contains("x3d");
    let is_nvidia = hw.is_nvidia || hw.gpu_vendor == GpuVendor::Nvidia;
    let is_amd = hw.is_amd || hw.gpu_vendor == GpuVendor::Amd;
    let is_intel = hw.is_intel || hw.gpu_vendor == GpuVendor::Intel;
    let is_ti = low.contains(" ti");
    let is_super = low.contains("super");
    let is_xt = low.contains(" xt");
    let is_xtx = low.contains("xtx");

    let mut tier = if is_nvidia {
        if low.contains("5090")
            || low.contains("5080")
            || low.contains("pro 6000")
            || low.contains("pro 5000")
            || low.contains("4090")
            || (low.contains("5070") && is_ti)
            || (low.contains("4080") && is_super)
        {
            GhPresetTier::Max
        } else if low.contains("5070")
            || (low.contains("5060") && is_ti && (hw.vram_mb == 0 || hw.vram_mb >= 14_500))
            || low.contains("4080")
            || low.contains("4070")
            || (low.contains("4060") && is_ti && hw.vram_mb >= 14_500)
            || low.contains("3090")
            || low.contains("3080")
        {
            GhPresetTier::High
        } else if low.contains("5060")
            || low.contains("5050")
            || low.contains("4060")
            || low.contains("4050")
            || low.contains("3070")
            || (low.contains("3060") && is_ti)
            || low.contains("2080")
        {
            GhPresetTier::Balanced
        } else if low.contains("3060")
            || low.contains("3050")
            || low.contains("2070")
            || low.contains("2060")
        {
            GhPresetTier::Light
        } else if hw.vram_mb >= 15_500 {
            GhPresetTier::High
        } else if hw.vram_mb >= 10_000 {
            GhPresetTier::Balanced
        } else {
            GhPresetTier::Light
        }
    } else if is_amd {
        if is_xtx || low.contains("9070 xt") {
            GhPresetTier::High
        } else if low.contains("9070")
            || low.contains("7900")
            || low.contains("7800")
            || low.contains("6950")
            || low.contains("6900")
            || low.contains("6800")
        {
            GhPresetTier::High
        } else if low.contains("9060")
            || low.contains("7700")
            || (low.contains("7600") && is_xt)
            || low.contains("6750")
            || low.contains("6700")
        {
            GhPresetTier::Balanced
        } else if low.contains("7600")
            || low.contains("6650")
            || low.contains("6600")
            || low.contains("6500")
            || low.contains("6400")
        {
            GhPresetTier::Light
        } else if hw.vram_mb >= 15_500 {
            GhPresetTier::High
        } else if hw.vram_mb >= 10_000 {
            GhPresetTier::Balanced
        } else {
            GhPresetTier::Light
        }
    } else if is_intel {
        if low.contains("b580") || low.contains("b570") || low.contains("arc b") {
            GhPresetTier::Balanced
        } else if low.contains("a770") && hw.vram_mb >= 14_500 {
            GhPresetTier::Balanced
        } else if low.contains("arc a")
            || low.contains("a770")
            || low.contains("a750")
            || low.contains("a580")
            || low.contains("a380")
        {
            GhPresetTier::Light
        } else if hw.vram_mb >= 11_000 {
            GhPresetTier::Balanced
        } else {
            GhPresetTier::Light
        }
    } else if hw.vram_mb >= 15_500 {
        GhPresetTier::High
    } else if hw.vram_mb >= 10_000 {
        GhPresetTier::Balanced
    } else {
        GhPresetTier::Light
    };

    let base_tier = tier;
    let mut reasons = Vec::new();

    if is_laptop {
        tier = tier.down();
        reasons.push(
            "Laptop/Mobile/Max-Q GPU stepped down one tier for thermal & power headroom.".into(),
        );
    }
    if is_4k {
        tier = tier.down();
        reasons.push("4K display (7M+ px) stepped down one tier for steady frame times.".into());
    }
    if hw.vram_mb > 0 && hw.vram_mb < 7_500 && tier > GhPresetTier::Light {
        tier = GhPresetTier::Light;
        reasons.push(format!(
            "{} GB VRAM caps preset at Light to avoid eviction stutter.",
            hw.vram_mb.div_ceil(1024)
        ));
    } else if hw.vram_mb > 0 && hw.vram_mb < 10_000 && tier > GhPresetTier::Balanced {
        tier = GhPresetTier::Balanced;
        reasons.push(format!(
            "{} GB VRAM caps preset at Balanced to keep RT within budget.",
            hw.vram_mb.div_ceil(1024)
        ));
    } else if hw.vram_mb > 0 && hw.vram_mb < 14_500 && tier > GhPresetTier::High {
        tier = GhPresetTier::High;
        reasons.push(format!(
            "{} GB VRAM caps preset at High (Max requires 16 GB+).",
            hw.vram_mb.div_ceil(1024)
        ));
    }

    let is_rtx20_30 = is_nvidia
        && (matches!(hw.gpu_arch, GpuArch::NvidiaAmpere | GpuArch::NvidiaTuring)
            || low.contains("rtx 30")
            || low.contains("rtx 20"));

    let (upscaler, upscaler_mode, frame_generation) = golden_hour_fit_for_tier(tier, hw);
    if is_nvidia && upscaler == "dlss" && (is_rtx20_30 || (hw.vram_mb > 0 && hw.vram_mb < 7_500)) {
        reasons.push(
            "Using DLSS without RR (RTX 20/30 or <8 GB VRAM can show RR grain).".into(),
        );
    }

    let low_ram = hw.total_ram_mb > 0 && hw.total_ram_mb <= 16_896;
    // Note: HardwareProfile tracks logical_cpus (no separate physical_cores field).
    // 6-core/12-thread non-X3D CPUs report logical_cpus <= 12; X3D CPUs are exempted.
    let fewer_cores = hw.logical_cpus > 0 && hw.logical_cpus <= 12 && !cpu_is_x3d;
    let limit_busy_rows = fewer_cores || low_ram;

    if low_ram {
        reasons.push(format!(
            "RAM <= 16 GB ({} MB) — busy scene rows held at default.",
            hw.total_ram_mb
        ));
    } else if fewer_cores {
        reasons.push(format!(
            "{} logical threads (non-X3D) — busy scene rows held at default.",
            hw.logical_cpus
        ));
    }

    if reasons.is_empty() {
        reasons.push(format!(
            "{} speed class maps directly to {} ({} {} + FG {}).",
            hw.gpu_name,
            base_tier.name(),
            upscaler.to_ascii_uppercase(),
            upscaler_mode,
            frame_generation
        ));
    }

    GoldenHourAdvice {
        tier,
        reasons,
        upscaler,
        upscaler_mode,
        frame_generation,
        limit_busy_rows,
    }
}

/// VODKA `upscaler_sharpener` selection (`rcas` clean anti-ringing vs `cas` micro-contrast).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VodkaSharpenerMode {
    Rcas = 0,
    Cas = 1,
}

impl VodkaSharpenerMode {
    pub fn name(self) -> &'static str {
        match self {
            Self::Rcas => "AMD RCAS (Clean)",
            Self::Cas => "AMD CAS (Crisp)",
        }
    }

    pub fn ini_val(self) -> &'static str {
        match self {
            Self::Rcas => "rcas",
            Self::Cas => "cas",
        }
    }

    pub fn from_str(s: &str) -> Self {
        if s.trim().eq_ignore_ascii_case("cas") || s.trim() == "1" {
            Self::Cas
        } else {
            Self::Rcas
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Rcas => Self::Cas,
            Self::Cas => Self::Rcas,
        }
    }
}

impl Default for BoostConfig {
    fn default() -> Self {
        Self::for_hardware(&HardwareProfile::detect_basic())
    }
}

impl BoostConfig {
    /// Returns `true` when M0 is in strict Stock / 0-M0-Graphics-Intervention mode
    /// (`ActiveProfile::Template(SmartPreset::StockClean)` or `inject_enabled == false`).
    #[inline]
    pub fn is_stock_clean(&self) -> bool {
        !self.inject_enabled
            || matches!(
                self.active_profile,
                ActiveProfile::Template(SmartPreset::StockClean)
            )
    }

    pub fn for_hardware(hw: &HardwareProfile) -> Self {
        let mut cfg = Self {
            active_profile: ActiveProfile::Template(SmartPreset::SmartBalanced),
            f10_picture_target: F10PictureTarget::KeepUserCurrent,
            auto_tuned_gpu: if hw.vram_mb > 0 {
                hw.gpu_name.clone()
            } else {
                String::new()
            },
            auto_tuned_vram_mb: hw.vram_mb,

            open_vk: 0x2D,    // Insert (zero collision with Larp F7-F10!)
            trainer_vk: 0x73, // F4 (Built-In GTA VI Trainer)
            waypoint_vk: 0x75, // F6 (Instant Waypoint Teleport, 0 = Off)
            deliver_veh_vk: 0x00, // Off (Deliver Active Registered Ride, configurable)
            open_pad: crate::gamepad::DEFAULT_OPEN_PAD,
            trainer_pad: crate::gamepad::DEFAULT_TRAINER_PAD,
            waypoint_pad: crate::gamepad::DEFAULT_WAYPOINT_PAD,
            deliver_veh_pad: 0,
            auto_check_updates: true,
            auto_install_updates: true,
            mod_menu_only: false,
            quick_hotkeys: true,
            mouse_nav: true,
            input_hooks: true,
            language: Language::English,
            theme: ThemeId::M0Neon,
            hud_enabled: false,
            hud_sparkline: true,
            hud_corner: HudCorner::BottomLeft,
            ui_scale: UiScaleMode::Auto,
            show_impact_card: true,
            auto_open_banner_toast: true,

            governor_enabled: true,
            audio_guard_xma: true,
            dsp_reverb_bypass: false,
            render_thread_priority: 1,
            dstorage_thread_priority: 0,
            compiler_throttle: hw.recommended_compiler_throttle(),
            process_priority: ProcessPrio::AboveNormal,
            disable_eco_qos: true,
            high_res_timer_1ms: true,
            keep_awake: true,
            fps_cap: 0,
            keep_ram_gb: hw.recommended_keep_ram_gb(),

            inject_enabled: true,
            pipeline_wait_ms: hw.recommended_pipeline_wait_ms(),
            keep_drawn_pipelines: true,
            keep_world_load: false,
            // Strictly honor Larp v1.3.1's official 64 GB+ RAM requirement (never auto-enable on <=32 GB!).
            keep_graphics_pipelines: hw.total_ram_mb >= HardwareProfile::KEEP_GRAPHICS_PIPELINES_MIN_RAM_MB,
            // Opt-in only (matches Larp default OFF): prewarming quad variants doubles live graphics PSOs
            // and floods NVIDIA's D3D Background Thread recompilers, triggering nvwgf2umx 0xC0000409 races.
            quad_prewarm: false,
            // Opt-in only (matches Larp default OFF): keeps existing shader cache intact without mass recompile.
            host_float_fast: false,
            residency_priority: true,
            wait_spin_us: hw.recommended_wait_spin_us(),
            nvapi_cvv: hw.is_nvidia && hw.gpu_arch == GpuArch::NvidiaTuring,
            weather_fix: true,
            texture_at_cache: false,
            copy_memo: false,
            descriptor_stripes: DescriptorStripesMode::Default64,
            preload_threads: PreloadThreadsMode::Auto,
            pipeline_hold_prio: PipelineHoldPrioMode::Below,
            subrender_workers: hw.recommended_subrender_workers(),
            cores_mode: hw.recommended_cores_mode(),
            dstorage_staging_mb: hw.recommended_dstorage_staging_mb(),
            dstorage_workers: hw.recommended_dstorage_workers(),
            dstorage_cache_gb: hw.recommended_dstorage_cache_gb(),

            auto_vram_tuning: true,
            stream_budget_mb: hw.recommended_stream_budget_mb(),
            card_budget_mb: 0,
            alias_share: hw.recommended_alias_share(),
            kept_mips_mb: hw.recommended_kept_mips_mb(),
            rt_positions_mb: hw.recommended_rt_positions_mb(),
            amd_crash_shield: false,
            memory_orphans: false,

            neural_clarity: hw.recommended_neural_clarity(),
            picture: if hw.is_nvidia {
                PictureSettings::from_preset(PicturePreset::CrispNoBlur)
            } else {
                PictureSettings::default()
            },
            rs_anti_blur: true,
            rs_motion_sharpness_pct: if hw.is_nvidia { 100 } else { 45 },
            dlss_preset: if hw.supports_dlss_fg() {
                DlssPresetMode::ModelM
            } else {
                DlssPresetMode::ModelK
            },
            nvidia_shadow_replace: hw.recommended_shadow_replace(),
            keep_game_taa: false,
            reflex_mode: if hw.is_nvidia {
                ReflexMode::Reflex1
            } else {
                ReflexMode::Off
            },
            reflex_sleep: false,
            reflex2_allow_fg: false,
            reflex2_anti_smear: true,
            reflex2_draw_ahead_pct: 70,
            reflex2_truekeys: false,
            display_mode: DisplayModeOpt::Borderless,
            borderless_flip: BorderlessFlipMode::Auto,
            no_tearing: false,
            hdr_enabled: hw.windows_hdr_active,
            stretch_aspect: false,
            prompts_mode: PromptsModeOpt::Auto,
            mouse_camera: MouseCameraMode::AutoDirect,
            keyboard_driving: false,
            flight_mouse: false,
            fg_hudless: true,
            fg_pace_made: true,
            mfg_unlocker: hw.supports_ada_builtin_mfg_unlock(),
            even_pacing: false,
            amd_antilag2: hw.is_amd,
            fsr_fg_version: FsrFgVersionMode::Auto,
            upscaler_choice: UpscalerChoiceMode::Auto,
            frame_generator_choice: FrameGeneratorChoiceMode::Auto,
            fsr_auto_exposure: true,
            amd_inline_small_copies: false,
            ds_triggers: true,
            trainer_compat: true,
            auto_launch_zrox: false,
            larp_perf_overlay_boot: false,

            dlss5_enabled: false,
            dlss5_neural_opt_out: false,
            dlss5_capture_mode: Dlss5CaptureMode::DdaDisplay,
            dlss5_input_cap: 0,
            dlss5_profile: Dlss5Profile::Natural,
            dlss5_style: Dlss5Style::Natural,
            dlss5_intensity_pct: 100,
            dlss5_local_tone_pct: 70,
            dlss5_local_structure_pct: 120,
            dlss5_skin_structure_pct: 50,
            dlss5_work_scale_pct: hw.recommended_dlss5_work_scale_pct(),
            dlss5_nr_interval: 1,
            dlss5_nr_passes: hw.recommended_dlss5_nr_passes(),
            dlss5_stabilizer: true,
            dlss5_fg_mult: 0,
            dlss5_fg_lite: false,
            dlss5_split_pct: 0,
            dlss5_hdr_mode: Dlss5HdrMode::Auto,
            dlss5_arch_spoof: Dlss5ArchSpoofMode::Auto,
            dlss5_pause_clarity: true,
            dlss5_transfer_strength_pct: 100,
            dlss5_colour_strength_pct: 100,
            dlss5_skin_protection: true,
            dlss5_presr_spatial_comp: true,
            dlss5_nr_preset: Dlss5NrPreset::Auto,
            dlss5_phase_profiler: false,
            dlss5_lens_exposure: 0.0,
            dlss5_lens_contrast: 1.0,
            dlss5_lens_saturation: 1.0,
            dlss5_lens_warmth: 0.0,
            dlss5_lens_tint: 0.0,
            dlss5_stab_strength_pct: 60,
            dlss5_gpu_wait_capture: true,
            dlss5_fg_ui_protect: false,

            vodka_ray_reconstruction: hw.is_nvidia,
            ultra_rt_visuals: false,
            ps5_pro_quality: false,
            vodka_sharpener: VodkaSharpenerMode::Rcas,
            vodka_async_compute: false,
            vodka_vsync: false,
            vodka_hide_pipeline_banner: false,
            vodka_draw_scale_pct: 100,
            vodka_crowd_density_pct: 100,
            vodka_traffic_density_pct: 100,
            bogdy_streamline_shield: false,
            gh_rr_raw: true,
            gh_rr_coat: true,
            gh_rt_gi_ultra: true,
            gh_skip_aim_prefetch: true,
            gh_wave_folded: true,
            gh_d16_bias: true,
            gh_record_room: true,
            gh_native_menu: true,
            vodka_sync_mask: VodkaSyncMask::NONE,
        };
        cfg.enforce_reflex2_mutual_exclusion(hw);
        cfg.sanitize_guardrails();
        cfg.vodka_sync_mask = VodkaSyncMask::NONE;
        cfg
    }

    /// Effective native Frame Generation multiplier ceiling for F10 sync & presets.
    /// Returns `4` (up to `6x` in F10) on RTX 50 Blackwell natively AND on RTX 40 Ada when
    /// `mfg_unlocker` (`LARP_MFG_UNLOCKER=1`) is enabled; otherwise `2`.
    pub fn effective_max_fg_mult(&self, hw: &HardwareProfile) -> u32 {
        if hw.supports_dlss_mfg() || (hw.supports_ada_builtin_mfg_unlock() && self.mfg_unlocker) {
            4
        } else {
            2
        }
    }

    /// Resolves whether the isolated DLSS 5 worker should receive `NS_ARCH_SPOOF=1`.
    pub fn resolve_dlss5_arch_spoof(&self, hw: &HardwareProfile) -> bool {
        match self.dlss5_arch_spoof {
            Dlss5ArchSpoofMode::Auto => hw.needs_dlss5_arch_spoof(),
            Dlss5ArchSpoofMode::ForceOn => true,
            Dlss5ArchSpoofMode::ForceOff => false,
        }
    }

    /// Enforces NVIDIA RTX gating and strict Frame Warp mutual exclusion (disables MFG Unlocker
    /// unless `reflex2_allow_fg` is enabled for patched `vodka-fw`, plus external DLSS-G, FPS caps,
    /// V-Sync & no-tearing while leaving AMD/Intel completely untouched).
    pub fn enforce_reflex2_mutual_exclusion(&mut self, hw: &HardwareProfile) {
        if self.reflex_mode == ReflexMode::Reflex2FrameWarp {
            if !hw.supports_reflex2() {
                self.reflex_mode = if hw.is_nvidia {
                    ReflexMode::Reflex1
                } else {
                    ReflexMode::Off
                };
                return;
            }
            if !self.reflex2_allow_fg {
                self.mfg_unlocker = false;
            }
            self.dlss5_fg_mult = 0;
            self.fps_cap = 0;
            self.vodka_vsync = false;
            self.no_tearing = false;
        }
    }

    /// Re-runs full hardware auto-tuning while preserving personal UI & input preferences.
    pub fn apply_hardware_auto_tune(&mut self, hw: &HardwareProfile) {
        let keep_vk = self.open_vk;
        let keep_trainer_vk = self.trainer_vk;
        let keep_wp_vk = self.waypoint_vk;
        let keep_dv_vk = self.deliver_veh_vk;
        let keep_open_pad = self.open_pad;
        let keep_trainer_pad = self.trainer_pad;
        let keep_wp_pad = self.waypoint_pad;
        let keep_dv_pad = self.deliver_veh_pad;
        let keep_upd = self.auto_check_updates;
        let keep_auto_inst = self.auto_install_updates;
        let keep_mod_only = self.mod_menu_only;
        let keep_lang = self.language;
        let keep_theme = self.theme;
        let keep_hud = self.hud_enabled;
        let keep_spark = self.hud_sparkline;
        let keep_corner = self.hud_corner;
        let keep_ui_scale = self.ui_scale;
        let keep_impact = self.show_impact_card;
        let keep_quick = self.quick_hotkeys;
        let keep_mouse = self.mouse_nav;
        let keep_input_hooks = self.input_hooks;
        let keep_hdr = self.hdr_enabled;
        let keep_prompts = self.prompts_mode;
        let keep_mouse_cam = self.mouse_camera;
        let keep_kb_drive = self.keyboard_driving;
        let keep_flight_mouse = self.flight_mouse;
        let keep_ds = self.ds_triggers;
        let keep_dsp_reverb = self.dsp_reverb_bypass;
        let keep_amd_shield = self.amd_crash_shield;
        let keep_world_load = self.keep_world_load;
        let keep_desc_stripes = self.descriptor_stripes;
        let keep_no_tearing = self.no_tearing;
        let keep_even_pacing = self.even_pacing;
        let keep_amd_antilag2 = self.amd_antilag2;
        let keep_fsr_fg_ver = self.fsr_fg_version;
        let keep_upscaler_choice = self.upscaler_choice;
        let keep_fg_choice = self.frame_generator_choice;
        let keep_fsr_auto_exp = self.fsr_auto_exposure;
        let keep_amd_inline_cp = self.amd_inline_small_copies;
        let keep_weather_fix = self.weather_fix;
        let keep_reflex_mode = self.reflex_mode;
        let keep_reflex2_allow_fg = self.reflex2_allow_fg;
        let keep_reflex2_anti_smear = self.reflex2_anti_smear;
        let keep_reflex2_draw_ahead = self.reflex2_draw_ahead_pct;
        let keep_reflex2_truekeys = self.reflex2_truekeys;
        let keep_picture = self.picture;
        let keep_rs_anti_blur = self.rs_anti_blur;
        let keep_rs_motion_sharp = self.rs_motion_sharpness_pct;

        *self = Self::for_hardware(hw);
        self.open_vk = keep_vk;
        self.trainer_vk = keep_trainer_vk;
        self.waypoint_vk = keep_wp_vk;
        self.deliver_veh_vk = keep_dv_vk;
        self.open_pad = keep_open_pad;
        self.trainer_pad = keep_trainer_pad;
        self.waypoint_pad = keep_wp_pad;
        self.deliver_veh_pad = keep_dv_pad;
        self.auto_check_updates = keep_upd;
        self.auto_install_updates = keep_auto_inst;
        self.mod_menu_only = keep_mod_only;
        self.language = keep_lang;
        self.theme = keep_theme;
        self.hud_enabled = keep_hud;
        self.hud_sparkline = keep_spark;
        self.hud_corner = keep_corner;
        self.ui_scale = keep_ui_scale;
        self.show_impact_card = keep_impact;
        self.quick_hotkeys = keep_quick;
        self.mouse_nav = keep_mouse;
        self.input_hooks = keep_input_hooks;
        self.hdr_enabled = keep_hdr;
        self.prompts_mode = keep_prompts;
        self.mouse_camera = keep_mouse_cam;
        self.keyboard_driving = keep_kb_drive;
        self.flight_mouse = keep_flight_mouse;
        self.ds_triggers = keep_ds;
        self.dsp_reverb_bypass = keep_dsp_reverb;
        self.amd_crash_shield = keep_amd_shield;
        self.keep_world_load = keep_world_load;
        self.descriptor_stripes = keep_desc_stripes;
        self.no_tearing = keep_no_tearing;
        self.even_pacing = keep_even_pacing;
        self.amd_antilag2 = keep_amd_antilag2 || hw.is_amd;
        self.fsr_fg_version = keep_fsr_fg_ver;
        self.upscaler_choice = keep_upscaler_choice;
        self.frame_generator_choice = keep_fg_choice;
        self.fsr_auto_exposure = keep_fsr_auto_exp;
        self.amd_inline_small_copies = keep_amd_inline_cp;
        self.weather_fix = keep_weather_fix;
        self.reflex_mode = keep_reflex_mode;
        self.reflex2_allow_fg = keep_reflex2_allow_fg;
        self.reflex2_anti_smear = keep_reflex2_anti_smear;
        self.reflex2_draw_ahead_pct = keep_reflex2_draw_ahead;
        self.reflex2_truekeys = keep_reflex2_truekeys;
        self.picture = keep_picture;
        self.rs_anti_blur = keep_rs_anti_blur;
        self.rs_motion_sharpness_pct = keep_rs_motion_sharp;
        self.active_profile = ActiveProfile::Template(SmartPreset::SmartBalanced);
        self.vodka_sync_mask = VodkaSyncMask::FIRST_BOOT_OR_PRESET;
        self.enforce_reflex2_mutual_exclusion(hw);
        self.sanitize_guardrails();
    }

    /// Runs full hardware auto-tuning AND selects the optimal Larp F10 `settings.ini` profile
    /// (resolution, DLSS/FSR upscaler, Streamline DLSS FG / MFG Unlocker 3x-4x, Reflex Boost,
    /// texture detail & motion blur) for 1-click F10 compatibility sync.
    pub fn apply_hardware_auto_tune_with_f10(&mut self, hw: &HardwareProfile) {
        self.apply_hardware_auto_tune(hw);
        if hw.supports_ada_builtin_mfg_unlock() {
            self.mfg_unlocker = true;
        }
        self.f10_picture_target = hw.recommended_f10_target_for_cfg(self);
        self.vodka_sync_mask = VodkaSyncMask::ALL;
        // Never allow built-in DLSS 5 FG to stack on top of Larp native F10 Frame Gen!
        if self.f10_picture_target.enables_larp_fg() {
            self.dlss5_fg_mult = 0;
        }
        self.sanitize_guardrails();
    }

    #[inline]
    pub fn mark_vodka_sync(&mut self, mask: VodkaSyncMask) {
        self.vodka_sync_mask.insert(mask);
    }

    #[inline]
    pub fn clear_vodka_sync(&mut self) {
        self.vodka_sync_mask.clear();
    }

    pub fn mark_custom_tweak(&mut self) {
        self.active_profile = ActiveProfile::Custom;
    }

    pub fn apply_preset(&mut self, preset: SmartPreset, hw: &HardwareProfile) {
        let keep_vk = self.open_vk;
        let keep_trainer_vk = self.trainer_vk;
        let keep_wp_vk = self.waypoint_vk;
        let keep_dv_vk = self.deliver_veh_vk;
        let keep_open_pad = self.open_pad;
        let keep_trainer_pad = self.trainer_pad;
        let keep_wp_pad = self.waypoint_pad;
        let keep_dv_pad = self.deliver_veh_pad;
        let keep_upd = self.auto_check_updates;
        let keep_auto_inst = self.auto_install_updates;
        let keep_mod_only = self.mod_menu_only;
        let keep_lang = self.language;
        let keep_theme = self.theme;
        let keep_hud = self.hud_enabled;
        let keep_spark = self.hud_sparkline;
        let keep_corner = self.hud_corner;
        let keep_ui_scale = self.ui_scale;
        let keep_impact = self.show_impact_card;
        let keep_quick = self.quick_hotkeys;
        let keep_mouse = self.mouse_nav;
        let keep_input_hooks = self.input_hooks;
        let keep_hdr = self.hdr_enabled;
        let keep_flip = self.borderless_flip;
        let keep_no_tearing = self.no_tearing;
        let keep_prompts = self.prompts_mode;
        let keep_mouse_cam = self.mouse_camera;
        let keep_kb_drive = self.keyboard_driving;
        let keep_flight_mouse = self.flight_mouse;
        let keep_fg_hudless = self.fg_hudless;
        let keep_fg_pace_made = self.fg_pace_made;
        let keep_mfg_unlocker = self.mfg_unlocker;
        let keep_even_pacing = self.even_pacing;
        let keep_amd_antilag2 = self.amd_antilag2;
        let keep_fsr_fg_ver = self.fsr_fg_version;
        let keep_upscaler_choice = self.upscaler_choice;
        let keep_fg_choice = self.frame_generator_choice;
        let keep_fsr_auto_exp = self.fsr_auto_exposure;
        let keep_amd_inline_cp = self.amd_inline_small_copies;
        let keep_shadow_fix = self.nvidia_shadow_replace;
        let keep_drawn_pso = self.keep_drawn_pipelines;
        let keep_world_load = self.keep_world_load;
        let keep_gfx_pso = self.keep_graphics_pipelines;
        let keep_quad_prewarm = self.quad_prewarm;
        let keep_host_float = self.host_float_fast;
        let keep_residency_prio = self.residency_priority;
        let keep_wait_spin = self.wait_spin_us;
        let keep_nvapi_cvv = self.nvapi_cvv;
        let keep_weather_fix = self.weather_fix;
        let keep_reflex_mode = self.reflex_mode;
        let keep_reflex2_allow_fg = self.reflex2_allow_fg;
        let keep_reflex2_anti_smear = self.reflex2_anti_smear;
        let keep_reflex2_draw_ahead = self.reflex2_draw_ahead_pct;
        let keep_reflex2_truekeys = self.reflex2_truekeys;
        let keep_picture = self.picture;
        let keep_rs_anti_blur = self.rs_anti_blur;
        let keep_rs_motion_sharp = self.rs_motion_sharpness_pct;
        let keep_tex_cache = self.texture_at_cache;
        let keep_copy_memo = self.copy_memo;
        let keep_desc_stripes = self.descriptor_stripes;
        let keep_auto_zrox = self.auto_launch_zrox;
        let keep_dsp_reverb = self.dsp_reverb_bypass;
        let keep_amd_shield = self.amd_crash_shield;
        let keep_dlss5_enabled = self.dlss5_enabled;
        let keep_dlss5_opt_out = self.dlss5_neural_opt_out;
        let keep_dlss5_cap_mode = self.dlss5_capture_mode;
        let keep_dlss5_input_cap = self.dlss5_input_cap;
        let keep_dlss5_profile = self.dlss5_profile;
        let keep_dlss5_style = self.dlss5_style;
        let keep_dlss5_int = self.dlss5_intensity_pct;
        let keep_dlss5_tone = self.dlss5_local_tone_pct;
        let keep_dlss5_str = self.dlss5_local_structure_pct;
        let keep_dlss5_skin = self.dlss5_skin_structure_pct;
        let keep_dlss5_scale = self.dlss5_work_scale_pct;
        let keep_dlss5_intv = self.dlss5_nr_interval;
        let keep_dlss5_passes = self.dlss5_nr_passes;
        let keep_dlss5_stab = self.dlss5_stabilizer;
        let keep_dlss5_fg = self.dlss5_fg_mult;
        let keep_dlss5_lite = self.dlss5_fg_lite;
        let keep_dlss5_hdr = self.dlss5_hdr_mode;
        let keep_dlss5_spoof = self.dlss5_arch_spoof;
        let keep_dlss5_pause = self.dlss5_pause_clarity;
        let keep_dlss5_xform = self.dlss5_transfer_strength_pct;
        let keep_dlss5_col = self.dlss5_colour_strength_pct;
        let keep_dlss5_skin_prot = self.dlss5_skin_protection;
        let keep_dlss5_spatial = self.dlss5_presr_spatial_comp;
        let keep_dlss5_nr_preset = self.dlss5_nr_preset;
        let keep_dlss5_phase_prof = self.dlss5_phase_profiler;
        let keep_dlss5_lens_exp = self.dlss5_lens_exposure;
        let keep_dlss5_lens_con = self.dlss5_lens_contrast;
        let keep_dlss5_lens_sat = self.dlss5_lens_saturation;
        let keep_dlss5_lens_wrm = self.dlss5_lens_warmth;
        let keep_dlss5_lens_tnt = self.dlss5_lens_tint;
        let keep_dlss5_stab_str = self.dlss5_stab_strength_pct;
        let keep_dlss5_gpu_wait = self.dlss5_gpu_wait_capture;
        let keep_dlss5_ui_prot = self.dlss5_fg_ui_protect;

        *self = Self::for_hardware(hw);
        self.open_vk = keep_vk;
        self.trainer_vk = keep_trainer_vk;
        self.waypoint_vk = keep_wp_vk;
        self.deliver_veh_vk = keep_dv_vk;
        self.open_pad = keep_open_pad;
        self.trainer_pad = keep_trainer_pad;
        self.waypoint_pad = keep_wp_pad;
        self.deliver_veh_pad = keep_dv_pad;
        self.auto_check_updates = keep_upd;
        self.auto_install_updates = keep_auto_inst;
        self.mod_menu_only = keep_mod_only;
        self.language = keep_lang;
        self.theme = keep_theme;
        self.hud_enabled = keep_hud;
        self.hud_sparkline = keep_spark;
        self.hud_corner = keep_corner;
        self.ui_scale = keep_ui_scale;
        self.show_impact_card = keep_impact;
        self.quick_hotkeys = keep_quick;
        self.mouse_nav = keep_mouse;
        self.input_hooks = keep_input_hooks;
        self.hdr_enabled = keep_hdr;
        self.borderless_flip = keep_flip;
        self.no_tearing = keep_no_tearing;
        self.prompts_mode = keep_prompts;
        self.mouse_camera = keep_mouse_cam;
        self.keyboard_driving = keep_kb_drive;
        self.flight_mouse = keep_flight_mouse;
        self.fg_hudless = keep_fg_hudless;
        self.fg_pace_made = keep_fg_pace_made;
        self.mfg_unlocker = keep_mfg_unlocker;
        self.even_pacing = keep_even_pacing;
        self.amd_antilag2 = keep_amd_antilag2;
        self.fsr_fg_version = keep_fsr_fg_ver;
        self.upscaler_choice = keep_upscaler_choice;
        self.frame_generator_choice = keep_fg_choice;
        self.fsr_auto_exposure = keep_fsr_auto_exp;
        self.amd_inline_small_copies = keep_amd_inline_cp;
        self.nvidia_shadow_replace = keep_shadow_fix;
        self.keep_drawn_pipelines = keep_drawn_pso;
        self.keep_world_load = keep_world_load;
        self.keep_graphics_pipelines = keep_gfx_pso
            && (hw.total_ram_mb == 0
                || hw.total_ram_mb >= HardwareProfile::KEEP_GRAPHICS_PIPELINES_MIN_RAM_MB);
        self.quad_prewarm = keep_quad_prewarm;
        self.host_float_fast = keep_host_float;
        self.residency_priority = keep_residency_prio;
        self.wait_spin_us = keep_wait_spin;
        self.nvapi_cvv = keep_nvapi_cvv;
        self.weather_fix = keep_weather_fix;
        self.reflex_mode = keep_reflex_mode;
        self.reflex2_allow_fg = keep_reflex2_allow_fg;
        self.reflex2_anti_smear = keep_reflex2_anti_smear;
        self.reflex2_draw_ahead_pct = keep_reflex2_draw_ahead;
        self.reflex2_truekeys = keep_reflex2_truekeys;
        self.picture = keep_picture;
        self.rs_anti_blur = keep_rs_anti_blur;
        self.rs_motion_sharpness_pct = keep_rs_motion_sharp;
        self.texture_at_cache = keep_tex_cache;
        self.copy_memo = keep_copy_memo;
        self.descriptor_stripes = keep_desc_stripes;
        self.auto_launch_zrox = keep_auto_zrox;
        self.dsp_reverb_bypass = keep_dsp_reverb;
        self.amd_crash_shield = keep_amd_shield;
        self.dlss5_enabled = keep_dlss5_enabled;
        self.dlss5_neural_opt_out = keep_dlss5_opt_out;
        self.dlss5_capture_mode = keep_dlss5_cap_mode;
        self.dlss5_input_cap = keep_dlss5_input_cap;
        self.dlss5_profile = keep_dlss5_profile;
        self.dlss5_style = keep_dlss5_style;
        self.dlss5_intensity_pct = keep_dlss5_int;
        self.dlss5_local_tone_pct = keep_dlss5_tone;
        self.dlss5_local_structure_pct = keep_dlss5_str;
        self.dlss5_skin_structure_pct = keep_dlss5_skin;
        self.dlss5_work_scale_pct = keep_dlss5_scale;
        self.dlss5_nr_interval = keep_dlss5_intv;
        self.dlss5_nr_passes = keep_dlss5_passes;
        self.dlss5_stabilizer = keep_dlss5_stab;
        self.dlss5_fg_mult = keep_dlss5_fg;
        self.dlss5_fg_lite = keep_dlss5_lite;
        self.dlss5_hdr_mode = keep_dlss5_hdr;
        self.dlss5_arch_spoof = keep_dlss5_spoof;
        self.dlss5_pause_clarity = keep_dlss5_pause;
        self.dlss5_transfer_strength_pct = keep_dlss5_xform;
        self.dlss5_colour_strength_pct = keep_dlss5_col;
        self.dlss5_skin_protection = keep_dlss5_skin_prot;
        self.dlss5_presr_spatial_comp = keep_dlss5_spatial;
        self.dlss5_nr_preset = keep_dlss5_nr_preset;
        self.dlss5_phase_profiler = keep_dlss5_phase_prof;
        self.dlss5_lens_exposure = keep_dlss5_lens_exp;
        self.dlss5_lens_contrast = keep_dlss5_lens_con;
        self.dlss5_lens_saturation = keep_dlss5_lens_sat;
        self.dlss5_lens_warmth = keep_dlss5_lens_wrm;
        self.dlss5_lens_tint = keep_dlss5_lens_tnt;
        self.dlss5_stab_strength_pct = keep_dlss5_stab_str;
        self.dlss5_gpu_wait_capture = keep_dlss5_gpu_wait;
        self.dlss5_fg_ui_protect = keep_dlss5_ui_prot;

        let preset = if preset == SmartPreset::Dlss5Neural && !hw.is_nvidia {
            SmartPreset::SmartBalanced
        } else {
            preset
        };

        let apply_nvidia_standard_defaults = |cfg: &mut Self| {
            if hw.is_nvidia {
                cfg.dlss_preset = if hw.supports_dlss_fg() {
                    DlssPresetMode::ModelM
                } else {
                    DlssPresetMode::ModelK
                };
                cfg.picture = PictureSettings::from_preset(PicturePreset::CrispNoBlur);
                cfg.rs_anti_blur = true;
                cfg.rs_motion_sharpness_pct = 100;
                cfg.reflex_mode = ReflexMode::Reflex1;
                cfg.dlss5_enabled = false;
                cfg.dlss5_fg_mult = 0;
            }
        };

        self.ultra_rt_visuals = false;
        self.ps5_pro_quality = false;
        let adv = golden_hour_preset_advice(hw);
        // Keep Golden Hour stability fixes ON across all tuned presets.
        self.gh_skip_aim_prefetch = true;
        self.gh_wave_folded = true;
        self.gh_d16_bias = true;
        self.gh_record_room = true;

        match preset {
            SmartPreset::SmartBalanced => {
                self.f10_picture_target = F10PictureTarget::KeepUserCurrent;
                self.neural_clarity = hw.recommended_neural_clarity();
                self.gh_rt_gi_ultra = adv.tier == GhPresetTier::Max;
                self.gh_rr_raw = adv.tier >= GhPresetTier::High;
                self.gh_rr_coat = true;
                self.vodka_ray_reconstruction = adv.upscaler == "dlss-rr";
                self.vodka_async_compute = false;
                self.vodka_draw_scale_pct = 100;
                if adv.limit_busy_rows {
                    self.vodka_crowd_density_pct = 75;
                    self.vodka_traffic_density_pct = 75;
                } else {
                    self.vodka_crowd_density_pct = 100;
                    self.vodka_traffic_density_pct = 100;
                }
                apply_nvidia_standard_defaults(self);
            }
            SmartPreset::MaxFpsSeriesS => {
                let res = hw.display_res_tier();
                let low_hz = hw.is_low_refresh_panel();
                self.f10_picture_target = if res == 1080 || (hw.vram_mb > 0 && hw.vram_mb < 11_500)
                {
                    if low_hz {
                        F10PictureTarget::SeriesS1080NoFg
                    } else {
                        F10PictureTarget::SeriesS1080Quality2xFg
                    }
                } else if low_hz {
                    F10PictureTarget::SeriesS1440NoFg
                } else {
                    F10PictureTarget::SeriesS1440Quality2xFg
                };
                self.pipeline_wait_ms = hw.recommended_pipeline_wait_ms();
                // Zero-copy native upscaler sharpening + RS Motion-Adaptive RCAS gives maximum FPS!
                self.neural_clarity = NeuralClarityMode::Off;
                self.rs_anti_blur = true;
                self.gh_rt_gi_ultra = false;
                self.gh_rr_raw = false;
                self.gh_rr_coat = true;
                self.vodka_ray_reconstruction = false;
                self.vodka_async_compute = false;
                self.vodka_draw_scale_pct = 75;
                self.vodka_crowd_density_pct = 75;
                self.vodka_traffic_density_pct = 75;
                apply_nvidia_standard_defaults(self);
            }
            SmartPreset::SeriesXBalanced => {
                let res = hw.display_res_tier();
                let low_hz = hw.is_low_refresh_panel();
                self.f10_picture_target = if res == 1080 || (hw.vram_mb > 0 && hw.vram_mb < 10_500)
                {
                    if low_hz {
                        F10PictureTarget::SeriesX1080NoFg
                    } else {
                        F10PictureTarget::SeriesX1080Quality2xFg
                    }
                } else if res == 2160 && (hw.vram_mb == 0 || hw.vram_mb >= 14_500) {
                    if low_hz {
                        F10PictureTarget::SeriesX4kNoFg
                    } else {
                        F10PictureTarget::SeriesX4kQuality3xFg
                    }
                } else if low_hz {
                    F10PictureTarget::SeriesX1440NoFg
                } else {
                    F10PictureTarget::SeriesX1440Quality2xFg
                };
                self.pipeline_wait_ms = hw.recommended_pipeline_wait_ms();
                self.neural_clarity = hw.recommended_neural_clarity();
                self.rs_anti_blur = true;
                self.gh_rt_gi_ultra = false;
                self.gh_rr_raw = false;
                self.gh_rr_coat = true;
                self.vodka_ray_reconstruction = adv.upscaler == "dlss-rr";
                self.vodka_async_compute = false;
                self.vodka_draw_scale_pct = 85;
                if adv.limit_busy_rows {
                    self.vodka_crowd_density_pct = 75;
                    self.vodka_traffic_density_pct = 75;
                } else {
                    self.vodka_crowd_density_pct = 100;
                    self.vodka_traffic_density_pct = 100;
                }
                apply_nvidia_standard_defaults(self);
            }
            SmartPreset::MaxRtDlss5CitySafe
            | SmartPreset::MaxRtSeriesS2k
            | SmartPreset::MaxRtSeriesX4k
            | SmartPreset::MaxRtSeriesS4k => {
                let res = hw.display_res_tier();
                let low_hz = hw.is_low_refresh_panel();
                let use_series_s =
                    matches!(preset, SmartPreset::MaxRtSeriesS2k | SmartPreset::MaxRtSeriesS4k);
                let want_4k =
                    matches!(preset, SmartPreset::MaxRtSeriesX4k | SmartPreset::MaxRtSeriesS4k);
                self.f10_picture_target = match (use_series_s, res, want_4k) {
                    (false, 1080, _) => {
                        if low_hz {
                            F10PictureTarget::SeriesX1080NoFg
                        } else {
                            F10PictureTarget::SeriesX1080Quality2xFg
                        }
                    }
                    (true, 1080, _) => {
                        if low_hz {
                            F10PictureTarget::SeriesS1080NoFg
                        } else {
                            F10PictureTarget::SeriesS1080Quality2xFg
                        }
                    }
                    (false, 2160, true) => F10PictureTarget::SeriesX4kMaxRtDlss5,
                    (true, 2160, true) => F10PictureTarget::SeriesS4kMaxRtDlss5,
                    (false, _, _) => F10PictureTarget::SeriesX1440MaxRtDlss5,
                    (true, _, _) => F10PictureTarget::SeriesS1440MaxRtDlss5,
                };
                self.compiler_throttle = hw.recommended_compiler_throttle();
                self.keep_ram_gb = hw.recommended_keep_ram_gb();
                self.pipeline_wait_ms = hw.recommended_pipeline_wait_ms();
                self.preload_threads = PreloadThreadsMode::Auto;
                self.quad_prewarm = false;
                self.dstorage_staging_mb = hw.recommended_dstorage_staging_mb();
                self.dstorage_workers = hw.recommended_dstorage_workers();
                self.dstorage_cache_gb = hw.recommended_dstorage_cache_gb().max(128);
                self.auto_vram_tuning = false;
                self.stream_budget_mb = hw.recommended_stream_budget_mb();
                self.alias_share = hw.recommended_alias_share();
                self.kept_mips_mb = hw.recommended_kept_mips_mb();
                self.rt_positions_mb = if hw.is_amd {
                    hw.recommended_rt_positions_mb()
                } else if hw.vram_mb == 0 || hw.vram_mb >= 14_500 {
                    2048
                } else {
                    1024
                };
                // Avoid per-frame full-res CopyResource tax by default; native sharpening +
                // RS Motion-Adaptive RCAS + DLSS Preset M deliver max FPS and crisp pans!
                self.neural_clarity = NeuralClarityMode::Off;
                self.rs_anti_blur = true;
                self.vodka_ray_reconstruction = hw.is_nvidia;
                self.vodka_async_compute = false;
                self.vodka_draw_scale_pct = 100;
                self.vodka_crowd_density_pct = 100;
                self.vodka_traffic_density_pct = 100;
                apply_nvidia_standard_defaults(self);
            }
            SmartPreset::Ps5ProQuality => {
                // Inspired by VIctory Bogdy V3.0 `ps5.rs` & larp-more-better `PS5 Pro.ini`:
                // Series X Hardware RT + High/Ultra shadows/BVH + VRS off (12 GB+ VRAM recommended).
                let res = hw.display_res_tier();
                let low_hz = hw.is_low_refresh_panel();
                self.f10_picture_target = if res == 1080 {
                    if low_hz {
                        F10PictureTarget::SeriesX1080NoFg
                    } else {
                        F10PictureTarget::SeriesX1080Quality2xFg
                    }
                } else if res == 2160 {
                    if low_hz {
                        F10PictureTarget::SeriesX4kNoFg
                    } else {
                        F10PictureTarget::SeriesX4kQuality3xFg
                    }
                } else if low_hz {
                    F10PictureTarget::SeriesX1440NoFg
                } else {
                    F10PictureTarget::SeriesX1440Quality2xFg
                };
                apply_nvidia_standard_defaults(self);
                self.ps5_pro_quality = true;
                self.ultra_rt_visuals = false;
                self.dlss_preset = if hw.supports_dlss_fg() {
                    DlssPresetMode::ModelM
                } else if hw.is_nvidia {
                    DlssPresetMode::ModelK
                } else {
                    self.dlss_preset
                };
                self.stream_budget_mb = hw.recommended_stream_budget_mb();
                self.alias_share = hw.recommended_alias_share();
                self.kept_mips_mb = hw.recommended_kept_mips_mb();
                self.rt_positions_mb = hw.recommended_rt_positions_mb();
                self.pipeline_wait_ms = hw.recommended_pipeline_wait_ms();
                self.neural_clarity = NeuralClarityMode::Off;
                self.vodka_sharpener = VodkaSharpenerMode::Rcas;
                self.rs_anti_blur = true;
                self.gh_rr_raw = true;
                self.gh_rr_coat = true;
                self.gh_rt_gi_ultra = hw.vram_mb == 0 || hw.vram_mb >= 14_500;
                self.vodka_ray_reconstruction = hw.is_nvidia && (hw.vram_mb == 0 || hw.vram_mb >= 8_000);
                self.vodka_async_compute = false;
                self.weather_fix = true;
                self.vodka_draw_scale_pct = 100;
                self.vodka_crowd_density_pct = 100;
                self.vodka_traffic_density_pct = 100;
            }
            SmartPreset::MaxVisualsRt => {
                let res = hw.display_res_tier();
                let low_hz = hw.is_low_refresh_panel();
                self.f10_picture_target = if hw.vram_mb > 0 && hw.vram_mb < 10_500 {
                    if low_hz {
                        F10PictureTarget::SeriesS1080NoFg
                    } else {
                        F10PictureTarget::SeriesS1080Quality2xFg
                    }
                } else if res == 1080 {
                    if low_hz {
                        F10PictureTarget::SeriesX1080NoFg
                    } else {
                        F10PictureTarget::SeriesX1080Quality2xFg
                    }
                } else if res == 2160 && (hw.vram_mb == 0 || hw.vram_mb >= 14_500) {
                    if low_hz {
                        F10PictureTarget::SeriesX4kNoFg
                    } else {
                        F10PictureTarget::SeriesX4kQuality3xFg
                    }
                } else if low_hz {
                    F10PictureTarget::SeriesX1440NoFg
                } else {
                    F10PictureTarget::SeriesX1440Quality2xFg
                };
                apply_nvidia_standard_defaults(self);
                self.ultra_rt_visuals = true;
                self.dlss_preset = if hw.supports_dlss_fg() {
                    DlssPresetMode::ModelM
                } else if hw.is_nvidia {
                    DlssPresetMode::ModelK
                } else {
                    self.dlss_preset
                };
                self.stream_budget_mb = hw.recommended_stream_budget_mb();
                self.alias_share = hw.recommended_alias_share();
                self.kept_mips_mb = hw.recommended_kept_mips_mb();
                self.rt_positions_mb = hw.recommended_rt_positions_mb();
                self.pipeline_wait_ms = hw.recommended_pipeline_wait_ms();
                // Use native RCAS 0.3 + Cinema HDR without NeuralClarity double-sharpening.
                self.neural_clarity = NeuralClarityMode::Off;
                self.vodka_sharpener = VodkaSharpenerMode::Rcas;
                self.rs_anti_blur = true;
                self.gh_rr_raw = true;
                self.gh_rr_coat = true;
                self.gh_rt_gi_ultra = hw.vram_mb == 0 || hw.vram_mb >= 14_500;
                self.vodka_ray_reconstruction = hw.is_nvidia && (hw.vram_mb == 0 || hw.vram_mb >= 8_000);
                self.vodka_async_compute = false;
                self.vodka_draw_scale_pct = 100;
                self.vodka_crowd_density_pct = 100;
                self.vodka_traffic_density_pct = 100;
                self.frame_generator_choice = if hw.is_nvidia {
                    FrameGeneratorChoiceMode::Dlss
                } else {
                    FrameGeneratorChoiceMode::Auto
                };
                self.reflex_mode = if hw.is_nvidia {
                    ReflexMode::Reflex1
                } else {
                    ReflexMode::Off
                };
                self.dlss5_enabled = false;
                self.dlss5_fg_mult = 0;
                self.picture = PictureSettings::from_preset(PicturePreset::AutoDayNight);
            }
            SmartPreset::LowVramSafe => {
                self.f10_picture_target = if hw.is_low_refresh_panel() {
                    F10PictureTarget::SeriesS1080NoFg
                } else {
                    F10PictureTarget::SeriesS1080Quality2xFg
                };
                self.auto_vram_tuning = false;
                self.stream_budget_mb = 2500;
                self.alias_share = AliasShareMode::Shared;
                self.kept_mips_mb = 512;
                self.dstorage_staging_mb = 32;
                self.neural_clarity = hw.recommended_neural_clarity();
                self.gh_rt_gi_ultra = false;
                self.gh_rr_raw = false;
                self.gh_rr_coat = true;
                self.vodka_ray_reconstruction = false;
                self.vodka_async_compute = false;
                self.vodka_draw_scale_pct = 75;
                self.vodka_crowd_density_pct = 75;
                self.vodka_traffic_density_pct = 75;
                apply_nvidia_standard_defaults(self);
            }
            SmartPreset::Dlss5Neural => {
                // NVIDIA-only NeuralScreen DLSS 5 preset: disables F10 Frame Gen, Reflex 2,
                // MFG Unlocker, and extra post-processing/compute tweaks so DLSS 5 runs cleanly.
                let res = hw.display_res_tier();
                self.f10_picture_target = if res == 1080 || (hw.vram_mb > 0 && hw.vram_mb < 10_500)
                {
                    F10PictureTarget::SeriesX1080Dlss5NoFg
                } else if res == 2160 && (hw.vram_mb == 0 || hw.vram_mb >= 19_500) {
                    F10PictureTarget::SeriesX4kDlss5NoFg
                } else {
                    F10PictureTarget::SeriesX1440Dlss5NoFg
                };
                self.dlss5_enabled = true;
                self.dlss5_neural_opt_out = false;
                self.dlss5_capture_mode = Dlss5CaptureMode::DdaDisplay;
                self.dlss5_fg_mult = if hw.supports_dlss_fg() && (hw.vram_mb == 0 || hw.vram_mb >= 12_000) {
                    2
                } else {
                    0
                };
                self.dlss5_work_scale_pct = hw.recommended_dlss5_work_scale_pct();
                self.dlss5_nr_interval = 1;
                self.dlss5_nr_passes = hw.recommended_dlss5_nr_passes();
                self.dlss5_fg_lite = false;
                self.dlss5_stabilizer = true;
                self.dlss5_transfer_strength_pct = 100;
                self.dlss5_colour_strength_pct = 100;
                self.dlss5_skin_protection = true;
                self.dlss5_presr_spatial_comp = true;
                self.apply_dlss5_profile(Dlss5Profile::Natural);
                self.dlss_preset = if hw.supports_dlss_fg() {
                    DlssPresetMode::ModelM
                } else {
                    DlssPresetMode::ModelK
                };
                self.reflex_mode = ReflexMode::Reflex1;
                self.mfg_unlocker = false;
                self.frame_generator_choice = FrameGeneratorChoiceMode::Auto;
                self.neural_clarity = NeuralClarityMode::Off;
                self.picture = PictureSettings::default();
                self.rs_anti_blur = false;
                self.rs_motion_sharpness_pct = 45;
                self.vodka_ray_reconstruction = false;
                self.vodka_async_compute = false;
                self.rt_positions_mb = 1024;
                self.alias_share = hw.recommended_alias_share();
                self.kept_mips_mb = hw.recommended_kept_mips_mb();
                self.stream_budget_mb = hw.recommended_stream_budget_mb();
                self.pipeline_wait_ms = hw.recommended_pipeline_wait_ms();
                self.dstorage_staging_mb = hw.recommended_dstorage_staging_mb();
                self.dstorage_workers = hw.recommended_dstorage_workers();
                self.compiler_throttle = hw.recommended_compiler_throttle();
                self.vodka_draw_scale_pct = 100;
                self.vodka_crowd_density_pct = 100;
                self.vodka_traffic_density_pct = 100;
            }
            SmartPreset::StockClean => {
                self.f10_picture_target = F10PictureTarget::KeepUserCurrent;
                self.governor_enabled = false;
                self.audio_guard_xma = false;
                self.dsp_reverb_bypass = false;
                self.render_thread_priority = 0;
                self.dstorage_thread_priority = 0;
                self.compiler_throttle = CompilerThrottle::Off;
                self.process_priority = ProcessPrio::Normal;
                self.disable_eco_qos = false;
                self.high_res_timer_1ms = false;
                self.fps_cap = 0;
                self.keep_ram_gb = 0;
                self.inject_enabled = false;
                self.pipeline_wait_ms = 0;
                self.preload_threads = PreloadThreadsMode::Auto;
                self.pipeline_hold_prio = PipelineHoldPrioMode::Below;
                self.subrender_workers = SubrenderWorkersMode::Auto;
                self.cores_mode = CoresMode::Fast;
                self.dstorage_staging_mb = 32;
                self.dstorage_workers = 0;
                self.dstorage_cache_gb = 256;
                self.auto_vram_tuning = false;
                self.stream_budget_mb = 0;
                self.card_budget_mb = 0;
                self.alias_share = AliasShareMode::Auto;
                self.rt_positions_mb = 0;
                self.amd_crash_shield = false;
                self.memory_orphans = false;
                self.neural_clarity = NeuralClarityMode::Off;
                self.picture = PictureSettings::default();
                self.rs_anti_blur = false;
                self.rs_motion_sharpness_pct = 45;
                self.dlss_preset = DlssPresetMode::Auto;
                self.nvidia_shadow_replace = ShadowReplaceMode::Auto;
                self.keep_game_taa = false;
                self.reflex_mode = if hw.is_nvidia {
                    ReflexMode::Reflex1
                } else {
                    ReflexMode::Off
                };
                self.reflex_sleep = false;
                self.reflex2_allow_fg = false;
                self.reflex2_anti_smear = true;
                self.reflex2_draw_ahead_pct = 70;
                self.reflex2_truekeys = false;
                self.hdr_enabled = false;
                self.stretch_aspect = false;
                self.display_mode = DisplayModeOpt::Borderless;
                self.keep_drawn_pipelines = true;
                self.keep_world_load = false;
                self.keep_graphics_pipelines = false;
                self.quad_prewarm = false;
                self.host_float_fast = false;
                self.residency_priority = false;
                self.wait_spin_us = 0;
                self.nvapi_cvv = false;
                self.weather_fix = false;
                self.texture_at_cache = false;
                self.copy_memo = false;
                self.descriptor_stripes = DescriptorStripesMode::Default64;
                self.kept_mips_mb = 0;
                self.borderless_flip = BorderlessFlipMode::Auto;
                self.no_tearing = false;
                self.mouse_camera = MouseCameraMode::AutoDirect;
                self.keyboard_driving = false;
                self.flight_mouse = false;
                self.fg_hudless = true;
                self.fg_pace_made = true;
                self.even_pacing = false;
                self.amd_antilag2 = false;
                self.fsr_fg_version = FsrFgVersionMode::Auto;
                self.upscaler_choice = UpscalerChoiceMode::Auto;
                self.frame_generator_choice = FrameGeneratorChoiceMode::Auto;
                self.fsr_auto_exposure = true;
                self.amd_inline_small_copies = false;
                self.trainer_compat = false;
                self.auto_launch_zrox = false;
                self.larp_perf_overlay_boot = false;
                self.dlss5_enabled = false;
                self.dlss5_fg_mult = 0;
                self.dlss5_split_pct = 0;
                self.vodka_ray_reconstruction = false;
                self.vodka_sharpener = VodkaSharpenerMode::Rcas;
                self.vodka_async_compute = false;
                self.vodka_vsync = false;
                self.vodka_hide_pipeline_banner = false;
                self.vodka_draw_scale_pct = 100;
                self.vodka_crowd_density_pct = 100;
                self.vodka_traffic_density_pct = 100;
                self.gh_rr_raw = true;
                self.gh_rr_coat = true;
                self.gh_rt_gi_ultra = true;
                self.gh_skip_aim_prefetch = true;
                self.gh_wave_folded = true;
                self.gh_d16_bias = true;
                self.gh_record_room = true;
                self.gh_native_menu = true;
                self.mfg_unlocker = false;
                self.bogdy_streamline_shield = false;
            }
        }
        // Whenever a preset enables Larp native F10 Frame Gen (e.g. Series X Max RT 4x FG,
        // Series X Balanced 2x-3x FG, Max FPS Series S), automatically lock built-in DLSS 5 FG OFF
        // so double frame generation can NEVER stack or degrade pacing/input latency!
        if self.f10_picture_target.enables_larp_fg() {
            self.dlss5_fg_mult = 0;
        }
        self.enforce_reflex2_mutual_exclusion(hw);
        self.active_profile = ActiveProfile::Template(preset);
        self.vodka_sync_mask = if preset == SmartPreset::SmartBalanced {
            VodkaSyncMask::FIRST_BOOT_OR_PRESET
        } else {
            VodkaSyncMask::ALL
        };
        self.sanitize_guardrails();
    }

    pub fn apply_dlss5_profile(&mut self, profile: Dlss5Profile) {
        let (style, intensity, tone, structure, skin) = profile.defaults();
        self.dlss5_profile = profile;
        self.dlss5_style = style;
        self.dlss5_intensity_pct = intensity;
        self.dlss5_local_tone_pct = tone;
        self.dlss5_local_structure_pct = structure;
        self.dlss5_skin_structure_pct = skin;
    }

    pub fn sanitize_guardrails(&mut self) {
        // Reserve Larp native keys (F5, F7..F10) and prevent duplicate bindings across the 3 hotkeys!
        if !is_safe_hotkey_vk(self.trainer_vk, false) {
            self.trainer_vk = 0x73; // F4
        }
        if !is_safe_hotkey_vk(self.waypoint_vk, true) || self.waypoint_vk == self.trainer_vk {
            self.waypoint_vk = if self.trainer_vk != 0x75 { 0x75 } else { 0x00 };
        }
        if !is_safe_hotkey_vk(self.open_vk, false)
            || self.open_vk == self.trainer_vk
            || (self.waypoint_vk != 0 && self.open_vk == self.waypoint_vk)
        {
            self.open_vk = OPEN_VK_CHOICES
                .iter()
                .copied()
                .find(|&k| k != self.trainer_vk && k != self.waypoint_vk)
                .unwrap_or(0x2D);
        }
        // Validate Controller / DualShock / DualSense hotkey bitmasks & prevent duplicates.
        if !crate::gamepad::is_safe_pad_bind(self.open_pad, true) {
            self.open_pad = crate::gamepad::DEFAULT_OPEN_PAD;
        }
        if !crate::gamepad::is_safe_pad_bind(self.trainer_pad, true)
            || (self.trainer_pad != 0 && self.trainer_pad == self.open_pad)
        {
            self.trainer_pad = if self.open_pad != crate::gamepad::DEFAULT_TRAINER_PAD {
                crate::gamepad::DEFAULT_TRAINER_PAD
            } else {
                0
            };
        }
        if !crate::gamepad::is_safe_pad_bind(self.waypoint_pad, true)
            || (self.waypoint_pad != 0
                && (self.waypoint_pad == self.open_pad || self.waypoint_pad == self.trainer_pad))
        {
            self.waypoint_pad = if self.open_pad != crate::gamepad::DEFAULT_WAYPOINT_PAD
                && self.trainer_pad != crate::gamepad::DEFAULT_WAYPOINT_PAD
            {
                crate::gamepad::DEFAULT_WAYPOINT_PAD
            } else {
                0
            };
        }
        if !is_safe_hotkey_vk(self.deliver_veh_vk, true)
            || (self.deliver_veh_vk != 0
                && (self.deliver_veh_vk == self.open_vk
                    || self.deliver_veh_vk == self.trainer_vk
                    || self.deliver_veh_vk == self.waypoint_vk))
        {
            self.deliver_veh_vk = 0x00;
        }
        if !crate::gamepad::is_safe_pad_bind(self.deliver_veh_pad, true)
            || (self.deliver_veh_pad != 0
                && (self.deliver_veh_pad == self.open_pad
                    || self.deliver_veh_pad == self.trainer_pad
                    || self.deliver_veh_pad == self.waypoint_pad))
        {
            self.deliver_veh_pad = 0;
        }
        self.render_thread_priority = self.render_thread_priority.clamp(-1, 2);
        self.dstorage_thread_priority = self.dstorage_thread_priority.clamp(-1, 1);
        self.pipeline_wait_ms = self.pipeline_wait_ms.min(32);
        self.wait_spin_us = self.wait_spin_us.min(500);
        self.reflex2_draw_ahead_pct = self.reflex2_draw_ahead_pct.min(200);
        self.picture.clamp_all();
        self.rs_motion_sharpness_pct = self.rs_motion_sharpness_pct.min(100);
        self.dstorage_staging_mb = self.dstorage_staging_mb.clamp(16, 512);
        self.dstorage_workers = self.dstorage_workers.min(32);
        self.dstorage_cache_gb = self.dstorage_cache_gb.clamp(16, 256);
        if self.stream_budget_mb > 0 {
            self.stream_budget_mb = self.stream_budget_mb.clamp(1500, 12288);
        }
        if self.card_budget_mb > 0 {
            self.card_budget_mb = self.card_budget_mb.clamp(4096, 28672);
        }
        if self.rt_positions_mb > 0 {
            self.rt_positions_mb = self.rt_positions_mb.clamp(128, 4095);
        }
        if self.kept_mips_mb > 0 {
            self.kept_mips_mb = self.kept_mips_mb.clamp(256, 4096);
        }
        self.keep_ram_gb = self.keep_ram_gb.min(24);
        if self.fps_cap > 0 {
            self.fps_cap = self.fps_cap.clamp(15, 300);
        }
        if self.dlss5_input_cap > 0 {
            self.dlss5_input_cap = self.dlss5_input_cap.clamp(24, 240);
        }
        self.dlss5_intensity_pct = self.dlss5_intensity_pct.min(100);
        self.dlss5_local_tone_pct = self.dlss5_local_tone_pct.min(200);
        self.dlss5_local_structure_pct = self.dlss5_local_structure_pct.min(200);
        self.dlss5_skin_structure_pct = self.dlss5_skin_structure_pct.clamp(-100, 250);
        self.dlss5_work_scale_pct = self.dlss5_work_scale_pct.clamp(50, 100);
        self.dlss5_nr_interval = self.dlss5_nr_interval.clamp(1, 3);
        self.dlss5_nr_passes = self.dlss5_nr_passes.clamp(1, 3);
        self.dlss5_transfer_strength_pct = self.dlss5_transfer_strength_pct.clamp(50, 150);
        self.dlss5_colour_strength_pct = self.dlss5_colour_strength_pct.clamp(0, 150);
        if self.dlss5_fg_mult < 2 {
            self.dlss5_fg_mult = 0;
        } else {
            self.dlss5_fg_mult = self.dlss5_fg_mult.clamp(2, 6);
        }
        self.dlss5_split_pct = self.dlss5_split_pct.min(90);
        self.dlss5_stab_strength_pct = self.dlss5_stab_strength_pct.min(100);
        if !self.dlss5_lens_exposure.is_finite() {
            self.dlss5_lens_exposure = 0.0;
        }
        self.dlss5_lens_exposure = self.dlss5_lens_exposure.clamp(-0.5, 0.5);
        if !self.dlss5_lens_contrast.is_finite() {
            self.dlss5_lens_contrast = 1.0;
        }
        self.dlss5_lens_contrast = self.dlss5_lens_contrast.clamp(0.5, 1.5);
        if !self.dlss5_lens_saturation.is_finite() {
            self.dlss5_lens_saturation = 1.0;
        }
        self.dlss5_lens_saturation = self.dlss5_lens_saturation.clamp(0.0, 1.5);
        if !self.dlss5_lens_warmth.is_finite() {
            self.dlss5_lens_warmth = 0.0;
        }
        self.dlss5_lens_warmth = self.dlss5_lens_warmth.clamp(-0.5, 0.5);
        if !self.dlss5_lens_tint.is_finite() {
            self.dlss5_lens_tint = 0.0;
        }
        self.dlss5_lens_tint = self.dlss5_lens_tint.clamp(-0.5, 0.5);
        self.vodka_draw_scale_pct = self.vodka_draw_scale_pct.clamp(50, 100);
        self.vodka_crowd_density_pct = self.vodka_crowd_density_pct.clamp(50, 100);
        self.vodka_traffic_density_pct = self.vodka_traffic_density_pct.clamp(50, 100);
    }

    pub fn load(dir: &Path, hw: &HardwareProfile) -> Self {
        Self::load_with_status(dir, hw).0
    }

    /// Loads `M0Config.ini` and returns `(config, needs_first_boot_auto_tune)`.
    /// `needs_first_boot_auto_tune` is `true` when no config file exists yet so M0 Mod Menu
    /// automatically calibrates itself as soon as the real DXGI GPU & VRAM are probed!
    pub fn load_with_status(dir: &Path, hw: &HardwareProfile) -> (Self, bool) {
        let primary = dir.join("M0Config.ini");
        if primary.is_file() {
            return (Self::load_from_file(&primary, hw), false);
        }
        (Self::for_hardware(hw), true)
    }

    pub fn load_from_file(path: &Path, hw: &HardwareProfile) -> Self {
        let mut cfg = Self::for_hardware(hw);
        let Ok(text) = std::fs::read_to_string(path) else {
            return cfg;
        };
        let mut map = HashMap::new();
        for raw in text.lines() {
            let line = raw.trim();
            if line.is_empty()
                || line.starts_with('#')
                || line.starts_with(';')
                || line.starts_with('[')
            {
                continue;
            }
            if let Some((k, v)) = line.split_once('=') {
                map.insert(k.trim().to_ascii_lowercase(), v.trim().to_owned());
            }
        }
        let get_bool = |key: &str, def: bool| -> bool {
            map.get(key)
                .map(|v| matches!(v.to_ascii_lowercase().as_str(), "1" | "true" | "yes" | "on"))
                .unwrap_or(def)
        };
        let get_u32 = |key: &str, def: u32| -> u32 {
            map.get(key)
                .and_then(|v| {
                    if let Some(hex) = v.strip_prefix("0x").or_else(|| v.strip_prefix("0X")) {
                        u32::from_str_radix(hex, 16).ok()
                    } else {
                        v.parse::<u32>().ok()
                    }
                })
                .unwrap_or(def)
        };
        let get_i32 = |key: &str, def: i32| -> i32 {
            map.get(key).and_then(|v| v.parse::<i32>().ok()).unwrap_or(def)
        };
        let get_f32 = |key: &str, def: f32| -> f32 {
            map.get(key).and_then(|v| v.parse::<f32>().ok()).unwrap_or(def)
        };

        if let Some(ap) = map.get("active_profile") {
            cfg.active_profile = ActiveProfile::from_ini_str(ap);
        }
        if let Some(gpu) = map.get("auto_tuned_gpu") {
            cfg.auto_tuned_gpu = gpu.clone();
        }
        cfg.auto_tuned_vram_mb = get_u32("auto_tuned_vram_mb", cfg.auto_tuned_vram_mb);
        cfg.f10_picture_target =
            F10PictureTarget::from_u32(get_u32("f10_picture_target", cfg.f10_picture_target as u32));

        cfg.open_vk = get_u32("open_vk", cfg.open_vk);
        cfg.trainer_vk = get_u32("trainer_vk", cfg.trainer_vk);
        cfg.waypoint_vk = get_u32("waypoint_vk", cfg.waypoint_vk);
        cfg.deliver_veh_vk = get_u32("deliver_veh_vk", cfg.deliver_veh_vk);
        cfg.open_pad = get_u32("open_pad", cfg.open_pad);
        cfg.trainer_pad = get_u32("trainer_pad", cfg.trainer_pad);
        cfg.waypoint_pad = get_u32("waypoint_pad", cfg.waypoint_pad);
        cfg.deliver_veh_pad = get_u32("deliver_veh_pad", cfg.deliver_veh_pad);
        cfg.auto_check_updates = get_bool("auto_check_updates", cfg.auto_check_updates);
        cfg.auto_install_updates = get_bool("auto_install_updates", cfg.auto_install_updates);
        cfg.mod_menu_only = get_bool("mod_menu_only", cfg.mod_menu_only);
        cfg.quick_hotkeys = get_bool("quick_hotkeys", cfg.quick_hotkeys);
        cfg.mouse_nav = get_bool("mouse_nav", cfg.mouse_nav);
        cfg.input_hooks = get_bool("input_hooks", cfg.input_hooks);
        if let Some(l) = map.get("language") {
            cfg.language = Language::from_name(l);
        }
        if let Some(t) = map.get("theme") {
            cfg.theme = ThemeId::from_name(t);
        }
        cfg.hud_enabled = get_bool("hud_enabled", cfg.hud_enabled);
        cfg.hud_sparkline = get_bool("hud_sparkline", cfg.hud_sparkline);
        if let Some(c) = map.get("hud_corner") {
            cfg.hud_corner = HudCorner::from_name(c);
        }
        if let Some(s) = map.get("ui_scale") {
            cfg.ui_scale = UiScaleMode::from_str(s);
        }
        cfg.show_impact_card = get_bool("show_impact_card", cfg.show_impact_card);
        cfg.auto_open_banner_toast =
            get_bool("auto_open_banner_toast", cfg.auto_open_banner_toast);

        cfg.governor_enabled = get_bool("governor_enabled", cfg.governor_enabled);
        cfg.audio_guard_xma = get_bool("audio_guard_xma", cfg.audio_guard_xma);
        cfg.dsp_reverb_bypass = get_bool("dsp_reverb_bypass", cfg.dsp_reverb_bypass);
        cfg.render_thread_priority = get_i32("render_thread_priority", cfg.render_thread_priority);
        cfg.dstorage_thread_priority =
            get_i32("dstorage_thread_priority", cfg.dstorage_thread_priority);
        if let Some(c) = map.get("compiler_throttle") {
            cfg.compiler_throttle = CompilerThrottle::from_str(c);
        }
        if let Some(p) = map.get("process_priority") {
            cfg.process_priority = ProcessPrio::from_str(p);
        }
        cfg.disable_eco_qos = get_bool("disable_eco_qos", cfg.disable_eco_qos);
        cfg.high_res_timer_1ms = get_bool("high_res_timer_1ms", cfg.high_res_timer_1ms);
        cfg.keep_awake = get_bool("keep_awake", cfg.keep_awake);
        cfg.fps_cap = get_u32("fps_cap", cfg.fps_cap);
        cfg.keep_ram_gb = get_u32("keep_ram_gb", cfg.keep_ram_gb);

        cfg.inject_enabled = get_bool("inject_enabled", cfg.inject_enabled);
        cfg.pipeline_wait_ms = get_u32("pipeline_wait_ms", cfg.pipeline_wait_ms);
        cfg.keep_drawn_pipelines = get_bool("keep_drawn_pipelines", cfg.keep_drawn_pipelines);
        cfg.keep_world_load = get_bool("keep_world_load", cfg.keep_world_load);
        cfg.keep_graphics_pipelines =
            get_bool("keep_graphics_pipelines", cfg.keep_graphics_pipelines);
        cfg.quad_prewarm = get_bool("quad_prewarm", cfg.quad_prewarm);
        cfg.host_float_fast = get_bool("host_float_fast", cfg.host_float_fast);
        cfg.residency_priority = get_bool("residency_priority", cfg.residency_priority);
        cfg.wait_spin_us = get_u32("wait_spin_us", cfg.wait_spin_us);
        cfg.nvapi_cvv = get_bool("nvapi_cvv", cfg.nvapi_cvv);
        cfg.weather_fix = get_bool("weather_fix", cfg.weather_fix);
        cfg.texture_at_cache = get_bool("texture_at_cache", cfg.texture_at_cache);
        cfg.copy_memo = get_bool("copy_memo", cfg.copy_memo);
        if let Some(v) = map.get("descriptor_stripes") {
            cfg.descriptor_stripes = DescriptorStripesMode::from_str(v);
        }
        if let Some(v) = map.get("preload_threads") {
            cfg.preload_threads = PreloadThreadsMode::from_str(v);
        }
        if let Some(v) = map.get("pipeline_hold_prio") {
            cfg.pipeline_hold_prio = PipelineHoldPrioMode::from_str(v);
        }
        if let Some(v) = map.get("subrender_workers") {
            cfg.subrender_workers = SubrenderWorkersMode::from_str(v);
        }
        if let Some(v) = map.get("cores_mode") {
            cfg.cores_mode = CoresMode::from_str(v);
        }
        cfg.dstorage_staging_mb = get_u32("dstorage_staging_mb", cfg.dstorage_staging_mb);
        cfg.dstorage_workers = get_u32("dstorage_workers", cfg.dstorage_workers);
        cfg.dstorage_cache_gb = get_u32("dstorage_cache_gb", cfg.dstorage_cache_gb);

        cfg.auto_vram_tuning = get_bool("auto_vram_tuning", cfg.auto_vram_tuning);
        cfg.stream_budget_mb = get_u32("stream_budget_mb", cfg.stream_budget_mb);
        cfg.card_budget_mb = get_u32("card_budget_mb", cfg.card_budget_mb);
        if let Some(v) = map.get("alias_share") {
            cfg.alias_share = AliasShareMode::from_str(v);
        }
        cfg.kept_mips_mb = get_u32("kept_mips_mb", cfg.kept_mips_mb);
        cfg.rt_positions_mb = get_u32("rt_positions_mb", cfg.rt_positions_mb);
        cfg.amd_crash_shield = get_bool("amd_crash_shield", cfg.amd_crash_shield);
        cfg.memory_orphans = get_bool("memory_orphans", cfg.memory_orphans);

        if let Some(v) = map.get("neural_clarity") {
            cfg.neural_clarity = NeuralClarityMode::from_str(v);
        }
        cfg.rs_anti_blur = get_bool("rs_anti_blur", cfg.rs_anti_blur);
        cfg.rs_motion_sharpness_pct =
            get_u32("rs_motion_sharpness_pct", cfg.rs_motion_sharpness_pct);
        if let Some(v) = map.get("dlss_preset") {
            cfg.dlss_preset = DlssPresetMode::from_str(v);
        }
        if let Some(v) = map.get("nvidia_shadow_replace") {
            cfg.nvidia_shadow_replace = ShadowReplaceMode::from_str(v);
        }
        cfg.keep_game_taa = get_bool("keep_game_taa", cfg.keep_game_taa);
        if let Some(v) = map.get("reflex2_mode").or_else(|| map.get("reflex_mode")) {
            cfg.reflex_mode = ReflexMode::from_str(v);
        }
        cfg.reflex_sleep = get_bool("reflex_sleep", cfg.reflex_sleep);
        cfg.reflex2_allow_fg = get_bool("reflex2_allow_fg", cfg.reflex2_allow_fg);
        cfg.reflex2_anti_smear = get_bool("reflex2_anti_smear", cfg.reflex2_anti_smear);
        if let Some(v) = map.get("reflex2_draw_ahead_pct")
            && let Ok(n) = v.trim().parse::<u32>()
        {
            cfg.reflex2_draw_ahead_pct = n.min(200);
        }
        cfg.reflex2_truekeys = get_bool("reflex2_truekeys", cfg.reflex2_truekeys);
        if let Some(v) = map.get("display_mode") {
            cfg.display_mode = DisplayModeOpt::from_str(v);
        }
        if let Some(v) = map.get("borderless_flip") {
            cfg.borderless_flip = BorderlessFlipMode::from_str(v);
        }
        cfg.no_tearing = get_bool("no_tearing", cfg.no_tearing);
        cfg.hdr_enabled = get_bool("hdr_enabled", cfg.hdr_enabled);
        cfg.stretch_aspect = get_bool("stretch_aspect", cfg.stretch_aspect);
        if let Some(v) = map.get("prompts_mode") {
            cfg.prompts_mode = PromptsModeOpt::from_str(v);
        }
        if let Some(v) = map.get("mouse_camera") {
            cfg.mouse_camera = MouseCameraMode::from_str(v);
        } else if get_bool("direct_mouse_camera", false) {
            cfg.mouse_camera = MouseCameraMode::ForceDirect;
        }
        cfg.keyboard_driving = get_bool("keyboard_driving", cfg.keyboard_driving);
        cfg.flight_mouse = get_bool("flight_mouse", cfg.flight_mouse);
        cfg.fg_hudless = get_bool("fg_hudless", cfg.fg_hudless);
        cfg.fg_pace_made = get_bool("fg_pace_made", cfg.fg_pace_made);
        cfg.mfg_unlocker = get_bool("mfg_unlocker", cfg.mfg_unlocker);
        cfg.even_pacing = get_bool("even_pacing", cfg.even_pacing);
        cfg.amd_antilag2 = get_bool("amd_antilag2", cfg.amd_antilag2);
        if let Some(v) = map.get("fsr_fg_version") {
            cfg.fsr_fg_version = FsrFgVersionMode::from_str(v);
        }
        if let Some(v) = map.get("upscaler_choice") {
            cfg.upscaler_choice = UpscalerChoiceMode::from_str(v);
        }
        if let Some(v) = map.get("frame_generator_choice") {
            cfg.frame_generator_choice = FrameGeneratorChoiceMode::from_str(v);
        }
        cfg.fsr_auto_exposure = get_bool("fsr_auto_exposure", cfg.fsr_auto_exposure);
        cfg.amd_inline_small_copies =
            get_bool("amd_inline_small_copies", cfg.amd_inline_small_copies);
        cfg.ds_triggers = get_bool("ds_triggers", cfg.ds_triggers);
        cfg.trainer_compat = get_bool("trainer_compat", cfg.trainer_compat);
        cfg.auto_launch_zrox = get_bool("auto_launch_zrox", cfg.auto_launch_zrox);
        cfg.larp_perf_overlay_boot = get_bool("larp_perf_overlay_boot", cfg.larp_perf_overlay_boot);

        cfg.dlss5_enabled = get_bool("dlss5_enabled", cfg.dlss5_enabled);
        cfg.dlss5_neural_opt_out = get_bool("dlss5_neural_opt_out", cfg.dlss5_neural_opt_out);
        if let Some(v) = map.get("dlss5_capture_mode") {
            cfg.dlss5_capture_mode = Dlss5CaptureMode::from_str(v);
        }
        cfg.dlss5_input_cap = get_u32("dlss5_input_cap", cfg.dlss5_input_cap);
        if let Some(v) = map.get("dlss5_profile") {
            cfg.dlss5_profile = Dlss5Profile::from_str(v);
        }
        if let Some(v) = map.get("dlss5_style") {
            cfg.dlss5_style = Dlss5Style::from_str(v);
        }
        cfg.dlss5_intensity_pct = get_u32("dlss5_intensity_pct", cfg.dlss5_intensity_pct);
        cfg.dlss5_local_tone_pct = get_u32("dlss5_local_tone_pct", cfg.dlss5_local_tone_pct);
        cfg.dlss5_local_structure_pct =
            get_u32("dlss5_local_structure_pct", cfg.dlss5_local_structure_pct);
        cfg.dlss5_skin_structure_pct =
            get_i32("dlss5_skin_structure_pct", cfg.dlss5_skin_structure_pct);
        cfg.dlss5_work_scale_pct = get_u32("dlss5_work_scale_pct", cfg.dlss5_work_scale_pct);
        cfg.dlss5_nr_interval = get_u32("dlss5_nr_interval", cfg.dlss5_nr_interval);
        cfg.dlss5_nr_passes = get_u32("dlss5_nr_passes", cfg.dlss5_nr_passes);
        cfg.dlss5_stabilizer = get_bool("dlss5_stabilizer", cfg.dlss5_stabilizer);
        cfg.dlss5_fg_mult = get_u32("dlss5_fg_mult", cfg.dlss5_fg_mult);
        cfg.dlss5_fg_lite = get_bool("dlss5_fg_lite", cfg.dlss5_fg_lite);
        cfg.dlss5_split_pct = get_u32("dlss5_split_pct", cfg.dlss5_split_pct);
        if let Some(v) = map.get("dlss5_hdr_mode") {
            cfg.dlss5_hdr_mode = Dlss5HdrMode::from_str(v);
        }
        if let Some(v) = map.get("dlss5_arch_spoof") {
            cfg.dlss5_arch_spoof = Dlss5ArchSpoofMode::from_str(v);
        }
        cfg.dlss5_pause_clarity = get_bool("dlss5_pause_clarity", cfg.dlss5_pause_clarity);
        cfg.dlss5_transfer_strength_pct = get_u32(
            "dlss5_transfer_strength_pct",
            cfg.dlss5_transfer_strength_pct,
        );
        cfg.dlss5_colour_strength_pct =
            get_u32("dlss5_colour_strength_pct", cfg.dlss5_colour_strength_pct);
        cfg.dlss5_skin_protection =
            get_bool("dlss5_skin_protection", cfg.dlss5_skin_protection);
        cfg.dlss5_presr_spatial_comp =
            get_bool("dlss5_presr_spatial_comp", cfg.dlss5_presr_spatial_comp);
        if let Some(v) = map.get("dlss5_nr_preset") {
            cfg.dlss5_nr_preset = Dlss5NrPreset::from_str(v);
        }
        cfg.dlss5_phase_profiler = get_bool("dlss5_phase_profiler", cfg.dlss5_phase_profiler);
        cfg.dlss5_lens_exposure = get_f32("dlss5_lens_exposure", cfg.dlss5_lens_exposure);
        cfg.dlss5_lens_contrast = get_f32("dlss5_lens_contrast", cfg.dlss5_lens_contrast);
        cfg.dlss5_lens_saturation = get_f32("dlss5_lens_saturation", cfg.dlss5_lens_saturation);
        cfg.dlss5_lens_warmth = get_f32("dlss5_lens_warmth", cfg.dlss5_lens_warmth);
        cfg.dlss5_lens_tint = get_f32("dlss5_lens_tint", cfg.dlss5_lens_tint);
        cfg.dlss5_stab_strength_pct =
            get_u32("dlss5_stab_strength_pct", cfg.dlss5_stab_strength_pct);
        cfg.dlss5_gpu_wait_capture =
            get_bool("dlss5_gpu_wait_capture", cfg.dlss5_gpu_wait_capture);
        cfg.dlss5_fg_ui_protect = get_bool("dlss5_fg_ui_protect", cfg.dlss5_fg_ui_protect);

        if let Some(v) = map.get("pic_preset") {
            cfg.picture.apply_preset(PicturePreset::from_str(v));
        }
        if let Some(v) = map.get("pic_sharpen_pct").and_then(|s| s.parse::<u8>().ok()) {
            cfg.picture.sharpen_pct = v;
        }
        if let Some(v) = map.get("pic_clarity_pct").and_then(|s| s.parse::<u8>().ok()) {
            cfg.picture.clarity_pct = v;
        }
        if let Some(v) = map.get("pic_dehaze_pct").and_then(|s| s.parse::<u8>().ok()) {
            cfg.picture.dehaze_pct = v;
        }
        if let Some(v) = map.get("pic_brightness_pct").and_then(|s| s.parse::<i8>().ok()) {
            cfg.picture.brightness_pct = v;
        }
        if let Some(v) = map.get("pic_contrast_pct").and_then(|s| s.parse::<i8>().ok()) {
            cfg.picture.contrast_pct = v;
        }
        if let Some(v) = map.get("pic_gamma_pct").and_then(|s| s.parse::<u8>().ok()) {
            cfg.picture.gamma_pct = v;
        }
        if let Some(v) = map.get("pic_vibrance_pct").and_then(|s| s.parse::<i8>().ok()) {
            cfg.picture.vibrance_pct = v;
        }
        if let Some(v) = map.get("pic_saturation_pct").and_then(|s| s.parse::<i8>().ok()) {
            cfg.picture.saturation_pct = v;
        }
        if let Some(v) = map.get("pic_temperature_pct").and_then(|s| s.parse::<i8>().ok()) {
            cfg.picture.temperature_pct = v;
        }
        if let Some(v) = map.get("pic_shadow_lift_pct").and_then(|s| s.parse::<i8>().ok()) {
            cfg.picture.shadow_lift_pct = v;
        }
        if let Some(v) = map.get("pic_vignette_pct").and_then(|s| s.parse::<i8>().ok()) {
            cfg.picture.vignette_pct = v;
        }
        cfg.picture.split_compare = get_bool("pic_split_compare", cfg.picture.split_compare);

        cfg.vodka_ray_reconstruction =
            get_bool("vodka_ray_reconstruction", cfg.vodka_ray_reconstruction);
        cfg.ultra_rt_visuals = get_bool("ultra_rt_visuals", cfg.ultra_rt_visuals);
        cfg.ps5_pro_quality = get_bool("ps5_pro_quality", cfg.ps5_pro_quality);
        if let Some(v) = map.get("vodka_sharpener") {
            cfg.vodka_sharpener = VodkaSharpenerMode::from_str(v);
        }
        cfg.vodka_async_compute = get_bool("vodka_async_compute", cfg.vodka_async_compute);
        cfg.vodka_vsync = get_bool("vodka_vsync", cfg.vodka_vsync);
        cfg.vodka_hide_pipeline_banner =
            get_bool("vodka_hide_pipeline_banner", cfg.vodka_hide_pipeline_banner);
        cfg.vodka_draw_scale_pct = get_u32("vodka_draw_scale_pct", cfg.vodka_draw_scale_pct);
        cfg.vodka_crowd_density_pct =
            get_u32("vodka_crowd_density_pct", cfg.vodka_crowd_density_pct);
        cfg.vodka_traffic_density_pct =
            get_u32("vodka_traffic_density_pct", cfg.vodka_traffic_density_pct);
        cfg.bogdy_streamline_shield =
            get_bool("bogdy_streamline_shield", cfg.bogdy_streamline_shield);
        cfg.gh_rr_raw = get_bool("gh_rr_raw", cfg.gh_rr_raw);
        cfg.gh_rr_coat = get_bool("gh_rr_coat", cfg.gh_rr_coat);
        cfg.gh_rt_gi_ultra = get_bool("gh_rt_gi_ultra", cfg.gh_rt_gi_ultra);
        cfg.gh_skip_aim_prefetch = get_bool("gh_skip_aim_prefetch", cfg.gh_skip_aim_prefetch);
        cfg.gh_wave_folded = get_bool("gh_wave_folded", cfg.gh_wave_folded);
        cfg.gh_d16_bias = get_bool("gh_d16_bias", cfg.gh_d16_bias);
        cfg.gh_record_room = get_bool("gh_record_room", cfg.gh_record_room);
        cfg.gh_native_menu = get_bool("gh_native_menu", cfg.gh_native_menu);

        // One-time migration for configs written before v1.7.14 where NVIDIA defaulted to
        // reflex_sleep=1 (causing ~50 ms Streamline pre-tick sleep stalls) and Blackwell
        // forced Reflex2FrameWarp across Frame-Gen presets.
        let header_ver = text.lines().next().and_then(|line| {
            let marker = "# M0 Mod Menu v";
            let rest = line.trim_start().strip_prefix(marker)?;
            let ver_token = rest.split_whitespace().next()?;
            let mut parts = ver_token.split('.');
            let maj = parts.next()?.parse::<u32>().ok()?;
            let min = parts.next()?.parse::<u32>().ok()?;
            let pat = parts.next()?.parse::<u32>().ok()?;
            Some((maj, min, pat))
        });
        if header_ver.is_some_and(|v| v < (1, 7, 14)) {
            cfg.reflex_sleep = false;
        cfg.reflex2_allow_fg = true;
        cfg.reflex2_anti_smear = false;
        cfg.reflex2_draw_ahead_pct = 150;
        cfg.reflex2_truekeys = true;
            if hw.is_nvidia
                && cfg.f10_picture_target.enables_larp_fg()
                && cfg.reflex_mode == ReflexMode::Reflex2FrameWarp
            {
                cfg.reflex_mode = ReflexMode::Reflex1;
            }
        }

        cfg.enforce_reflex2_mutual_exclusion(hw);
        cfg.sanitize_guardrails();
        cfg.vodka_sync_mask = VodkaSyncMask::NONE;
        cfg
    }

    pub fn to_ini_text(&self) -> String {
        format!(
            "# M0 Mod Menu v{} — Auto-Tuning DX12 Performance Suite & Built-In GTA VI Trainer\r\n\
             # Safe across every future larp.exe release (zero binary patching).\r\n\
             \r\n\
             [HardwareAutoTune]\r\n\
             auto_tuned_gpu={}\r\n\
             auto_tuned_vram_mb={}\r\n\
             \r\n\
             [Profile]\r\n\
             active_profile={}\r\n\
             f10_picture_target={}\r\n\
             \r\n\
             [UI]\r\n\
             open_vk=0x{:02X}\r\n\
             trainer_vk=0x{:02X}\r\n\
             waypoint_vk=0x{:02X}\r\n\
             deliver_veh_vk=0x{:02X}\r\n\
             open_pad=0x{:04X}\r\n\
             trainer_pad=0x{:04X}\r\n\
             waypoint_pad=0x{:04X}\r\n\
             deliver_veh_pad=0x{:04X}\r\n\
             auto_check_updates={}\r\n\
             auto_install_updates={}\r\n\
             mod_menu_only={}\r\n\
             quick_hotkeys={}\r\n\
             mouse_nav={}\r\n\
             input_hooks={}\r\n\
             language={}\r\n\
             theme={}\r\n\
             hud_enabled={}\r\n\
             hud_sparkline={}\r\n\
             hud_corner={}\r\n\
             ui_scale={}\r\n\
             show_impact_card={}\r\n\
             auto_open_banner_toast={}\r\n\
             \r\n\
             [LiveGovernor]\r\n\
             governor_enabled={}\r\n\
             audio_guard_xma={}\r\n\
             dsp_reverb_bypass={}\r\n\
             render_thread_priority={}\r\n\
             dstorage_thread_priority={}\r\n\
             compiler_throttle={}\r\n\
             process_priority={}\r\n\
             disable_eco_qos={}\r\n\
             high_res_timer_1ms={}\r\n\
             keep_awake={}\r\n\
             fps_cap={}\r\n\
             keep_ram_gb={}\r\n\
             \r\n\
             [LarpEngine]\r\n\
             inject_enabled={}\r\n\
             pipeline_wait_ms={}\r\n\
             keep_drawn_pipelines={}\r\n\
             keep_world_load={}\r\n\
             keep_graphics_pipelines={}\r\n\
             quad_prewarm={}\r\n\
             host_float_fast={}\r\n\
             residency_priority={}\r\n\
             wait_spin_us={}\r\n\
             nvapi_cvv={}\r\n\
             weather_fix={}\r\n\
             texture_at_cache={}\r\n\
             copy_memo={}\r\n\
             descriptor_stripes={}\r\n\
             preload_threads={}\r\n\
             pipeline_hold_prio={}\r\n\
             subrender_workers={}\r\n\
             cores_mode={}\r\n\
             dstorage_staging_mb={}\r\n\
             dstorage_workers={}\r\n\
             dstorage_cache_gb={}\r\n\
             \r\n\
             [VramAndRt]\r\n\
             auto_vram_tuning={}\r\n\
             stream_budget_mb={}\r\n\
             card_budget_mb={}\r\n\
             alias_share={}\r\n\
             kept_mips_mb={}\r\n\
             rt_positions_mb={}\r\n\
             amd_crash_shield={}\r\n\
             memory_orphans={}\r\n\
             \r\n\
             [VisualsAndQoL]\r\n\
             neural_clarity={}\r\n\
             rs_anti_blur={}\r\n\
             rs_motion_sharpness_pct={}\r\n\
             dlss_preset={}\r\n\
             nvidia_shadow_replace={}\r\n\
             keep_game_taa={}\r\n\
             reflex2_mode={}\r\n\
             reflex_sleep={}\r\n\
             reflex2_allow_fg={}\r\n\
             reflex2_anti_smear={}\r\n\
             reflex2_draw_ahead_pct={}\r\n\
             reflex2_truekeys={}\r\n\
             display_mode={}\r\n\
             borderless_flip={}\r\n\
             no_tearing={}\r\n\
             hdr_enabled={}\r\n\
             stretch_aspect={}\r\n\
             prompts_mode={}\r\n\
             mouse_camera={}\r\n\
             keyboard_driving={}\r\n\
             flight_mouse={}\r\n\
             fg_hudless={}\r\n\
             fg_pace_made={}\r\n\
             mfg_unlocker={}\r\n\
             even_pacing={}\r\n\
             amd_antilag2={}\r\n\
             fsr_fg_version={}\r\n\
             upscaler_choice={}\r\n\
             frame_generator_choice={}\r\n\
             fsr_auto_exposure={}\r\n\
             amd_inline_small_copies={}\r\n\
             ds_triggers={}\r\n\
             trainer_compat={}\r\n\
             auto_launch_zrox={}\r\n\
             larp_perf_overlay_boot={}\r\n\
             \r\n\
             [Dlss5NeuralEngine]\r\n\
             dlss5_enabled={}\r\n\
             dlss5_neural_opt_out={}\r\n\
             dlss5_capture_mode={}\r\n\
             dlss5_input_cap={}\r\n\
             dlss5_profile={}\r\n\
             dlss5_style={}\r\n\
             dlss5_intensity_pct={}\r\n\
             dlss5_local_tone_pct={}\r\n\
             dlss5_local_structure_pct={}\r\n\
             dlss5_skin_structure_pct={}\r\n\
             dlss5_work_scale_pct={}\r\n\
             dlss5_nr_interval={}\r\n\
             dlss5_nr_passes={}\r\n\
             dlss5_stabilizer={}\r\n\
             dlss5_fg_mult={}\r\n\
             dlss5_fg_lite={}\r\n\
             dlss5_split_pct={}\r\n\
             dlss5_hdr_mode={}\r\n\
             dlss5_arch_spoof={}\r\n\
             dlss5_pause_clarity={}\r\n\
             dlss5_transfer_strength_pct={}\r\n\
             dlss5_colour_strength_pct={}\r\n\
             dlss5_skin_protection={}\r\n\
             dlss5_presr_spatial_comp={}\r\n\
             dlss5_nr_preset={}\r\n\
             dlss5_phase_profiler={}\r\n\
             dlss5_lens_exposure={:.2}\r\n\
             dlss5_lens_contrast={:.2}\r\n\
             dlss5_lens_saturation={:.2}\r\n\
             dlss5_lens_warmth={:.2}\r\n\
             dlss5_lens_tint={:.2}\r\n\
             dlss5_stab_strength_pct={}\r\n\
             dlss5_gpu_wait_capture={}\r\n\
             dlss5_fg_ui_protect={}\r\n\
             \r\n\
             [PictureSettings]\r\n\
             pic_preset={}\r\n\
             pic_sharpen_pct={}\r\n\
             pic_clarity_pct={}\r\n\
             pic_dehaze_pct={}\r\n\
             pic_brightness_pct={}\r\n\
             pic_contrast_pct={}\r\n\
             pic_gamma_pct={}\r\n\
             pic_vibrance_pct={}\r\n\
             pic_saturation_pct={}\r\n\
             pic_temperature_pct={}\r\n\
             pic_shadow_lift_pct={}\r\n\
             pic_vignette_pct={}\r\n\
             pic_split_compare={}\r\n\
             \r\n\
             [VodkaSettings]\r\n\
             vodka_ray_reconstruction={}\r\n\
             ultra_rt_visuals={}\r\n\
             ps5_pro_quality={}\r\n\
             vodka_sharpener={}\r\n\
             vodka_async_compute={}\r\n\
             vodka_vsync={}\r\n\
             vodka_hide_pipeline_banner={}\r\n\
             vodka_draw_scale_pct={}\r\n\
             vodka_crowd_density_pct={}\r\n\
             vodka_traffic_density_pct={}\r\n\
             bogdy_streamline_shield={}\r\n\
             \r\n\
             [GoldenHour]\r\n\
             gh_rr_raw={}\r\n\
             gh_rr_coat={}\r\n\
             gh_rt_gi_ultra={}\r\n\
             gh_skip_aim_prefetch={}\r\n\
             gh_wave_folded={}\r\n\
             gh_d16_bias={}\r\n\
             gh_record_room={}\r\n\
             gh_native_menu={}\r\n",
            env!("CARGO_PKG_VERSION"),
            self.auto_tuned_gpu,
            self.auto_tuned_vram_mb,
            self.active_profile.to_ini_str(),
            self.f10_picture_target as u32,
            self.open_vk,
            self.trainer_vk,
            self.waypoint_vk,
            self.deliver_veh_vk,
            self.open_pad,
            self.trainer_pad,
            self.waypoint_pad,
            self.deliver_veh_pad,
            b_u8(self.auto_check_updates),
            b_u8(self.auto_install_updates),
            b_u8(self.mod_menu_only),
            b_u8(self.quick_hotkeys),
            b_u8(self.mouse_nav),
            b_u8(self.input_hooks),
            self.language.ini_val(),
            self.theme.name(),
            b_u8(self.hud_enabled),
            b_u8(self.hud_sparkline),
            self.hud_corner.name(),
            self.ui_scale.ini_val(),
            b_u8(self.show_impact_card),
            b_u8(self.auto_open_banner_toast),
            b_u8(self.governor_enabled),
            b_u8(self.audio_guard_xma),
            b_u8(self.dsp_reverb_bypass),
            self.render_thread_priority,
            self.dstorage_thread_priority,
            self.compiler_throttle as u8,
            self.process_priority as u8,
            b_u8(self.disable_eco_qos),
            b_u8(self.high_res_timer_1ms),
            b_u8(self.keep_awake),
            self.fps_cap,
            self.keep_ram_gb,
            b_u8(self.inject_enabled),
            self.pipeline_wait_ms,
            b_u8(self.keep_drawn_pipelines),
            b_u8(self.keep_world_load),
            b_u8(self.keep_graphics_pipelines),
            b_u8(self.quad_prewarm),
            b_u8(self.host_float_fast),
            b_u8(self.residency_priority),
            self.wait_spin_us,
            b_u8(self.nvapi_cvv),
            b_u8(self.weather_fix),
            b_u8(self.texture_at_cache),
            b_u8(self.copy_memo),
            self.descriptor_stripes.ini_val(),
            self.preload_threads.ini_val(),
            self.pipeline_hold_prio.ini_val(),
            self.subrender_workers.env_val().unwrap_or("auto"),
            self.cores_mode.env_val(),
            self.dstorage_staging_mb,
            self.dstorage_workers,
            self.dstorage_cache_gb,
            b_u8(self.auto_vram_tuning),
            self.stream_budget_mb,
            self.card_budget_mb,
            self.alias_share.env_val().unwrap_or("auto"),
            self.kept_mips_mb,
            self.rt_positions_mb,
            b_u8(self.amd_crash_shield),
            b_u8(self.memory_orphans),
            self.neural_clarity as u8,
            b_u8(self.rs_anti_blur),
            self.rs_motion_sharpness_pct,
            self.dlss_preset.env_val(),
            self.nvidia_shadow_replace.ini_val(),
            b_u8(self.keep_game_taa),
            self.reflex_mode.ini_val(),
            b_u8(self.reflex_sleep),
            b_u8(self.reflex2_allow_fg),
            b_u8(self.reflex2_anti_smear),
            self.reflex2_draw_ahead_pct,
            b_u8(self.reflex2_truekeys),
            self.display_mode.env_val(),
            self.borderless_flip.ini_val(),
            b_u8(self.no_tearing),
            b_u8(self.hdr_enabled),
            b_u8(self.stretch_aspect),
            self.prompts_mode.env_val(),
            self.mouse_camera.ini_val(),
            b_u8(self.keyboard_driving),
            b_u8(self.flight_mouse),
            b_u8(self.fg_hudless),
            b_u8(self.fg_pace_made),
            b_u8(self.mfg_unlocker),
            b_u8(self.even_pacing),
            b_u8(self.amd_antilag2),
            self.fsr_fg_version.ini_val(),
            self.upscaler_choice.ini_val(),
            self.frame_generator_choice.ini_val(),
            b_u8(self.fsr_auto_exposure),
            b_u8(self.amd_inline_small_copies),
            b_u8(self.ds_triggers),
            b_u8(self.trainer_compat),
            b_u8(self.auto_launch_zrox),
            b_u8(self.larp_perf_overlay_boot),
            b_u8(self.dlss5_enabled),
            b_u8(self.dlss5_neural_opt_out),
            self.dlss5_capture_mode.ini_val(),
            self.dlss5_input_cap,
            self.dlss5_profile.name(),
            self.dlss5_style as u8,
            self.dlss5_intensity_pct,
            self.dlss5_local_tone_pct,
            self.dlss5_local_structure_pct,
            self.dlss5_skin_structure_pct,
            self.dlss5_work_scale_pct,
            self.dlss5_nr_interval,
            self.dlss5_nr_passes,
            b_u8(self.dlss5_stabilizer),
            self.dlss5_fg_mult,
            b_u8(self.dlss5_fg_lite),
            self.dlss5_split_pct,
            self.dlss5_hdr_mode.ini_val(),
            self.dlss5_arch_spoof.ini_val(),
            b_u8(self.dlss5_pause_clarity),
            self.dlss5_transfer_strength_pct,
            self.dlss5_colour_strength_pct,
            b_u8(self.dlss5_skin_protection),
            b_u8(self.dlss5_presr_spatial_comp),
            self.dlss5_nr_preset.ini_val(),
            b_u8(self.dlss5_phase_profiler),
            self.dlss5_lens_exposure,
            self.dlss5_lens_contrast,
            self.dlss5_lens_saturation,
            self.dlss5_lens_warmth,
            self.dlss5_lens_tint,
            self.dlss5_stab_strength_pct,
            b_u8(self.dlss5_gpu_wait_capture),
            b_u8(self.dlss5_fg_ui_protect),
            self.picture.preset as u8,
            self.picture.sharpen_pct,
            self.picture.clarity_pct,
            self.picture.dehaze_pct,
            self.picture.brightness_pct,
            self.picture.contrast_pct,
            self.picture.gamma_pct,
            self.picture.vibrance_pct,
            self.picture.saturation_pct,
            self.picture.temperature_pct,
            self.picture.shadow_lift_pct,
            self.picture.vignette_pct,
            b_u8(self.picture.split_compare),
            b_u8(self.vodka_ray_reconstruction),
            b_u8(self.ultra_rt_visuals),
            b_u8(self.ps5_pro_quality),
            self.vodka_sharpener.ini_val(),
            b_u8(self.vodka_async_compute),
            b_u8(self.vodka_vsync),
            b_u8(self.vodka_hide_pipeline_banner),
            self.vodka_draw_scale_pct,
            self.vodka_crowd_density_pct,
            self.vodka_traffic_density_pct,
            b_u8(self.bogdy_streamline_shield),
            b_u8(self.gh_rr_raw),
            b_u8(self.gh_rr_coat),
            b_u8(self.gh_rt_gi_ultra),
            b_u8(self.gh_skip_aim_prefetch),
            b_u8(self.gh_wave_folded),
            b_u8(self.gh_d16_bias),
            b_u8(self.gh_record_room),
            b_u8(self.gh_native_menu),
        )
    }

    pub fn save(&self, dir: &Path) -> std::io::Result<PathBuf> {
        let path = dir.join("M0Config.ini");
        atomic_write_text(&path, &self.to_ini_text())?;
        Ok(path)
    }

    pub fn slot_path(dir: &Path, slot: u8) -> PathBuf {
        dir.join("presets")
            .join(format!("slot_{}.ini", slot.clamp(1, 5)))
    }

    pub fn slot_exists(dir: &Path, slot: u8) -> bool {
        Self::slot_path(dir, slot).is_file()
    }

    pub fn save_custom_slot(&self, dir: &Path, slot: u8) -> std::io::Result<PathBuf> {
        let s = slot.clamp(1, 5);
        let mut copy = self.clone();
        copy.active_profile = ActiveProfile::CustomSlot(s);
        let path = Self::slot_path(dir, s);
        atomic_write_text(&path, &copy.to_ini_text())?;
        Ok(path)
    }

    pub fn load_custom_slot(dir: &Path, slot: u8, hw: &HardwareProfile) -> std::io::Result<Self> {
        let s = slot.clamp(1, 5);
        let path = Self::slot_path(dir, s);
        if !path.is_file() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                format!("Custom Slot #{s} has not been saved yet"),
            ));
        }
        let mut loaded = Self::load_from_file(&path, hw);
        loaded.active_profile = ActiveProfile::CustomSlot(s);
        Ok(loaded)
    }
}

fn b_u8(v: bool) -> u8 {
    u8::from(v)
}

/// Returns `true` when `vk` is a safe keyboard hotkey (never collides with mouse buttons,
/// modifiers, arrow/menu nav keys, WASD movement, or Larp's reserved `F5` / `F7..F10`).
pub fn is_safe_hotkey_vk(vk: u32, allow_off: bool) -> bool {
    if vk == 0 {
        return allow_off;
    }
    if !(0x08..=0xFE).contains(&vk) {
        return false;
    }
    // Block Larp native / system / navigation / WASD keys
    !matches!(
        vk,
        0x08 | 0x09 | 0x0D | 0x10..=0x12 | 0x1B | 0x20 | 0x25..=0x28 | 0x5B | 0x5C
            | 0x41 | 0x44 | 0x53 | 0x57 // A, D, S, W
            | 0x74 | 0x76 | 0x77 | 0x78 | 0x79 // F5, F7, F8, F9, F10
            | 0xA0..=0xA5 // L/R Shift, Ctrl, Alt
    )
}

pub fn vk_display_name(vk: u32) -> &'static str {
    match vk {
        0x00 => "Off",
        0x13 => "Pause",
        0x21 => "PgUp",
        0x22 => "PgDn",
        0x23 => "End",
        0x24 => "Home",
        0x2D => "Insert",
        0x2E => "Delete",
        0x30 => "0",
        0x31 => "1",
        0x32 => "2",
        0x33 => "3",
        0x34 => "4",
        0x35 => "5",
        0x36 => "6",
        0x37 => "7",
        0x38 => "8",
        0x39 => "9",
        0x41 => "A",
        0x42 => "B",
        0x43 => "C",
        0x44 => "D",
        0x45 => "E",
        0x46 => "F",
        0x47 => "G",
        0x48 => "H",
        0x49 => "I",
        0x4A => "J",
        0x4B => "K",
        0x4C => "L",
        0x4D => "M",
        0x4E => "N",
        0x4F => "O",
        0x50 => "P",
        0x51 => "Q",
        0x52 => "R",
        0x53 => "S",
        0x54 => "T",
        0x55 => "U",
        0x56 => "V",
        0x57 => "W",
        0x58 => "X",
        0x59 => "Y",
        0x5A => "Z",
        0x60 => "Num 0",
        0x61 => "Num 1",
        0x62 => "Num 2",
        0x63 => "Num 3",
        0x64 => "Num 4",
        0x65 => "Num 5",
        0x66 => "Num 6",
        0x67 => "Num 7",
        0x68 => "Num 8",
        0x69 => "Num 9",
        0x6A => "Num *",
        0x6B => "Num +",
        0x6D => "Num -",
        0x6E => "Num .",
        0x6F => "Num /",
        0x70 => "F1",
        0x71 => "F2",
        0x72 => "F3",
        0x73 => "F4",
        0x74 => "F5",
        0x75 => "F6",
        0x76 => "F7",
        0x77 => "F8",
        0x78 => "F9",
        0x79 => "F10",
        0x7A => "F11",
        0x7B => "F12",
        0xBA => ";",
        0xBB => "=",
        0xBC => ",",
        0xBD => "-",
        0xBE => ".",
        0xBF => "/",
        0xC0 => "~",
        0xDB => "[",
        0xDC => "\\",
        0xDD => "]",
        0xDE => "'",
        _ => "Custom",
    }
}

/// Parses a human-readable key name (`Insert`, `Home`, `F4`, `F11`, `Num*`, `M`, `Off`, `0x2D`)
/// into a Win32 virtual-key code.
pub fn parse_hotkey_name(raw: &str) -> Option<u32> {
    let s = raw.trim();
    if let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        return u32::from_str_radix(hex, 16).ok();
    }
    match s.to_ascii_lowercase().replace([' ', '_', '-'], "").as_str() {
        "off" | "none" | "disabled" => Some(0x00),
        "pause" | "break" => Some(0x13),
        "pgup" | "pageup" => Some(0x21),
        "pgdn" | "pagedown" => Some(0x22),
        "end" => Some(0x23),
        "home" => Some(0x24),
        "ins" | "insert" => Some(0x2D),
        "del" | "delete" => Some(0x2E),
        "f1" => Some(0x70),
        "f2" => Some(0x71),
        "f3" => Some(0x72),
        "f4" => Some(0x73),
        "f6" => Some(0x75),
        "f11" => Some(0x7A),
        "f12" => Some(0x7B),
        "num0" | "numpad0" => Some(0x60),
        "num1" | "numpad1" => Some(0x61),
        "num2" | "numpad2" => Some(0x62),
        "num3" | "numpad3" => Some(0x63),
        "num4" | "numpad4" => Some(0x64),
        "num5" | "numpad5" => Some(0x65),
        "num6" | "numpad6" => Some(0x66),
        "num7" | "numpad7" => Some(0x67),
        "num8" | "numpad8" => Some(0x68),
        "num9" | "numpad9" => Some(0x69),
        "num*" | "nummul" | "multiply" => Some(0x6A),
        "num+" | "numadd" | "add" => Some(0x6B),
        "num-" | "numsub" | "subtract" => Some(0x6D),
        "num." | "decimal" => Some(0x6E),
        "num/" | "numdiv" | "divide" => Some(0x6F),
        "~" | "`" | "tilde" => Some(0xC0),
        "[" => Some(0xDB),
        "]" => Some(0xDD),
        "\\" => Some(0xDC),
        "=" => Some(0xBB),
        "-" => Some(0xBD),
        other if other.len() == 1 => {
            let b = other.as_bytes()[0].to_ascii_uppercase();
            if b.is_ascii_alphanumeric() {
                Some(u32::from(b))
            } else {
                None
            }
        }
        _ => None,
    }
}

/// Safe hotkeys for M0 Mod Menu (Boost) that never conflict with Larp's F5/F7..F10.
pub const OPEN_VK_CHOICES: &[u32] = &[
    0x2D, 0x24, 0x23, 0x21, 0x22, 0x70, 0x71, 0x72, 0x7A, 0x7B, 0x6A, 0x6D, 0xC0,
];

/// Safe hotkeys for Built-In GTA VI Trainer.
pub const TRAINER_VK_CHOICES: &[u32] = &[
    0x73, 0x70, 0x71, 0x72, 0x7A, 0x7B, 0x2D, 0x24, 0x23, 0x21, 0x22, 0x6A, 0x6D,
];

/// Safe hotkeys for Instant Waypoint Teleport (`0x00` = Off).
pub const WAYPOINT_VK_CHOICES: &[u32] = &[
    0x75, 0x70, 0x71, 0x72, 0x7A, 0x7B, 0x24, 0x23, 0x21, 0x22, 0x6F, 0x6B, 0x00,
];

/// Safe hotkeys for Deliver Active Registered Ride (`0x00` = Off).
pub const DELIVER_VEH_VK_CHOICES: &[u32] = &[
    0x00, 0x7A, 0x7B, 0x70, 0x71, 0x72, 0x75, 0x24, 0x23, 0x21, 0x22, 0x6F, 0x6B,
];

static BASE_DIR: OnceLock<PathBuf> = OnceLock::new();

pub fn set_base_dir(dir: PathBuf) {
    let _ = BASE_DIR.set(dir);
}

pub fn resolve_bin_dir() -> PathBuf {
    if let Some(d) = BASE_DIR.get() {
        return d.clone();
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(parent) = exe.parent()
    {
        return parent.to_path_buf();
    }
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

/// Resolves the port root directory: if `dxgi.dll` lives in `Larp\bin\` (or `M0ModMenu.dll`
/// lives in `<Port>\mods\`), walks up one level so configs sit cleanly at the port root.
pub fn resolve_larp_root() -> PathBuf {
    let bin = resolve_bin_dir();
    if bin.file_name().is_some_and(|n| {
        let s = n.to_string_lossy();
        s.eq_ignore_ascii_case("bin") || s.eq_ignore_ascii_case("mods")
    }) && let Some(parent) = bin.parent()
    {
        return parent.to_path_buf();
    }
    bin
}

pub fn resolve_stuff_dir() -> PathBuf {
    let bin = resolve_bin_dir();
    // Self-contained standalone directory (e.g. `%LOCALAPPDATA%\M0ModMenu\standalone\` or custom
    // drop-in folder containing `trainer\rvas.json` or `M0Config.ini` right next to the DLL).
    if bin.join("trainer").join("rvas.json").is_file() || bin.join("M0Config.ini").is_file() {
        return bin;
    }
    resolve_larp_root().join("M0ModMenu")
}

/// Appends a diagnostic line to `Larp\M0ModMenu\M0_mod_menu.log` (512 KiB cap).
pub fn append_boost_log(msg: &str) {
    let path = resolve_stuff_dir().join("M0_mod_menu.log");
    if let Some(p) = path.parent() {
        let _ = std::fs::create_dir_all(p);
    }
    if let Ok(meta) = std::fs::metadata(&path)
        && meta.len() > 512 * 1024
    {
        let _ = std::fs::write(&path, "");
    }
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
    {
        let _ = writeln!(f, "[pid={}] {msg}", std::process::id());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_roundtrip_custom_slots_and_hotkey_guardrail() {
        let dir = std::env::temp_dir().join(format!("m0_mod_cfg_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut hw = HardwareProfile::default();
        hw.update_gpu("NVIDIA GeForce RTX 4070 Ti SUPER".into(), 16_384);
        let mut cfg = BoostConfig::for_hardware(&hw);
        assert_eq!(
            cfg.active_profile,
            ActiveProfile::Template(SmartPreset::SmartBalanced)
        );
        assert_eq!(cfg.theme, ThemeId::M0Neon);
        assert!(!cfg.hud_enabled);
        // F4..F10 (Trainer, Larp native, Waypoint TP) must not collide with open_vk!
        for reserved in [0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79] {
            cfg.open_vk = reserved;
            cfg.sanitize_guardrails();
            assert_eq!(cfg.open_vk, 0x2D);
        }
        // Custom trainer/waypoint hotkeys & auto-update toggle roundtrip cleanly
        assert_eq!(parse_hotkey_name("Insert"), Some(0x2D));
        assert_eq!(parse_hotkey_name("F11"), Some(0x7A));
        assert_eq!(parse_hotkey_name("Off"), Some(0x00));
        assert_eq!(parse_hotkey_name("m"), Some(0x4D));
        assert_eq!(vk_display_name(0x4D), "M");
        cfg.open_vk = 0x24; // Home
        cfg.trainer_vk = 0x7A; // F11
        cfg.waypoint_vk = 0x7B; // F12
        cfg.auto_check_updates = false;
        cfg.auto_install_updates = false;
        cfg.mod_menu_only = true;
        cfg.sanitize_guardrails();
        assert_eq!(cfg.open_vk, 0x24);
        assert_eq!(cfg.trainer_vk, 0x7A);
        assert_eq!(cfg.waypoint_vk, 0x7B);

        // Registered Ride hotkey defaults Off, persists across INI/presets, and rejects duplicates.
        cfg.deliver_veh_vk = 0x70; // F1
        cfg.deliver_veh_pad = crate::gamepad::PAD_RB | crate::gamepad::PAD_DPAD_DOWN;
        cfg.sanitize_guardrails();
        assert_eq!(cfg.deliver_veh_vk, 0x70);
        let ini_dv = cfg.to_ini_text();
        let dir_dv = std::env::temp_dir().join("m0_dv_hotkey_test");
        let _ = std::fs::create_dir_all(&dir_dv);
        let path_dv = dir_dv.join("M0Config.ini");
        std::fs::write(&path_dv, ini_dv).unwrap();
        let loaded_dv = BoostConfig::load_from_file(&path_dv, &hw);
        assert_eq!(loaded_dv.deliver_veh_vk, 0x70);
        assert_eq!(
            loaded_dv.deliver_veh_pad,
            crate::gamepad::PAD_RB | crate::gamepad::PAD_DPAD_DOWN
        );
        let mut dup = loaded_dv.clone();
        dup.deliver_veh_vk = dup.waypoint_vk;
        dup.deliver_veh_pad = dup.waypoint_pad;
        dup.sanitize_guardrails();
        assert_eq!(dup.deliver_veh_vk, 0);
        assert_eq!(dup.deliver_veh_pad, 0);
        let _ = std::fs::remove_dir_all(&dir_dv);

        cfg.mark_custom_tweak();
        assert_eq!(cfg.active_profile, ActiveProfile::Custom);
        cfg.fps_cap = 45;
        cfg.pipeline_wait_ms = 12;
        cfg.compiler_throttle = CompilerThrottle::WarmupBoost;
        cfg.mouse_camera = MouseCameraMode::ForceDirect;
        cfg.nvidia_shadow_replace = ShadowReplaceMode::BlackwellOd;
        cfg.keep_drawn_pipelines = false;
        cfg.keep_world_load = true;
        cfg.keep_graphics_pipelines = false;
        cfg.quad_prewarm = false;
        cfg.host_float_fast = false;
        cfg.residency_priority = false;
        cfg.wait_spin_us = 150;
        cfg.nvapi_cvv = true;
        cfg.weather_fix = false;
        cfg.rs_anti_blur = false;
        cfg.rs_motion_sharpness_pct = 70;
        cfg.texture_at_cache = true;
        cfg.copy_memo = true;
        cfg.descriptor_stripes = DescriptorStripesMode::Medium1024;
        cfg.cores_mode = CoresMode::Ccd;
        cfg.kept_mips_mb = 512;
        cfg.amd_crash_shield = true;
        cfg.dsp_reverb_bypass = true;
        cfg.keep_game_taa = true;
        cfg.reflex_sleep = false;
        cfg.reflex2_allow_fg = true;
        cfg.reflex2_anti_smear = false;
        cfg.reflex2_draw_ahead_pct = 150;
        cfg.reflex2_truekeys = true;
        cfg.no_tearing = true;
        cfg.flight_mouse = true;
        cfg.fg_hudless = false;
        cfg.fg_pace_made = false;
        cfg.even_pacing = true;
        cfg.amd_antilag2 = true;
        cfg.fsr_fg_version = FsrFgVersionMode::V31;
        cfg.dlss5_enabled = true;
        cfg.dlss5_work_scale_pct = 55;
        cfg.dlss5_nr_interval = 2;
        cfg.dlss5_nr_passes = 3;
        cfg.dlss5_transfer_strength_pct = 125;
        cfg.dlss5_colour_strength_pct = 80;
        cfg.dlss5_skin_protection = false;
        cfg.dlss5_presr_spatial_comp = false;
        cfg.dlss5_nr_preset = Dlss5NrPreset::OptimizedB;
        cfg.dlss5_phase_profiler = true;
        cfg.dlss5_lens_exposure = 0.15;
        cfg.dlss5_lens_contrast = 1.20;
        cfg.dlss5_lens_saturation = 1.10;
        cfg.dlss5_lens_warmth = -0.10;
        cfg.dlss5_lens_tint = 0.05;
        cfg.dlss5_stab_strength_pct = 55;
        cfg.dlss5_gpu_wait_capture = false;
        cfg.dlss5_fg_ui_protect = true;
        cfg.input_hooks = false;
        cfg.dlss5_fg_mult = 3;
        cfg.dlss5_hdr_mode = Dlss5HdrMode::ForceHdr10;

        cfg.save_custom_slot(&dir, 2).expect("save slot 2");
        assert!(BoostConfig::slot_exists(&dir, 2));
        let slot2 = BoostConfig::load_custom_slot(&dir, 2, &hw).expect("load slot 2");
        assert_eq!(slot2.active_profile, ActiveProfile::CustomSlot(2));
        assert_eq!(slot2.open_vk, 0x24);
        assert_eq!(slot2.trainer_vk, 0x7A);
        assert_eq!(slot2.waypoint_vk, 0x7B);
        assert!(!slot2.auto_check_updates);
        assert!(!slot2.auto_install_updates);
        assert!(slot2.mod_menu_only);
        assert_eq!(slot2.fps_cap, 45);
        assert_eq!(slot2.pipeline_wait_ms, 12);
        assert_eq!(slot2.compiler_throttle, CompilerThrottle::WarmupBoost);
        assert_eq!(slot2.mouse_camera, MouseCameraMode::ForceDirect);
        assert_eq!(slot2.nvidia_shadow_replace, ShadowReplaceMode::BlackwellOd);
        assert!(!slot2.keep_drawn_pipelines);
        assert!(slot2.keep_world_load);
        assert!(!slot2.keep_graphics_pipelines);
        assert!(!slot2.quad_prewarm);
        assert!(!slot2.host_float_fast);
        assert!(!slot2.residency_priority);
        assert_eq!(slot2.wait_spin_us, 150);
        assert!(slot2.nvapi_cvv);
        assert!(!slot2.weather_fix);
        assert!(!slot2.rs_anti_blur);
        assert_eq!(slot2.rs_motion_sharpness_pct, 70);
        assert!(slot2.texture_at_cache);
        assert!(slot2.copy_memo);
        assert_eq!(slot2.descriptor_stripes, DescriptorStripesMode::Medium1024);
        assert!(slot2.dsp_reverb_bypass);
        assert_eq!(slot2.cores_mode, CoresMode::Ccd);
        assert_eq!(slot2.kept_mips_mb, 512);
        assert!(slot2.amd_crash_shield);
        assert!(slot2.keep_game_taa);
        assert!(!slot2.reflex_sleep);
        assert!(slot2.no_tearing);
        assert!(slot2.flight_mouse);
        assert!(!slot2.fg_hudless);
        assert!(!slot2.fg_pace_made);
        assert!(slot2.even_pacing);
        assert!(slot2.amd_antilag2);
        assert_eq!(slot2.fsr_fg_version, FsrFgVersionMode::V31);
        assert!(slot2.dlss5_enabled);
        assert_eq!(slot2.dlss5_work_scale_pct, 55);
        assert_eq!(slot2.dlss5_nr_interval, 2);
        assert_eq!(slot2.dlss5_nr_passes, 3);
        assert_eq!(slot2.dlss5_transfer_strength_pct, 125);
        assert_eq!(slot2.dlss5_colour_strength_pct, 80);
        assert!(!slot2.dlss5_skin_protection);
        assert!(!slot2.dlss5_presr_spatial_comp);
        assert_eq!(slot2.dlss5_nr_preset, Dlss5NrPreset::OptimizedB);
        assert!(slot2.dlss5_phase_profiler);
        assert!((slot2.dlss5_lens_exposure - 0.15).abs() < 0.001);
        assert!((slot2.dlss5_lens_contrast - 1.20).abs() < 0.001);
        assert!((slot2.dlss5_lens_saturation - 1.10).abs() < 0.001);
        assert!((slot2.dlss5_lens_warmth - (-0.10)).abs() < 0.001);
        assert!((slot2.dlss5_lens_tint - 0.05).abs() < 0.001);
        assert_eq!(slot2.dlss5_stab_strength_pct, 55);
        assert!(!slot2.dlss5_gpu_wait_capture);
        assert!(slot2.dlss5_fg_ui_protect);
        assert!(slot2.reflex2_allow_fg);
        assert!(!slot2.reflex2_anti_smear);
        assert_eq!(slot2.reflex2_draw_ahead_pct, 150);
        assert!(slot2.reflex2_truekeys);

        let mut cascade_cfg = BoostConfig::for_hardware(&hw);
        cascade_cfg.apply_dlss5_profile(Dlss5Profile::CascadeBalanced);
        assert_eq!(cascade_cfg.dlss5_style, Dlss5Style::Natural);
        assert_eq!(cascade_cfg.dlss5_intensity_pct, 100);
        assert_eq!(cascade_cfg.dlss5_local_tone_pct, 75);
        assert_eq!(cascade_cfg.dlss5_local_structure_pct, 55);
        assert_eq!(cascade_cfg.dlss5_skin_structure_pct, 50);
        assert!(!slot2.input_hooks);
        assert_eq!(slot2.dlss5_fg_mult, 3);
        assert_eq!(slot2.dlss5_hdr_mode, Dlss5HdrMode::ForceHdr10);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn universal_hardware_auto_tune_matrix() {
        // 1. 8 GB RTX 3060 Ti + 8-thread CPU + 16 GB RAM (Ampere)
        let mut hw_3060 = HardwareProfile {
            logical_cpus: 8,
            total_ram_mb: 16_384,
            is_ryzen_or_amd_cpu: false,
            is_intel_hybrid_cpu: false,
            display_w: 1920,
            display_h: 1080,
            display_hz: 144,
            ..HardwareProfile::default()
        };
        hw_3060.update_gpu_full(DxgiGpuInfo {
            name: "NVIDIA GeForce RTX 3060 Ti".into(),
            vendor_id: 0x10DE,
            device_id: 0x2486,
            vram_mb: 8_192,
        });
        assert_eq!(hw_3060.gpu_arch, GpuArch::NvidiaAmpere);
        assert_eq!(hw_3060.recommended_upscaler(), "dlss");
        assert_eq!(hw_3060.recommended_frame_generator(), "fsr");
        assert_eq!(hw_3060.recommended_console_tier(), "series-s");
        let cfg_3060 = BoostConfig::for_hardware(&hw_3060);
        assert_eq!(cfg_3060.stream_budget_mb, 0);
        assert_eq!(cfg_3060.alias_share, AliasShareMode::Auto);
        assert_eq!(cfg_3060.kept_mips_mb, 0);
        assert_eq!(cfg_3060.dstorage_workers, 2);
        assert_eq!(cfg_3060.subrender_workers, SubrenderWorkersMode::Two);
        assert_eq!(cfg_3060.pipeline_wait_ms, 3);
        assert_eq!(cfg_3060.wait_spin_us, 0);
        assert_eq!(cfg_3060.dstorage_staging_mb, 32);
        assert_eq!(cfg_3060.keep_ram_gb, 0);
        assert_eq!(cfg_3060.compiler_throttle, CompilerThrottle::BelowNormal);
        assert_eq!(cfg_3060.cores_mode, CoresMode::Free);

        // 2. 12 GB AMD RX 6700 XT + 12-thread Ryzen + 16 GB RAM (RDNA 2)
        let mut hw_amd = HardwareProfile {
            logical_cpus: 12,
            total_ram_mb: 16_384,
            is_ryzen_or_amd_cpu: true,
            is_intel_hybrid_cpu: false,
            display_w: 2560,
            display_h: 1440,
            display_hz: 165,
            ..HardwareProfile::default()
        };
        hw_amd.update_gpu_full(DxgiGpuInfo {
            name: "AMD Radeon RX 6700 XT".into(),
            vendor_id: 0x1002,
            device_id: 0x73DF,
            vram_mb: 12_288,
        });
        assert!(hw_amd.is_amd && !hw_amd.is_nvidia);
        assert_eq!(hw_amd.gpu_arch, GpuArch::AmdRdna2);
        assert_eq!(hw_amd.recommended_upscaler(), "fsr");
        assert_eq!(hw_amd.recommended_frame_generator(), "fsr");
        let cfg_amd = BoostConfig::for_hardware(&hw_amd);
        assert_eq!(cfg_amd.stream_budget_mb, 0);
        assert_eq!(cfg_amd.alias_share, AliasShareMode::Auto);
        assert_eq!(cfg_amd.kept_mips_mb, 0);
        assert_eq!(cfg_amd.rt_positions_mb, 0);
        assert_eq!(cfg_amd.neural_clarity, NeuralClarityMode::Off);
        assert_eq!(cfg_amd.nvidia_shadow_replace, ShadowReplaceMode::Off);
        assert!(!cfg_amd.reflex_sleep);
        assert_eq!(cfg_amd.dstorage_workers, 2);
        assert_eq!(cfg_amd.cores_mode, CoresMode::Fast);
        assert!(!cfg_amd.vodka_ray_reconstruction);
        assert!(!cfg_amd.vodka_async_compute);

        // 2b. 20 GB AMD RX 7900 XT (RDNA 3) + 16-thread Ryzen + 32 GB RAM — keeps stock LarpCity
        // high-res texture streaming (`stream_budget=0`, `kept_mips_mb=0`, `alias_share=Auto`)
        // while retaining AMD-safe sparse RT pool (1024 MiB), 64 MiB staging, and Clarity Off!
        let mut hw_7900xt = HardwareProfile {
            logical_cpus: 16,
            total_ram_mb: 32_768,
            is_ryzen_or_amd_cpu: true,
            is_intel_hybrid_cpu: false,
            display_w: 3840,
            display_h: 2160,
            display_hz: 144,
            ..HardwareProfile::default()
        };
        hw_7900xt.update_gpu_full(DxgiGpuInfo {
            name: "AMD Radeon RX 7900 XT".into(),
            vendor_id: 0x1002,
            device_id: 0x744C,
            vram_mb: 20_480,
        });
        assert!(hw_7900xt.is_amd && hw_7900xt.gpu_arch == GpuArch::AmdRdna3);
        let mut cfg_7900xt = BoostConfig::for_hardware(&hw_7900xt);
        assert_eq!(cfg_7900xt.alias_share, AliasShareMode::Auto);
        assert_eq!(cfg_7900xt.stream_budget_mb, 0);
        assert_eq!(cfg_7900xt.kept_mips_mb, 0);
        assert_eq!(cfg_7900xt.rt_positions_mb, 1024);
        assert_eq!(cfg_7900xt.dstorage_staging_mb, 64);
        assert_eq!(cfg_7900xt.neural_clarity, NeuralClarityMode::Off);
        assert!(!cfg_7900xt.vodka_ray_reconstruction);
        assert!(!cfg_7900xt.vodka_async_compute);
        cfg_7900xt.apply_preset(SmartPreset::MaxRtSeriesX4k, &hw_7900xt);
        assert_eq!(cfg_7900xt.alias_share, AliasShareMode::Auto);
        assert_eq!(cfg_7900xt.stream_budget_mb, 0);
        assert_eq!(cfg_7900xt.kept_mips_mb, 0);
        assert_eq!(cfg_7900xt.rt_positions_mb, 1024);
        assert_eq!(cfg_7900xt.dstorage_staging_mb, 64);
        assert_eq!(cfg_7900xt.neural_clarity, NeuralClarityMode::Off);
        assert!(!cfg_7900xt.vodka_ray_reconstruction);
        assert!(!cfg_7900xt.vodka_async_compute);

        // 3. 16 GB NVIDIA RTX 5060 Ti + 12-thread Ryzen + 32 GB RAM (Blackwell)
        let mut hw_5060 = HardwareProfile {
            logical_cpus: 12,
            total_ram_mb: 32_768,
            is_ryzen_or_amd_cpu: true,
            is_intel_hybrid_cpu: false,
            display_w: 2560,
            display_h: 1440,
            display_hz: 144,
            ..HardwareProfile::default()
        };
        hw_5060.update_gpu_full(DxgiGpuInfo {
            name: "NVIDIA GeForce RTX 5060 Ti".into(),
            vendor_id: 0x10DE,
            device_id: 0x2D04,
            vram_mb: 16_300,
        });
        assert_eq!(hw_5060.gpu_arch, GpuArch::NvidiaBlackwell);
        assert!(hw_5060.supports_dlss_mfg());
        assert_eq!(hw_5060.max_native_fg_mult(), 4);
        let cfg_5060 = BoostConfig::for_hardware(&hw_5060);
        assert_eq!(cfg_5060.stream_budget_mb, 0);
        assert_eq!(cfg_5060.alias_share, AliasShareMode::Dedicated);
        assert_eq!(cfg_5060.rt_positions_mb, 1024);
        // On Larp v1.3.x, Auto keeps fast -O3 shadows on 621.47+ and only falls back to -Od on 616-620!
        assert_eq!(cfg_5060.nvidia_shadow_replace, ShadowReplaceMode::Auto);
        assert_eq!(cfg_5060.neural_clarity, NeuralClarityMode::Off);
        assert_eq!(cfg_5060.dlss_preset, DlssPresetMode::ModelM);
        assert_eq!(cfg_5060.picture.preset, PicturePreset::CrispNoBlur);
        assert_eq!(cfg_5060.rs_motion_sharpness_pct, 100);
        assert_eq!(cfg_5060.reflex_mode, ReflexMode::Reflex1);
        assert!(!cfg_5060.reflex_sleep);
        // Opt-in PSO/shader switches stay OFF on 32 GB RAM to prevent 26+ GB commit & nvwgf2umx crashes!
        assert!(!cfg_5060.host_float_fast);
        assert!(cfg_5060.residency_priority);
        assert!(!cfg_5060.keep_graphics_pipelines);
        assert!(!cfg_5060.quad_prewarm);
        assert_eq!(cfg_5060.wait_spin_us, 10);
        assert_eq!(cfg_5060.pipeline_wait_ms, 3);
        assert!(cfg_5060.weather_fix);
        assert!(cfg_5060.rs_anti_blur);
        assert_eq!(cfg_5060.dstorage_staging_mb, 64);
        assert_eq!(cfg_5060.dstorage_workers, 2);
        assert_eq!(cfg_5060.keep_ram_gb, 8);
        assert_eq!(cfg_5060.subrender_workers, SubrenderWorkersMode::Three);
        assert_eq!(cfg_5060.dlss5_nr_interval, 1);
        assert_eq!(cfg_5060.dlss5_nr_passes, 1);
        assert_eq!(cfg_5060.dlss5_work_scale_pct, 60);
        assert!(!cfg_5060.dlss5_fg_lite);

        assert_eq!(SubrenderWorkersMode::from_str("2"), SubrenderWorkersMode::Two);
        assert_eq!(SubrenderWorkersMode::from_str("3"), SubrenderWorkersMode::Three);
        assert_eq!(SubrenderWorkersMode::from_str("4"), SubrenderWorkersMode::Four);
        assert_eq!(SubrenderWorkersMode::Auto.next(1), SubrenderWorkersMode::Two);
        assert_eq!(SubrenderWorkersMode::Eight.next(1), SubrenderWorkersMode::Auto);

        // MaxRtDlss5CitySafe on 12T / 32 GB must NOT starve shader compilers (Lowest) or bloat staging!
        let mut cfg_5060_rt = cfg_5060.clone();
        cfg_5060_rt.keep_graphics_pipelines = true;
        cfg_5060_rt.quad_prewarm = true;
        cfg_5060_rt.apply_preset(SmartPreset::MaxRtDlss5CitySafe, &hw_5060);
        assert_eq!(cfg_5060_rt.compiler_throttle, CompilerThrottle::Off);
        assert_eq!(cfg_5060_rt.dstorage_staging_mb, 64);
        assert_eq!(cfg_5060_rt.keep_ram_gb, 8);
        assert!(!cfg_5060_rt.keep_graphics_pipelines);
        assert!(!cfg_5060_rt.quad_prewarm);

        // 4. 24 GB NVIDIA RTX 4090 + 24-thread Intel Hybrid + 64 GB RAM (Ada)
        let mut hw_4090 = HardwareProfile {
            logical_cpus: 24,
            total_ram_mb: 65_536,
            is_ryzen_or_amd_cpu: false,
            is_intel_hybrid_cpu: true,
            display_w: 3840,
            display_h: 2160,
            display_hz: 144,
            ..HardwareProfile::default()
        };
        hw_4090.update_gpu_full(DxgiGpuInfo {
            name: "NVIDIA GeForce RTX 4090".into(),
            vendor_id: 0x10DE,
            device_id: 0x2684,
            vram_mb: 24_576,
        });
        assert_eq!(hw_4090.gpu_arch, GpuArch::NvidiaAda);
        assert!(hw_4090.supports_dlss_fg() && !hw_4090.supports_dlss_mfg());
        assert_eq!(hw_4090.max_native_fg_mult(), 2);
        assert_eq!(
            hw_4090.recommended_f10_target(),
            F10PictureTarget::SeriesX4kQuality3xFg
        );
        let cfg_4090 = BoostConfig::for_hardware(&hw_4090);
        assert!(cfg_4090.mfg_unlocker);
        assert_eq!(cfg_4090.effective_max_fg_mult(&hw_4090), 4);
        assert!(cfg_4090.resolve_dlss5_arch_spoof(&hw_4090));
        assert!(!cfg_5060.mfg_unlocker);
        assert!(!cfg_5060.resolve_dlss5_arch_spoof(&hw_5060));
        assert_eq!(cfg_4090.rt_positions_mb, 3072);
        assert_eq!(cfg_4090.dstorage_workers, 0);
        assert_eq!(cfg_4090.dstorage_staging_mb, 256);
        assert_eq!(cfg_4090.dstorage_cache_gb, 256);
        assert_eq!(cfg_4090.keep_ram_gb, 16);
        assert!(cfg_4090.keep_graphics_pipelines);
        assert!(!cfg_4090.quad_prewarm);
        assert_eq!(cfg_4090.subrender_workers, SubrenderWorkersMode::Auto);
        assert_eq!(cfg_4090.cores_mode, CoresMode::Fast);

        // MaxRtSeriesX4k on 5090 / 9950X3D (32T) / 64 GB must NOT throttle compilers or cap DS workers!
        let mut cfg_5090_rt = cfg_4090.clone();
        cfg_5090_rt.apply_preset(SmartPreset::MaxRtSeriesX4k, &hw_4090);
        assert_eq!(cfg_5090_rt.compiler_throttle, CompilerThrottle::Off);
        assert_eq!(cfg_5090_rt.dstorage_workers, 0);
        assert_eq!(cfg_5090_rt.dstorage_staging_mb, 256);
        assert_eq!(cfg_5090_rt.dstorage_cache_gb, 256);
        assert_eq!(cfg_5090_rt.keep_ram_gb, 16);

        // 5. 16 GB Intel Arc A770 + 16-thread CPU + 32 GB RAM
        let mut hw_arc = HardwareProfile {
            logical_cpus: 16,
            total_ram_mb: 32_768,
            ..HardwareProfile::default()
        };
        hw_arc.update_gpu_full(DxgiGpuInfo {
            name: "Intel(R) Arc(TM) A770 Graphics".into(),
            vendor_id: 0x8086,
            device_id: 0x56A0,
            vram_mb: 16_384,
        });
        assert!(hw_arc.is_intel && !hw_arc.is_nvidia && !hw_arc.is_amd);
        assert_eq!(hw_arc.gpu_arch, GpuArch::IntelArc);
        assert_eq!(hw_arc.recommended_upscaler(), "fsr");
        let cfg_arc = BoostConfig::for_hardware(&hw_arc);
        assert_eq!(cfg_arc.nvidia_shadow_replace, ShadowReplaceMode::Off);
        assert!(!cfg_arc.reflex_sleep);
        assert_eq!(cfg_arc.alias_share, AliasShareMode::Dedicated);

        // 6. StockClean restores clean stock Larp defaults
        let mut stock = BoostConfig::for_hardware(&hw_5060);
        stock.apply_preset(SmartPreset::StockClean, &hw_5060);
        assert!(!stock.inject_enabled);
        assert_eq!(stock.dstorage_staging_mb, 32);
        assert_eq!(stock.dstorage_cache_gb, 256);
        assert_eq!(stock.alias_share, AliasShareMode::Auto);
        assert!(!stock.trainer_compat);
    }

    #[test]
    fn language_ini_roundtrip_and_preset_preservation() {
        let dir = std::env::temp_dir().join(format!("m0_mod_lang_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::create_dir_all(&dir);

        let hw = HardwareProfile::default();
        let mut cfg = BoostConfig::for_hardware(&hw);
        assert_eq!(cfg.language, Language::English);

        cfg.language = cfg.language.next(1);
        assert_eq!(cfg.language, Language::Turkish);
        assert_eq!(cfg.language.ini_val(), "tr");
        assert_eq!(Language::from_name("Türkçe"), Language::Turkish);
        assert_eq!(Language::from_name("turkish"), Language::Turkish);
        assert_eq!(Language::from_name("tr"), Language::Turkish);
        assert_eq!(Language::from_name("en"), Language::English);

        // Must survive hardware auto-tune and preset changes.
        cfg.apply_hardware_auto_tune(&hw);
        assert_eq!(cfg.language, Language::Turkish);
        cfg.apply_preset(SmartPreset::StockClean, &hw);
        assert_eq!(cfg.language, Language::Turkish);
        cfg.apply_preset(SmartPreset::MaxFpsSeriesS, &hw);
        assert_eq!(cfg.language, Language::Turkish);

        // Must round-trip through M0Config.ini.
        cfg.save(&dir).expect("save M0Config.ini");
        let loaded = BoostConfig::load(&dir, &hw);
        assert_eq!(loaded.language, Language::Turkish);

        // Simplified Chinese (简体中文) cycling, parsing & INI round-trip.
        cfg.language = cfg.language.next(1);
        assert_eq!(cfg.language, Language::Chinese);
        assert_eq!(cfg.language.name(), "简体中文");
        assert_eq!(cfg.language.ini_val(), "zh-cn");
        assert_eq!(Language::from_name("简体中文"), Language::Chinese);
        assert_eq!(Language::from_name("zh-CN"), Language::Chinese);
        assert_eq!(Language::from_name("zh"), Language::Chinese);
        assert_eq!(Language::from_name("chinese"), Language::Chinese);
        assert_eq!(cfg.language.next(1), Language::English);
        cfg.apply_hardware_auto_tune(&hw);
        assert_eq!(cfg.language, Language::Chinese);
        cfg.save(&dir).expect("save M0Config.ini (zh-cn)");
        let loaded_zh = BoostConfig::load(&dir, &hw);
        assert_eq!(loaded_zh.language, Language::Chinese);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn short_gpu_name_truncates_safely_on_utf8_boundaries() {
        let mut hw = HardwareProfile::default();
        hw.update_gpu_full(DxgiGpuInfo {
            name: "NVIDIA GeForce RTX 5070 Ti Founders™ Edition 16GB".into(),
            vendor_id: 0x10DE,
            device_id: 0x2C05,
            vram_mb: 16_384,
        });
        let short = hw.short_gpu_name();
        assert_eq!(short.chars().count(), 26);

        hw.update_gpu_full(DxgiGpuInfo {
            name: "GPU 123456789012345678901™extra".into(),
            vendor_id: 0x10DE,
            device_id: 0x2C05,
            vram_mb: 16_384,
        });
        let short2 = hw.short_gpu_name();
        assert_eq!(short2.chars().count(), 26);
        assert!(short2.ends_with('™'));
    }

    #[test]
    fn reflex2_rtx_gating_mutual_exclusion_and_ini_roundtrip() {
        let mut hw_rtx = HardwareProfile {
            logical_cpus: 12,
            total_ram_mb: 32_768,
            display_w: 2560,
            display_h: 1440,
            display_hz: 300,
            ..HardwareProfile::default()
        };
        hw_rtx.update_gpu_full(DxgiGpuInfo {
            name: "NVIDIA GeForce RTX 4090".into(),
            vendor_id: 0x10DE,
            device_id: 0x2684,
            vram_mb: 24_576,
        });
        assert!(hw_rtx.supports_reflex2());

        let mut hw_amd = HardwareProfile::default();
        hw_amd.update_gpu_full(DxgiGpuInfo {
            name: "AMD Radeon RX 7900 XT".into(),
            vendor_id: 0x1002,
            device_id: 0x744C,
            vram_mb: 20_480,
        });
        assert!(!hw_amd.supports_reflex2());

        let mut cfg = BoostConfig::for_hardware(&hw_rtx);
        assert_eq!(cfg.reflex_mode, ReflexMode::Reflex1);
        cfg.mfg_unlocker = true;
        cfg.dlss5_fg_mult = 4;
        cfg.fps_cap = 120;
        cfg.vodka_vsync = true;
        cfg.no_tearing = true;
        cfg.reflex_mode = ReflexMode::Reflex2FrameWarp;
        cfg.reflex_sleep = false;
        cfg.enforce_reflex2_mutual_exclusion(&hw_rtx);
        assert!(!cfg.mfg_unlocker);
        assert_eq!(cfg.dlss5_fg_mult, 0);
        assert_eq!(cfg.fps_cap, 0);
        assert!(!cfg.vodka_vsync);
        assert!(!cfg.no_tearing);

        let dir = std::env::temp_dir().join(format!("m0_reflex2_cfg_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        cfg.save(&dir).unwrap();
        let loaded = BoostConfig::load(&dir, &hw_rtx);
        assert_eq!(loaded.reflex_mode, ReflexMode::Reflex2FrameWarp);
        assert!(!loaded.reflex_sleep);
        assert!(!loaded.reflex2_allow_fg);
        assert!(loaded.reflex2_anti_smear);
        assert_eq!(loaded.reflex2_draw_ahead_pct, 70);
        assert!(!loaded.reflex2_truekeys);

        // Opt-in reflex2_allow_fg (for patched vodka-fw builds) keeps mfg_unlocker alive while keeping DLSS 5 FG/V-Sync off.
        let mut fw_cfg = loaded.clone();
        fw_cfg.reflex2_allow_fg = true;
        fw_cfg.mfg_unlocker = true;
        fw_cfg.enforce_reflex2_mutual_exclusion(&hw_rtx);
        assert!(fw_cfg.mfg_unlocker);
        assert_eq!(fw_cfg.dlss5_fg_mult, 0);

        // AMD GPU loading same INI downgrades Reflex2FrameWarp cleanly and preserves Anti-Lag 2.
        let mut cfg_amd = BoostConfig::load(&dir, &hw_amd);
        assert_eq!(cfg_amd.reflex_mode, ReflexMode::Off);
        cfg_amd.reflex_mode = ReflexMode::Reflex2FrameWarp;
        cfg_amd.amd_antilag2 = true;
        cfg_amd.enforce_reflex2_mutual_exclusion(&hw_amd);
        assert_eq!(cfg_amd.reflex_mode, ReflexMode::Off);
        assert!(cfg_amd.amd_antilag2);

        // StockClean resets Reflex2 back to Reflex1 + reflex_sleep=false (no pre-tick stall) on RTX.
        let mut reverted = loaded.clone();
        reverted.apply_preset(SmartPreset::StockClean, &hw_rtx);
        assert_eq!(reverted.reflex_mode, ReflexMode::Reflex1);
        assert!(!reverted.reflex_sleep);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn nvidia_only_preset_defaults_and_dlss5_neural_preset() {
        let mut hw_5060 = HardwareProfile {
            logical_cpus: 12,
            total_ram_mb: 32_768,
            display_w: 2560,
            display_h: 1440,
            display_hz: 300,
            ..HardwareProfile::default()
        };
        hw_5060.update_gpu_full(DxgiGpuInfo {
            name: "NVIDIA GeForce RTX 5060 Ti".into(),
            vendor_id: 0x10DE,
            device_id: 0x2D04,
            vram_mb: 16_300,
        });

        let mut cfg_nv50 = BoostConfig::for_hardware(&hw_5060);
        assert_eq!(cfg_nv50.dlss_preset, DlssPresetMode::ModelM);
        assert_eq!(cfg_nv50.picture.preset, PicturePreset::CrispNoBlur);
        assert!(cfg_nv50.rs_anti_blur);
        assert_eq!(cfg_nv50.rs_motion_sharpness_pct, 100);
        assert_eq!(cfg_nv50.reflex_mode, ReflexMode::Reflex1);
        assert!(!cfg_nv50.reflex_sleep);

        // Standard preset preserves ModelM, CrispNoBlur, and Reflex 1 (keeping Frame Gen unlocked!)
        cfg_nv50.apply_preset(SmartPreset::SeriesXBalanced, &hw_5060);
        assert_eq!(cfg_nv50.dlss_preset, DlssPresetMode::ModelM);
        assert_eq!(cfg_nv50.picture.preset, PicturePreset::CrispNoBlur);
        assert_eq!(cfg_nv50.rs_motion_sharpness_pct, 100);
        assert_eq!(cfg_nv50.reflex_mode, ReflexMode::Reflex1);
        assert!(!cfg_nv50.reflex_sleep);
        assert!(!cfg_nv50.dlss5_enabled);

        // Separate DLSS 5 Neural preset enables DLSS 5 and disables F10 FG + conflicting tweaks
        cfg_nv50.apply_preset(SmartPreset::Dlss5Neural, &hw_5060);
        assert_eq!(cfg_nv50.active_profile, ActiveProfile::Template(SmartPreset::Dlss5Neural));
        assert!(cfg_nv50.dlss5_enabled);
        assert_eq!(cfg_nv50.dlss5_fg_mult, 2);
        assert_eq!(cfg_nv50.f10_picture_target, F10PictureTarget::SeriesX1440Dlss5NoFg);
        assert!(!cfg_nv50.f10_picture_target.enables_larp_fg());
        assert_eq!(cfg_nv50.reflex_mode, ReflexMode::Reflex1);
        assert!(!cfg_nv50.mfg_unlocker);
        assert_eq!(cfg_nv50.picture.preset, PicturePreset::Off);
        assert!(!cfg_nv50.rs_anti_blur);
        assert!(!cfg_nv50.vodka_ray_reconstruction);
        assert!(!cfg_nv50.vodka_async_compute);

        // Non-50 series RTX (Ada) gets ModelM + CrispNoBlur, Reflex 1 (not Reflex 2)
        let mut hw_4090 = HardwareProfile::default();
        hw_4090.update_gpu_full(DxgiGpuInfo {
            name: "NVIDIA GeForce RTX 4090".into(),
            vendor_id: 0x10DE,
            device_id: 0x2684,
            vram_mb: 24_576,
        });
        let cfg_4090 = BoostConfig::for_hardware(&hw_4090);
        assert_eq!(cfg_4090.dlss_preset, DlssPresetMode::ModelM);
        assert_eq!(cfg_4090.picture.preset, PicturePreset::CrispNoBlur);
        assert_eq!(cfg_4090.reflex_mode, ReflexMode::Reflex1);

        // AMD & Intel remain completely untouched and fall back cleanly from Dlss5Neural
        let mut hw_amd = HardwareProfile::default();
        hw_amd.update_gpu_full(DxgiGpuInfo {
            name: "AMD Radeon RX 7900 XT".into(),
            vendor_id: 0x1002,
            device_id: 0x744C,
            vram_mb: 20_480,
        });
        let mut cfg_amd = BoostConfig::for_hardware(&hw_amd);
        assert_eq!(cfg_amd.picture.preset, PicturePreset::Off);
        assert_eq!(cfg_amd.rs_motion_sharpness_pct, 45);
        assert_eq!(cfg_amd.reflex_mode, ReflexMode::Off);
        cfg_amd.apply_preset(SmartPreset::Dlss5Neural, &hw_amd);
        assert_eq!(cfg_amd.active_profile, ActiveProfile::Template(SmartPreset::SmartBalanced));
        assert!(!cfg_amd.dlss5_enabled);
        assert_eq!(cfg_amd.picture.preset, PicturePreset::Off);

        let mut hw_arc = HardwareProfile::default();
        hw_arc.update_gpu_full(DxgiGpuInfo {
            name: "Intel(R) Arc(TM) A770 Graphics".into(),
            vendor_id: 0x8086,
            device_id: 0x56A0,
            vram_mb: 16_384,
        });
        let mut cfg_arc = BoostConfig::for_hardware(&hw_arc);
        assert_eq!(cfg_arc.picture.preset, PicturePreset::Off);
        assert_eq!(cfg_arc.reflex_mode, ReflexMode::Off);
        cfg_arc.apply_preset(SmartPreset::Dlss5Neural, &hw_arc);
        assert_eq!(cfg_arc.active_profile, ActiveProfile::Template(SmartPreset::SmartBalanced));
        assert!(!cfg_arc.dlss5_enabled);

        // Upgrading a pre-v1.7.14 M0Config.ini clears legacy reflex_sleep=1 and heals
        // auto-forced Blackwell Reflex2FrameWarp on Frame-Gen presets.
        let mig_dir = std::env::temp_dir().join(format!("m0_mig_1714_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&mig_dir);
        std::fs::create_dir_all(&mig_dir).unwrap();
        std::fs::write(
            mig_dir.join("M0Config.ini"),
            "# M0 Mod Menu v1.7.12 — Legacy\r\nactive_profile=series_x_balanced\r\nf10_picture_target=3\r\nreflex2_mode=reflex2\r\nreflex_sleep=1\r\n",
        )
        .unwrap();
        let migrated = BoostConfig::load(&mig_dir, &hw_5060);
        assert!(!migrated.reflex_sleep);
        assert_eq!(migrated.reflex_mode, ReflexMode::Reflex1);
        assert_eq!(migrated.vodka_sync_mask, VodkaSyncMask::NONE);

        // VodkaSyncMask transitions: for_hardware/load -> NONE; apply_hardware_auto_tune / SmartBalanced -> FIRST_BOOT_OR_PRESET; concrete preset -> ALL.
        let mut mask_cfg = BoostConfig::for_hardware(&hw_5060);
        assert_eq!(mask_cfg.vodka_sync_mask, VodkaSyncMask::NONE);
        mask_cfg.apply_hardware_auto_tune(&hw_5060);
        assert_eq!(mask_cfg.vodka_sync_mask, VodkaSyncMask::FIRST_BOOT_OR_PRESET);
        assert!(!mask_cfg.vodka_sync_mask.contains(VodkaSyncMask::ALL));
        mask_cfg.clear_vodka_sync();
        mask_cfg.mark_vodka_sync(VodkaSyncMask::SHARPENING.union(VodkaSyncMask::REFLEX));
        assert!(mask_cfg.vodka_sync_mask.contains(VodkaSyncMask::SHARPENING));
        assert!(mask_cfg.vodka_sync_mask.contains(VodkaSyncMask::REFLEX));
        assert!(!mask_cfg.vodka_sync_mask.contains(VodkaSyncMask::ALL));
        assert!(!mask_cfg.vodka_sync_mask.contains(VodkaSyncMask::ANTI_BLUR));
        mask_cfg.apply_preset(SmartPreset::Dlss5Neural, &hw_5060);
        assert_eq!(mask_cfg.vodka_sync_mask, VodkaSyncMask::ALL);
        mask_cfg.apply_preset(SmartPreset::SmartBalanced, &hw_5060);
        assert_eq!(mask_cfg.vodka_sync_mask, VodkaSyncMask::FIRST_BOOT_OR_PRESET);
        mask_cfg.clear_vodka_sync();
        assert_eq!(mask_cfg.vodka_sync_mask, VodkaSyncMask::NONE);
        let _ = std::fs::remove_dir_all(&mig_dir);
    }

    #[test]
    fn monitor_resolution_hz_and_hdr_drive_f10_presets_and_config() {
        let make_hw = |w: u32, h: u32, hz: u32, vram: u32, hdr_on: bool| -> HardwareProfile {
            let mut hw = HardwareProfile {
                logical_cpus: 16,
                total_ram_mb: 32_768,
                display_w: w,
                display_h: h,
                display_hz: hz,
                windows_hdr_active: hdr_on,
                hdr_supported: hdr_on,
                ..HardwareProfile::default()
            };
            hw.update_gpu_full(DxgiGpuInfo {
                name: "NVIDIA GeForce RTX 5060 Ti".into(),
                vendor_id: 0x10DE,
                device_id: 0x2D04,
                vram_mb: vram,
            });
            hw
        };

        // 1. High16G (RTX 5060 Ti 16 GB) scales across 1080p, 1440p, and 4K displays:
        let hw_1080 = make_hw(1920, 1080, 144, 16_384, false);
        let hw_1200 = make_hw(1920, 1200, 165, 16_384, false);
        let hw_1440 = make_hw(2560, 1440, 144, 16_384, false);
        let hw_4k = make_hw(3840, 2160, 144, 16_384, false);
        assert_eq!(hw_1080.recommended_f10_target(), F10PictureTarget::SeriesX1080Quality2xFg);
        assert_eq!(hw_1200.recommended_f10_target(), F10PictureTarget::SeriesX1080Quality2xFg);
        assert_eq!(hw_1440.recommended_f10_target(), F10PictureTarget::SeriesX1440Quality2xFg);
        assert_eq!(hw_4k.recommended_f10_target(), F10PictureTarget::SeriesX4kQuality3xFg);

        // Named presets scale with monitor resolution instead of hardcoding 1440p/4K:
        let mut c1080 = BoostConfig::for_hardware(&hw_1080);
        c1080.apply_preset(SmartPreset::SeriesXBalanced, &hw_1080);
        assert_eq!(c1080.f10_picture_target, F10PictureTarget::SeriesX1080Quality2xFg);
        c1080.apply_preset(SmartPreset::MaxFpsSeriesS, &hw_1080);
        assert_eq!(c1080.f10_picture_target, F10PictureTarget::SeriesS1080Quality2xFg);
        c1080.apply_preset(SmartPreset::MaxVisualsRt, &hw_1080);
        assert_eq!(c1080.f10_picture_target, F10PictureTarget::SeriesX1080Quality2xFg);
        c1080.apply_preset(SmartPreset::Dlss5Neural, &hw_1080);
        assert_eq!(c1080.f10_picture_target, F10PictureTarget::SeriesX1080Dlss5NoFg);

        let mut c4k_16g = BoostConfig::for_hardware(&hw_4k);
        c4k_16g.apply_preset(SmartPreset::SeriesXBalanced, &hw_4k);
        assert_eq!(c4k_16g.f10_picture_target, F10PictureTarget::SeriesX4kQuality3xFg);
        c4k_16g.apply_preset(SmartPreset::MaxVisualsRt, &hw_4k);
        assert_eq!(c4k_16g.f10_picture_target, F10PictureTarget::SeriesX4kQuality3xFg);
        // On 16 GB cards, Dlss5Neural holds 1440p for headroom rather than overflowing at 4K:
        c4k_16g.apply_preset(SmartPreset::Dlss5Neural, &hw_4k);
        assert_eq!(c4k_16g.f10_picture_target, F10PictureTarget::SeriesX1440Dlss5NoFg);

        // 2. Ultra20GPlus (RTX 4090 / 24 GB) clamps 1080p down to 1080p and unlocks 4K DLSS5:
        let hw_4090_1080 = make_hw(1920, 1080, 144, 24_576, false);
        let hw_4090_4k = make_hw(3840, 2160, 144, 24_576, true);
        assert_eq!(
            hw_4090_1080.recommended_f10_target(),
            F10PictureTarget::SeriesX1080Quality2xFg
        );
        let mut c4090 = BoostConfig::for_hardware(&hw_4090_4k);
        assert!(c4090.hdr_enabled, "Windows HDR active must auto-enable Native HDR10");
        c4090.apply_preset(SmartPreset::Dlss5Neural, &hw_4090_4k);
        assert_eq!(c4090.f10_picture_target, F10PictureTarget::SeriesX4kDlss5NoFg);

        // 3. Low refresh rate panel (<= 75 Hz) disables pointless Frame Gen on Auto-Optimize & Presets:
        let hw_1440_60 = make_hw(2560, 1440, 60, 16_384, false);
        let cfg_60 = BoostConfig::for_hardware(&hw_1440_60);
        assert!(!cfg_60.hdr_enabled);
        let rec_60 = hw_1440_60.recommended_f10_target_for_console(&cfg_60, "series-x");
        assert_eq!(rec_60, F10PictureTarget::SeriesX1440NoFg);
        assert!(!rec_60.enables_larp_fg());
        assert_eq!(rec_60.expected_larp_fg_mult(&cfg_60, &hw_1440_60), None);

        let mut c60 = BoostConfig::for_hardware(&hw_1440_60);
        c60.apply_preset(SmartPreset::SeriesXBalanced, &hw_1440_60);
        assert_eq!(c60.f10_picture_target, F10PictureTarget::SeriesX1440NoFg);
        c60.apply_preset(SmartPreset::MaxFpsSeriesS, &hw_1440_60);
        assert_eq!(c60.f10_picture_target, F10PictureTarget::SeriesS1440NoFg);
        c60.apply_preset(SmartPreset::MaxVisualsRt, &hw_1440_60);
        assert_eq!(c60.f10_picture_target, F10PictureTarget::SeriesX1440NoFg);
    }

    #[test]
    fn max_rt_presets_clamp_to_max_user_display_resolution() {
        let make_hw = |w: u32, h: u32, hz: u32| {
            let mut hw = HardwareProfile {
                logical_cpus: 16,
                total_ram_mb: 32_768,
                display_w: w,
                display_h: h,
                display_hz: hz,
                ..HardwareProfile::default()
            };
            hw.update_gpu_full(DxgiGpuInfo {
                name: "NVIDIA GeForce RTX 5060 Ti".into(),
                vendor_id: 0x10DE,
                device_id: 0x2D04,
                vram_mb: 16_384,
            });
            hw
        };

        // 1080p display clamps all 2K/4K Max RT presets down to 1080p:
        let hw_1080 = make_hw(1920, 1080, 144);
        let mut c1080 = BoostConfig::for_hardware(&hw_1080);
        c1080.apply_preset(SmartPreset::MaxRtSeriesX4k, &hw_1080);
        assert_eq!(c1080.f10_picture_target, F10PictureTarget::SeriesX1080Quality2xFg);
        c1080.apply_preset(SmartPreset::MaxRtSeriesS4k, &hw_1080);
        assert_eq!(c1080.f10_picture_target, F10PictureTarget::SeriesS1080Quality2xFg);
        c1080.apply_preset(SmartPreset::MaxRtDlss5CitySafe, &hw_1080);
        assert_eq!(c1080.f10_picture_target, F10PictureTarget::SeriesX1080Quality2xFg);
        c1080.apply_preset(SmartPreset::MaxRtSeriesS2k, &hw_1080);
        assert_eq!(c1080.f10_picture_target, F10PictureTarget::SeriesS1080Quality2xFg);

        // 1440p display clamps 4K Max RT presets down to 1440p:
        let hw_1440 = make_hw(2560, 1440, 165);
        let mut c1440 = BoostConfig::for_hardware(&hw_1440);
        c1440.apply_preset(SmartPreset::MaxRtSeriesX4k, &hw_1440);
        assert_eq!(c1440.f10_picture_target, F10PictureTarget::SeriesX1440MaxRtDlss5);
        c1440.apply_preset(SmartPreset::MaxRtSeriesS4k, &hw_1440);
        assert_eq!(c1440.f10_picture_target, F10PictureTarget::SeriesS1440MaxRtDlss5);

        // 2160p display unlocks 4K Max RT while keeping 2K presets at 1440p:
        let hw_4k = make_hw(3840, 2160, 144);
        let mut c4k = BoostConfig::for_hardware(&hw_4k);
        c4k.apply_preset(SmartPreset::MaxRtSeriesX4k, &hw_4k);
        assert_eq!(c4k.f10_picture_target, F10PictureTarget::SeriesX4kMaxRtDlss5);
        c4k.apply_preset(SmartPreset::MaxRtSeriesS4k, &hw_4k);
        assert_eq!(c4k.f10_picture_target, F10PictureTarget::SeriesS4kMaxRtDlss5);
        c4k.apply_preset(SmartPreset::MaxRtDlss5CitySafe, &hw_4k);
        assert_eq!(c4k.f10_picture_target, F10PictureTarget::SeriesX1440MaxRtDlss5);
    }

    #[test]
    fn max_visuals_rt_enables_ultra_visuals_cinema_hdr_and_roundtrips() {
        let mut hw = HardwareProfile {
            logical_cpus: 12,
            total_ram_mb: 32_768,
            display_w: 2560,
            display_h: 1440,
            display_hz: 165,
            ..HardwareProfile::default()
        };
        hw.update_gpu_full(DxgiGpuInfo {
            name: "NVIDIA GeForce RTX 5060 Ti".into(),
            vendor_id: 0x10DE,
            device_id: 0x2D04,
            vram_mb: 16_384,
        });

        let mut cfg = BoostConfig::for_hardware(&hw);
        assert!(!cfg.ultra_rt_visuals);
        cfg.apply_preset(SmartPreset::MaxVisualsRt, &hw);
        assert!(cfg.ultra_rt_visuals);
        assert_eq!(cfg.picture.preset, PicturePreset::AutoDayNight);
        assert_eq!(cfg.neural_clarity, NeuralClarityMode::Off);
        assert_eq!(cfg.vodka_sharpener, VodkaSharpenerMode::Rcas);
        assert_eq!(cfg.reflex_mode, ReflexMode::Reflex1);
        assert_eq!(cfg.dlss_preset, DlssPresetMode::ModelM);
        assert!(cfg.vodka_ray_reconstruction);

        let dir = std::env::temp_dir().join(format!("m0_cfg_ultra_rt_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        cfg.save(&dir).unwrap();
        let reloaded = BoostConfig::load(&dir, &hw);
        assert!(reloaded.ultra_rt_visuals);
        assert_eq!(reloaded.picture.preset, PicturePreset::AutoDayNight);

        let mut switched = reloaded;
        switched.apply_preset(SmartPreset::SmartBalanced, &hw);
        assert!(!switched.ultra_rt_visuals);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ps5_pro_quality_preset_and_hw_helpers_roundtrip() {
        let mut hw_rx9 = HardwareProfile::default();
        hw_rx9.is_amd = true;
        hw_rx9.is_nvidia = false;
        hw_rx9.gpu_name = "AMD Radeon RX 9070 XT".into();
        hw_rx9.vram_mb = 16_304;
        assert!(hw_rx9.is_amd_rx_9000());
        assert!(!hw_rx9.is_under_12gb_vram());

        let mut hw_8g = HardwareProfile::default();
        hw_8g.is_nvidia = true;
        hw_8g.vram_mb = 8_176;
        assert!(!hw_8g.is_amd_rx_9000());
        assert!(hw_8g.is_under_12gb_vram());

        let mut cfg = BoostConfig::for_hardware(&hw_rx9);
        cfg.apply_preset(SmartPreset::Ps5ProQuality, &hw_rx9);
        assert!(cfg.ps5_pro_quality);
        assert!(!cfg.ultra_rt_visuals);
        assert_eq!(cfg.active_profile, ActiveProfile::Template(SmartPreset::Ps5ProQuality));
        assert_eq!(cfg.active_profile.to_ini_str(), "ps5_pro");

        let dir = std::env::temp_dir().join(format!("m0_cfg_ps5_pro_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        cfg.save(&dir).unwrap();
        let reloaded = BoostConfig::load(&dir, &hw_rx9);
        assert!(reloaded.ps5_pro_quality);
        assert!(!reloaded.ultra_rt_visuals);
        assert_eq!(reloaded.active_profile, ActiveProfile::Template(SmartPreset::Ps5ProQuality));

        let mut back = reloaded;
        back.apply_preset(SmartPreset::MaxVisualsRt, &hw_rx9);
        assert!(!back.ps5_pro_quality);
        assert!(back.ultra_rt_visuals);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn auto_day_night_blends_cinema_hdr_day_and_night_clarity_night() {
        assert!((PictureSettings::night_blend_factor(12, 0) - 0.0).abs() < 1e-5);
        assert!((PictureSettings::night_blend_factor(18, 30) - 0.0).abs() < 1e-5);
        assert!((PictureSettings::night_blend_factor(19, 0) - 0.5).abs() < 1e-5);
        assert!((PictureSettings::night_blend_factor(19, 30) - 1.0).abs() < 1e-5);
        assert!((PictureSettings::night_blend_factor(23, 30) - 1.0).abs() < 1e-5);
        assert!((PictureSettings::night_blend_factor(2, 0) - 1.0).abs() < 1e-5);
        assert!((PictureSettings::night_blend_factor(6, 0) - 0.5).abs() < 1e-5);
        assert!((PictureSettings::night_blend_factor(6, 30) - 0.0).abs() < 1e-5);

        let day = PictureSettings::from_preset(PicturePreset::CinemaHdr);
        let night = PictureSettings::from_preset(PicturePreset::NightClarity);
        let mut auto = PictureSettings::from_preset(PicturePreset::AutoDayNight);
        auto.split_compare = true;

        let eff_none = auto.resolve_effective(None);
        assert_eq!(eff_none.sharpen_pct, day.sharpen_pct);
        assert_eq!(eff_none.shadow_lift_pct, day.shadow_lift_pct);
        assert!(eff_none.split_compare);

        let eff_day = auto.resolve_effective(Some((14, 0)));
        assert_eq!(eff_day.sharpen_pct, day.sharpen_pct);
        assert_eq!(eff_day.gamma_pct, day.gamma_pct);
        assert_eq!(eff_day.shadow_lift_pct, day.shadow_lift_pct);

        let eff_dusk = auto.resolve_effective(Some((19, 0)));
        assert_eq!(eff_dusk.sharpen_pct, 40);
        assert_eq!(eff_dusk.brightness_pct, 4);
        assert_eq!(eff_dusk.shadow_lift_pct, 8);

        let eff_night = auto.resolve_effective(Some((23, 0)));
        assert_eq!(eff_night.sharpen_pct, night.sharpen_pct);
        assert_eq!(eff_night.gamma_pct, night.gamma_pct);
        assert_eq!(eff_night.brightness_pct, night.brightness_pct);
        assert_eq!(eff_night.shadow_lift_pct, night.shadow_lift_pct);
        assert_eq!(eff_night.vignette_pct, night.vignette_pct);
        assert!(eff_night.split_compare);

        assert_eq!(PictureSettings::auto_phase_label(None), "Auto (Day Cinema)");
        assert_eq!(PictureSettings::auto_phase_label(Some((12, 0))), "Auto • Day Cinema");
        assert_eq!(PictureSettings::auto_phase_label(Some((19, 0))), "Auto • Dusk Blend");
        assert_eq!(PictureSettings::auto_phase_label(Some((23, 0))), "Auto • Night Clarity");
        assert_eq!(PictureSettings::auto_phase_label(Some((6, 0))), "Auto • Dawn Blend");

        // next_selectable includes AutoDayNight between Off and Natural
        let p1 = PicturePreset::Off.next_selectable(1);
        assert_eq!(p1, PicturePreset::AutoDayNight);
        assert_eq!(p1.next_selectable(1), PicturePreset::Natural);

        // INI roundtrip preserves pic_preset=7 (AutoDayNight)
        let dir = std::env::temp_dir().join(format!("m0_auto_dn_ini_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let hw = HardwareProfile::default();
        let mut cfg = BoostConfig::for_hardware(&hw);
        cfg.picture.apply_preset(PicturePreset::AutoDayNight);
        cfg.save(&dir).unwrap();
        let loaded = BoostConfig::load(&dir, &hw);
        assert_eq!(loaded.picture.preset, PicturePreset::AutoDayNight);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn photoreal_overcast_preset_roundtrip_and_values() {
        let p = PictureSettings::from_preset(PicturePreset::PhotorealOvercast);
        assert_eq!(p.preset, PicturePreset::PhotorealOvercast);
        assert_eq!(p.sharpen_pct, 40);
        assert_eq!(p.clarity_pct, 55);
        assert_eq!(p.dehaze_pct, 25);
        assert_eq!(p.brightness_pct, 4);
        assert_eq!(p.contrast_pct, 16);
        assert_eq!(p.gamma_pct, 96);
        assert_eq!(p.vibrance_pct, -15);
        assert_eq!(p.saturation_pct, -28);
        assert_eq!(p.temperature_pct, -14);
        assert_eq!(p.shadow_lift_pct, -8);
        assert_eq!(p.vignette_pct, 18);
        assert!(!p.split_compare);
        assert!(!p.is_neutral());

        assert_eq!(PicturePreset::from_u8(8), PicturePreset::PhotorealOvercast);
        for alias in ["8", "photoreal", "overcast", "photorealovercast", "photoreal overcast", "reallife", "real-life"] {
            assert_eq!(PicturePreset::from_str(alias), PicturePreset::PhotorealOvercast);
        }
        assert_eq!(PicturePreset::NightClarity.next_selectable(1), PicturePreset::PhotorealOvercast);
        assert_eq!(PicturePreset::PhotorealOvercast.next_selectable(1), PicturePreset::Off);

        let dir = std::env::temp_dir().join(format!("m0_photoreal_ini_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let hw = HardwareProfile::default();
        let mut cfg = BoostConfig::for_hardware(&hw);
        cfg.picture.apply_preset(PicturePreset::PhotorealOvercast);
        cfg.save(&dir).unwrap();
        let loaded = BoostConfig::load(&dir, &hw);
        assert_eq!(loaded.picture, p);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn golden_hour_switches_ini_roundtrip_and_defaults() {
        let dir = std::env::temp_dir().join(format!("m0_gh_ini_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let hw = HardwareProfile::default();
        let mut cfg = BoostConfig::for_hardware(&hw);
        assert!(cfg.gh_rr_raw);
        assert!(cfg.gh_rr_coat);
        assert!(cfg.gh_rt_gi_ultra);
        assert!(cfg.gh_skip_aim_prefetch);
        assert!(cfg.gh_wave_folded);
        assert!(cfg.gh_d16_bias);
        assert!(cfg.gh_record_room);
        assert!(cfg.gh_native_menu);

        cfg.gh_rr_raw = false;
        cfg.gh_rr_coat = false;
        cfg.gh_rt_gi_ultra = false;
        cfg.gh_skip_aim_prefetch = false;
        cfg.gh_wave_folded = false;
        cfg.gh_d16_bias = false;
        cfg.gh_record_room = false;
        cfg.gh_native_menu = false;
        cfg.save(&dir).unwrap();

        let loaded = BoostConfig::load(&dir, &hw);
        assert!(!loaded.gh_rr_raw);
        assert!(!loaded.gh_rr_coat);
        assert!(!loaded.gh_rt_gi_ultra);
        assert!(!loaded.gh_skip_aim_prefetch);
        assert!(!loaded.gh_wave_folded);
        assert!(!loaded.gh_d16_bias);
        assert!(!loaded.gh_record_room);
        assert!(!loaded.gh_native_menu);

        let mut stock = loaded;
        stock.apply_preset(SmartPreset::StockClean, &hw);
        assert!(stock.gh_rr_raw);
        assert!(stock.gh_rr_coat);
        assert!(stock.gh_rt_gi_ultra);
        assert!(stock.gh_skip_aim_prefetch);
        assert!(stock.gh_wave_folded);
        assert!(stock.gh_d16_bias);
        assert!(stock.gh_record_room);
        assert!(stock.gh_native_menu);

        let _ = std::fs::remove_dir_all(&dir);
    }

    fn gh_hw(name: &str, vendor_id: u32, vram_mb: u32, w: u32, h: u32, cpu: &str, threads: u32, ram_mb: u64) -> HardwareProfile {
        let (gpu_vendor, gpu_arch) = classify_gpu(name, vendor_id);
        HardwareProfile {
            logical_cpus: threads,
            cpu_brand: cpu.into(),
            total_ram_mb: ram_mb,
            gpu_name: name.into(),
            gpu_vendor_id: vendor_id,
            gpu_device_id: 0,
            gpu_vendor,
            gpu_arch,
            vram_mb,
            is_nvidia: gpu_vendor == GpuVendor::Nvidia,
            is_amd: gpu_vendor == GpuVendor::Amd,
            is_intel: gpu_vendor == GpuVendor::Intel,
            is_ryzen_or_amd_cpu: cpu.to_ascii_lowercase().contains("amd") || cpu.to_ascii_lowercase().contains("ryzen"),
            is_intel_hybrid_cpu: false,
            display_w: w,
            display_h: h,
            display_hz: 144,
            windows_hdr_active: false,
            hdr_supported: false,
        }
    }

    #[test]
    fn golden_hour_preset_advisor_gpu_matrix() {
        // RTX 5090 1440p -> Max + dlss-rr
        let adv_5090_2k = golden_hour_preset_advice(&gh_hw(
            "NVIDIA GeForce RTX 5090", 0x10DE, 32_607, 2560, 1440, "AMD Ryzen 9 9950X3D", 32, 65_536,
        ));
        assert_eq!(adv_5090_2k.tier, GhPresetTier::Max);
        assert_eq!(adv_5090_2k.upscaler, "dlss-rr");
        assert!(!adv_5090_2k.limit_busy_rows);

        // RTX 5090 4K -> High (stepped down from Max)
        let adv_5090_4k = golden_hour_preset_advice(&gh_hw(
            "NVIDIA GeForce RTX 5090", 0x10DE, 32_607, 3840, 2160, "AMD Ryzen 9 9950X3D", 32, 65_536,
        ));
        assert_eq!(adv_5090_4k.tier, GhPresetTier::High);
        assert_eq!(adv_5090_4k.upscaler, "dlss-rr");
        assert_eq!(adv_5090_4k.upscaler_mode, "quality");

        // RTX 5060 Ti 16G 1440p -> High + dlss-rr
        let adv_5060ti = golden_hour_preset_advice(&gh_hw(
            "NVIDIA GeForce RTX 5060 Ti", 0x10DE, 16_311, 2560, 1440, "AMD Ryzen 7 7800X3D", 16, 32_768,
        ));
        assert_eq!(adv_5060ti.tier, GhPresetTier::High);
        assert_eq!(adv_5060ti.upscaler, "dlss-rr");

        // RTX 4060 Laptop 8G 1080p -> Light (stepped down from Balanced) + still dlss-rr!
        let adv_4060l = golden_hour_preset_advice(&gh_hw(
            "NVIDIA GeForce RTX 4060 Laptop GPU", 0x10DE, 8_188, 1920, 1080, "Intel Core i7-13700H", 20, 32_768,
        ));
        assert_eq!(adv_4060l.tier, GhPresetTier::Light);
        assert_eq!(adv_4060l.upscaler, "dlss-rr");

        // RTX 3080 10G -> High + dlss (no RR) with grain reason note
        let adv_3080 = golden_hour_preset_advice(&gh_hw(
            "NVIDIA GeForce RTX 3080", 0x10DE, 10_077, 2560, 1440, "AMD Ryzen 7 5800X3D", 16, 32_768,
        ));
        assert_eq!(adv_3080.tier, GhPresetTier::High);
        assert_eq!(adv_3080.upscaler, "dlss");
        assert!(adv_3080.reasons.iter().any(|r| r.to_ascii_lowercase().contains("grain")));

        // RX 9070 XT 16G -> High + fsr
        let adv_9070 = golden_hour_preset_advice(&gh_hw(
            "AMD Radeon RX 9070 XT", 0x1002, 16_304, 2560, 1440, "AMD Ryzen 7 9800X3D", 16, 32_768,
        ));
        assert_eq!(adv_9070.tier, GhPresetTier::High);
        assert_eq!(adv_9070.upscaler, "fsr");

        // Arc B580 12G -> Balanced + fsr
        let adv_b580 = golden_hour_preset_advice(&gh_hw(
            "Intel Arc B580 Graphics", 0x8086, 12_288, 2560, 1440, "AMD Ryzen 7 7700", 16, 32_768,
        ));
        assert_eq!(adv_b580.tier, GhPresetTier::Balanced);
        assert_eq!(adv_b580.upscaler, "fsr");

        // 6-core non-X3D (12 threads, 32GB) -> limit_busy_rows = true
        let adv_6c_std = golden_hour_preset_advice(&gh_hw(
            "NVIDIA GeForce RTX 4070", 0x10DE, 12_282, 2560, 1440, "AMD Ryzen 5 7600", 12, 32_768,
        ));
        assert!(adv_6c_std.limit_busy_rows);

        // 6-core X3D (12 threads, 32GB) -> limit_busy_rows = false
        let adv_6c_x3d = golden_hour_preset_advice(&gh_hw(
            "NVIDIA GeForce RTX 4070", 0x10DE, 12_282, 2560, 1440, "AMD Ryzen 5 7600X3D", 12, 32_768,
        ));
        assert!(!adv_6c_x3d.limit_busy_rows);
    }

    #[test]
    fn golden_hour_fit_for_tier_and_preset_coordination() {
        let hw_5090_1440 = gh_hw(
            "NVIDIA GeForce RTX 5090", 0x10DE, 32_607, 2560, 1440, "AMD Ryzen 9 9950X3D", 32, 65_536,
        );
        assert_eq!(
            golden_hour_fit_for_tier(GhPresetTier::Light, &hw_5090_1440),
            ("dlss-rr", "balanced", "off")
        );
        assert_eq!(
            golden_hour_fit_for_tier(GhPresetTier::Balanced, &hw_5090_1440),
            ("dlss-rr", "quality", "2x")
        );
        assert_eq!(
            golden_hour_fit_for_tier(GhPresetTier::High, &hw_5090_1440),
            ("dlss-rr", "quality", "2x")
        );
        assert_eq!(
            golden_hour_fit_for_tier(GhPresetTier::Max, &hw_5090_1440),
            ("dlss-rr", "ultra quality", "3x")
        );

        let hw_5090_4k = gh_hw(
            "NVIDIA GeForce RTX 5090", 0x10DE, 32_607, 3840, 2160, "AMD Ryzen 9 9950X3D", 32, 65_536,
        );
        assert_eq!(
            golden_hour_fit_for_tier(GhPresetTier::Light, &hw_5090_4k),
            ("dlss-rr", "performance", "off")
        );
        assert_eq!(
            golden_hour_fit_for_tier(GhPresetTier::Max, &hw_5090_4k),
            ("dlss-rr", "quality", "3x")
        );

        let hw_5060ti = gh_hw(
            "NVIDIA GeForce RTX 5060 Ti", 0x10DE, 16_311, 2560, 1440, "AMD Ryzen 7 7800X3D", 16, 32_768,
        );
        let hw_3080 = gh_hw(
            "NVIDIA GeForce RTX 3080", 0x10DE, 10_077, 2560, 1440, "AMD Ryzen 7 5800X3D", 16, 32_768,
        );
        let hw_6c_16g = gh_hw(
            "NVIDIA GeForce RTX 4060", 0x10DE, 8_188, 1920, 1080, "AMD Ryzen 5 7600", 12, 16_384,
        );
        assert_eq!(
            golden_hour_fit_for_tier(GhPresetTier::High, &hw_3080),
            ("dlss", "quality", "2x")
        );

        // SmartBalanced (Auto-Tune) coordinates with advisor tier
        let mut c = BoostConfig::for_hardware(&hw_5090_1440);
        c.apply_preset(SmartPreset::SmartBalanced, &hw_5090_1440);
        assert!(c.gh_rt_gi_ultra);
        assert!(c.gh_rr_raw);
        assert!(c.gh_rr_coat);
        assert!(c.vodka_ray_reconstruction);
        assert_eq!(c.vodka_crowd_density_pct, 100);

        c.apply_preset(SmartPreset::SmartBalanced, &hw_5060ti);
        assert!(!c.gh_rt_gi_ultra);
        assert!(c.gh_rr_raw);
        assert!(c.vodka_ray_reconstruction);

        c.apply_preset(SmartPreset::SmartBalanced, &hw_3080);
        assert!(!c.gh_rt_gi_ultra);
        assert!(c.gh_rr_raw);
        assert!(!c.vodka_ray_reconstruction);

        c.apply_preset(SmartPreset::SmartBalanced, &hw_6c_16g);
        assert!(!c.gh_rt_gi_ultra);
        assert!(!c.gh_rr_raw);
        assert!(c.vodka_ray_reconstruction);
        assert_eq!(c.vodka_crowd_density_pct, 75);
        assert_eq!(c.vodka_traffic_density_pct, 75);

        // MaxFpsSeriesS / LowVramSafe disable RR & use 75% draw scale for genuine raw FPS;
        // SeriesXBalanced keeps GI Ultra & RR Raw OFF with 85% draw scale.
        for preset in [SmartPreset::MaxFpsSeriesS, SmartPreset::LowVramSafe] {
            c.apply_preset(preset, &hw_5090_1440);
            assert!(!c.gh_rt_gi_ultra);
            assert!(!c.gh_rr_raw);
            assert!(c.gh_rr_coat);
            assert!(!c.vodka_ray_reconstruction);
            assert_eq!(c.vodka_draw_scale_pct, 75);
            assert!(c.gh_skip_aim_prefetch && c.gh_wave_folded && c.gh_d16_bias && c.gh_record_room);

            c.apply_preset(preset, &hw_3080);
            assert!(!c.vodka_ray_reconstruction);
        }
        c.apply_preset(SmartPreset::SeriesXBalanced, &hw_5090_1440);
        assert!(!c.gh_rt_gi_ultra);
        assert!(!c.gh_rr_raw);
        assert!(c.gh_rr_coat);
        assert!(c.vodka_ray_reconstruction);
        assert_eq!(c.vodka_draw_scale_pct, 85);
        c.apply_preset(SmartPreset::SeriesXBalanced, &hw_3080);
        assert!(!c.vodka_ray_reconstruction);
        c.apply_preset(SmartPreset::SeriesXBalanced, &hw_6c_16g);
        assert_eq!(c.vodka_crowd_density_pct, 75);
        assert_eq!(c.vodka_traffic_density_pct, 75);

        // MaxVisualsRt / Ps5ProQuality enable raw RR + coat, gate GI Ultra on >= 14.5 GB VRAM
        for preset in [SmartPreset::MaxVisualsRt, SmartPreset::Ps5ProQuality] {
            c.apply_preset(preset, &hw_5060ti);
            assert!(c.gh_rr_raw && c.gh_rr_coat && c.gh_rt_gi_ultra);
            assert!(c.vodka_ray_reconstruction);
            assert_eq!(c.dlss_preset, DlssPresetMode::ModelM);

            c.apply_preset(preset, &hw_3080);
            assert!(c.gh_rr_raw && c.gh_rr_coat);
            assert!(!c.gh_rt_gi_ultra);
            assert!(c.vodka_ray_reconstruction);
            assert_eq!(c.dlss_preset, DlssPresetMode::ModelK, "RTX 20/30 must use fast Model K");
        }

        // RTX 20/30 MaxFpsSeriesS must also stay on Model K, and 1440p <= 75 Hz disables FG.
        let mut hw_3080_60hz = hw_3080.clone();
        hw_3080_60hz.vram_mb = 12_288;
        hw_3080_60hz.display_hz = 60;
        c.apply_preset(SmartPreset::MaxFpsSeriesS, &hw_3080_60hz);
        assert_eq!(c.dlss_preset, DlssPresetMode::ModelK);
        assert_eq!(c.f10_picture_target, F10PictureTarget::SeriesS1440NoFg);
        assert_eq!(c.vodka_crowd_density_pct, 75);
        assert_eq!(c.vodka_traffic_density_pct, 75);
    }

    #[test]
    fn dlss5_neural_opt_out_persists_and_survives_max_visuals_preset() {
        let mut hw = HardwareProfile::default();
        hw.is_nvidia = true;
        hw.is_amd = false;
        hw.vram_mb = 16_384;
        hw.display_w = 2560;
        hw.display_h = 1440;
        hw.display_hz = 240;

        let mut cfg = BoostConfig::for_hardware(&hw);
        cfg.dlss5_neural_opt_out = true;
        cfg.apply_preset(SmartPreset::MaxVisualsRt, &hw);
        assert!(cfg.ultra_rt_visuals);
        assert!(cfg.dlss5_neural_opt_out);

        let tmp = std::env::temp_dir().join(format!("m0_dlss5_optout_cfg_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        cfg.save(&tmp).unwrap();
        let reloaded = BoostConfig::load(&tmp, &hw);
        assert!(reloaded.dlss5_neural_opt_out);
        let _ = std::fs::remove_dir_all(&tmp);

        // Explicitly picking the Dlss5Neural preset clears the opt-out flag.
        let mut c2 = reloaded;
        c2.apply_preset(SmartPreset::Dlss5Neural, &hw);
        assert!(c2.dlss5_enabled);
        assert!(!c2.dlss5_neural_opt_out);
    }
}
