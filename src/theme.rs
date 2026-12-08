//! Centralized **"Vice Glass"** Design System tokens shared across both the
//! M0 Mod Menu In-Game Overlay (`m0-mod-menu`) and Desktop Setup Launcher (`m0-setup`).
//!
//! Designed for zero HDR10 glare, crisp high-DPI readability, and cohesive dark glassmorphism.

use crate::config::{Rgba, ThemeId};

// ---------------------------------------------------------------------------
// Core Vice Glass Palette Tokens
// ---------------------------------------------------------------------------

/// Base Glass backing (`#090B10`) — 86% opacity for HDR10-safe translucent overlay panels.
pub const BASE_GLASS_OVERLAY: Rgba = Rgba::new(9, 11, 16, 220);
/// Slightly deeper frosted strip (`#07090E`) for footer/status bars.
pub const BASE_GLASS_DEEP: Rgba = Rgba::new(7, 9, 14, 234);
/// Opaque Base Glass (`#090B10`) for desktop window backing.
pub const BASE_GLASS_SOLID: Rgba = Rgba::new(9, 11, 16, 255);
/// Sidebar rail surface (`#0C0F17`).
pub const SIDEBAR_BG: Rgba = Rgba::new(12, 15, 23, 255);

/// Elevated Surface / Cards (`#121622`) with crisp subtle border.
pub const SURFACE_CARD: Rgba = Rgba::new(18, 22, 34, 255);
/// Translucent Elevated Surface (`#121622` at 88%) for overlay inspector & sub-cards.
pub const SURFACE_CARD_GLASS: Rgba = Rgba::new(18, 22, 34, 224);
/// Recessed input / pill well (`#0D111B`).
pub const SURFACE_WELL: Rgba = Rgba::new(13, 17, 27, 255);
/// Recessed keycap surface (`#161B29`).
pub const SURFACE_KEYCAP: Rgba = Rgba::new(22, 27, 41, 238);
/// Activity terminal surface (`#06080D`).
pub const TERMINAL_BG: Rgba = Rgba::new(6, 8, 13, 255);

/// Subtle `1px` glass border (`rgba(255, 255, 255, 0.08)`).
pub const BORDER_SUBTLE: Rgba = Rgba::new(255, 255, 255, 21);
/// Medium glass divider / pill border (`rgba(255, 255, 255, 0.13)`).
pub const BORDER_MEDIUM: Rgba = Rgba::new(255, 255, 255, 34);
/// Hover border highlight (`rgba(0, 240, 255, 0.34)`).
pub const BORDER_HOVER_CYAN: Rgba = Rgba::new(0, 240, 255, 88);

/// Signature 3-stop Accent Gradient: Cyan `#00F0FF` -> Violet `#A855F7` -> Magenta `#FF2E93`.
pub const ACCENT_CYAN: Rgba = Rgba::new(0, 240, 255, 255);
pub const ACCENT_VIOLET: Rgba = Rgba::new(168, 85, 247, 255);
pub const ACCENT_MAGENTA: Rgba = Rgba::new(255, 46, 147, 255);

/// Soft active row selection glass tint (`rgba(0, 240, 255, 0.12)`).
pub const ROW_ACTIVE_TINT: Rgba = Rgba::new(0, 240, 255, 31);
/// Subtle alternating row tint (`rgba(255, 255, 255, 0.025)`).
pub const ROW_ALT_TINT: Rgba = Rgba::new(255, 255, 255, 7);

/// Semantic Status Colors.
pub const SEMANTIC_SUCCESS: Rgba = Rgba::new(16, 185, 129, 255); // #10B981
pub const SEMANTIC_WARNING: Rgba = Rgba::new(245, 158, 11, 255); // #F59E0B
pub const SEMANTIC_DANGER: Rgba = Rgba::new(239, 68, 68, 255); // #EF4444

/// Typography Hierarchy Colors.
pub const TEXT_PRIMARY: Rgba = Rgba::new(241, 245, 249, 255); // #F1F5F9
pub const TEXT_SECONDARY: Rgba = Rgba::new(203, 213, 225, 245); // #CBD5E1
pub const TEXT_MUTED: Rgba = Rgba::new(142, 154, 176, 255); // #8E9AB0

