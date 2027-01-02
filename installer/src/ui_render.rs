//! Double-buffered 32-bit BGRA multi-theme renderer (`Obsidian Blue`, `Monster Plush`, `Vice Glass`)
//! for `M0-Mod-Menu-Larp.exe`, `M0-Vodka-Booster.exe`, and `M0-Trainer-Only.exe`.

use std::collections::HashMap;
use std::sync::OnceLock;

use m0_mod_menu::config::{Rgba, vk_display_name};
use m0_mod_menu::theme::{self, lerp_rgba, scale_alpha, with_alpha};
use m0_mod_menu::ui_widgets::{CanvasBuf, blend_premul};
use m0_mod_menu::updater::UpdateState;

use crate::i18n_setup::{self, tr};
use crate::ui_state::{
    AppEdition, BASE_H, BASE_W, CONTENT_X, CONTENT_W, DRAWER_MAX_H, HitId, LauncherState,
    LauncherTheme, LogSeverity, NavTab, PATH_EDIT_H, PATH_EDIT_W, PATH_EDIT_X, PATH_EDIT_Y,
    SIDEBAR_W, TOPBAR_H, UiRect,
};

const M0_LOGO_RAW: &[u8] = include_bytes!("../../assets/m0_logo_128x68.bin");
const M0_LOGO_SRC_W: usize = 128;
const M0_LOGO_SRC_H: usize = 68;
const DISCORD_LOGO_RAW: &[u8] = include_bytes!("../assets/discord_logo_48.bin");
const BMAC_LOGO_RAW: &[u8] = include_bytes!("../assets/bmac_logo_48.bin");
const BRAND_ICON_SRC: usize = 48;
const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Returns the native Win32 `EDIT` background well color matching `theme`.
pub const fn theme_well_color(theme: LauncherTheme) -> Rgba {
    match theme {
        LauncherTheme::ObsidianBlue => Rgba::new(11, 15, 23, 255),
        LauncherTheme::MonsterPlush => Rgba::new(20, 12, 34, 255),
        LauncherTheme::ViceGlass => Rgba::new(10, 14, 24, 255),
        LauncherTheme::CyberViolet => Rgba::new(7, 6, 12, 255),
    }
}

#[derive(Clone, Copy)]
struct ThemePalette {
    bg: Rgba,
    bg_bottom: Rgba,
    sidebar_bg: Rgba,
    sidebar_bg_bottom: Rgba,
    topbar_bg: Rgba,
    card_bg: Rgba,
    card_alt: Rgba,
    folder_card_bg: Rgba,
    well_bg: Rgba,
    border: Rgba,
    border_strong: Rgba,
    accent: Rgba,
    accent_2: Rgba,
    accent_3: Rgba,
    cta_left: Rgba,
    cta_mid: Rgba,
    cta_right: Rgba,
    success: Rgba,
    warning: Rgba,
    danger: Rgba,
    text_primary: Rgba,
    text_secondary: Rgba,
    text_muted: Rgba,
    stat_gpu_bg: Rgba,
    stat_cpu_bg: Rgba,
    stat_disp_bg: Rgba,
    stat_status_bg: Rgba,
    is_plush: bool,
    is_cyber_violet: bool,
}

impl ThemePalette {
    fn for_theme(theme: LauncherTheme) -> Self {
        match theme {
            LauncherTheme::ObsidianBlue => Self {
                bg: Rgba::new(12, 16, 24, 255),
                bg_bottom: Rgba::new(12, 16, 24, 255),
                sidebar_bg: Rgba::new(15, 20, 30, 255),
                sidebar_bg_bottom: Rgba::new(15, 20, 30, 255),
                topbar_bg: Rgba::new(12, 17, 26, 255),
                card_bg: Rgba::new(19, 26, 38, 255),
                card_alt: Rgba::new(24, 33, 48, 255),
                folder_card_bg: Rgba::new(19, 26, 38, 255),
                well_bg: theme_well_color(LauncherTheme::ObsidianBlue),
                border: Rgba::new(46, 62, 86, 180),
                border_strong: Rgba::new(56, 189, 248, 170),
                accent: Rgba::new(34, 158, 245, 255),
                accent_2: Rgba::new(56, 189, 248, 255),
                accent_3: Rgba::new(16, 185, 129, 255),
                cta_left: Rgba::new(22, 118, 210, 255),
                cta_mid: Rgba::new(29, 134, 232, 255),
                cta_right: Rgba::new(34, 152, 245, 255),
                success: Rgba::new(16, 185, 129, 255),
                warning: Rgba::new(245, 158, 11, 255),
                danger: Rgba::new(239, 68, 68, 255),
                text_primary: Rgba::new(241, 246, 255, 255),
                text_secondary: Rgba::new(186, 198, 218, 255),
                text_muted: Rgba::new(118, 134, 160, 255),
                stat_gpu_bg: Rgba::new(19, 26, 38, 255),
                stat_cpu_bg: Rgba::new(19, 26, 38, 255),
                stat_disp_bg: Rgba::new(19, 26, 38, 255),
                stat_status_bg: Rgba::new(14, 42, 42, 255),
                is_plush: false,
                is_cyber_violet: false,
            },
            LauncherTheme::MonsterPlush => Self {
                // Deep midnight velvet navy canvas + rich velvet plum sidebar & topbar
                bg: Rgba::new(16, 31, 62, 255),
                bg_bottom: Rgba::new(9, 19, 40, 255),
                sidebar_bg: Rgba::new(46, 20, 66, 255),
                sidebar_bg_bottom: Rgba::new(32, 14, 48, 255),
                topbar_bg: Rgba::new(52, 24, 74, 255),
                // Deep midnight navy plush cards for Performance Preset / Direct Launch / subtabs
                card_bg: Rgba::new(18, 36, 70, 255),
                card_alt: Rgba::new(28, 50, 92, 255),
                // Plush velvet purple for the fur-trimmed Folder Location card
                folder_card_bg: Rgba::new(56, 28, 82, 255),
                well_bg: theme_well_color(LauncherTheme::MonsterPlush),
                border: Rgba::new(66, 98, 148, 185),
                border_strong: Rgba::new(110, 174, 255, 215),
                accent: Rgba::new(42, 118, 238, 255),
                accent_2: Rgba::new(92, 188, 255, 255),
                accent_3: Rgba::new(168, 92, 224, 255),
                cta_left: Rgba::new(24, 72, 164, 255),
                cta_mid: Rgba::new(34, 92, 196, 255),
                cta_right: Rgba::new(22, 64, 152, 255),
                success: Rgba::new(72, 218, 138, 255),
                warning: Rgba::new(251, 191, 36, 255),
                danger: Rgba::new(248, 113, 113, 255),
                text_primary: Rgba::new(244, 247, 255, 255),
                text_secondary: Rgba::new(196, 208, 232, 255),
                text_muted: Rgba::new(138, 156, 188, 255),
                // 4 jewel-toned plush stat pillows (Orchid Purple, Olive Green, Deep Plum, Royal Blue)
                stat_gpu_bg: Rgba::new(108, 58, 148, 255),
                stat_cpu_bg: Rgba::new(76, 122, 64, 255),
                stat_disp_bg: Rgba::new(74, 44, 104, 255),
                stat_status_bg: Rgba::new(30, 84, 168, 255),
                is_plush: true,
                is_cyber_violet: false,
            },
            LauncherTheme::ViceGlass => Self {
                bg: theme::BASE_GLASS_SOLID,
                bg_bottom: theme::BASE_GLASS_SOLID,
                sidebar_bg: theme::SIDEBAR_BG,
                sidebar_bg_bottom: theme::SIDEBAR_BG,
                topbar_bg: Rgba::new(11, 14, 22, 255),
                card_bg: theme::SURFACE_CARD,
                card_alt: Rgba::new(24, 30, 46, 255),
                folder_card_bg: theme::SURFACE_CARD,
                well_bg: theme_well_color(LauncherTheme::ViceGlass),
                border: theme::BORDER_MEDIUM,
                border_strong: theme::ACCENT_CYAN,
                accent: theme::ACCENT_CYAN,
                accent_2: theme::ACCENT_VIOLET,
                accent_3: theme::ACCENT_MAGENTA,
                cta_left: theme::ACCENT_CYAN,
                cta_mid: theme::ACCENT_VIOLET,
                cta_right: theme::ACCENT_MAGENTA,
                success: theme::SEMANTIC_SUCCESS,
                warning: theme::SEMANTIC_WARNING,
                danger: theme::SEMANTIC_DANGER,
                text_primary: theme::TEXT_PRIMARY,
                text_secondary: theme::TEXT_SECONDARY,
                text_muted: theme::TEXT_MUTED,
                stat_gpu_bg: theme::SURFACE_WELL,
                stat_cpu_bg: theme::SURFACE_WELL,
                stat_disp_bg: theme::SURFACE_WELL,
                stat_status_bg: Rgba::new(12, 34, 36, 255),
                is_plush: false,
                is_cyber_violet: false,
            },
            LauncherTheme::CyberViolet => Self {
                // Cyber Violet Obsidian Glass (M0 Neural Aurora Dashboard)
                bg: Rgba::new(7, 6, 12, 255),
                bg_bottom: Rgba::new(11, 8, 20, 255),
                sidebar_bg: Rgba::new(10, 9, 16, 255),
                sidebar_bg_bottom: Rgba::new(7, 6, 11, 255),
                topbar_bg: Rgba::new(9, 8, 15, 255),
                card_bg: Rgba::new(17, 15, 27, 255),
                card_alt: Rgba::new(26, 21, 42, 255),
                folder_card_bg: Rgba::new(16, 14, 25, 255),
                well_bg: theme_well_color(LauncherTheme::CyberViolet),
                border: Rgba::new(50, 40, 78, 195),
                border_strong: Rgba::new(172, 102, 255, 240),
                accent: Rgba::new(139, 70, 255, 255),
                accent_2: Rgba::new(178, 122, 255, 255),
                accent_3: Rgba::new(212, 136, 255, 255),
                cta_left: Rgba::new(128, 62, 242, 255),
                cta_mid: Rgba::new(108, 42, 218, 255),
                cta_right: Rgba::new(56, 20, 118, 255),
                success: Rgba::new(74, 222, 128, 255),
                warning: Rgba::new(250, 204, 21, 255),
                danger: Rgba::new(248, 113, 113, 255),
                text_primary: Rgba::new(246, 244, 255, 255),
                text_secondary: Rgba::new(188, 182, 212, 255),
                text_muted: Rgba::new(124, 118, 150, 255),
                stat_gpu_bg: Rgba::new(17, 15, 27, 255),
                stat_cpu_bg: Rgba::new(17, 15, 27, 255),
                stat_disp_bg: Rgba::new(17, 15, 27, 255),
                stat_status_bg: Rgba::new(15, 16, 25, 255),
                is_plush: false,
                is_cyber_violet: true,
            },
        }
    }
}

fn resample_rgba_buf(raw: &[u8], sw: usize, sh: usize, dw: usize, dh: usize) -> Vec<u32> {
    let src: Vec<u32> = raw
        .chunks_exact(4)
        .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect();
    if dw == sw && dh == sh {
        return src;
    }
    let mut out = vec![0u32; dw * dh];
    for dy in 0..dh {
        let fy = (dy as f32 + 0.5) * (sh as f32 / dh as f32) - 0.5;
        let y0 = (fy.floor() as isize).clamp(0, sh as isize - 1) as usize;
        let y1 = (y0 + 1).min(sh - 1);
        let ty = (fy - y0 as f32).clamp(0.0, 1.0);
        for dx in 0..dw {
            let fx = (dx as f32 + 0.5) * (sw as f32 / dw as f32) - 0.5;
            let x0 = (fx.floor() as isize).clamp(0, sw as isize - 1) as usize;
            let x1 = (x0 + 1).min(sw - 1);
            let tx = (fx - x0 as f32).clamp(0.0, 1.0);
            let p00 = src[y0 * sw + x0];
            let p10 = src[y0 * sw + x1];
            let p01 = src[y1 * sw + x0];
            let p11 = src[y1 * sw + x1];
            let bilerp = |shift: u32| -> u32 {
                let c00 = ((p00 >> shift) & 0xFF) as f32;
                let c10 = ((p10 >> shift) & 0xFF) as f32;
                let c01 = ((p01 >> shift) & 0xFF) as f32;
                let c11 = ((p11 >> shift) & 0xFF) as f32;
                let top = c00 + (c10 - c00) * tx;
                let bot = c01 + (c11 - c01) * tx;
                (top + (bot - top) * ty).round().clamp(0.0, 255.0) as u32
            };
            out[dy * dw + dx] =
                (bilerp(24) << 24) | (bilerp(16) << 16) | (bilerp(8) << 8) | bilerp(0);
        }
    }
    out
}

fn resample_badge(dw: usize, dh: usize) -> Vec<u32> {
    resample_rgba_buf(M0_LOGO_RAW, M0_LOGO_SRC_W, M0_LOGO_SRC_H, dw, dh)
}

fn m0_logo_pixels_sidebar() -> &'static [u32] {
    static PIXELS: OnceLock<Vec<u32>> = OnceLock::new();
    PIXELS.get_or_init(|| resample_badge(88, 46))
}

fn m0_logo_pixels_watermark() -> &'static [u32] {
    static PIXELS: OnceLock<Vec<u32>> = OnceLock::new();
    PIXELS.get_or_init(|| resample_badge(M0_LOGO_SRC_W, M0_LOGO_SRC_H))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum FontRole {
    Title,
    UiBold,
    UiMed,
    UiReg,
    MonoBold,
    MonoReg,
}

#[derive(Clone)]
struct CachedText {
    w: usize,
    h: usize,
    /// Per-pixel ClearType RGB subpixel coverage `[r, g, b]` in `0..=255`.
    rgb_cov: Vec<[u8; 3]>,
}

const SCRATCH_W: usize = 2048;
const SCRATCH_H: usize = 128;

/// Dark-mode gamma-boost LUT for ClearType subpixel coverage so thin text stems
/// stay crisp, solid, and bright against dark glass cards without muddiness.
#[cfg(windows)]
#[inline(always)]
fn ct_boost(v: u8) -> u8 {
    static LUT: OnceLock<[u8; 256]> = OnceLock::new();
    let lut = LUT.get_or_init(|| {
        let mut t = [0u8; 256];
        for (i, slot) in t.iter_mut().enumerate() {
            if i == 0 {
                *slot = 0;
            } else if i == 255 {
                *slot = 255;
            } else {
                let f = i as f32 / 255.0;
                *slot = (f.powf(0.78) * 255.0).round().clamp(0.0, 255.0) as u8;
            }
        }
        t
    });
    lut[usize::from(v)]
}

#[cfg(windows)]
#[inline(always)]
fn blend_cleartype_rgb(dst: u32, color: Rgba, cr: u8, cg: u8, cb: u8) -> u32 {
    if cr == 0 && cg == 0 && cb == 0 {
        return dst;
    }
    let ca = u32::from(color.a);
    let ar = (u32::from(cr) * ca + 127) / 255;
    let ag = (u32::from(cg) * ca + 127) / 255;
    let ab = (u32::from(cb) * ca + 127) / 255;
    let dr = (dst >> 16) & 0xFF;
    let dg = (dst >> 8) & 0xFF;
    let db = dst & 0xFF;
    let da = (dst >> 24) & 0xFF;
    let or = ((u32::from(color.r) * ar + dr * (255 - ar) + 127) / 255).min(255);
    let og = ((u32::from(color.g) * ag + dg * (255 - ag) + 127) / 255).min(255);
    let ob = ((u32::from(color.b) * ab + db * (255 - ab) + 127) / 255).min(255);
    let max_a = ar.max(ag).max(ab);
    let oa = (da + (max_a * (255 - da) + 127) / 255).min(255);
    (oa << 24) | (or << 16) | (og << 8) | ob
}

fn contains_cjk(s: &str) -> bool {
    s.chars().any(|ch| {
        matches!(
            ch as u32,
            0x2E80..=0x9FFF | 0xF900..=0xFAFF | 0xFE30..=0xFE4F | 0xFF00..=0xFFEF
        )
    })
}

#[cfg(windows)]
struct TextCache {
    hdc: windows::Win32::Graphics::Gdi::HDC,
    hbmp: windows::Win32::Graphics::Gdi::HBITMAP,
    orig_bmp: windows::Win32::Graphics::Gdi::HGDIOBJ,
    orig_font: Option<windows::Win32::Graphics::Gdi::HGDIOBJ>,
    bits: *mut u32,
    fonts: HashMap<(FontRole, i32, bool), windows::Win32::Graphics::Gdi::HFONT>,
    glyphs: HashMap<(FontRole, i32, String), CachedText>,
    widths: HashMap<(FontRole, i32, String), usize>,
}

#[cfg(windows)]
impl Drop for TextCache {
    fn drop(&mut self) {
        use windows::Win32::Graphics::Gdi::{DeleteDC, DeleteObject, SelectObject};
        unsafe {
            if let Some(f) = self.orig_font {
                let _ = SelectObject(self.hdc, f);
            }
            if !self.orig_bmp.is_invalid() {
                let _ = SelectObject(self.hdc, self.orig_bmp);
            }
            for (_, f) in self.fonts.drain() {
                let _ = DeleteObject(f.into());
            }
            if !self.hbmp.is_invalid() {
                let _ = DeleteObject(self.hbmp.into());
            }
            if !self.hdc.is_invalid() {
                let _ = DeleteDC(self.hdc);
            }
        }
    }
}

#[cfg(windows)]
impl TextCache {
    fn new() -> Option<Self> {
        use windows::Win32::Foundation::COLORREF;
        use windows::Win32::Graphics::Gdi::{
            BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection,
            DIB_RGB_COLORS, DeleteDC, DeleteObject, OPAQUE, SelectObject, SetBkColor, SetBkMode,
        };
        unsafe {
            let hdc = CreateCompatibleDC(None);
            if hdc.is_invalid() {
                return None;
            }
            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: SCRATCH_W as i32,
                    biHeight: -(SCRATCH_H as i32),
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
            let Ok(hbmp) = CreateDIBSection(Some(hdc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0)
            else {
                let _ = DeleteDC(hdc);
                return None;
            };
            if bits.is_null() {
                let _ = DeleteObject(hbmp.into());
                let _ = DeleteDC(hdc);
                return None;
            }
            let orig_bmp = SelectObject(hdc, hbmp.into());
            // OPAQUE black background is REQUIRED for Windows GDI to emit genuine ClearType RGB subpixel AA.
            let _ = SetBkMode(hdc, OPAQUE);
            let _ = SetBkColor(hdc, COLORREF(0x0000_0000));
            Some(Self {
                hdc,
                hbmp,
                orig_bmp,
                orig_font: None,
                bits: bits.cast::<u32>(),
                fonts: HashMap::new(),
                glyphs: HashMap::new(),
                widths: HashMap::new(),
            })
        }
    }

    fn font_for(
        &mut self,
        role: FontRole,
        px: i32,
        cjk: bool,
    ) -> windows::Win32::Graphics::Gdi::HFONT {
        use windows::Win32::Graphics::Gdi::{
            CLEARTYPE_QUALITY, CreateFontW, FONT_CHARSET, FONT_CLIP_PRECISION,
            FONT_OUTPUT_PRECISION, FONT_QUALITY, FW_BOLD, FW_MEDIUM, FW_NORMAL, FW_SEMIBOLD,
        };
        use windows::core::PCWSTR;
        if let Some(&f) = self.fonts.get(&(role, px, cjk)) {
            return f;
        }
        let (face, weight) = if cjk {
            match role {
                FontRole::Title | FontRole::MonoBold => ("Microsoft YaHei UI", FW_BOLD.0 as i32),
                FontRole::UiBold => ("Microsoft YaHei UI", FW_SEMIBOLD.0 as i32),
                FontRole::UiMed => ("Microsoft YaHei UI", FW_MEDIUM.0 as i32),
                FontRole::UiReg | FontRole::MonoReg => ("Microsoft YaHei UI", FW_NORMAL.0 as i32),
            }
        } else {
            match role {
                FontRole::Title => ("Segoe UI", FW_BOLD.0 as i32),
                FontRole::UiBold => ("Segoe UI", FW_SEMIBOLD.0 as i32),
                FontRole::UiMed => ("Segoe UI", FW_MEDIUM.0 as i32),
                FontRole::UiReg => ("Segoe UI", FW_NORMAL.0 as i32),
                FontRole::MonoBold => ("Cascadia Mono", FW_BOLD.0 as i32),
                FontRole::MonoReg => ("Cascadia Mono", FW_NORMAL.0 as i32),
            }
        };
        let wide: Vec<u16> = face.encode_utf16().chain(std::iter::once(0)).collect();
        let hfont = unsafe {
            CreateFontW(
                -px,
                0,
                0,
                0,
                weight,
                0,
                0,
                0,
                FONT_CHARSET(1),
                FONT_OUTPUT_PRECISION(0),
                FONT_CLIP_PRECISION(0),
                FONT_QUALITY(CLEARTYPE_QUALITY.0),
                0,
                PCWSTR(wide.as_ptr()),
            )
        };
        self.fonts.insert((role, px, cjk), hfont);
        hfont
    }

    fn measure_width(&mut self, role: FontRole, px: i32, text: &str) -> usize {
        use windows::Win32::Foundation::SIZE;
        use windows::Win32::Graphics::Gdi::{GetTextExtentPoint32W, SelectObject};
        if text.is_empty() {
            return 0;
        }
        let key = (role, px, text.to_owned());
        if let Some(g) = self.glyphs.get(&key) {
            return g.w;
        }
        if let Some(&w) = self.widths.get(&key) {
            return w;
        }
        if self.widths.len() > 4096 {
            self.widths.clear();
        }
        let hfont = self.font_for(role, px, contains_cjk(text));
        let wide: Vec<u16> = text.encode_utf16().collect();
        let w = if wide.is_empty() {
            0
        } else {
            unsafe {
                let prev = SelectObject(self.hdc, hfont.into());
                if self.orig_font.is_none() && !prev.is_invalid() {
                    self.orig_font = Some(prev);
                }
                let mut sz = SIZE::default();
                let _ = GetTextExtentPoint32W(self.hdc, &wide, &mut sz);
                ((sz.cx.max(0) as usize) + 6).min(SCRATCH_W)
            }
        };
        self.widths.insert(key, w);
        w
    }

    fn rasterize(&mut self, role: FontRole, px: i32, text: &str) -> &CachedText {
        let key = (role, px, text.to_owned());
        if self.glyphs.len() > 2048 && !self.glyphs.contains_key(&key) {
            self.glyphs.clear();
        }
        if !self.glyphs.contains_key(&key) {
            let g = self.rasterize_uncached(role, px, text);
            self.widths.insert(key.clone(), g.w);
            self.glyphs.insert(key.clone(), g);
        }
        self.glyphs.get(&key).expect("just inserted")
    }

    fn rasterize_uncached(&mut self, role: FontRole, px: i32, text: &str) -> CachedText {
        use windows::Win32::Foundation::{COLORREF, RECT, SIZE};
        use windows::Win32::Graphics::Gdi::{
            DT_CALCRECT, DT_LEFT, DT_NOCLIP, DT_NOPREFIX, DT_SINGLELINE, DrawTextW, GdiFlush,
            GetTextExtentPoint32W, SelectObject, SetTextColor,
        };
        let hfont = self.font_for(role, px, contains_cjk(text));
        let mut wide: Vec<u16> = text.encode_utf16().collect();
        if wide.is_empty() {
            return CachedText {
                w: 0,
                h: px.max(1) as usize,
                rgb_cov: Vec::new(),
            };
        }
        unsafe {
            let prev = SelectObject(self.hdc, hfont.into());
            if self.orig_font.is_none() && !prev.is_invalid() {
                self.orig_font = Some(prev);
            }
            let mut sz = SIZE::default();
            let _ = GetTextExtentPoint32W(self.hdc, &wide, &mut sz);
            let mut calc_rc = RECT::default();
            let _ = DrawTextW(
                self.hdc,
                &mut wide,
                &mut calc_rc,
                DT_LEFT | DT_SINGLELINE | DT_NOCLIP | DT_NOPREFIX | DT_CALCRECT,
            );
            let w = (sz.cx.max(calc_rc.right).max(0) as usize + 6).min(SCRATCH_W);
            let h = (sz.cy.max(calc_rc.bottom).max(0) as usize + 4)
                .max(px.max(1) as usize)
                .min(SCRATCH_H);
            if w == 0 || h == 0 {
                return CachedText {
                    w: 0,
                    h: px.max(1) as usize,
                    rgb_cov: Vec::new(),
                };
            }
            let slice = std::slice::from_raw_parts_mut(self.bits, SCRATCH_W * h);
            for y in 0..h {
                slice[y * SCRATCH_W..y * SCRATCH_W + w].fill(0);
            }
            SetTextColor(self.hdc, COLORREF(0x00FF_FFFF));
            let mut rc = RECT {
                left: 1,
                top: 1,
                right: w as i32,
                bottom: h as i32,
            };
            let _ = DrawTextW(
                self.hdc,
                &mut wide,
                &mut rc,
                DT_LEFT | DT_SINGLELINE | DT_NOCLIP | DT_NOPREFIX,
            );
            let _ = GdiFlush();
            let mut rgb_cov = vec![[0u8; 3]; w * h];
            for y in 0..h {
                let srow = &slice[y * SCRATCH_W..y * SCRATCH_W + w];
                let drow = &mut rgb_cov[y * w..(y + 1) * w];
                for x in 0..w {
                    let p = srow[x];
                    drow[x] = [
                        ct_boost(((p >> 16) & 0xFF) as u8),
                        ct_boost(((p >> 8) & 0xFF) as u8),
                        ct_boost((p & 0xFF) as u8),
                    ];
                }
            }
            CachedText { w, h, rgb_cov }
        }
    }
}

pub struct LauncherRenderer {
    pub pixels: Vec<u32>,
    pub w: usize,
    pub h: usize,
    pub scale: f32,
    pub(crate) readable_boost: bool,
    scaled_icons: HashMap<(u8, usize, usize), Vec<u32>>,
    #[cfg(windows)]
    text: Option<TextCache>,
}

impl LauncherRenderer {
    pub fn new() -> Self {
        let w = BASE_W as usize;
        let h = BASE_H as usize;
        Self {
            pixels: vec![0u32; w * h],
            w,
            h,
            scale: 1.0,
            readable_boost: false,
            scaled_icons: HashMap::new(),
            #[cfg(windows)]
            text: TextCache::new(),
        }
    }

    pub fn clear_text_cache(&mut self) {
        #[cfg(windows)]
        if let Some(ref mut tc) = self.text {
            tc.glyphs.clear();
            tc.widths.clear();
        }
        self.scaled_icons.clear();
    }

    #[inline]
    pub(crate) fn canvas(&mut self) -> CanvasBuf<'_> {
        CanvasBuf::new_scaled(&mut self.pixels, self.w, self.h, self.scale)
    }

    #[inline]
    fn eff_phys_px(&self, logical_px: i32) -> i32 {
        let boosted = if self.readable_boost {
            match logical_px {
                ..=9 => 10.5,
                10 => 11.2,
                11 => 12.0,
                v => v as f32,
            }
        } else {
            logical_px as f32
        };
        (boosted * self.scale).round().clamp(9.0, 96.0) as i32
    }

    pub fn ensure_size(&mut self, w: usize, h: usize) {
        if self.w != w || self.h != h {
            self.w = w;
            self.h = h;
            self.pixels.resize(w * h, 0);
        }
    }

    pub fn render_scaled(
        &mut self,
        state: &mut LauncherState,
        draw_path_text: bool,
        phys_w: usize,
        phys_h: usize,
        dpi_scale: f32,
    ) {
        self.scale = dpi_scale.clamp(0.75, 3.0);
        if state.is_universal() {
            self.readable_boost = true;
            self.ensure_size(phys_w.max(1), phys_h.max(1));
            crate::universal_ui::render_universal(self, state, draw_path_text);
            return;
        }
        self.readable_boost = false;
        self.scale = 1.0;
        self.render(state, draw_path_text);
    }

    pub fn render(&mut self, state: &mut LauncherState, draw_path_text: bool) {
        if state.is_universal() {
            self.scale = 1.0;
            self.readable_boost = true;
            let (uw, uh) = state.uni_viewport();
            self.ensure_size(uw as usize, uh as usize);
            crate::universal_ui::render_universal(self, state, draw_path_text);
            return;
        }
        self.scale = 1.0;
        self.readable_boost = false;
        self.ensure_size(BASE_W as usize, BASE_H as usize);
        state.hit_rects.clear();
        let pal = ThemePalette::for_theme(state.theme);

        // 1. Base Window Surface + World Globe/Constellation Backdrop + Full-Height Sidebar + Top Utility Bar
        {
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            if pal.is_plush {
                // Deep midnight velvet navy content canvas with subtle plush fabric weave
                draw_velvet_backdrop(
                    &mut c,
                    SIDEBAR_W,
                    TOPBAR_H,
                    CONTENT_W,
                    BASE_H - TOPBAR_H,
                    pal.bg,
                    pal.bg_bottom,
                    17,
                );
                // Soft navy-cobalt ambient glow behind hero title & globe
                c.fill_rounded_rect(
                    CONTENT_X + 14,
                    22,
                    360,
                    160,
                    80,
                    Rgba::new(40, 86, 178, 22),
                );
                // Stylized glowing Earth globe in top-right hero background (under topbar & cards)
                draw_world_constellation(&mut c, &pal);

                // Full-height velvet plum Left Sidebar
                draw_velvet_backdrop(
                    &mut c,
                    0,
                    0,
                    SIDEBAR_W,
                    BASE_H,
                    pal.sidebar_bg,
                    pal.sidebar_bg_bottom,
                    41,
                );
                // Soft 3D velvet seam shadow between sidebar and content pane
                c.fill_rect(SIDEBAR_W - 1, 0, 1, BASE_H, Rgba::new(112, 68, 152, 90));
                c.fill_rect(SIDEBAR_W, 0, 1, BASE_H, Rgba::new(12, 6, 22, 220));
                for sx in 1..=8 {
                    let a = ((9 - sx) * 10) as u8;
                    c.fill_rect(SIDEBAR_W + sx, TOPBAR_H, 1, BASE_H - TOPBAR_H, Rgba::new(6, 8, 20, a));
                }

                // Plush dark-violet Top Utility Bar with soft 3D drop shadow onto the navy canvas
                draw_velvet_backdrop(
                    &mut c,
                    SIDEBAR_W + 1,
                    0,
                    CONTENT_W - 1,
                    TOPBAR_H,
                    Rgba::new(64, 30, 90, 255),
                    Rgba::new(40, 18, 58, 255),
                    73,
                );
                c.fill_rect(SIDEBAR_W + 1, TOPBAR_H - 1, CONTENT_W - 1, 1, Rgba::new(138, 86, 182, 110));
                for sy in 0..10 {
                    let a = ((10 - sy) * 14) as u8;
                    c.fill_rect(SIDEBAR_W + 1, TOPBAR_H + sy, CONTENT_W - 1, 1, Rgba::new(6, 4, 16, a));
                }

                // Peeking fleshy pink/coral reptilian monster eye with vertical slit pupil & fur edge
                draw_monster_eye(&mut c, CONTENT_X + 76, 16, state.anim_clock);
            } else if pal.is_cyber_violet {
                // Cyber Violet Obsidian Glass backdrop (aurora + orbital hex + M0 watermark, zero bottles!)
                draw_cyber_backdrop(&mut c, &pal);
            } else {
                c.fill_rect(0, 0, BASE_W, BASE_H, pal.bg);
                c.fill_rounded_rect(
                    CONTENT_X + 18,
                    -40,
                    340,
                    150,
                    75,
                    with_alpha(pal.accent, 10),
                );
                c.fill_rounded_rect(
                    BASE_W - 280,
                    -30,
                    300,
                    160,
                    75,
                    with_alpha(pal.accent_2, 8),
                );
                draw_world_constellation(&mut c, &pal);

                c.fill_rect(0, 0, SIDEBAR_W, BASE_H, pal.sidebar_bg);
                c.fill_rect(SIDEBAR_W, 0, 1, BASE_H, pal.border);

                c.fill_rect(SIDEBAR_W + 1, 0, CONTENT_W - 1, TOPBAR_H, with_alpha(pal.topbar_bg, 225));
                c.fill_rect(SIDEBAR_W + 1, TOPBAR_H - 1, CONTENT_W - 1, 1, with_alpha(pal.border, 95));

                c.draw_top_accent_line(
                    0,
                    0,
                    BASE_W,
                    2,
                    0,
                    pal.accent,
                    pal.accent_2,
                    pal.accent_3,
                );
            }
        }
        if pal.is_cyber_violet {
            self.blit_premul_alpha(
                CONTENT_X + 522,
                44,
                M0_LOGO_SRC_W,
                M0_LOGO_SRC_H,
                m0_logo_pixels_watermark(),
                0.24,
            );
        }

        // 2. Top Utility Bar (Update Pill + Min / Close)
        self.draw_topbar(state, &pal);

        // 3. Full-Height Left Sidebar (Real M0 Logo + Edition + Nav + Discord + Creator + Activity Log)
        self.draw_sidebar(state, &pal);

        // 4. Active Content View
        match state.active_tab {
            NavTab::Dashboard => self.draw_dashboard(state, &pal, draw_path_text),
            NavTab::Presets => self.draw_presets(state, &pal),
            NavTab::Standalone => self.draw_standalone(state, &pal),
            NavTab::Keybinds => self.draw_keybinds(state, &pal),
            NavTab::Settings => self.draw_settings(state, &pal),
        }

        // 5. Collapsible Activity Log Terminal Drawer
        if state.drawer_t > 0.02 {
            self.draw_activity_drawer(state, &pal);
        }

        // 6. Uninstall Confirmation Modal
        if state.modal_t > 0.02 {
            self.draw_uninstall_modal(state, &pal);
        }

        // Outer subtle border around frameless window
        {
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            c.stroke_rounded_rect(
                0,
                0,
                BASE_W,
                BASE_H,
                10,
                if pal.is_plush {
                    Rgba::new(114, 72, 158, 165)
                } else if pal.is_cyber_violet {
                    Rgba::new(72, 52, 118, 175)
                } else {
                    pal.border
                },
            );
        }
    }

    fn draw_topbar(&mut self, state: &mut LauncherState, pal: &ThemePalette) {
        let lang = state.language;

        // Minimize & Close window controls (rightmost 76px)
        let close_rc = UiRect::new(BASE_W - 40, 7, 32, 30);
        let min_rc = UiRect::new(BASE_W - 76, 7, 32, 30);
        state.hit_rects.push((min_rc, HitId::BtnMinimize));
        state.hit_rects.push((close_rc, HitId::BtnClose));

        let min_hov = state.hover_id == HitId::BtnMinimize;
        let close_hov = state.hover_id == HitId::BtnClose;
        {
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            if min_hov {
                c.fill_rounded_rect(min_rc.x, min_rc.y, min_rc.w, min_rc.h, 8, Rgba::new(255, 255, 255, 18));
            }
            if close_hov {
                c.fill_rounded_rect(close_rc.x, close_rc.y, close_rc.w, close_rc.h, 8, Rgba::new(239, 68, 68, 210));
            }
            let icon_col = if pal.is_plush {
                Rgba::new(224, 214, 240, 230)
            } else {
                pal.text_muted
            };
            c.fill_rect(
                min_rc.x + 11,
                min_rc.y + 15,
                10,
                2,
                if min_hov { pal.text_primary } else { icon_col },
            );
            let xcol = if close_hov { pal.text_primary } else { icon_col };
            for i in 0..9 {
                c.fill_rect(close_rc.x + 12 + i, close_rc.y + 11 + i, 2, 2, xcol);
                c.fill_rect(close_rc.x + 20 - i, close_rc.y + 11 + i, 2, 2, xcol);
            }
        }

        // Interactive Update Status Pill
        let (upd_txt, upd_col, upd_bg, is_green_pill) = match &state.update_state {
            UpdateState::Idle => (
                tr(lang, "Check Updates").to_owned(),
                pal.text_secondary,
                pal.card_bg,
                false,
            ),
            UpdateState::Checking => (
                tr(lang, "Checking GitHub...").to_owned(),
                pal.accent_2,
                with_alpha(pal.accent_2, 28),
                false,
            ),
            UpdateState::UpToDate { latest_tag } => (
                i18n_setup::fmt_up_to_date(lang, latest_tag),
                if pal.is_plush { Rgba::new(242, 255, 244, 255) } else { pal.success },
                with_alpha(pal.success, 32),
                true,
            ),
            UpdateState::UpdateAvailable { latest_tag, .. } => (
                i18n_setup::fmt_update_to(lang, latest_tag),
                pal.warning,
                with_alpha(pal.warning, 38),
                false,
            ),
            UpdateState::Downloading { latest_tag, .. } => (
                i18n_setup::fmt_updating_tag(lang, latest_tag),
                pal.accent,
                with_alpha(pal.accent, 34),
                false,
            ),
            UpdateState::UpdateApplied { latest_tag, .. } => (
                i18n_setup::fmt_updated_tag(lang, latest_tag),
                if pal.is_plush { Rgba::new(242, 255, 244, 255) } else { pal.success },
                with_alpha(pal.success, 34),
                true,
            ),
            UpdateState::Offline(_) => (
                tr(lang, "Offline — Retry").to_owned(),
                pal.text_muted,
                pal.card_bg,
                false,
            ),
        };
        let uw = (self.measure(FontRole::MonoBold, 11, &upd_txt) + 32).clamp(118, 226);
        let upd_rc = UiRect::new(min_rc.x - uw - 12, 9, uw, 26);
        state.hit_rects.push((upd_rc, HitId::BtnUpdatePill));
        let upd_hov = state.hover_id == HitId::BtnUpdatePill;
        {
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            if pal.is_plush {
                let (top_c, bot_c, brd_c, dot_c) = if is_green_pill {
                    (
                        Rgba::new(82, 168, 86, 255),
                        Rgba::new(40, 102, 52, 255),
                        Rgba::new(146, 224, 146, if upd_hov { 235 } else { 185 }),
                        Rgba::new(124, 255, 138, 255),
                    )
                } else {
                    (
                        Rgba::new(76, 44, 108, 255),
                        Rgba::new(46, 24, 68, 255),
                        with_alpha(upd_col, if upd_hov { 220 } else { 145 }),
                        upd_col,
                    )
                };
                fill_plush_pillow(&mut c, upd_rc, 13, top_c, bot_c, brd_c, 72, false);
                c.fill_circle_aa((upd_rc.x + 13) as f32, (upd_rc.y + 13) as f32, 5.4, with_alpha(dot_c, 65));
                c.fill_circle_aa((upd_rc.x + 13) as f32, (upd_rc.y + 13) as f32, 3.2, dot_c);
            } else {
                c.fill_rounded_rect(upd_rc.x, upd_rc.y, upd_rc.w, upd_rc.h, 13, upd_bg);
                c.stroke_rounded_rect(
                    upd_rc.x,
                    upd_rc.y,
                    upd_rc.w,
                    upd_rc.h,
                    13,
                    with_alpha(upd_col, if upd_hov { 215 } else { 115 }),
                );
                c.fill_circle_aa(
                    (upd_rc.x + 12) as f32,
                    (upd_rc.y + 13) as f32,
                    3.2,
                    upd_col,
                );
            }
        }
        self.draw_text(
            upd_rc.x + 22,
            upd_rc.y + 6,
            upd_rc.x + upd_rc.w - 6,
            FontRole::MonoBold,
            11,
            &upd_txt,
            upd_col,
        );
    }

