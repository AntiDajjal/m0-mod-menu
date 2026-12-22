//! Vice Glass 1920x1080 premultiplied-BGRA DX12 UI renderer for `M0 Mod Menu`.
//!
//! Features:
//! - Centralized Vice Glass dark glassmorphic tokens (`theme.rs`) — glare-free in HDR10.
//! - Delta-time exponential damping animation engine (`animator.rs`) — identical at 60/144/300Hz.
//! - Anti-aliased SDF rounded cards, 3-stop Cyan->Violet->Magenta top hairlines, soft cyan active
//!   row glow pill, animated pill toggle switches, hybrid gradient sliders, segmented step dots,
//!   categorized DLSS 5 sub-tab bar, docked Smart Inspector with pulsing LIVE dot & amber callouts,
//!   and miniature keycap footer badges.

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::animator::OverlayAnimator;
use crate::config::{HudCorner, Language, Rgba};
use crate::governor;
use crate::i18n;
use crate::injector;
use crate::menu::{
    ApplyMode, BoostMenuState, DLSS5_SUBTAB_H, INFO_W, INFO_X,
    ItemRight, MAX_VISIBLE_ROWS, MENU_BANNER_H, MENU_ROW_H, MENU_SUB_H, MENU_W, MENU_X, MENU_Y,
    PRESET_CHIP_H, PRESET_CHIP_W, PRESET_CHIP_X, PRESET_CHIP_Y, SLIDER_TRACK_W, SLIDER_VAL_RESERVE,
    SubmenuId, TAB_BOOST_W, TAB_SWITCH_H, TAB_SWITCH_W, TAB_SWITCH_X, TAB_SWITCH_Y, TAB_TRAINER_W,
};
use crate::telemetry::{self, BottleneckSeverity};
use crate::theme::{self, ViceGlassTheme, lerp_rgba, scale_alpha, with_alpha};
use crate::ui_widgets::{CanvasBuf, blend_premul};

const M0_LOGO_RAW: &[u8] = include_bytes!("../assets/m0_logo_128x68.bin");
const M0_LOGO_SRC_W: usize = 128;
const M0_LOGO_SRC_H: usize = 68;
const HEADER_LOGO_W: usize = 48;
const HEADER_LOGO_H: usize = 26;

fn m0_logo_pixels_header() -> &'static [u32] {
    static PIXELS: OnceLock<Vec<u32>> = OnceLock::new();
    PIXELS.get_or_init(|| {
        let src: Vec<u32> = M0_LOGO_RAW
            .chunks_exact(4)
            .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
            .collect();
        downsample_premul(&src, M0_LOGO_SRC_W, M0_LOGO_SRC_H, HEADER_LOGO_W, HEADER_LOGO_H)
    })
}