/// Control Track Colors.
pub const TOGGLE_OFF_TRACK: Rgba = Rgba::new(35, 41, 56, 255); // #232938
pub const SLIDER_TRACK_BG: Rgba = Rgba::new(35, 41, 56, 225);

// ---------------------------------------------------------------------------
// Geometry & 8px Spacing Grid Tokens
// ---------------------------------------------------------------------------

pub const RADIUS_PANEL: i32 = 12;
pub const RADIUS_CARD: i32 = 10;
pub const RADIUS_CONTROL: i32 = 8;
pub const RADIUS_PILL: i32 = 999;

pub const SPACE_1: i32 = 8;
pub const SPACE_2: i32 = 12;
pub const SPACE_3: i32 = 16;
pub const SPACE_4: i32 = 20;

// ---------------------------------------------------------------------------
// Theme-Derived Vice Glass Palette
// ---------------------------------------------------------------------------

/// Extended Vice Glass tokens resolved for any user-selected `ThemeId`.
#[derive(Clone, Copy, Debug)]
pub struct ViceGlassTheme {
    pub glass_bg: Rgba,
    pub card_bg: Rgba,
    pub footer_bg: Rgba,
    pub border: Rgba,
    pub grad_left: Rgba,
    pub grad_mid: Rgba,
    pub grad_right: Rgba,
    pub accent: Rgba,
    pub row_active_bg: Rgba,
    pub row_active_border: Rgba,
    pub toggle_on: Rgba,
}

impl ViceGlassTheme {
    pub fn for_theme(id: ThemeId) -> Self {
        match id {
            ThemeId::M0Neon => Self {
                glass_bg: BASE_GLASS_OVERLAY,
                card_bg: Rgba::new(12, 15, 24, 224),
                footer_bg: BASE_GLASS_DEEP,
                border: BORDER_SUBTLE,
                grad_left: ACCENT_CYAN,
                grad_mid: ACCENT_VIOLET,
                grad_right: ACCENT_MAGENTA,
                accent: ACCENT_CYAN,
                row_active_bg: ROW_ACTIVE_TINT,
                row_active_border: Rgba::new(0, 240, 255, 72),
                toggle_on: SEMANTIC_SUCCESS,
            },
            ThemeId::CyanCyber => Self {
                glass_bg: Rgba::new(8, 12, 17, 220),
                card_bg: Rgba::new(11, 17, 25, 224),
                footer_bg: Rgba::new(6, 10, 15, 234),
                border: BORDER_SUBTLE,
                grad_left: Rgba::new(0, 198, 255, 255),
                grad_mid: Rgba::new(0, 240, 255, 255),
                grad_right: Rgba::new(20, 226, 206, 255),
                accent: Rgba::new(36, 232, 255, 255),
                row_active_bg: Rgba::new(36, 232, 255, 31),
                row_active_border: Rgba::new(36, 232, 255, 72),
                toggle_on: Rgba::new(20, 226, 206, 255),
            },
            ThemeId::ViceMagenta => Self {
                glass_bg: Rgba::new(13, 9, 17, 222),
                card_bg: Rgba::new(19, 13, 25, 226),
                footer_bg: Rgba::new(10, 7, 14, 234),
                border: BORDER_SUBTLE,
                grad_left: ACCENT_MAGENTA,
                grad_mid: ACCENT_VIOLET,
                grad_right: ACCENT_CYAN,
                accent: Rgba::new(255, 72, 168, 255),
                row_active_bg: Rgba::new(255, 46, 147, 32),
                row_active_border: Rgba::new(255, 72, 168, 76),
                toggle_on: Rgba::new(255, 72, 168, 255),
            },
            ThemeId::MidnightViolet => Self {
                glass_bg: Rgba::new(10, 9, 18, 222),
                card_bg: Rgba::new(15, 13, 26, 226),
                footer_bg: Rgba::new(8, 7, 15, 234),
                border: BORDER_SUBTLE,
                grad_left: Rgba::new(99, 102, 241, 255),
                grad_mid: ACCENT_VIOLET,
                grad_right: ACCENT_MAGENTA,
                accent: Rgba::new(178, 128, 255, 255),
                row_active_bg: Rgba::new(168, 85, 247, 34),
                row_active_border: Rgba::new(178, 128, 255, 78),
                toggle_on: ACCENT_VIOLET,
            },
            ThemeId::EmeraldStealth => Self {
                glass_bg: Rgba::new(8, 13, 12, 222),
                card_bg: Rgba::new(12, 20, 18, 226),
                footer_bg: Rgba::new(6, 10, 9, 234),
                border: BORDER_SUBTLE,
                grad_left: SEMANTIC_SUCCESS,
                grad_mid: Rgba::new(45, 212, 191, 255),
                grad_right: ACCENT_CYAN,
                accent: Rgba::new(52, 236, 168, 255),
                row_active_bg: Rgba::new(16, 185, 129, 32),
                row_active_border: Rgba::new(52, 236, 168, 76),
                toggle_on: SEMANTIC_SUCCESS,
            },
        }
    }
}