    fn draw_sidebar(&mut self, state: &mut LauncherState, pal: &ThemePalette) {
        let lang = state.language;

        // Centered Real M0 Logo (88x46) + Stacked Brand Title + [v2.0.1] + Edition Badge
        let logo_x = (SIDEBAR_W - 88) / 2;
        if pal.is_cyber_violet {
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            c.fill_circle_aa((logo_x + 30) as f32, 39.0, 32.0, Rgba::new(139, 70, 255, 38));
            c.fill_circle_aa((logo_x + 58) as f32, 39.0, 30.0, Rgba::new(0, 174, 255, 36));
            c.fill_circle_aa((logo_x + 44) as f32, 39.0, 24.0, Rgba::new(178, 122, 255, 42));
        }
        self.blit_premul(logo_x, 16, 88, 46, m0_logo_pixels_sidebar());

        let (line1, line2, ed_lbl) = match state.edition {
            AppEdition::VodkaBooster => ("M0 VODKA", "BOOSTER", tr(lang, "VODKA EDITION")),
            AppEdition::VictoryBogdyNvidia => ("M0 BOGDY", "NVIDIA", tr(lang, "BOGDY NVIDIA")),
            AppEdition::LarpMoreBetter => ("M0 LMB", "LAUNCHER", tr(lang, "LMB v0.8.1")),
            AppEdition::TrainerOnly => ("M0 TRAINER", "ONLY", tr(lang, "ALL PC PORTS")),
            AppEdition::LarpSetup | AppEdition::Universal => {
                ("M0 MOD", "MENU", tr(lang, "LARP EDITION"))
            }
        };
        let w1 = self.measure(FontRole::Title, 15, line1);
        self.draw_text(
            ((SIDEBAR_W - w1) / 2).max(8),
            68,
            SIDEBAR_W - 8,
            FontRole::Title,
            15,
            line1,
            pal.text_primary,
        );
        let w2 = self.measure(FontRole::Title, 15, line2);
        self.draw_text(
            ((SIDEBAR_W - w2) / 2).max(8),
            85,
            SIDEBAR_W - 8,
            FontRole::Title,
            15,
            line2,
            pal.text_primary,
        );

        let ver_s = format!("[v{APP_VERSION}]");
        let vw = self.measure(FontRole::MonoReg, 11, &ver_s);
        self.draw_text(
            ((SIDEBAR_W - vw) / 2).max(8),
            106,
            SIDEBAR_W - 8,
            FontRole::MonoReg,
            11,
            &ver_s,
            if pal.is_plush { Rgba::new(196, 174, 224, 230) } else { pal.text_muted },
        );

        let ed_w = (self.measure(FontRole::MonoBold, 9, ed_lbl) + 18).clamp(88, SIDEBAR_W - 20);
        let ed_x = (SIDEBAR_W - ed_w) / 2;
        {
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            if pal.is_plush {
                fill_plush_pillow(
                    &mut c,
                    UiRect::new(ed_x, 122, ed_w, 19),
                    7,
                    Rgba::new(98, 52, 138, 255),
                    Rgba::new(62, 30, 92, 255),
                    Rgba::new(166, 112, 214, 195),
                    52,
                    false,
                );
            } else {
                c.fill_rounded_rect(ed_x, 122, ed_w, 19, 6, pal.well_bg);
                c.stroke_rounded_rect(ed_x, 122, ed_w, 19, 6, with_alpha(pal.border, 150));
            }
        }
        let ed_tw = self.measure(FontRole::MonoBold, 9, ed_lbl);
        self.draw_text(
            ed_x + ((ed_w - ed_tw) / 2).max(4),
            126,
            ed_x + ed_w - 3,
            FontRole::MonoBold,
            9,
            ed_lbl,
            if pal.is_plush { Rgba::new(236, 220, 255, 255) } else { pal.text_secondary },
        );

        let nav_top = 158;
        let nav_x = 13;
        let nav_w = SIDEBAR_W - 26;

        let items: Vec<(NavTab, HitId, &str)> = if state.is_standalone_only() {
            vec![
                (NavTab::Standalone, HitId::NavStandalone, tr(lang, "Trainer Only")),
                (NavTab::Keybinds, HitId::NavKeybinds, tr(lang, "Keybinds")),
                (NavTab::Settings, HitId::NavSettings, tr(lang, "Settings")),
            ]
        } else {
            vec![
                (NavTab::Dashboard, HitId::NavDashboard, tr(lang, "Dashboard")),
                (NavTab::Presets, HitId::NavPresets, tr(lang, "Presets")),
                (NavTab::Standalone, HitId::NavStandalone, tr(lang, "Trainer Only")),
                (NavTab::Keybinds, HitId::NavKeybinds, tr(lang, "Keybinds")),
                (NavTab::Settings, HitId::NavSettings, tr(lang, "Settings")),
            ]
        };
        let (nav_h, nav_gap) = if items.len() >= 6 { (35, 5) } else { (38, 6) };

        if pal.is_plush {
            // Plush fur-rimmed nav frame hugging the nav items (Reference Monster Plush)
            let group_h = items.len() as i32 * (nav_h + nav_gap) - nav_gap + 14;
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            let grp_rc = UiRect::new(nav_x - 5, nav_top - 7, nav_w + 10, group_h);
            draw_fur_trim(
                &mut c,
                grp_rc,
                Rgba::new(118, 72, 168, 225),
                Rgba::new(224, 194, 248, 200),
                11,
            );
            fill_plush_pillow(
                &mut c,
                grp_rc,
                11,
                Rgba::new(58, 28, 86, 245),
                Rgba::new(36, 16, 56, 248),
                Rgba::new(146, 98, 198, 185),
                42,
                true,
            );
        }

        // Smooth vertically damped active indicator pill
        let pill_y = nav_top as f32 + state.nav_pill_y * (nav_h + nav_gap) as f32;
        {
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            if pal.is_plush {
                let prc = UiRect::new(nav_x, pill_y.round() as i32, nav_w, nav_h);
                fill_plush_pillow(
                    &mut c,
                    prc,
                    theme::RADIUS_CONTROL,
                    Rgba::new(26, 48, 94, 250),
                    Rgba::new(14, 28, 60, 252),
                    Rgba::new(82, 166, 255, 225),
                    52,
                    false,
                );
                c.draw_glow_left_bar(nav_x + 2, pill_y.round() as i32 + 2, nav_h - 4, pal.accent_2);
            } else if pal.is_cyber_violet {
                let prc = UiRect::new(nav_x, pill_y.round() as i32, nav_w, nav_h);
                fill_cyber_glass_card(
                    &mut c,
                    prc,
                    theme::RADIUS_CONTROL,
                    Rgba::new(58, 28, 108, 235),
                    Rgba::new(28, 14, 56, 240),
                    Rgba::new(172, 108, 255, 240),
                    Rgba::new(139, 70, 255, 72),
                );
            } else {
                c.fill_rounded_rect(
                    nav_x,
                    pill_y.round() as i32,
                    nav_w,
                    nav_h,
                    theme::RADIUS_CONTROL,
                    with_alpha(pal.accent, 34),
                );
                c.stroke_rounded_rect(
                    nav_x,
                    pill_y.round() as i32,
                    nav_w,
                    nav_h,
                    theme::RADIUS_CONTROL,
                    with_alpha(pal.accent, 115),
                );
                c.draw_glow_left_bar(nav_x + 1, pill_y.round() as i32, nav_h, pal.accent);
            }
        }

        for (idx, (tab, hit, label)) in items.iter().enumerate() {
            let iy = nav_top + idx as i32 * (nav_h + nav_gap);
            let rc = UiRect::new(nav_x, iy, nav_w, nav_h);
            state.hit_rects.push((rc, *hit));
            let active = state.active_tab == *tab;
            let hovered = state.hover_id == *hit;
            if hovered && !active {
                let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
                c.fill_rounded_rect(
                    rc.x,
                    rc.y,
                    rc.w,
                    rc.h,
                    theme::RADIUS_CONTROL,
                    Rgba::new(255, 255, 255, 14),
                );
            }
            let ic_col = if active {
                pal.accent_2
            } else if pal.is_plush {
                Rgba::new(196, 178, 220, 225)
            } else {
                pal.text_muted
            };
            self.draw_nav_icon(*tab, rc.x + 13, rc.y + (nav_h - 14) / 2, ic_col);
            self.draw_text(
                rc.x + 35,
                rc.y + (nav_h - 18) / 2,
                rc.x + rc.w - 18,
                if active { FontRole::UiBold } else { FontRole::UiMed },
                14,
                label,
                if active {
                    pal.text_primary
                } else if hovered {
                    pal.text_primary
                } else if pal.is_plush {
                    Rgba::new(212, 198, 232, 235)
                } else {
                    pal.text_muted
                },
            );
            if (*tab == NavTab::Keybinds && state.keys_dirty)
                || (*tab == NavTab::Presets && state.preset_dirty)
            {
                let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
                c.fill_circle_aa((rc.x + rc.w - 12) as f32, (rc.y + nav_h / 2) as f32, 3.5, pal.warning);
            } else if *tab == NavTab::Standalone
                && (state.standalone_procs.iter().any(|p| p.is_known_port)
                    || state.auto_inject_standalone)
            {
                let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
                let dot = if state.standalone_procs.iter().any(|p| p.is_known_port) {
                    pal.success
                } else {
                    pal.accent_2
                };
                c.fill_circle_aa((rc.x + rc.w - 12) as f32, (rc.y + 19) as f32, 5.5, with_alpha(dot, 65));
                c.fill_circle_aa((rc.x + rc.w - 12) as f32, (rc.y + 19) as f32, 3.5, dot);
            }
        }

        // Bottom Sidebar Discord Card (100% live invite)
        let disc_col = Rgba::new(88, 101, 242, 255);
        let disc_rc = UiRect::new(12, BASE_H - 186, SIDEBAR_W - 24, 54);
        state.hit_rects.push((disc_rc, HitId::BtnJoinDiscord));
        let disc_hov = state.hover_id == HitId::BtnJoinDiscord;
        let disc_prs = state.pressed_id == HitId::BtnJoinDiscord;
        {
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            if pal.is_plush {
                let top_c = if disc_prs {
                    Rgba::new(86, 46, 122, 255)
                } else if disc_hov {
                    Rgba::new(76, 40, 108, 255)
                } else {
                    Rgba::new(62, 30, 90, 255)
                };
                fill_plush_pillow(
                    &mut c,
                    disc_rc,
                    10,
                    top_c,
                    Rgba::new(38, 18, 58, 255),
                    if disc_hov || disc_prs {
                        Rgba::new(152, 134, 255, 220)
                    } else {
                        Rgba::new(122, 76, 166, 165)
                    },
                    42,
                    true,
                );
                // Crisp blurple Discord emblem
                c.fill_rounded_rect(disc_rc.x + 9, disc_rc.y + 18, 16, 13, 4, disc_col);
                c.fill_circle_aa((disc_rc.x + 14) as f32, (disc_rc.y + 24) as f32, 1.8, Rgba::new(255, 255, 255, 240));
                c.fill_circle_aa((disc_rc.x + 20) as f32, (disc_rc.y + 24) as f32, 1.8, Rgba::new(255, 255, 255, 240));
            } else {
                c.fill_rounded_rect(
                    disc_rc.x,
                    disc_rc.y,
                    disc_rc.w,
                    disc_rc.h,
                    theme::RADIUS_CONTROL,
                    if disc_prs {
                        with_alpha(disc_col, 62)
                    } else if disc_hov {
                        with_alpha(disc_col, 42)
                    } else {
                        with_alpha(disc_col, 24)
                    },
                );
                c.stroke_rounded_rect(
                    disc_rc.x,
                    disc_rc.y,
                    disc_rc.w,
                    disc_rc.h,
                    theme::RADIUS_CONTROL,
                    if disc_hov || disc_prs {
                        with_alpha(disc_col, 220)
                    } else {
                        with_alpha(disc_col, 115)
                    },
                );
                c.fill_circle_aa(
                    (disc_rc.x + 12) as f32,
                    (disc_rc.y + 13) as f32,
                    2.6,
                    Rgba::new(138, 150, 255, 255),
                );
            }
        }
        if pal.is_plush {
            self.draw_text(
                disc_rc.x + 31,
                disc_rc.y + 7,
                disc_rc.x + disc_rc.w - 6,
                FontRole::UiBold,
                12,
                tr(lang, "Discord"),
                pal.text_primary,
            );
            self.draw_text(
                disc_rc.x + 31,
                disc_rc.y + 22,
                disc_rc.x + disc_rc.w - 6,
                FontRole::UiReg,
                10,
                tr(lang, "Join Discord ↗"),
                Rgba::new(212, 198, 236, 240),
            );
            self.draw_text(
                disc_rc.x + 31,
                disc_rc.y + 36,
                disc_rc.x + disc_rc.w - 6,
                FontRole::UiReg,
                9,
                tr(lang, "Issues & Requests"),
                Rgba::new(168, 150, 198, 225),
            );
        } else {
            self.draw_text(
                disc_rc.x + 20,
                disc_rc.y + 7,
                disc_rc.x + disc_rc.w - 8,
                FontRole::MonoBold,
                9,
                tr(lang, "DISCORD"),
                Rgba::new(172, 180, 255, 255),
            );
            self.draw_text(
                disc_rc.x + 10,
                disc_rc.y + 19,
                disc_rc.x + disc_rc.w - 6,
                FontRole::UiBold,
                12,
                tr(lang, "Join Discord ↗"),
                pal.text_primary,
            );
            self.draw_text(
                disc_rc.x + 10,
                disc_rc.y + 36,
                disc_rc.x + disc_rc.w - 6,
                FontRole::UiReg,
                10,
                tr(lang, "Issues & Requests"),
                pal.text_secondary,
            );
        }

        // Creator & Support Card (Moiz Chouhan • buymeacoffee.com/m012)
        let sup_rc = UiRect::new(12, BASE_H - 124, SIDEBAR_W - 24, 62);
        state.hit_rects.push((sup_rc, HitId::BtnSupportCreator));
        let sup_hov = state.hover_id == HitId::BtnSupportCreator;
        let sup_prs = state.pressed_id == HitId::BtnSupportCreator;
        {
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            if pal.is_plush {
                let top_c = if sup_prs {
                    Rgba::new(82, 42, 114, 255)
                } else if sup_hov {
                    Rgba::new(72, 36, 102, 255)
                } else {
                    Rgba::new(60, 28, 86, 255)
                };
                fill_plush_pillow(
                    &mut c,
                    sup_rc,
                    10,
                    top_c,
                    Rgba::new(36, 16, 56, 255),
                    if sup_hov || sup_prs {
                        with_alpha(pal.warning, 215)
                    } else {
                        Rgba::new(122, 76, 166, 165)
                    },
                    42,
                    true,
                );
                // Mini gold crown emblem + warm coffee cup accent
                c.fill_circle_aa((sup_rc.x + 17) as f32, (sup_rc.y + 19) as f32, 8.5, Rgba::new(42, 22, 62, 240));
                draw_icon_crown(&mut c, sup_rc.x + 11, sup_rc.y + 14, pal.warning);
                draw_icon_coffee(&mut c, sup_rc.x + 12, sup_rc.y + 41, Rgba::new(238, 128, 72, 255));
            } else {
                c.fill_rounded_rect(
                    sup_rc.x,
                    sup_rc.y,
                    sup_rc.w,
                    sup_rc.h,
                    theme::RADIUS_CONTROL,
                    if sup_prs {
                        with_alpha(pal.warning, 40)
                    } else if sup_hov {
                        with_alpha(pal.warning, 26)
                    } else {
                        pal.well_bg
                    },
                );
                c.stroke_rounded_rect(
                    sup_rc.x,
                    sup_rc.y,
                    sup_rc.w,
                    sup_rc.h,
                    theme::RADIUS_CONTROL,
                    if sup_hov || sup_prs {
                        with_alpha(pal.warning, 195)
                    } else {
                        with_alpha(pal.warning, 75)
                    },
                );
                c.fill_circle_aa(
                    (sup_rc.x + 12) as f32,
                    (sup_rc.y + 14) as f32,
                    2.5,
                    pal.warning,
                );
            }
        }
        if pal.is_plush {
            self.draw_text(
                sup_rc.x + 30,
                sup_rc.y + 8,
                sup_rc.x + sup_rc.w - 6,
                FontRole::UiReg,
                10,
                tr(lang, "Created by"),
                Rgba::new(186, 168, 214, 230),
            );
            self.draw_text(
                sup_rc.x + 30,
                sup_rc.y + 21,
                sup_rc.x + sup_rc.w - 6,
                FontRole::UiBold,
                12,
                m0_mod_menu::updater::CREATOR_NAME,
                pal.text_primary,
            );
            self.draw_text(
                sup_rc.x + 30,
                sup_rc.y + 41,
                sup_rc.x + sup_rc.w - 6,
                FontRole::UiBold,
                10,
                tr(lang, "Buy Me a Coffee ↗"),
                Rgba::new(244, 158, 92, 255),
            );
        } else {
            self.draw_text(
                sup_rc.x + 20,
                sup_rc.y + 8,
                sup_rc.x + sup_rc.w - 8,
                FontRole::MonoBold,
                9,
                tr(lang, "CREATED BY"),
                pal.text_muted,
            );
            self.draw_text(
                sup_rc.x + 10,
                sup_rc.y + 22,
                sup_rc.x + sup_rc.w - 8,
                FontRole::UiBold,
                13,
                m0_mod_menu::updater::CREATOR_NAME,
                pal.text_primary,
            );
            self.draw_text(
                sup_rc.x + 10,
                sup_rc.y + 42,
                sup_rc.x + sup_rc.w - 6,
                FontRole::MonoBold,
                10,
                tr(lang, "★ Buy Me a Coffee ↗"),
                pal.warning,
            );
        }

        // Bottom Activity Log Pill
        let log_rc = UiRect::new(12, BASE_H - 52, SIDEBAR_W - 24, 36);
        state.hit_rects.push((log_rc, HitId::BtnActivityLog));
        let log_hov = state.hover_id == HitId::BtnActivityLog;
        let log_open = state.log_drawer_open;
        let dot_col = if state.download.active {
            pal.accent
        } else if state.log_unread_error {
            pal.danger
        } else if log_open {
            pal.success
        } else {
            pal.text_muted
        };
        {
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            if pal.is_plush {
                let top_c = if log_open {
                    Rgba::new(78, 44, 118, 255)
                } else if log_hov {
                    Rgba::new(70, 36, 102, 255)
                } else {
                    Rgba::new(58, 28, 84, 255)
                };
                fill_plush_pillow(
                    &mut c,
                    log_rc,
                    10,
                    top_c,
                    Rgba::new(36, 16, 54, 255),
                    if log_open || log_hov {
                        Rgba::new(178, 128, 232, 210)
                    } else {
                        Rgba::new(122, 76, 166, 165)
                    },
                    38,
                    true,
                );
                // Crisp clock icon on left
                draw_icon_clock(
                    &mut c,
                    log_rc.x + 14,
                    log_rc.y + 18,
                    if state.log_unread_error { pal.danger } else { Rgba::new(206, 188, 234, 235) },
                );
            } else {
                c.fill_rounded_rect(
                    log_rc.x,
                    log_rc.y,
                    log_rc.w,
                    log_rc.h,
                    theme::RADIUS_CONTROL,
                    if log_open {
                        with_alpha(pal.accent, 28)
                    } else if log_hov {
                        pal.card_alt
                    } else {
                        pal.card_bg
                    },
                );
                c.stroke_rounded_rect(
                    log_rc.x,
                    log_rc.y,
                    log_rc.w,
                    log_rc.h,
                    theme::RADIUS_CONTROL,
                    if log_open || log_hov { pal.border_strong } else { pal.border },
                );
                let pulse = if state.download.active || state.log_unread_error {
                    0.65 + 0.35 * (state.anim_clock * 5.0).sin()
                } else {
                    1.0
                };
                c.fill_circle_aa(
                    (log_rc.x + 14) as f32,
                    (log_rc.y + 18) as f32,
                    3.2,
                    scale_alpha(dot_col, pulse),
                );
            }
        }
        self.draw_text(
            log_rc.x + 25,
            log_rc.y + 10,
            log_rc.x + log_rc.w - 32,
            FontRole::UiMed,
            13,
            tr(lang, "Activity Log"),
            if log_open || pal.is_plush { pal.text_primary } else { pal.text_secondary },
        );
        let cnt_txt = format!("{}", state.logs.len().min(99));
        let cnt_w = (self.measure(FontRole::MonoBold, 10, &cnt_txt) + 10).max(20);
        {
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            c.fill_rounded_rect(
                log_rc.x + log_rc.w - cnt_w - 7,
                log_rc.y + 9,
                cnt_w,
                18,
                5,
                if pal.is_plush { Rgba::new(78, 42, 114, 240) } else { pal.well_bg },
            );
        }
        self.draw_text_right(
            log_rc.x + log_rc.w - 12,
            log_rc.y + 11,
            log_rc.x + 80,
            FontRole::MonoBold,
            10,
            &cnt_txt,
            if pal.is_plush { pal.text_primary } else { pal.text_secondary },
        );
    }

    fn draw_nav_icon(&mut self, tab: NavTab, x: i32, y: i32, col: Rgba) {
        let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
        match tab {
            NavTab::Dashboard => {
                c.fill_rounded_rect(x, y, 6, 6, 2, col);
                c.fill_rounded_rect(x + 8, y, 6, 6, 2, with_alpha(col, 150));
                c.fill_rounded_rect(x, y + 8, 6, 6, 2, with_alpha(col, 150));
                c.fill_rounded_rect(x + 8, y + 8, 6, 6, 2, col);
            }
            NavTab::Presets => {
                c.fill_rounded_rect(x, y + 1, 14, 3, 1, col);
                c.fill_rounded_rect(x, y + 6, 10, 3, 1, with_alpha(col, 195));
                c.fill_rounded_rect(x, y + 11, 14, 3, 1, with_alpha(col, 150));
                c.fill_circle_aa((x + 12) as f32, (y + 7) as f32, 1.8, col);
            }
            NavTab::Standalone => {
                c.stroke_rounded_rect(x + 1, y + 1, 12, 12, 6, with_alpha(col, 155));
                c.fill_rect(x + 6, y - 1, 2, 4, col);
                c.fill_rect(x + 6, y + 11, 2, 4, col);
                c.fill_rect(x - 1, y + 6, 4, 2, col);
                c.fill_rect(x + 11, y + 6, 4, 2, col);
                c.fill_circle_aa((x + 7) as f32, (y + 7) as f32, 2.3, col);
            }
            NavTab::Keybinds => {
                c.stroke_rounded_rect(x, y + 1, 14, 12, 3, col);
                c.fill_rect(x + 4, y + 5, 6, 2, col);
                c.fill_rect(x + 3, y + 9, 8, 2, with_alpha(col, 150));
            }
            NavTab::Settings => {
                c.fill_rect(x, y + 3, 14, 2, with_alpha(col, 130));
                c.fill_circle_aa((x + 10) as f32, (y + 4) as f32, 2.6, col);
                c.fill_rect(x, y + 10, 14, 2, with_alpha(col, 130));
                c.fill_circle_aa((x + 4) as f32, (y + 11) as f32, 2.6, col);
            }
        }
    }