fn downsample_premul(src: &[u32], sw: usize, sh: usize, dw: usize, dh: usize) -> Vec<u32> {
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

pub const CANVAS_W: usize = 1920;
pub const CANVAS_H: usize = 1080;

const TEXT_SCRATCH_W: usize = 760;
const TEXT_SCRATCH_H: usize = 96;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DirtyRect {
    pub x0: u32,
    pub y0: u32,
    pub x1: u32,
    pub y1: u32,
}

impl DirtyRect {
    pub fn empty() -> Self {
        Self::default()
    }

    pub fn is_empty(&self) -> bool {
        self.x1 <= self.x0 || self.y1 <= self.y0
    }

    pub fn include(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) {
        let cx0 = x0.clamp(0, CANVAS_W as i32) as u32;
        let cy0 = y0.clamp(0, CANVAS_H as i32) as u32;
        let cx1 = x1.clamp(0, CANVAS_W as i32) as u32;
        let cy1 = y1.clamp(0, CANVAS_H as i32) as u32;
        if cx1 <= cx0 || cy1 <= cy0 {
            return;
        }
        if self.is_empty() {
            *self = Self {
                x0: cx0,
                y0: cy0,
                x1: cx1,
                y1: cy1,
            };
        } else {
            self.x0 = self.x0.min(cx0);
            self.y0 = self.y0.min(cy0);
            self.x1 = self.x1.max(cx1);
            self.y1 = self.y1.max(cy1);
        }
    }

    pub fn union(self, other: Self) -> Self {
        if self.is_empty() {
            return other;
        }
        if other.is_empty() {
            return self;
        }
        Self {
            x0: self.x0.min(other.x0),
            y0: self.y0.min(other.y0),
            x1: self.x1.max(other.x1),
            y1: self.y1.max(other.y1),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FontKind {
    Banner,
    UiBold,
    UiMedium,
    UiRegular,
    MonoBold,
    Italic,
}

#[derive(Clone)]
struct CachedGlyph {
    w: usize,
    h: usize,
    alpha: Vec<u8>,
}

#[cfg(windows)]
struct GdiTextEngine {
    hdc: windows::Win32::Graphics::Gdi::HDC,
    hbmp: windows::Win32::Graphics::Gdi::HBITMAP,
    orig_bmp: windows::Win32::Graphics::Gdi::HGDIOBJ,
    orig_font: Option<windows::Win32::Graphics::Gdi::HGDIOBJ>,
    bits: *mut u32,
    fonts: HashMap<(FontKind, i32, bool), windows::Win32::Graphics::Gdi::HFONT>,
    cache: HashMap<(FontKind, i32, String), CachedGlyph>,
}

#[cfg(windows)]
unsafe impl Send for GdiTextEngine {}

#[cfg(windows)]
impl Drop for GdiTextEngine {
    fn drop(&mut self) {
        use windows::Win32::Graphics::Gdi::{DeleteDC, DeleteObject, SelectObject};
        unsafe {
            if let Some(orig_f) = self.orig_font {
                let _ = SelectObject(self.hdc, orig_f);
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
impl GdiTextEngine {
    fn new() -> Option<Self> {
        use windows::Win32::Graphics::Gdi::{
            BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection,
            DIB_RGB_COLORS, DeleteDC, DeleteObject, SelectObject, SetBkMode, TRANSPARENT,
        };
        unsafe {
            let hdc = CreateCompatibleDC(None);
            if hdc.is_invalid() {
                return None;
            }
            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: TEXT_SCRATCH_W as i32,
                    biHeight: -(TEXT_SCRATCH_H as i32),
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
            let _ = SetBkMode(hdc, TRANSPARENT);
            Some(Self {
                hdc,
                hbmp,
                orig_bmp,
                orig_font: None,
                bits: bits.cast::<u32>(),
                fonts: HashMap::new(),
                cache: HashMap::new(),
            })
        }
    }

    fn font_for(
        &mut self,
        kind: FontKind,
        px_h: i32,
        cjk: bool,
    ) -> windows::Win32::Graphics::Gdi::HFONT {
        use windows::Win32::Graphics::Gdi::{
            ANTIALIASED_QUALITY, CreateFontW, FONT_CHARSET, FONT_CLIP_PRECISION,
            FONT_OUTPUT_PRECISION, FONT_QUALITY, FW_BOLD, FW_MEDIUM, FW_NORMAL, FW_SEMIBOLD,
        };
        use windows::core::PCWSTR;
        if let Some(&f) = self.fonts.get(&(kind, px_h, cjk)) {
            return f;
        }
        let (face, weight, italic) = if cjk {
            // Microsoft YaHei UI ships pre-installed on every Windows 10/11 system (all locales),
            // rendering crisp anti-aliased Simplified Chinese + embedded Latin/numbers with zero tofu!
            match kind {
                FontKind::Banner => ("Microsoft YaHei UI", FW_BOLD.0 as i32, 0u32),
                FontKind::UiBold | FontKind::MonoBold => {
                    ("Microsoft YaHei UI", FW_BOLD.0 as i32, 0)
                }
                FontKind::UiMedium => ("Microsoft YaHei UI", FW_SEMIBOLD.0 as i32, 0),
                FontKind::UiRegular => ("Microsoft YaHei UI", FW_NORMAL.0 as i32, 0),
                FontKind::Italic => ("Microsoft YaHei UI", FW_SEMIBOLD.0 as i32, 1),
            }
        } else {
            match kind {
                FontKind::Banner => ("Segoe UI Variable Display", FW_BOLD.0 as i32, 0u32),
                FontKind::UiBold => ("Segoe UI Variable Text", FW_SEMIBOLD.0 as i32, 0),
                FontKind::UiMedium => ("Segoe UI Variable Text", FW_MEDIUM.0 as i32, 0),
                FontKind::UiRegular => ("Segoe UI Variable Text", FW_NORMAL.0 as i32, 0),
                FontKind::MonoBold => ("Cascadia Mono", FW_BOLD.0 as i32, 0),
                FontKind::Italic => ("Segoe UI Variable Text", FW_SEMIBOLD.0 as i32, 1),
            }
        };
        let wide: Vec<u16> = face.encode_utf16().chain(std::iter::once(0)).collect();
        let hfont = unsafe {
            CreateFontW(
                -px_h,
                0,
                0,
                0,
                weight,
                italic,
                0,
                0,
                FONT_CHARSET(1), // DEFAULT_CHARSET: full Unicode support (Turkish Ç Ğ İ Ö Ş Ü, Simplified Chinese, etc.)
                FONT_OUTPUT_PRECISION(0),
                FONT_CLIP_PRECISION(0),
                FONT_QUALITY(ANTIALIASED_QUALITY.0),
                0,
                PCWSTR(wide.as_ptr()),
            )
        };
        self.fonts.insert((kind, px_h, cjk), hfont);
        hfont
    }

    fn rasterize(&mut self, kind: FontKind, px_h: i32, text: &str) -> &CachedGlyph {
        let key = (kind, px_h, text.to_owned());
        if self.cache.len() > 768 && !self.cache.contains_key(&key) {
            self.cache.clear();
        }
        if !self.cache.contains_key(&key) {
            let glyph = self.rasterize_uncached(kind, px_h, text);
            self.cache.insert(key.clone(), glyph);
        }
        self.cache.get(&key).expect("just inserted")
    }

    fn rasterize_uncached(&mut self, kind: FontKind, px_h: i32, text: &str) -> CachedGlyph {
        use windows::Win32::Foundation::{COLORREF, RECT, SIZE};
        use windows::Win32::Graphics::Gdi::{
            DT_CALCRECT, DT_LEFT, DT_NOCLIP, DT_NOPREFIX, DT_SINGLELINE, DrawTextW, GdiFlush,
            GetTextExtentPoint32W, SelectObject, SetTextColor,
        };
        let cjk = contains_cjk(text);
        let hfont = self.font_for(kind, px_h, cjk);
        let mut wide: Vec<u16> = text.encode_utf16().collect();
        if wide.is_empty() {
            return CachedGlyph {
                w: 0,
                h: px_h.max(1) as usize,
                alpha: Vec::new(),
            };
        }
        unsafe {
            let prev_font = SelectObject(self.hdc, hfont.into());
            if self.orig_font.is_none() && !prev_font.is_invalid() {
                self.orig_font = Some(prev_font);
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
            let measured_w = sz.cx.max(calc_rc.right).max(0) as usize;
            let measured_h = sz.cy.max(calc_rc.bottom).max(0) as usize;
            let w = (measured_w + 6).min(TEXT_SCRATCH_W);
            let h = (measured_h + 4)
                .max(px_h.max(1) as usize)
                .min(TEXT_SCRATCH_H);

            let slice = std::slice::from_raw_parts_mut(self.bits, TEXT_SCRATCH_W * h);
            for y in 0..h {
                slice[y * TEXT_SCRATCH_W..y * TEXT_SCRATCH_W + w].fill(0);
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

            let mut alpha = vec![0u8; w * h];
            for y in 0..h {
                let src_row = &slice[y * TEXT_SCRATCH_W..y * TEXT_SCRATCH_W + w];
                let dst_row = &mut alpha[y * w..(y + 1) * w];
                for x in 0..w {
                    dst_row[x] = ((src_row[x] >> 8) & 0xFF) as u8;
                }
            }
            CachedGlyph { w, h, alpha }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverlayAnchor {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OverlayRegion {
    pub rect: DirtyRect,
    pub anchor: OverlayAnchor,
}

pub struct BoostRenderer {
    pub pixels: Vec<u32>,
    pub prev_dirty: DirtyRect,
    pub active_regions: Vec<OverlayRegion>,
    pub anim: OverlayAnimator,
    #[cfg(windows)]
    gdi: Option<GdiTextEngine>,
}

impl BoostRenderer {
    pub fn new() -> Self {
        Self {
            pixels: vec![0u32; CANVAS_W * CANVAS_H],
            prev_dirty: DirtyRect::empty(),
            active_regions: Vec::with_capacity(4),
            anim: OverlayAnimator::new(),
            #[cfg(windows)]
            gdi: GdiTextEngine::new(),
        }
    }

    /// Disjoint active panel regions drawn on the `1920x1080` canvas with their screen-corner anchors.
    #[inline]
    pub fn active_regions(&self) -> &[OverlayRegion] {
        &self.active_regions
    }

    /// True if any overlay animation (open/close fade, row slide, tab glide, toggle) is active.
    #[inline]
    pub fn is_animating(&self) -> bool {
        self.anim.is_animating()
    }

    /// True if the menu needs drawing (open or mid fade-out).
    #[inline]
    pub fn is_menu_visible(&self, state: &BoostMenuState) -> bool {
        self.anim.is_visible(state.open)
    }

    /// Deterministic settled render (snaps animations cleanly — used for snapshots & unit tests).
    pub fn render(&mut self, state: &BoostMenuState) -> DirtyRect {
        self.anim.snap_to(state);
        self.render_current(state)
    }

    /// Live high-refresh animated render (steps delta-time damping at 60Hz / 144Hz / 300Hz).
    pub fn render_animated(&mut self, state: &BoostMenuState, dt_secs: f32) -> DirtyRect {
        let _ = self.anim.step(state, dt_secs);
        self.render_current(state)
    }

    fn render_current(&mut self, state: &BoostMenuState) -> DirtyRect {
        if !self.prev_dirty.is_empty() {
            let d = self.prev_dirty;
            for y in d.y0 as usize..d.y1 as usize {
                self.pixels[y * CANVAS_W + d.x0 as usize..y * CANVAS_W + d.x1 as usize].fill(0);
            }
        }

        let mut cur_dirty = DirtyRect::empty();
        self.active_regions.clear();
        let vg = ViceGlassTheme::for_theme(state.cfg.theme);

        let open_t = self.anim.open_t.cur.clamp(0.0, 1.0);
        if open_t > 0.015 {
            let mut menu_dirty = DirtyRect::empty();
            let slide_y = ((1.0 - open_t) * 10.0).round() as i32;
            self.draw_main_menu(state, &vg, open_t, slide_y, &mut menu_dirty);
            if state.cfg.show_impact_card {
                self.draw_inspector_card(state, &vg, open_t, slide_y, &mut menu_dirty);
            }
            if !menu_dirty.is_empty() {
                cur_dirty = cur_dirty.union(menu_dirty);
                self.active_regions.push(OverlayRegion {
                    rect: menu_dirty,
                    anchor: OverlayAnchor::TopLeft,
                });
            }
        }

        let mut hud_bottom_right_top = None;
        if state.cfg.hud_enabled && !state.cfg.mod_menu_only {
            let mut hud_dirty = DirtyRect::empty();
            hud_bottom_right_top = self.draw_telemetry_hud(state, &vg, &mut hud_dirty);
            if !hud_dirty.is_empty() {
                cur_dirty = cur_dirty.union(hud_dirty);
                let hud_anchor = match state.cfg.hud_corner {
                    HudCorner::BottomLeft => OverlayAnchor::BottomLeft,
                    HudCorner::TopRight => OverlayAnchor::TopRight,
                    HudCorner::BottomRight => OverlayAnchor::BottomRight,
                    HudCorner::TopLeft => {
                        if state.open {
                            OverlayAnchor::BottomLeft
                        } else {
                            OverlayAnchor::TopLeft
                        }
                    }
                };
                self.active_regions.push(OverlayRegion {
                    rect: hud_dirty,
                    anchor: hud_anchor,
                });
            }
        }

        if let Some(ref toast) = state.toast {
            let mut toast_dirty = DirtyRect::empty();
            let toast_txt = i18n::tr(state.cfg.language, toast.text.as_str());
            self.draw_toast(
                toast_txt.as_ref(),
                toast.accent_ok,
                hud_bottom_right_top,
                &vg,
                &mut toast_dirty,
            );
            if !toast_dirty.is_empty() {
                cur_dirty = cur_dirty.union(toast_dirty);
                self.active_regions.push(OverlayRegion {
                    rect: toast_dirty,
                    anchor: OverlayAnchor::BottomRight,
                });
            }
        }

        if m0_trainer_engine::chaos_hud_active() {
            let snap = m0_trainer_engine::chaos_hud_snapshot();
            if snap.enabled {
                let (stack_dirty, chyron_dirty) = self.draw_chaos_hud_stack(state, &snap, &vg);
                if !stack_dirty.is_empty() {
                    cur_dirty = cur_dirty.union(stack_dirty);
                    self.active_regions.push(OverlayRegion {
                        rect: stack_dirty,
                        anchor: OverlayAnchor::TopRight,
                    });
                }
                if !chyron_dirty.is_empty() {
                    cur_dirty = cur_dirty.union(chyron_dirty);
                    self.active_regions.push(OverlayRegion {
                        rect: chyron_dirty,
                        anchor: OverlayAnchor::BottomLeft,
                    });
                }
            }
        }

        let upload = self.prev_dirty.union(cur_dirty);
        self.prev_dirty = cur_dirty;
        upload
    }

    fn draw_main_menu(
        &mut self,
        state: &BoostMenuState,
        vg: &ViceGlassTheme,
        alpha_mul: f32,
        slide_y: i32,
        dirty: &mut DirtyRect,
    ) {
        let x = MENU_X;
        let y = MENU_Y + slide_y;
        let w = MENU_W;
        let lang = state.cfg.language;
        let is_trainer = state.submenu.is_trainer();
        let tr_st = m0_trainer_engine::status();

        let (start, end) = state.visible_window();
        let has_scroll = state.items.len() > MAX_VISIBLE_ROWS;
        let subtabs_h = if state.has_subtabs() {
            DLSS5_SUBTAB_H
        } else {
            0
        };
        let sub_y = y + MENU_BANNER_H;
        let subtab_y = sub_y + MENU_SUB_H;
        let body_y = subtab_y + subtabs_h;
        let row_h = MENU_ROW_H;
        let body_h = (end - start) as i32 * row_h + 10;
        let foot_y = body_y + body_h;
        let foot_h = 32;
        let total_h = (foot_y + foot_h) - y;

        // 1. Subtle ambient drop shadow + Base Vice Glass rounded container (12px radius)
        {
            let mut c = CanvasBuf::new(&mut self.pixels, CANVAS_W, CANVAS_H);
            c.draw_soft_shadow(
                x,
                y,
                w,
                total_h,
                theme::RADIUS_PANEL,
                (118.0 * alpha_mul) as u8,
            );
            c.fill_rounded_rect(
                x,
                y,
                w,
                total_h,
                theme::RADIUS_PANEL,
                scale_alpha(vg.glass_bg, alpha_mul),
            );
            // Frosted slightly deeper footer base inside bottom corners
            c.fill_rounded_rect(
                x + 1,
                foot_y,
                w - 2,
                foot_h - 1,
                theme::RADIUS_PANEL - 1,
                scale_alpha(vg.footer_bg, alpha_mul),
            );
            c.fill_rect(
                x + 1,
                foot_y,
                w - 2,
                10,
                scale_alpha(vg.footer_bg, alpha_mul),
            );
            // Signature 2px Vice Glass Cyan -> Violet -> Magenta top accent hairline
            c.draw_top_accent_line(
                x,
                y,
                w,
                2,
                10,
                scale_alpha(vg.grad_left, alpha_mul),
                scale_alpha(vg.grad_mid, alpha_mul),
                scale_alpha(vg.grad_right, alpha_mul),
            );
            // Crisp hairline dividers between Header, Breadcrumb, and Footer
            c.fill_rect(
                x + 12,
                sub_y - 1,
                w - 24,
                1,
                scale_alpha(theme::BORDER_SUBTLE, alpha_mul),
            );
            c.fill_rect(
                x + 12,
                body_y - 1,
                w - 24,
                1,
                scale_alpha(theme::BORDER_SUBTLE, alpha_mul),
            );
            c.fill_rect(
                x + 12,
                foot_y,
                w - 24,
                1,
                scale_alpha(theme::BORDER_SUBTLE, alpha_mul),
            );
        }

        // 2. Compact Header Bar (56px): M0 glowing emblem + Title + Version pill + BOOST|TRAINER + AUTO-TUNED chip
        self.blit_premul_image_alpha(
            x + 10,
            y + 15,
            HEADER_LOGO_W,
            HEADER_LOGO_H,
            m0_logo_pixels_header(),
            alpha_mul,
        );

        let title_str = if state.submenu == SubmenuId::Dlss5Engine && state.hw.is_amd {
            "AMD DLSS 5 & FSR"
        } else {
            i18n::submenu_title(state.submenu, lang)
        };
        // Test builds set M0_TEST_TAG at build time so testers can see which copy is loaded.
        let ver_txt = match option_env!("M0_TEST_TAG") {
            Some(tag) if !tag.is_empty() => format!("v{} {tag}", env!("CARGO_PKG_VERSION")),
            _ => format!("v{}", env!("CARGO_PKG_VERSION")),
        };
        let ver_w = self.measure_width(FontKind::MonoBold, 11, &ver_txt) + 12;
        let title_max_x = (TAB_SWITCH_X - 8 - ver_w - 6).max(x + 120);
        let mut title_px = 18;
        for cand in [18, 16, 15, 14, 13] {
            title_px = cand;
            if self.measure_width(FontKind::Banner, cand, title_str) <= (title_max_x - (x + 64)) {
                break;
            }
        }
        let title_w = self
            .measure_width(FontKind::Banner, title_px, title_str)
            .min(title_max_x - (x + 64));
        self.draw_text_clipped(
            x + 64,
            y + 18 + (18 - title_px) / 2,
            title_max_x,
            FontKind::Banner,
            title_px,
            title_str,
            scale_alpha(theme::TEXT_PRIMARY, alpha_mul),
            false,
        );

        // Subtle version pill next to title
        let vx = (x + 64 + title_w + 6).min(TAB_SWITCH_X - ver_w - 8);
        let vy = y + 19;
        if vx + ver_w <= TAB_SWITCH_X - 6 {
            let mut c = CanvasBuf::new(&mut self.pixels, CANVAS_W, CANVAS_H);
            c.fill_rounded_rect(
                vx,
                vy,
                ver_w,
                18,
                9,
                scale_alpha(theme::SURFACE_CARD, alpha_mul),
            );
            c.stroke_rounded_rect(
                vx,
                vy,
                ver_w,
                18,
                9,
                scale_alpha(theme::BORDER_MEDIUM, alpha_mul),
            );
            let _ = c;
            self.draw_text_clipped(
                vx + 6,
                vy + 2,
                vx + ver_w - 4,
                FontKind::MonoBold,
                11,
                &ver_txt,
                scale_alpha(theme::TEXT_MUTED, alpha_mul),
                false,
            );
        }

        // Animated segmented pill toggle: [ BOOST | TRAINER ] (or single [ F4 MOD MENU ] pill in F4-Only mode)
        let tab_y = TAB_SWITCH_Y + slide_y;
        if state.cfg.mod_menu_only {
            {
                let mut c = CanvasBuf::new(&mut self.pixels, CANVAS_W, CANVAS_H);
                c.fill_rounded_rect(
                    TAB_SWITCH_X,
                    tab_y,
                    TAB_SWITCH_W,
                    TAB_SWITCH_H,
                    13,
                    scale_alpha(with_alpha(vg.accent, 34), alpha_mul),
                );
                c.stroke_rounded_rect(
                    TAB_SWITCH_X,
                    tab_y,
                    TAB_SWITCH_W,
                    TAB_SWITCH_H,
                    13,
                    scale_alpha(with_alpha(vg.accent, 145), alpha_mul),
                );
            }
            let badge_txt = if tr_st.active_cheats > 0 {
                format!("F4 ONLY • {} ON", tr_st.active_cheats)
            } else {
                "F4 MOD MENU ONLY".to_owned()
            };
            let bw = self.measure_width(FontKind::MonoBold, 11, &badge_txt);
            self.draw_text_clipped(
                TAB_SWITCH_X + ((TAB_SWITCH_W - bw) / 2).max(6),
                tab_y + 6,
                TAB_SWITCH_X + TAB_SWITCH_W - 4,
                FontKind::MonoBold,
                11,
                &badge_txt,
                scale_alpha(vg.accent, alpha_mul),
                false,
            );
        } else {
            let tab_t = self.anim.mode_tab.cur.clamp(0.0, 1.0);
            {
                let mut c = CanvasBuf::new(&mut self.pixels, CANVAS_W, CANVAS_H);
                c.fill_rounded_rect(
                    TAB_SWITCH_X,
                    tab_y,
                    TAB_SWITCH_W,
                    TAB_SWITCH_H,
                    13,
                    scale_alpha(theme::SURFACE_WELL, alpha_mul),
                );
                c.stroke_rounded_rect(
                    TAB_SWITCH_X,
                    tab_y,
                    TAB_SWITCH_W,
                    TAB_SWITCH_H,
                    13,
                    scale_alpha(theme::BORDER_MEDIUM, alpha_mul),
                );
                // Animated sliding active capsule
                let pill_x = TAB_SWITCH_X as f32 + 2.0 + (TAB_BOOST_W as f32 - 2.0) * tab_t;
                let pill_w =
                    (TAB_BOOST_W as f32 - 2.0) + ((TAB_TRAINER_W - TAB_BOOST_W) as f32) * tab_t;
                c.fill_rounded_rect(
                    pill_x.round() as i32,
                    tab_y + 2,
                    pill_w.round() as i32,
                    TAB_SWITCH_H - 4,
                    11,
                    scale_alpha(with_alpha(vg.accent, 38), alpha_mul),
                );
                c.stroke_rounded_rect(
                    pill_x.round() as i32,
                    tab_y + 2,
                    pill_w.round() as i32,
                    TAB_SWITCH_H - 4,
                    11,
                    scale_alpha(with_alpha(vg.accent, 145), alpha_mul),
                );
            }
            let boost_tab_txt = i18n::tab_boost_label(lang);
            let btw = self.measure_width(FontKind::MonoBold, 11, boost_tab_txt);
            self.draw_text_clipped(
                TAB_SWITCH_X + ((TAB_BOOST_W - btw) / 2).max(4),
                tab_y + 6,
                TAB_SWITCH_X + TAB_BOOST_W - 2,
                FontKind::MonoBold,
                11,
                boost_tab_txt,
                scale_alpha(
                    if !is_trainer {
                        vg.accent
                    } else {
                        theme::TEXT_MUTED
                    },
                    alpha_mul,
                ),
                false,
            );
            let trainer_tab_txt = i18n::tab_trainer_label(tr_st.active_cheats, lang);
            let ttw = self.measure_width(FontKind::MonoBold, 11, &trainer_tab_txt);
            let tx = TAB_SWITCH_X + TAB_BOOST_W;
            self.draw_text_clipped(
                tx + ((TAB_TRAINER_W - ttw) / 2).max(4),
                tab_y + 6,
                tx + TAB_TRAINER_W - 2,
                FontKind::MonoBold,
                11,
                &trainer_tab_txt,
                scale_alpha(
                    if is_trainer {
                        vg.accent
                    } else if tr_st.active_cheats > 0 {
                        theme::SEMANTIC_SUCCESS
                    } else {
                        theme::TEXT_MUTED
                    },
                    alpha_mul,
                ),
                false,
            );
        }

        // Right interactive preset/status chip (`AUTO-TUNED` / `RESTART` / `LIVE`)
        let chip_y = PRESET_CHIP_Y + slide_y;
        let (chip_raw, chip_col, chip_bg) = if is_trainer {
            if tr_st.attached {
                (
                    "LIVE".to_owned(),
                    theme::SEMANTIC_SUCCESS,
                    Rgba::new(16, 185, 129, 30),
                )
            } else if tr_st.rvas_loaded {
                (
                    "READY".to_owned(),
                    vg.accent,
                    with_alpha(vg.accent, 26),
                )
            } else {
                (
                    "NO RVAS".to_owned(),
                    theme::SEMANTIC_DANGER,
                    Rgba::new(239, 68, 68, 32),
                )
            }
        } else if state.needs_restart() {
            (
                "RESTART".to_owned(),
                theme::SEMANTIC_WARNING,
                Rgba::new(245, 158, 11, 32),
            )
        } else {
            let short = match state.cfg.active_profile {
                crate::config::ActiveProfile::Template(p) => match p {
                    crate::config::SmartPreset::SmartBalanced => "AUTO-TUNED",
                    crate::config::SmartPreset::MaxFpsSeriesS => "PERFORMANCE",
                    crate::config::SmartPreset::SeriesXBalanced => "BALANCED",
                    crate::config::SmartPreset::MaxVisualsRt
                    | crate::config::SmartPreset::MaxRtDlss5CitySafe
                    | crate::config::SmartPreset::MaxRtSeriesX4k => "QUALITY RT",
                    crate::config::SmartPreset::Ps5ProQuality => "PS5 PRO",
                    crate::config::SmartPreset::MaxRtSeriesS2k
                    | crate::config::SmartPreset::MaxRtSeriesS4k => "SERIES S RT",
                    crate::config::SmartPreset::LowVramSafe => "LOW-VRAM",
                    crate::config::SmartPreset::Dlss5Neural => "DLSS 5",
                    crate::config::SmartPreset::StockClean => "STOCK",
                },
                crate::config::ActiveProfile::Custom => "CUSTOM",
                crate::config::ActiveProfile::CustomSlot(_) => "SLOT",
            };
            (
                short.to_owned(),
                vg.accent,
                with_alpha(vg.accent, 24),
            )
        };
        let chip_txt = i18n::tr(lang, &chip_raw);
        {
            let mut c = CanvasBuf::new(&mut self.pixels, CANVAS_W, CANVAS_H);
            c.fill_rounded_rect(
                PRESET_CHIP_X,
                chip_y,
                PRESET_CHIP_W,
                PRESET_CHIP_H,
                13,
                scale_alpha(chip_bg, alpha_mul),
            );
            c.stroke_rounded_rect(
                PRESET_CHIP_X,
                chip_y,
                PRESET_CHIP_W,
                PRESET_CHIP_H,
                13,
                scale_alpha(with_alpha(chip_col, 118), alpha_mul),
            );
            c.fill_circle_aa(
                (PRESET_CHIP_X + 10) as f32,
                (chip_y + PRESET_CHIP_H / 2) as f32,
                2.8,
                scale_alpha(chip_col, alpha_mul),
            );
        }
        self.draw_text_clipped(
            PRESET_CHIP_X + 17,
            chip_y + 6,
            PRESET_CHIP_X + PRESET_CHIP_W - 6,
            FontKind::MonoBold,
            11,
            chip_txt.as_ref(),
            scale_alpha(chip_col, alpha_mul),
            false,
        );

        // 3. Breadcrumb & Back Pill Row (32px)
        let (sel_num, sel_total) = state.selectable_counts();
        let count_str = format!("{sel_num} / {sel_total}");
        let count_w = self.measure_width(FontKind::MonoBold, 12, &count_str);
        let crumb_max_x = x + w - count_w - 24;
        if !state.submenu.is_root() {
            let bx = x + 12;
            let by = sub_y + 5;
            let bw = 72;
            let bh = 22;
            {
                let mut c = CanvasBuf::new(&mut self.pixels, CANVAS_W, CANVAS_H);
                c.fill_rounded_rect(
                    bx,
                    by,
                    bw,
                    bh,
                    theme::RADIUS_CONTROL,
                    scale_alpha(theme::SURFACE_CARD, alpha_mul),
                );
                c.stroke_rounded_rect(
                    bx,
                    by,
                    bw,
                    bh,
                    theme::RADIUS_CONTROL,
                    scale_alpha(with_alpha(vg.accent, 115), alpha_mul),
                );
            }
            let back_txt = i18n::back_label(lang);
            let btw = self.measure_width(FontKind::UiBold, 12, back_txt);
            self.draw_text_clipped(
                bx + ((bw - btw) / 2).max(4),
                by + 3,
                bx + bw - 4,
                FontKind::UiBold,
                12,
                back_txt,
                scale_alpha(vg.accent, alpha_mul),
                false,
            );
            let crumb_owned: String;
            let crumb_str = if state.submenu == SubmenuId::Dlss5Engine && state.hw.is_amd {
                "AMD DLSS 5 & FSR 4.1 HUB"
            } else if state.submenu.is_trainer() && !state.stack.is_empty() {
                let parent_sub = state.stack.last().unwrap().0;
                let parent_lbl = i18n::submenu_title(parent_sub, lang);
                let cur_lbl = i18n::submenu_title(state.submenu, lang);
                if let Some(tabs) = state.active_subtab_labels() {
                    let t_idx = (state.active_subtab() as usize).min(tabs.len().saturating_sub(1));
                    let t_lbl = i18n::tr(lang, tabs[t_idx]);
                    crumb_owned = format!(
                        "{parent_lbl}  ›  {cur_lbl}  •  {}",
                        t_lbl.as_ref().to_ascii_uppercase()
                    );
                } else {
                    crumb_owned = format!("{parent_lbl}  ›  {cur_lbl}");
                }
                &crumb_owned
            } else {
                i18n::submenu_breadcrumb(state.submenu, lang)
            };
            self.draw_text_clipped(
                x + 94,
                sub_y + 8,
                crumb_max_x,
                FontKind::MonoBold,
                11,
                crumb_str,
                scale_alpha(theme::TEXT_MUTED, alpha_mul),
                false,
            );
        } else {
            let root_crumb_owned: String;
            let root_crumb = if state.submenu == SubmenuId::TrainerHome && state.active_subtab() > 0 {
                if let Some(tabs) = state.active_subtab_labels() {
                    let t_idx = (state.active_subtab() as usize).min(tabs.len().saturating_sub(1));
                    let t_lbl = i18n::tr(lang, tabs[t_idx]);
                    root_crumb_owned = format!(
                        "M0 TRAINER  ›  {}  •  [Q/E] TABS",
                        t_lbl.as_ref().to_ascii_uppercase()
                    );
                    &root_crumb_owned
                } else {
                    i18n::submenu_breadcrumb(state.submenu, lang)
                }
            } else {
                i18n::submenu_breadcrumb(state.submenu, lang)
            };
            self.draw_text_clipped(
                x + 16,
                sub_y + 8,
                crumb_max_x,
                FontKind::MonoBold,
                11,
                root_crumb,
                scale_alpha(theme::TEXT_MUTED, alpha_mul),
                false,
            );
        }
        self.draw_text_right(
            x + w - 16,
            sub_y + 8,
            x + 16,
            FontKind::MonoBold,
            12,
            &count_str,
            scale_alpha(theme::TEXT_MUTED, alpha_mul),
        );

        // 4. Categorized Sub-Tab Bar (3 or 4 sleek pills, animated sliding active indicator)
        if let Some(subtab_labels) = state.active_subtab_labels() {
            let n_tabs = subtab_labels.len().max(1);
            let inner_x = x + 12;
            let inner_w = w - 24;
            let tab_w = inner_w / n_tabs as i32;
            let bar_y = subtab_y + 3;
            let bar_h = DLSS5_SUBTAB_H - 7;
            let max_idx = n_tabs.saturating_sub(1) as f32;
            let slide_idx = self.anim.dlss5_subtab.cur.clamp(0.0, max_idx);
            let active_tab = state.active_subtab();
            {
                let mut c = CanvasBuf::new(&mut self.pixels, CANVAS_W, CANVAS_H);
                c.fill_rounded_rect(
                    inner_x,
                    bar_y,
                    inner_w,
                    bar_h,
                    theme::RADIUS_CONTROL,
                    scale_alpha(theme::SURFACE_WELL, alpha_mul),
                );
                c.stroke_rounded_rect(
                    inner_x,
                    bar_y,
                    inner_w,
                    bar_h,
                    theme::RADIUS_CONTROL,
                    scale_alpha(theme::BORDER_SUBTLE, alpha_mul),
                );
                let active_x = inner_x as f32 + 2.0 + slide_idx * tab_w as f32;
                c.fill_rounded_rect(
                    active_x.round() as i32,
                    bar_y + 2,
                    tab_w - 4,
                    bar_h - 4,
                    6,
                    scale_alpha(with_alpha(vg.accent, 34), alpha_mul),
                );
                c.draw_top_accent_line(
                    active_x.round() as i32,
                    bar_y + bar_h - 3,
                    tab_w - 4,
                    2,
                    10,
                    scale_alpha(vg.grad_left, alpha_mul),
                    scale_alpha(vg.grad_mid, alpha_mul),
                    scale_alpha(vg.grad_right, alpha_mul),
                );
            }
            for (ti, &label) in subtab_labels.iter().enumerate() {
                let tx0 = inner_x + (ti as i32) * tab_w;
                let tlbl = i18n::tr(lang, label);
                let lw = self.measure_width(FontKind::UiBold, 12, tlbl.as_ref());
                let is_act = ti as u8 == active_tab;
                self.draw_text_clipped(
                    tx0 + ((tab_w - lw) / 2).max(4),
                    bar_y + 5,
                    tx0 + tab_w - 4,
                    FontKind::UiBold,
                    12,
                    tlbl.as_ref(),
                    scale_alpha(
                        if is_act {
                            theme::TEXT_PRIMARY
                        } else {
                            theme::TEXT_MUTED
                        },
                        alpha_mul,
                    ),
                    false,
                );
            }
        }

        // 5. Menu Rows + Smoothly Sliding Vice Glass Active Selection Pill
        let right_pad_x = if has_scroll { x + w - 22 } else { x + w - 16 };
        let row_x = x + 8;
        let row_w = if has_scroll { w - 22 } else { w - 16 };

        // Alternating subtle glass striping for visual scannability
        {
            let mut c = CanvasBuf::new(&mut self.pixels, CANVAS_W, CANVAS_H);
            for (slot, idx) in (start..end).enumerate() {
                if !state.items[idx].is_divider && slot % 2 == 1 {
                    let ry = body_y + 4 + (slot as i32) * row_h;
                    c.fill_rounded_rect(
                        row_x,
                        ry + 2,
                        row_w,
                        row_h - 4,
                        theme::RADIUS_CONTROL,
                        scale_alpha(theme::ROW_ALT_TINT, alpha_mul),
                    );
                }
            }

            // Smooth vertically damped active selection glass pill + 3px glowing left bar!
            if state.selected_item().is_some_and(|it| !it.is_divider) {
                let active_y = (body_y + 4) as f32 + self.anim.cursor_slot.cur * row_h as f32;
                let ay = active_y.round() as i32;
                c.fill_rounded_rect(
                    row_x,
                    ay + 2,
                    row_w,
                    row_h - 4,
                    theme::RADIUS_CONTROL,
                    scale_alpha(vg.row_active_bg, alpha_mul),
                );
                c.stroke_rounded_rect(
                    row_x,
                    ay + 2,
                    row_w,
                    row_h - 4,
                    theme::RADIUS_CONTROL,
                    scale_alpha(vg.row_active_border, alpha_mul),
                );
                c.draw_glow_left_bar(row_x + 1, ay + 2, row_h - 4, scale_alpha(vg.accent, alpha_mul));
            }
        }

        for (slot, idx) in (start..end).enumerate() {
            let item = &state.items[idx];
            let ry = body_y + 4 + (slot as i32) * row_h;
            let selected = idx == state.cursor;

            if item.is_divider {
                let tr_div = i18n::tr(lang, &item.label);
                let div_txt = i18n::uppercase(lang, tr_div.as_ref());
                let tw = self
                    .measure_width(FontKind::MonoBold, 11, &div_txt)
                    .min(w - 56);
                self.draw_text_clipped(
                    x + 18,
                    ry + 14,
                    right_pad_x,
                    FontKind::MonoBold,
                    11,
                    &div_txt,
                    scale_alpha(theme::TEXT_MUTED, alpha_mul),
                    false,
                );
                let line_x = x + 18 + tw + 10;
                if line_x < right_pad_x {
                    let mut c = CanvasBuf::new(&mut self.pixels, CANVAS_W, CANVAS_H);
                    c.fill_rect(
                        line_x,
                        ry + 20,
                        right_pad_x - line_x,
                        1,
                        scale_alpha(theme::BORDER_SUBTLE, alpha_mul),
                    );
                }
                continue;
            }

            let right_reserve = match &item.right {
                ItemRight::None => 20,
                ItemRight::Submenu => 34,
                ItemRight::SubmenuBadge(tag, _) => {
                    let ttag = i18n::tr(lang, tag);
                    (self.measure_width(FontKind::MonoBold, 11, ttag.as_ref()) + 16).max(44) + 34
                }
                ItemRight::Toggle(_) => 64,
                ItemRight::Slider { .. } => SLIDER_TRACK_W + SLIDER_VAL_RESERVE + 24,
                ItemRight::Value(val) => {
                    let tval = i18n::tr(lang, val);
                    if item.action.is_non_stepper_button() {
                        (self.measure_width(FontKind::UiBold, 14, tval.as_ref()) + 24).min(242)
                    } else {
                        let f = format!("‹  {}  ›", tval);
                        (self.measure_width(FontKind::UiBold, 14, &f) + 24).min(242)
                    }
                }
                ItemRight::Segmented { text: val, .. } => {
                    let tval = i18n::tr(lang, val);
                    let f = format!("‹  {}  ›", tval);
                    (self.measure_width(FontKind::UiBold, 14, &f) + 24).min(242)
                }
                ItemRight::StatusOk(val, _) => {
                    let tval = i18n::tr(lang, val);
                    (self.measure_width(FontKind::MonoBold, 12, tval.as_ref()) + 34).min(248)
                }
            };

            let fg = if selected {
                theme::TEXT_PRIMARY
            } else {
                theme::TEXT_SECONDARY
            };
            let tr_label = i18n::tr(lang, &item.label);
            self.draw_text_clipped(
                x + 20,
                ry + 11,
                right_pad_x - right_reserve + 8,
                if selected {
                    FontKind::UiBold
                } else {
                    FontKind::UiMedium
                },
                14,
                tr_label.as_ref(),
                scale_alpha(fg, alpha_mul),
                false,
            );

            match &item.right {
                ItemRight::None => {}
                ItemRight::Submenu => {
                    let chev_col = if selected {
                        vg.accent
                    } else {
                        theme::TEXT_MUTED
                    };
                    self.draw_text_right(
                        right_pad_x - 2,
                        ry + 8,
                        right_pad_x - 24,
                        FontKind::UiBold,
                        18,
                        "›",
                        scale_alpha(chev_col, alpha_mul),
                    );
                }
                ItemRight::SubmenuBadge(tag, ok) => {
                    let ttag = i18n::tr(lang, tag);
                    let tag_w =
                        (self.measure_width(FontKind::MonoBold, 11, ttag.as_ref()) + 16).max(44);
                    let px = right_pad_x - 18 - tag_w;
                    let py = ry + 10;
                    let ph = 20;
                    let (bg, border, txt_col) = if *ok {
                        (
                            Rgba::new(16, 185, 129, 34),
                            Rgba::new(16, 185, 129, 130),
                            theme::SEMANTIC_SUCCESS,
                        )
                    } else {
                        (
                            theme::SURFACE_CARD,
                            theme::BORDER_MEDIUM,
                            theme::TEXT_MUTED,
                        )
                    };
                    {
                        let mut c = CanvasBuf::new(&mut self.pixels, CANVAS_W, CANVAS_H);
                        c.fill_rounded_rect(px, py, tag_w, ph, 10, scale_alpha(bg, alpha_mul));
                        c.stroke_rounded_rect(
                            px,
                            py,
                            tag_w,
                            ph,
                            10,
                            scale_alpha(border, alpha_mul),
                        );
                    }
                    let tw = self.measure_width(FontKind::MonoBold, 11, ttag.as_ref());
                    self.draw_text_clipped(
                        px + ((tag_w - tw) / 2).max(4),
                        py + 3,
                        px + tag_w - 4,
                        FontKind::MonoBold,
                        11,
                        ttag.as_ref(),
                        scale_alpha(txt_col, alpha_mul),
                        false,
                    );
                    self.draw_text_right(
                        right_pad_x - 2,
                        ry + 8,
                        right_pad_x - 20,
                        FontKind::UiBold,
                        18,
                        "›",
                        scale_alpha(
                            if selected {
                                vg.accent
                            } else {
                                theme::TEXT_MUTED
                            },
                            alpha_mul,
                        ),
                    );
                }
                ItemRight::Toggle(on) => {
                    let t = if slot < MAX_VISIBLE_ROWS {
                        self.anim.toggle_t[slot]
                    } else if *on {
                        1.0
                    } else {
                        0.0
                    };
                    let sw_w = 40;
                    let sw_h = 20;
                    let sx = right_pad_x - sw_w - 2;
                    let sy = ry + (row_h - sw_h) / 2;
                    let mut c = CanvasBuf::new(&mut self.pixels, CANVAS_W, CANVAS_H);
                    c.draw_toggle_switch(sx, sy, sw_w, sw_h, t, vg.toggle_on, alpha_mul);
                }
                ItemRight::Slider { text, fraction } => {
                    let frac = if slot < MAX_VISIBLE_ROWS {
                        self.anim.slider_t[slot]
                    } else {
                        *fraction
                    };
                    let track_x1 = right_pad_x - SLIDER_VAL_RESERVE - 10;
                    let track_x0 = track_x1 - SLIDER_TRACK_W;
                    {
                        let mut c = CanvasBuf::new(&mut self.pixels, CANVAS_W, CANVAS_H);
                        c.draw_slider_track(
                            track_x0,
                            ry + row_h / 2,
                            SLIDER_TRACK_W,
                            frac,
                            vg.grad_left,
                            vg.grad_mid,
                            vg.grad_right,
                            selected,
                            alpha_mul,
                        );
                    }
                    let tval = i18n::tr(lang, text);
                    let formatted = format!("‹ {} ›", tval);
                    let val_col = if selected {
                        vg.accent
                    } else {
                        theme::TEXT_SECONDARY
                    };
                    self.draw_text_right(
                        right_pad_x - 2,
                        ry + 12,
                        track_x1 + 4,
                        FontKind::MonoBold,
                        12,
                        &formatted,
                        scale_alpha(val_col, alpha_mul),
                    );
                }
                ItemRight::Segmented { text, index, count } => {
                    let tval = i18n::tr(lang, text);
                    let formatted = format!("‹  {}  ›", tval);
                    let val_col = if selected {
                        vg.accent
                    } else {
                        theme::TEXT_PRIMARY
                    };
                    self.draw_text_right(
                        right_pad_x - 2,
                        ry + 6,
                        right_pad_x - right_reserve + 14,
                        FontKind::UiBold,
                        14,
                        &formatted,
                        scale_alpha(val_col, alpha_mul),
                    );
                    let mut c = CanvasBuf::new(&mut self.pixels, CANVAS_W, CANVAS_H);
                    c.draw_step_dots(
                        right_pad_x - 6,
                        ry + 31,
                        *index,
                        *count,
                        vg.accent,
                        alpha_mul,
                    );
                }
                ItemRight::Value(val) => {
                    let tval = i18n::tr(lang, val);
                    let formatted = if item.action.is_non_stepper_button() {
                        tval.into_owned()
                    } else {
                        format!("‹  {}  ›", tval)
                    };
                    let val_col = if selected {
                        vg.accent
                    } else {
                        theme::TEXT_PRIMARY
                    };
                    self.draw_text_right(
                        right_pad_x - 2,
                        ry + 11,
                        right_pad_x - right_reserve + 14,
                        FontKind::UiBold,
                        14,
                        &formatted,
                        scale_alpha(val_col, alpha_mul),
                    );
                }
                ItemRight::StatusOk(val, ok) => {
                    let tval = i18n::tr(lang, val);
                    let col = if *ok {
                        theme::SEMANTIC_SUCCESS
                    } else {
                        theme::SEMANTIC_WARNING
                    };
                    let pill_w =
                        (self.measure_width(FontKind::MonoBold, 11, tval.as_ref()) + 22).min(238);
                    let px = right_pad_x - pill_w - 2;
                    let py = ry + 10;
                    {
                        let mut c = CanvasBuf::new(&mut self.pixels, CANVAS_W, CANVAS_H);
                        c.fill_rounded_rect(
                            px,
                            py,
                            pill_w,
                            20,
                            10,
                            scale_alpha(with_alpha(col, 28), alpha_mul),
                        );
                        c.stroke_rounded_rect(
                            px,
                            py,
                            pill_w,
                            20,
                            10,
                            scale_alpha(with_alpha(col, 95), alpha_mul),
                        );
                        c.fill_circle_aa(
                            (px + 9) as f32,
                            (py + 10) as f32,
                            2.6,
                            scale_alpha(col, alpha_mul),
                        );
                    }
                    self.draw_text_clipped(
                        px + 16,
                        py + 3,
                        px + pill_w - 4,
                        FontKind::MonoBold,
                        11,
                        tval.as_ref(),
                        scale_alpha(col, alpha_mul),
                        false,
                    );
                }
            }
        }

        // Slim rounded scrollbar
        if has_scroll {
            let total = state.items.len();
            let track_x = x + w - 9;
            let track_y = body_y + 8;
            let track_h = (body_h - 16).max(24);
            let thumb_h = ((MAX_VISIBLE_ROWS as f32 / total as f32) * track_h as f32)
                .round()
                .clamp(24.0, track_h as f32) as i32;
            let max_start = (total - MAX_VISIBLE_ROWS).max(1) as f32;
            let thumb_y = track_y
                + ((start as f32 / max_start) * (track_h - thumb_h) as f32).round() as i32;
            let mut c = CanvasBuf::new(&mut self.pixels, CANVAS_W, CANVAS_H);
            c.fill_rounded_rect(
                track_x,
                track_y,
                3,
                track_h,
                2,
                scale_alpha(Rgba::new(255, 255, 255, 20), alpha_mul),
            );
            c.fill_rounded_rect(
                track_x,
                thumb_y,
                3,
                thumb_h,
                2,
                scale_alpha(vg.accent, alpha_mul),
            );
        }

        // 6. Minimalist Frosted Footer Bar with Miniature Keycap Badges
        let open_k = crate::config::vk_display_name(state.cfg.open_vk);
        let tr_k = crate::config::vk_display_name(state.cfg.trainer_vk);
        let wp_k = crate::config::vk_display_name(state.cfg.waypoint_vk);
        let has_tabs = state.has_subtabs();
        let hints: [(&str, &str); 4] = if state.cfg.mod_menu_only {
            match lang {
                Language::Turkish if has_tabs => [
                    (tr_k, "Trainer"),
                    ("←→ Q/E", "Sekme"),
                    ("↑↓", "Gez"),
                    ("RMB", "Geri"),
                ],
                Language::Turkish => [
                    (tr_k, "Trainer"),
                    (if wp_k == "Off" { "Enter" } else { wp_k }, if wp_k == "Off" { "Seç" } else { "WP" }),
                    ("↑↓", "Gez"),
                    ("RMB", "Geri"),
                ],
                Language::Chinese if has_tabs => [
                    (tr_k, "修改器"),
                    ("←→ Q/E", "标签"),
                    ("↑↓", "导航"),
                    ("右键", "返回"),
                ],
                Language::Chinese => [
                    (tr_k, "修改器"),
                    (if wp_k == "Off" { "Enter" } else { wp_k }, if wp_k == "Off" { "选择" } else { "传送" }),
                    ("↑↓", "导航"),
                    ("右键", "返回"),
                ],
                Language::English if has_tabs => [
                    (tr_k, "Trainer"),
                    ("←→ Q/E", "Tabs"),
                    ("↑↓", "Nav"),
                    ("RMB", "Back"),
                ],
                Language::English => [
                    (tr_k, "Trainer"),
                    (if wp_k == "Off" { "Enter" } else { wp_k }, if wp_k == "Off" { "Select" } else { "WP" }),
                    ("↑↓", "Nav"),
                    ("RMB", "Back"),
                ],
            }
        } else {
            match lang {
                Language::Turkish if has_tabs => [
                    (open_k, "Boost"),
                    ("←→ Q/E", "Sekme"),
                    ("Tab", "Geçiş"),
                    ("RMB", "Geri"),
                ],
                Language::Turkish => [
                    (open_k, "Boost"),
                    (tr_k, "Trainer"),
                    ("Tab", "Geçiş"),
                    ("RMB", "Geri"),
                ],
                Language::Chinese if has_tabs => [
                    (open_k, "加速"),
                    ("←→ Q/E", "标签"),
                    ("Tab", "切换"),
                    ("右键", "返回"),
                ],
                Language::Chinese => [
                    (open_k, "加速"),
                    (tr_k, "修改器"),
                    ("Tab", "切换"),
                    ("右键", "返回"),
                ],
                Language::English if has_tabs => [
                    (open_k, "Boost"),
                    ("←→ Q/E", "Tabs"),
                    ("Tab", "Switch"),
                    ("RMB", "Back"),
                ],
                Language::English => [
                    (open_k, "Boost"),
                    (tr_k, "Trainer"),
                    ("Tab", "Switch"),
                    ("RMB", "Back"),
                ],
            }
        };
        let mut cursor_x = x + 16;
        for (key_txt, desc_txt) in hints {
            let kw = self.measure_width(FontKind::MonoBold, 11, key_txt) + 12;
            let dw = self.measure_width(FontKind::UiMedium, 11, desc_txt);
            if cursor_x + kw + dw + 14 > x + w - 12 {
                break;
            }
            {
                let mut c = CanvasBuf::new(&mut self.pixels, CANVAS_W, CANVAS_H);
                c.fill_rounded_rect(
                    cursor_x,
                    foot_y + 7,
                    kw,
                    18,
                    5,
                    scale_alpha(theme::SURFACE_KEYCAP, alpha_mul),
                );
                c.stroke_rounded_rect(
                    cursor_x,
                    foot_y + 7,
                    kw,
                    18,
                    5,
                    scale_alpha(theme::BORDER_MEDIUM, alpha_mul),
                );
            }
            self.draw_text_clipped(
                cursor_x + 6,
                foot_y + 9,
                cursor_x + kw - 3,
                FontKind::MonoBold,
                11,
                key_txt,
                scale_alpha(theme::TEXT_PRIMARY, alpha_mul),
                false,
            );
            self.draw_text_clipped(
                cursor_x + kw + 5,
                foot_y + 9,
                x + w - 12,
                FontKind::UiMedium,
                11,
                desc_txt,
                scale_alpha(theme::TEXT_MUTED, alpha_mul),
                false,
            );
            cursor_x += kw + dw + 18;
        }
        let credit = format!("by {}", crate::updater::CREATOR_NAME);
        let cred_w = self.measure_width(FontKind::UiMedium, 11, &credit);
        if cursor_x + 8 < x + w - cred_w - 14 {
            self.draw_text_clipped(
                x + w - cred_w - 14,
                foot_y + 9,
                x + w - 10,
                FontKind::UiMedium,
                11,
                &credit,
                scale_alpha(theme::TEXT_MUTED, alpha_mul * 0.88),
                false,
            );
        }

        // Crisp 1px outer glass border
        {
            let mut c = CanvasBuf::new(&mut self.pixels, CANVAS_W, CANVAS_H);
            c.stroke_rounded_rect(
                x,
                y,
                w,
                total_h,
                theme::RADIUS_PANEL,
                scale_alpha(theme::BORDER_MEDIUM, alpha_mul),
            );
        }

        dirty.include(x - 10, y - 6, x + w + 10, foot_y + foot_h + 12);
    }

    fn draw_inspector_card(
        &mut self,
        state: &BoostMenuState,
        vg: &ViceGlassTheme,
        alpha_mul: f32,
        slide_y: i32,
        dirty: &mut DirtyRect,
    ) {
        let Some(item) = state.selected_item() else {
            return;
        };
        let lang = state.cfg.language;
        let x = INFO_X;
        let y = MENU_Y + slide_y;
        let w = INFO_W;
        let max_text_x = x + w - 16;
        let content_alpha = alpha_mul * self.anim.inspector_fade.cur.clamp(0.25, 1.0);

        let tr_impact = i18n::tr(lang, item.impact);
        let is_advisory = is_advisory_impact(item.impact);
        let impact_lines = if tr_impact.is_empty() {
            Vec::new()
        } else {
            wrap_text(tr_impact.as_ref(), if is_advisory { 42 } else { 46 })
        };
        let impact_box_h = if impact_lines.is_empty() {
            0
        } else {
            14 + (impact_lines.len().min(2) as i32) * 18
        };

        #[derive(Clone, Copy, PartialEq, Eq)]
        enum PreviewKind {
            Vehicle,
            Weapon,
            Animal,
        }
        let is_trainer = state.submenu.is_trainer();
        let (catalog_preview, preview_kind) = if let Some(h64) = state.selected_vehicle_hash() {
            (
                Some(crate::veh_preview::get_cached(h64)),
                PreviewKind::Vehicle,
            )
        } else if let Some(h32) = state.selected_weapon_hash() {
            (
                Some(crate::veh_preview::get_cached_weapon(h32)),
                PreviewKind::Weapon,
            )
        } else if let Some(h64) = state.selected_animal_hash() {
            (
                Some(crate::veh_preview::get_cached_animal(h64)),
                PreviewKind::Animal,
            )
        } else {
            (None, PreviewKind::Vehicle)
        };
        let wardrobe_card = if catalog_preview.is_none() {
            state.selected_wardrobe_card()
        } else {
            None
        };
        let customize_card = if catalog_preview.is_none() && wardrobe_card.is_none() {
            state.selected_customize_card()
        } else {
            None
        };
        let customize_thumb = customize_card
            .as_ref()
            .filter(|cc| cc.model_hash64 != 0)
            .map(|cc| crate::veh_preview::get_cached(cc.model_hash64));
        let customize_thumb_h = match &customize_thumb {
            Some(crate::veh_preview::PreviewLookup::Ready(t)) => t.h as i32,
            Some(crate::veh_preview::PreviewLookup::Loading) => crate::veh_preview::THUMB_H as i32,
            _ => 0,
        };
        let (preview_box_h, preview_gap) = match &catalog_preview {
            Some(crate::veh_preview::PreviewLookup::Ready(t)) => (t.h as i32, 12),
            Some(crate::veh_preview::PreviewLookup::Loading) => {
                (crate::veh_preview::THUMB_H as i32, 12)
            }
            Some(crate::veh_preview::PreviewLookup::Unavailable) => (38, 10),
            None => {
                if wardrobe_card.is_some() {
                    (116, 12)
                } else if customize_card.is_some() {
                    let h = if customize_thumb_h > 0 {
                        customize_thumb_h + 8 + 116
                    } else {
                        116
                    };
                    (h, 12)
                } else {
                    (0, 0)
                }
            }
        };
        let tr_detail = i18n::tr(lang, &item.detail);
        let detail_lines = wrap_text(tr_detail.as_ref(), 48);
        let detail_h = (detail_lines.len().min(4) as i32) * 20;
        let strip_h = 56;
        let h = (84 + preview_box_h + preview_gap + impact_box_h + detail_h + strip_h + 24)
            .max(220);

        {
            let mut c = CanvasBuf::new(&mut self.pixels, CANVAS_W, CANVAS_H);
            c.draw_soft_shadow(
                x,
                y,
                w,
                h,
                theme::RADIUS_PANEL,
                (112.0 * alpha_mul) as u8,
            );
            c.fill_rounded_rect(
                x,
                y,
                w,
                h,
                theme::RADIUS_PANEL,
                scale_alpha(vg.glass_bg, alpha_mul),
            );
            c.draw_top_accent_line(
                x,
                y,
                w,
                2,
                10,
                scale_alpha(vg.grad_left, alpha_mul),
                scale_alpha(vg.grad_mid, alpha_mul),
                scale_alpha(vg.grad_right, alpha_mul),
            );
            c.stroke_rounded_rect(
                x,
                y,
                w,
                h,
                theme::RADIUS_PANEL,
                scale_alpha(theme::BORDER_MEDIUM, alpha_mul),
            );
        }

        // Top row: Pulsing green LIVE indicator + Mode pill + optional 2D render metadata
        let badge_col = match item.mode {
            ApplyMode::LiveInstant => theme::SEMANTIC_SUCCESS,
            ApplyMode::PreDeviceAuto => vg.accent,
            ApplyMode::SyncSettings => theme::SEMANTIC_WARNING,
            ApplyMode::Action => theme::ACCENT_VIOLET,
            ApplyMode::Info => theme::TEXT_MUTED,
        };
        let badge_txt = i18n::apply_mode_badge(item.mode, lang);
        let badge_w = (self.measure_width(FontKind::MonoBold, 11, badge_txt) + 26).min(w - 32);
        let pulse = if item.mode == ApplyMode::LiveInstant {
            self.anim.live_pulse()
        } else {
            1.0
        };
        {
            let mut c = CanvasBuf::new(&mut self.pixels, CANVAS_W, CANVAS_H);
            c.fill_rounded_rect(
                x + 16,
                y + 14,
                badge_w,
                22,
                11,
                scale_alpha(with_alpha(badge_col, 26), content_alpha),
            );
            c.stroke_rounded_rect(
                x + 16,
                y + 14,
                badge_w,
                22,
                11,
                scale_alpha(with_alpha(badge_col, 115), content_alpha),
            );
            // Pulsing halo around LIVE dot
            if item.mode == ApplyMode::LiveInstant {
                c.fill_circle_aa(
                    (x + 26) as f32,
                    (y + 25) as f32,
                    5.2,
                    scale_alpha(with_alpha(badge_col, (75.0 * pulse) as u8), content_alpha),
                );
            }
            c.fill_circle_aa(
                (x + 26) as f32,
                (y + 25) as f32,
                2.8,
                scale_alpha(badge_col, content_alpha * pulse),
            );
        }
        self.draw_text_clipped(
            x + 34,
            y + 18,
            x + 16 + badge_w - 4,
            FontKind::MonoBold,
            11,
            badge_txt,
            scale_alpha(badge_col, content_alpha),
            false,
        );

        if let Some(crate::veh_preview::PreviewLookup::Ready(ref thumb)) = catalog_preview {
            let meta_tag = format!("{}×{} {}", thumb.src_w, thumb.src_h, thumb.fmt_tag);
            self.draw_text_right(
                max_text_x,
                y + 18,
                x + 16 + badge_w + 8,
                FontKind::MonoBold,
                11,
                &meta_tag,
                scale_alpha(vg.accent, content_alpha),
            );
        } else if let Some(crate::veh_preview::PreviewLookup::Ready(ref thumb)) = customize_thumb {
            let meta_tag = format!("{}×{} {}", thumb.src_w, thumb.src_h, thumb.fmt_tag);
            self.draw_text_right(
                max_text_x,
                y + 18,
                x + 16 + badge_w + 8,
                FontKind::MonoBold,
                11,
                &meta_tag,
                scale_alpha(vg.accent, content_alpha),
            );
        }

        // Feature Title
        let tr_card_label = i18n::tr(lang, &item.label);
        self.draw_text_clipped(
            x + 16,
            y + 44,
            max_text_x,
            FontKind::Banner,
            17,
            tr_card_label.as_ref(),
            scale_alpha(theme::TEXT_PRIMARY, content_alpha),
            false,
        );

        // Optional Live 2D Preview Card (Vehicle Showroom / Weapon Armory / Wildlife Compendium)
        let mut cy = y + 72;
        if let Some(lookup) = catalog_preview {
            let pw = (w - 32).min(crate::veh_preview::THUMB_W as i32);
            match lookup {
                crate::veh_preview::PreviewLookup::Ready(thumb) => {
                    self.blit_premul_image_alpha(
                        x + 16,
                        cy,
                        thumb.w,
                        thumb.h,
                        &thumb.pixels,
                        content_alpha,
                    );
                    {
                        let mut c = CanvasBuf::new(&mut self.pixels, CANVAS_W, CANVAS_H);
                        c.fill_rect(
                            x + 17,
                            cy + thumb.h as i32 - 22,
                            pw - 2,
                            21,
                            scale_alpha(Rgba::new(7, 9, 14, 178), content_alpha),
                        );
                        c.stroke_rounded_rect(
                            x + 16,
                            cy,
                            pw,
                            thumb.h as i32,
                            theme::RADIUS_CONTROL,
                            scale_alpha(with_alpha(vg.accent, 140), content_alpha),
                        );
                    }
                    let src_badge = i18n::tr(
                        lang,
                        match preview_kind {
                            PreviewKind::Weapon => "GAME RESOURCE  •  TTDB_UI ARMORY",
                            PreviewKind::Animal => "GAME RESOURCE  •  TTDB_UI WILDLIFE",
                            PreviewKind::Vehicle => "GAME RESOURCE  •  TTDB_UI SHOWROOM",
                        },
                    );
                    self.draw_text_clipped(
                        x + 24,
                        cy + thumb.h as i32 - 18,
                        x + 16 + pw - 8,
                        FontKind::MonoBold,
                        11,
                        src_badge.as_ref(),
                        scale_alpha(theme::TEXT_PRIMARY, content_alpha),
                        false,
                    );
                    cy += thumb.h as i32 + preview_gap;
                }
                crate::veh_preview::PreviewLookup::Loading => {
                    let ph = crate::veh_preview::THUMB_H as i32;
                    {
                        let mut c = CanvasBuf::new(&mut self.pixels, CANVAS_W, CANVAS_H);
                        c.fill_rounded_rect(
                            x + 16,
                            cy,
                            pw,
                            ph,
                            theme::RADIUS_CARD,
                            scale_alpha(theme::SURFACE_CARD, content_alpha),
                        );
                        c.stroke_rounded_rect(
                            x + 16,
                            cy,
                            pw,
                            ph,
                            theme::RADIUS_CARD,
                            scale_alpha(with_alpha(vg.accent, 96), content_alpha),
                        );
                    }
                    let msg = i18n::tr(lang, "LOADING FROM TTDB_UI.TTPF...");
                    let mw = self.measure_width(FontKind::MonoBold, 11, msg.as_ref());
                    self.draw_text_clipped(
                        x + 16 + ((pw - mw) / 2).max(8),
                        cy + (ph / 2) - 7,
                        x + 16 + pw - 8,
                        FontKind::MonoBold,
                        11,
                        msg.as_ref(),
                        scale_alpha(vg.accent, content_alpha),
                        false,
                    );
                    cy += ph + preview_gap;
                }
                crate::veh_preview::PreviewLookup::Unavailable => {
                    let ph = 38;
                    {
                        let mut c = CanvasBuf::new(&mut self.pixels, CANVAS_W, CANVAS_H);
                        c.fill_rounded_rect(
                            x + 16,
                            cy,
                            pw,
                            ph,
                            theme::RADIUS_CONTROL,
                            scale_alpha(theme::SURFACE_CARD, content_alpha),
                        );
                        c.stroke_rounded_rect(
                            x + 16,
                            cy,
                            pw,
                            ph,
                            theme::RADIUS_CONTROL,
                            scale_alpha(theme::BORDER_MEDIUM, content_alpha),
                        );
                    }
                    let msg = i18n::tr(
                        lang,
                        match preview_kind {
                            PreviewKind::Weapon => "NO 2D ARMORY CARD IN TTDB_UI",
                            PreviewKind::Animal => "NO 2D WILDLIFE CARD IN TTDB_UI",
                            PreviewKind::Vehicle => "NO 2D CARD  •  USE 3D WORLD GHOST PREVIEW",
                        },
                    );
                    let mw = self.measure_width(FontKind::MonoBold, 11, msg.as_ref());
                    self.draw_text_clipped(
                        x + 16 + ((pw - mw) / 2).max(6),
                        cy + 12,
                        x + 16 + pw - 6,
                        FontKind::MonoBold,
                        11,
                        msg.as_ref(),
                        scale_alpha(theme::TEXT_MUTED, content_alpha),
                        false,
                    );
                    cy += ph + preview_gap;
                }
            }
        } else if let Some(ref wc) = wardrobe_card {
            // M0 v1.6.2 Vice Glass Wardrobe Studio Preview Card (Fabric/Color Swatch + Vector Garment
            // Emblem + Character Rig Fit Pill + Live 3D On-Ped Hover Try-On Status!)
            let pw = w - 32;
            let ph = 116;
            let sx = x + 16;
            let sy = cy;
            let sw = 92;
            let sh = 92;
            let sw_x = sx + 10;
            let sw_y = sy + 12;
            let p_col = Rgba::new(wc.swatch_primary[0], wc.swatch_primary[1], wc.swatch_primary[2], 255);
            let s_col = Rgba::new(
                wc.swatch_secondary[0],
                wc.swatch_secondary[1],
                wc.swatch_secondary[2],
                255,
            );
            let rig_col = if wc.rig_fit_ok {
                theme::SEMANTIC_SUCCESS
            } else {
                theme::SEMANTIC_WARNING
            };
            let live_col = match wc.live_preview_state {
                2 => theme::SEMANTIC_SUCCESS,
                1 => vg.accent,
                _ => theme::TEXT_MUTED,
            };
            let live_pulse = if wc.live_preview_state == 2 {
                self.anim.live_pulse()
            } else {
                1.0
            };

            {
                let mut c = CanvasBuf::new(&mut self.pixels, CANVAS_W, CANVAS_H);
                // Card container
                c.fill_rounded_rect(
                    sx,
                    sy,
                    pw,
                    ph,
                    theme::RADIUS_CARD,
                    scale_alpha(theme::SURFACE_CARD, content_alpha),
                );
                c.stroke_rounded_rect(
                    sx,
                    sy,
                    pw,
                    ph,
                    theme::RADIUS_CARD,
                    scale_alpha(with_alpha(rig_col, 128), content_alpha),
                );
                // Left Fabric / Color Swatch Tile
                c.fill_rounded_rect(
                    sw_x,
                    sw_y,
                    sw,
                    sh,
                    10,
                    scale_alpha(p_col, content_alpha),
                );
                // Lower half shade / secondary pattern band
                c.fill_rect(
                    sw_x + 2,
                    sw_y + sh / 2,
                    sw - 4,
                    sh / 2 - 2,
                    scale_alpha(with_alpha(s_col, 145), content_alpha),
                );
                if matches!(wc.pattern_tag, "STRIPED" | "PLAID" | "CAMO" | "NEON") {
                    for k in 0..4 {
                        c.fill_rect(
                            sw_x + 8 + k * 20,
                            sw_y + 6,
                            6,
                            sh - 12,
                            scale_alpha(with_alpha(s_col, 110), content_alpha),
                        );
                    }
                }
                // Subtle glossy top rim + dark contrast scrim behind garment silhouette
                c.fill_rect(
                    sw_x + 4,
                    sw_y + 3,
                    sw - 8,
                    2,
                    scale_alpha(Rgba::new(255, 255, 255, 110), content_alpha),
                );
                c.fill_rounded_rect(
                    sw_x + 14,
                    sw_y + 14,
                    sw - 28,
                    sh - 34,
                    8,
                    scale_alpha(Rgba::new(8, 10, 16, 152), content_alpha),
                );
                // Crisp vector garment silhouette centered inside swatch tile
                let ex = sw_x + sw / 2;
                let ey = sw_y + 40;
                let ic = scale_alpha(Rgba::new(244, 248, 255, 238), content_alpha);
                match wc.emblem {
                    crate::trainer_ui::WardrobeEmblem::Hat => {
                        c.fill_rounded_rect(ex - 16, ey - 10, 32, 16, 7, ic);
                        c.fill_rounded_rect(ex - 24, ey + 4, 48, 6, 3, ic);
                    }
                    crate::trainer_ui::WardrobeEmblem::Shades => {
                        c.fill_rounded_rect(ex - 22, ey - 6, 18, 13, 4, ic);
                        c.fill_rounded_rect(ex + 4, ey - 6, 18, 13, 4, ic);
                        c.fill_rect(ex - 4, ey - 2, 8, 3, ic);
                    }
                    crate::trainer_ui::WardrobeEmblem::Mask => {
                        c.fill_rounded_rect(ex - 16, ey - 12, 32, 24, 9, ic);
                        let eye = scale_alpha(Rgba::new(10, 12, 18, 230), content_alpha);
                        c.fill_rounded_rect(ex - 10, ey - 5, 7, 4, 2, eye);
                        c.fill_rounded_rect(ex + 3, ey - 5, 7, 4, 2, eye);
                    }
                    crate::trainer_ui::WardrobeEmblem::Top
                    | crate::trainer_ui::WardrobeEmblem::Jacket
                    | crate::trainer_ui::WardrobeEmblem::Outfit => {
                        c.fill_rounded_rect(ex - 22, ey - 12, 44, 10, 3, ic);
                        c.fill_rounded_rect(ex - 13, ey - 12, 26, 28, 4, ic);
                    }
                    crate::trainer_ui::WardrobeEmblem::Dress => {
                        c.fill_rounded_rect(ex - 10, ey - 13, 20, 12, 3, ic);
                        c.fill_rounded_rect(ex - 17, ey - 2, 34, 18, 5, ic);
                    }
                    crate::trainer_ui::WardrobeEmblem::Bottom => {
                        c.fill_rounded_rect(ex - 14, ey - 12, 28, 9, 2, ic);
                        c.fill_rounded_rect(ex - 14, ey - 4, 12, 20, 3, ic);
                        c.fill_rounded_rect(ex + 2, ey - 4, 12, 20, 3, ic);
                    }
                    crate::trainer_ui::WardrobeEmblem::Footwear => {
                        c.fill_rounded_rect(ex - 14, ey - 10, 13, 18, 3, ic);
                        c.fill_rounded_rect(ex - 14, ey + 3, 30, 10, 4, ic);
                    }
                    crate::trainer_ui::WardrobeEmblem::Bag => {
                        c.fill_rounded_rect(ex - 15, ey - 7, 30, 22, 5, ic);
                        c.stroke_rounded_rect(ex - 8, ey - 14, 16, 9, 4, ic);
                    }
                    crate::trainer_ui::WardrobeEmblem::Watch => {
                        c.fill_rounded_rect(ex - 5, ey - 16, 10, 32, 3, ic);
                        c.fill_circle_aa(ex as f32, ey as f32, 9.5, ic);
                    }
                    crate::trainer_ui::WardrobeEmblem::Gloves => {
                        c.fill_rounded_rect(ex - 11, ey - 6, 22, 18, 5, ic);
                        c.fill_rounded_rect(ex - 10, ey - 14, 5, 10, 2, ic);
                        c.fill_rounded_rect(ex - 2, ey - 15, 5, 11, 2, ic);
                        c.fill_rounded_rect(ex + 5, ey - 13, 5, 10, 2, ic);
                    }
                    crate::trainer_ui::WardrobeEmblem::Underwear => {
                        c.fill_circle_aa((ex - 9) as f32, ey as f32, 7.5, ic);
                        c.fill_circle_aa((ex + 9) as f32, ey as f32, 7.5, ic);
                        c.fill_rect(ex - 14, ey + 3, 28, 3, ic);
                    }
                    crate::trainer_ui::WardrobeEmblem::Hair
                    | crate::trainer_ui::WardrobeEmblem::Beard => {
                        c.fill_circle_aa(ex as f32, (ey - 3) as f32, 12.0, ic);
                        c.fill_rounded_rect(ex - 12, ey, 24, 12, 5, ic);
                    }
                    crate::trainer_ui::WardrobeEmblem::Tattoo => {
                        c.fill_circle_aa(ex as f32, ey as f32, 12.0, scale_alpha(s_col, content_alpha));
                        c.fill_circle_aa(ex as f32, ey as f32, 6.0, scale_alpha(Rgba::new(10, 14, 22, 235), content_alpha));
                        c.fill_circle_aa(ex as f32, ey as f32, 2.5, ic);
                    }
                }
                // Pattern micro-tag bar along bottom of swatch tile
                c.fill_rect(
                    sw_x + 1,
                    sw_y + sh - 18,
                    sw - 2,
                    17,
                    scale_alpha(Rgba::new(7, 9, 14, 195), content_alpha),
                );
                c.stroke_rounded_rect(
                    sw_x,
                    sw_y,
                    sw,
                    sh,
                    10,
                    scale_alpha(with_alpha(vg.accent, 145), content_alpha),
                );
                // Live 3D Try-On status dot on right info pane
                let info_x = sw_x + sw + 12;
                c.fill_rounded_rect(
                    info_x,
                    sy + 36,
                    pw - (info_x - sx) - 10,
                    22,
                    6,
                    scale_alpha(with_alpha(rig_col, 26), content_alpha),
                );
                c.stroke_rounded_rect(
                    info_x,
                    sy + 36,
                    pw - (info_x - sx) - 10,
                    22,
                    6,
                    scale_alpha(with_alpha(rig_col, 118), content_alpha),
                );
                c.fill_circle_aa(
                    (info_x + 8) as f32,
                    (sy + 73) as f32,
                    3.5,
                    scale_alpha(live_col, content_alpha * live_pulse),
                );
            }

            // Pattern micro-tag centered on swatch bottom
            let pat_w = self.measure_width(FontKind::MonoBold, 10, wc.pattern_tag);
            self.draw_text_clipped(
                sw_x + ((sw - pat_w) / 2).max(4),
                sw_y + sh - 15,
                sw_x + sw - 4,
                FontKind::MonoBold,
                10,
                wc.pattern_tag,
                scale_alpha(theme::TEXT_PRIMARY, content_alpha),
                false,
            );

            // Right-side metadata column inside preview card
            let info_x = sw_x + sw + 12;
            let info_max_x = sx + pw - 10;
            self.draw_text_clipped(
                info_x,
                sy + 14,
                info_max_x,
                FontKind::MonoBold,
                11,
                &wc.dept_label,
                scale_alpha(vg.accent, content_alpha),
                false,
            );
            self.draw_text_clipped(
                info_x + 8,
                sy + 41,
                info_max_x - 4,
                FontKind::MonoBold,
                11,
                &wc.rig_badge,
                scale_alpha(rig_col, content_alpha),
                false,
            );
            let live_txt = match wc.live_preview_state {
                2 => i18n::tr(lang, "LIVE 3D PREVIEW ACTIVE ON PED"),
                1 => i18n::tr(lang, "LIVE 3D TRY-ON READY (HOVER)"),
                _ => i18n::tr(lang, "LIVE 3D TRY-ON OFF (ENTER TO EQUIP)"),
            };
            self.draw_text_clipped(
                info_x + 17,
                sy + 66,
                info_max_x,
                FontKind::MonoBold,
                11,
                live_txt.as_ref(),
                scale_alpha(live_col, content_alpha),
                false,
            );
            let ctrl_txt = i18n::tr(lang, wc.controls_hint);
            self.draw_text_clipped(
                info_x,
                sy + 91,
                info_max_x,
                FontKind::MonoBold,
                10,
                ctrl_txt.as_ref(),
                scale_alpha(theme::TEXT_SECONDARY, content_alpha),
                false,
            );

            cy += ph + preview_gap;
        } else if let Some(ref cc) = customize_card {
            self.draw_customize_preview(
                cc,
                customize_thumb.as_ref(),
                x + 16,
                cy,
                w - 32,
                content_alpha,
                vg,
            );
            cy += preview_box_h + preview_gap;
        }

        // Smart Callout Pill (Amber Warning Pill for advisory hints; subtle Cyan pill for impact tips)
        if !impact_lines.is_empty() {
            let (bg, border, txt_col) = if is_advisory {
                (
                    Rgba::new(245, 158, 11, 34),
                    Rgba::new(245, 158, 11, 130),
                    Rgba::new(253, 224, 138, 255),
                )
            } else {
                (
                    with_alpha(vg.accent, 22),
                    with_alpha(vg.accent, 78),
                    theme::TEXT_PRIMARY,
                )
            };
            {
                let mut c = CanvasBuf::new(&mut self.pixels, CANVAS_W, CANVAS_H);
                c.fill_rounded_rect(
                    x + 16,
                    cy,
                    w - 32,
                    impact_box_h,
                    theme::RADIUS_CONTROL,
                    scale_alpha(bg, content_alpha),
                );
                c.stroke_rounded_rect(
                    x + 16,
                    cy,
                    w - 32,
                    impact_box_h,
                    theme::RADIUS_CONTROL,
                    scale_alpha(border, content_alpha),
                );
                if is_advisory {
                    c.draw_warning_icon(
                        x + 30,
                        cy + impact_box_h / 2,
                        scale_alpha(theme::SEMANTIC_WARNING, content_alpha),
                    );
                } else {
                    c.fill_rounded_rect(
                        x + 17,
                        cy + 4,
                        3,
                        (impact_box_h - 8).max(4),
                        2,
                        scale_alpha(vg.accent, content_alpha),
                    );
                }
            }
            let text_x = if is_advisory { x + 44 } else { x + 28 };
            for (i, line) in impact_lines.iter().take(2).enumerate() {
                self.draw_text_clipped(
                    text_x,
                    cy + 7 + (i as i32) * 18,
                    max_text_x - 6,
                    FontKind::UiBold,
                    13,
                    line,
                    scale_alpha(txt_col, content_alpha),
                    false,
                );
            }
            cy += impact_box_h + 10;
        }

        // Clean description text (1.45 line height = 20px)
        for (i, line) in detail_lines.iter().take(4).enumerate() {
            self.draw_text_clipped(
                x + 16,
                cy + (i as i32) * 20,
                max_text_x,
                FontKind::UiRegular,
                13,
                line,
                scale_alpha(theme::TEXT_SECONDARY, content_alpha),
                false,
            );
        }

        // Bottom Live Hardware & Performance Telemetry Strip (#121622 card inside inspector)
        let strip_y = y + h - strip_h - 12;
        {
            let mut c = CanvasBuf::new(&mut self.pixels, CANVAS_W, CANVAS_H);
            c.fill_rounded_rect(
                x + 12,
                strip_y,
                w - 24,
                strip_h,
                theme::RADIUS_CONTROL,
                scale_alpha(theme::SURFACE_CARD, alpha_mul),
            );
            c.stroke_rounded_rect(
                x + 12,
                strip_y,
                w - 24,
                strip_h,
                theme::RADIUS_CONTROL,
                scale_alpha(theme::BORDER_SUBTLE, alpha_mul),
            );
        }

        if is_trainer {
            let tr = m0_trainer_engine::status();
            let (hook_raw, hook_col) = if tr.attached {
                (
                    format!("HOOK LIVE • {} RVAs", tr.rva_count),
                    theme::SEMANTIC_SUCCESS,
                )
            } else if tr.rvas_loaded {
                (
                    format!("STANDBY • {} RVAs", tr.rva_count),
                    vg.accent,
                )
            } else {
                ("RVAS MISSING".to_owned(), theme::SEMANTIC_DANGER)
            };
            let hook_txt = i18n::tr(lang, &hook_raw);
            let cheats_raw = format!("{} ACTIVE", tr.active_cheats);
            let cheats_txt = i18n::tr(lang, &cheats_raw);
            let cw = self.measure_width(FontKind::MonoBold, 11, cheats_txt.as_ref());
            self.draw_text_clipped(
                x + 22,
                strip_y + 9,
                max_text_x - cw - 12,
                FontKind::MonoBold,
                11,
                hook_txt.as_ref(),
                scale_alpha(hook_col, alpha_mul),
                false,
            );
            self.draw_text_right(
                max_text_x - 6,
                strip_y + 9,
                x + 22,
                FontKind::MonoBold,
                11,
                cheats_txt.as_ref(),
                scale_alpha(
                    if tr.active_cheats > 0 {
                        theme::SEMANTIC_SUCCESS
                    } else {
                        theme::TEXT_MUTED
                    },
                    alpha_mul,
                ),
            );
            let line2 = if let Some(xyz) = tr.world.player_xyz {
                let hp_s = tr
                    .health
                    .map(|(cur, max)| {
                        let pct = if max > 1.0 {
                            ((cur / max) * 100.0).clamp(0.0, 999.0)
                        } else {
                            cur
                        };
                        format!("HP {pct:.0}%")
                    })
                    .unwrap_or_else(|| "HP --".into());
                let veh_s = match (lang, tr.world.in_vehicle) {
                    (Language::Turkish, true) => "ARAÇ",
                    (Language::Turkish, false) => "YAYA",
                    (_, true) => "VEH",
                    (_, false) => "FOOT",
                };
                format!(
                    "XYZ {:.0},{:.0},{:.0}  •  {}  •  {}★  •  {}",
                    xyz[0], xyz[1], xyz[2], hp_s, tr.wanted_level, veh_s
                )
            } else if lang == Language::Turkish {
                format!("ATLAS {}  •  [F6] İŞARET  •  [F5] GÜVENLİ", tr.location_count)
            } else {
                format!("ATLAS {}  •  [F6] WAYPOINT  •  [F5] SWAP SAFE", tr.location_count)
            };
            self.draw_text_clipped(
                x + 22,
                strip_y + 30,
                max_text_x - 6,
                FontKind::MonoBold,
                11,
                &line2,
                scale_alpha(theme::TEXT_MUTED, alpha_mul),
                false,
            );
        } else {
            let t = telemetry::latest();
            let hw_line = format!(
                "{} {}G  •  {}T  •  {}G RAM",
                state.hw.short_gpu_name(),
                state.hw.vram_gb_rounded(),
                state.hw.logical_cpus,
                state.hw.total_ram_gb_rounded(),
            );
            let upsc = state.hw.recommended_upscaler().to_ascii_uppercase();
            self.draw_text_clipped(
                x + 22,
                strip_y + 9,
                max_text_x - 56,
                FontKind::MonoBold,
                11,
                &hw_line,
                scale_alpha(theme::TEXT_PRIMARY, alpha_mul),
                false,
            );
            self.draw_text_right(
                max_text_x - 6,
                strip_y + 9,
                x + 22,
                FontKind::MonoBold,
                11,
                &upsc,
                scale_alpha(vg.accent, alpha_mul),
            );
            let ns_live = crate::neural_engine::snapshot();
            let f10_fg = injector::active_framegen_multiplier();
            let disp = resolve_hud_fps(
                t.fps,
                t.frame_ms,
                f10_fg,
                crate::neural_engine::effective_dlss5_fg_mult(state.cfg.dlss5_fg_mult, f10_fg),
                &ns_live,
            );
            let perf_line = match disp.fg_source {
                HudFgSource::ExternalDlss5(m) if disp.headline_fps > 0.5 => format!(
                    "LIVE {:.1} FPS ({}x NS)  •  ~{:.1}b  •  {:.1} ms",
                    disp.headline_fps, m, disp.base_fps, disp.headline_ms
                ),
                _ if t.fps > 0.5 => format!(
                    "LIVE {:.1} FPS  •  {:.1} ms  •  1% {:.0}",
                    t.fps, t.frame_ms, t.one_pct_low_fps
                ),
                _ => format!(
                    "{}  •  {}x{} @ {}Hz",
                    state.hw.tuning_tier_label(),
                    state.hw.display_w,
                    state.hw.display_h,
                    state.hw.display_hz
                ),
            };
            self.draw_text_clipped(
                x + 22,
                strip_y + 30,
                max_text_x - 6,
                FontKind::MonoBold,
                11,
                &perf_line,
                scale_alpha(
                    if disp.headline_fps > 0.5 {
                        theme::SEMANTIC_SUCCESS
                    } else {
                        theme::TEXT_MUTED
                    },
                    alpha_mul,
                ),
                false,
            );
        }

        dirty.include(x - 10, y - 6, x + w + 10, y + h + 12);
    }

    fn draw_telemetry_hud(
        &mut self,
        state: &BoostMenuState,
        vg: &ViceGlassTheme,
        dirty: &mut DirtyRect,
    ) -> Option<i32> {
        let t = telemetry::latest();
        let gov = governor::snapshot();
        let ns = crate::neural_engine::snapshot();
        let show_dlss5_row = state.cfg.dlss5_enabled
            || ns.phase != crate::neural_engine::EnginePhase::Off;
        let fg_mult = injector::active_framegen_multiplier();
        let w = 468i32;
        let base_h = if state.cfg.hud_sparkline { 166 } else { 122 };
        let h = if show_dlss5_row { base_h + 18 } else { base_h };
        let margin = 36i32;
        let (x, y) = match state.cfg.hud_corner {
            HudCorner::BottomLeft => (40, CANVAS_H as i32 - h - margin),
            HudCorner::TopRight => (CANVAS_W as i32 - w - 40, 44),
            HudCorner::BottomRight => (CANVAS_W as i32 - w - 40, CANVAS_H as i32 - h - margin),
            HudCorner::TopLeft => {
                if state.open {
                    (40, CANVAS_H as i32 - h - margin)
                } else {
                    (40, 44)
                }
            }
        };
        let max_x = x + w - 14;

        {
            let mut c = CanvasBuf::new(&mut self.pixels, CANVAS_W, CANVAS_H);
            c.draw_soft_shadow(x, y, w, h, theme::RADIUS_PANEL, 100);
            c.fill_rounded_rect(x, y, w, h, theme::RADIUS_PANEL, vg.glass_bg);
            c.draw_top_accent_line(x, y, w, 2, 10, vg.grad_left, vg.grad_mid, vg.grad_right);
            c.stroke_rounded_rect(x, y, w, h, theme::RADIUS_PANEL, theme::BORDER_MEDIUM);
        }

        let disp = resolve_hud_fps(
            t.fps,
            t.frame_ms,
            fg_mult,
            crate::neural_engine::effective_dlss5_fg_mult(state.cfg.dlss5_fg_mult, fg_mult),
            &ns,
        );
        let base_fps = disp.base_fps;
        let fps_col = if base_fps < 1.0 {
            theme::TEXT_MUTED
        } else if base_fps < 15.0 {
            theme::SEMANTIC_DANGER
        } else if base_fps < 20.0 {
            theme::SEMANTIC_WARNING
        } else {
            theme::SEMANTIC_SUCCESS
        };
        let fps_txt = if disp.headline_fps > 0.5 {
            format!("{:5.1} FPS", disp.headline_fps)
        } else {
            "  --.- FPS".into()
        };
        self.draw_text_clipped(
            x + 14,
            y + 10,
            x + 154,
            FontKind::MonoBold,
            22,
            &fps_txt,
            fps_col,
            false,
        );

        let ft_txt = match disp.fg_source {
            HudFgSource::ExternalDlss5(mult) if disp.headline_fps > 0.5 => format!(
                "NS {}xFG ~{:.1}b | {:.1}ms | 1% {:.0}",
                mult, base_fps, disp.headline_ms, t.one_pct_low_fps
            ),
            HudFgSource::LarpF10(mult) if disp.headline_fps > 0.5 => format!(
                "{}xFG ~{:.1}b | {:.1}ms | 1% {:.0}",
                mult, base_fps, disp.headline_ms, t.one_pct_low_fps
            ),
            _ => format!(
                "{:.1}ms  (med {:.1} | 1% {:.0})",
                t.frame_ms, t.median_ms, t.one_pct_low_fps
            ),
        };
        self.draw_text_clipped(
            x + 156,
            y + 15,
            max_x,
            FontKind::MonoBold,
            12,
            &ft_txt,
            theme::TEXT_SECONDARY,
            false,
        );

        let (b_bg, b_fg) = match t.bottleneck.severity {
            BottleneckSeverity::Optimal => (Rgba::new(16, 185, 129, 34), theme::SEMANTIC_SUCCESS),
            BottleneckSeverity::Info => (with_alpha(vg.accent, 28), vg.accent),
            BottleneckSeverity::Warn => (Rgba::new(245, 158, 11, 34), theme::SEMANTIC_WARNING),
            BottleneckSeverity::Critical => (Rgba::new(239, 68, 68, 38), theme::SEMANTIC_DANGER),
        };
        let lang = state.cfg.language;
        let b_badge = i18n::tr(lang, t.bottleneck.badge);
        let badge_w =
            (self.measure_width(FontKind::MonoBold, 11, b_badge.as_ref()) + 16).min(176);
        let bx = x + w - badge_w - 14;
        {
            let mut c = CanvasBuf::new(&mut self.pixels, CANVAS_W, CANVAS_H);
            c.fill_rounded_rect(bx, y + 38, badge_w, 20, 10, b_bg);
            c.stroke_rounded_rect(bx, y + 38, badge_w, 20, 10, with_alpha(b_fg, 110));
        }
        self.draw_text_clipped(
            bx + 8,
            y + 41,
            bx + badge_w - 4,
            FontKind::MonoBold,
            11,
            b_badge.as_ref(),
            b_fg,
            false,
        );

        let restart_req = state.needs_restart();
        let prof_badge = i18n::tr(lang, state.cfg.active_profile.badge());
        let stut = if restart_req {
            let rst = if lang == Language::Turkish {
                "YENİDEN BAŞLAT"
            } else {
                "RESTART"
            };
            format!("[{} • {}]  p95:{:.0}ms", prof_badge, rst, t.p95_ms)
        } else {
            format!(
                "[{}]  p95:{:.0}ms  >50ms:{}",
                prof_badge, t.p95_ms, t.stutters_50ms
            )
        };
        self.draw_text_clipped(
            x + 14,
            y + 41,
            bx - 8,
            FontKind::MonoBold,
            11,
            &stut,
            if restart_req {
                theme::SEMANTIC_WARNING
            } else {
                theme::TEXT_MUTED
            },
            false,
        );

        let mut cursor_y = y + 64;
        if state.cfg.hud_sparkline {
            let gx = x + 14;
            let gw = w - 28;
            let gh = 36;
            {
                let mut c = CanvasBuf::new(&mut self.pixels, CANVAS_W, CANVAS_H);
                c.fill_rounded_rect(gx, cursor_y, gw, gh, 6, theme::TERMINAL_BG);
                c.stroke_rounded_rect(gx, cursor_y, gw, gh, 6, theme::BORDER_SUBTLE);
                let fg_div = fg_mult.unwrap_or(1).max(1) as f32;
                let max_ms = 90.0f32 / fg_div;
                let thresh_30 = 33.3f32 / fg_div;
                let thresh_warn = 46.0f32 / fg_div;
                let thresh_15 = 66.7f32 / fg_div;
                let y_30 = cursor_y + gh - ((thresh_30 / max_ms) * gh as f32) as i32;
                let y_15 = cursor_y + gh - ((thresh_15 / max_ms) * gh as f32) as i32;
                c.fill_rect(gx + 3, y_30, gw - 6, 1, Rgba::new(16, 185, 129, 48));
                c.fill_rect(gx + 3, y_15, gw - 6, 1, Rgba::new(239, 68, 68, 70));

                let n = t.sparkline_len;
                if n > 0 {
                    let bar_w = ((gw - 6) as f32 / telemetry::SPARKLINE_LEN as f32).max(2.0);
                    for i in 0..n {
                        let ms = t.sparkline[i].clamp(1.0, max_ms);
                        let bh = ((ms / max_ms) * (gh - 4) as f32).round() as i32;
                        let sx = gx + 3 + (i as f32 * bar_w) as i32;
                        let bw = (bar_w as i32 - 1).max(2).min(gx + gw - 3 - sx);
                        if bw <= 0 {
                            continue;
                        }
                        let col = if ms >= thresh_15 {
                            theme::SEMANTIC_DANGER
                        } else if ms >= thresh_warn {
                            theme::SEMANTIC_WARNING
                        } else {
                            lerp_rgba(vg.grad_left, vg.grad_mid, i as f32 / n.max(1) as f32)
                        };
                        c.fill_rect(sx, cursor_y + gh - 2 - bh, bw, bh.max(1), col);
                    }
                }
            }
            cursor_y += gh + 8;
        }

        let vram_pct = if t.vram_budget_mb > 0 {
            (t.vram_used_mb as f32 / t.vram_budget_mb as f32).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let vram_bar_col = if t.shared_vram_mb >= 1024 || vram_pct >= 0.92 {
            theme::SEMANTIC_DANGER
        } else if vram_pct >= 0.84 {
            theme::SEMANTIC_WARNING
        } else {
            theme::SEMANTIC_SUCCESS
        };
        let vram_lbl = format!(
            "VRAM {:.1}/{:.1}G | PC:{:.2}G",
            t.vram_used_mb as f32 / 1024.0,
            t.vram_budget_mb as f32 / 1024.0,
            t.shared_vram_mb as f32 / 1024.0
        );
        let bar_x = x + 332;
        let bar_w = w - 346;
        self.draw_text_clipped(
            x + 14,
            cursor_y,
            bar_x - 8,
            FontKind::MonoBold,
            12,
            &vram_lbl,
            theme::TEXT_PRIMARY,
            false,
        );
        {
            let mut c = CanvasBuf::new(&mut self.pixels, CANVAS_W, CANVAS_H);
            c.fill_rounded_rect(bar_x, cursor_y + 4, bar_w, 6, 3, theme::SLIDER_TRACK_BG);
            let fw = ((bar_w as f32) * vram_pct).round() as i32;
            if fw >= 3 {
                c.fill_rounded_rect(bar_x, cursor_y + 4, fw, 6, 3, vram_bar_col);
            }
        }

        let ram_paging = crate::telemetry::is_ram_paging_pressure(&t);
        let ram_lbl = if ram_paging {
            format!(
                "RAM {:.1} GB WS  |  Paged: {:.1} GB  |  Free: {:.1} GB",
                t.ram_ws_mb as f32 / 1024.0,
                t.ram_paged_mb as f32 / 1024.0,
                t.pc_free_ram_mb as f32 / 1024.0
            )
        } else {
            format!(
                "RAM {:.1} GB WS  |  Commit: {:.1} GB  |  Free: {:.1} GB",
                t.ram_ws_mb as f32 / 1024.0,
                t.ram_commit_mb as f32 / 1024.0,
                t.pc_free_ram_mb as f32 / 1024.0
            )
        };
        self.draw_text_clipped(
            x + 14,
            cursor_y + 18,
            max_x,
            FontKind::MonoBold,
            11,
            &ram_lbl,
            if ram_paging {
                theme::SEMANTIC_WARNING
            } else {
                theme::TEXT_MUTED
            },
            false,
        );

        let gov_lbl = format!(
            "GOV:{}  XMA:{}  REND:{:+}  WAIT:{}ms  DS:{}M  1ms:{}",
            if gov.active { "ON" } else { "OFF" },
            if state.cfg.audio_guard_xma { "+2" } else { "--" },
            state.cfg.render_thread_priority,
            state.cfg.pipeline_wait_ms,
            state.cfg.dstorage_staging_mb,
            if gov.timer_1ms_active { "ON" } else { "OFF" },
        );
        self.draw_text_clipped(
            x + 14,
            cursor_y + 34,
            max_x,
            FontKind::MonoBold,
            11,
            &gov_lbl,
            vg.accent,
            false,
        );

        if show_dlss5_row {
            let ns_line = match ns.phase {
                crate::neural_engine::EnginePhase::Active => {
                    if ns.fg_live_mult >= 2 && ns.fg_fps > 0.5 {
                        format!(
                            "DLSS5: ON ({}) • NR {:.0} • FG {}x {:.0} • {}%",
                            if ns.nvofa_active { "NVOFA" } else { "NR" },
                            ns.nr_fps,
                            ns.fg_live_mult,
                            ns.fg_fps,
                            state.cfg.dlss5_work_scale_pct
                        )
                    } else {
                        format!(
                            "DLSS5: ON ({}) • NR {:.1} FPS • {}% Boost • {}x",
                            if ns.nvofa_active { "NVOFA" } else { "NR" },
                            ns.nr_fps,
                            state.cfg.dlss5_work_scale_pct,
                            state.cfg.dlss5_nr_interval
                        )
                    }
                }
                other => format!(
                    "DLSS5: {}  •  {}% Boost  •  [Shift+{}] Toggle",
                    other.label(),
                    state.cfg.dlss5_work_scale_pct,
                    crate::config::vk_display_name(state.cfg.open_vk)
                ),
            };
            let ns_col = match ns.phase {
                crate::neural_engine::EnginePhase::Active => theme::SEMANTIC_SUCCESS,
                crate::neural_engine::EnginePhase::Error
                | crate::neural_engine::EnginePhase::Unavailable => theme::SEMANTIC_DANGER,
                _ => theme::SEMANTIC_WARNING,
            };
            self.draw_text_clipped(
                x + 14,
                cursor_y + 50,
                max_x,
                FontKind::MonoBold,
                11,
                &ns_line,
                ns_col,
                false,
            );
        }

        dirty.include(x - 10, y - 6, x + w + 10, y + h + 12);
        (state.cfg.hud_corner == HudCorner::BottomRight).then_some(y)
    }

    fn draw_toast(
        &mut self,
        text: &str,
        accent_ok: bool,
        hud_br_top: Option<i32>,
        vg: &ViceGlassTheme,
        dirty: &mut DirtyRect,
    ) {
        let max_w = 780i32;
        let tw = self
            .measure_width(FontKind::UiBold, 14, text)
            .clamp(240, max_w - 40);
        let w = (tw + 40).min(max_w);
        let h = 38;
        let x = CANVAS_W as i32 - w - 40;
        let y = match hud_br_top {
            Some(top) => top - h - 12,
            None => CANVAS_H as i32 - h - 36,
        };
        let bar = if accent_ok {
            vg.accent
        } else {
            theme::SEMANTIC_DANGER
        };
        {
            let mut c = CanvasBuf::new(&mut self.pixels, CANVAS_W, CANVAS_H);
            c.draw_soft_shadow(x, y, w, h, theme::RADIUS_CARD, 96);
            c.fill_rounded_rect(x, y, w, h, theme::RADIUS_CARD, vg.glass_bg);
            c.draw_glow_left_bar(x + 2, y + 3, h - 6, bar);
            c.stroke_rounded_rect(x, y, w, h, theme::RADIUS_CARD, with_alpha(bar, 118));
        }
        self.draw_text_clipped(
            x + 18,
            y + 10,
            x + w - 14,
            FontKind::UiBold,
            14,
            text,
            theme::TEXT_PRIMARY,
            false,
        );
        dirty.include(x - 10, y - 6, x + w + 10, y + h + 12);
    }

    /// Compact Vice Glass Chaos HUD stack (up to 4 active effect countdown bars) +
    /// optional bottom-center Leonida Breaking News Chyron strip.
    fn draw_chaos_hud_stack(
        &mut self,
        state: &BoostMenuState,
        snap: &m0_trainer_engine::ChaosHudSnapshot,
        vg: &ViceGlassTheme,
    ) -> (DirtyRect, DirtyRect) {
        let mut stack_dirty = DirtyRect::empty();
        let mut chyron_dirty = DirtyRect::empty();
        let lang = state.cfg.language;

        // 1. Compact Vice Glass Chaos Stack (Top-Right, auto-offset below Telemetry HUD if both Top-Right).
        let w = 368i32;
        let x = CANVAS_W as i32 - w - 40;
        let top_right_hud = state.cfg.hud_enabled && state.cfg.hud_corner == HudCorner::TopRight;
        let y = if top_right_hud { 244 } else { 44 };
        let slot_count = snap.slots.len().min(4);
        let row_h = 30i32;
        let h = 34 + (slot_count as i32) * row_h + if slot_count == 0 { 22 } else { 8 };

        {
            let mut c = CanvasBuf::new(&mut self.pixels, CANVAS_W, CANVAS_H);
            c.draw_soft_shadow(x, y, w, h, theme::RADIUS_CARD, 96);
            c.fill_rounded_rect(x, y, w, h, theme::RADIUS_CARD, vg.glass_bg);
            c.draw_top_accent_line(x, y, w, 2, 10, vg.grad_left, vg.grad_mid, vg.grad_right);
            c.stroke_rounded_rect(x, y, w, h, theme::RADIUS_CARD, with_alpha(vg.accent, 118));
        }

        let hdr_lbl = i18n::tr(lang, "CHAOS ROULETTE");
        self.draw_text_clipped(
            x + 14,
            y + 8,
            x + w - 124,
            FontKind::UiBold,
            13,
            hdr_lbl.as_ref(),
            vg.accent,
            false,
        );
        let next_txt = if snap.interval_secs > 0 && snap.next_roll_secs > 0.05 {
            if lang == Language::Turkish {
                format!("SONRAKİ {:.0}s • #{}", snap.next_roll_secs.ceil(), snap.total_rolled)
            } else {
                format!("NEXT {:.0}s • #{}", snap.next_roll_secs.ceil(), snap.total_rolled)
            }
        } else {
            format!("#{}", snap.total_rolled)
        };
        self.draw_text_right(
            x + w - 14,
            y + 9,
            x + 150,
            FontKind::MonoBold,
            11,
            &next_txt,
            theme::TEXT_SECONDARY,
        );

        if slot_count == 0 {
            let idle_txt = i18n::tr(lang, "Waiting for next roll...");
            self.draw_text_clipped(
                x + 14,
                y + 32,
                x + w - 14,
                FontKind::UiRegular,
                12,
                idle_txt.as_ref(),
                theme::TEXT_MUTED,
                false,
            );
        } else {
            for (i, slot) in snap.slots.iter().take(4).enumerate() {
                let ry = y + 32 + (i as i32) * row_h;
                let frac = (slot.remaining_secs / slot.total_secs.max(1.0)).clamp(0.0, 1.0);
                let bar_w = w - 24;
                let fill_w = ((bar_w as f32) * frac).round() as i32;
                let bar_col = if slot.is_instant {
                    vg.grad_right
                } else if i % 2 == 0 {
                    vg.accent
                } else {
                    vg.grad_mid
                };
                {
                    let mut c = CanvasBuf::new(&mut self.pixels, CANVAS_W, CANVAS_H);
                    c.fill_rounded_rect(
                        x + 12,
                        ry,
                        bar_w,
                        24,
                        6,
                        Rgba {
                            r: 18,
                            g: 22,
                            b: 34,
                            a: 195,
                        },
                    );
                    if fill_w > 3 {
                        c.fill_rounded_rect(
                            x + 12,
                            ry,
                            fill_w.min(bar_w),
                            24,
                            6,
                            with_alpha(bar_col, 88),
                        );
                    }
                    c.stroke_rounded_rect(x + 12, ry, bar_w, 24, 6, with_alpha(bar_col, 108));
                }
                let eff_lbl = i18n::tr(lang, slot.label.as_str());
                self.draw_text_clipped(
                    x + 20,
                    ry + 4,
                    x + w - 74,
                    FontKind::UiBold,
                    12,
                    eff_lbl.as_ref(),
                    theme::TEXT_PRIMARY,
                    false,
                );
                let rem_txt = if slot.is_instant {
                    if lang == Language::Turkish {
                        "ANLIK".to_owned()
                    } else {
                        "BURST".to_owned()
                    }
                } else {
                    format!("{:.0}s", slot.remaining_secs.ceil())
                };
                self.draw_text_right(
                    x + w - 20,
                    ry + 5,
                    x + w - 78,
                    FontKind::MonoBold,
                    11,
                    &rem_txt,
                    bar_col,
                );
            }
        }
        stack_dirty.include(x - 10, y - 8, x + w + 10, y + h + 12);

        // 2. Optional Leonida Breaking News Chyron Strip (Bottom-Center, zero HUD overlap).
        if snap.news_chyron && !snap.headline.is_empty() {
            let cw = 860i32;
            let ch = 34i32;
            let cx = (CANVAS_W as i32 - cw) / 2;
            let cy = CANVAS_H as i32 - ch - 26;
            let pill_w = 96i32;
            {
                let mut c = CanvasBuf::new(&mut self.pixels, CANVAS_W, CANVAS_H);
                c.draw_soft_shadow(cx, cy, cw, ch, theme::RADIUS_CARD, 96);
                c.fill_rounded_rect(cx, cy, cw, ch, theme::RADIUS_CARD, vg.glass_bg);
                c.fill_rounded_rect(
                    cx + 4,
                    cy + 4,
                    pill_w,
                    ch - 8,
                    6,
                    Rgba {
                        r: 220,
                        g: 32,
                        b: 82,
                        a: 232,
                    },
                );
                c.stroke_rounded_rect(
                    cx,
                    cy,
                    cw,
                    ch,
                    theme::RADIUS_CARD,
                    with_alpha(vg.grad_right, 130),
                );
            }
            let badge_txt = if lang == Language::Turkish {
                "M0 HABER"
            } else {
                "M0 NEWS"
            };
            self.draw_text_clipped(
                cx + 12,
                cy + 9,
                cx + pill_w,
                FontKind::MonoBold,
                11,
                badge_txt,
                theme::TEXT_PRIMARY,
                false,
            );
            self.draw_text_clipped(
                cx + pill_w + 16,
                cy + 8,
                cx + cw - 14,
                FontKind::UiBold,
                13,
                &snap.headline,
                theme::TEXT_PRIMARY,
                false,
            );
            chyron_dirty.include(cx - 10, cy - 8, cx + cw + 10, cy + ch + 10);
        }

        (stack_dirty, chyron_dirty)
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_customize_preview(
        &mut self,
        cc: &crate::trainer_ui::CustomizeCardInfo,
        thumb: Option<&crate::veh_preview::PreviewLookup>,
        card_x: i32,
        card_y: i32,
        card_w: i32,
        content_alpha: f32,
        vg: &ViceGlassTheme,
    ) {
        let pulse = self.anim.live_pulse();
        let accent = if cc.is_modified {
            vg.accent
        } else {
            theme::ACCENT_CYAN
        };
        let mut part_y = card_y;

        // 1) Optional 360x180 Vehicle Studio Photo + Pulsing Zone Reticle Beacon
        let thumb_h = match thumb {
            Some(crate::veh_preview::PreviewLookup::Ready(t)) => {
                let tw = t.w as i32;
                let th = t.h as i32;
                let tx = card_x + (card_w - tw) / 2;
                let ty = card_y;
                {
                    let mut c = CanvasBuf::new(&mut self.pixels, CANVAS_W, CANVAS_H);
                    c.fill_rounded_rect(
                        tx - 2,
                        ty - 2,
                        tw + 4,
                        th + 4,
                        9,
                        scale_alpha(theme::SURFACE_WELL, content_alpha),
                    );
                    c.stroke_rounded_rect(
                        tx - 1,
                        ty - 1,
                        tw + 2,
                        th + 2,
                        8,
                        scale_alpha(theme::BORDER_MEDIUM, content_alpha),
                    );
                }
                self.blit_premul_image_alpha(tx, ty, t.w, t.h, &t.pixels, content_alpha);

                let pill_w = (self.measure_width(FontKind::MonoBold, 10, cc.zone_tag) + 18).max(58);
                let pill_x = tx + tw - pill_w - 8;
                let pill_y = ty + 8;
                {
                    let mut c = CanvasBuf::new(&mut self.pixels, CANVAS_W, CANVAS_H);
                    // Subtle bottom scrim for legibility
                    c.fill_rect(
                        tx,
                        ty + th - 26,
                        tw,
                        26,
                        scale_alpha(Rgba::new(7, 9, 14, 175), content_alpha),
                    );
                    if let Some((u, v)) = cc.zone.reticle_uv() {
                        let fx = tx as f32 + u * (tw as f32);
                        let fy = ty as f32 + v * (th as f32);
                        let fxi = fx.round() as i32;
                        let fyi = fy.round() as i32;
                        let halo_r = 12.0 + 3.5 * pulse;
                        let halo_a = ((0.22 + 0.18 * pulse) * content_alpha * 255.0).round() as u8;
                        c.fill_circle_aa(fx, fy, halo_r, with_alpha(accent, halo_a));
                        // Crisp 5 px crosshair ticks around the pulsing zone reticle
                        let tick_col = scale_alpha(with_alpha(accent, 210), content_alpha);
                        c.fill_rect(fxi - 14, fyi, 5, 1, tick_col);
                        c.fill_rect(fxi + 10, fyi, 5, 1, tick_col);
                        c.fill_rect(fxi, fyi - 14, 1, 5, tick_col);
                        c.fill_rect(fxi, fyi + 10, 1, 5, tick_col);
                        c.fill_circle_aa(
                            fx,
                            fy,
                            6.5,
                            scale_alpha(Rgba::new(9, 12, 18, 220), content_alpha),
                        );
                        c.fill_circle_aa(fx, fy, 4.0, scale_alpha(accent, content_alpha));
                        c.fill_circle_aa(
                            fx,
                            fy,
                            1.8,
                            scale_alpha(Rgba::new(255, 255, 255, 245), content_alpha),
                        );
                    }
                    // Dynamic top-right zone tag pill
                    c.fill_rounded_rect(
                        pill_x,
                        pill_y,
                        pill_w,
                        20,
                        10,
                        scale_alpha(Rgba::new(9, 12, 18, 210), content_alpha),
                    );
                    c.stroke_rounded_rect(
                        pill_x,
                        pill_y,
                        pill_w,
                        20,
                        10,
                        scale_alpha(with_alpha(accent, 170), content_alpha),
                    );
                }
                self.draw_text_clipped(
                    pill_x + 9,
                    pill_y + 3,
                    pill_x + pill_w - 6,
                    FontKind::MonoBold,
                    10,
                    cc.zone_tag,
                    scale_alpha(accent, content_alpha),
                    false,
                );
                self.draw_text_clipped(
                    tx + 10,
                    ty + th - 20,
                    tx + tw - 10,
                    FontKind::UiBold,
                    11,
                    &cc.vehicle_name,
                    scale_alpha(theme::TEXT_PRIMARY, content_alpha),
                    false,
                );
                th
            }
            Some(crate::veh_preview::PreviewLookup::Loading) => {
                let tw = crate::veh_preview::THUMB_W as i32;
                let th = crate::veh_preview::THUMB_H as i32;
                let tx = card_x + (card_w - tw) / 2;
                let ty = card_y;
                {
                    let mut c = CanvasBuf::new(&mut self.pixels, CANVAS_W, CANVAS_H);
                    c.fill_rounded_rect(
                        tx,
                        ty,
                        tw,
                        th,
                        8,
                        scale_alpha(theme::SURFACE_WELL, content_alpha),
                    );
                    c.stroke_rounded_rect(
                        tx,
                        ty,
                        tw,
                        th,
                        8,
                        scale_alpha(theme::BORDER_MEDIUM, content_alpha),
                    );
                    c.fill_circle_aa(
                        tx as f32 + 22.0,
                        ty as f32 + (th as f32) * 0.5,
                        4.0,
                        scale_alpha(with_alpha(accent, (140.0 + 100.0 * pulse) as u8), content_alpha),
                    );
                }
                self.draw_text_clipped(
                    tx + 34,
                    ty + th / 2 - 7,
                    tx + tw - 12,
                    FontKind::MonoBold,
                    11,
                    &format!("LOADING STUDIO PREVIEW • {}", cc.vehicle_name),
                    scale_alpha(theme::TEXT_MUTED, content_alpha),
                    false,
                );
                th
            }
            _ => 0,
        };
        if thumb_h > 0 {
            part_y += thumb_h + 8;
        }

        // 2) 116 px Vice Glass Part / Paint Detail Card
        let card_h = 116i32;
        let card_border = if cc.is_modified {
            with_alpha(accent, 145)
        } else {
            theme::BORDER_MEDIUM
        };
        let tile_x = card_x + 12;
        let tile_y = part_y + 12;
        let tile_sz = 92i32;

        {
            let mut c = CanvasBuf::new(&mut self.pixels, CANVAS_W, CANVAS_H);
            c.fill_rounded_rect(
                card_x,
                part_y,
                card_w,
                card_h,
                theme::RADIUS_CARD,
                scale_alpha(vg.card_bg, content_alpha),
            );
            c.stroke_rounded_rect(
                card_x,
                part_y,
                card_w,
                card_h,
                theme::RADIUS_CARD,
                scale_alpha(card_border, content_alpha),
            );
            // Left 92x92 icon or color swatch tile
            c.fill_rounded_rect(
                tile_x,
                tile_y,
                tile_sz,
                tile_sz,
                8,
                scale_alpha(theme::SURFACE_WELL, content_alpha),
            );
            c.stroke_rounded_rect(
                tile_x,
                tile_y,
                tile_sz,
                tile_sz,
                8,
                scale_alpha(with_alpha(accent, 110), content_alpha),
            );

            if let Some(rgb) = cc.swatch_rgb {
                let sw_col = Rgba::new(rgb[0], rgb[1], rgb[2], 255);
                c.fill_rounded_rect(
                    tile_x + 6,
                    tile_y + 6,
                    tile_sz - 12,
                    tile_sz - 28,
                    6,
                    scale_alpha(sw_col, content_alpha),
                );
                // Specular highlight band across top of metallic/gloss paint tile
                c.fill_rounded_rect(
                    tile_x + 10,
                    tile_y + 9,
                    tile_sz - 20,
                    10,
                    4,
                    scale_alpha(Rgba::new(255, 255, 255, 58), content_alpha),
                );
                c.fill_rounded_rect(
                    tile_x + 6,
                    tile_y + tile_sz - 20,
                    tile_sz - 12,
                    14,
                    4,
                    scale_alpha(Rgba::new(10, 13, 20, 225), content_alpha),
                );
            } else {
                draw_customize_emblem(
                    &mut c,
                    cc.emblem,
                    tile_x,
                    tile_y,
                    tile_sz,
                    accent,
                    content_alpha,
                );
            }
        }

        if let Some(rgb) = cc.swatch_rgb {
            let hex = format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2]);
            self.draw_text_clipped(
                tile_x + 12,
                tile_y + tile_sz - 19,
                tile_x + tile_sz - 8,
                FontKind::MonoBold,
                10,
                &hex,
                scale_alpha(theme::TEXT_PRIMARY, content_alpha),
                false,
            );
        } else {
            self.draw_text_clipped(
                tile_x + 8,
                tile_y + tile_sz - 18,
                tile_x + tile_sz - 6,
                FontKind::MonoBold,
                9,
                cc.zone_tag,
                scale_alpha(with_alpha(accent, 230), content_alpha),
                false,
            );
        }

        // Right-hand metadata column (5 non-overlapping vertical bands inside 116 px card)
        let info_x = tile_x + tile_sz + 12;
        let info_right = card_x + card_w - 12;
        self.draw_text_clipped(
            info_x,
            part_y + 10,
            info_right - 56,
            FontKind::MonoBold,
            11,
            &cc.category_label,
            scale_alpha(accent, content_alpha),
            false,
        );
        if !cc.index_text.is_empty() {
            self.draw_text_right(
                info_right,
                part_y + 10,
                info_x + 80,
                FontKind::MonoBold,
                11,
                &cc.index_text,
                scale_alpha(theme::TEXT_MUTED, content_alpha),
            );
        }

        self.draw_text_clipped(
            info_x,
            part_y + 26,
            info_right,
            FontKind::UiBold,
            15,
            &cc.current_name,
            scale_alpha(theme::TEXT_PRIMARY, content_alpha),
            false,
        );

        // Neighbor swatch chips OR previous/next part comparison strip
        if !cc.neighbor_swatches.is_empty() {
            let mut c = CanvasBuf::new(&mut self.pixels, CANVAS_W, CANVAS_H);
            let mut sx = info_x;
            for &(rgb, is_sel) in cc.neighbor_swatches.iter().take(5) {
                let chip_w = if is_sel { 26 } else { 20 };
                let chip_h = if is_sel { 16 } else { 12 };
                let sy = part_y + if is_sel { 49 } else { 51 };
                c.fill_rounded_rect(
                    sx,
                    sy,
                    chip_w,
                    chip_h,
                    4,
                    scale_alpha(Rgba::new(rgb[0], rgb[1], rgb[2], 255), content_alpha),
                );
                let frame = if is_sel {
                    Rgba::new(255, 255, 255, 240)
                } else {
                    theme::BORDER_MEDIUM
                };
                c.stroke_rounded_rect(
                    sx,
                    sy,
                    chip_w,
                    chip_h,
                    4,
                    scale_alpha(frame, content_alpha),
                );
                sx += chip_w + 6;
            }
        } else if !cc.prev_name.is_empty() || !cc.next_name.is_empty() {
            let cmp = format!("< {}   |   {} >", cc.prev_name, cc.next_name);
            self.draw_text_clipped(
                info_x,
                part_y + 50,
                info_right,
                FontKind::UiRegular,
                11,
                &cmp,
                scale_alpha(theme::TEXT_MUTED, content_alpha),
                false,
            );
        } else {
            self.draw_text_clipped(
                info_x,
                part_y + 50,
                info_right,
                FontKind::UiRegular,
                11,
                &cc.vehicle_name,
                scale_alpha(theme::TEXT_MUTED, content_alpha),
                false,
            );
        }

        // Band 4: pulsing status dot + full-width status text
        let status_col = if cc.is_modified {
            theme::SEMANTIC_SUCCESS
        } else {
            theme::TEXT_MUTED
        };
        {
            let mut c = CanvasBuf::new(&mut self.pixels, CANVAS_W, CANVAS_H);
            let dot_a = if cc.is_modified {
                ((0.55 + 0.45 * pulse) * content_alpha * 255.0).round() as u8
            } else {
                (180.0 * content_alpha).round() as u8
            };
            c.fill_circle_aa(
                info_x as f32 + 4.0,
                part_y as f32 + 79.5,
                3.5,
                with_alpha(status_col, dot_a),
            );
        }
        self.draw_text_clipped(
            info_x + 12,
            part_y + 73,
            info_right,
            FontKind::MonoBold,
            10,
            &cc.status_text,
            scale_alpha(status_col, content_alpha),
            false,
        );
        // Band 5: full-width controls hint (matching wardrobe card at sy + 91)
        self.draw_text_clipped(
            info_x,
            part_y + 93,
            info_right,
            FontKind::MonoBold,
            10,
            cc.controls_hint,
            scale_alpha(theme::TEXT_SECONDARY, content_alpha),
            false,
        );
    }
}

fn draw_customize_emblem(
    c: &mut CanvasBuf,
    emblem: crate::trainer_ui::CustomizeEmblem,
    tx: i32,
    ty: i32,
    tile_sz: i32,
    accent: Rgba,
    alpha: f32,
) {
    use crate::trainer_ui::CustomizeEmblem;
    let hi = scale_alpha(with_alpha(accent, 235), alpha);
    let mid = scale_alpha(with_alpha(accent, 115), alpha);
    let dim = scale_alpha(Rgba::new(220, 230, 245, 200), alpha);
    let dark = scale_alpha(Rgba::new(11, 14, 22, 245), alpha);
    let cx = tx + tile_sz / 2;
    let cy = ty + (tile_sz - 16) / 2;

    match emblem {
        CustomizeEmblem::Spoiler => {
            c.fill_rounded_rect(cx - 26, cy - 12, 52, 7, 3, hi);
            c.fill_rect(cx - 28, cy - 16, 4, 11, dim);
            c.fill_rect(cx + 24, cy - 16, 4, 11, dim);
            c.fill_rect(cx - 14, cy - 5, 5, 16, mid);
            c.fill_rect(cx + 9, cy - 5, 5, 16, mid);
            c.fill_rounded_rect(cx - 22, cy + 10, 44, 5, 2, dim);
        }
        CustomizeEmblem::Bumper => {
            c.fill_rounded_rect(cx - 28, cy - 8, 56, 16, 6, mid);
            c.stroke_rounded_rect(cx - 28, cy - 8, 56, 16, 6, hi);
            c.fill_rounded_rect(cx - 18, cy - 3, 36, 8, 3, dark);
            c.fill_rect(cx - 26, cy + 10, 52, 4, hi);
        }
        CustomizeEmblem::Hood => {
            c.fill_rounded_rect(cx - 24, cy - 16, 48, 32, 6, mid);
            c.stroke_rounded_rect(cx - 24, cy - 16, 48, 32, 6, hi);
            c.fill_rounded_rect(cx - 11, cy - 8, 22, 16, 4, dark);
            c.stroke_rounded_rect(cx - 11, cy - 8, 22, 16, 4, hi);
            c.fill_rect(cx - 7, cy - 3, 14, 3, dim);
            c.fill_rect(cx - 7, cy + 2, 14, 3, hi);
        }
        CustomizeEmblem::Exhaust => {
            for dy in [-7i32, 7i32] {
                c.fill_circle_aa(cx as f32 - 12.0, (cy + dy) as f32, 8.5, dim);
                c.fill_circle_aa(cx as f32 - 12.0, (cy + dy) as f32, 5.5, dark);
                c.fill_circle_aa(cx as f32 + 12.0, (cy + dy) as f32, 8.5, hi);
                c.fill_circle_aa(cx as f32 + 12.0, (cy + dy) as f32, 5.2, dark);
            }
        }
        CustomizeEmblem::Wheels => {
            let fcx = cx as f32;
            let fcy = cy as f32;
            c.fill_circle_aa(fcx, fcy, 23.0, dim);
            c.fill_circle_aa(fcx, fcy, 17.5, dark);
            c.fill_circle_aa(fcx, fcy, 15.0, mid);
            c.fill_circle_aa(fcx, fcy, 11.5, dark);
            c.fill_rect(cx - 2, cy - 14, 4, 28, hi);
            c.fill_rect(cx - 14, cy - 2, 28, 4, hi);
            c.fill_circle_aa(fcx, fcy, 5.5, hi);
        }
        CustomizeEmblem::Brakes => {
            let fcx = cx as f32;
            let fcy = cy as f32;
            c.fill_circle_aa(fcx, fcy, 21.0, dim);
            c.fill_circle_aa(fcx, fcy, 13.0, dark);
            c.fill_rounded_rect(cx + 8, cy - 15, 13, 24, 5, hi);
            c.fill_circle_aa(fcx, fcy, 5.0, mid);
        }
        CustomizeEmblem::Engine => {
            c.fill_rounded_rect(cx - 20, cy - 12, 40, 24, 5, mid);
            c.stroke_rounded_rect(cx - 20, cy - 12, 40, 24, 5, hi);
            for ox in [-14, -4, 6] {
                c.fill_rect(cx + ox, cy - 17, 7, 5, dim);
            }
            c.fill_rounded_rect(cx - 12, cy - 4, 24, 10, 3, hi);
        }
        CustomizeEmblem::Turbo => {
            let fcx = cx as f32;
            let fcy = cy as f32;
            c.fill_circle_aa(fcx - 4.0, fcy + 2.0, 17.0, hi);
            c.fill_circle_aa(fcx - 4.0, fcy + 2.0, 10.0, dark);
            c.fill_rounded_rect(cx + 6, cy - 17, 16, 10, 3, dim);
            c.fill_circle_aa(fcx - 4.0, fcy + 2.0, 5.0, hi);
        }
        CustomizeEmblem::Suspension => {
            c.fill_rounded_rect(cx - 9, cy - 21, 18, 5, 2, dim);
            for step in 0..4 {
                c.fill_rounded_rect(cx - 11, cy - 12 + step * 7, 22, 4, 2, hi);
            }
            c.fill_rounded_rect(cx - 9, cy + 16, 18, 5, 2, dim);
        }
        CustomizeEmblem::Roof => {
            c.fill_rounded_rect(cx - 26, cy - 6, 52, 8, 4, hi);
            c.fill_rect(cx - 18, cy + 2, 5, 13, mid);
            c.fill_rect(cx + 13, cy + 2, 5, 13, mid);
            c.fill_rounded_rect(cx - 14, cy - 12, 28, 4, 2, dim);
        }
        CustomizeEmblem::Skirts => {
            c.fill_rounded_rect(cx - 29, cy - 3, 58, 10, 4, mid);
            c.stroke_rounded_rect(cx - 29, cy - 3, 58, 10, 4, hi);
            c.fill_rect(cx - 28, cy + 7, 56, 4, hi);
            c.fill_rect(cx - 16, cy - 7, 32, 3, dim);
        }
        CustomizeEmblem::Lights => {
            c.fill_rounded_rect(cx - 24, cy - 11, 20, 22, 6, hi);
            c.fill_rect(cx - 2, cy - 11, 26, 4, dim);
            c.fill_rect(cx + 2, cy - 2, 24, 4, hi);
            c.fill_rect(cx - 2, cy + 7, 26, 4, mid);
        }
        CustomizeEmblem::BodyKit => {
            c.fill_rounded_rect(cx - 27, cy - 4, 54, 15, 6, mid);
            c.fill_rounded_rect(cx - 16, cy - 14, 30, 12, 5, dim);
            c.stroke_rounded_rect(cx - 27, cy - 4, 54, 15, 6, hi);
            c.fill_circle_aa(cx as f32 - 15.0, cy as f32 + 12.0, 6.0, hi);
            c.fill_circle_aa(cx as f32 + 15.0, cy as f32 + 12.0, 6.0, hi);
        }
        CustomizeEmblem::Interior => {
            c.fill_rounded_rect(cx - 13, cy - 20, 20, 28, 6, mid);
            c.stroke_rounded_rect(cx - 13, cy - 20, 20, 28, 6, hi);
            c.fill_rounded_rect(cx - 13, cy + 6, 30, 11, 4, hi);
            c.fill_rounded_rect(cx - 8, cy - 25, 10, 6, 3, dim);
        }
        CustomizeEmblem::Livery => {
            c.fill_rounded_rect(cx - 26, cy - 14, 52, 28, 6, mid);
            c.stroke_rounded_rect(cx - 26, cy - 14, 52, 28, 6, hi);
            for i in 0..4 {
                c.fill_rounded_rect(cx - 20 + i * 11, cy - 10 + (i % 2) * 4, 7, 20, 3, hi);
            }
        }
        CustomizeEmblem::Neon => {
            c.fill_rounded_rect(cx - 24, cy - 10, 48, 12, 5, dim);
            c.fill_rounded_rect(cx - 28, cy + 6, 56, 7, 3, hi);
            c.fill_rounded_rect(cx - 22, cy + 14, 44, 4, 2, mid);
        }
        CustomizeEmblem::GenericMod => {
            c.fill_circle_aa(cx as f32, cy as f32, 18.0, mid);
            c.fill_circle_aa(cx as f32, cy as f32, 12.0, dark);
            c.fill_rect(cx - 3, cy - 22, 6, 44, hi);
            c.fill_rect(cx - 22, cy - 3, 44, 6, hi);
            c.fill_circle_aa(cx as f32, cy as f32, 6.0, hi);
        }
    }
}

impl BoostRenderer {
    fn blit_premul_image_alpha(
        &mut self,
        dx: i32,
        dy: i32,
        img_w: usize,
        img_h: usize,
        src: &[u32],
        alpha_mul: f32,
    ) {
        if img_w == 0 || img_h == 0 || src.len() < img_w * img_h || alpha_mul <= 0.01 {
            return;
        }
        let mul = (alpha_mul.clamp(0.0, 1.0) * 255.0).round() as u32;
        for sy in 0..img_h {
            let py = dy + sy as i32;
            if py < 0 || py >= CANVAS_H as i32 {
                continue;
            }
            let dst_row = py as usize * CANVAS_W;
            let src_row = sy * img_w;
            for sx in 0..img_w {
                let px = dx + sx as i32;
                if px < 0 || px >= CANVAS_W as i32 {
                    continue;
                }
                let sp = src[src_row + sx];
                let raw_a = (sp >> 24) & 0xFF;
                if raw_a == 0 {
                    continue;
                }
                let sa = (raw_a * mul + 127) / 255;
                if sa == 0 {
                    continue;
                }
                let di = dst_row + px as usize;
                if sa == 255 && mul == 255 {
                    self.pixels[di] = sp;
                } else {
                    let sr = (((sp >> 16) & 0xFF) * mul + 127) / 255;
                    let sg = (((sp >> 8) & 0xFF) * mul + 127) / 255;
                    let sb = ((sp & 0xFF) * mul + 127) / 255;
                    let inv = 255 - sa;
                    let dp = self.pixels[di];
                    let da = (dp >> 24) & 0xFF;
                    let dr = (dp >> 16) & 0xFF;
                    let dg = (dp >> 8) & 0xFF;
                    let db = dp & 0xFF;
                    let oa = (sa + (da * inv + 127) / 255).min(255);
                    let or = (sr + (dr * inv + 127) / 255).min(255);
                    let og = (sg + (dg * inv + 127) / 255).min(255);
                    let ob = (sb + (db * inv + 127) / 255).min(255);
                    self.pixels[di] = (oa << 24) | (or << 16) | (og << 8) | ob;
                }
            }
        }
    }

    fn measure_width(&mut self, kind: FontKind, px_h: i32, text: &str) -> i32 {
        #[cfg(windows)]
        {
            if let Some(ref mut gdi) = self.gdi {
                return gdi.rasterize(kind, px_h, text).w as i32;
            }
        }
        (text.len() as i32) * (px_h / 2).max(6)
    }

    fn draw_text_right(
        &mut self,
        right_x: i32,
        y: i32,
        min_x: i32,
        kind: FontKind,
        px_h: i32,
        text: &str,
        color: Rgba,
    ) {
        let w = (self.measure_width(kind, px_h, text) - 5).max(0);
        let draw_x = (right_x - w).max(min_x);
        self.draw_text_clipped(draw_x, y, right_x + 4, kind, px_h, text, color, false);
    }

    fn draw_text_clipped(
        &mut self,
        x: i32,
        y: i32,
        max_x: i32,
        kind: FontKind,
        px_h: i32,
        text: &str,
        color: Rgba,
        shadow: bool,
    ) {
        if max_x <= x || color.a == 0 {
            return;
        }
        #[cfg(windows)]
        {
            let Some(ref mut gdi) = self.gdi else {
                return;
            };
            let glyph = gdi.rasterize(kind, px_h, text).clone();
            if shadow {
                blit_alpha_mask_clipped(
                    &mut self.pixels,
                    x + 1,
                    y + 1,
                    max_x,
                    glyph.w,
                    glyph.h,
                    &glyph.alpha,
                    Rgba::new(0, 0, 0, (color.a as u16 * 165 / 255) as u8),
                );
            }
            blit_alpha_mask_clipped(
                &mut self.pixels,
                x,
                y,
                max_x,
                glyph.w,
                glyph.h,
                &glyph.alpha,
                color,
            );
        }
        #[cfg(not(windows))]
        {
            let _ = (x, y, max_x, kind, px_h, text, color, shadow);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn blit_alpha_mask_clipped(
    pixels: &mut [u32],
    x: i32,
    y: i32,
    max_x: i32,
    w: usize,
    h: usize,
    mask: &[u8],
    color: Rgba,
) {
    let x_limit = max_x.min(CANVAS_W as i32);
    for gy in 0..h {
        let py = y + gy as i32;
        if py < 0 || py >= CANVAS_H as i32 {
            continue;
        }
        let row_off = py as usize * CANVAS_W;
        let m_off = gy * w;
        for gx in 0..w {
            let px = x + gx as i32;
            if px < 0 {
                continue;
            }
            if px >= x_limit {
                break;
            }
            let cov = mask[m_off + gx];
            if cov == 0 {
                continue;
            }
            let a = ((u32::from(cov) * u32::from(color.a) + 127) / 255) as u8;
            let idx = row_off + px as usize;
            pixels[idx] = blend_premul(pixels[idx], color.r, color.g, color.b, a);
        }
    }
}

fn is_cjk_char(ch: char) -> bool {
    matches!(
        ch as u32,
        0x2E80..=0x9FFF | 0xF900..=0xFAFF | 0xFE30..=0xFE4F | 0xFF00..=0xFFEF
    )
}

fn contains_cjk(s: &str) -> bool {
    s.chars().any(is_cjk_char)
}

fn is_cjk_closing_punct(ch: char) -> bool {
    matches!(
        ch,
        '，' | '。' | '、' | '；' | '：' | '！' | '？' | '）' | '】' | '》' | '」' | '”' | '’'
            | '.' | ',' | '!' | '?' | ')' | ']' | ':' | ';'
    )
}

/// CJK-aware line wrapper: preserves Latin words unbroken while allowing clean character-level
/// wrapping across Simplified Chinese / CJK prose (counting wide CJK glyphs as 2 columns so lines
/// never overflow the Smart Inspector card, and keeping closing punctuation attached cleanly).
fn wrap_text(s: &str, max_chars: usize) -> Vec<String> {
    if !contains_cjk(s) {
        let mut lines = Vec::new();
        let mut cur = String::new();
        let mut cur_chars = 0usize;
        for word in s.split_whitespace() {
            let word_chars = word.chars().count();
            if !cur.is_empty() && cur_chars + 1 + word_chars > max_chars {
                lines.push(std::mem::take(&mut cur));
                cur_chars = 0;
            }
            if !cur.is_empty() {
                cur.push(' ');
                cur_chars += 1;
            }
            cur.push_str(word);
            cur_chars += word_chars;
        }
        if !cur.is_empty() {
            lines.push(cur);
        }
        return lines;
    }

    // Tokenize mixed CJK + ASCII runs while remembering explicit whitespace separation.
    let mut tokens: Vec<(String, usize, bool)> = Vec::new();
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0usize;
    let mut pending_space = false;
    while i < chars.len() {
        let ch = chars[i];
        if ch.is_whitespace() {
            pending_space = true;
            i += 1;
            continue;
        }
        if is_cjk_char(ch) {
            let mut tok = String::new();
            tok.push(ch);
            let mut cols = 2usize;
            i += 1;
            while i < chars.len() && is_cjk_closing_punct(chars[i]) {
                let p = chars[i];
                tok.push(p);
                cols += if is_cjk_char(p) { 2 } else { 1 };
                i += 1;
            }
            tokens.push((tok, cols, pending_space));
            pending_space = false;
        } else {
            let mut tok = String::new();
            let mut cols = 0usize;
            while i < chars.len() && !chars[i].is_whitespace() && !is_cjk_char(chars[i]) {
                tok.push(chars[i]);
                cols += 1;
                i += 1;
            }
            while i < chars.len() && is_cjk_char(chars[i]) && is_cjk_closing_punct(chars[i]) {
                tok.push(chars[i]);
                cols += 2;
                i += 1;
            }
            tokens.push((tok, cols, pending_space));
            pending_space = false;
        }
    }

    let mut lines = Vec::new();
    let mut cur = String::new();
    let mut cur_cols = 0usize;
    for (tok, cols, had_space) in tokens {
        let sep = usize::from(!cur.is_empty() && had_space);
        if !cur.is_empty() && cur_cols + sep + cols > max_chars {
            lines.push(std::mem::take(&mut cur));
            cur_cols = 0;
        }
        if !cur.is_empty() && had_space {
            cur.push(' ');
            cur_cols += 1;
        }
        cur.push_str(&tok);
        cur_cols += cols;
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
}

/// Classifies whether an item's canonical English `impact` line should render as an amber
/// warning/advisory callout rather than a calm cyan tip pill.
///
/// Matches genuine action-required advisories (`turn F10 FG OFF`, `Conflict`, `Requires`,
/// `Caution`, `add-on`, or restart requirements), while intentionally NOT tripping on positive
/// explanations like `"avoids double post-processing"`, `"without restarting"`, or `"Larp Frame Gen is OFF"`.
pub(crate) fn is_advisory_impact(raw_impact: &str) -> bool {
    if raw_impact.is_empty() {
        return false;
    }
    let up = raw_impact.to_ascii_uppercase();
    let restart_req = up.contains("RESTART")
        && !up.contains("WITHOUT RESTART")
        && !up.contains("NO RESTART");
    up.contains("TURN F10 FG OFF")
        || up.contains("TURN LARP F10 FRAME GEN OFF")
        || up.contains("CONFLICT")
        || restart_req
        || up.contains("ADD-ON")
        || up.contains("REQUIRES")
        || up.contains("CAUTION")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HudFgSource {
    None,
    LarpF10(u32),
    ExternalDlss5(u32),
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ResolvedHudFps {
    pub headline_fps: f32,
    pub headline_ms: f32,
    pub base_fps: f32,
    pub fg_source: HudFgSource,
}

/// Resolves the headline displayed FPS & base game FPS for M0's Telemetry HUD and Inspector.
///
/// When external DLSS 5 Post-NR Frame Generation is actively generating frames (`phase == Active`,
/// user has `dlss5_fg_mult >= 2`, and the worker has reported a real measured `fg_fps > 0.5` with
/// `fg_live_mult >= 2`), displays the true worker-measured `real + generated` FPS alongside the
/// base Larp swapchain FPS. Never synthesizes/inflates FPS on GPUs where DLSS-G is inactive
/// (e.g., RTX 30 Ampere).
pub(crate) fn resolve_hud_fps(
    swapchain_fps: f32,
    swapchain_ms: f32,
    f10_fg_mult: Option<u32>,
    cfg_dlss5_fg_mult: u32,
    ns: &crate::neural_engine::NeuralEngineSnapshot,
) -> ResolvedHudFps {
    if cfg_dlss5_fg_mult >= 2
        && ns.phase == crate::neural_engine::EnginePhase::Active
        && ns.fg_live_mult >= 2
        && ns.fg_fps > 0.5
    {
        let base_fps = if swapchain_fps > 0.5 {
            swapchain_fps
        } else if ns.nr_fps > 0.5 {
            ns.nr_fps
        } else {
            ns.fg_fps / (ns.fg_live_mult as f32)
        };
        return ResolvedHudFps {
            headline_fps: ns.fg_fps,
            headline_ms: 1000.0 / ns.fg_fps.max(1.0),
            base_fps,
            fg_source: HudFgSource::ExternalDlss5(ns.fg_live_mult),
        };
    }
    if let Some(m) = f10_fg_mult
        && m >= 2
        && swapchain_fps > 0.5
    {
        return ResolvedHudFps {
            headline_fps: swapchain_fps,
            headline_ms: swapchain_ms,
            base_fps: swapchain_fps / (m as f32),
            fg_source: HudFgSource::LarpF10(m),
        };
    }
    ResolvedHudFps {
        headline_fps: swapchain_fps,
        headline_ms: swapchain_ms,
        base_fps: swapchain_fps,
        fg_source: HudFgSource::None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{BoostConfig, HardwareProfile, Language};

    #[test]
    fn dirty_rect_bounds_and_zero_ghost_pixels_on_close() {
        let hw = HardwareProfile::default();
        let mut cfg = BoostConfig::for_hardware(&hw);
        cfg.hud_enabled = false;
        cfg.auto_open_banner_toast = false;
        let mut menu = BoostMenuState::new(cfg, hw);
        menu.toggle_open();
        let mut r = BoostRenderer::new();
        let d1 = r.render(&menu);
        assert!(!d1.is_empty());
        assert!(r.pixels.iter().any(|&p| p != 0));

        menu.toggle_open();
        let _d2 = r.render(&menu);
        assert!(
            r.pixels.iter().all(|&p| p == 0),
            "found un-erased ghost pixels outside DirtyRect!"
        );
    }

    #[test]
    fn turkish_language_renders_cleanly_across_boost_and_trainer() {
        let hw = HardwareProfile::default();
        let mut cfg = BoostConfig::for_hardware(&hw);
        cfg.language = Language::Turkish;
        cfg.hud_enabled = true;
        cfg.auto_open_banner_toast = false;
        let mut menu = BoostMenuState::new(cfg, hw);
        menu.toggle_open();
        let mut r = BoostRenderer::new();

        let d1 = r.render(&menu);
        assert!(!d1.is_empty());
        assert!(r.pixels.iter().any(|&p| p != 0));

        menu.switch_mode_tab(true);
        let d2 = r.render(&menu);
        assert!(!d2.is_empty());

        // From Trainer tab, toggle_trainer() closes the menu cleanly.
        menu.toggle_trainer();
        assert!(!menu.open);
        menu.cfg.hud_enabled = false;
        menu.toast = None;
        let _d3 = r.render(&menu);
        assert!(
            r.pixels.iter().all(|&p| p == 0),
            "found un-erased ghost pixels after closing Turkish UI!"
        );
    }

    #[test]
    fn hud_fps_surfaces_real_external_dlss5_fg_and_never_fakes_on_rtx30() {
        use crate::neural_engine::{EnginePhase, NeuralEngineSnapshot};

        let make_snap = |phase: EnginePhase, nr_fps: f32, fg_fps: f32, fg_live_mult: u32| {
            NeuralEngineSnapshot {
                phase,
                runtime_found: true,
                runtime_dir: None,
                nr_fps,
                fg_fps,
                fg_live_mult,
                nvofa_active: true,
                hdr_active: false,
                full_w: 2560,
                full_h: 1440,
                work_w: 1664,
                work_h: 936,
                frames_processed: 120,
                low_base_fps_warning: false,
                optiscaler_presr_live: false,
                last_status: String::new(),
            }
        };

        let ns = make_snap(EnginePhase::Active, 16.5, 99.0, 6);

        // 1. Active external DLSS 5 6x FG -> headline shows real 99.0 FPS, base stays 16.5 FPS.
        let r = resolve_hud_fps(16.5, 60.6, None, 6, &ns);
        assert_eq!(r.fg_source, HudFgSource::ExternalDlss5(6));
        assert!((r.headline_fps - 99.0).abs() < 0.01);
        assert!((r.base_fps - 16.5).abs() < 0.01);
        assert!((r.headline_ms - (1000.0 / 99.0)).abs() < 0.05);

        // 2. Instant off-switch: turning dlss5_fg_mult to 0 reverts to base FPS immediately.
        let off = resolve_hud_fps(16.5, 60.6, None, 0, &ns);
        assert_eq!(off.fg_source, HudFgSource::None);
        assert!((off.headline_fps - 16.5).abs() < 0.01);

        // 3. RTX 30 case: user asked for 2x DLSS-G, but worker never confirmed FG (fg_live_mult=0, fg_fps=0).
        //    MUST report honest 12.5 FPS and NEVER inflate/fake 25 FPS!
        let ns30 = make_snap(EnginePhase::Active, 12.5, 0.0, 0);
        let r30 = resolve_hud_fps(12.5, 80.0, None, 2, &ns30);
        assert_eq!(r30.fg_source, HudFgSource::None);
        assert!((r30.headline_fps - 12.5).abs() < 0.01);

        // 4. Larp F10 4x FG with external NS FG off -> LarpF10(4) and base = swapchain / 4.
        let rf10 = resolve_hud_fps(120.0, 8.3, Some(4), 0, &ns30);
        assert_eq!(rf10.fg_source, HudFgSource::LarpF10(4));
        assert!((rf10.headline_fps - 120.0).abs() < 0.01);
        assert!((rf10.base_fps - 30.0).abs() < 0.01);
    }

    #[test]
    fn cjk_text_wrapping_and_yahei_rasterization_work() {
        let zh = "开启无敌模式，免疫爆炸、坠落与枪击伤害，配合 [F6] 路径点传送在罪恶都市中畅行无阻。";
        assert!(contains_cjk(zh));
        assert!(!contains_cjk("God Mode (Invincible)"));
        let lines = wrap_text(zh, 42);
        assert!(lines.len() >= 2, "CJK paragraph without spaces must wrap into multiple lines: {lines:?}");
        for ln in &lines {
            assert!(
                !ln.starts_with('，') && !ln.starts_with('。') && !ln.starts_with('、'),
                "closing punctuation must not dangle at start of line: {ln:?}"
            );
        }

        // Verify live GDI Microsoft YaHei UI rasterization renders non-empty anti-aliased Chinese pixels.
        #[cfg(windows)]
        if let Some(mut gdi) = GdiTextEngine::new() {
            let g = gdi.rasterize(FontKind::UiBold, 16, "简体中文 • 无敌模式 [F4]");
            assert!(g.w > 40 && g.h >= 16);
            assert!(g.alpha.iter().any(|&a| a > 128), "Chinese glyphs must produce visible pixels");
        }

        // Full render pass across Boost, DLSS 5, HUD, and Trainer submenus in Simplified Chinese.
        let hw = HardwareProfile::default();
        let mut cfg = BoostConfig::for_hardware(&hw);
        cfg.language = Language::Chinese;
        cfg.hud_enabled = true;
        cfg.auto_open_banner_toast = false;
        let mut menu = BoostMenuState::new(cfg, hw);
        menu.toggle_open();
        let mut r = BoostRenderer::new();
        for sub in [
            SubmenuId::Main,
            SubmenuId::Dlss5Engine,
            SubmenuId::HudThemes,
            SubmenuId::TrainerHome,
            SubmenuId::TrainerPlayer,
            SubmenuId::TrainerProfile,
            SubmenuId::TrainerVehicles,
            SubmenuId::TrainerStatus,
        ] {
            menu.submenu = sub;
            menu.cursor = 0;
            menu.rebuild_items();
            let d = r.render(&menu);
            assert!(!d.is_empty(), "Chinese submenu {sub:?} must render non-empty dirty rect");
            assert!(r.pixels.iter().any(|&p| p != 0));
        }
        menu.open = false;
        menu.cfg.hud_enabled = false;
        menu.toast = None;
        let _ = r.render(&menu);
        assert!(
            r.pixels.iter().all(|&p| p == 0),
            "found un-erased ghost pixels after closing Chinese UI!"
        );
    }
}