// ---------------------------------------------------------------------------
// Color Utilities
// ---------------------------------------------------------------------------

#[inline]
pub fn with_alpha(c: Rgba, a: u8) -> Rgba {
    Rgba::new(c.r, c.g, c.b, a)
}

#[inline]
pub fn scale_alpha(c: Rgba, factor: f32) -> Rgba {
    let a = (f32::from(c.a) * factor.clamp(0.0, 1.0)).round() as u8;
    Rgba::new(c.r, c.g, c.b, a)
}

#[inline]
pub fn lerp_rgba(a: Rgba, b: Rgba, t: f32) -> Rgba {
    let k = t.clamp(0.0, 1.0);
    let r = (f32::from(a.r) + (f32::from(b.r) - f32::from(a.r)) * k).round() as u8;
    let g = (f32::from(a.g) + (f32::from(b.g) - f32::from(a.g)) * k).round() as u8;
    let bl = (f32::from(a.b) + (f32::from(b.b) - f32::from(a.b)) * k).round() as u8;
    let al = (f32::from(a.a) + (f32::from(b.a) - f32::from(a.a)) * k).round() as u8;
    Rgba::new(r, g, bl, al)
}

/// Evaluates a smooth 3-stop gradient (`c0` at `0.0`, `c1` at `0.5`, `c2` at `1.0`).
#[inline]
pub fn gradient_3(c0: Rgba, c1: Rgba, c2: Rgba, t: f32) -> Rgba {
    let k = t.clamp(0.0, 1.0);
    if k <= 0.5 {
        lerp_rgba(c0, c1, k * 2.0)
    } else {
        lerp_rgba(c1, c2, (k - 0.5) * 2.0)
    }
}

/// Evaluates the signature Vice Glass gradient (`#00F0FF` -> `#A855F7` -> `#FF2E93`).
#[inline]
pub fn vice_accent_gradient(t: f32, alpha: u8) -> Rgba {
    with_alpha(gradient_3(ACCENT_CYAN, ACCENT_VIOLET, ACCENT_MAGENTA, t), alpha)
}

/// Converts an `Rgba` to Win32 `COLORREF` (`0x00BBGGRR`).
#[inline]
pub const fn to_colorref(c: Rgba) -> u32 {
    ((c.b as u32) << 16) | ((c.g as u32) << 8) | (c.r as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vice_glass_tokens_and_gradient_endpoints() {
        assert_eq!(vice_accent_gradient(0.0, 255).r, 0);
        assert_eq!(vice_accent_gradient(0.0, 255).g, 240);
        assert_eq!(vice_accent_gradient(0.0, 255).b, 255);
        assert_eq!(vice_accent_gradient(0.5, 255).r, 168);
        assert_eq!(vice_accent_gradient(0.5, 255).g, 85);
        assert_eq!(vice_accent_gradient(0.5, 255).b, 247);
        assert_eq!(vice_accent_gradient(1.0, 255).r, 255);
        assert_eq!(vice_accent_gradient(1.0, 255).g, 46);
        assert_eq!(vice_accent_gradient(1.0, 255).b, 147);

        // Verify 8px spacing grid & radii tokens.
        assert_eq!(RADIUS_PANEL, 12);
        assert_eq!(RADIUS_CARD, 10);
        assert_eq!(RADIUS_CONTROL, 8);
        assert_eq!(RADIUS_PILL, 999);
        assert_eq!(SPACE_1, 8);
        assert_eq!(to_colorref(ACCENT_CYAN), 0x00FF_F000);
    }
}