    fn draw_dashboard(&mut self, state: &mut LauncherState, pal: &ThemePalette, draw_path_text: bool) {
        let lang = state.language;
        let pad = 20;
        let cx = CONTENT_X + pad; // 196
        let cw = CONTENT_W - pad * 2; // 684

        // =========================================================================
        // 1. HERO HEADER BANNER (y = 50..124)
        // =========================================================================
        let hero_title = match state.edition {
            AppEdition::VodkaBooster => "M0 VODKA BOOSTER",
            AppEdition::VictoryBogdyNvidia => "M0 BOGDY NVIDIA",
            AppEdition::LarpMoreBetter => "M0 LMB LAUNCHER",
            AppEdition::TrainerOnly => "M0 TRAINER ONLY",
            AppEdition::LarpSetup | AppEdition::Universal => "M0 MOD MENU",
        };
        if pal.is_cyber_violet {
            self.draw_text(
                cx,
                46,
                cx + 420,
                FontRole::MonoBold,
                9,
                if state.is_lmb() {
                    "L M B   v 0 . 8 . 1   •   B E E R   R R   •   C R I S P   R T"
                } else if state.is_bogdy() {
                    "N V I D I A   •   V O D K A   D L S S   F G   •   D I R E C T   P L A Y"
                } else {
                    "B O O S T   •   O P T I M I Z E   •   P E R F O R M"
                },
                pal.text_muted,
            );
            let (h_top, h_bot) = match state.edition {
                AppEdition::VodkaBooster => ("M0 VODKA", "BOOSTER"),
                AppEdition::VictoryBogdyNvidia => ("M0 BOGDY", "NVIDIA"),
                AppEdition::LarpMoreBetter => ("M0 LMB", "LAUNCHER"),
                AppEdition::TrainerOnly => ("M0 TRAINER", "ONLY"),
                AppEdition::LarpSetup | AppEdition::Universal => ("M0 MOD", "MENU"),
            };
            self.draw_text(cx, 58, cx + 380, FontRole::Title, 25, h_top, pal.text_primary);
            self.draw_text(cx + 1, 82, cx + 380, FontRole::Title, 25, h_bot, Rgba::new(168, 102, 255, 255));
            self.draw_text(
                cx,
                108,
                cx + 420,
                FontRole::UiReg,
                12,
                tr(lang, "Take Control. Get More Performance."),
                pal.text_secondary,
            );
        } else {
            self.draw_text(
                cx,
                56,
                cx + 420,
                FontRole::Title,
                24,
                hero_title,
                pal.text_primary,
            );
            self.draw_text(
                cx,
                87,
                cx + 420,
                FontRole::UiReg,
                13,
                tr(lang, "Boost. Optimize. Perform."),
                pal.text_secondary,
            );
        }
        {
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            if pal.is_plush {
                c.fill_rounded_rect(cx, 111, 142, 5, 2, Rgba::new(10, 18, 36, 235));
                c.stroke_rounded_rect(cx, 111, 142, 5, 2, Rgba::new(56, 86, 138, 150));
                c.fill_rounded_h_gradient_3(
                    cx + 1,
                    112,
                    66,
                    3,
                    1,
                    Rgba::new(42, 132, 246, 255),
                    Rgba::new(82, 182, 255, 255),
                    Rgba::new(52, 148, 248, 255),
                );
            } else if !pal.is_cyber_violet {
                c.fill_rounded_rect(cx, 112, 138, 3, 1, pal.well_bg);
                c.fill_rounded_rect(cx, 112, 62, 3, 1, pal.accent);
            }
        }

        // Right-aligned Live System Status Pill (100% live from HardwareProfile + Folder validation)
        let tier = state.hw.tuning_tier_label();
        let sys_pill = if !state.path_valid {
            tr(lang, "SELECT FOLDER  •  AUTO-TUNE").to_owned()
        } else {
            format!("{}  •  {}", tr(lang, "SYSTEM READY"), tier)
        };
        let sys_col = if state.path_valid { pal.accent_2 } else { pal.warning };
        let spw = (self.measure(FontRole::MonoBold, 10, &sys_pill) + 30).min(314);
        let spx = cx + cw - spw;
        {
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            if pal.is_plush {
                fill_plush_pillow(
                    &mut c,
                    UiRect::new(spx, 64, spw, 24),
                    8,
                    Rgba::new(28, 52, 92, 240),
                    Rgba::new(14, 28, 54, 245),
                    with_alpha(sys_col, 165),
                    52,
                    false,
                );
                c.fill_circle_aa((spx + 13) as f32, 76.0, 5.2, with_alpha(sys_col, 55));
                c.fill_circle_aa((spx + 13) as f32, 76.0, 3.4, sys_col);
                // Mini white checkmark inside cyan dot
                draw_line_aa(&mut c, (spx + 11) as f32, 76.0, (spx + 13) as f32, 78.0, 0.7, Rgba::new(10, 22, 42, 255));
                draw_line_aa(&mut c, (spx + 13) as f32, 78.0, (spx + 15) as f32, 74.0, 0.7, Rgba::new(10, 22, 42, 255));
            } else {
                c.fill_rounded_rect(spx, 64, spw, 24, 6, with_alpha(pal.card_bg, 225));
                c.stroke_rounded_rect(spx, 64, spw, 24, 6, with_alpha(sys_col, 130));
                c.fill_circle_aa((spx + 13) as f32, 76.0, 4.2, with_alpha(sys_col, 60));
                c.fill_circle_aa((spx + 13) as f32, 76.0, 2.5, sys_col);
            }
        }
        self.draw_text(
            spx + 23,
            70,
            spx + spw - 6,
            FontRole::MonoBold,
            10,
            &sys_pill,
            pal.text_primary,
        );

        // =========================================================================
        // 2. 4-CARD HARDWARE & STATUS ROW (y = 132..206, h = 74, 100% Live Telemetry)
        // =========================================================================
        let row2_y = 132;
        let card_h = 74;
        let card_gap = 12;
        let card_w = (cw - card_gap * 3) / 4; // 162px

        let gpu_val = format!("{} • {}GB", state.hw.short_gpu_name(), state.hw.vram_gb_rounded());
        let cpu_raw = state.hw.short_cpu_name();
        let cpu_trim = cpu_raw
            .strip_prefix("AMD ")
            .or_else(|| cpu_raw.strip_prefix("Intel "))
            .unwrap_or(&cpu_raw);
        let cpu_val = format!("{cpu_trim} • {}GB", state.hw.total_ram_gb_rounded());
        let disp_val = format!("{}×{} @ {}Hz", state.hw.display_w, state.hw.display_h, state.hw.display_hz);

        let (status_val, status_col) = if !state.path_valid {
            (tr(lang, "Select Folder"), pal.warning)
        } else if state.optiscaler_detected.is_some() {
            (tr(lang, "OptiScaler Safe"), pal.accent_2)
        } else if state.mod_menu_only && !state.is_lmb() {
            (tr(lang, "F4-Only Active"), pal.accent_2)
        } else if state.already_installed {
            (tr(lang, "Installed • Ready"), pal.success)
        } else {
            (tr(lang, "Ready to Install"), pal.success)
        };

        let cpu_badge = if state.hw.is_ryzen_or_amd_cpu {
            "Ryzen CCD"
        } else if state.hw.is_intel_hybrid_cpu {
            "Hybrid"
        } else {
            tr(lang, "Optimized")
        };
        let disp_badge = if state.hw.display_hz >= 120 {
            tr(lang, "High-Refresh")
        } else {
            tr(lang, "Standard")
        };

        let card_bgs = [pal.stat_gpu_bg, pal.stat_cpu_bg, pal.stat_disp_bg, pal.stat_status_bg];
        let plush_card_bots = [
            Rgba::new(70, 36, 102, 255),
            Rgba::new(46, 82, 42, 255),
            Rgba::new(44, 24, 68, 255),
            Rgba::new(16, 48, 108, 255),
        ];
        let card_borders = if pal.is_plush {
            [
                Rgba::new(172, 118, 224, 220),
                Rgba::new(124, 186, 112, 220),
                Rgba::new(146, 102, 192, 215),
                Rgba::new(88, 158, 246, 225),
            ]
        } else {
            [
                pal.border,
                pal.border,
                pal.border,
                with_alpha(status_col, 130),
            ]
        };

        for idx in 0..4 {
            let x = cx + idx as i32 * (card_w + card_gap);
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            if pal.is_plush {
                fill_plush_pillow(
                    &mut c,
                    UiRect::new(x, row2_y, card_w, card_h),
                    theme::RADIUS_CARD,
                    card_bgs[idx],
                    plush_card_bots[idx],
                    card_borders[idx],
                    64,
                    true,
                );
            } else if pal.is_cyber_violet {
                fill_cyber_glass_card(
                    &mut c,
                    UiRect::new(x, row2_y, card_w, card_h),
                    theme::RADIUS_CARD,
                    Rgba::new(22, 19, 34, 240),
                    Rgba::new(12, 10, 20, 245),
                    if idx == 3 { with_alpha(status_col, 110) } else { pal.border },
                    Rgba::new(0, 0, 0, 0),
                );
                if idx == 0 || idx == 1 {
                    let frac = if idx == 0 {
                        (state.hw.vram_mb.max(4096) as f32 / 24576.0).clamp(0.25, 0.92)
                    } else {
                        (state.hw.total_ram_gb_rounded() as f32 / 64.0).clamp(0.25, 0.92)
                    };
                    c.fill_rounded_rect(x + 12, row2_y + card_h - 11, card_w - 24, 4, 2, Rgba::new(30, 25, 48, 230));
                    c.fill_rounded_h_gradient_3(
                        x + 12,
                        row2_y + card_h - 11,
                        ((card_w - 24) as f32 * frac).round() as i32,
                        4,
                        2,
                        Rgba::new(146, 82, 255, 255),
                        Rgba::new(182, 124, 255, 255),
                        Rgba::new(134, 70, 242, 255),
                    );
                }
            } else {
                c.draw_soft_shadow(x, row2_y, card_w, card_h, theme::RADIUS_CARD, 45);
                c.fill_rounded_rect(x, row2_y, card_w, card_h, theme::RADIUS_CARD, card_bgs[idx]);
                c.stroke_rounded_rect(x, row2_y, card_w, card_h, theme::RADIUS_CARD, card_borders[idx]);
                c.fill_rect(x + 12, row2_y + 1, card_w - 24, 1, Rgba::new(255, 255, 255, 28));
            }
            let ic_col = if pal.is_plush {
                match idx {
                    0 => Rgba::new(236, 218, 255, 245),
                    1 => Rgba::new(220, 248, 212, 245),
                    2 => Rgba::new(226, 212, 248, 245),
                    _ => Rgba::new(108, 232, 222, 255),
                }
            } else if idx == 3 {
                status_col
            } else {
                pal.accent_2
            };
            match idx {
                0 => {
                    draw_icon_gpu(&mut c, x + 12, row2_y + 12, ic_col);
                    if !pal.is_cyber_violet {
                        // Mini live VRAM bar next to GPU title
                        let vram_frac = (state.hw.vram_mb.max(4096) as f32 / 24576.0).clamp(0.18, 1.0);
                        c.fill_rounded_rect(
                            x + 92,
                            row2_y + 17,
                            56,
                            6,
                            3,
                            if pal.is_plush { Rgba::new(42, 20, 62, 225) } else { pal.well_bg },
                        );
                        c.fill_rounded_rect(
                            x + 92,
                            row2_y + 17,
                            (56.0 * vram_frac).round() as i32,
                            6,
                            3,
                            if pal.is_plush { Rgba::new(236, 224, 255, 255) } else { pal.accent_2 },
                        );
                    }
                }
                1 => draw_icon_cpu(&mut c, x + 12, row2_y + 12, ic_col),
                2 => draw_icon_display(&mut c, x + 12, row2_y + 13, ic_col),
                _ => draw_icon_shield(&mut c, x + 12, row2_y + 12, ic_col),
            }
        }

        // Card 0 text (GPU)
        self.draw_text(cx + 34, row2_y + 13, cx + 90, FontRole::MonoBold, 11, tr(lang, "GPU"), pal.text_primary);
        let gpx = if self.measure(FontRole::UiMed, 12, &gpu_val) > card_w - 20 { 11 } else { 12 };
        self.draw_text(
            cx + 12,
            row2_y + 42,
            cx + card_w - 8,
            FontRole::UiMed,
            gpx,
            &gpu_val,
            if pal.is_plush { Rgba::new(240, 232, 255, 245) } else { pal.text_secondary },
        );

        // Card 1 text (CPU & RAM)
        let x1 = cx + card_w + card_gap;
        let b1_w = (self.measure(FontRole::UiReg, 8, cpu_badge) + 8).min(52);
        let b1_x = x1 + card_w - b1_w - 6;
        let cpu_hdr = tr(lang, "CPU & RAM");
        let cpu_avail = b1_x - (x1 + 32) - 3;
        let cpu_hdr_px = if self.measure(FontRole::MonoBold, 11, cpu_hdr) <= cpu_avail {
            11
        } else if self.measure(FontRole::MonoBold, 10, cpu_hdr) <= cpu_avail {
            10
        } else {
            9
        };
        self.draw_text_ellipsis(x1 + 32, row2_y + 13 + (11 - cpu_hdr_px) / 2, b1_x - 3, FontRole::MonoBold, cpu_hdr_px, cpu_hdr, pal.text_primary);
        {
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            c.fill_rounded_rect(
                b1_x,
                row2_y + 12,
                b1_w,
                16,
                4,
                if pal.is_plush { Rgba::new(40, 74, 38, 225) } else { with_alpha(pal.well_bg, 210) },
            );
            c.stroke_rounded_rect(
                b1_x,
                row2_y + 12,
                b1_w,
                16,
                4,
                if pal.is_plush { Rgba::new(132, 192, 118, 170) } else { with_alpha(pal.border, 140) },
            );
        }
        self.draw_text(
            b1_x + 4,
            row2_y + 15,
            b1_x + b1_w - 2,
            FontRole::UiReg,
            8,
            cpu_badge,
            if pal.is_plush { Rgba::new(224, 248, 218, 245) } else { pal.text_secondary },
        );
        let cpx = if self.measure(FontRole::UiMed, 12, &cpu_val) > card_w - 20 { 11 } else { 12 };
        self.draw_text(
            x1 + 12,
            row2_y + 42,
            x1 + card_w - 8,
            FontRole::UiMed,
            cpx,
            &cpu_val,
            if pal.is_plush { Rgba::new(232, 248, 226, 245) } else { pal.text_secondary },
        );

        // Card 2 text (DISPLAY)
        let x2 = cx + 2 * (card_w + card_gap);
        let b2_w = (self.measure(FontRole::UiReg, 8, disp_badge) + 8).min(60);
        let b2_x = x2 + card_w - b2_w - 6;
        let disp_hdr = tr(lang, "DISPLAY");
        let disp_avail = b2_x - (x2 + 32) - 3;
        let disp_hdr_px = if self.measure(FontRole::MonoBold, 11, disp_hdr) <= disp_avail {
            11
        } else if self.measure(FontRole::MonoBold, 10, disp_hdr) <= disp_avail {
            10
        } else {
            9
        };
        self.draw_text_ellipsis(x2 + 32, row2_y + 13 + (11 - disp_hdr_px) / 2, b2_x - 3, FontRole::MonoBold, disp_hdr_px, disp_hdr, pal.text_primary);
        {
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            c.fill_rounded_rect(
                b2_x,
                row2_y + 12,
                b2_w,
                16,
                4,
                if pal.is_plush { Rgba::new(98, 56, 134, 225) } else { with_alpha(pal.well_bg, 210) },
            );
            c.stroke_rounded_rect(
                b2_x,
                row2_y + 12,
                b2_w,
                16,
                4,
                if pal.is_plush { Rgba::new(168, 122, 212, 175) } else { with_alpha(pal.border, 140) },
            );
        }
        self.draw_text(
            b2_x + 4,
            row2_y + 15,
            b2_x + b2_w - 2,
            FontRole::UiReg,
            8,
            disp_badge,
            if pal.is_plush { Rgba::new(238, 224, 255, 245) } else { pal.text_secondary },
        );
        let dpx = if self.measure(FontRole::UiMed, 12, &disp_val) > card_w - 20 { 11 } else { 12 };
        self.draw_text(
            x2 + 12,
            row2_y + 42,
            x2 + card_w - 8,
            FontRole::UiMed,
            dpx,
            &disp_val,
            if pal.is_plush { Rgba::new(236, 228, 252, 245) } else { pal.text_secondary },
        );

        // Card 3 text (STATUS)
        let x3 = cx + 3 * (card_w + card_gap);
        self.draw_text(x3 + 34, row2_y + 13, x3 + card_w - 10, FontRole::MonoBold, 11, tr(lang, "STATUS"), pal.text_primary);
        self.draw_text(x3 + 12, row2_y + 42, x3 + card_w - 8, FontRole::UiBold, 13, status_val, status_col);

        // =========================================================================
        // 3. FOLDER LOCATION CARD (y = 216..316, h = 100)
        // =========================================================================
        let dz_y = 216;
        let dz_h = 100;
        let dz_border = if state.dropzone_hover {
            pal.accent_2
        } else if pal.is_plush {
            Rgba::new(152, 102, 204, 195)
        } else if state.path_valid {
            pal.border
        } else {
            with_alpha(pal.warning, 160)
        };
        {
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            if pal.is_plush {
                let dz_rc = UiRect::new(cx, dz_y, cw, dz_h);
                // Thick lush purple-lavender plush fur framing the Folder Location card
                draw_fur_trim(
                    &mut c,
                    dz_rc,
                    Rgba::new(118, 72, 168, 230),
                    Rgba::new(224, 194, 248, 200),
                    29,
                );
                fill_plush_pillow(
                    &mut c,
                    dz_rc,
                    theme::RADIUS_CARD,
                    if state.dropzone_hover {
                        Rgba::new(76, 42, 112, 255)
                    } else {
                        pal.folder_card_bg
                    },
                    Rgba::new(34, 16, 54, 255),
                    dz_border,
                    50,
                    true,
                );
            } else {
                c.fill_rounded_rect(
                    cx,
                    dz_y,
                    cw,
                    dz_h,
                    theme::RADIUS_CARD,
                    if state.dropzone_hover { with_alpha(pal.accent, 28) } else { pal.card_bg },
                );
                c.stroke_rounded_rect(cx, dz_y, cw, dz_h, theme::RADIUS_CARD, dz_border);
            }
            // Folder icon next to header
            draw_icon_folder(
                &mut c,
                cx + 14,
                dz_y + 12,
                if pal.is_plush { Rgba::new(224, 210, 246, 235) } else { pal.text_secondary },
            );
            // Recessed input well behind native Win32 EDIT control
            let well_rc = UiRect::new(PATH_EDIT_X - 6, PATH_EDIT_Y - 4, PATH_EDIT_W + 12, PATH_EDIT_H + 8);
            c.fill_rounded_rect(well_rc.x, well_rc.y, well_rc.w, well_rc.h, theme::RADIUS_CONTROL, pal.well_bg);
            if pal.is_plush {
                // Subtle top inner shadow for deep recessed look
                c.fill_rect(well_rc.x + 4, well_rc.y + 1, well_rc.w - 8, 2, Rgba::new(4, 2, 12, 165));
                c.stroke_rounded_rect(well_rc.x, well_rc.y, well_rc.w, well_rc.h, theme::RADIUS_CONTROL, Rgba::new(112, 74, 158, 160));
            } else {
                c.stroke_rounded_rect(well_rc.x, well_rc.y, well_rc.w, well_rc.h, theme::RADIUS_CONTROL, pal.border);
            }
        }
        self.draw_text(
            cx + 36,
            dz_y + 12,
            cx + 340,
            FontRole::MonoBold,
            11,
            if state.is_lmb() {
                tr(lang, "LARP-MORE-BETTER FOLDER LOCATION")
            } else if state.is_bogdy() {
                tr(lang, "VICTORY BOGDY FOLDER LOCATION")
            } else if state.is_vodka() {
                tr(lang, "VODKA FOLDER LOCATION")
            } else {
                tr(lang, "LARP FOLDER LOCATION")
            },
            pal.text_primary,
        );

        let (vp_txt, vp_col) = if state.path_valid {
            (
                if state.is_lmb() {
                    tr(lang, "Valid LMB v0.8.1 • Verified")
                } else if state.is_bogdy() {
                    tr(lang, "Valid VIctory Bogdy • Verified")
                } else if state.is_vodka() {
                    tr(lang, "Valid VODKA Folder • Verified")
                } else {
                    tr(lang, "Valid Larp Folder • Verified")
                },
                pal.success,
            )
        } else {
            (
                if state.is_lmb() {
                    tr(lang, "Select LMB folder (larp-launcher.exe)")
                } else if state.is_bogdy() {
                    tr(lang, "Select Bogdy folder (victory-amd.exe)")
                } else if state.is_vodka() {
                    tr(lang, "Select VODKA folder containing vodka.exe")
                } else {
                    tr(lang, "Select Larp folder containing bin\\larp.exe")
                },
                pal.warning,
            )
        };
        let vpw = (self.measure(FontRole::MonoBold, 10, vp_txt) + 28).min(300);
        let vpx = cx + cw - vpw - 14;
        {
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            if pal.is_plush && state.path_valid {
                fill_plush_pillow(
                    &mut c,
                    UiRect::new(vpx, dz_y + 9, vpw, 20),
                    10,
                    Rgba::new(66, 148, 76, 255),
                    Rgba::new(34, 88, 48, 255),
                    Rgba::new(134, 218, 138, 195),
                    64,
                    false,
                );
                c.fill_circle_aa((vpx + 11) as f32, (dz_y + 19) as f32, 4.4, Rgba::new(124, 242, 140, 240));
                draw_line_aa(&mut c, (vpx + 9) as f32, (dz_y + 19) as f32, (vpx + 11) as f32, (dz_y + 21) as f32, 0.7, Rgba::new(16, 52, 24, 255));
                draw_line_aa(&mut c, (vpx + 11) as f32, (dz_y + 21) as f32, (vpx + 13) as f32, (dz_y + 17) as f32, 0.7, Rgba::new(16, 52, 24, 255));
            } else {
                c.fill_rounded_rect(vpx, dz_y + 9, vpw, 20, 10, with_alpha(vp_col, 32));
                c.stroke_rounded_rect(vpx, dz_y + 9, vpw, 20, 10, with_alpha(vp_col, 130));
                c.fill_circle_aa((vpx + 11) as f32, (dz_y + 19) as f32, 3.0, vp_col);
            }
        }
        self.draw_text(
            vpx + 20,
            dz_y + 13,
            vpx + vpw - 6,
            FontRole::MonoBold,
            10,
            vp_txt,
            if pal.is_plush && state.path_valid { Rgba::new(240, 255, 242, 255) } else { vp_col },
        );

        if draw_path_text {
            let bogdy_placeholder = if state.bogdy_version.is_empty() {
                "D:\\VIctoryBogdy\\v3.1.1".to_owned()
            } else {
                format!("D:\\VIctoryBogdy\\{}", state.bogdy_version)
            };
            let shown = if state.larp_path_text.is_empty() {
                if state.is_lmb() {
                    "D:\\GTA VI v1.0.2.1\\LarpMoreBetter"
                } else if state.is_bogdy() {
                    bogdy_placeholder.as_str()
                } else if state.is_vodka() {
                    "D:\\Games\\GTA VI\\vodka-win64"
                } else {
                    "D:\\Games\\GTA VI\\Larp"
                }
            } else {
                state.larp_path_text.as_str()
            };
            self.draw_text(
                PATH_EDIT_X + 2,
                PATH_EDIT_Y + 5,
                PATH_EDIT_X + PATH_EDIT_W - 4,
                FontRole::MonoReg,
                13,
                shown,
                pal.text_primary,
            );
        }

        let browse_x = PATH_EDIT_X + PATH_EDIT_W + 16;
        let browse_w = (cx + cw - 14) - browse_x;
        let browse_rc = UiRect::new(browse_x, PATH_EDIT_Y - 4, browse_w, PATH_EDIT_H + 8);
        state.hit_rects.push((browse_rc, HitId::BtnBrowse));
        if pal.is_plush {
            let hov = state.hover_id == HitId::BtnBrowse;
            let prs = state.pressed_id == HitId::BtnBrowse;
            {
                let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
                let top_c = if prs {
                    Rgba::new(98, 56, 138, 255)
                } else if hov {
                    Rgba::new(110, 66, 152, 255)
                } else {
                    Rgba::new(88, 52, 124, 255)
                };
                fill_plush_pillow(
                    &mut c,
                    browse_rc,
                    theme::RADIUS_CONTROL,
                    top_c,
                    Rgba::new(56, 30, 82, 255),
                    if hov || prs { Rgba::new(204, 156, 248, 225) } else { Rgba::new(146, 102, 188, 195) },
                    58,
                    false,
                );
                draw_icon_folder(&mut c, browse_rc.x + 10, browse_rc.y + (browse_rc.h - 14) / 2, Rgba::new(238, 226, 255, 240));
            }
            let lbl = tr(lang, "Browse Folder...");
            let mut px = 11;
            let mut tw = self.measure(FontRole::UiBold, px, lbl);
            while px > 9 && tw > browse_rc.w - 34 {
                px -= 1;
                tw = self.measure(FontRole::UiBold, px, lbl);
            }
            self.draw_text_ellipsis(
                browse_rc.x + 28,
                browse_rc.y + (browse_rc.h - px) / 2 - 2,
                browse_rc.x + browse_rc.w - 6,
                FontRole::UiBold,
                px,
                lbl,
                pal.text_primary,
            );
        } else {
            self.draw_themed_button(
                browse_rc,
                tr(lang, "Browse Folder..."),
                pal.accent_2,
                pal.card_alt,
                pal.text_primary,
                state.hover_id == HitId::BtnBrowse,
                state.pressed_id == HitId::BtnBrowse,
            );
        }

        let info_msg = if state.optiscaler_detected.is_some() {
            tr(
                lang,
                "OptiScaler / AMDNR detected — Installs Full Booster + Trainer via mods\\M0ModMenu.dll ([Home] Boost, [Insert] free!).",
            )
        } else if state.is_lmb() {
            tr(
                lang,
                "LMB-native mods\\M0ModMenu.dll ([F4] Trainer) • Syncs lmb.toml (Beer RR + Crisp RT • preserves D: cache).",
            )
        } else if state.is_bogdy() {
            if state.mod_menu_only {
                tr(
                    lang,
                    "Preserves dxgi.dll as dxgi_chain.dll (Bogdy F4-Only — leaves ENV_AMD.ps1 & settings.ini untouched).",
                )
            } else if state.bogdy_streamline_shield {
                tr(
                    lang,
                    "Streamline Shield ON (No FG fallback) • Syncs settings.ini & ENV_AMD.ps1 (preserves D: cache).",
                )
            } else {
                tr(
                    lang,
                    "VODKA 6-DLL DLSS FG + 1:1 Swapchain • Syncs settings.ini & ENV_AMD.ps1 (preserves D: cache).",
                )
            }
        } else if state.is_vodka() {
            if state.mod_menu_only {
                tr(
                    lang,
                    "Preserves existing dxgi.dll as dxgi_chain.dll (VODKA F4-Only — leaves VODKA config untouched).",
                )
            } else {
                tr(
                    lang,
                    "Preserves dxgi.dll as dxgi_chain.dll • Syncs VODKA settings.ini & launcher-config.json (never writes options.ini).",
                )
            }
        } else if state.mod_menu_only {
            tr(
                lang,
                "Preserves any existing dxgi.dll as dxgi_chain.dll (leaves options.ini untouched).",
            )
        } else {
            tr(
                lang,
                "Preserves any existing dxgi.dll as dxgi_chain.dll and auto-repairs Larp options.ini.",
            )
        };
        {
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            draw_icon_info(
                &mut c,
                cx + 18,
                dz_y + 84,
                if pal.is_plush { Rgba::new(196, 176, 224, 210) } else { pal.text_muted },
            );
        }
        self.draw_text(
            cx + 30,
            dz_y + 78,
            cx + cw - 14,
            FontRole::UiReg,
            11,
            info_msg,
            if state.optiscaler_detected.is_some() {
                pal.accent_2
            } else if pal.is_plush {
                Rgba::new(204, 188, 228, 225)
            } else {
                pal.text_muted
            },
        );

        // =========================================================================
        // 4. PERFORMANCE PRESET & DIRECT LAUNCH BENTO PAIR (y = 324..462, h = 138)
        // =========================================================================
        let row3_y = 324;
        let row3_h = 138;
        let left_w = 446;
        let right_x = cx + left_w + 12;
        let right_w = cw - left_w - 12; // 226px

        // Left Card: Performance Preset (Deep Midnight Navy Plush Pillow in Monster Plush)
        // On LMB, mod_menu_only=true keeps M0 in mods\M0ModMenu.dll, while lmb.toml presets remain fully active.
        let f4_only_ui = state.mod_menu_only && !state.is_lmb();
        {
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            let brd = if f4_only_ui {
                with_alpha(pal.accent, 165)
            } else if state.preset_dirty {
                with_alpha(pal.warning, 165)
            } else {
                pal.border
            };
            if pal.is_plush {
                fill_plush_pillow(
                    &mut c,
                    UiRect::new(cx, row3_y, left_w, row3_h),
                    theme::RADIUS_CARD,
                    Rgba::new(22, 42, 78, 255),
                    Rgba::new(12, 24, 48, 255),
                    brd,
                    48,
                    true,
                );
            } else {
                c.fill_rounded_rect(cx, row3_y, left_w, row3_h, theme::RADIUS_CARD, pal.card_bg);
                c.stroke_rounded_rect(cx, row3_y, left_w, row3_h, theme::RADIUS_CARD, brd);
            }
            draw_icon_gauge(&mut c, cx + 16, row3_y + 10, pal.text_secondary);
        }
        let preset_hdr = if f4_only_ui {
            tr(lang, "MOD MENU [F4] ONLY")
        } else {
            tr(lang, "PERFORMANCE PRESET")
        };

        // Top-right pill inside Preset card header (non-clickable lmb.toml badge on LMB; F4 Only toggle elsewhere)
        let f4_pill_rc = UiRect::new(cx + left_w - 94, row3_y + 7, 82, 20);
        if state.is_lmb() {
            {
                let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
                c.fill_rounded_rect(
                    f4_pill_rc.x,
                    f4_pill_rc.y,
                    f4_pill_rc.w,
                    f4_pill_rc.h,
                    10,
                    with_alpha(pal.success, 28),
                );
                c.stroke_rounded_rect(
                    f4_pill_rc.x,
                    f4_pill_rc.y,
                    f4_pill_rc.w,
                    f4_pill_rc.h,
                    10,
                    with_alpha(pal.success, 140),
                );
            }
            let badge_lbl = "lmb.toml";
            let bw = self.measure(FontRole::MonoBold, 9, badge_lbl);
            self.draw_text(
                f4_pill_rc.x + ((f4_pill_rc.w - bw) / 2).max(4),
                f4_pill_rc.y + 4,
                f4_pill_rc.x + f4_pill_rc.w - 3,
                FontRole::MonoBold,
                9,
                badge_lbl,
                pal.success,
            );
        } else {
            state.hit_rects.push((f4_pill_rc, HitId::ToggleModMenuOnly));
            {
                let hov = state.hover_id == HitId::ToggleModMenuOnly;
                let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
                c.fill_rounded_rect(
                    f4_pill_rc.x,
                    f4_pill_rc.y,
                    f4_pill_rc.w,
                    f4_pill_rc.h,
                    10,
                    if state.mod_menu_only {
                        with_alpha(pal.accent, 64)
                    } else if pal.is_plush {
                        Rgba::new(12, 24, 48, 255)
                    } else {
                        pal.well_bg
                    },
                );
                c.stroke_rounded_rect(
                    f4_pill_rc.x,
                    f4_pill_rc.y,
                    f4_pill_rc.w,
                    f4_pill_rc.h,
                    10,
                    if state.mod_menu_only || hov { pal.accent_2 } else { pal.border },
                );
            }
            let f4_lbl = if state.mod_menu_only { tr(lang, "✓ F4 Only") } else { tr(lang, "F4 Only: OFF") };
            let f4_w = self.measure(FontRole::MonoBold, 9, f4_lbl);
            self.draw_text(
                f4_pill_rc.x + ((f4_pill_rc.w - f4_w) / 2).max(4),
                f4_pill_rc.y + 4,
                f4_pill_rc.x + f4_pill_rc.w - 3,
                FontRole::MonoBold,
                9,
                f4_lbl,
                if state.mod_menu_only { pal.accent_2 } else { pal.text_secondary },
            );
        }

        let hdr_max_x = f4_pill_rc.x - 8;
        let hdr_px = if self.measure(FontRole::MonoBold, 11, preset_hdr) > (hdr_max_x - (cx + 34)) { 10 } else { 11 };
        self.draw_text_ellipsis(
            cx + 34,
            row3_y + 10,
            hdr_max_x,
            FontRole::MonoBold,
            hdr_px,
            preset_hdr,
            if f4_only_ui { pal.accent_2 } else { pal.text_primary },
        );

        if f4_only_ui {
            let banner_rc = UiRect::new(cx + 14, row3_y + 38, left_w - 28, 74);
            {
                let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
                c.fill_rounded_rect(banner_rc.x, banner_rc.y, banner_rc.w, banner_rc.h, theme::RADIUS_CONTROL, with_alpha(pal.accent, 28));
                c.stroke_rounded_rect(banner_rc.x, banner_rc.y, banner_rc.w, banner_rc.h, theme::RADIUS_CONTROL, with_alpha(pal.accent_2, 150));
            }
            self.draw_text(
                banner_rc.x + 16,
                banner_rc.y + 18,
                banner_rc.x + banner_rc.w - 10,
                FontRole::UiBold,
                13,
                tr(lang, "Injects ONLY [F4] Trainer — skips Boost & INI"),
                pal.text_primary,
            );
            self.draw_text(
                banner_rc.x + 16,
                banner_rc.y + 40,
                banner_rc.x + banner_rc.w - 10,
                FontRole::UiReg,
                11,
                tr(lang, "Keeps [Insert] free for OptiScaler/ReShade • Click pill to switch"),
                pal.text_secondary,
            );
        } else {
            // Dedicated Wide Preset Selector Row: ‹ [Preset Name — 280px wide] › + Apply
            let prev_rc = UiRect::new(cx + 12, row3_y + 33, 28, 28);
            let name_rc = UiRect::new(prev_rc.x + 32, row3_y + 33, 280, 28);
            let next_rc = UiRect::new(name_rc.x + 284, row3_y + 33, 28, 28);
            let apply_rc = UiRect::new(next_rc.x + 32, row3_y + 33, 74, 28);
            state.hit_rects.push((prev_rc, HitId::BtnPresetPrev));
            state.hit_rects.push((name_rc, HitId::BtnPresetName));
            state.hit_rects.push((next_rc, HitId::BtnPresetNext));
            state.hit_rects.push((apply_rc, HitId::BtnPresetApply));

            let ctrl_well = if pal.is_plush { Rgba::new(14, 28, 54, 255) } else { pal.well_bg };
            self.draw_themed_button(
                prev_rc,
                "‹",
                pal.accent_2,
                ctrl_well,
                pal.text_primary,
                state.hover_id == HitId::BtnPresetPrev,
                state.pressed_id == HitId::BtnPresetPrev,
            );
            self.draw_themed_button(
                name_rc,
                i18n_setup::preset_name_for_hw(lang, state.selected_preset, &state.hw),
                if state.preset_dirty { pal.warning } else { pal.accent_2 },
                ctrl_well,
                pal.text_primary,
                state.hover_id == HitId::BtnPresetName,
                state.pressed_id == HitId::BtnPresetName,
            );
            self.draw_themed_button(
                next_rc,
                "›",
                pal.accent_2,
                ctrl_well,
                pal.text_primary,
                state.hover_id == HitId::BtnPresetNext,
                state.pressed_id == HitId::BtnPresetNext,
            );
            self.draw_themed_button(
                apply_rc,
                if state.preset_dirty { tr(lang, "Apply*") } else { tr(lang, "Apply") },
                if state.preset_dirty { pal.warning } else { pal.success },
                ctrl_well,
                pal.text_primary,
                state.hover_id == HitId::BtnPresetApply,
                state.pressed_id == HitId::BtnPresetApply,
            );

            // 4 Visual Preset Quick-Tiles below dedicated selector bar
            let tile_y = row3_y + 67;
            let tile_h = 46;
            let tile_gap = 6;
            let tile_w = (left_w - 24 - tile_gap * 3) / 4; // ~100px each
            let tiles = [
                (
                    HitId::PresetQuickAuto,
                    tr(lang, "Auto-Tune"),
                    tr(lang, "(Smart)"),
                    state.selected_preset == crate::ops::PresetChoice::SmartBalanced,
                    0u8,
                ),
                (
                    HitId::PresetQuickVisuals,
                    tr(lang, "Top Visuals"),
                    tr(lang, "(Ultra RT)"),
                    state.selected_preset == crate::ops::PresetChoice::MaxVisualsRt,
                    3u8,
                ),
                (
                    HitId::PresetQuickBalanced,
                    tr(lang, "Balanced"),
                    "(Series X)",
                    state.selected_preset == crate::ops::PresetChoice::SeriesXBalanced,
                    1u8,
                ),
                (
                    HitId::PresetQuickPerf,
                    tr(lang, "Max FPS"),
                    "(Series S)",
                    state.selected_preset == crate::ops::PresetChoice::MaxFpsSeriesS,
                    2u8,
                ),
            ];
            for (i, (hit, title, sub, active, icon_kind)) in tiles.iter().enumerate() {
                let tx = cx + 12 + i as i32 * (tile_w + tile_gap);
                let trc = UiRect::new(tx, tile_y, tile_w, tile_h);
                state.hit_rects.push((trc, *hit));
                let hov = state.hover_id == *hit;
                {
                    let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
                    if pal.is_plush {
                        if *active {
                            fill_plush_pillow(
                                &mut c,
                                trc,
                                theme::RADIUS_CONTROL,
                                Rgba::new(34, 96, 212, 255),
                                Rgba::new(16, 56, 146, 255),
                                Rgba::new(112, 186, 255, 240),
                                76,
                                false,
                            );
                        } else {
                            fill_plush_pillow(
                                &mut c,
                                trc,
                                theme::RADIUS_CONTROL,
                                if hov { Rgba::new(36, 58, 98, 255) } else { Rgba::new(28, 48, 84, 255) },
                                Rgba::new(18, 32, 60, 255),
                                if hov { pal.border_strong } else { Rgba::new(72, 102, 152, 190) },
                                46,
                                false,
                            );
                        }
                    } else if pal.is_cyber_violet {
                        if *active {
                            fill_cyber_glass_card(
                                &mut c,
                                trc,
                                theme::RADIUS_CONTROL,
                                Rgba::new(62, 28, 122, 245),
                                Rgba::new(26, 12, 54, 250),
                                Rgba::new(186, 126, 255, 250),
                                Rgba::new(139, 70, 255, 85),
                            );
                            c.fill_circle_aa((trc.x + trc.w - 11) as f32, (trc.y + 10) as f32, 5.2, Rgba::new(148, 86, 255, 235));
                            draw_line_aa(&mut c, (trc.x + trc.w - 13) as f32, (trc.y + 10) as f32, (trc.x + trc.w - 11) as f32, (trc.y + 12) as f32, 0.75, Rgba::new(255, 255, 255, 255));
                            draw_line_aa(&mut c, (trc.x + trc.w - 11) as f32, (trc.y + 12) as f32, (trc.x + trc.w - 8) as f32, (trc.y + 8) as f32, 0.75, Rgba::new(255, 255, 255, 255));
                        } else {
                            fill_cyber_glass_card(
                                &mut c,
                                trc,
                                theme::RADIUS_CONTROL,
                                if hov { Rgba::new(30, 24, 50, 240) } else { Rgba::new(19, 16, 30, 240) },
                                Rgba::new(13, 11, 22, 245),
                                if hov { pal.border_strong } else { pal.border },
                                Rgba::new(0, 0, 0, 0),
                            );
                        }
                    } else {
                        c.fill_rounded_rect(
                            trc.x,
                            trc.y,
                            trc.w,
                            trc.h,
                            theme::RADIUS_CONTROL,
                            if *active {
                                with_alpha(pal.cta_mid, 52)
                            } else if hov {
                                pal.card_alt
                            } else {
                                pal.well_bg
                            },
                        );
                        c.stroke_rounded_rect(
                            trc.x,
                            trc.y,
                            trc.w,
                            trc.h,
                            theme::RADIUS_CONTROL,
                            if *active {
                                pal.accent_2
                            } else if hov {
                                pal.border_strong
                            } else {
                                pal.border
                            },
                        );
                    }
                    let icx = trc.x + 12;
                    let icy = trc.y + trc.h / 2;
                    let icol = if *active { pal.text_primary } else { pal.text_secondary };
                    match icon_kind {
                        0 => draw_icon_bolt(&mut c, icx, icy, icol),
                        1 => draw_icon_scales(&mut c, icx, icy, icol),
                        3 => draw_icon_sparkle(&mut c, icx, icy, if *active { pal.text_primary } else { pal.accent_3 }),
                        _ => draw_icon_rocket(&mut c, icx, icy, icol),
                    }
                }
                self.draw_text_ellipsis(
                    trc.x + 22,
                    trc.y + 8,
                    trc.x + trc.w - 5,
                    FontRole::UiBold,
                    10,
                    title,
                    pal.text_primary,
                );
                self.draw_text_ellipsis(
                    trc.x + 22,
                    trc.y + 24,
                    trc.x + trc.w - 5,
                    FontRole::UiReg,
                    9,
                    sub,
                    if *active { pal.text_primary } else { pal.text_muted },
                );
            }
            {
                let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
                draw_icon_info(&mut c, cx + 18, row3_y + 124, pal.text_muted);
            }
            let summary =
                i18n_setup::preset_summary_for_hw(lang, state.selected_preset, &state.hw);
            self.draw_text_ellipsis(
                cx + 28,
                row3_y + 118,
                cx + left_w - 12,
                FontRole::UiReg,
                10,
                summary,
                pal.text_muted,
            );
        }

        // Right Card: Direct Launch (Deep Midnight Navy Plush Pillow in Monster Plush)
        {
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            if pal.is_plush {
                fill_plush_pillow(
                    &mut c,
                    UiRect::new(right_x, row3_y, right_w, row3_h),
                    theme::RADIUS_CARD,
                    Rgba::new(22, 42, 78, 255),
                    Rgba::new(12, 24, 48, 255),
                    pal.border,
                    48,
                    true,
                );
            } else {
                c.fill_rounded_rect(right_x, row3_y, right_w, row3_h, theme::RADIUS_CARD, pal.card_bg);
                c.stroke_rounded_rect(right_x, row3_y, right_w, row3_h, theme::RADIUS_CARD, pal.border);
            }
            draw_icon_rocket(&mut c, right_x + 18, row3_y + 16, pal.text_secondary);
        }
        self.draw_text(
            right_x + 30,
            row3_y + 10,
            right_x + right_w - 12,
            FontRole::MonoBold,
            11,
            tr(lang, "DIRECT LAUNCH"),
            pal.text_primary,
        );
        let lx_w = (right_w - 30) / 2;
        let (lx_rc, ls_rc) = if pal.is_cyber_violet {
            (
                UiRect::new(right_x + 12, row3_y + 38, right_w - 24, 32),
                UiRect::new(right_x + 12, row3_y + 74, right_w - 24, 30),
            )
        } else {
            (
                UiRect::new(right_x + 12, row3_y + 46, lx_w, 46),
                UiRect::new(right_x + 12 + lx_w + 6, row3_y + 46, lx_w, 46),
            )
        };
        state.hit_rects.push((lx_rc, HitId::BtnLaunchX));
        state.hit_rects.push((ls_rc, HitId::BtnLaunchS));
        let (l_lbl, r_lbl, l_hint) = if state.is_lmb() {
            (
                tr(lang, "▶ Direct Play"),
                tr(lang, "▶ LMB App"),
                tr(lang, "Instant LMB boot • Syncs lmb.toml"),
            )
        } else if state.is_bogdy() {
            (
                tr(lang, "▶ Direct Play"),
                tr(lang, "▶ Bogdy App"),
                tr(lang, "Instant NV boot • Zero shader re-scan"),
            )
        } else if state.is_vodka() {
            (
                tr(lang, "▶ VODKA App"),
                tr(lang, "▶ Direct Play"),
                tr(lang, "Or run vodka-launcher.exe"),
            )
        } else {
            (
                "▶ Series X",
                "▶ Series S",
                tr(lang, "Or use series-x / s.cmd"),
            )
        };
        if pal.is_cyber_violet {
            self.draw_plush_action_button(
                lx_rc,
                l_lbl,
                Rgba::new(146, 78, 255, 255),
                Rgba::new(92, 34, 198, 255),
                Rgba::new(196, 146, 255, 235),
                state.hover_id == HitId::BtnLaunchX,
                state.pressed_id == HitId::BtnLaunchX,
            );
            self.draw_themed_button(
                ls_rc,
                r_lbl,
                pal.accent_2,
                Rgba::new(18, 15, 30, 255),
                pal.text_primary,
                state.hover_id == HitId::BtnLaunchS,
                state.pressed_id == HitId::BtnLaunchS,
            );
        } else if pal.is_plush {
            // Left button: Rich glossy magenta-purple pillow; Right button: Deep navy pillow
            self.draw_plush_action_button(
                lx_rc,
                l_lbl,
                Rgba::new(112, 40, 142, 255),
                Rgba::new(66, 20, 92, 255),
                Rgba::new(192, 114, 232, 215),
                state.hover_id == HitId::BtnLaunchX,
                state.pressed_id == HitId::BtnLaunchX,
            );
            self.draw_plush_action_button(
                ls_rc,
                r_lbl,
                Rgba::new(26, 52, 102, 255),
                Rgba::new(14, 30, 64, 255),
                Rgba::new(82, 134, 212, 205),
                state.hover_id == HitId::BtnLaunchS,
                state.pressed_id == HitId::BtnLaunchS,
            );
        } else {
            self.draw_themed_button(
                lx_rc,
                l_lbl,
                if state.path_valid { pal.accent_2 } else { pal.text_muted },
                pal.card_alt,
                pal.text_primary,
                state.hover_id == HitId::BtnLaunchX,
                state.pressed_id == HitId::BtnLaunchX,
            );
            self.draw_themed_button(
                ls_rc,
                r_lbl,
                if state.path_valid { pal.accent_3 } else { pal.text_muted },
                pal.well_bg,
                pal.text_primary,
                state.hover_id == HitId::BtnLaunchS,
                state.pressed_id == HitId::BtnLaunchS,
            );
        }
        {
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            draw_icon_info(&mut c, right_x + 16, row3_y + 120, pal.text_muted);
        }
        self.draw_text(
            right_x + 28,
            row3_y + 114,
            right_x + right_w - 10,
            FontRole::UiReg,
            10,
            l_hint,
            pal.text_muted,
        );

        // =========================================================================
        // 5. FULL-WIDTH PRIMARY ACTION CTA & DLSS 5 / FSR SHIELD BAR (y = 472..590)
        // =========================================================================
        let dock_y = 472;
        if state.download.active {
            let dock_h = 90;
            let frac = state.dl_progress_t.clamp(0.0, 1.0);
            let pct = (frac * 100.0).round() as u32;
            {
                let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
                if pal.is_plush {
                    fill_plush_pillow(
                        &mut c,
                        UiRect::new(cx, dock_y, cw, dock_h),
                        theme::RADIUS_CARD,
                        Rgba::new(24, 46, 86, 255),
                        Rgba::new(14, 28, 56, 255),
                        pal.border_strong,
                        50,
                        true,
                    );
                } else {
                    c.fill_rounded_rect(cx, dock_y, cw, dock_h, theme::RADIUS_CARD, pal.card_bg);
                    c.stroke_rounded_rect(cx, dock_y, cw, dock_h, theme::RADIUS_CARD, pal.border_strong);
                }
                let pulse = 0.65 + 0.35 * (state.anim_clock * 5.0).sin();
                c.fill_circle_aa((cx + 22) as f32, (dock_y + 22) as f32, 4.0, scale_alpha(pal.accent_2, pulse));
                let bx = cx + 16;
                let by = dock_y + 42;
                let bw = cw - 32;
                c.fill_rounded_rect(bx, by, bw, 9, 4, pal.well_bg);
                let fill_w = ((bw as f32) * frac).round() as i32;
                if fill_w >= 4 {
                    c.fill_rounded_h_gradient_3(bx, by, fill_w, 9, 4, pal.cta_left, pal.cta_mid, pal.cta_right);
                }
            }
            let dl_kind = state.download.kind;
            let is_fsr_dl = dl_kind == crate::ui_state::DownloadKind::AmdFsr240;
            let is_amdnr_dl = dl_kind == crate::ui_state::DownloadKind::AmdnrLauncher;
            let is_self_upd = dl_kind == crate::ui_state::DownloadKind::M0SelfUpdate;
            let stage_title: String = if is_self_upd {
                let tag = if state.self_update_tag.is_empty() { "latest" } else { state.self_update_tag.as_str() };
                i18n_setup::fmt_self_upd_stage(lang, &state.download.stage, tag)
            } else if is_amdnr_dl {
                if state.download.stage.eq_ignore_ascii_case("Verifying") {
                    tr(lang, "Verifying SHA-256 of Official AMDNR Launcher...").to_owned()
                } else {
                    tr(lang, "Downloading Official AMDNR Launcher (Mochi + XeFG 6x)...").to_owned()
                }
            } else if is_fsr_dl {
                if state.download.stage.eq_ignore_ascii_case("Verifying") {
                    tr(lang, "Verifying SHA-256 & Installing AMD FSR 4.1.2 (SDK 2.4.0)...").to_owned()
                } else {
                    tr(lang, "Downloading AMD FSR 4.1.2 + FG 4.0.2 (SDK 2.4.0)...").to_owned()
                }
            } else if state.download.stage.eq_ignore_ascii_case("Verifying") {
                tr(lang, "Verifying SHA-256 of Official NeuralScreen v2.7.1...").to_owned()
            } else if state.download.stage.eq_ignore_ascii_case("Extracting") {
                tr(lang, "SHA-256 Verified • Extracting 5 Native DLLs...").to_owned()
            } else {
                tr(lang, "Downloading Official NeuralScreen v2.7.1 (DLSS 5)...").to_owned()
            };
            self.draw_text(cx + 34, dock_y + 14, cx + cw - 74, FontRole::UiBold, 13, &stage_title, pal.text_primary);
            let pct_s = format!("{pct}%");
            self.draw_text_right(cx + cw - 16, dock_y + 14, cx + cw - 90, FontRole::MonoBold, 14, &pct_s, pal.accent_2);
            let done_mb = state.download.done_bytes as f64 / (1024.0 * 1024.0);
            let tot_mb = if state.download.total_bytes > 0 {
                state.download.total_bytes as f64 / (1024.0 * 1024.0)
            } else if is_self_upd {
                9.0
            } else if is_amdnr_dl {
                (m0_mod_menu::amd_support::AMDNR_LAUNCHER_SIZE as f64) / (1024.0 * 1024.0)
            } else if is_fsr_dl {
                83.3
            } else {
                218.7
            };
            let mb_txt = format!("{done_mb:.1} / {tot_mb:.1} MB");
            self.draw_text(cx + 16, dock_y + 62, cx + 260, FontRole::MonoReg, 12, &mb_txt, pal.text_secondary);
            let rate_txt = if state.download.speed_mbps > 0.05 {
                i18n_setup::fmt_download_speed(lang, state.download.speed_mbps, state.download.eta_secs)
            } else {
                tr(lang, "Connecting to GitHub CDN...").to_owned()
            };
            self.draw_text_right(cx + cw - 16, dock_y + 62, cx + 230, FontRole::MonoReg, 12, &rate_txt, pal.text_muted);
        } else {
            // Monster Plush CTA is slightly taller (60px) to cradle the grinning monster mouth & lower plush lip
            let pri_h = if pal.is_plush { 60 } else { 50 };
            let pri_rc = UiRect::new(cx, dock_y, cw, pri_h);
            state.hit_rects.push((pri_rc, HitId::BtnInstallPrimary));
            let pri_hov = state.hover_id == HitId::BtnInstallPrimary;
            let pri_prs = state.pressed_id == HitId::BtnInstallPrimary;
            let pri_label = if state.mod_menu_only && !state.is_lmb() {
                if state.already_installed {
                    tr(lang, "UPDATE F4 MOD MENU ONLY")
                } else {
                    tr(lang, "INSTALL F4 MOD MENU ONLY")
                }
            } else if state.is_lmb() {
                if state.already_installed {
                    tr(lang, "UPDATE M0 FOR LMB")
                } else {
                    tr(lang, "INSTALL M0 FOR LMB")
                }
            } else if state.is_bogdy() {
                if state.already_installed {
                    tr(lang, "UPDATE M0 FOR BOGDY NV")
                } else {
                    tr(lang, "INSTALL M0 FOR BOGDY NV")
                }
            } else if state.is_vodka() {
                if state.already_installed {
                    tr(lang, "UPDATE M0 FOR VODKA")
                } else {
                    tr(lang, "INSTALL M0 FOR VODKA")
                }
            } else if state.already_installed {
                tr(lang, "UPDATE M0 MOD MENU")
            } else {
                tr(lang, "INSTALL M0 MOD MENU")
            };
            {
                let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
                if pal.is_plush {
                    // Lush purple-lavender fur tufts framing the entire primary CTA
                    draw_fur_trim(
                        &mut c,
                        pri_rc,
                        Rgba::new(118, 72, 168, 235),
                        Rgba::new(224, 194, 248, 205),
                        73,
                    );
                    let top_c = if pri_prs {
                        Rgba::new(26, 70, 154, 255)
                    } else if pri_hov {
                        Rgba::new(42, 106, 218, 255)
                    } else {
                        Rgba::new(34, 90, 194, 255)
                    };
                    let bot_c = if pri_prs {
                        Rgba::new(14, 40, 100, 255)
                    } else {
                        Rgba::new(18, 48, 118, 255)
                    };
                    fill_plush_pillow(
                        &mut c,
                        pri_rc,
                        10,
                        top_c,
                        bot_c,
                        Rgba::new(112, 178, 255, if pri_hov { 235 } else { 185 }),
                        74,
                        true,
                    );
                    // Signature Monster Mouth slit & ivory fangs integrated into the lower CTA lip!
                    draw_monster_teeth(&mut c, pri_rc, cx + cw / 2, pri_rc.y + pri_rc.h - 14);
                } else if pal.is_cyber_violet {
                    let bright = if pri_prs { 0.88 } else if pri_hov { 1.08 } else { 1.0 };
                    fill_cyber_violet_cta(&mut c, pri_rc, theme::RADIUS_CONTROL, bright);
                } else {
                    c.draw_soft_shadow(pri_rc.x, pri_rc.y, pri_rc.w, pri_rc.h, theme::RADIUS_CONTROL, 65);
                    let bright = if pri_prs { 0.86 } else if pri_hov { 1.0 } else { 0.94 };
                    c.fill_rounded_h_gradient_3(
                        pri_rc.x,
                        pri_rc.y,
                        pri_rc.w,
                        pri_rc.h,
                        theme::RADIUS_CONTROL,
                        scale_alpha(pal.cta_left, bright),
                        scale_alpha(pal.cta_mid, bright),
                        scale_alpha(pal.cta_right, bright),
                    );
                    c.stroke_rounded_rect(
                        pri_rc.x,
                        pri_rc.y,
                        pri_rc.w,
                        pri_rc.h,
                        theme::RADIUS_CONTROL,
                        Rgba::new(255, 255, 255, if pri_hov { 145 } else { 52 }),
                    );
                }
            }
            let plw = self.measure(FontRole::Title, 17, pri_label);
            let txt_x = pri_rc.x + ((pri_rc.w - plw) / 2).max(28);
            let txt_y = if pal.is_plush { pri_rc.y + 12 } else { pri_rc.y + 15 };
            {
                let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
                draw_icon_download(&mut c, txt_x - 22, txt_y + 2, Rgba::new(255, 255, 255, 240));
            }
            self.draw_text(
                txt_x,
                txt_y,
                pri_rc.x + pri_rc.w - 38,
                FontRole::Title,
                17,
                pri_label,
                Rgba::new(255, 255, 255, 255),
            );
            self.draw_text_right(
                pri_rc.x + pri_rc.w - 18,
                txt_y,
                pri_rc.x + pri_rc.w - 40,
                FontRole::Title,
                16,
                "›",
                Rgba::new(255, 255, 255, 210),
            );

            // Clear Clickable Status & Download Action Bar (DLSS 5 for NVIDIA / FSR + AMDNR for AMD)
            let dl_y = if pal.is_plush { dock_y + 74 } else { dock_y + 62 };
            let dl_rc = UiRect::new(cx, dl_y, cw, 34);
            state.hit_rects.push((dl_rc, HitId::BtnDlss5));
            let dl_hov = state.hover_id == HitId::BtnDlss5;

            let (shield_txt, badge_opt, bar_col, is_ready): (&str, Option<&str>, Rgba, bool) =
                if let Some((ref msg, ok, _)) = state.status_banner {
                    (msg.as_str(), None, if ok { pal.success } else { pal.danger }, ok)
                } else if state.is_lmb() {
                    (
                        tr(lang, "LMB-native mods\\M0ModMenu.dll + lmb.toml presets (never touches bin\\dxgi.dll or options.ini)."),
                        Some(if state.lmb_rr_raw { tr(lang, "Beer RR ON") } else { tr(lang, "LMB Safe") }),
                        if state.lmb_rr_raw { pal.success } else { pal.accent_2 },
                        state.lmb_rr_raw,
                    )
                } else if state.mod_menu_only {
                    (
                        tr(lang, "F4-Only Mode: installs dxgi.dll + Trainer DB only (skips Boost, HUD, Governor, DLSS 5 & options.ini)."),
                        Some(tr(lang, "F4-Only")),
                        pal.accent_2,
                        false,
                    )
                } else if state.hw.is_nvidia {
                    if state.dlss5_ready && state.dlss5_update_required {
                        (
                            tr(lang, "DLSS 5 Neural Runtime  •  Update Required (v2.7.1 available, SHA-256)"),
                            Some(tr(lang, "↑ Update Required")),
                            pal.warning,
                            false,
                        )
                    } else if state.dlss5_ready {
                        (
                            tr(lang, "DLSS 5 Neural Runtime  •  Official NeuralScreen v2.7.1 (SHA-256 verified)"),
                            Some(tr(lang, "✓ DLSS 5 Installed")),
                            pal.success,
                            true,
                        )
                    } else {
                        (
                            tr(lang, "DLSS 5 Neural Runtime  •  Not Installed (Official NeuralScreen v2.7.1, SHA-256)"),
                            Some(tr(lang, "↓ Click to Download")),
                            pal.accent_2,
                            false,
                        )
                    }
                } else if state.fsr_update_required || state.amdnr_update_required {
                    let msg = if state.fsr_update_required && !state.amdnr_update_required {
                        tr(lang, "AMD FSR < 2.4.0  •  Update Required (FSR 4.1.2 + FG 4.0.2 available)")
                    } else if state.amdnr_update_required && !state.fsr_update_required {
                        tr(lang, "AMDNR Launcher Update Required  •  Click to Update")
                    } else {
                        tr(lang, "AMD FSR 4.1.2 + AMDNR  •  Update Required (Click to Update)")
                    };
                    (
                        msg,
                        Some(tr(lang, "↑ Update Required")),
                        pal.warning,
                        false,
                    )
                } else if state.fsr_latest_ready && state.amd_nr_backend.is_installed() {
                    (
                        tr(lang, "AMD FSR 4.1.2 + FG 4.0.2 & AMD DLSS 5 (AMDNR)  •  SHA-256 verified"),
                        Some(tr(lang, "✓ Installed")),
                        pal.success,
                        true,
                    )
                } else if state.fsr_latest_ready {
                    (
                        tr(lang, "AMD FSR 4.1.2 + FG 4.0.2 (SDK 2.4.0)  •  Ready (See Settings for AMDNR)"),
                        Some(tr(lang, "✓ FSR Installed")),
                        pal.success,
                        true,
                    )
                } else if state.amd_nr_backend.is_installed() {
                    (
                        tr(lang, "AMD DLSS 5 (AMDNR) Ready  •  Optional AMD FSR 4.1.2 + FG 4.0.2 (SDK 2.4.0)"),
                        Some(tr(lang, "↓ Click to Install FSR")),
                        pal.accent_2,
                        false,
                    )
                } else {
                    (
                        tr(lang, "AMD FSR 4.1.2 + FG 4.0.2 (SDK 2.4.0, SHA-256)  •  Not Installed"),
                        Some(tr(lang, "↓ Click to Install")),
                        pal.accent_2,
                        false,
                    )
                };

            let badge_w = badge_opt
                .map(|b| (self.measure(FontRole::MonoBold, 10, b) + 22).clamp(90, 176))
                .unwrap_or(0);
            let badge_rc = UiRect::new(dl_rc.x + dl_rc.w - badge_w - 8, dl_rc.y + 6, badge_w, 22);

            {
                let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
                if pal.is_plush {
                    let top_c = if is_ready {
                        Rgba::new(16, 46, 54, 245)
                    } else if dl_hov {
                        Rgba::new(28, 54, 104, 248)
                    } else {
                        Rgba::new(18, 36, 70, 245)
                    };
                    let bot_c = if is_ready {
                        Rgba::new(10, 30, 38, 248)
                    } else {
                        Rgba::new(12, 24, 48, 248)
                    };
                    fill_plush_pillow(
                        &mut c,
                        dl_rc,
                        theme::RADIUS_CONTROL,
                        top_c,
                        bot_c,
                        with_alpha(bar_col, if dl_hov { 225 } else { 130 }),
                        46,
                        false,
                    );
                } else if pal.is_cyber_violet {
                    let top_c = if is_ready {
                        Rgba::new(16, 40, 32, 240)
                    } else if dl_hov {
                        Rgba::new(42, 22, 78, 245)
                    } else {
                        Rgba::new(18, 15, 30, 242)
                    };
                    fill_cyber_glass_card(
                        &mut c,
                        dl_rc,
                        theme::RADIUS_CONTROL,
                        top_c,
                        Rgba::new(11, 10, 20, 246),
                        with_alpha(bar_col, if dl_hov { 225 } else { 135 }),
                        if dl_hov { with_alpha(bar_col, 48) } else { Rgba::new(0, 0, 0, 0) },
                    );
                } else {
                    let bg = if is_ready {
                        lerp_rgba(pal.card_bg, pal.success, if dl_hov { 0.16 } else { 0.10 })
                    } else if dl_hov {
                        with_alpha(bar_col, 32)
                    } else {
                        pal.card_bg
                    };
                    c.fill_rounded_rect(dl_rc.x, dl_rc.y, dl_rc.w, dl_rc.h, theme::RADIUS_CONTROL, bg);
                    c.stroke_rounded_rect(
                        dl_rc.x,
                        dl_rc.y,
                        dl_rc.w,
                        dl_rc.h,
                        theme::RADIUS_CONTROL,
                        with_alpha(bar_col, if dl_hov { 215 } else if is_ready { 145 } else { 95 }),
                    );
                }
                draw_icon_shield(&mut c, dl_rc.x + 12, dl_rc.y + 9, bar_col);
                if badge_opt.is_some() {
                    let p_bg = if is_ready {
                        with_alpha(pal.success, 44)
                    } else if dl_hov {
                        with_alpha(bar_col, 72)
                    } else {
                        with_alpha(bar_col, 42)
                    };
                    c.fill_rounded_rect(badge_rc.x, badge_rc.y, badge_rc.w, badge_rc.h, 7, p_bg);
                    c.stroke_rounded_rect(
                        badge_rc.x,
                        badge_rc.y,
                        badge_rc.w,
                        badge_rc.h,
                        7,
                        with_alpha(bar_col, if is_ready { 195 } else { 175 }),
                    );
                }
            }
            let text_max_x = if badge_opt.is_some() { badge_rc.x - 10 } else { dl_rc.x + dl_rc.w - 12 };
            self.draw_text_ellipsis(
                dl_rc.x + 34,
                dl_rc.y + 10,
                text_max_x,
                FontRole::UiMed,
                11,
                shield_txt,
                if is_ready || state.status_banner.is_some() { pal.text_primary } else { pal.text_secondary },
            );
            if let Some(b_txt) = badge_opt {
                let btw = self.measure(FontRole::MonoBold, 10, b_txt);
                self.draw_text(
                    badge_rc.x + ((badge_rc.w - btw) / 2).max(5),
                    badge_rc.y + 5,
                    badge_rc.x + badge_rc.w - 4,
                    FontRole::MonoBold,
                    10,
                    b_txt,
                    bar_col,
                );
            }
        }
    }

    fn draw_standalone(&mut self, state: &mut LauncherState, pal: &ThemePalette) {
        let lang = state.language;
        let pad = 20;
        let cx = CONTENT_X + pad;
        let cw = CONTENT_W - pad * 2; // 684px

        self.draw_text(
            cx,
            56,
            cx + cw,
            FontRole::Title,
            22,
            if state.is_standalone_only() {
                tr(lang, "M0 Trainer-Only Injector (All PC Ports)")
            } else {
                tr(lang, "Trainer-Only Universal Injector")
            },
            pal.text_primary,
        );
        self.draw_text(
            cx,
            84,
            cx + cw,
            FontRole::UiReg,
            12,
            tr(
                lang,
                "Inject [F4] Trainer & Picture Settings into Darner, Victory, Foxhunter, Vodka, Larp & any port (no Booster).",
            ),
            pal.text_secondary,
        );

        // 1. Live Target Process Scanner Card (y = 114..310, h = 196)
        let proc_y = 114;
        let proc_h = 196;
        let has_target = !state.standalone_procs.is_empty();
        {
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            let brd = if has_target { with_alpha(pal.accent_2, 150) } else { pal.border };
            if pal.is_plush {
                fill_plush_pillow(
                    &mut c,
                    UiRect::new(cx, proc_y, cw, proc_h),
                    theme::RADIUS_CARD,
                    Rgba::new(22, 42, 78, 255),
                    Rgba::new(12, 24, 48, 255),
                    brd,
                    48,
                    true,
                );
            } else {
                c.fill_rounded_rect(cx, proc_y, cw, proc_h, theme::RADIUS_CARD, pal.card_bg);
                c.stroke_rounded_rect(cx, proc_y, cw, proc_h, theme::RADIUS_CARD, brd);
            }
            c.fill_rect(cx + 14, proc_y + 154, cw - 28, 1, with_alpha(pal.border, 120));
        }

        self.draw_text(
            cx + 16,
            proc_y + 12,
            cx + 380,
            FontRole::MonoBold,
            11,
            tr(lang, "TARGET PROCESS  •  ALL GTA VI PC PORTS"),
            pal.text_muted,
        );
        let scan_rc = UiRect::new(cx + cw - 92, proc_y + 7, 78, 22);
        state.hit_rects.push((scan_rc, HitId::BtnScanProcesses));
        self.draw_themed_button(
            scan_rc,
            tr(lang, "Refresh"),
            pal.accent_2,
            pal.well_bg,
            pal.text_primary,
            state.hover_id == HitId::BtnScanProcesses,
            state.pressed_id == HitId::BtnScanProcesses,
        );
        let status_txt = if has_target {
            i18n_setup::fmt_targets_found(lang, state.standalone_procs.len())
        } else {
            tr(lang, "○ Waiting for game").to_owned()
        };
        self.draw_text_right(
            scan_rc.x - 10,
            proc_y + 12,
            cx + 300,
            FontRole::MonoBold,
            11,
            &status_txt,
            if has_target { pal.success } else { pal.warning },
        );

        let list_y = proc_y + 38;
        if state.standalone_procs.is_empty() {
            let empty_rc = UiRect::new(cx + 14, list_y + 6, cw - 28, 96);
            {
                let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
                c.fill_rounded_rect(empty_rc.x, empty_rc.y, empty_rc.w, empty_rc.h, theme::RADIUS_CONTROL, pal.well_bg);
                c.stroke_rounded_rect(empty_rc.x, empty_rc.y, empty_rc.w, empty_rc.h, theme::RADIUS_CONTROL, pal.border);
            }
            let l1 = tr(lang, "Launch Victory, Foxhunter, Darner, Vodka, Larp, or any GTA VI PC port...");
            let w1 = self.measure(FontRole::UiBold, 13, l1);
            self.draw_text(
                empty_rc.x + ((empty_rc.w - w1) / 2).max(12),
                empty_rc.y + 26,
                empty_rc.x + empty_rc.w - 12,
                FontRole::UiBold,
                13,
                l1,
                pal.text_secondary,
            );
            let l2 = tr(lang, "Auto-detects any running port every 1.5s — or turn on Show All DX12 Apps below.");
            let w2 = self.measure(FontRole::UiReg, 11, l2);
            self.draw_text(
                empty_rc.x + ((empty_rc.w - w2) / 2).max(12),
                empty_rc.y + 54,
                empty_rc.x + empty_rc.w - 12,
                FontRole::UiReg,
                11,
                l2,
                pal.text_muted,
            );
        } else {
            let row_hits = [HitId::ProcRow0, HitId::ProcRow1, HitId::ProcRow2];
            let sel_pid = state.selected_target().map(|t| t.pid).unwrap_or(0);
            let visible: Vec<_> = state.standalone_procs.iter().take(3).cloned().collect();
            for (idx, proc_info) in visible.iter().enumerate() {
                let ry = list_y + idx as i32 * 36;
                let row_rc = UiRect::new(cx + 14, ry, cw - 28, 32);
                let hit = row_hits[idx];
                state.hit_rects.push((row_rc, hit));
                let selected = proc_info.pid == sel_pid;
                let hovered = state.hover_id == hit;
                let tag_col = match proc_info.port_tag {
                    "VICTORY" => pal.warning,
                    "FOXHUNTER" => Rgba::new(251, 146, 60, 255),
                    "DARNER" => pal.accent_2,
                    "VODKA" => Rgba::new(56, 189, 248, 255),
                    "LARP" => pal.accent_2,
                    "CLANCY" => pal.success,
                    "GTA VI" | "GTA VI PORT" => pal.accent_3,
                    _ => pal.text_secondary,
                };
                {
                    let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
                    c.fill_rounded_rect(
                        row_rc.x,
                        row_rc.y,
                        row_rc.w,
                        row_rc.h,
                        theme::RADIUS_CONTROL,
                        if selected {
                            with_alpha(pal.accent, 34)
                        } else if hovered {
                            pal.card_alt
                        } else {
                            pal.well_bg
                        },
                    );
                    c.stroke_rounded_rect(
                        row_rc.x,
                        row_rc.y,
                        row_rc.w,
                        row_rc.h,
                        theme::RADIUS_CONTROL,
                        if selected {
                            pal.accent_2
                        } else if hovered {
                            pal.border_strong
                        } else {
                            pal.border
                        },
                    );
                    c.fill_circle_aa(
                        (row_rc.x + 14) as f32,
                        (row_rc.y + 16) as f32,
                        3.5,
                        if selected { pal.accent_2 } else { pal.text_muted },
                    );
                }
                self.draw_text(
                    row_rc.x + 28,
                    row_rc.y + 8,
                    row_rc.x + 280,
                    FontRole::MonoBold,
                    12,
                    &proc_info.exe_name,
                    if selected { pal.text_primary } else { pal.text_secondary },
                );
                let pid_txt = format!("PID {}", proc_info.pid);
                self.draw_text(row_rc.x + 290, row_rc.y + 9, row_rc.x + 380, FontRole::MonoReg, 11, &pid_txt, pal.text_muted);
                let tag_w = (self.measure(FontRole::MonoBold, 10, proc_info.port_tag) + 16).max(58);
                let tag_x = row_rc.x + 390;
                {
                    let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
                    c.fill_rounded_rect(tag_x, row_rc.y + 7, tag_w, 18, 9, with_alpha(tag_col, 30));
                    c.stroke_rounded_rect(tag_x, row_rc.y + 7, tag_w, 18, 9, with_alpha(tag_col, 120));
                }
                self.draw_text(tag_x + 8, row_rc.y + 10, tag_x + tag_w - 4, FontRole::MonoBold, 10, proc_info.port_tag, tag_col);
                let (st_lbl, st_col) = if proc_info.already_injected {
                    (tr(lang, "✓ INJECTED"), pal.success)
                } else if proc_info.access_denied {
                    (tr(lang, "ADMIN REQ"), pal.warning)
                } else if !proc_info.has_dx12 {
                    (tr(lang, "STARTING..."), pal.text_muted)
                } else {
                    (tr(lang, "READY"), pal.accent_2)
                };
                self.draw_text_right(row_rc.x + row_rc.w - 14, row_rc.y + 9, tag_x + tag_w + 10, FontRole::MonoBold, 11, st_lbl, st_col);
            }
        }

        let opt_y = proc_y + 162;
        let opt_w = (cw - 36) / 2;
        let auto_rc = UiRect::new(cx + 14, opt_y, opt_w, 26);
        let allp_rc = UiRect::new(cx + 22 + opt_w, opt_y, opt_w, 26);
        state.hit_rects.push((auto_rc, HitId::ToggleAutoInject));
        state.hit_rects.push((allp_rc, HitId::ToggleShowAllProcs));
        for (rc, hit, lbl, anim_t, on_col) in [
            (auto_rc, HitId::ToggleAutoInject, tr(lang, "Auto-Inject when game starts"), state.toggle_auto_inj_t, pal.success),
            (allp_rc, HitId::ToggleShowAllProcs, tr(lang, "Show all running DX12 apps"), state.toggle_all_procs_t, pal.accent_2),
        ] {
            if state.hover_id == hit {
                let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
                c.fill_rounded_rect(rc.x, rc.y, rc.w, rc.h, 6, Rgba::new(255, 255, 255, 10));
            }
            self.draw_text(rc.x + 6, rc.y + 6, rc.x + rc.w - 50, FontRole::UiMed, 12, lbl, pal.text_secondary);
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            c.draw_toggle_switch(rc.x + rc.w - 44, rc.y + 3, 38, 19, anim_t, on_col, 1.0);
        }

        // 2. Payload & Port Mods Export Card (y = 324..450, h = 126)
        let pay_y = 324;
        let pay_h = 126;
        {
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            if pal.is_plush {
                fill_plush_pillow(
                    &mut c,
                    UiRect::new(cx, pay_y, cw, pay_h),
                    theme::RADIUS_CARD,
                    Rgba::new(22, 42, 78, 255),
                    Rgba::new(12, 24, 48, 255),
                    pal.border,
                    48,
                    true,
                );
            } else {
                c.fill_rounded_rect(cx, pay_y, cw, pay_h, theme::RADIUS_CARD, pal.card_bg);
                c.stroke_rounded_rect(cx, pay_y, cw, pay_h, theme::RADIUS_CARD, pal.border);
            }
        }
        self.draw_text(cx + 16, pay_y + 12, cx + 400, FontRole::MonoBold, 11, tr(lang, "TRAINER-ONLY PAYLOAD  •  ZERO DXGI.DLL PROXY"), pal.text_muted);
        self.draw_text_right(
            cx + cw - 16,
            pay_y + 12,
            cx + 400,
            FontRole::MonoBold,
            10,
            if state.custom_dll_path.is_some() { tr(lang, "CUSTOM DLL") } else { tr(lang, "BUILT-IN [F4] ONLY") },
            if state.custom_dll_path.is_some() { pal.accent_3 } else { pal.accent_2 },
        );

        let well_rc = UiRect::new(cx + 14, pay_y + 36, cw - 28, 36);
        {
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            c.fill_rounded_rect(well_rc.x, well_rc.y, well_rc.w, well_rc.h, theme::RADIUS_CONTROL, pal.well_bg);
            c.stroke_rounded_rect(well_rc.x, well_rc.y, well_rc.w, well_rc.h, theme::RADIUS_CONTROL, with_alpha(pal.accent_2, 85));
            c.fill_circle_aa(
                (well_rc.x + 14) as f32,
                (well_rc.y + 18) as f32,
                3.2,
                if state.custom_dll_path.is_some() { pal.accent_3 } else { pal.accent_2 },
            );
        }
        let pay_desc = if let Some(ref p) = state.custom_dll_path {
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("custom.dll");
            i18n_setup::fmt_custom_dll_desc(lang, name, &p.display().to_string())
        } else {
            tr(lang, "Built-in M0ModMenu.dll + Trainer DB  •  [F4] Trainer & Picture Settings (No Larp Booster)").to_owned()
        };
        let well_text_max = if state.custom_dll_path.is_some() { well_rc.x + well_rc.w - 94 } else { well_rc.x + well_rc.w - 10 };
        self.draw_text(well_rc.x + 26, well_rc.y + 11, well_text_max, FontRole::UiMed, 12, &pay_desc, pal.text_primary);
        if state.custom_dll_path.is_some() {
            let clr_rc = UiRect::new(well_rc.x + well_rc.w - 86, well_rc.y + 6, 80, 24);
            state.hit_rects.push((clr_rc, HitId::BtnClearCustomDll));
            self.draw_themed_button(clr_rc, tr(lang, "Use M0"), pal.accent_2, pal.card_bg, pal.text_primary, state.hover_id == HitId::BtnClearCustomDll, state.pressed_id == HitId::BtnClearCustomDll);
        }

        let btn_y = pay_y + 82;
        let btn_w = (cw - 28 - 12) / 2;
        let custom_rc = UiRect::new(cx + 14, btn_y, btn_w, 34);
        let export_rc = UiRect::new(cx + 14 + btn_w + 12, btn_y, btn_w, 34);
        state.hit_rects.push((custom_rc, HitId::BtnBrowseCustomDll));
        state.hit_rects.push((export_rc, HitId::BtnExportStandalone));
        self.draw_themed_button(custom_rc, tr(lang, "Pick Custom .dll / .asi Mod"), pal.accent_3, pal.well_bg, pal.text_primary, state.hover_id == HitId::BtnBrowseCustomDll, state.pressed_id == HitId::BtnBrowseCustomDll);
        self.draw_themed_button(export_rc, tr(lang, "Export M0ModMenu.dll to Port mods\\"), pal.accent_2, pal.well_bg, pal.text_primary, state.hover_id == HitId::BtnExportStandalone, state.pressed_id == HitId::BtnExportStandalone);

        // 3. Full-width Inject CTA (y = 468..520 or 528 in Monster Plush)
        let dock_y = 468;
        let inj_h = if pal.is_plush { 60 } else { 52 };
        let inj_rc = UiRect::new(cx, dock_y, cw, inj_h);
        state.hit_rects.push((inj_rc, HitId::BtnInjectNow));
        let inj_hov = state.hover_id == HitId::BtnInjectNow;
        let inj_prs = state.pressed_id == HitId::BtnInjectNow;
        let inj_label = if let Some(target) = state.selected_target() {
            let exe_up = target.exe_name.to_ascii_uppercase();
            if let Some(ref custom) = state.custom_dll_path {
                let dname = custom.file_name().and_then(|n| n.to_str()).unwrap_or("DLL").to_ascii_uppercase();
                i18n_setup::fmt_inject_custom(lang, &dname, &exe_up)
            } else if target.already_injected {
                i18n_setup::fmt_already_injected(lang, &exe_up)
            } else {
                i18n_setup::fmt_inject_m0(lang, &exe_up)
            }
        } else {
            tr(lang, "WAITING FOR ANY GTA VI PC PORT  (CLICK TO SCAN)").to_owned()
        };
        {
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            if pal.is_plush {
                draw_fur_trim(
                    &mut c,
                    inj_rc,
                    Rgba::new(118, 72, 168, if has_target { 235 } else { 155 }),
                    Rgba::new(224, 194, 248, if has_target { 205 } else { 125 }),
                    73,
                );
                let (top_c, bot_c) = if !has_target {
                    (Rgba::new(22, 42, 86, 255), Rgba::new(14, 26, 56, 255))
                } else if inj_prs {
                    (Rgba::new(26, 70, 154, 255), Rgba::new(14, 40, 100, 255))
                } else if inj_hov {
                    (Rgba::new(42, 106, 218, 255), Rgba::new(18, 48, 118, 255))
                } else {
                    (Rgba::new(34, 90, 194, 255), Rgba::new(18, 48, 118, 255))
                };
                fill_plush_pillow(
                    &mut c,
                    inj_rc,
                    10,
                    top_c,
                    bot_c,
                    Rgba::new(112, 178, 255, if inj_hov { 235 } else { 185 }),
                    if has_target { 74 } else { 40 },
                    true,
                );
                draw_monster_teeth(&mut c, inj_rc, cx + cw / 2, inj_rc.y + inj_rc.h - 14);
            } else if pal.is_cyber_violet {
                let bright = if !has_target { 0.45 } else if inj_prs { 0.88 } else if inj_hov { 1.08 } else { 1.0 };
                fill_cyber_violet_cta(&mut c, inj_rc, theme::RADIUS_CONTROL, bright);
            } else {
                let bright = if !has_target { 0.45 } else if inj_prs { 0.85 } else if inj_hov { 1.0 } else { 0.94 };
                c.fill_rounded_h_gradient_3(
                    inj_rc.x,
                    inj_rc.y,
                    inj_rc.w,
                    inj_rc.h,
                    theme::RADIUS_CONTROL,
                    scale_alpha(pal.cta_left, bright),
                    scale_alpha(pal.cta_mid, bright),
                    scale_alpha(pal.cta_right, bright),
                );
                c.stroke_rounded_rect(inj_rc.x, inj_rc.y, inj_rc.w, inj_rc.h, theme::RADIUS_CONTROL, Rgba::new(255, 255, 255, if inj_hov { 145 } else { 45 }));
            }
        }
        let lbl_px = if self.measure(FontRole::Title, 16, &inj_label) > inj_rc.w - 30 { 14 } else { 16 };
        let plw = self.measure(FontRole::Title, lbl_px, &inj_label);
        let lbl_y = if pal.is_plush { inj_rc.y + 13 } else { inj_rc.y + (52 - lbl_px) / 2 - 1 };
        self.draw_text(
            inj_rc.x + ((inj_rc.w - plw) / 2).max(10),
            lbl_y,
            inj_rc.x + inj_rc.w - 10,
            FontRole::Title,
            lbl_px,
            &inj_label,
            Rgba::new(255, 255, 255, 255),
        );

        let (caption_txt, caption_col) = if let Some((ref msg, ok, _)) = state.status_banner {
            (msg.as_str(), if ok { pal.success } else { pal.danger })
        } else if state.is_standalone_only() {
            (tr(lang, "Trainer-Only (All Ports) — Want Larp Booster & AMDNR / DLSS 5 Hub? Use M0-Mod-Menu-Larp.exe"), pal.accent_2)
        } else {
            (tr(lang, "Works on Darner, Victory, Foxhunter, Vodka, Larp, Clancy & all PC ports. Zero dxgi.dll edits."), pal.text_muted)
        };
        let cap_y = if pal.is_plush { dock_y + 72 } else { dock_y + 66 };
        self.draw_text(cx + 2, cap_y, cx + cw - 2, FontRole::UiReg, 11, caption_txt, caption_col);
    }

    fn draw_presets(&mut self, state: &mut LauncherState, pal: &ThemePalette) {
        use crate::ops::PresetChoice;
        use m0_mod_menu::config::GpuArch;

        let lang = state.language;
        let pad = 20;
        let cx = CONTENT_X + pad; // 196
        let cw = CONTENT_W - pad * 2; // 684

        // 1. Header + Top-Right Apply Button
        self.draw_text(
            cx,
            52,
            cx + cw - 170,
            FontRole::Title,
            20,
            tr(lang, "PERFORMANCE PRESETS"),
            pal.text_primary,
        );
        let max_res = state.hw.display_res_tier();
        let subtitle = if state.hw.is_nvidia {
            if state.hw.gpu_arch == GpuArch::NvidiaBlackwell {
                format!(
                    "{} ({}p Max) • DLSS 4.5 (Model M) • No Blur + Sharp • Reflex 2 Auto",
                    state.hw.short_gpu_name(),
                    max_res
                )
            } else {
                format!(
                    "{} ({}p Max) • DLSS 4.5 (Model M) • No Blur + Sharp • Reflex 1",
                    state.hw.short_gpu_name(),
                    max_res
                )
            }
        } else {
            format!("{} • {}p Max", state.hw.hardware_summary(), max_res)
        };
        self.draw_text(
            cx,
            78,
            cx + cw - 170,
            FontRole::UiReg,
            12,
            &subtitle,
            pal.text_secondary,
        );

        let apply_rc = UiRect::new(cx + cw - 158, 58, 158, 32);
        state.hit_rects.push((apply_rc, HitId::BtnPresetApply));
        let ctrl_well = if pal.is_plush {
            Rgba::new(14, 28, 54, 255)
        } else {
            pal.well_bg
        };
        self.draw_themed_button(
            apply_rc,
            if state.preset_dirty {
                tr(lang, "Apply Preset*")
            } else {
                tr(lang, "Apply Preset")
            },
            if state.preset_dirty { pal.warning } else { pal.success },
            ctrl_well,
            pal.text_primary,
            state.hover_id == HitId::BtnPresetApply,
            state.pressed_id == HitId::BtnPresetApply,
        );

        // 2. 2-Column Selectable Preset Cards Grid (filtered to user's GPU & max resolution tier)
        let presets = PresetChoice::visible_grid_for_hw(&state.hw);

        let grid_y = 108;
        let col_gap = 10;
        let rows = (presets.len() + 1) / 2;
        let (card_h, row_gap) = if rows >= 7 { (56, 6) } else { (64, 7) };
        let card_w = (cw - col_gap) / 2; // 337px

        for (idx, preset) in presets.iter().copied().enumerate() {
            let col = (idx % 2) as i32;
            let row = (idx / 2) as i32;
            let x = cx + col * (card_w + col_gap);
            let y = grid_y + row * (card_h + row_gap);
            let rc = UiRect::new(x, y, card_w, card_h);
            let hit = HitId::PresetCard(preset);
            state.hit_rects.push((rc, hit));

            let selected = state.selected_preset == preset;
            let hovered = state.hover_id == hit;
            let is_dlss5 = preset == PresetChoice::Dlss5Neural;
            let accent = if is_dlss5 {
                pal.accent_3
            } else if selected {
                pal.accent_2
            } else {
                pal.accent
            };

            {
                let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
                let border = if selected {
                    accent
                } else if hovered {
                    with_alpha(accent, 180)
                } else if is_dlss5 {
                    with_alpha(pal.accent_3, 120)
                } else {
                    pal.border
                };
                if pal.is_plush {
                    fill_plush_pillow(
                        &mut c,
                        rc,
                        theme::RADIUS_CONTROL,
                        if selected {
                            Rgba::new(34, 72, 138, 255)
                        } else if hovered {
                            Rgba::new(28, 52, 96, 255)
                        } else {
                            Rgba::new(22, 40, 74, 255)
                        },
                        Rgba::new(12, 22, 46, 255),
                        border,
                        44,
                        true,
                    );
                } else if pal.is_cyber_violet {
                    fill_cyber_glass_card(
                        &mut c,
                        rc,
                        theme::RADIUS_CONTROL,
                        if selected {
                            Rgba::new(56, 28, 108, 238)
                        } else if hovered {
                            Rgba::new(38, 20, 72, 232)
                        } else {
                            Rgba::new(22, 14, 42, 224)
                        },
                        Rgba::new(14, 9, 28, 235),
                        border,
                        if selected {
                            with_alpha(accent, 75)
                        } else {
                            Rgba::new(0, 0, 0, 0)
                        },
                    );
                } else {
                    c.fill_rounded_rect(
                        rc.x,
                        rc.y,
                        rc.w,
                        rc.h,
                        theme::RADIUS_CONTROL,
                        if selected {
                            with_alpha(accent, 34)
                        } else if hovered {
                            pal.card_alt
                        } else {
                            pal.card_bg
                        },
                    );
                    c.stroke_rounded_rect(rc.x, rc.y, rc.w, rc.h, theme::RADIUS_CONTROL, border);
                }
                if selected {
                    c.draw_glow_left_bar(rc.x + 1, rc.y + 4, rc.h - 8, accent);
                }
            }

            // Right pill badge
            let (badge_txt, badge_col) = if is_dlss5 && state.dlss5_update_required {
                (tr(lang, "UPDATE REQ"), pal.warning)
            } else if selected {
                (tr(lang, "ACTIVE"), pal.success)
            } else if is_dlss5 {
                (tr(lang, "NVIDIA"), pal.accent_3)
            } else {
                match preset {
                    PresetChoice::MaxFpsSeriesS
                    | PresetChoice::MaxRtSeriesS2k
                    | PresetChoice::MaxRtSeriesS4k
                    | PresetChoice::LowVramSafe => ("Series S", pal.accent_2),
                    PresetChoice::SeriesXBalanced
                    | PresetChoice::MaxRtSeriesX2k
                    | PresetChoice::MaxRtSeriesX4k => ("Series X", pal.accent),
                    PresetChoice::MaxVisualsRt => (tr(lang, "ULTRA RT"), pal.accent_3),
                    PresetChoice::Ps5ProQuality if state.hw.is_under_12gb_vram() => ("12GB+", pal.warning),
                    PresetChoice::Ps5ProQuality => (tr(lang, "PS5 PRO"), pal.accent_2),
                    PresetChoice::StockClean => ("A/B", pal.text_muted),
                    PresetChoice::KeepCurrent => ("CUSTOM", pal.text_muted),
                    _ => ("AUTO", pal.accent_2),
                }
            };
            let bw = (self.measure(FontRole::UiBold, 9, badge_txt) + 14).max(46);
            let brc = UiRect::new(rc.x + rc.w - bw - 10, rc.y + 8, bw, 16);
            {
                let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
                c.fill_rounded_rect(brc.x, brc.y, brc.w, brc.h, 8, with_alpha(badge_col, 32));
                c.stroke_rounded_rect(brc.x, brc.y, brc.w, brc.h, 8, with_alpha(badge_col, 140));
            }
            let btw = self.measure(FontRole::UiBold, 9, badge_txt);
            self.draw_text(
                brc.x + ((brc.w - btw) / 2).max(4),
                brc.y + 3,
                brc.x + brc.w - 3,
                FontRole::UiBold,
                9,
                badge_txt,
                badge_col,
            );

            // Title (Row 1)
            let y_title = if card_h <= 56 { rc.y + 5 } else { rc.y + 7 };
            let y_sum = if card_h <= 56 { rc.y + 22 } else { rc.y + 25 };
            let y_spec = if card_h <= 56 { rc.y + 39 } else { rc.y + 44 };
            self.draw_text(
                rc.x + 12,
                y_title,
                brc.x - 6,
                FontRole::UiBold,
                12,
                i18n_setup::preset_name_for_hw(lang, preset, &state.hw),
                pal.text_primary,
            );
            // Summary (Row 2)
            self.draw_text(
                rc.x + 12,
                y_sum,
                rc.x + rc.w - 10,
                FontRole::UiReg,
                10,
                i18n_setup::preset_summary_for_hw(lang, preset, &state.hw),
                pal.text_secondary,
            );
            // Concrete hardware-aware engine detail (Row 3)
            let spec_line = match preset {
                PresetChoice::Dlss5Neural if state.dlss5_update_required => {
                    tr(lang, "DLSS 5 Neural • v2.7.1 update available • Click Dashboard bar")
                }
                PresetChoice::Dlss5Neural => "DLSS 5 Neural • F10 FG OFF • Reflex 1 • Extra Tweaks OFF",
                PresetChoice::StockClean => "Vanilla engine defaults • Zero M0 overrides",
                PresetChoice::KeepCurrent => "Preserves your current M0Config.ini & F10 settings",
                PresetChoice::Ps5ProQuality if state.hw.is_under_12gb_vram() => {
                    tr(lang, "12 GB+ VRAM recommended")
                }
                PresetChoice::Ps5ProQuality => {
                    "PS5 Pro RT parity • Full Tex • High LOD/Vol • Crisp AA"
                }
                PresetChoice::MaxVisualsRt if state.hw.is_nvidia => {
                    "Ultra GI & RT • DLSS M • Ray Recon • Mip -0.5 • Cinema HDR"
                }
                PresetChoice::MaxVisualsRt => {
                    "Ultra GI & RT • Full Tex • Mip -0.5 • Cinema HDR • Anti-Blur"
                }
                _ if state.hw.is_nvidia && state.hw.gpu_arch == GpuArch::NvidiaBlackwell => {
                    "DLSS 4.5 (Model M) • No Blur + Sharp • Reflex 2 Auto"
                }
                _ if state.hw.is_nvidia => "DLSS 4.5 (Model M) • No Blur + Sharp • Reflex 1",
                _ if state.hw.is_amd => "AMD FSR / Anti-Lag 2 Safe • Shared Alias Guard",
                _ => "Intel / Universal Hardware-Calibrated Defaults",
            };
            self.draw_text(
                rc.x + 12,
                y_spec,
                rc.x + rc.w - 10,
                FontRole::UiMed,
                10,
                spec_line,
                if selected { accent } else { pal.text_muted },
            );
        }

        // 3. Bottom Active Preset Info Strip (y = 540..592)
        let foot_rc = UiRect::new(cx, 540, cw, 52);
        {
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            c.fill_rounded_rect(
                foot_rc.x,
                foot_rc.y,
                foot_rc.w,
                foot_rc.h,
                theme::RADIUS_CONTROL,
                if pal.is_plush {
                    Rgba::new(16, 30, 58, 245)
                } else {
                    pal.well_bg
                },
            );
            c.stroke_rounded_rect(
                foot_rc.x,
                foot_rc.y,
                foot_rc.w,
                foot_rc.h,
                theme::RADIUS_CONTROL,
                if state.mod_menu_only && !state.is_lmb() {
                    with_alpha(pal.warning, 160)
                } else {
                    pal.border
                },
            );
        }
        let active_hdr = format!(
            "{}  •  {}",
            i18n_setup::preset_name_for_hw(lang, state.selected_preset, &state.hw),
            state.selected_preset.preferred_launcher_hint()
        );
        self.draw_text(
            foot_rc.x + 14,
            foot_rc.y + 8,
            foot_rc.x + foot_rc.w - 14,
            FontRole::UiBold,
            12,
            &active_hdr,
            pal.accent_2,
        );
        let foot_hint = if state.mod_menu_only && !state.is_lmb() {
            tr(
                lang,
                "F4 Trainer-Only mode is active — disable it on Dashboard to apply Boost presets",
            )
        } else {
            tr(
                lang,
                "Click Apply Preset above (or Install on Dashboard) to write configs",
            )
        };
        self.draw_text(
            foot_rc.x + 14,
            foot_rc.y + 28,
            foot_rc.x + foot_rc.w - 14,
            FontRole::UiReg,
            11,
            foot_hint,
            if state.mod_menu_only && !state.is_lmb() {
                pal.warning
            } else {
                pal.text_secondary
            },
        );
    }

    fn draw_keybinds(&mut self, state: &mut LauncherState, pal: &ThemePalette) {
        let lang = state.language;
        let pad = 20;
        let cx = CONTENT_X + pad;
        let cw = CONTENT_W - pad * 2; // 684px
        let ps_labels = state.pad_kind.is_playstation();

        self.draw_text(cx, 56, cx + cw - 210, FontRole::Title, 22, tr(lang, "Hotkey Matrix"), pal.text_primary);

        // Live Xbox / DualShock 4 / DualSense connection pill (top-right)
        let pad_badge_txt = if state.pad_kind.is_connected() {
            format!("PAD: {}", state.pad_kind.badge())
        } else {
            "PAD: Xbox / DualShock / DualSense".to_owned()
        };
        let badge_w = (self.measure(FontRole::MonoBold, 10, &pad_badge_txt) + 26).min(248);
        let badge_x = cx + cw - badge_w;
        let badge_y = 58;
        let badge_h = 24;
        let badge_col = if state.pad_kind.is_playstation() {
            Rgba::new(96, 165, 250, 255)
        } else if state.pad_kind.is_connected() {
            pal.success
        } else {
            pal.text_muted
        };
        {
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            c.fill_rounded_rect(badge_x, badge_y, badge_w, badge_h, 12, with_alpha(badge_col, 24));
            c.stroke_rounded_rect(badge_x, badge_y, badge_w, badge_h, 12, with_alpha(badge_col, 115));
            c.fill_circle_aa((badge_x + 12) as f32, (badge_y + 12) as f32, 3.2, badge_col);
        }
        self.draw_text(
            badge_x + 20,
            badge_y + 6,
            badge_x + badge_w - 6,
            FontRole::MonoBold,
            10,
            &pad_badge_txt,
            if state.pad_kind.is_connected() { badge_col } else { pal.text_secondary },
        );

        self.draw_text(
            cx,
            84,
            cx + cw,
            FontRole::UiReg,
            13,
            tr(lang, "Click any keycap or Controller/DualShock pill below, then press keys or controller buttons."),
            pal.text_secondary,
        );

        let gap = 14;
        let card_w = (cw - gap * 2) / 3;
        let card_y = 118;
        let card_h = 232;
        let slots = [
            (
                1u8,
                4u8,
                HitId::KeyCardMenu,
                HitId::PadCardMenu,
                tr(lang, "M0 BOOST MENU"),
                vk_display_name(state.open_vk),
                state.open_pad,
                if state.is_standalone_only() {
                    tr(lang, "Disabled (Trainer-Only Mode)")
                } else if state.mod_menu_only {
                    tr(lang, "Disabled (F4-Only Mode)")
                } else {
                    tr(lang, "Open / close Boost overlay")
                },
                if state.mod_menu_only { pal.text_muted } else { pal.accent_2 },
            ),
            (
                2u8,
                5u8,
                HitId::KeyCardTrainer,
                HitId::PadCardTrainer,
                tr(lang, "GTA VI TRAINER"),
                vk_display_name(state.trainer_vk),
                state.trainer_pad,
                tr(lang, "Open Trainer & Swap"),
                pal.accent,
            ),
            (
                3u8,
                6u8,
                HitId::KeyCardWaypoint,
                HitId::PadCardWaypoint,
                tr(lang, "WAYPOINT TP"),
                vk_display_name(state.waypoint_vk),
                state.waypoint_pad,
                tr(lang, "Instant map teleport"),
                pal.accent_3,
            ),
        ];

        for (i, (kb_slot, pad_slot, hit_kb, hit_pad, title, key_name, pad_mask, sub, accent)) in
            slots.iter().enumerate()
        {
            let x = cx + i as i32 * (card_w + gap);
            let rc = UiRect::new(x, card_y, card_w, card_h);
            state.hit_rects.push((rc, *hit_kb));

            let pad_rc = UiRect::new(rc.x + 14, rc.y + 146, rc.w - 28, 70);
            state.hit_rects.push((pad_rc, *hit_pad));

            let cap_kb = state.capturing_slot == *kb_slot;
            let cap_pad = state.capturing_slot == *pad_slot;
            let capturing_any = cap_kb || cap_pad;
            let hovered_kb = state.hover_id == *hit_kb;
            let hovered_pad = state.hover_id == *hit_pad;
            let pulse = if capturing_any {
                0.55 + 0.45 * (state.anim_clock * 6.0).sin()
            } else {
                1.0
            };
            let pad_accent = if ps_labels {
                Rgba::new(96, 165, 250, 255)
            } else {
                *accent
            };

            {
                let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
                let brd = if cap_kb {
                    scale_alpha(pal.accent_2, pulse)
                } else if cap_pad {
                    scale_alpha(pad_accent, pulse)
                } else if hovered_kb || hovered_pad {
                    with_alpha(*accent, 170)
                } else {
                    pal.border
                };
                if pal.is_plush {
                    fill_plush_pillow(
                        &mut c,
                        rc,
                        theme::RADIUS_CARD,
                        if capturing_any {
                            Rgba::new(34, 66, 122, 255)
                        } else if hovered_kb {
                            Rgba::new(28, 52, 96, 255)
                        } else {
                            Rgba::new(22, 42, 78, 255)
                        },
                        Rgba::new(12, 24, 48, 255),
                        brd,
                        50,
                        true,
                    );
                } else {
                    c.fill_rounded_rect(
                        rc.x,
                        rc.y,
                        rc.w,
                        rc.h,
                        theme::RADIUS_CARD,
                        if cap_kb {
                            with_alpha(pal.accent_2, 26)
                        } else if hovered_kb {
                            pal.card_alt
                        } else {
                            pal.card_bg
                        },
                    );
                    c.stroke_rounded_rect(rc.x, rc.y, rc.w, rc.h, theme::RADIUS_CARD, brd);
                }
                c.fill_circle_aa((rc.x + 16) as f32, (rc.y + 19) as f32, 3.2, *accent);

                // Keyboard keycap well
                let kw = rc.w - 32;
                let kh = 52;
                let kx = rc.x + 16;
                let ky = rc.y + 42;
                c.fill_rounded_rect(kx, ky + 3, kw, kh, 10, Rgba::new(5, 7, 12, 210));
                c.fill_rounded_rect(kx, ky, kw, kh, 10, pal.well_bg);
                c.stroke_rounded_rect(
                    kx,
                    ky,
                    kw,
                    kh,
                    10,
                    if cap_kb {
                        scale_alpha(pal.accent_2, pulse)
                    } else {
                        with_alpha(*accent, 130)
                    },
                );
                c.fill_rect(kx + 12, ky + 1, kw - 24, 1, Rgba::new(255, 255, 255, 40));

                // Controller / DualShock bind pill
                c.fill_rounded_rect(
                    pad_rc.x,
                    pad_rc.y,
                    pad_rc.w,
                    pad_rc.h,
                    10,
                    if cap_pad {
                        with_alpha(pad_accent, 36)
                    } else if hovered_pad {
                        with_alpha(pad_accent, 22)
                    } else {
                        pal.well_bg
                    },
                );
                c.stroke_rounded_rect(
                    pad_rc.x,
                    pad_rc.y,
                    pad_rc.w,
                    pad_rc.h,
                    10,
                    if cap_pad {
                        scale_alpha(pad_accent, pulse)
                    } else if hovered_pad {
                        with_alpha(pad_accent, 175)
                    } else {
                        with_alpha(pad_accent, 85)
                    },
                );
            }

            self.draw_text(
                rc.x + 26,
                rc.y + 12,
                rc.x + rc.w - 10,
                FontRole::MonoBold,
                11,
                title,
                pal.text_muted,
            );
            let cap_txt = if cap_kb {
                tr(lang, "Press key / pad...")
            } else {
                key_name
            };
            let cap_px = if cap_kb { 12 } else { 18 };
            let cap_role = if cap_kb {
                FontRole::UiBold
            } else {
                FontRole::MonoBold
            };
            let tw = self.measure(cap_role, cap_px, cap_txt);
            self.draw_text(
                rc.x + ((rc.w - tw) / 2).max(10),
                rc.y + 42 + (52 - cap_px) / 2 - 2,
                rc.x + rc.w - 10,
                cap_role,
                cap_px,
                cap_txt,
                if cap_kb { pal.accent_2 } else { pal.text_primary },
            );
            let sw = self.measure(FontRole::UiReg, 11, sub);
            self.draw_text(
                rc.x + ((rc.w - sw) / 2).max(8),
                rc.y + 104,
                rc.x + rc.w - 8,
                FontRole::UiReg,
                11,
                sub,
                pal.text_muted,
            );

            // Controller / DualShock pill text
            let pad_hdr = if ps_labels {
                "DUALSHOCK / DUALSENSE"
            } else {
                "CONTROLLER / DUALSHOCK"
            };
            let phw = self.measure(FontRole::MonoBold, 9, pad_hdr);
            self.draw_text(
                pad_rc.x + ((pad_rc.w - phw) / 2).max(6),
                pad_rc.y + 10,
                pad_rc.x + pad_rc.w - 6,
                FontRole::MonoBold,
                9,
                pad_hdr,
                with_alpha(pad_accent, 220),
            );
            let pad_val = if cap_pad {
                if state.pad_capture_hold != 0 {
                    format!(
                        "Hold: {}...",
                        m0_mod_menu::gamepad::pad_bind_display_name(
                            state.pad_capture_hold,
                            ps_labels
                        )
                    )
                } else {
                    "Press Pad / DS4...".to_owned()
                }
            } else {
                m0_mod_menu::gamepad::pad_bind_display_name(*pad_mask, ps_labels)
            };
            let pad_px = if cap_pad || pad_val.len() > 13 { 12 } else { 14 };
            let pvw = self.measure(FontRole::MonoBold, pad_px, &pad_val);
            self.draw_text(
                pad_rc.x + ((pad_rc.w - pvw) / 2).max(6),
                pad_rc.y + 34,
                pad_rc.x + pad_rc.w - 6,
                FontRole::MonoBold,
                pad_px,
                &pad_val,
                if cap_pad {
                    pad_accent
                } else if *pad_mask == 0 {
                    pal.text_muted
                } else {
                    pal.text_primary
                },
            );
        }

        let guard_y = 368;
        let guard_h = 104;
        {
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            c.fill_rounded_rect(cx, guard_y, cw, guard_h, theme::RADIUS_CARD, with_alpha(pal.warning, 22));
            c.stroke_rounded_rect(cx, guard_y, cw, guard_h, theme::RADIUS_CARD, with_alpha(pal.warning, 105));
            c.draw_warning_icon(cx + 24, guard_y + 26, pal.warning);
        }
        self.draw_text(cx + 44, guard_y + 14, cx + cw - 16, FontRole::UiBold, 13, tr(lang, "Built-In Hotkey & Controller Guard"), pal.warning);
        self.draw_text(cx + 44, guard_y + 37, cx + cw - 16, FontRole::UiReg, 12, tr(lang, "Keyboard: F5 & F7–F10 reserved • Esc cancels capture • Backspace / Del disables slot."), pal.text_secondary);
        self.draw_text(cx + 44, guard_y + 57, cx + cw - 16, FontRole::UiReg, 12, tr(lang, "Controller + DualShock 4 / DualSense (USB & BT): click any PAD pill (or keycap) and"), pal.text_secondary);
        self.draw_text(cx + 44, guard_y + 75, cx + cw - 16, FontRole::UiReg, 12, tr(lang, "hold 2 buttons together (L1+R1, L3+R3, LB+D-Up) or tap Touchpad / Mute / Share."), pal.text_muted);

        let bar_y = 516;
        let bar_h = 56;
        let save_rc = UiRect::new(cx + cw - 150, bar_y + 10, 138, 36);
        state.hit_rects.push((save_rc, HitId::BtnSaveKeys));
        {
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            c.fill_rounded_rect(
                cx,
                bar_y,
                cw,
                bar_h,
                theme::RADIUS_CARD,
                if state.keys_dirty { with_alpha(pal.success, 28) } else { pal.card_bg },
            );
            c.stroke_rounded_rect(
                cx,
                bar_y,
                cw,
                bar_h,
                theme::RADIUS_CARD,
                if state.keys_dirty { with_alpha(pal.success, 135) } else { pal.border },
            );
            c.fill_circle_aa((cx + 20) as f32, (bar_y + 28) as f32, 3.6, if state.keys_dirty { pal.warning } else { pal.success });
        }
        self.draw_text(
            cx + 34,
            bar_y + 19,
            save_rc.x - 12,
            FontRole::UiBold,
            13,
            if state.keys_dirty {
                tr(lang, "Unsaved hotkey changes — click Save Keys to apply")
            } else if state.is_standalone_only() {
                tr(lang, "Hotkeys synced with Trainer-Only M0Config.ini")
            } else {
                tr(lang, "Hotkeys synced with M0Config.ini")
            },
            if state.keys_dirty { pal.text_primary } else { pal.text_secondary },
        );
        self.draw_themed_button(
            save_rc,
            if state.keys_dirty { tr(lang, "Save Keys *") } else { tr(lang, "Save Keys") },
            pal.success,
            pal.well_bg,
            pal.text_primary,
            state.hover_id == HitId::BtnSaveKeys,
            state.pressed_id == HitId::BtnSaveKeys,
        );
    }

    fn draw_settings(&mut self, state: &mut LauncherState, pal: &ThemePalette) {
        use m0_mod_menu::config::Language;

        let lang = state.language;
        let pad = 20;
        let cx = CONTENT_X + pad;
        let cw = CONTENT_W - pad * 2; // 684px

        self.draw_text(cx, 54, cx + cw, FontRole::Title, 20, tr(lang, "Settings & Maintenance"), pal.text_primary);
        self.draw_text(
            cx,
            78,
            cx + cw,
            FontRole::UiReg,
            12,
            if state.is_standalone_only() {
                tr(lang, "Choose injector & in-game language, GitHub auto-updates, and standalone bundle maintenance.")
            } else {
                tr(lang, "Choose launcher & in-game language, theme, GitHub auto-updates, config behavior, and uninstallation.")
            },
            pal.text_secondary,
        );

        let pref_y = 104;
        let pref_h = if state.is_standalone_only() { 154 } else { 232 };
        {
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            if pal.is_plush {
                fill_plush_pillow(
                    &mut c,
                    UiRect::new(cx, pref_y, cw, pref_h),
                    theme::RADIUS_CARD,
                    Rgba::new(22, 42, 78, 255),
                    Rgba::new(12, 24, 48, 255),
                    pal.border,
                    48,
                    true,
                );
            } else {
                c.fill_rounded_rect(cx, pref_y, cw, pref_h, theme::RADIUS_CARD, pal.card_bg);
                c.stroke_rounded_rect(cx, pref_y, cw, pref_h, theme::RADIUS_CARD, pal.border);
            }
            c.fill_rect(cx + 16, pref_y + 40, cw - 32, 1, with_alpha(pal.border, 120));
            c.fill_rect(cx + 16, pref_y + 77, cw - 32, 1, with_alpha(pal.border, 120));
            if state.is_standalone_only() {
                c.fill_rect(cx + 16, pref_y + 117, cw - 32, 1, with_alpha(pal.border, 120));
            } else {
                c.fill_rect(cx + 16, pref_y + 107, cw - 32, 1, with_alpha(pal.border, 120));
                c.fill_rect(cx + 16, pref_y + 137, cw - 32, 1, with_alpha(pal.border, 120));
                c.fill_rect(cx + 16, pref_y + 167, cw - 32, 1, with_alpha(pal.border, 120));
                c.fill_rect(cx + 16, pref_y + 197, cw - 32, 1, with_alpha(pal.border, 120));
            }
        }

        // Row 0: UI Language
        let lang_row_y = pref_y + 3;
        self.draw_text(cx + 18, lang_row_y + 3, cx + cw - 290, FontRole::UiBold, 12, "UI Language / Dil / 界面语言", pal.text_primary);
        self.draw_text(cx + 18, lang_row_y + 19, cx + cw - 290, FontRole::UiReg, 11, tr(lang, "Applies instantly to Launcher & in-game [F4] / [Insert]."), pal.text_muted);
        let pill_w = 84;
        let pill_h = 26;
        let pill_gap = 6;
        let pill_start_x = cx + cw - 14 - (pill_w * 3 + pill_gap * 2);
        let pill_y = lang_row_y + 5;
        for (idx, (lang_val, hit_id, label)) in [
            (Language::English, HitId::LangEnglish, "English"),
            (Language::Turkish, HitId::LangTurkish, "Türkçe"),
            (Language::Chinese, HitId::LangChinese, "简体中文"),
        ]
        .into_iter()
        .enumerate()
        {
            let prc = UiRect::new(pill_start_x + idx as i32 * (pill_w + pill_gap), pill_y, pill_w, pill_h);
            state.hit_rects.push((prc, hit_id));
            self.draw_selector_pill(prc, label, state.language == lang_val, state.hover_id == hit_id, state.pressed_id == hit_id, pal);
        }

        // Row 1: Launcher Theme Selector (Cyber Violet | Monster Plush | Obsidian Blue | Vice Glass)
        let theme_row_y = pref_y + 42;
        let th_w = 104;
        let th_gap = 6;
        let th_start_x = cx + cw - 14 - (th_w * 4 + th_gap * 3);
        self.draw_text(cx + 18, theme_row_y + 3, th_start_x - 10, FontRole::UiBold, 12, tr(lang, "Launcher Theme"), pal.text_primary);
        self.draw_text_ellipsis(cx + 18, theme_row_y + 19, th_start_x - 10, FontRole::UiReg, 11, tr(lang, "Switch visual style instantly across all launcher tabs."), pal.text_muted);
        let th_y = theme_row_y + 5;
        for (idx, (th_val, hit_id, label)) in [
            (LauncherTheme::CyberViolet, HitId::ThemeCyberViolet, tr(lang, "Cyber Violet")),
            (LauncherTheme::MonsterPlush, HitId::ThemeMonsterPlush, tr(lang, "Monster Plush")),
            (LauncherTheme::ObsidianBlue, HitId::ThemeObsidian, tr(lang, "Obsidian Blue")),
            (LauncherTheme::ViceGlass, HitId::ThemeViceGlass, tr(lang, "Vice Glass")),
        ]
        .into_iter()
        .enumerate()
        {
            let prc = UiRect::new(th_start_x + idx as i32 * (th_w + th_gap), th_y, th_w, pill_h);
            state.hit_rects.push((prc, hit_id));
            self.draw_selector_pill(prc, label, state.theme == th_val, state.hover_id == hit_id, state.pressed_id == hit_id, pal);
        }

        if state.is_standalone_only() {
            let row1_rc = UiRect::new(cx + 8, pref_y + 82, cw - 16, 34);
            let row2_rc = UiRect::new(cx + 8, pref_y + 118, cw - 16, 34);
            state.hit_rects.push((row1_rc, HitId::ToggleAutoUpdate));
            state.hit_rects.push((row2_rc, HitId::ToggleAutoInstall));
            self.draw_toggle_row(row1_rc, HitId::ToggleAutoUpdate, tr(lang, "Auto-check GitHub for updates on launch"), tr(lang, "Non-blocking WinHTTP check on startup in both Setup and in-game overlay."), state.toggle_upd_t, pal.success, state.hover_id, pal);
            self.draw_toggle_row(row2_rc, HitId::ToggleAutoInstall, tr(lang, "Auto-download & install M0 updates (SHA-256 verified)"), tr(lang, "Self-updates Setup EXE & live-swaps dxgi.dll + trainer DB automatically."), state.toggle_auto_inst_t, pal.accent_2, state.hover_id, pal);

            let info_y = 272;
            let info_h = 138;
            {
                let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
                if pal.is_plush {
                    fill_plush_pillow(
                        &mut c,
                        UiRect::new(cx, info_y, cw, info_h),
                        theme::RADIUS_CARD,
                        Rgba::new(22, 42, 78, 255),
                        Rgba::new(12, 24, 48, 255),
                        with_alpha(pal.accent_2, 130),
                        48,
                        true,
                    );
                } else {
                    c.fill_rounded_rect(cx, info_y, cw, info_h, theme::RADIUS_CARD, pal.card_bg);
                    c.stroke_rounded_rect(cx, info_y, cw, info_h, theme::RADIUS_CARD, with_alpha(pal.accent_2, 100));
                }
            }
            self.draw_text(cx + 16, info_y + 12, cx + 400, FontRole::MonoBold, 11, tr(lang, "UNIVERSAL GTA VI PC PORT COMPATIBILITY"), pal.text_muted);
            self.draw_text_right(cx + cw - 16, info_y + 12, cx + 400, FontRole::MonoBold, 10, tr(lang, "ZERO DXGI.DLL PROXY"), pal.accent_2);
            self.draw_text(cx + 16, info_y + 36, cx + cw - 16, FontRole::UiMed, 12, tr(lang, "Supports Victory, Foxhunter, Darner, Vodka, Larp, Clancy & any future DX12 GTA VI PC port."), pal.text_primary);
            let stage_dir_s = crate::ops::standalone_stage_dir().display().to_string();
            let cfg_display = format!("Bundle: {stage_dir_s}");
            self.draw_text(cx + 16, info_y + 60, cx + cw - 16, FontRole::MonoReg, 11, &cfg_display, pal.text_muted);
            let b_y = info_y + 88;
            let b_w = (cw - 32 - 12) / 2;
            let open_rc = UiRect::new(cx + 16, b_y, b_w, 34);
            let clean_rc = UiRect::new(cx + 16 + b_w + 12, b_y, b_w, 34);
            state.hit_rects.push((open_rc, HitId::BtnOpenStandaloneDir));
            state.hit_rects.push((clean_rc, HitId::BtnCleanStandaloneCache));
            self.draw_themed_button(open_rc, tr(lang, "Open Bundle Folder"), pal.accent_2, pal.well_bg, pal.text_primary, state.hover_id == HitId::BtnOpenStandaloneDir, state.pressed_id == HitId::BtnOpenStandaloneDir);
            self.draw_themed_button(clean_rc, tr(lang, "Clean Staged Cache"), pal.warning, pal.well_bg, pal.text_primary, state.hover_id == HitId::BtnCleanStandaloneCache, state.pressed_id == HitId::BtnCleanStandaloneCache);
            return;
        }

        let row1_rc = UiRect::new(cx + 8, pref_y + 78, cw - 16, 28);
        let row2_rc = UiRect::new(cx + 8, pref_y + 108, cw - 16, 28);
        let row3_rc = UiRect::new(cx + 8, pref_y + 138, cw - 16, 28);
        let row4_rc = UiRect::new(cx + 8, pref_y + 168, cw - 16, 28);
        let row5_rc = UiRect::new(cx + 8, pref_y + 198, cw - 16, 28);
        state.hit_rects.push((row1_rc, HitId::ToggleModMenuOnly));
        state.hit_rects.push((row2_rc, HitId::ToggleAutoUpdate));
        state.hit_rects.push((row3_rc, HitId::ToggleAutoInstall));
        state.hit_rects.push((row4_rc, HitId::ToggleCloseOnPlay));
        state.hit_rects.push((row5_rc, HitId::TogglePurge));

        self.draw_toggle_row(row1_rc, HitId::ToggleModMenuOnly, tr(lang, "Only inject [F4] Mod Menu (Trainer Only)"), tr(lang, "Skips Boost, HUD, Governor, DLSS 5 & options.ini edits; keeps [Insert] free."), state.toggle_mod_only_t, pal.accent_2, state.hover_id, pal);
        self.draw_toggle_row(row2_rc, HitId::ToggleAutoUpdate, tr(lang, "Auto-check GitHub for updates on launch"), tr(lang, "Non-blocking WinHTTP check on startup in both Setup and in-game overlay."), state.toggle_upd_t, pal.success, state.hover_id, pal);
        self.draw_toggle_row(row3_rc, HitId::ToggleAutoInstall, tr(lang, "Auto-download & install M0 updates (SHA-256 verified)"), tr(lang, "Self-updates Setup EXE & live-swaps dxgi.dll + trainer DB automatically."), state.toggle_auto_inst_t, pal.accent_2, state.hover_id, pal);
        self.draw_toggle_row(row4_rc, HitId::ToggleCloseOnPlay, tr(lang, "Close launcher automatically when game starts"), tr(lang, "Exits the launcher once the game runs (0 MB RAM / 0% CPU overhead)."), state.toggle_close_play_t, pal.accent_2, state.hover_id, pal);
        self.draw_toggle_row(row5_rc, HitId::TogglePurge, tr(lang, "Delete saved M0ModMenu settings when uninstalling"), tr(lang, "Also removes M0Config.ini, saved slots, and Protagonist Swap settings."), state.toggle_purge_t, pal.warning, state.hover_id, pal);

        // LMB / Bogdy Suite Card OR AMD FSR 4.1.2 & AMD DLSS 5 Add-Ons Card
        let info_y = 342;
        let info_h = if state.is_bogdy() {
            126
        } else if state.is_lmb() {
            96
        } else {
            88
        };
        {
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            if pal.is_plush {
                fill_plush_pillow(
                    &mut c,
                    UiRect::new(cx, info_y, cw, info_h),
                    theme::RADIUS_CARD,
                    Rgba::new(22, 42, 78, 255),
                    Rgba::new(12, 24, 48, 255),
                    pal.border,
                    48,
                    true,
                );
            } else {
                c.fill_rounded_rect(cx, info_y, cw, info_h, theme::RADIUS_CARD, pal.card_bg);
                c.stroke_rounded_rect(cx, info_y, cw, info_h, theme::RADIUS_CARD, pal.border);
            }
        }
        if state.is_bogdy() {
            self.draw_text(
                cx + 16,
                info_y + 10,
                cx + 380,
                FontRole::MonoBold,
                11,
                tr(lang, "NVIDIA VICTORY BOGDY SUITE"),
                pal.text_muted,
            );
            let rt_short = if state.bogdy_rt_enabled {
                if state.bogdy_rt_prepared { "RT: HW" } else { "RT: HW*" }
            } else {
                "RT: Raster"
            };
            let (nv_badge_txt, nv_badge_col) = match (state.bogdy_streamline_shield, state.bogdy_nvprofile_ok) {
                (false, Some(true)) => (format!("✓ VODKA DLSS FG • Heap OK • {rt_short}"), pal.success),
                (false, Some(false)) => (format!("⚠ VODKA DLSS FG • Heap Needs Fix • {rt_short}"), pal.warning),
                (false, None) => (format!("✓ VODKA DLSS FG • {rt_short}"), pal.success),
                (true, Some(true)) => (format!("Shield ON • Heap OK • {rt_short}"), pal.accent_2),
                (true, Some(false)) => (format!("⚠ Shield ON • Heap Needs Fix • {rt_short}"), pal.warning),
                (true, None) => (format!("Shield ON (No FG) • {rt_short}"), pal.accent_2),
            };
            self.draw_text_right(
                cx + cw - 16,
                info_y + 10,
                cx + 250,
                FontRole::MonoBold,
                10,
                &nv_badge_txt,
                nv_badge_col,
            );
            let cache_display = if state.bogdy_cache_dir.is_empty() {
                "Cache: (Auto-detected from launcher-cache-dir.txt)".to_owned()
            } else {
                format!("Shader Cache: {}", state.bogdy_cache_dir)
            };
            self.draw_text_ellipsis(
                cx + 16,
                info_y + 28,
                cx + cw - 16,
                FontRole::MonoReg,
                11,
                &cache_display,
                pal.text_muted,
            );
            let btn_y = info_y + 48;
            let btn2_y = info_y + 84;
            let btn_h = 30;
            let gap = 10;
            let b1_w = 166;
            let b2_w = 166;
            let b3_w = 166;
            let b4_w = (cw - 32 - b1_w - b2_w - b3_w - gap * 3).max(110);
            let b1_rc = UiRect::new(cx + 16, btn_y, b1_w, btn_h);
            let b2_rc = UiRect::new(b1_rc.x + b1_w + gap, btn_y, b2_w, btn_h);
            let b3_rc = UiRect::new(b2_rc.x + b2_w + gap, btn_y, b3_w, btn_h);
            let b4_rc = UiRect::new(b3_rc.x + b3_w + gap, btn_y, b4_w, btn_h);
            let r2_b1_rc = UiRect::new(cx + 16, btn2_y, b1_w, btn_h);
            let r2_b2_rc = UiRect::new(r2_b1_rc.x + b1_w + gap, btn2_y, b2_w, btn_h);
            let r2_b3_rc = UiRect::new(r2_b2_rc.x + b2_w + gap, btn2_y, b3_w, btn_h);
            let r2_b4_rc = UiRect::new(r2_b3_rc.x + b3_w + gap, btn2_y, b4_w, btn_h);
            state.hit_rects.push((b1_rc, HitId::BtnBogdyToggleShield));
            state.hit_rects.push((b2_rc, HitId::BtnBogdyNvProfile));
            state.hit_rects.push((b3_rc, HitId::BtnBogdyPatchEnv));
            state.hit_rects.push((b4_rc, HitId::BtnBogdyOpenCache));
            state.hit_rects.push((r2_b1_rc, HitId::BtnBogdyToggleRt));
            state.hit_rects.push((r2_b2_rc, HitId::BtnBogdyToggleSkipIntro));
            state.hit_rects.push((r2_b3_rc, HitId::BtnBogdyToggleDualSense));
            state.hit_rects.push((r2_b4_rc, HitId::BtnBogdyBridgeDlssNr));

            let (sh_lbl, sh_col) = if state.bogdy_streamline_shield {
                ("DLSS FG: Shield", pal.warning)
            } else {
                ("✓ DLSS FG: VODKA", pal.success)
            };
            let (hp_lbl, hp_col) = match state.bogdy_nvprofile_ok {
                Some(true) => ("✓ NV Heap OK", pal.success),
                Some(false) => ("Fix NV Heap ↗", pal.warning),
                None => ("NV Heap Fix ↗", pal.accent_2),
            };
            let (env_lbl, env_col) = if state.bogdy_env_patched {
                ("✓ ENV_AMD Tuned", pal.success)
            } else {
                ("Patch ENV_AMD", pal.accent)
            };
            let (rt_lbl, rt_col) = if state.bogdy_rt_enabled {
                ("✓ RT: Hardware", pal.success)
            } else {
                ("RT: Fast Raster", pal.accent_2)
            };
            let (intro_lbl, intro_col) = if state.bogdy_skip_intro {
                ("✓ Skip Intro: ON", pal.success)
            } else {
                ("Skip Intro: OFF", pal.text_secondary)
            };
            let (ds_lbl, ds_col) = if state.bogdy_dualsense_on {
                ("✓ DualSense: ON", pal.success)
            } else {
                ("DualSense: OFF", pal.text_secondary)
            };
            let (nr_lbl, nr_col) = if state.bogdy_dlssnr_ready {
                ("✓ DLSS NR OK", pal.success)
            } else {
                ("Bridge DLSS NR", pal.accent_3)
            };
            self.draw_themed_button(b1_rc, sh_lbl, sh_col, pal.well_bg, pal.text_primary, state.hover_id == HitId::BtnBogdyToggleShield, state.pressed_id == HitId::BtnBogdyToggleShield);
            self.draw_themed_button(b2_rc, hp_lbl, hp_col, pal.well_bg, pal.text_primary, state.hover_id == HitId::BtnBogdyNvProfile, state.pressed_id == HitId::BtnBogdyNvProfile);
            self.draw_themed_button(b3_rc, env_lbl, env_col, pal.well_bg, pal.text_primary, state.hover_id == HitId::BtnBogdyPatchEnv, state.pressed_id == HitId::BtnBogdyPatchEnv);
            self.draw_themed_button(b4_rc, "Open Cache ↗", pal.accent_3, pal.well_bg, pal.text_primary, state.hover_id == HitId::BtnBogdyOpenCache, state.pressed_id == HitId::BtnBogdyOpenCache);
            self.draw_themed_button(r2_b1_rc, rt_lbl, rt_col, pal.well_bg, pal.text_primary, state.hover_id == HitId::BtnBogdyToggleRt, state.pressed_id == HitId::BtnBogdyToggleRt);
            self.draw_themed_button(r2_b2_rc, intro_lbl, intro_col, pal.well_bg, pal.text_primary, state.hover_id == HitId::BtnBogdyToggleSkipIntro, state.pressed_id == HitId::BtnBogdyToggleSkipIntro);
            self.draw_themed_button(r2_b3_rc, ds_lbl, ds_col, pal.well_bg, pal.text_primary, state.hover_id == HitId::BtnBogdyToggleDualSense, state.pressed_id == HitId::BtnBogdyToggleDualSense);
            self.draw_themed_button(r2_b4_rc, nr_lbl, nr_col, pal.well_bg, pal.text_primary, state.hover_id == HitId::BtnBogdyBridgeDlssNr, state.pressed_id == HitId::BtnBogdyBridgeDlssNr);
        } else if state.is_lmb() {
            self.draw_text(
                cx + 16,
                info_y + 10,
                cx + 380,
                FontRole::MonoBold,
                11,
                tr(lang, "LARP-MORE-BETTER v0.8.1 SUITE"),
                pal.text_muted,
            );
            let rr_short = if state.lmb_rr_raw { "Beer RR ON" } else { "Beer RR OFF" };
            let rt_short = if state.lmb_rt_crisp { "Crisp RT" } else { "Std RT" };
            let heap_short = match state.lmb_nvprofile_ok {
                Some(true) => "Heap OK",
                Some(false) => "Heap Fix!",
                None => "Heap ?",
            };
            let badge_txt = format!("{rr_short} • {rt_short} • FG {} • {heap_short}", state.lmb_fg_mult);
            let badge_col = if state.lmb_nvprofile_ok == Some(false) {
                pal.warning
            } else if state.lmb_rr_raw {
                pal.success
            } else {
                pal.accent_2
            };
            self.draw_text_right(
                cx + cw - 16,
                info_y + 10,
                cx + 250,
                FontRole::MonoBold,
                10,
                &badge_txt,
                badge_col,
            );
            let cache_display = if state.lmb_cache_dir.is_empty() {
                "Shader Cache: (Auto-detected from lmb.toml)".to_owned()
            } else {
                format!("Shader Cache: {}", state.lmb_cache_dir)
            };
            self.draw_text_ellipsis(
                cx + 16,
                info_y + 28,
                cx + cw - 16,
                FontRole::MonoReg,
                11,
                &cache_display,
                pal.text_muted,
            );
            let btn_y = info_y + 50;
            let btn_h = 30;
            let gap = 10;
            let b1_w = 166;
            let b2_w = 166;
            let b3_w = 166;
            let b4_w = (cw - 32 - b1_w - b2_w - b3_w - gap * 3).max(110);
            let b1_rc = UiRect::new(cx + 16, btn_y, b1_w, btn_h);
            let b2_rc = UiRect::new(b1_rc.x + b1_w + gap, btn_y, b2_w, btn_h);
            let b3_rc = UiRect::new(b2_rc.x + b2_w + gap, btn_y, b3_w, btn_h);
            let b4_rc = UiRect::new(b3_rc.x + b3_w + gap, btn_y, b4_w, btn_h);
            state.hit_rects.push((b1_rc, HitId::BtnLmbToggleRrRaw));
            state.hit_rects.push((b2_rc, HitId::BtnLmbCycleFg));
            state.hit_rects.push((b3_rc, HitId::BtnLmbNvProfile));
            state.hit_rects.push((b4_rc, HitId::BtnLmbOpenCache));

            let (rr_lbl, rr_col) = if state.lmb_rr_raw {
                ("✓ Beer RR: ON", pal.success)
            } else {
                ("Beer RR: OFF", pal.text_secondary)
            };
            let fg_lbl = format!("FG: {}", state.lmb_fg_mult);
            let fg_col = if state.lmb_fg_mult.eq_ignore_ascii_case("off") {
                pal.accent_2
            } else {
                pal.success
            };
            let (hp_lbl, hp_col) = match state.lmb_nvprofile_ok {
                Some(true) => ("✓ NV Heap OK", pal.success),
                Some(false) => ("Fix NV Heap ↗", pal.warning),
                None => ("NV Heap Fix ↗", pal.accent_2),
            };
            self.draw_themed_button(b1_rc, rr_lbl, rr_col, pal.well_bg, pal.text_primary, state.hover_id == HitId::BtnLmbToggleRrRaw, state.pressed_id == HitId::BtnLmbToggleRrRaw);
            self.draw_themed_button(b2_rc, &fg_lbl, fg_col, pal.well_bg, pal.text_primary, state.hover_id == HitId::BtnLmbCycleFg, state.pressed_id == HitId::BtnLmbCycleFg);
            self.draw_themed_button(b3_rc, hp_lbl, hp_col, pal.well_bg, pal.text_primary, state.hover_id == HitId::BtnLmbNvProfile, state.pressed_id == HitId::BtnLmbNvProfile);
            self.draw_themed_button(b4_rc, "Open Cache ↗", pal.accent_3, pal.well_bg, pal.text_primary, state.hover_id == HitId::BtnLmbOpenCache, state.pressed_id == HitId::BtnLmbOpenCache);
        } else {
        self.draw_text(cx + 16, info_y + 10, cx + 380, FontRole::MonoBold, 11, tr(lang, "AMD FSR 4.1.2 & AMD DLSS 5 ADD-ONS"), pal.text_muted);
        let amd_badge_txt = if state.fsr_update_required || state.amdnr_update_required {
            tr(lang, "↑ Update Required").to_owned()
        } else if state.amd_nr_backend.is_installed() {
            format!("✓ {}", state.amd_nr_backend.short_badge())
        } else if state.fsr_latest_ready {
            "✓ FSR 4.1.2 + FG 4.0.2".to_owned()
        } else {
            tr(lang, "SDK 2.4.0 (MIT Signed)").to_owned()
        };
        let amd_badge_col = if state.fsr_update_required || state.amdnr_update_required {
            pal.warning
        } else if state.fsr_latest_ready || state.amd_nr_backend.is_installed() {
            pal.success
        } else {
            pal.accent_2
        };
        self.draw_text_right(
            cx + cw - 16,
            info_y + 10,
            cx + 330,
            FontRole::MonoBold,
            10,
            &amd_badge_txt,
            amd_badge_col,
        );
        let cfg_display = if state.larp_path_text.is_empty() {
            tr(lang, "Config: (Select a Larp / VODKA folder on Dashboard first)").to_owned()
        } else {
            i18n_setup::fmt_config_path(lang, &state.larp_path_text)
        };
        self.draw_text(cx + 16, info_y + 28, cx + cw - 16, FontRole::MonoReg, 11, &cfg_display, pal.text_muted);
        let btn_y = info_y + 48;
        let btn_h = 30;
        let gap = 10;
        let fsr_w = 166;
        let amdnr_w = 176;
        let amdlss_w = 140;
        let nh_w = (cw - 32 - fsr_w - amdnr_w - amdlss_w - gap * 3).max(110);
        let fsr_rc = UiRect::new(cx + 16, btn_y, fsr_w, btn_h);
        let amdnr_rc = UiRect::new(fsr_rc.x + fsr_w + gap, btn_y, amdnr_w, btn_h);
        let amdlss_rc = UiRect::new(amdnr_rc.x + amdnr_w + gap, btn_y, amdlss_w, btn_h);
        let nh_rc = UiRect::new(amdlss_rc.x + amdlss_w + gap, btn_y, nh_w, btn_h);
        state.hit_rects.push((fsr_rc, HitId::BtnInstallFsr));
        state.hit_rects.push((amdnr_rc, HitId::BtnInstallAmdnr));
        state.hit_rects.push((amdlss_rc, HitId::BtnOpenAmdlss5));
        state.hit_rects.push((nh_rc, HitId::BtnOpenNeuralHub));
        let fsr_btn_label = if state.fsr_update_required {
            tr(lang, "↑ Update FSR 4.1.2")
        } else if state.fsr_latest_ready {
            "✓ FSR 4.1.2"
        } else {
            tr(lang, "Install FSR 4.1.2")
        };
        let fsr_btn_col = if state.fsr_update_required {
            pal.warning
        } else if state.fsr_latest_ready {
            pal.success
        } else {
            pal.accent_2
        };
        self.draw_themed_button(fsr_rc, fsr_btn_label, fsr_btn_col, pal.well_bg, pal.text_primary, state.hover_id == HitId::BtnInstallFsr, state.pressed_id == HitId::BtnInstallFsr);
        let amdnr_btn_label = if state.amdnr_update_required {
            tr(lang, "↑ Update AMDNR")
        } else if state.amdnr_launcher_ready {
            tr(lang, "▶ Launch AMDNR")
        } else {
            tr(lang, "AMDNR 0.3.5.8 ↓")
        };
        let amdnr_btn_col = if state.amdnr_update_required {
            pal.warning
        } else if state.amd_nr_backend == m0_mod_menu::amd_support::AmdNeuralBackend::AmdnrOptiScaler || state.amdnr_launcher_ready {
            pal.success
        } else {
            pal.accent_2
        };
        self.draw_themed_button(amdnr_rc, amdnr_btn_label, amdnr_btn_col, pal.well_bg, pal.text_primary, state.hover_id == HitId::BtnInstallAmdnr, state.pressed_id == HitId::BtnInstallAmdnr);
        self.draw_themed_button(amdlss_rc, "AMDLSS5 ↗", pal.accent, pal.well_bg, pal.text_primary, state.hover_id == HitId::BtnOpenAmdlss5, state.pressed_id == HitId::BtnOpenAmdlss5);
        self.draw_themed_button(nh_rc, "NeuralHub ↗", pal.accent_3, pal.well_bg, pal.text_primary, state.hover_id == HitId::BtnOpenNeuralHub, state.pressed_id == HitId::BtnOpenNeuralHub);
        }

        // Danger Zone Card (y = 442..556 on standard; y = 450..564 on LMB; y = 478..592 on 2-row Bogdy suite)
        let dz_y = if state.is_bogdy() {
            478
        } else if state.is_lmb() {
            450
        } else {
            442
        };
        let dz_h = 114;
        let safe_rc = UiRect::new(cx + cw - 364, dz_y + 66, 170, 36);
        let uninst_rc = UiRect::new(cx + cw - 184, dz_y + 66, 168, 36);
        state.hit_rects.push((safe_rc, HitId::BtnSafeLaunch));
        state.hit_rects.push((uninst_rc, HitId::BtnDangerUninstall));
        {
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            c.fill_rounded_rect(cx, dz_y, cw, dz_h, theme::RADIUS_CARD, with_alpha(pal.danger, 24));
            c.stroke_rounded_rect(cx, dz_y, cw, dz_h, theme::RADIUS_CARD, with_alpha(pal.danger, 110));
            c.draw_warning_icon(cx + 24, dz_y + 22, pal.danger);
        }
        self.draw_text(cx + 42, dz_y + 13, cx + cw - 16, FontRole::MonoBold, 12, tr(lang, "DANGER ZONE"), pal.danger);
        let dz_sub = state
            .recent_crash_note
            .as_deref()
            .unwrap_or_else(|| tr(lang, "Removes M0 dxgi.dll / mods\\M0ModMenu.dll and cleanly restores any chained dxgi_chain.dll."));
        let dz_sub_col = if state.recent_crash_note.is_some() {
            pal.warning
        } else {
            pal.text_secondary
        };
        self.draw_text_ellipsis(cx + 16, dz_y + 39, cx + cw - 16, FontRole::UiReg, 12, dz_sub, dz_sub_col);
        self.draw_text_ellipsis(
            cx + 16,
            dz_y + 76,
            safe_rc.x - 10,
            FontRole::UiReg,
            11,
            if state.purge_on_uninstall {
                tr(lang, "Purge ON: saved M0ModMenu settings will also be deleted.")
            } else {
                tr(lang, "Purge OFF: your saved M0Config.ini & presets will be kept.")
            },
            pal.text_muted,
        );
        self.draw_themed_button(safe_rc, tr(lang, "Safe Launch (No FG/RT)"), pal.warning, pal.well_bg, pal.text_primary, state.hover_id == HitId::BtnSafeLaunch, state.pressed_id == HitId::BtnSafeLaunch);
        self.draw_themed_button(uninst_rc, tr(lang, "Uninstall M0"), pal.danger, pal.well_bg, pal.text_primary, state.hover_id == HitId::BtnDangerUninstall, state.pressed_id == HitId::BtnDangerUninstall);
    }

    fn draw_selector_pill(
        &mut self,
        prc: UiRect,
        label: &str,
        active: bool,
        hovered: bool,
        pressed: bool,
        pal: &ThemePalette,
    ) {
        let (bg, brd, txt_col) = if active {
            (with_alpha(pal.accent, 52), pal.accent_2, pal.text_primary)
        } else if pressed {
            (Rgba::new(255, 255, 255, 22), pal.border_strong, pal.text_primary)
        } else if hovered {
            (Rgba::new(255, 255, 255, 14), pal.border_strong, pal.text_primary)
        } else {
            (pal.well_bg, pal.border, pal.text_secondary)
        };
        {
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            if pal.is_plush && active {
                fill_plush_pillow(
                    &mut c,
                    prc,
                    7,
                    Rgba::new(34, 96, 210, 255),
                    Rgba::new(18, 56, 142, 255),
                    pal.accent_2,
                    64,
                    false,
                );
            } else {
                c.fill_rounded_rect(prc.x, prc.y, prc.w, prc.h, 7, bg);
                c.stroke_rounded_rect(prc.x, prc.y, prc.w, prc.h, 7, brd);
            }
        }
        let lbl = if active { format!("✓ {label}") } else { label.to_owned() };
        let mut px = 11;
        let mut tw = self.measure(FontRole::UiBold, px, &lbl);
        if tw > prc.w - 8 {
            px = 10;
            tw = self.measure(FontRole::UiBold, px, &lbl);
        }
        let tx = prc.x + ((prc.w - tw) / 2).max(3);
        self.draw_text(tx, prc.y + 6, prc.x + prc.w - 3, FontRole::UiBold, px, &lbl, txt_col);
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_toggle_row(
        &mut self,
        rc: UiRect,
        hit: HitId,
        title: &str,
        desc: &str,
        anim_t: f32,
        on_col: Rgba,
        hover_id: HitId,
        pal: &ThemePalette,
    ) {
        if hover_id == hit {
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            c.fill_rounded_rect(rc.x, rc.y, rc.w, rc.h, 8, Rgba::new(255, 255, 255, 10));
        }
        self.draw_text(rc.x + 10, rc.y + 2, rc.x + rc.w - 72, FontRole::UiBold, 12, title, pal.text_primary);
        self.draw_text(rc.x + 10, rc.y + 18, rc.x + rc.w - 72, FontRole::UiReg, 11, desc, pal.text_muted);
        let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
        c.draw_toggle_switch(rc.x + rc.w - 56, rc.y + 7, 44, 21, anim_t, on_col, 1.0);
    }

    fn draw_activity_drawer(&mut self, state: &mut LauncherState, pal: &ThemePalette) {
        let lang = state.language;
        let t = state.drawer_t.clamp(0.0, 1.0);
        let dh = ((DRAWER_MAX_H as f32) * t).round() as i32;
        if dh < 12 {
            return;
        }
        let dx = CONTENT_X + 1;
        let dw = CONTENT_W - 2;
        let dy = BASE_H - dh;

        let copy_rc = UiRect::new(dx + dw - 142, dy + 6, 86, 24);
        let close_rc = UiRect::new(dx + dw - 48, dy + 6, 36, 24);
        state.hit_rects.push((UiRect::new(dx, dy, dw, dh), HitId::None));
        state.hit_rects.push((copy_rc, HitId::DrawerCopyLog));
        state.hit_rects.push((close_rc, HitId::DrawerClose));

        {
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            c.fill_rect(dx, dy, dw, dh, pal.well_bg);
            c.fill_rect(dx, dy, dw, 1, with_alpha(pal.accent_2, 130));
            c.fill_rect(dx, dy + 1, dw, 35, pal.topbar_bg);
            c.fill_rect(dx, dy + 36, dw, 1, pal.border);
        }
        self.draw_text(dx + 14, dy + 11, dx + 260, FontRole::MonoBold, 11, tr(lang, "ACTIVITY LOG  •  CONSOLE"), pal.accent_2);
        let copied = state.copied_log_until.is_some();
        self.draw_themed_button(
            copy_rc,
            if copied { tr(lang, "✓ Copied!") } else { tr(lang, "Copy Log") },
            if copied { pal.success } else { pal.accent_2 },
            pal.well_bg,
            pal.text_primary,
            state.hover_id == HitId::DrawerCopyLog,
            state.pressed_id == HitId::DrawerCopyLog,
        );
        self.draw_themed_button(
            close_rc,
            "×",
            pal.text_muted,
            pal.well_bg,
            pal.text_primary,
            state.hover_id == HitId::DrawerClose,
            state.pressed_id == HitId::DrawerClose,
        );

        let line_h = 18;
        let area_y = dy + 42;
        let area_h = (dh - 48).max(0);
        let max_lines = (area_h / line_h).max(0) as usize;
        let total = state.logs.len();
        let max_scroll = total.saturating_sub(max_lines);
        let scroll = state.log_scroll.min(max_scroll);
        let end = total.saturating_sub(scroll);
        let start = end.saturating_sub(max_lines);

        for (slot, entry) in state.logs[start..end].iter().enumerate() {
            let ly = area_y + slot as i32 * line_h;
            let (tag, col) = match entry.severity {
                LogSeverity::Info => ("INFO", pal.accent_2),
                LogSeverity::Success => ("OK  ", pal.success),
                LogSeverity::Warn => ("WARN", pal.warning),
                LogSeverity::Error => ("ERR ", pal.danger),
            };
            self.draw_text(dx + 14, ly, dx + 58, FontRole::MonoReg, 11, &entry.stamp, pal.text_muted);
            self.draw_text(dx + 60, ly, dx + 100, FontRole::MonoBold, 11, tag, col);
            self.draw_text(dx + 104, ly, dx + dw - 18, FontRole::MonoReg, 11, &entry.text, pal.text_secondary);
        }

        if total > max_lines && area_h > 20 {
            let track_x = dx + dw - 9;
            let thumb_h = ((max_lines as f32 / total as f32) * area_h as f32).round().clamp(20.0, area_h as f32) as i32;
            let frac = 1.0 - (scroll as f32 / max_scroll.max(1) as f32);
            let thumb_y = area_y + ((area_h - thumb_h) as f32 * frac).round() as i32;
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            c.fill_rounded_rect(track_x, area_y, 4, area_h, 2, Rgba::new(255, 255, 255, 18));
            c.fill_rounded_rect(track_x, thumb_y, 4, thumb_h, 2, with_alpha(pal.accent_2, 170));
        }
    }

    fn draw_uninstall_modal(&mut self, state: &mut LauncherState, pal: &ThemePalette) {
        let lang = state.language;
        let a = state.modal_t.clamp(0.0, 1.0);
        let mw = 440;
        let mh = 204;
        let mx = (BASE_W - mw) / 2;
        let my = (BASE_H - mh) / 2 + ((1.0 - a) * 10.0).round() as i32;

        let cancel_rc = UiRect::new(mx + mw - 274, my + mh - 52, 116, 36);
        let confirm_rc = UiRect::new(mx + mw - 148, my + mh - 52, 132, 36);
        state.hit_rects.push((UiRect::new(0, 0, BASE_W, BASE_H), HitId::ModalBackdrop));
        state.hit_rects.push((cancel_rc, HitId::ModalCancelUninstall));
        state.hit_rects.push((confirm_rc, HitId::ModalConfirmUninstall));

        {
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            c.fill_rect(0, 0, BASE_W, BASE_H, Rgba::new(4, 6, 10, (186.0 * a) as u8));
            c.draw_soft_shadow(mx, my, mw, mh, 12, (150.0 * a) as u8);
            c.fill_rounded_rect(mx, my, mw, mh, 12, scale_alpha(pal.card_bg, a));
            c.fill_rect(mx + 12, my, mw - 24, 2, scale_alpha(pal.danger, a));
            c.stroke_rounded_rect(mx, my, mw, mh, 12, scale_alpha(with_alpha(pal.danger, 140), a));
            c.draw_warning_icon(mx + 28, my + 32, scale_alpha(pal.danger, a));
        }
        self.draw_text(mx + 48, my + 22, mx + mw - 16, FontRole::Title, 16, tr(lang, "Uninstall M0 Mod Menu?"), scale_alpha(pal.text_primary, a));
        self.draw_text(mx + 20, my + 62, mx + mw - 20, FontRole::UiReg, 13, tr(lang, "This removes M0 dxgi.dll / mods\\M0ModMenu.dll and restores any"), scale_alpha(pal.text_secondary, a));
        self.draw_text(mx + 20, my + 82, mx + mw - 20, FontRole::UiReg, 13, tr(lang, "chained third-party overlay automatically."), scale_alpha(pal.text_secondary, a));
        self.draw_text(
            mx + 20,
            my + 112,
            mx + mw - 20,
            FontRole::MonoBold,
            11,
            if state.purge_on_uninstall {
                tr(lang, "PURGE ENABLED: Saved M0Config.ini & slots will be deleted.")
            } else {
                tr(lang, "Saved M0Config.ini & presets will be preserved.")
            },
            scale_alpha(if state.purge_on_uninstall { pal.danger } else { pal.text_muted }, a),
        );
        self.draw_themed_button(cancel_rc, tr(lang, "Cancel"), pal.text_secondary, pal.well_bg, pal.text_primary, state.hover_id == HitId::ModalCancelUninstall, state.pressed_id == HitId::ModalCancelUninstall);
        self.draw_themed_button(confirm_rc, tr(lang, "Yes, Uninstall"), pal.danger, pal.well_bg, pal.text_primary, state.hover_id == HitId::ModalConfirmUninstall, state.pressed_id == HitId::ModalConfirmUninstall);
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_plush_action_button(
        &mut self,
        rc: UiRect,
        label: &str,
        top_col: Rgba,
        bot_col: Rgba,
        border_col: Rgba,
        hovered: bool,
        pressed: bool,
    ) {
        let t_col = if pressed {
            lerp_rgba(top_col, Rgba::new(0, 0, 0, 255), 0.16)
        } else if hovered {
            lerp_rgba(top_col, Rgba::new(255, 255, 255, 255), 0.12)
        } else {
            top_col
        };
        let brd = if hovered || pressed {
            lerp_rgba(border_col, Rgba::new(255, 255, 255, 255), 0.3)
        } else {
            border_col
        };
        {
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            fill_plush_pillow(&mut c, rc, theme::RADIUS_CONTROL, t_col, bot_col, brd, 68, false);
        }
        let mut px = 12;
        let mut tw = self.measure(FontRole::UiBold, px, label);
        while px > 8 && tw > rc.w - 10 {
            px -= 1;
            tw = self.measure(FontRole::UiBold, px, label);
        }
        let draw_x = rc.x + ((rc.w - tw) / 2).max(4);
        self.draw_text_ellipsis(
            draw_x,
            rc.y + (rc.h - px) / 2 - 2,
            rc.x + rc.w - 4,
            FontRole::UiBold,
            px,
            label,
            Rgba::new(246, 248, 255, 255),
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_themed_button(
        &mut self,
        rc: UiRect,
        label: &str,
        accent: Rgba,
        well_bg: Rgba,
        text_primary: Rgba,
        hovered: bool,
        pressed: bool,
    ) {
        let bg = if pressed {
            with_alpha(accent, 48)
        } else if hovered {
            with_alpha(accent, 32)
        } else {
            well_bg
        };
        let border = if hovered || pressed { with_alpha(accent, 200) } else { with_alpha(accent, 105) };
        let fg = if hovered || pressed { text_primary } else { lerp_rgba(text_primary, accent, 0.25) };
        {
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            c.fill_rounded_rect(rc.x, rc.y, rc.w, rc.h, theme::RADIUS_CONTROL, bg);
            c.stroke_rounded_rect(rc.x, rc.y, rc.w, rc.h, theme::RADIUS_CONTROL, border);
        }
        let mut px = if rc.h <= 26 { 11 } else { 12 };
        let mut tw = self.measure(FontRole::UiBold, px, label);
        while px > 8 && tw > rc.w - 10 {
            px -= 1;
            tw = self.measure(FontRole::UiBold, px, label);
        }
        let draw_x = rc.x + ((rc.w - tw) / 2).max(4);
        self.draw_text_ellipsis(
            draw_x,
            rc.y + (rc.h - px) / 2 - 2,
            rc.x + rc.w - 4,
            FontRole::UiBold,
            px,
            label,
            fg,
        );
    }

    pub(crate) fn draw_m0_logo_scaled(&mut self, x: i32, y: i32, dst_w: usize, dst_h: usize) {
        if dst_w == 0 || dst_h == 0 {
            return;
        }
        let px_x = (x as f32 * self.scale).round() as i32;
        let px_y = (y as f32 * self.scale).round() as i32;
        let pw = ((dst_w as f32 * self.scale).round() as usize).max(1);
        let ph = ((dst_h as f32 * self.scale).round() as usize).max(1);
        let key = (0u8, pw, ph);
        if !self.scaled_icons.contains_key(&key) {
            self.scaled_icons.insert(key, resample_badge(pw, ph));
        }
        let Self {
            pixels,
            w,
            h,
            scaled_icons,
            ..
        } = self;
        if let Some(buf) = scaled_icons.get(&key) {
            blit_premul_slice(pixels, *w, *h, px_x, px_y, pw, ph, buf);
        }
    }

    pub(crate) fn draw_m0_logo_watermark(&mut self, x: i32, y: i32, alpha: f32) {
        self.blit_premul_alpha(
            x,
            y,
            M0_LOGO_SRC_W,
            M0_LOGO_SRC_H,
            m0_logo_pixels_watermark(),
            alpha,
        );
    }

    pub(crate) fn draw_discord_logo_scaled(&mut self, x: i32, y: i32, size: usize) {
        if size == 0 {
            return;
        }
        let px_x = (x as f32 * self.scale).round() as i32;
        let px_y = (y as f32 * self.scale).round() as i32;
        let ps = ((size as f32 * self.scale).round() as usize).max(1);
        let key = (1u8, ps, ps);
        if !self.scaled_icons.contains_key(&key) {
            self.scaled_icons.insert(
                key,
                resample_rgba_buf(DISCORD_LOGO_RAW, BRAND_ICON_SRC, BRAND_ICON_SRC, ps, ps),
            );
        }
        let Self {
            pixels,
            w,
            h,
            scaled_icons,
            ..
        } = self;
        if let Some(buf) = scaled_icons.get(&key) {
            blit_premul_slice(pixels, *w, *h, px_x, px_y, ps, ps, buf);
        }
    }

    pub(crate) fn draw_bmac_logo_scaled(&mut self, x: i32, y: i32, size: usize) {
        if size == 0 {
            return;
        }
        let px_x = (x as f32 * self.scale).round() as i32;
        let px_y = (y as f32 * self.scale).round() as i32;
        let ps = ((size as f32 * self.scale).round() as usize).max(1);
        let key = (2u8, ps, ps);
        if !self.scaled_icons.contains_key(&key) {
            self.scaled_icons.insert(
                key,
                resample_rgba_buf(BMAC_LOGO_RAW, BRAND_ICON_SRC, BRAND_ICON_SRC, ps, ps),
            );
        }
        let Self {
            pixels,
            w,
            h,
            scaled_icons,
            ..
        } = self;
        if let Some(buf) = scaled_icons.get(&key) {
            blit_premul_slice(pixels, *w, *h, px_x, px_y, ps, ps, buf);
        }
    }

    #[allow(dead_code)]
    fn blit_premul(&mut self, dx: i32, dy: i32, iw: usize, ih: usize, src: &[u32]) {
        blit_premul_slice(&mut self.pixels, self.w, self.h, dx, dy, iw, ih, src);
    }

    fn blit_premul_alpha(
        &mut self,
        dx: i32,
        dy: i32,
        iw: usize,
        ih: usize,
        src: &[u32],
        alpha_scale: f32,
    ) {
        let scale = alpha_scale.clamp(0.0, 1.0);
        for sy in 0..ih {
            let py = dy + sy as i32;
            if py < 0 || py >= self.h as i32 {
                continue;
            }
            for sx in 0..iw {
                let px = dx + sx as i32;
                if px < 0 || px >= self.w as i32 {
                    continue;
                }
                let sp = src[sy * iw + sx];
                let raw_a = (sp >> 24) & 0xFF;
                if raw_a == 0 {
                    continue;
                }
                let sa = ((raw_a as f32 * scale).round() as u32).min(255);
                if sa == 0 {
                    continue;
                }
                let sr = (((sp >> 16) & 0xFF) as f32 * scale).round() as u32;
                let sg = (((sp >> 8) & 0xFF) as f32 * scale).round() as u32;
                let sb = ((sp & 0xFF) as f32 * scale).round() as u32;
                let di = py as usize * self.w + px as usize;
                let inv = 255 - sa;
                let dp = self.pixels[di];
                let or = (sr + (((dp >> 16) & 0xFF) * inv + 127) / 255).min(255);
                let og = (sg + (((dp >> 8) & 0xFF) * inv + 127) / 255).min(255);
                let ob = (sb + ((dp & 0xFF) * inv + 127) / 255).min(255);
                self.pixels[di] = (0xFF << 24) | (or << 16) | (og << 8) | ob;
            }
        }
    }

    pub(crate) fn measure(&mut self, role: FontRole, px: i32, text: &str) -> i32 {
        #[cfg(windows)]
        let phys_px = self.eff_phys_px(px);
        #[cfg(windows)]
        {
            if let Some(ref mut tc) = self.text {
                let pw = tc.measure_width(role, phys_px, text) as f32;
                return (pw / self.scale.max(0.5)).ceil() as i32;
            }
        }
        let _ = phys_px;
        (text.len() as i32) * (px / 2).max(6)
    }

    pub(crate) fn draw_text_right(
        &mut self,
        right_x: i32,
        y: i32,
        min_x: i32,
        role: FontRole,
        px: i32,
        text: &str,
        color: Rgba,
    ) {
        let w = (self.measure(role, px, text) - 5).max(0);
        let x = (right_x - w).max(min_x);
        self.draw_text(x, y, right_x + 4, role, px, text, color);
    }

    pub(crate) fn draw_text_ellipsis(
        &mut self,
        x: i32,
        y: i32,
        max_x: i32,
        role: FontRole,
        px: i32,
        text: &str,
        color: Rgba,
    ) {
        let avail = (max_x - x).max(0);
        if self.measure(role, px, text) <= avail {
            self.draw_text(x, y, max_x, role, px, text, color);
            return;
        }
        let ell_w = self.measure(role, px, "…");
        let budget = (avail - ell_w).max(0);
        let mut bounds: Vec<usize> = text.char_indices().map(|(i, _)| i).collect();
        bounds.push(text.len());
        let mut lo = 0usize;
        let mut hi = bounds.len().saturating_sub(1);
        let mut best = 0usize;
        while lo <= hi {
            let mid = lo + (hi - lo) / 2;
            let idx = bounds[mid];
            if self.measure(role, px, &text[..idx]) <= budget {
                best = idx;
                lo = mid + 1;
            } else if mid == 0 {
                break;
            } else {
                hi = mid - 1;
            }
        }
        let clipped = if best > 0 {
            format!("{}…", text[..best].trim_end())
        } else {
            "…".to_owned()
        };
        self.draw_text(x, y, max_x, role, px, &clipped, color);
    }

    pub(crate) fn draw_text(
        &mut self,
        x: i32,
        y: i32,
        max_x: i32,
        role: FontRole,
        px: i32,
        text: &str,
        color: Rgba,
    ) {
        if max_x <= x || color.a == 0 {
            return;
        }
        let phys_px = self.eff_phys_px(px);
        let px_x0 = (x as f32 * self.scale).round() as i32;
        let px_y0 = (y as f32 * self.scale).round() as i32;
        let xlim = ((max_x as f32 * self.scale).round() as i32).min(self.w as i32);
        #[cfg(windows)]
        {
            let Self {
                pixels,
                w,
                h,
                text: text_cache,
                ..
            } = self;
            let Some(tc) = text_cache.as_mut() else {
                return;
            };
            let g = tc.rasterize(role, phys_px, text);
            let dst_w = *w;
            let dst_h = *h as i32;
            for gy in 0..g.h {
                let py = px_y0 + gy as i32;
                if py < 0 || py >= dst_h {
                    continue;
                }
                let row_off = py as usize * dst_w;
                let m_off = gy * g.w;
                for gx in 0..g.w {
                    let px_x = px_x0 + gx as i32;
                    if px_x < 0 {
                        continue;
                    }
                    if px_x >= xlim {
                        break;
                    }
                    let [cr, cg, cb] = g.rgb_cov[m_off + gx];
                    if cr == 0 && cg == 0 && cb == 0 {
                        continue;
                    }
                    let idx = row_off + px_x as usize;
                    pixels[idx] = blend_cleartype_rgb(pixels[idx], color, cr, cg, cb);
                }
            }
        }
        #[cfg(not(windows))]
        {
            let _ = (phys_px, px_x0, px_y0, xlim, role, text, color);
        }
    }
}

fn blit_premul_slice(
    dst: &mut [u32],
    dw: usize,
    dh: usize,
    dx: i32,
    dy: i32,
    iw: usize,
    ih: usize,
    src: &[u32],
) {
    let dw_i = dw as i32;
    let dh_i = dh as i32;
    for sy in 0..ih {
        let py = dy + sy as i32;
        if py < 0 || py >= dh_i {
            continue;
        }
        for sx in 0..iw {
            let px = dx + sx as i32;
            if px < 0 || px >= dw_i {
                continue;
            }
            let sp = src[sy * iw + sx];
            let sa = (sp >> 24) & 0xFF;
            if sa == 0 {
                continue;
            }
            let di = py as usize * dw + px as usize;
            if sa == 255 {
                dst[di] = sp;
            } else {
                let inv = 255 - sa;
                let dp = dst[di];
                let or = (((sp >> 16) & 0xFF) + (((dp >> 16) & 0xFF) * inv + 127) / 255).min(255);
                let og = (((sp >> 8) & 0xFF) + (((dp >> 8) & 0xFF) * inv + 127) / 255).min(255);
                let ob = ((sp & 0xFF) + ((dp & 0xFF) * inv + 127) / 255).min(255);
                dst[di] = (0xFF << 24) | (or << 16) | (og << 8) | ob;
            }
        }
    }
}

/// Blends a single pixel into `CanvasBuf` with alpha clipping.
#[inline]
fn blend_px(c: &mut CanvasBuf<'_>, x: i32, y: i32, col: Rgba) {
    if x < 0 || y < 0 || x >= c.w as i32 || y >= c.h as i32 || col.a == 0 {
        return;
    }
    let idx = y as usize * c.w + x as usize;
    c.pixels[idx] = blend_premul(c.pixels[idx], col.r, col.g, col.b, col.a);
}

/// Fast deterministic integer hash for subtle tactile velvet/plush fabric grain.
#[inline]
fn velvet_noise(x: i32, y: i32, seed: u32) -> i32 {
    let mut h = (x as u32).wrapping_mul(374_761_393)
        ^ (y as u32).wrapping_mul(668_265_263)
        ^ seed.wrapping_mul(2_246_822_519);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    ((h ^ (h >> 16)) & 7) as i32 - 3
}

/// Renders a plush velvet fabric backdrop with vertical gradient, soft sheen, and subtle nap grain.
#[allow(clippy::too_many_arguments)]
fn draw_velvet_backdrop(
    c: &mut CanvasBuf<'_>,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    top_col: Rgba,
    bot_col: Rgba,
    seed: u32,
) {
    let x0 = x.max(0);
    let y0 = y.max(0);
    let x1 = (x + w).min(c.w as i32);
    let y1 = (y + h).min(c.h as i32);
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    let hf = h.max(1) as f32;
    let wf = w.max(1) as f32;
    for py in y0..y1 {
        let ty = ((py - y) as f32 / hf).clamp(0.0, 1.0);
        let row_base = lerp_rgba(top_col, bot_col, ty);
        let row_off = py as usize * c.w;
        for px in x0..x1 {
            let tx = ((px - x) as f32 / wf).clamp(0.0, 1.0);
            // Gentle diagonal velvet nap sheen + micro fabric grain
            let wave = (((px as f32 * 0.022 + py as f32 * 0.014).sin()) * 3.0) as i32;
            let edge_vig = ((tx - 0.5).abs() * -6.0) as i32;
            let grain = velvet_noise(px, py, seed);
            let delta = wave + edge_vig + grain;
            let r = (i32::from(row_base.r) + delta).clamp(0, 255) as u8;
            let g = (i32::from(row_base.g) + delta).clamp(0, 255) as u8;
            let b = (i32::from(row_base.b) + delta + 1).clamp(0, 255) as u8;
            c.pixels[row_off + px as usize] =
                (0xFFu32 << 24) | (u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b);
        }
    }
}

/// Renders a 3D cushioned, glossy bevelled plush pillow card/button with SDF antialiasing,
/// top specular highlight, bottom inner shade, and optional velvet texture.
#[allow(clippy::too_many_arguments)]
fn fill_plush_pillow(
    c: &mut CanvasBuf<'_>,
    rc: UiRect,
    radius: i32,
    top_col: Rgba,
    bot_col: Rgba,
    border_col: Rgba,
    gloss_alpha: u8,
    velvet_grain: bool,
) {
    if rc.w <= 2 || rc.h <= 2 {
        return;
    }
    // Soft multi-layer elevation drop shadow beneath the pillow
    c.draw_soft_shadow(rc.x, rc.y + 2, rc.w, rc.h, radius, 82);

    let r = (radius as f32).min(rc.w as f32 * 0.5).min(rc.h as f32 * 0.5);
    let cx = rc.x as f32 + rc.w as f32 * 0.5;
    let cy = rc.y as f32 + rc.h as f32 * 0.5;
    let half_w = rc.w as f32 * 0.5 - r;
    let half_h = rc.h as f32 * 0.5 - r;

    let x0 = (rc.x - 1).max(0);
    let y0 = (rc.y - 1).max(0);
    let x1 = (rc.x + rc.w + 1).min(c.w as i32);
    let y1 = (rc.y + rc.h + 1).min(c.h as i32);
    let hf = rc.h.max(1) as f32;
    let wf = rc.w.max(1) as f32;

    for py in y0..y1 {
        let ty = ((py - rc.y) as f32 / hf).clamp(0.0, 1.0);
        let dy = (py as f32 + 0.5 - cy).abs() - half_h;
        let row_base = lerp_rgba(top_col, bot_col, ty);
        let row_off = py as usize * c.w;

        for px in x0..x1 {
            let dx = (px as f32 + 0.5 - cx).abs() - half_w;
            let ox = dx.max(0.0);
            let oy = dy.max(0.0);
            let sdf = (ox * ox + oy * oy).sqrt() + dx.max(dy).min(0.0) - r;
            let cov = (0.5 - sdf).clamp(0.0, 1.0);
            if cov <= 0.005 {
                continue;
            }
            let tx = ((px - rc.x) as f32 / wf).clamp(0.0, 1.0);
            // Cushioned pillow dome shading: brighter slightly above center, darker toward sides/bottom
            let bulge = (1.0 - ((tx - 0.5) * 1.65).powi(2) - ((ty - 0.34) * 1.45).powi(2)).clamp(0.0, 1.0);
            let inner_bevel = (-sdf).clamp(0.0, 4.0);
            let top_gloss = if ty < 0.24 && inner_bevel < 3.0 {
                (1.0 - ty / 0.24) * (1.0 - inner_bevel / 3.0) * (gloss_alpha as f32 / 255.0)
            } else {
                0.0
            };
            let bot_shade = if ty > 0.78 {
                ((ty - 0.78) / 0.22) * -18.0
            } else {
                0.0
            };
            let grain = if velvet_grain { velvet_noise(px, py, 97) } else { 0 };
            let lift = (bulge * 14.0 + top_gloss * 56.0 + bot_shade) as i32 + grain;

            let mut cr = (i32::from(row_base.r) + lift).clamp(0, 255) as u8;
            let mut cg = (i32::from(row_base.g) + lift).clamp(0, 255) as u8;
            let mut cb = (i32::from(row_base.b) + lift).clamp(0, 255) as u8;

            // Crisp specular outer rim border
            if sdf > -1.35 && border_col.a > 0 {
                let rim_t = ((sdf + 1.35) / 1.35).clamp(0.0, 1.0) * (border_col.a as f32 / 255.0);
                cr = (cr as f32 + (border_col.r as f32 - cr as f32) * rim_t).clamp(0.0, 255.0) as u8;
                cg = (cg as f32 + (border_col.g as f32 - cg as f32) * rim_t).clamp(0.0, 255.0) as u8;
                cb = (cb as f32 + (border_col.b as f32 - cb as f32) * rim_t).clamp(0.0, 255.0) as u8;
            }

            let out_a = ((cov * top_col.a as f32).round() as i32).clamp(0, 255) as u8;
            let idx = row_off + px as usize;
            c.pixels[idx] = blend_premul(c.pixels[idx], cr, cg, cb, out_a);
        }
    }
}

/// Anti-aliased Xiaolin-Wu style thick line primitive on `CanvasBuf` (DPI-scaled).
fn draw_line_aa(c: &mut CanvasBuf<'_>, x0: f32, y0: f32, x1: f32, y1: f32, radius: f32, col: Rgba) {
    let s = c.scale;
    let x0 = x0 * s;
    let y0 = y0 * s;
    let x1 = x1 * s;
    let y1 = y1 * s;
    let radius = (radius * s).max(0.5);
    let dx = x1 - x0;
    let dy = y1 - y0;
    let len = (dx * dx + dy * dy).sqrt().max(1.0);
    let steps = (len * 1.4).ceil() as i32;
    let r_ceil = (radius + 1.0).ceil() as i32;
    for s in 0..=steps {
        let t = s as f32 / steps as f32;
        let px = x0 + dx * t;
        let py = y0 + dy * t;
        let ix = px.round() as i32;
        let iy = py.round() as i32;
        for oy in -r_ceil..=r_ceil {
            for ox in -r_ceil..=r_ceil {
                let d = (((ix + ox) as f32 - px).powi(2) + ((iy + oy) as f32 - py).powi(2)).sqrt();
                let cov = (radius + 0.65 - d).clamp(0.0, 1.0);
                if cov > 0.01 {
                    let a = ((cov * col.a as f32).round() as i32).clamp(0, 255) as u8;
                    if a > 0 {
                        blend_px(c, ix + ox, iy + oy, Rgba::new(col.r, col.g, col.b, a));
                    }
                }
            }
        }
    }
}

/// Procedural crisp vector icon: GPU chip (16x16 footprint).
fn draw_icon_gpu(c: &mut CanvasBuf<'_>, x: i32, y: i32, col: Rgba) {
    c.stroke_rounded_rect(x + 2, y + 2, 12, 12, 2, col);
    c.stroke_rounded_rect(x + 5, y + 5, 6, 6, 1, with_alpha(col, 210));
    for i in [4, 7, 10] {
        c.fill_rect(x + i, y, 2, 2, col);
        c.fill_rect(x + i, y + 14, 2, 2, col);
        c.fill_rect(x, y + i, 2, 2, col);
        c.fill_rect(x + 14, y + i, 2, 2, col);
    }
}

/// Procedural crisp vector icon: CPU / RAM die (16x16 footprint).
fn draw_icon_cpu(c: &mut CanvasBuf<'_>, x: i32, y: i32, col: Rgba) {
    c.stroke_rounded_rect(x + 3, y + 3, 10, 10, 2, col);
    c.fill_rect(x + 6, y + 6, 4, 4, with_alpha(col, 195));
    for i in [5, 9] {
        c.fill_rect(x + i, y + 1, 2, 2, col);
        c.fill_rect(x + i, y + 13, 2, 2, col);
        c.fill_rect(x + 1, y + i, 2, 2, col);
        c.fill_rect(x + 13, y + i, 2, 2, col);
    }
}

/// Procedural crisp vector icon: Display monitor (16x16 footprint).
fn draw_icon_display(c: &mut CanvasBuf<'_>, x: i32, y: i32, col: Rgba) {
    c.stroke_rounded_rect(x + 1, y + 1, 14, 10, 2, col);
    c.fill_rect(x + 7, y + 11, 2, 2, col);
    c.fill_rect(x + 4, y + 13, 8, 2, col);
}

/// Procedural crisp vector icon: Security / Status shield with check (16x16 footprint).
fn draw_icon_shield(c: &mut CanvasBuf<'_>, x: i32, y: i32, col: Rgba) {
    draw_line_aa(c, (x + 8) as f32, (y + 1) as f32, (x + 14) as f32, (y + 3) as f32, 0.9, col);
    draw_line_aa(c, (x + 14) as f32, (y + 3) as f32, (x + 13) as f32, (y + 10) as f32, 0.9, col);
    draw_line_aa(c, (x + 13) as f32, (y + 10) as f32, (x + 8) as f32, (y + 14) as f32, 0.9, col);
    draw_line_aa(c, (x + 8) as f32, (y + 14) as f32, (x + 3) as f32, (y + 10) as f32, 0.9, col);
    draw_line_aa(c, (x + 3) as f32, (y + 10) as f32, (x + 2) as f32, (y + 3) as f32, 0.9, col);
    draw_line_aa(c, (x + 2) as f32, (y + 3) as f32, (x + 8) as f32, (y + 1) as f32, 0.9, col);
    draw_line_aa(c, (x + 5) as f32, (y + 8) as f32, (x + 7) as f32, (y + 10) as f32, 0.85, col);
    draw_line_aa(c, (x + 7) as f32, (y + 10) as f32, (x + 11) as f32, (y + 5) as f32, 0.85, col);
}

/// Procedural crisp vector icon: Folder (16x16 footprint).
fn draw_icon_folder(c: &mut CanvasBuf<'_>, x: i32, y: i32, col: Rgba) {
    c.stroke_rounded_rect(x + 1, y + 3, 14, 10, 2, col);
    c.fill_rect(x + 2, y + 1, 5, 2, col);
}

/// Procedural crisp vector icon: Info circle `i` (12x12 footprint).
fn draw_icon_info(c: &mut CanvasBuf<'_>, cx: i32, cy: i32, col: Rgba) {
    for deg in (0..360).step_by(24) {
        let a = (deg as f32).to_radians();
        let px = cx as f32 + a.cos() * 5.0;
        let py = cy as f32 + a.sin() * 5.0;
        blend_px(c, px.round() as i32, py.round() as i32, with_alpha(col, 190));
    }
    c.fill_rect(cx, cy - 3, 1, 1, col);
    c.fill_rect(cx, cy - 1, 1, 4, col);
}

/// Procedural crisp vector icon: Performance speedometer gauge (16x16 footprint).
fn draw_icon_gauge(c: &mut CanvasBuf<'_>, x: i32, y: i32, col: Rgba) {
    let cx = (x + 8) as f32;
    let cy = (y + 9) as f32;
    for deg in -205..=25 {
        let a = (deg as f32).to_radians();
        blend_px(
            c,
            (cx + a.cos() * 6.0).round() as i32,
            (cy + a.sin() * 6.0).round() as i32,
            col,
        );
    }
    draw_line_aa(c, cx, cy, cx + 4.0, cy - 4.0, 0.85, col);
    c.fill_circle_aa(cx, cy, 1.5, col);
}

/// Procedural crisp vector icon: 4-point sparkle/diamond centered at `(cx, cy)`.
fn draw_icon_sparkle(c: &mut CanvasBuf<'_>, cx: i32, cy: i32, col: Rgba) {
    draw_line_aa(c, cx as f32, (cy - 6) as f32, (cx + 2) as f32, (cy - 2) as f32, 0.9, col);
    draw_line_aa(c, (cx + 2) as f32, (cy - 2) as f32, (cx + 6) as f32, cy as f32, 0.9, col);
    draw_line_aa(c, (cx + 6) as f32, cy as f32, (cx + 2) as f32, (cy + 2) as f32, 0.9, col);
    draw_line_aa(c, (cx + 2) as f32, (cy + 2) as f32, cx as f32, (cy + 6) as f32, 0.9, col);
    draw_line_aa(c, cx as f32, (cy + 6) as f32, (cx - 2) as f32, (cy + 2) as f32, 0.9, col);
    draw_line_aa(c, (cx - 2) as f32, (cy + 2) as f32, (cx - 6) as f32, cy as f32, 0.9, col);
    draw_line_aa(c, (cx - 6) as f32, cy as f32, (cx - 2) as f32, (cy - 2) as f32, 0.9, col);
    draw_line_aa(c, (cx - 2) as f32, (cy - 2) as f32, cx as f32, (cy - 6) as f32, 0.9, col);
    c.fill_circle_aa(cx as f32, cy as f32, 1.4, col);
}

/// Procedural crisp vector icon: Lightning bolt centered at `(cx, cy)`.
fn draw_icon_bolt(c: &mut CanvasBuf<'_>, cx: i32, cy: i32, col: Rgba) {
    draw_line_aa(c, (cx + 1) as f32, (cy - 7) as f32, (cx - 4) as f32, (cy + 1) as f32, 0.95, col);
    draw_line_aa(c, (cx - 4) as f32, (cy + 1) as f32, (cx + 1) as f32, (cy + 1) as f32, 0.95, col);
    draw_line_aa(c, (cx + 1) as f32, (cy + 1) as f32, (cx - 1) as f32, (cy + 7) as f32, 0.95, col);
    draw_line_aa(c, (cx - 1) as f32, (cy + 7) as f32, (cx + 4) as f32, (cy - 1) as f32, 0.95, col);
}

/// Procedural crisp vector icon: Balance scales centered at `(cx, cy)`.
fn draw_icon_scales(c: &mut CanvasBuf<'_>, cx: i32, cy: i32, col: Rgba) {
    draw_line_aa(c, (cx - 6) as f32, (cy - 4) as f32, (cx + 6) as f32, (cy - 4) as f32, 0.85, col);
    draw_line_aa(c, cx as f32, (cy - 6) as f32, cx as f32, (cy + 6) as f32, 0.85, col);
    c.fill_rect(cx - 4, cy + 6, 8, 2, col);
    draw_line_aa(c, (cx - 6) as f32, (cy - 4) as f32, (cx - 8) as f32, (cy + 2) as f32, 0.7, col);
    draw_line_aa(c, (cx - 6) as f32, (cy - 4) as f32, (cx - 4) as f32, (cy + 2) as f32, 0.7, col);
    c.fill_rect(cx - 8, cy + 2, 5, 1, col);
    draw_line_aa(c, (cx + 6) as f32, (cy - 4) as f32, (cx + 4) as f32, (cy + 2) as f32, 0.7, col);
    draw_line_aa(c, (cx + 6) as f32, (cy - 4) as f32, (cx + 8) as f32, (cy + 2) as f32, 0.7, col);
    c.fill_rect(cx + 4, cy + 2, 5, 1, col);
}

/// Procedural crisp vector icon: Rocket centered at `(cx, cy)`.
fn draw_icon_rocket(c: &mut CanvasBuf<'_>, cx: i32, cy: i32, col: Rgba) {
    draw_line_aa(c, (cx - 4) as f32, (cy + 4) as f32, (cx + 5) as f32, (cy - 5) as f32, 1.3, col);
    draw_line_aa(c, (cx - 5) as f32, (cy + 1) as f32, (cx - 2) as f32, (cy + 4) as f32, 0.8, col);
    draw_line_aa(c, (cx - 1) as f32, (cy + 5) as f32, (cx - 4) as f32, (cy + 2) as f32, 0.8, col);
    c.fill_circle_aa((cx + 1) as f32, (cy - 1) as f32, 1.4, with_alpha(col, 230));
    draw_line_aa(c, (cx - 6) as f32, (cy + 6) as f32, (cx - 4) as f32, (cy + 4) as f32, 0.75, with_alpha(col, 175));
}

/// Procedural crisp vector icon: Download arrow into tray (16x16 footprint).
fn draw_icon_download(c: &mut CanvasBuf<'_>, x: i32, y: i32, col: Rgba) {
    c.fill_rect(x + 7, y + 1, 2, 9, col);
    draw_line_aa(c, (x + 4) as f32, (y + 7) as f32, (x + 8) as f32, (y + 11) as f32, 0.9, col);
    draw_line_aa(c, (x + 12) as f32, (y + 7) as f32, (x + 8) as f32, (y + 11) as f32, 0.9, col);
    c.fill_rect(x + 2, y + 13, 12, 2, col);
    c.fill_rect(x + 2, y + 10, 2, 4, col);
    c.fill_rect(x + 12, y + 10, 2, 4, col);
}

/// Mini gold crown icon (12x9) for the Monster Plush creator card.
fn draw_icon_crown(c: &mut CanvasBuf<'_>, x: i32, y: i32, col: Rgba) {
    c.fill_rect(x + 1, y + 7, 10, 2, col);
    draw_line_aa(c, (x + 1) as f32, (y + 7) as f32, (x + 1) as f32, (y + 2) as f32, 0.8, col);
    draw_line_aa(c, (x + 1) as f32, (y + 2) as f32, (x + 4) as f32, (y + 5) as f32, 0.8, col);
    draw_line_aa(c, (x + 4) as f32, (y + 5) as f32, (x + 6) as f32, (y + 1) as f32, 0.8, col);
    draw_line_aa(c, (x + 6) as f32, (y + 1) as f32, (x + 8) as f32, (y + 5) as f32, 0.8, col);
    draw_line_aa(c, (x + 8) as f32, (y + 5) as f32, (x + 11) as f32, (y + 2) as f32, 0.8, col);
    draw_line_aa(c, (x + 11) as f32, (y + 2) as f32, (x + 11) as f32, (y + 7) as f32, 0.8, col);
}

/// Mini warm coffee cup icon (12x11) for the Monster Plush creator card.
fn draw_icon_coffee(c: &mut CanvasBuf<'_>, x: i32, y: i32, col: Rgba) {
    c.fill_rounded_rect(x + 1, y + 4, 8, 6, 2, col);
    c.stroke_rounded_rect(x + 8, y + 5, 3, 4, 1, col);
    c.fill_rect(x + 3, y + 1, 1, 2, with_alpha(col, 180));
    c.fill_rect(x + 6, y + 1, 1, 2, with_alpha(col, 180));
}

/// Mini clock/history icon centered at `(cx, cy)` for the Monster Plush Activity Log pill.
fn draw_icon_clock(c: &mut CanvasBuf<'_>, cx: i32, cy: i32, col: Rgba) {
    for deg in (0..360).step_by(18) {
        let a = (deg as f32).to_radians();
        blend_px(
            c,
            (cx as f32 + a.cos() * 5.2).round() as i32,
            (cy as f32 + a.sin() * 5.2).round() as i32,
            col,
        );
    }
    draw_line_aa(c, cx as f32, cy as f32, cx as f32, (cy - 3) as f32, 0.75, col);
    draw_line_aa(c, cx as f32, cy as f32, (cx + 3) as f32, (cy + 1) as f32, 0.75, col);
}

/// Anti-aliased filled ellipse helper for crisp vector logo silhouettes.
fn fill_ellipse_aa(c: &mut CanvasBuf<'_>, cx: f32, cy: f32, rx: f32, ry: f32, col: Rgba) {
    if col.a == 0 || rx <= 0.1 || ry <= 0.1 {
        return;
    }
    let x0 = (cx - rx - 1.5).floor() as i32;
    let x1 = (cx + rx + 1.5).ceil() as i32;
    let y0 = (cy - ry - 1.5).floor() as i32;
    let y1 = (cy + ry + 1.5).ceil() as i32;
    let edge_px = rx.min(ry).max(1.0);
    for py in y0..=y1 {
        let dy = (py as f32 - cy) / ry;
        for px in x0..=x1 {
            let dx = (px as f32 - cx) / rx;
            let dist = (dx * dx + dy * dy).sqrt();
            let cov = ((1.0 - dist) * edge_px + 0.5).clamp(0.0, 1.0);
            if cov > 0.01 {
                let a = ((cov * f32::from(col.a)).round() as i32).clamp(0, 255) as u8;
                if a > 0 {
                    blend_px(c, px, py, Rgba::new(col.r, col.g, col.b, a));
                }
            }
        }
    }
}

/// Anti-aliased stroked ring/ellipse helper for crisp vector icons (DPI-scaled).
fn stroke_ellipse_aa(
    c: &mut CanvasBuf<'_>,
    cx: f32,
    cy: f32,
    rx: f32,
    ry: f32,
    thickness: f32,
    col: Rgba,
) {
    if col.a == 0 || rx <= 0.2 || ry <= 0.2 {
        return;
    }
    let sc = c.scale;
    let cx = cx * sc;
    let cy = cy * sc;
    let rx = rx * sc;
    let ry = ry * sc;
    let thickness = (thickness * sc).max(0.9);
    let half = (thickness * 0.5).max(0.45);
    let x0 = (cx - rx - half - 1.5).floor() as i32;
    let x1 = (cx + rx + half + 1.5).ceil() as i32;
    let y0 = (cy - ry - half - 1.5).floor() as i32;
    let y1 = (cy + ry + half + 1.5).ceil() as i32;
    let scale = rx.min(ry).max(1.0);
    for py in y0..=y1 {
        let dy = (py as f32 - cy) / ry;
        for px in x0..=x1 {
            let dx = (px as f32 - cx) / rx;
            let r = (dx * dx + dy * dy).sqrt();
            let px_dist = (r - 1.0).abs() * scale;
            let cov = (half + 0.55 - px_dist).clamp(0.0, 1.0);
            if cov > 0.01 {
                let a = ((cov * f32::from(col.a)).round() as i32).clamp(0, 255) as u8;
                if a > 0 {
                    blend_px(c, px, py, Rgba::new(col.r, col.g, col.b, a));
                }
            }
        }
    }
}

/// Proper Discord Clyde gamepad-mascot vector logo centered at `(cx, cy)` (~20x16 footprint).
#[allow(dead_code)]
pub(crate) fn draw_uni_logo_discord(
    c: &mut CanvasBuf<'_>,
    cx: f32,
    cy: f32,
    col: Rgba,
    eye_bg: Rgba,
) {
    // Upper-left & upper-right rounded shoulder arcs / antenna bumps
    fill_ellipse_aa(c, cx - 5.2, cy - 4.3, 3.3, 2.3, col);
    fill_ellipse_aa(c, cx + 5.2, cy - 4.3, 3.3, 2.3, col);
    // Main Clyde head body (wide oval with slightly curved top & dipped chin)
    let x0 = (cx - 10.5).floor() as i32;
    let x1 = (cx + 10.5).ceil() as i32;
    let y0 = (cy - 8.5).floor() as i32;
    let y1 = (cy + 8.5).ceil() as i32;
    for py in y0..=y1 {
        let dy = py as f32 - cy;
        for px in x0..=x1 {
            let dx = px as f32 - cx;
            // Slightly wider toward the lower cheeks like Clyde's silhouette
            let cheek_w = 8.4 + ((dy + 3.0) * 0.14).clamp(-0.6, 1.3);
            let nx = dx / cheek_w;
            // Subtle top-center dip and bottom-center notch (gamepad chin)
            let top_dip = (-((dx / 3.8).powi(2))).exp() * 1.15;
            let bot_notch = (-((dx / 2.9).powi(2))).exp() * 1.95;
            let top_y = -6.0 + top_dip;
            let bot_y = 6.2 - bot_notch;
            let mid_y = (top_y + bot_y) * 0.5;
            let half_h = ((bot_y - top_y) * 0.5).max(1.0);
            let ny = (dy - mid_y) / half_h;
            // Superellipse (p=2.6) for crisp rounded-gamepad cheeks
            let d = (nx.abs().powf(2.6) + ny.abs().powf(2.6)).powf(1.0 / 2.6);
            let cov = ((1.0 - d) * 6.5 + 0.5).clamp(0.0, 1.0);
            if cov > 0.01 {
                let a = ((cov * f32::from(col.a)).round() as i32).clamp(0, 255) as u8;
                if a > 0 {
                    blend_px(c, px, py, Rgba::new(col.r, col.g, col.b, a));
                }
            }
        }
    }
    // Signature twin Clyde eyes punched out in tile background color
    fill_ellipse_aa(c, cx - 3.3, cy + 0.4, 1.85, 2.15, eye_bg);
    fill_ellipse_aa(c, cx + 3.3, cy + 0.4, 1.85, 2.15, eye_bg);
}

/// Proper Buy Me a Coffee cup vector logo centered at `(cx, cy)` (~20x20 footprint).
#[allow(dead_code)]
pub(crate) fn draw_uni_logo_bmac(
    c: &mut CanvasBuf<'_>,
    cx: f32,
    cy: f32,
    cup_col: Rgba,
    inner_col: Rgba,
) {
    // 1. Subtle wavy steam wisps above the lid
    for &(sx, h) in &[(cx - 2.6, 3.0f32), (cx + 0.6, 3.6f32)] {
        draw_line_aa(
            c,
            sx - 0.5,
            cy - 6.8,
            sx + 0.6,
            cy - 6.8 - h,
            0.55,
            with_alpha(cup_col, 195),
        );
    }

    // 2. Crisp flared lid / rim on top of cup
    let lid_x = (cx - 7.5).round() as i32;
    let lid_y = (cy - 5.8).round() as i32;
    c.fill_rounded_rect(lid_x, lid_y, 13, 2, 1, cup_col);
    c.fill_rounded_rect(lid_x + 2, lid_y - 2, 9, 2, 1, with_alpha(cup_col, 235));

    // 3. Tapered coffee cup body (slightly narrower at the base like the BMAC cup)
    let y_top = cy - 3.2;
    let y_bot = cy + 7.4;
    for py in (y_top.floor() as i32)..=(y_bot.ceil() as i32) {
        let t = ((py as f32 - y_top) / (y_bot - y_top)).clamp(0.0, 1.0);
        let half_w = 5.8 - t * 1.45;
        let left = cx - 1.0 - half_w;
        let right = cx - 1.0 + half_w;
        let corner_y = if py as f32 > y_bot - 1.4 {
            ((y_bot - py as f32) / 1.4).clamp(0.0, 1.0)
        } else {
            1.0
        };
        for px in (left.floor() as i32 - 1)..=(right.ceil() as i32 + 1) {
            let d_l = (px as f32 - left + 0.5).clamp(0.0, 1.0);
            let d_r = (right - px as f32 + 0.5).clamp(0.0, 1.0);
            let cov = d_l.min(d_r) * corner_y;
            if cov > 0.01 {
                let a = ((cov * f32::from(cup_col.a)).round() as i32).clamp(0, 255) as u8;
                if a > 0 {
                    blend_px(c, px, py, Rgba::new(cup_col.r, cup_col.g, cup_col.b, a));
                }
            }
        }
    }

    // 4. Curved cup handle on the right side (D-ring arc)
    let hx = cx + 4.3;
    let hy = cy + 1.3;
    for deg in -82..=82 {
        let a = (deg as f32).to_radians();
        let px = hx + a.cos() * 3.1;
        let py = hy + a.sin() * 3.3;
        c.fill_circle_aa(px, py, 0.85, cup_col);
    }

    // 5. Little heart emblem carved in the center of the cup (BMAC signature detail)
    let hcx = cx - 1.0;
    let hcy = cy + 1.6;
    c.fill_circle_aa(hcx - 1.25, hcy - 0.55, 1.35, inner_col);
    c.fill_circle_aa(hcx + 1.25, hcy - 0.55, 1.35, inner_col);
    draw_line_aa(c, hcx - 2.1, hcy + 0.1, hcx, hcy + 2.3, 0.85, inner_col);
    draw_line_aa(c, hcx + 2.1, hcy + 0.1, hcx, hcy + 2.3, 0.85, inner_col);
    c.fill_circle_aa(hcx, hcy + 0.5, 1.0, inner_col);
}

/// Proper World Globe vector logo centered at `(cx, cy)` with outer ring, meridian & latitude arcs.
pub(crate) fn draw_uni_logo_globe(c: &mut CanvasBuf<'_>, cx: f32, cy: f32, col: Rgba) {
    let r = 7.4f32;
    // Outer circle
    stroke_ellipse_aa(c, cx, cy, r, r, 1.35, col);
    // Inner vertical meridian ellipse
    stroke_ellipse_aa(c, cx, cy, r * 0.48, r - 0.2, 1.05, with_alpha(col, 225));
    // Equator horizontal chord
    draw_line_aa(c, cx - r + 0.6, cy, cx + r - 0.6, cy, 0.6, with_alpha(col, 225));
    // Upper & lower latitude arcs
    for &sign in &[-1.0f32, 1.0f32] {
        let ly = cy + sign * 3.4;
        let chord = (r * r - 3.4 * 3.4).max(1.0).sqrt() - 0.4;
        for step in 0..16 {
            let t0 = step as f32 / 16.0;
            let t1 = (step + 1) as f32 / 16.0;
            let x0 = cx - chord + t0 * chord * 2.0;
            let x1 = cx - chord + t1 * chord * 2.0;
            let bend0 = (t0 * std::f32::consts::PI).sin() * (-sign * 0.9);
            let bend1 = (t1 * std::f32::consts::PI).sin() * (-sign * 0.9);
            draw_line_aa(c, x0, ly + bend0, x1, ly + bend1, 0.5, with_alpha(col, 195));
        }
    }
}

/// Proper Terminal / Console window vector icon centered at `(cx, cy)` (~20x16 footprint).
pub(crate) fn draw_uni_logo_terminal(c: &mut CanvasBuf<'_>, cx: f32, cy: f32, col: Rgba) {
    let x = (cx - 9.0).round() as i32;
    let y = (cy - 7.0).round() as i32;
    let w = 18;
    let h = 14;
    // Rounded console frame + subtle header divider
    c.stroke_rounded_rect(x, y, w, h, 3, col);
    c.fill_rect(x + 1, y + 4, w - 2, 1, with_alpha(col, 130));
    // Tiny header dots (left)
    c.fill_rect(x + 3, y + 2, 1, 1, with_alpha(col, 210));
    c.fill_rect(x + 5, y + 2, 1, 1, with_alpha(col, 175));
    // Crisp `>` chevron
    draw_line_aa(c, (x + 4) as f32, (y + 7) as f32, (x + 7) as f32, (y + 9) as f32, 0.72, col);
    draw_line_aa(c, (x + 7) as f32, (y + 9) as f32, (x + 4) as f32, (y + 11) as f32, 0.72, col);
    // Crisp `_` cursor underscore
    c.fill_rect(x + 9, y + 11, 5, 1, col);
}

/// Crisp vector nav icon: Home house centered at `(cx, cy)`.
pub(crate) fn draw_uni_nav_home(c: &mut CanvasBuf<'_>, cx: f32, cy: f32, col: Rgba) {
    // Pitched roof
    draw_line_aa(c, cx, cy - 6.8, cx - 7.2, cy - 0.6, 0.85, col);
    draw_line_aa(c, cx, cy - 6.8, cx + 7.2, cy - 0.6, 0.85, col);
    // House walls & base
    draw_line_aa(c, cx - 5.2, cy - 1.2, cx - 5.2, cy + 6.2, 0.8, col);
    draw_line_aa(c, cx + 5.2, cy - 1.2, cx + 5.2, cy + 6.2, 0.8, col);
    draw_line_aa(c, cx - 5.2, cy + 6.2, cx + 5.2, cy + 6.2, 0.8, col);
    // Door
    c.stroke_rounded_rect((cx - 1.8).round() as i32, (cy + 1.2).round() as i32, 4, 5, 1, with_alpha(col, 215));
}

/// Crisp vector nav icon: Graphics (layered aperture / display sliders) centered at `(cx, cy)`.
pub(crate) fn draw_uni_nav_graphics(c: &mut CanvasBuf<'_>, cx: f32, cy: f32, col: Rgba) {
    // Rotated diamond prism with inner core dot (crisp vector replacement for `◈`)
    draw_line_aa(c, cx, cy - 7.0, cx + 7.0, cy, 0.85, col);
    draw_line_aa(c, cx + 7.0, cy, cx, cy + 7.0, 0.85, col);
    draw_line_aa(c, cx, cy + 7.0, cx - 7.0, cy, 0.85, col);
    draw_line_aa(c, cx - 7.0, cy, cx, cy - 7.0, 0.85, col);
    // Inner facets
    draw_line_aa(c, cx, cy - 3.6, cx + 3.6, cy, 0.65, with_alpha(col, 190));
    draw_line_aa(c, cx + 3.6, cy, cx, cy + 3.6, 0.65, with_alpha(col, 190));
    draw_line_aa(c, cx, cy + 3.6, cx - 3.6, cy, 0.65, with_alpha(col, 190));
    draw_line_aa(c, cx - 3.6, cy, cx, cy - 3.6, 0.65, with_alpha(col, 190));
    c.fill_circle_aa(cx, cy, 1.5, col);
}

/// Crisp vector nav icon: Tuning (precision equalizer sliders) centered at `(cx, cy)`.
pub(crate) fn draw_uni_nav_tuning(c: &mut CanvasBuf<'_>, cx: f32, cy: f32, col: Rgba) {
    let rows: &[(f32, f32)] = &[(-4.5, -2.2), (0.0, 3.0), (4.5, -0.8)];
    for &(dy, kx) in rows {
        let y = cy + dy;
        draw_line_aa(c, cx - 6.8, y, cx + 6.8, y, 0.68, with_alpha(col, 190));
        c.fill_circle_aa(cx + kx, y, 2.0, col);
    }
}

/// Crisp vector nav icon: Keybinds (compact keyboard with keycaps) centered at `(cx, cy)`.
pub(crate) fn draw_uni_nav_keybinds(c: &mut CanvasBuf<'_>, cx: f32, cy: f32, col: Rgba) {
    let x = (cx - 7.5).round() as i32;
    let y = (cy - 5.0).round() as i32;
    c.stroke_rounded_rect(x, y, 16, 11, 2, col);
    // Top row keycaps
    for kx in [3, 6, 9, 12] {
        c.fill_rect(x + kx, y + 3, 2, 2, col);
    }
    // Spacebar
    c.fill_rect(x + 4, y + 7, 8, 2, with_alpha(col, 225));
}

/// Crisp vector nav icon: Saves (vault / save diskette) centered at `(cx, cy)`.
pub(crate) fn draw_uni_nav_saves(c: &mut CanvasBuf<'_>, cx: f32, cy: f32, col: Rgba) {
    let x = (cx - 6.5).round() as i32;
    let y = (cy - 6.5).round() as i32;
    // Outer diskette shell
    c.stroke_rounded_rect(x, y, 13, 13, 2, col);
    // Top metal shutter slot
    c.stroke_rounded_rect(x + 3, y, 7, 5, 1, col);
    // Bottom save label box
    c.fill_rounded_rect(x + 3, y + 8, 7, 4, 1, with_alpha(col, 175));
}

/// Crisp vector nav icon: Settings (8-tooth precision gear) centered at `(cx, cy)`.
pub(crate) fn draw_uni_nav_settings(c: &mut CanvasBuf<'_>, cx: f32, cy: f32, col: Rgba) {
    // Gear outer ring & inner hub
    stroke_ellipse_aa(c, cx, cy, 4.4, 4.4, 1.35, col);
    stroke_ellipse_aa(c, cx, cy, 1.8, 1.8, 0.9, with_alpha(col, 210));
    // 8 radial teeth
    for i in 0..8 {
        let a = (i as f32) * std::f32::consts::FRAC_PI_4;
        let x0 = cx + a.cos() * 4.7;
        let y0 = cy + a.sin() * 4.7;
        let x1 = cx + a.cos() * 6.8;
        let y1 = cy + a.sin() * 6.8;
        draw_line_aa(c, x0, y0, x1, y1, 0.85, col);
    }
}

/// World globe / constellation backdrop across the top-right Dashboard hero zone.
/// In `Monster Plush`, renders a glowing stylized Earth sphere with organic continents,
/// graticule arcs, and luminous city-light network nodes matching the shared reference.
fn draw_world_constellation(c: &mut CanvasBuf<'_>, pal: &ThemePalette) {
    if pal.is_plush {
        let gcx = (CONTENT_X + 555) as f32;
        let gcy = 152.0f32;
        let gr = 206.0f32;
        let min_x = (CONTENT_X + 305).max(0);
        let max_x = BASE_W.min(c.w as i32);
        let min_y = TOPBAR_H.max(0);
        let max_y = 268.min(c.h as i32);

        // 1. Spherical dark-cobalt ocean disk with soft atmospheric rim glow
        for py in min_y..max_y {
            let dy = py as f32 - gcy;
            for px in min_x..max_x {
                let dx = px as f32 - gcx;
                let dist = (dx * dx + dy * dy).sqrt();
                if dist <= gr {
                    let norm = dist / gr;
                    let fade = (1.0 - norm * 0.85).clamp(0.0, 1.0);
                    let rim = if norm > 0.93 { ((norm - 0.93) / 0.07) * 0.55 } else { 0.0 };
                    let a = ((fade * 0.62 + rim) * 155.0).clamp(0.0, 170.0) as u8;
                    let col = lerp_rgba(Rgba::new(18, 40, 86, a), Rgba::new(76, 138, 218, a), rim);
                    blend_px(c, px, py, col);
                }
            }
        }

        // 2. Curved spherical latitude & longitude graticule lines
        let grid_col = Rgba::new(118, 174, 238, 42);
        for lat_idx in -3..=3 {
            let lat_y = gcy + lat_idx as f32 * 38.0;
            let chord = (gr * gr - (lat_y - gcy).powi(2)).max(0.0).sqrt();
            if chord < 8.0 {
                continue;
            }
            for s in 0..84 {
                let t = s as f32 / 84.0;
                let px = gcx - chord + t * chord * 2.0;
                let curve = ((t * std::f32::consts::PI).sin()) * (lat_idx as f32 * -7.5);
                let py = lat_y + curve;
                if py >= min_y as f32 && py < max_y as f32 && px >= min_x as f32 && px < max_x as f32 {
                    blend_px(c, px.round() as i32, py.round() as i32, grid_col);
                }
            }
        }
        for lon_idx in -3..=3 {
            let lon_scale = lon_idx as f32 * 0.28;
            for s in 0..84 {
                let t = (s as f32 / 84.0) * std::f32::consts::PI - std::f32::consts::FRAC_PI_2;
                let py = gcy + t.sin() * gr;
                let px = gcx + t.cos() * gr * lon_scale;
                if py >= min_y as f32 && py < max_y as f32 && px >= min_x as f32 && px < max_x as f32 {
                    blend_px(c, px.round() as i32, py.round() as i32, grid_col);
                }
            }
        }

        // 3. Organic multi-lobe continents (violet-tinted North America + warm tan Eurasia/Africa)
        let landmasses: &[(f32, f32, f32, f32, f32, Rgba)] = &[
            // North America
            (gcx - 156.0, gcy - 64.0, 34.0, 18.0, 0.2, Rgba::new(142, 108, 178, 125)),
            (gcx - 134.0, gcy - 44.0, 36.0, 20.0, -0.3, Rgba::new(166, 126, 184, 132)),
            (gcx - 144.0, gcy - 22.0, 26.0, 15.0, 0.1, Rgba::new(188, 156, 126, 130)),
            (gcx - 122.0, gcy - 6.0, 18.0, 12.0, 0.4, Rgba::new(176, 148, 114, 118)),
            // South America
            (gcx - 98.0, gcy + 26.0, 20.0, 24.0, -0.2, Rgba::new(172, 148, 110, 118)),
            (gcx - 90.0, gcy + 52.0, 14.0, 22.0, 0.1, Rgba::new(162, 140, 106, 112)),
            // Greenland / UK
            (gcx - 62.0, gcy - 86.0, 22.0, 14.0, 0.3, Rgba::new(156, 144, 172, 108)),
            (gcx - 6.0, gcy - 54.0, 10.0, 12.0, 0.0, Rgba::new(184, 162, 122, 120)),
            // Europe
            (gcx + 14.0, gcy - 48.0, 32.0, 18.0, -0.2, Rgba::new(192, 168, 124, 132)),
            (gcx + 48.0, gcy - 58.0, 38.0, 20.0, 0.1, Rgba::new(176, 162, 126, 128)),
            // Africa
            (gcx + 8.0, gcy - 10.0, 32.0, 22.0, 0.0, Rgba::new(204, 178, 130, 138)),
            (gcx + 26.0, gcy + 14.0, 24.0, 24.0, -0.15, Rgba::new(192, 166, 120, 134)),
            (gcx + 24.0, gcy + 44.0, 18.0, 22.0, 0.1, Rgba::new(176, 152, 110, 122)),
            // Middle East & Asia
            (gcx + 56.0, gcy - 18.0, 28.0, 18.0, 0.3, Rgba::new(196, 172, 126, 134)),
            (gcx + 92.0, gcy - 34.0, 44.0, 24.0, -0.1, Rgba::new(186, 166, 122, 132)),
            (gcx + 126.0, gcy - 14.0, 36.0, 22.0, 0.2, Rgba::new(178, 158, 118, 124)),
            (gcx + 104.0, gcy + 14.0, 24.0, 18.0, -0.2, Rgba::new(172, 152, 114, 118)),
        ];
        for &(lx, ly, rx, ry, rot, col) in landmasses {
            let ca = rot.cos();
            let sa = rot.sin();
            let bound = rx.max(ry) * 1.25;
            let x0 = ((lx - bound).floor() as i32).max(min_x);
            let x1 = ((lx + bound).ceil() as i32).min(max_x);
            let y0 = ((ly - bound).floor() as i32).max(min_y);
            let y1 = ((ly + bound).ceil() as i32).min(max_y);
            for py in y0..y1 {
                for px in x0..x1 {
                    let gdist = ((px as f32 - gcx).powi(2) + (py as f32 - gcy).powi(2)).sqrt();
                    if gdist > gr - 2.0 {
                        continue;
                    }
                    let dx = px as f32 - lx;
                    let dy = py as f32 - ly;
                    let u = (dx * ca + dy * sa) / rx;
                    let v = (-dx * sa + dy * ca) / ry;
                    let wobble = ((px as f32 * 0.09).sin() * (py as f32 * 0.11).cos()) * 0.26
                        + ((px as f32 * 0.21 + py as f32 * 0.17).sin()) * 0.11;
                    let d = u * u + v * v + wobble;
                    if d < 1.0 {
                        let edge = ((1.0 - d) * 1.9).clamp(0.0, 1.0);
                        let a = ((col.a as f32) * edge).round() as u8;
                        blend_px(c, px, py, Rgba::new(col.r, col.g, col.b, a));
                    }
                }
            }
        }

        // 4. Luminous golden city-light hubs + subtle orbital connection arcs
        let hubs: &[(f32, f32, f32)] = &[
            (gcx - 144.0, gcy - 30.0, 2.1),
            (gcx - 122.0, gcy - 22.0, 2.5),
            (gcx - 102.0, gcy + 26.0, 1.9),
            (gcx + 6.0, gcy - 46.0, 2.3),
            (gcx + 26.0, gcy - 50.0, 2.5),
            (gcx + 18.0, gcy - 8.0, 2.1),
            (gcx + 56.0, gcy - 22.0, 2.4),
            (gcx + 96.0, gcy - 20.0, 2.3),
            (gcx + 118.0, gcy + 6.0, 2.1),
            (gcx + 144.0, gcy - 34.0, 1.9),
        ];
        for i in 0..hubs.len() {
            for j in (i + 1)..hubs.len() {
                let (ax, ay, _) = hubs[i];
                let (bx, by, _) = hubs[j];
                let d2 = (ax - bx).powi(2) + (ay - by).powi(2);
                if d2 > 600.0 && d2 < 24000.0 {
                    draw_line_aa(c, ax, ay, bx, by, 0.5, Rgba::new(255, 224, 148, 46));
                }
            }
        }
        for &(hx, hy, rad) in hubs {
            if hy >= min_y as f32 && hy < max_y as f32 && hx >= min_x as f32 && hx < max_x as f32 {
                c.fill_circle_aa(hx, hy, rad * 3.8, Rgba::new(255, 214, 112, 34));
                c.fill_circle_aa(hx, hy, rad * 1.8, Rgba::new(255, 236, 168, 96));
                c.fill_circle_aa(hx, hy, rad * 0.85, Rgba::new(255, 252, 232, 235));
            }
        }
        return;
    }

    let ox = CONTENT_X + 336;
    let oy = TOPBAR_H + 8;
    let arc_col = with_alpha(pal.accent, 22);
    let node_col = with_alpha(pal.accent_2, 90);
    let link_col = with_alpha(pal.accent, 32);
    let pts: &[(i32, i32, f32)] = &[
        (24, 34, 1.4), (42, 42, 1.6), (56, 30, 1.8), (68, 52, 1.5), (52, 64, 1.3),
        (78, 72, 1.5), (84, 96, 1.7), (96, 114, 1.4), (72, 108, 1.2),
        (158, 28, 1.6), (176, 36, 1.8), (192, 26, 1.4), (168, 48, 1.5), (186, 56, 1.9),
        (174, 78, 1.6), (196, 86, 1.5), (182, 112, 1.4), (198, 124, 1.3), (212, 68, 1.6),
        (228, 34, 1.5), (248, 28, 1.7), (268, 38, 1.8), (288, 32, 1.4), (312, 46, 1.7),
        (242, 54, 1.6), (266, 64, 2.0), (294, 62, 1.5), (324, 72, 1.6), (254, 82, 1.4),
        (286, 88, 1.7), (314, 96, 1.8), (336, 116, 1.5), (274, 112, 1.3), (344, 86, 1.4),
    ];
    for &(ax, ay, _) in pts {
        for &(bx, by, _) in pts {
            let d2 = (ax - bx).pow(2) + (ay - by).pow(2);
            if d2 > 180 && d2 < 2400 {
                draw_line_aa(
                    c,
                    (ox + ax) as f32,
                    (oy + ay) as f32,
                    (ox + bx) as f32,
                    (oy + by) as f32,
                    0.5,
                    link_col,
                );
            }
        }
    }
    for row in 0..3 {
        let base_y = (oy + 36 + row * 42) as f32;
        for s in 0..70 {
            let t = s as f32 / 70.0;
            let px = (ox + 10) as f32 + t * 355.0;
            let py = base_y + (t * std::f32::consts::PI).sin() * -14.0;
            blend_px(c, px.round() as i32, py.round() as i32, arc_col);
        }
    }
    for &(px, py, rad) in pts {
        c.fill_circle_aa((ox + px) as f32, (oy + py) as f32, rad, node_col);
        c.fill_circle_aa((ox + px) as f32, (oy + py) as f32, rad * 2.4, with_alpha(node_col, 24));
    }
}

/// Draws a single soft, tapered, gently curved plush hair strand whose alpha fades out
/// smoothly toward the tip so fur looks wispy and fluffy rather than spiky.
#[allow(clippy::too_many_arguments)]
fn draw_fur_strand(
    c: &mut CanvasBuf<'_>,
    x0: f32,
    y0: f32,
    dx: f32,
    dy: f32,
    bend: f32,
    root_col: Rgba,
    tip_col: Rgba,
) {
    let len = (dx * dx + dy * dy).sqrt().max(1.0);
    let nx = -dy / len;
    let ny = dx / len;
    let steps = (len * 1.8).ceil().max(4.0) as i32;
    for s in 0..=steps {
        let t = s as f32 / steps as f32;
        let curve = (t * std::f32::consts::PI).sin() * bend;
        let px = x0 + dx * t + nx * curve;
        let py = y0 + dy * t + ny * curve;
        let base_col = lerp_rgba(root_col, tip_col, t);
        let fade = (1.0 - t * t) * (base_col.a as f32 / 255.0);
        let radius = 1.15 * (1.0 - t * 0.65);
        let ix = px.round() as i32;
        let iy = py.round() as i32;
        let r_ceil = (radius + 0.8).ceil() as i32;
        for oy in -r_ceil..=r_ceil {
            for ox in -r_ceil..=r_ceil {
                let d = (((ix + ox) as f32 - px).powi(2) + ((iy + oy) as f32 - py).powi(2)).sqrt();
                let cov = (radius + 0.5 - d).clamp(0.0, 1.0) * fade;
                if cov > 0.015 {
                    let a = (cov * 255.0).round().clamp(0.0, 255.0) as u8;
                    if a > 0 {
                        blend_px(c, ix + ox, iy + oy, Rgba::new(base_col.r, base_col.g, base_col.b, a));
                    }
                }
            }
        }
    }
}

/// Soft, dense, feathered plush fur tufts along card perimeters for `Monster Plush` theme.
fn draw_fur_trim(c: &mut CanvasBuf<'_>, rc: UiRect, color_base: Rgba, color_tip: Rgba, seed: u32) {
    let mut h = seed.wrapping_mul(2_654_435_761) ^ 0x9E37_79B9;
    let mut next_u = || -> f32 {
        h ^= h << 13;
        h ^= h >> 17;
        h ^= h << 5;
        ((h & 0xFFFF) as f32) / 65535.0
    };
    let dark_root = Rgba::new(
        (u16::from(color_base.r) * 48 / 100) as u8,
        (u16::from(color_base.g) * 44 / 100) as u8,
        (u16::from(color_base.b) * 58 / 100) as u8,
        185,
    );
    let soft_tip = Rgba::new(
        ((u16::from(color_base.r) + u16::from(color_tip.r)) / 2) as u8,
        ((u16::from(color_base.g) + u16::from(color_tip.g)) / 2) as u8,
        ((u16::from(color_base.b) + u16::from(color_tip.b)) / 2) as u8,
        155,
    );

    // Top & bottom feathered plush tufts with natural clumping modulation
    let mut x = rc.x + 4;
    while x < rc.x + rc.w - 4 {
        let tx = (x - rc.x) as f32 / rc.w.max(1) as f32;
        let clump_top = 0.65 + 0.45 * (tx * 17.0 + seed as f32).sin();
        let clump_bot = 0.65 + 0.45 * (tx * 15.0 + seed as f32 * 1.7).cos();

        for _ in 0..2 {
            let sx = x as f32 + (next_u() - 0.5) * 2.5;
            let len = (4.0 + next_u() * 7.5) * clump_top;
            let lean = (next_u() - 0.5) * 8.0 + (tx - 0.5) * 3.0;
            let bend = (next_u() - 0.5) * 2.4;
            draw_fur_strand(c, sx, (rc.y + 2) as f32, lean, -len, bend, dark_root, soft_tip);
        }
        for _ in 0..2 {
            let bx = x as f32 + (next_u() - 0.5) * 2.5;
            let len = (4.0 + next_u() * 7.5) * clump_bot;
            let lean = (next_u() - 0.5) * 8.0 + (tx - 0.5) * 3.0;
            let bend = (next_u() - 0.5) * 2.4;
            draw_fur_strand(c, bx, (rc.y + rc.h - 2) as f32, lean, len, bend, dark_root, soft_tip);
        }
        x += 2;
    }

    // Left & right feathered plush tufts
    let mut y = rc.y + 4;
    while y < rc.y + rc.h - 4 {
        let ty = (y - rc.y) as f32 / rc.h.max(1) as f32;
        let clump = 0.65 + 0.45 * (ty * 13.0 + seed as f32).sin();
        for _ in 0..2 {
            let sy = y as f32 + (next_u() - 0.5) * 2.2;
            let len_l = (3.8 + next_u() * 6.8) * clump;
            let lean_l = (next_u() - 0.5) * 7.0;
            draw_fur_strand(c, (rc.x + 2) as f32, sy, -len_l, lean_l, (next_u() - 0.5) * 2.0, dark_root, soft_tip);

            let len_r = (3.8 + next_u() * 6.8) * clump;
            let lean_r = (next_u() - 0.5) * 7.0;
            draw_fur_strand(c, (rc.x + rc.w - 2) as f32, sy, len_r, lean_r, (next_u() - 0.5) * 2.0, dark_root, soft_tip);
        }
        y += 2;
    }
}

/// Peeking fleshy pink/coral reptilian monster eye with soft wrinkled eyelids, vertical slit pupil,
/// radial lime-gold iris fibers, and soft lavender fur edge along the top bezel for `Monster Plush`.
fn draw_monster_eye(c: &mut CanvasBuf<'_>, cx: i32, cy: i32, anim_clock: f32) {
    let brow_w = 78;
    let brow_h = 33;

    // 1. Soft drop shadow cast beneath the peeking monster brow onto the topbar
    for dx in -(brow_w + 6)..=(brow_w + 6) {
        let nx = dx as f32 / (brow_w + 6) as f32;
        let drop = (1.0 - nx * nx).max(0.0).sqrt() * (brow_h as f32 + 4.0);
        let dy = drop.round() as i32;
        c.fill_circle_aa((cx + dx) as f32, (cy + dy - 10) as f32, 3.5, Rgba::new(10, 4, 18, 65));
    }

    // 2. Soft feathered purple-lavender fur tufts cascading off the right edge of the pink monster brow
    for idx in 0..28 {
        let t = idx as f32 / 27.0;
        let bx = cx as f32 + 46.0 + t * 32.0;
        let by = (t * 24.0).min(24.0);
        let len = 8.0 + ((idx * 7) % 8) as f32;
        let angle = -0.25 + t * 0.65;
        draw_fur_strand(
            c,
            bx,
            by,
            angle.cos() * len,
            angle.sin() * len + 4.0,
            1.4,
            Rgba::new(112, 68, 158, 195),
            Rgba::new(208, 176, 238, 150),
        );
    }

    // 3. Fleshy pink/coral monster brow & wrinkled skin mound peeking from the top edge
    for dx in -brow_w..=brow_w {
        let nx = dx as f32 / brow_w as f32;
        let curve = (1.0 - nx * nx).max(0.0).sqrt();
        let max_y = (curve * brow_h as f32).round() as i32;
        let px = cx + dx;
        if px < SIDEBAR_W + 1 || px >= c.w as i32 {
            continue;
        }
        for py in 0..=(cy + max_y - 10).min(c.h as i32 - 1) {
            let rel_y = (py - cy) as f32 / brow_h as f32;
            let dist_eye = (((px - cx) as f32 / 1.65).powi(2) + ((py - (cy + 3)) as f32).powi(2)).sqrt();
            let wrinkle = ((dist_eye * 0.56).sin() * 0.09).clamp(-0.1, 0.1);
            // Soft ambient occlusion at bottom edge of mound instead of hard black outline
            let edge_dist = (cy + max_y - 10 - py) as f32;
            let edge_fade = (edge_dist / 3.0).clamp(0.0, 1.0);
            let shade = (0.76 + (1.0 - (rel_y + 0.45).clamp(0.0, 1.0)) * 0.28 + wrinkle).clamp(0.48, 1.06);
            let r = (224.0 * shade).clamp(0.0, 255.0) as u8;
            let g = (132.0 * shade).clamp(0.0, 255.0) as u8;
            let b = (158.0 * shade).clamp(0.0, 255.0) as u8;
            let a = (252.0 * edge_fade).round() as u8;
            blend_px(c, px, py, Rgba::new(r, g, b, a));
        }
    }

    // 4. Almond-shaped eye socket with soft fleshy pink-rose eyelid rim (no harsh black border)
    let eye_cx = cx as f32;
    let eye_cy = (cy + 4) as f32;
    let eye_rx = 22.0f32;
    let eye_ry = 12.2f32;
    let gaze_x = (anim_clock * 0.75).sin() * 1.8;
    let gaze_y = (anim_clock * 0.48).cos() * 0.6;

    let min_x = (eye_cx - eye_rx - 6.0).floor() as i32;
    let max_x = (eye_cx + eye_rx + 6.0).ceil() as i32;
    let min_y = (eye_cy - eye_ry - 6.0).floor().max(0.0) as i32;
    let max_y = (eye_cy + eye_ry + 6.0).ceil() as i32;

    for py in min_y..=max_y {
        for px in min_x..=max_x {
            let dx = px as f32 - eye_cx;
            let dy = py as f32 - eye_cy;
            let nx = dx / eye_rx;
            if nx.abs() >= 1.0 {
                continue;
            }
            let arch = (1.0 - nx * nx).max(0.0);
            let open_h = eye_ry * arch.powf(0.75);
            let dist_from_lid = open_h - dy.abs();

            if dist_from_lid < -3.2 {
                continue;
            }
            if dist_from_lid < 0.0 {
                // Soft shaded fleshy eyelid fold (mauve-rose outer crease -> deep plum-rose lash rim)
                let rim_t = (1.0 + dist_from_lid / 3.2).clamp(0.0, 1.0);
                let col = lerp_rgba(Rgba::new(178, 86, 114, 150), Rgba::new(82, 26, 46, 235), rim_t);
                blend_px(c, px, py, col);
                continue;
            }

            let id_x = dx - gaze_x;
            let id_y = dy - gaze_y;
            let iris_r = 10.6f32;
            let r_dist = (id_x * id_x + id_y * id_y).sqrt();

            let lid_shadow = if dy < -open_h * 0.38 {
                let s = ((-dy - open_h * 0.38) / (open_h * 0.62)).clamp(0.0, 1.0);
                1.0 - s * 0.42
            } else {
                1.0
            };

            let mut col = if r_dist <= iris_r {
                let norm_r = r_dist / iris_r;
                let angle = id_y.atan2(id_x);
                let fibers = ((angle * 19.0).sin() * 0.5 + (angle * 31.0 + norm_r * 6.0).cos() * 0.5) * 0.14;
                let slit_w = 2.1 * (1.0 - (id_y / (iris_r * 0.78)).powi(2)).max(0.0);
                if id_y.abs() < iris_r * 0.78 && id_x.abs() < slit_w {
                    Rgba::new(10, 12, 10, 255)
                } else if norm_r > 0.84 {
                    Rgba::new(28, 52, 22, 255)
                } else {
                    let base = lerp_rgba(
                        Rgba::new(236, 226, 86, 255),
                        Rgba::new(106, 168, 42, 255),
                        norm_r,
                    );
                    let f_scale = (1.0 + fibers).clamp(0.7, 1.25);
                    Rgba::new(
                        (f32::from(base.r) * f_scale).clamp(0.0, 255.0) as u8,
                        (f32::from(base.g) * f_scale).clamp(0.0, 255.0) as u8,
                        (f32::from(base.b) * f_scale).clamp(0.0, 255.0) as u8,
                        255,
                    )
                }
            } else {
                let corner = nx.abs().powi(2);
                lerp_rgba(Rgba::new(236, 232, 214, 255), Rgba::new(196, 142, 150, 255), corner * 0.75)
            };

            col = Rgba::new(
                (f32::from(col.r) * lid_shadow) as u8,
                (f32::from(col.g) * lid_shadow) as u8,
                (f32::from(col.b) * lid_shadow) as u8,
                255,
            );
            blend_px(c, px, py, col);
        }
    }

    // Wet specular catchlights
    c.fill_circle_aa(eye_cx + gaze_x - 3.4, eye_cy + gaze_y - 3.2, 2.0, Rgba::new(255, 255, 255, 235));
    c.fill_circle_aa(eye_cx + gaze_x + 3.2, eye_cy + gaze_y + 2.6, 0.9, Rgba::new(255, 255, 255, 170));
}

/// Sculpted plush-lipped monster grin & rounded ivory teeth tucked into the lower blue plush lip
/// of the primary CTA button for `Monster Plush` theme.
fn draw_monster_teeth(c: &mut CanvasBuf<'_>, btn_rc: UiRect, cx: i32, mouth_y: i32) {
    let half_w = 88;
    let mouth_h = 8.5f32;

    // 1. Subtle horizontal seam crease across the blue plush button parting into the mouth
    for px in (btn_rc.x + 10)..(btn_rc.x + btn_rc.w - 10) {
        let dist_c = (px - cx).abs();
        if dist_c > half_w {
            let fade = (1.0 - ((dist_c - half_w) as f32 / (btn_rc.w as f32 * 0.4))).clamp(0.15, 1.0);
            blend_px(c, px, mouth_y, Rgba::new(8, 18, 46, (145.0 * fade) as u8));
            blend_px(c, px, mouth_y + 1, Rgba::new(84, 146, 240, (70.0 * fade) as u8));
        }
    }

    // 2. Deep shadowed mouth cavity + sculpted blue plush upper/lower lip folds
    for dx in -half_w..=half_w {
        let nx = dx as f32 / half_w as f32;
        let curve = (1.0 - nx * nx).max(0.0).powf(0.85);
        let top_y = (mouth_y as f32 - curve * 2.6).round() as i32;
        let bot_y = (mouth_y as f32 + curve * mouth_h).round() as i32;
        let px = cx + dx;
        for py in top_y..=bot_y {
            let depth = ((py - top_y) as f32 / (bot_y - top_y).max(1) as f32).clamp(0.0, 1.0);
            let col = lerp_rgba(Rgba::new(8, 4, 12, 250), Rgba::new(26, 10, 18, 250), depth * 0.45);
            blend_px(c, px, py, col);
        }
        // Soft sculpted upper & lower blue plush lip ridges
        blend_px(c, px, top_y - 2, Rgba::new(14, 34, 82, 165));
        blend_px(c, px, top_y - 1, Rgba::new(8, 18, 44, 215));
        blend_px(c, px, bot_y + 1, Rgba::new(78, 142, 242, (165.0 * curve + 35.0) as u8));
        blend_px(c, px, bot_y + 2, Rgba::new(36, 84, 174, 210));
    }

    // 3. Closely-spaced rounded ivory teeth peeking from under the upper lip shadow
    let num_upper = 17;
    for i in 0..num_upper {
        let t = (i as f32 + 0.5) / num_upper as f32;
        let nx = (t - 0.5) * 2.0; // -1..1
        let tx = cx as f32 + nx * (half_w as f32 - 8.0);
        let arch = (1.0 - nx * nx).max(0.0).powf(0.7);
        let corner_dim = 0.55 + 0.45 * arch;
        let tooth_w = (3.6 * (0.65 + 0.35 * arch)).max(2.0);
        let tooth_h = (5.4 * (0.45 + 0.55 * arch)).max(2.2);
        let base_y = mouth_y as f32 - arch * 2.2;

        let x0 = (tx - tooth_w).floor() as i32;
        let x1 = (tx + tooth_w).ceil() as i32;
        let y0 = base_y.floor() as i32;
        let y1 = (base_y + tooth_h).ceil() as i32;
        for py in y0..=y1 {
            let v = ((py as f32 - base_y) / tooth_h).clamp(0.0, 1.0);
            // Smooth rounded-peg profile
            let half_span = tooth_w * (1.0 - v * v * 0.72).max(0.0).sqrt();
            for px in x0..=x1 {
                let d = (px as f32 - tx).abs();
                if d <= half_span {
                    let edge_shade = (1.0 - (d / half_span.max(0.5)).powi(2) * 0.28) * corner_dim;
                    // Darker under upper lip shadow at v=0, brighter ivory tip at v=0.8
                    let col = lerp_rgba(
                        Rgba::new(148, 124, 108, 250),
                        Rgba::new(248, 238, 224, 255),
                        (v * 0.85 + 0.15).clamp(0.0, 1.0),
                    );
                    blend_px(
                        c,
                        px,
                        py,
                        Rgba::new(
                            (f32::from(col.r) * edge_shade) as u8,
                            (f32::from(col.g) * edge_shade) as u8,
                            (f32::from(col.b) * edge_shade) as u8,
                            255,
                        ),
                    );
                }
            }
        }
    }

    // 4. Subtle smaller lower ivory teeth peeking along the bottom lip
    let num_lower = 13;
    for i in 0..num_lower {
        let t = (i as f32 + 0.5) / num_lower as f32;
        let nx = (t - 0.5) * 2.0;
        let tx = cx as f32 + nx * (half_w as f32 - 16.0);
        let arch = (1.0 - nx * nx).max(0.0).powf(0.8);
        let corner_dim = 0.50 + 0.50 * arch;
        let tooth_w = (3.0 * (0.65 + 0.35 * arch)).max(1.8);
        let tooth_h = (3.4 * arch).max(1.6);
        let base_y = mouth_y as f32 + arch * mouth_h;

        let x0 = (tx - tooth_w).floor() as i32;
        let x1 = (tx + tooth_w).ceil() as i32;
        let y0 = (base_y - tooth_h).floor() as i32;
        let y1 = base_y.ceil() as i32;
        for py in y0..=y1 {
            let v = ((base_y - py as f32) / tooth_h).clamp(0.0, 1.0);
            let half_span = tooth_w * (1.0 - v * v * 0.72).max(0.0).sqrt();
            for px in x0..=x1 {
                let d = (px as f32 - tx).abs();
                if d <= half_span {
                    let edge_shade = (1.0 - (d / half_span.max(0.5)).powi(2) * 0.25) * corner_dim;
                    let col = lerp_rgba(
                        Rgba::new(142, 118, 102, 245),
                        Rgba::new(238, 228, 214, 255),
                        v * 0.8 + 0.2,
                    );
                    blend_px(
                        c,
                        px,
                        py,
                        Rgba::new(
                            (f32::from(col.r) * edge_shade) as u8,
                            (f32::from(col.g) * edge_shade) as u8,
                            (f32::from(col.b) * edge_shade) as u8,
                            255,
                        ),
                    );
                }
            }
        }
    }
}

/// Renders the Cyber Violet Obsidian Glass backdrop: smoked obsidian base, multi-layered
/// violet aurora nebula clouds, subtle radial hexagonal tech grid, concentric luminous orbital
/// arcs & neural constellation in the hero zone (no bottle silhouettes), and matte obsidian sidebar.
fn draw_cyber_backdrop(c: &mut CanvasBuf<'_>, pal: &ThemePalette) {
    // 1. Deep obsidian base gradient
    draw_velvet_backdrop(c, 0, 0, BASE_W, BASE_H, pal.bg, pal.bg_bottom, 53);

    // 2. Drifting violet / indigo / orchid aurora nebula clouds
    let puffs: &[(f32, f32, f32, Rgba)] = &[
        ((CONTENT_X + 586) as f32, 78.0, 210.0, Rgba::new(118, 46, 232, 46)),
        ((CONTENT_X + 645) as f32, 128.0, 165.0, Rgba::new(164, 82, 255, 34)),
        ((CONTENT_X + 465) as f32, 140.0, 145.0, Rgba::new(78, 32, 186, 30)),
        ((CONTENT_X + 575) as f32, 48.0, 120.0, Rgba::new(192, 126, 255, 26)),
        (18.0, 28.0, 125.0, Rgba::new(138, 68, 246, 28)),
        ((CONTENT_X + 260) as f32, (BASE_H - 18) as f32, 175.0, Rgba::new(112, 48, 224, 24)),
    ];
    for &(px, py, rad, col) in puffs {
        let x0 = ((px - rad).floor() as i32).max(0);
        let x1 = ((px + rad).ceil() as i32).min(c.w as i32);
        let y0 = ((py - rad).floor() as i32).max(0);
        let y1 = ((py + rad).ceil() as i32).min(c.h as i32);
        for y in y0..y1 {
            let dy = (y as f32 - py) / rad;
            for x in x0..x1 {
                let dx = (x as f32 - px) / rad;
                let d2 = dx * dx + dy * dy;
                if d2 < 1.0 {
                    let wisp = 0.72 + 0.28 * ((x as f32 * 0.032 + y as f32 * 0.024).sin());
                    let falloff = (1.0 - d2).powi(2) * wisp;
                    let a = (f32::from(col.a) * falloff).round().clamp(0.0, 255.0) as u8;
                    if a > 0 {
                        blend_px(c, x, y, Rgba::new(col.r, col.g, col.b, a));
                    }
                }
            }
        }
    }

    // 3. Sleek hexagonal tech lattice + concentric orbital rings + neural constellation centered
    // around our M0 emblem position in the upper-right hero background.
    let cx0 = (CONTENT_X + 586) as f32;
    let cy0 = 78.0f32;
    let hex_r = 16.0f32;
    let hex_dx = hex_r * 1.732_05;
    let hex_dy = hex_r * 1.5;
    for row in -4i32..=4i32 {
        for col_i in -6i32..=4i32 {
            let hcx = cx0 + col_i as f32 * hex_dx + if (row & 1) != 0 { hex_dx * 0.5 } else { 0.0 };
            let hcy = cy0 + row as f32 * hex_dy;
            let dist = ((hcx - cx0).powi(2) + (hcy - cy0).powi(2)).sqrt();
            if dist > 168.0 || hcx < (SIDEBAR_W + 240) as f32 || hcy < 12.0 {
                continue;
            }
            let fade = ((1.0 - dist / 168.0).powi(2) * 32.0).round() as u8;
            if fade < 3 {
                continue;
            }
            let hc = Rgba::new(178, 128, 255, fade);
            for k in 0..6 {
                let a0 = std::f32::consts::FRAC_PI_6 + k as f32 * std::f32::consts::FRAC_PI_3;
                let a1 = a0 + std::f32::consts::FRAC_PI_3;
                draw_line_aa(
                    c,
                    hcx + a0.cos() * (hex_r - 1.5),
                    hcy + a0.sin() * (hex_r - 1.5),
                    hcx + a1.cos() * (hex_r - 1.5),
                    hcy + a1.sin() * (hex_r - 1.5),
                    0.55,
                    hc,
                );
            }
        }
    }

    // Concentric orbital arcs around the M0 emblem
    for &(r, base_a, arc_start, arc_end) in &[
        (42.0f32, 46u8, -2.6f32, 2.5f32),
        (60.0f32, 34u8, -2.9f32, 1.9f32),
        (82.0f32, 24u8, -2.1f32, 2.7f32),
    ] {
        let steps = 48;
        for s in 0..steps {
            let t0 = arc_start + (arc_end - arc_start) * (s as f32 / steps as f32);
            let t1 = arc_start + (arc_end - arc_start) * ((s + 1) as f32 / steps as f32);
            let x0 = cx0 + t0.cos() * r;
            let y0 = cy0 + t0.sin() * r;
            if x0 < (SIDEBAR_W + 200) as f32 || y0 < 6.0 {
                continue;
            }
            draw_line_aa(
                c,
                x0,
                y0,
                cx0 + t1.cos() * r,
                cy0 + t1.sin() * r,
                0.75,
                Rgba::new(188, 138, 255, base_a),
            );
        }
    }

    // Glowing neural nodes & subtle hairline mesh around the hero right flank
    let nodes: &[(f32, f32, f32)] = &[
        (cx0 - 115.0, cy0 - 24.0, 2.4),
        (cx0 - 82.0, cy0 + 36.0, 2.8),
        (cx0 - 46.0, cy0 - 44.0, 2.2),
        (cx0 + 58.0, cy0 - 38.0, 2.6),
        (cx0 + 84.0, cy0 + 22.0, 3.0),
        (cx0 + 38.0, cy0 + 62.0, 2.2),
        (cx0 - 14.0, cy0 + 66.0, 2.0),
    ];
    let links: &[(usize, usize)] = &[(0, 1), (0, 2), (1, 6), (2, 3), (3, 4), (4, 5), (5, 6), (1, 2)];
    for &(i, j) in links {
        draw_line_aa(
            c,
            nodes[i].0,
            nodes[i].1,
            nodes[j].0,
            nodes[j].1,
            0.65,
            Rgba::new(172, 118, 255, 42),
        );
    }
    for &(nx, ny, nr) in nodes {
        c.fill_circle_aa(nx, ny, nr * 2.5, Rgba::new(152, 86, 255, 34));
        c.fill_circle_aa(nx, ny, nr, Rgba::new(222, 194, 255, 135));
    }

    // 4. Full-height matte obsidian Left Sidebar + crisp violet vertical hairline + L-corner accent
    draw_velvet_backdrop(c, 0, 0, SIDEBAR_W, BASE_H, pal.sidebar_bg, pal.sidebar_bg_bottom, 89);
    c.fill_rect(SIDEBAR_W, 0, 1, BASE_H, Rgba::new(56, 42, 92, 185));
    draw_line_aa(c, 1.0, 2.0, 26.0, 2.0, 1.2, Rgba::new(168, 102, 255, 150));
    draw_line_aa(c, 1.0, 2.0, 1.0, 38.0, 1.2, Rgba::new(168, 102, 255, 150));
}

/// Renders a sleek smoked obsidian-glass card/tile with subtle top reflection and optional neon glow.
#[allow(clippy::too_many_arguments)]
fn fill_cyber_glass_card(
    c: &mut CanvasBuf<'_>,
    rc: UiRect,
    radius: i32,
    top_col: Rgba,
    bot_col: Rgba,
    border_col: Rgba,
    glow_col: Rgba,
) {
    if glow_col.a > 0 {
        for pad in [4, 2] {
            let a = (u16::from(glow_col.a) / (pad as u16)) as u8;
            c.fill_rounded_rect(
                rc.x - pad,
                rc.y - pad,
                rc.w + pad * 2,
                rc.h + pad * 2,
                radius + pad,
                Rgba::new(glow_col.r, glow_col.g, glow_col.b, a),
            );
        }
    }
    fill_plush_pillow(c, rc, radius, top_col, bot_col, border_col, 42, false);
}

/// Renders the signature full-width Cyber Violet luminous neon-glass primary CTA button.
fn fill_cyber_violet_cta(c: &mut CanvasBuf<'_>, rc: UiRect, radius: i32, bright: f32) {
    for pad in [5, 3, 1] {
        let a = ((36.0 / pad as f32) * bright).clamp(0.0, 90.0) as u8;
        c.fill_rounded_rect(
            rc.x - pad,
            rc.y - pad,
            rc.w + pad * 2,
            rc.h + pad * 2,
            radius + pad,
            Rgba::new(139, 70, 255, a),
        );
    }
    let left_c = Rgba::new(124, 58, 237, 255);
    let mid_c = Rgba::new(104, 42, 214, 255);
    let right_c = Rgba::new(54, 20, 114, 255);
    c.fill_rounded_h_gradient_3(
        rc.x,
        rc.y,
        rc.w,
        rc.h,
        radius,
        scale_alpha(left_c, bright.min(1.0)),
        scale_alpha(mid_c, bright.min(1.0)),
        scale_alpha(right_c, bright.min(1.0)),
    );
    c.fill_rounded_rect(
        rc.x + 36,
        rc.y + 1,
        (rc.w / 2).max(80),
        14,
        7,
        Rgba::new(212, 166, 255, (58.0 * bright).clamp(0.0, 95.0) as u8),
    );
    c.fill_rect(rc.x + 14, rc.y + 1, rc.w - 28, 1, Rgba::new(224, 192, 255, 165));
    c.stroke_rounded_rect(rc.x, rc.y, rc.w, rc.h, radius, Rgba::new(178, 124, 255, 225));
}

/// Writes a 32-bit BGRA software canvas as a clean PNG (for developer visual QA snapshots).
pub fn write_canvas_png(path: &std::path::Path, pixels: &[u32], w: usize, h: usize) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut raw = Vec::with_capacity(h * (1 + w * 4));
    for y in 0..h {
        raw.push(0u8);
        for x in 0..w {
            let p = pixels[y * w + x];
            raw.push(((p >> 16) & 0xFF) as u8);
            raw.push(((p >> 8) & 0xFF) as u8);
            raw.push((p & 0xFF) as u8);
            raw.push(255u8);
        }
    }
    let compressed = zlib_rs::compress_slice(
        &mut vec![0u8; raw.len() + 64 * 1024],
        &raw,
        zlib_rs::DeflateConfig::default(),
    )
    .0
    .to_vec();

    fn crc32(data: &[u8]) -> u32 {
        let mut c = 0xFFFF_FFFFu32;
        for &b in data {
            c ^= u32::from(b);
            for _ in 0..8 {
                c = if (c & 1) != 0 {
                    (c >> 1) ^ 0xEDB8_8320
                } else {
                    c >> 1
                };
            }
        }
        !c
    }
    fn push_chunk(out: &mut Vec<u8>, tag: &[u8; 4], data: &[u8]) {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let start = out.len();
        out.extend_from_slice(tag);
        out.extend_from_slice(data);
        let crc = crc32(&out[start..]);
        out.extend_from_slice(&crc.to_be_bytes());
    }

    let mut png = Vec::with_capacity(compressed.len() + 128);
    png.extend_from_slice(&[137, 80, 78, 71, 13, 10, 26, 10]);
    let mut ihdr = [0u8; 13];
    ihdr[0..4].copy_from_slice(&(w as u32).to_be_bytes());
    ihdr[4..8].copy_from_slice(&(h as u32).to_be_bytes());
    ihdr[8] = 8;
    ihdr[9] = 6;
    push_chunk(&mut png, b"IHDR", &ihdr);
    push_chunk(&mut png, b"IDAT", &compressed);
    push_chunk(&mut png, b"IEND", &[]);
    std::fs::write(path, png)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ops::{HotkeySettings, PresetChoice};
    use crate::ui_state::AppEdition;
    use m0_mod_menu::config::{DxgiGpuInfo, HardwareProfile};

    #[test]
    fn presets_tab_renders_dlss5_card_only_on_nvidia_within_bounds() {
        let mut renderer = LauncherRenderer::new();

        // 1. NVIDIA RTX 5060 Ti on 1440p -> shows DLSS 5 Neural card, hides 4K cards (10 cards total)
        let mut hw_nv = HardwareProfile {
            display_w: 2560,
            display_h: 1440,
            display_hz: 165,
            ..HardwareProfile::default()
        };
        hw_nv.update_gpu_full(DxgiGpuInfo {
            name: "NVIDIA GeForce RTX 5060 Ti".into(),
            vendor_id: 0x10DE,
            device_id: 0x2D04,
            vram_mb: 16_300,
        });
        let mut st_nv = LauncherState::new_with_edition(
            AppEdition::VodkaBooster,
            hw_nv,
            None,
            HotkeySettings::default(),
            PresetChoice::SmartBalanced,
        );
        st_nv.active_tab = NavTab::Presets;
        st_nv.dlss5_ready = true;
        st_nv.dlss5_update_required = true;
        renderer.render(&mut st_nv, true);

        let nv_cards: Vec<(UiRect, PresetChoice)> = st_nv
            .hit_rects
            .iter()
            .filter_map(|(rc, h)| match *h {
                HitId::PresetCard(p) => Some((*rc, p)),
                _ => None,
            })
            .collect();
        assert_eq!(nv_cards.len(), 11);
        assert!(nv_cards.iter().any(|(_, p)| *p == PresetChoice::Dlss5Neural));
        assert!(!nv_cards.iter().any(|(_, p)| *p == PresetChoice::MaxRtSeriesX4k));
        assert!(!nv_cards.iter().any(|(_, p)| *p == PresetChoice::MaxRtSeriesS4k));
        for (rc, _) in &nv_cards {
            assert!(rc.x >= CONTENT_X && rc.x + rc.w <= BASE_W);
            assert!(rc.y >= TOPBAR_H && rc.y + rc.h <= BASE_H);
        }

        // 1b. NVIDIA RTX 4090 on 4K (2160p) -> shows all 13 cards including 4K RT cards
        let mut hw_4k = HardwareProfile {
            display_w: 3840,
            display_h: 2160,
            display_hz: 144,
            ..HardwareProfile::default()
        };
        hw_4k.update_gpu_full(DxgiGpuInfo {
            name: "NVIDIA GeForce RTX 4090".into(),
            vendor_id: 0x10DE,
            device_id: 0x2684,
            vram_mb: 24_576,
        });
        let mut st_4k = LauncherState::new_with_edition(
            AppEdition::VodkaBooster,
            hw_4k,
            None,
            HotkeySettings::default(),
            PresetChoice::SmartBalanced,
        );
        st_4k.active_tab = NavTab::Presets;
        renderer.render(&mut st_4k, true);
        let cards_4k: Vec<(UiRect, PresetChoice)> = st_4k
            .hit_rects
            .iter()
            .filter_map(|(rc, h)| match *h {
                HitId::PresetCard(p) => Some((*rc, p)),
                _ => None,
            })
            .collect();
        assert_eq!(cards_4k.len(), 13);
        assert!(cards_4k.iter().any(|(_, p)| *p == PresetChoice::MaxRtSeriesX4k));
        assert!(cards_4k.iter().any(|(_, p)| *p == PresetChoice::MaxRtSeriesS4k));

        // 2. AMD Radeon RX 7900 XT -> hides DLSS 5 Neural card; also renders Update Required cleanly on Dashboard/Settings
        let mut hw_amd = HardwareProfile {
            display_w: 2560,
            display_h: 1440,
            display_hz: 144,
            ..HardwareProfile::default()
        };
        hw_amd.update_gpu_full(DxgiGpuInfo {
            name: "AMD Radeon RX 7900 XT".into(),
            vendor_id: 0x1002,
            device_id: 0x744C,
            vram_mb: 20_480,
        });
        let mut st_amd = LauncherState::new_with_edition(
            AppEdition::VodkaBooster,
            hw_amd,
            None,
            HotkeySettings::default(),
            PresetChoice::SmartBalanced,
        );
        st_amd.active_tab = NavTab::Presets;
        renderer.render(&mut st_amd, true);
        assert!(!st_amd
            .hit_rects
            .iter()
            .any(|(_, h)| *h == HitId::PresetCard(PresetChoice::Dlss5Neural)));

        st_amd.fsr_update_required = true;
        st_amd.amdnr_update_required = true;
        st_amd.active_tab = NavTab::Dashboard;
        renderer.render(&mut st_amd, true);
        st_amd.active_tab = NavTab::Settings;
        renderer.render(&mut st_amd, true);
        st_nv.active_tab = NavTab::Dashboard;
        renderer.render(&mut st_nv, true);

        // 3. Intel Arc A770 -> hides DLSS 5 Neural card (11 cards)
        let mut hw_intel = HardwareProfile::default();
        hw_intel.update_gpu_full(DxgiGpuInfo {
            name: "Intel(R) Arc(TM) A770 Graphics".into(),
            vendor_id: 0x8086,
            device_id: 0x56A0,
            vram_mb: 16_384,
        });
        let mut st_intel = LauncherState::new_with_edition(
            AppEdition::LarpSetup,
            hw_intel,
            None,
            HotkeySettings::default(),
            PresetChoice::SmartBalanced,
        );
        st_intel.active_tab = NavTab::Presets;
        renderer.render(&mut st_intel, true);
        assert!(!st_intel
            .hit_rects
            .iter()
            .any(|(_, h)| *h == HitId::PresetCard(PresetChoice::Dlss5Neural)));
    }

    #[test]
    fn ps5_presets_and_settings_fit_all_themes_and_languages() {
        let mut renderer = LauncherRenderer::new();
        let mut hw_4k_nv = HardwareProfile {
            logical_cpus: 16,
            total_ram_mb: 32_768,
            display_w: 3840,
            display_h: 2160,
            display_hz: 120,
            ..Default::default()
        };
        hw_4k_nv.update_gpu_full(DxgiGpuInfo {
            name: "NVIDIA GeForce RTX 4090".into(),
            vendor_id: 0x10DE,
            device_id: 0x2684,
            vram_mb: 24_576,
        });
        let mut hw_rx9070 = HardwareProfile {
            logical_cpus: 12,
            total_ram_mb: 32_768,
            display_w: 2560,
            display_h: 1440,
            display_hz: 165,
            ..Default::default()
        };
        hw_rx9070.update_gpu_full(DxgiGpuInfo {
            name: "AMD Radeon RX 9070 XT".into(),
            vendor_id: 0x1002,
            device_id: 0x7550,
            vram_mb: 16_384,
        });

        for theme in [
            LauncherTheme::ObsidianBlue,
            LauncherTheme::MonsterPlush,
            LauncherTheme::ViceGlass,
            LauncherTheme::CyberViolet,
        ] {
            for lang in [
                m0_mod_menu::config::Language::English,
                m0_mod_menu::config::Language::Turkish,
                m0_mod_menu::config::Language::Chinese,
            ] {
                for (label, hw, tab, edition) in [
                    ("presets_4k_nv", hw_4k_nv.clone(), NavTab::Presets, AppEdition::VodkaBooster),
                    ("presets_rx9070", hw_rx9070.clone(), NavTab::Presets, AppEdition::VodkaBooster),
                    ("settings_vodka", hw_4k_nv.clone(), NavTab::Settings, AppEdition::VodkaBooster),
                    ("settings_bogdy", hw_4k_nv.clone(), NavTab::Settings, AppEdition::VictoryBogdyNvidia),
                    ("dashboard_lmb", hw_4k_nv.clone(), NavTab::Dashboard, AppEdition::LarpMoreBetter),
                    ("settings_lmb", hw_4k_nv.clone(), NavTab::Settings, AppEdition::LarpMoreBetter),
                ] {
                    let mut st = LauncherState::new_with_edition(
                        edition,
                        hw,
                        None,
                        HotkeySettings::default(),
                        PresetChoice::SmartBalanced,
                    );
                    st.theme = theme;
                    st.language = lang;
                    st.active_tab = tab;
                    if label == "dashboard_lmb" {
                        st.mod_menu_only = true;
                        st.already_installed = true;
                    }
                    st.recent_crash_note = Some("Recent crash detected (1m ago) in crashes.log — try Safe Launch (No FG/RT).".into());
                    renderer.render(&mut st, true);
                    if label == "dashboard_lmb" {
                        assert!(
                            st.hit_rects.iter().any(|(_, h)| *h == HitId::BtnPresetApply),
                            "LMB Dashboard must expose Preset Selector even when mod_menu_only=true ({theme:?}/{lang:?})"
                        );
                        assert!(
                            !st.hit_rects.iter().any(|(_, h)| *h == HitId::ToggleModMenuOnly),
                            "LMB Dashboard must not expose ToggleModMenuOnly pill ({theme:?}/{lang:?})"
                        );
                    }
                    for (rc, h) in &st.hit_rects {
                        assert!(
                            rc.x >= 0 && rc.y >= 0 && rc.x + rc.w <= BASE_W && rc.y + rc.h <= BASE_H,
                            "hit rect {h:?} out of bounds ({label}) in {theme:?}/{lang:?}: {rc:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn universal_responsive_high_dpi_renders_all_viewports_and_scales_cleanly() {
        let mut renderer = LauncherRenderer::new();
        let hw = HardwareProfile::detect_basic();
        let mut st = LauncherState::new_universal(
            hw,
            Some(crate::universal_ops::RuntimeTarget::Larp),
            None,
            crate::ops::HotkeySettings::default(),
        );
        for (vw, vh, scale) in [
            (1040, 640, 1.0f32),
            (1200, 740, 1.25f32),
            (1280, 800, 1.5f32),
            (1920, 1080, 1.0f32),
            (1200, 740, 2.0f32),
        ] {
            st.uni_view_w = vw;
            st.uni_view_h = vh;
            let pw = ((vw as f32) * scale).round() as usize;
            let ph = ((vh as f32) * scale).round() as usize;
            for tab in crate::ui_state::UniversalTab::ALL {
                st.uni_tab = tab;
                renderer.render_scaled(&mut st, true, pw, ph, scale);
                assert_eq!(renderer.w, pw);
                assert_eq!(renderer.h, ph);
                assert!(
                    st.hit_rects.iter().any(|(_, h)| *h == HitId::BtnMaximize),
                    "BtnMaximize missing on {tab:?} at {vw}x{vh} @ {scale}x"
                );
                assert!(
                    st.hit_rects.iter().any(|(_, h)| *h == HitId::BtnMinimize),
                    "BtnMinimize missing on {tab:?} at {vw}x{vh} @ {scale}x"
                );
                assert!(
                    st.hit_rects.iter().any(|(_, h)| *h == HitId::BtnClose),
                    "BtnClose missing on {tab:?} at {vw}x{vh} @ {scale}x"
                );
                for (rc, h) in &st.hit_rects {
                    assert!(
                        rc.x >= 0 && rc.y >= 0 && rc.x + rc.w <= vw && rc.y + rc.h <= vh,
                        "Universal hit rect {h:?} out of viewport {vw}x{vh} @ {scale}x ({tab:?}): {rc:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn draw_text_ellipsis_binary_search_no_panic_on_unicode_and_narrow_width() {
        let mut renderer = LauncherRenderer::new();
        renderer.scale = 1.25;
        renderer.readable_boost = true;
        renderer.ensure_size(1300, 800);
        let samples = [
            "",
            "…",
            "RTX 5060 Ti · 16 GB VRAM",
            "Türkçe şığüşöçİı ayarları — Çok uzun açıklama metni burada kesilmeli",
            "简体中文测试：光线追踪与帧生成超级画质预设长文本截断验证",
            "A",
        ];
        let col = Rgba::new(235, 240, 250, 255);
        for &s in &samples {
            for max_x in [0, 4, 12, 36, 90, 240, 600] {
                renderer.draw_text_ellipsis(0, 10, max_x, FontRole::UiMed, 12, s, col);
            }
        }
        #[cfg(windows)]
        if let Some(ref tc) = renderer.text {
            assert!(
                tc.glyphs.len() <= 2048,
                "glyph cache must remain bounded: {}",
                tc.glyphs.len()
            );
            assert!(
                tc.widths.len() <= 4096,
                "width cache must remain bounded: {}",
                tc.widths.len()
            );
        }
    }
}
