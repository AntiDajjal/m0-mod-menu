//! Double-buffered 32-bit BGRA "Vice Glass" renderer for `M0-Mod-Menu-Setup.exe`.
//!
//! Uses the shared `m0_mod_menu::theme` design tokens and `m0_mod_menu::ui_widgets::CanvasBuf`
//! anti-aliased SDF primitives so the Desktop Launcher and In-Game Overlay feel like one
//! unified flagship product.

use std::collections::HashMap;
use std::sync::OnceLock;

use m0_mod_menu::config::{Rgba, vk_display_name};
use m0_mod_menu::theme::{self, lerp_rgba, scale_alpha, with_alpha};
use m0_mod_menu::ui_widgets::{CanvasBuf, blend_premul};
use m0_mod_menu::updater::UpdateState;

use crate::i18n_setup::{self, tr};
use crate::ui_state::{
    BASE_H, BASE_W, CONTENT_X, CONTENT_W, DRAWER_MAX_H, HitId, LauncherState, LogSeverity, NavTab,
    PATH_EDIT_H, PATH_EDIT_W, PATH_EDIT_X, PATH_EDIT_Y, SIDEBAR_W, TOPBAR_H, UiRect,
};

const M0_BADGE_RAW: &[u8] = include_bytes!("../../assets/m0_badge_52.bin");
const M0_BADGE_SRC: usize = 52;
const TOP_BADGE_SZ: usize = 28;
const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

fn m0_badge_pixels_28() -> &'static [u32] {
    static PIXELS: OnceLock<Vec<u32>> = OnceLock::new();
    PIXELS.get_or_init(|| {
        let src: Vec<u32> = M0_BADGE_RAW
            .chunks_exact(4)
            .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
            .collect();
        let mut out = vec![0u32; TOP_BADGE_SZ * TOP_BADGE_SZ];
        for dy in 0..TOP_BADGE_SZ {
            let fy = (dy as f32 + 0.5) * (M0_BADGE_SRC as f32 / TOP_BADGE_SZ as f32) - 0.5;
            let y0 = (fy.floor() as isize).clamp(0, M0_BADGE_SRC as isize - 1) as usize;
            let y1 = (y0 + 1).min(M0_BADGE_SRC - 1);
            let ty = (fy - y0 as f32).clamp(0.0, 1.0);
            for dx in 0..TOP_BADGE_SZ {
                let fx = (dx as f32 + 0.5) * (M0_BADGE_SRC as f32 / TOP_BADGE_SZ as f32) - 0.5;
                let x0 = (fx.floor() as isize).clamp(0, M0_BADGE_SRC as isize - 1) as usize;
                let x1 = (x0 + 1).min(M0_BADGE_SRC - 1);
                let tx = (fx - x0 as f32).clamp(0.0, 1.0);
                let p00 = src[y0 * M0_BADGE_SRC + x0];
                let p10 = src[y0 * M0_BADGE_SRC + x1];
                let p01 = src[y1 * M0_BADGE_SRC + x0];
                let p11 = src[y1 * M0_BADGE_SRC + x1];
                let bilerp = |shift: u32| -> u32 {
                    let c00 = ((p00 >> shift) & 0xFF) as f32;
                    let c10 = ((p10 >> shift) & 0xFF) as f32;
                    let c01 = ((p01 >> shift) & 0xFF) as f32;
                    let c11 = ((p11 >> shift) & 0xFF) as f32;
                    let top = c00 + (c10 - c00) * tx;
                    let bot = c01 + (c11 - c01) * tx;
                    (top + (bot - top) * ty).round().clamp(0.0, 255.0) as u32
                };
                out[dy * TOP_BADGE_SZ + dx] =
                    (bilerp(24) << 24) | (bilerp(16) << 16) | (bilerp(8) << 8) | bilerp(0);
            }
        }
        out
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum FontRole {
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
    alpha: Vec<u8>,
}

const SCRATCH_W: usize = 640;
const SCRATCH_H: usize = 64;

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
            let _ = SetBkMode(hdc, TRANSPARENT);
            Some(Self {
                hdc,
                hbmp,
                orig_bmp,
                orig_font: None,
                bits: bits.cast::<u32>(),
                fonts: HashMap::new(),
                glyphs: HashMap::new(),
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
            ANTIALIASED_QUALITY, CreateFontW, FONT_CHARSET, FONT_CLIP_PRECISION,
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
                FontRole::Title => ("Segoe UI Variable Display", FW_BOLD.0 as i32),
                FontRole::UiBold => ("Segoe UI Variable Text", FW_SEMIBOLD.0 as i32),
                FontRole::UiMed => ("Segoe UI Variable Text", FW_MEDIUM.0 as i32),
                FontRole::UiReg => ("Segoe UI Variable Text", FW_NORMAL.0 as i32),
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
                FONT_QUALITY(ANTIALIASED_QUALITY.0),
                0,
                PCWSTR(wide.as_ptr()),
            )
        };
        self.fonts.insert((role, px, cjk), hfont);
        hfont
    }

    fn rasterize(&mut self, role: FontRole, px: i32, text: &str) -> &CachedText {
        let key = (role, px, text.to_owned());
        if self.glyphs.len() > 768 && !self.glyphs.contains_key(&key) {
            self.glyphs.clear();
        }
        if !self.glyphs.contains_key(&key) {
            let g = self.rasterize_uncached(role, px, text);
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
                alpha: Vec::new(),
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
            let mut alpha = vec![0u8; w * h];
            for y in 0..h {
                let srow = &slice[y * SCRATCH_W..y * SCRATCH_W + w];
                let drow = &mut alpha[y * w..(y + 1) * w];
                for x in 0..w {
                    drow[x] = ((srow[x] >> 8) & 0xFF) as u8;
                }
            }
            CachedText { w, h, alpha }
        }
    }
}

pub struct LauncherRenderer {
    pub pixels: Vec<u32>,
    pub w: usize,
    pub h: usize,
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
            #[cfg(windows)]
            text: TextCache::new(),
        }
    }

    /// Renders the complete Vice Glass Desktop Setup Launcher into `self.pixels` and updates
    /// `state.hit_rects`. When `draw_path_text` is true (used for headless PNG snapshots), also
    /// draws the Larp folder path inside the path box where the native Win32 `EDIT` sits live.
    pub fn render(&mut self, state: &mut LauncherState, draw_path_text: bool) {
        state.hit_rects.clear();

        // 1. Base Vice Glass Window Surface (#090B10) + Sidebar (#0C0F17) + Top Signature Hairline
        {
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            c.fill_rect(0, 0, BASE_W, BASE_H, theme::BASE_GLASS_SOLID);
            // Subtle ambient top radial cyan/magenta atmospheric tint (ultra-subtle 4% glow)
            c.fill_rounded_rect(
                CONTENT_X + 20,
                -40,
                320,
                140,
                70,
                Rgba::new(0, 240, 255, 9),
            );
            c.fill_rounded_rect(
                BASE_W - 260,
                -30,
                280,
                140,
                70,
                Rgba::new(168, 85, 247, 8),
            );
            // Sidebar rail
            c.fill_rect(0, TOPBAR_H, SIDEBAR_W, BASE_H - TOPBAR_H, theme::SIDEBAR_BG);
            c.fill_rect(SIDEBAR_W, TOPBAR_H, 1, BASE_H - TOPBAR_H, theme::BORDER_SUBTLE);
            // Top bar surface & separator
            c.fill_rect(0, 0, BASE_W, TOPBAR_H, Rgba::new(11, 14, 22, 255));
            c.fill_rect(0, TOPBAR_H - 1, BASE_W, 1, theme::BORDER_SUBTLE);
            // Signature 2px Cyan -> Violet -> Magenta top accent line
            c.draw_top_accent_line(
                0,
                0,
                BASE_W,
                2,
                0,
                theme::ACCENT_CYAN,
                theme::ACCENT_VIOLET,
                theme::ACCENT_MAGENTA,
            );
        }

        // 2. Top Bar: M0 emblem + Title + version pill + Update Pill + Min/Close buttons
        self.draw_topbar(state);

        // 3. Left Navigation Rail (164px)
        self.draw_sidebar(state);

        // 4. Active Content View
        match state.active_tab {
            NavTab::Dashboard => self.draw_dashboard(state, draw_path_text),
            NavTab::Standalone => self.draw_standalone(state),
            NavTab::Keybinds => self.draw_keybinds(state),
            NavTab::Settings => self.draw_settings(state),
        }

        // 5. Collapsible Activity Log Terminal Drawer (overlays bottom of content pane cleanly)
        if state.drawer_t > 0.02 {
            self.draw_activity_drawer(state);
        }

        // 6. Glassmorphic Uninstall Confirmation Modal
        if state.modal_t > 0.02 {
            self.draw_uninstall_modal(state);
        }

        // Outer subtle 1px border around frameless window
        {
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            c.stroke_rounded_rect(0, 0, BASE_W, BASE_H, 10, theme::BORDER_MEDIUM);
        }
    }

    fn draw_topbar(&mut self, state: &mut LauncherState) {
        let lang = state.language;
        self.blit_premul(16, 10, TOP_BADGE_SZ, TOP_BADGE_SZ, m0_badge_pixels_28());

        let brand_txt = if state.standalone_only {
            "M0 STANDALONE"
        } else {
            "M0 MOD MENU"
        };
        self.draw_text(
            52,
            13,
            245,
            FontRole::Title,
            15,
            brand_txt,
            theme::TEXT_PRIMARY,
        );
        let title_w = self.measure(FontRole::Title, 15, brand_txt);
        let ver_txt = format!("v{APP_VERSION}");
        let vw = self.measure(FontRole::MonoBold, 11, &ver_txt) + 12;
        let vx = 52 + title_w + 8;
        {
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            c.fill_rounded_rect(vx, 15, vw, 18, 9, theme::SURFACE_CARD);
            c.stroke_rounded_rect(vx, 15, vw, 18, 9, theme::BORDER_MEDIUM);
        }
        self.draw_text(
            vx + 6,
            17,
            vx + vw - 3,
            FontRole::MonoBold,
            11,
            &ver_txt,
            theme::TEXT_MUTED,
        );
        if state.standalone_only {
            let ports_lbl = tr(lang, "ALL PC PORTS");
            let pw = self.measure(FontRole::MonoBold, 10, ports_lbl) + 14;
            let px = vx + vw + 6;
            {
                let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
                c.fill_rounded_rect(px, 15, pw, 18, 9, with_alpha(theme::ACCENT_CYAN, 26));
                c.stroke_rounded_rect(px, 15, pw, 18, 9, with_alpha(theme::ACCENT_CYAN, 110));
            }
            self.draw_text(
                px + 7,
                17,
                px + pw - 4,
                FontRole::MonoBold,
                10,
                ports_lbl,
                theme::ACCENT_CYAN,
            );
        }

        // Minimize & Close window controls (rightmost 76px)
        let close_rc = UiRect::new(BASE_W - 40, 8, 32, 32);
        let min_rc = UiRect::new(BASE_W - 76, 8, 32, 32);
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
            // Minimize dash
            c.fill_rect(
                min_rc.x + 11,
                min_rc.y + 16,
                10,
                2,
                if min_hov { theme::TEXT_PRIMARY } else { theme::TEXT_MUTED },
            );
            // Close X (crisp diagonal pixels)
            let xcol = if close_hov { theme::TEXT_PRIMARY } else { theme::TEXT_MUTED };
            for i in 0..9 {
                c.fill_rect(close_rc.x + 12 + i, close_rc.y + 12 + i, 2, 2, xcol);
                c.fill_rect(close_rc.x + 20 - i, close_rc.y + 12 + i, 2, 2, xcol);
            }
        }

        // Interactive Update Status Pill
        let lang = state.language;
        let (upd_txt, upd_col, upd_bg) = match &state.update_state {
            UpdateState::Idle => (
                tr(lang, "Check Updates").to_owned(),
                theme::TEXT_SECONDARY,
                theme::SURFACE_CARD,
            ),
            UpdateState::Checking => (
                tr(lang, "Checking GitHub...").to_owned(),
                theme::ACCENT_CYAN,
                with_alpha(theme::ACCENT_CYAN, 24),
            ),
            UpdateState::UpToDate { latest_tag } => (
                i18n_setup::fmt_up_to_date(lang, latest_tag),
                theme::SEMANTIC_SUCCESS,
                Rgba::new(16, 185, 129, 26),
            ),
            UpdateState::UpdateAvailable { latest_tag, .. } => (
                i18n_setup::fmt_update_to(lang, latest_tag),
                theme::SEMANTIC_WARNING,
                Rgba::new(245, 158, 11, 36),
            ),
            UpdateState::Downloading { latest_tag, .. } => (
                i18n_setup::fmt_updating_tag(lang, latest_tag),
                theme::ACCENT_CYAN,
                with_alpha(theme::ACCENT_CYAN, 30),
            ),
            UpdateState::UpdateApplied { latest_tag, .. } => (
                i18n_setup::fmt_updated_tag(lang, latest_tag),
                theme::SEMANTIC_SUCCESS,
                Rgba::new(16, 185, 129, 30),
            ),
            UpdateState::Offline(_) => (
                tr(lang, "Offline — Retry").to_owned(),
                theme::TEXT_MUTED,
                theme::SURFACE_CARD,
            ),
        };
        let uw = (self.measure(FontRole::MonoBold, 11, &upd_txt) + 28).clamp(112, 214);
        let upd_rc = UiRect::new(min_rc.x - uw - 12, 11, uw, 26);
        state.hit_rects.push((upd_rc, HitId::BtnUpdatePill));
        let upd_hov = state.hover_id == HitId::BtnUpdatePill;
        {
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            c.fill_rounded_rect(upd_rc.x, upd_rc.y, upd_rc.w, upd_rc.h, 13, upd_bg);
            c.stroke_rounded_rect(
                upd_rc.x,
                upd_rc.y,
                upd_rc.w,
                upd_rc.h,
                13,
                with_alpha(upd_col, if upd_hov { 200 } else { 105 }),
            );
            c.fill_circle_aa(
                (upd_rc.x + 11) as f32,
                (upd_rc.y + 13) as f32,
                3.0,
                upd_col,
            );
        }
        self.draw_text(
            upd_rc.x + 20,
            upd_rc.y + 6,
            upd_rc.x + upd_rc.w - 6,
            FontRole::MonoBold,
            11,
            &upd_txt,
            upd_col,
        );
    }

    fn draw_sidebar(&mut self, state: &mut LauncherState) {
        let nav_top = TOPBAR_H + 16;
        let nav_h = 38;
        let nav_gap = 6;
        let nav_x = 12;
        let nav_w = SIDEBAR_W - 24;

        // Smooth vertically damped active indicator pill
        let pill_y = nav_top as f32 + state.nav_pill_y * (nav_h + nav_gap) as f32;
        {
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            c.fill_rounded_rect(
                nav_x,
                pill_y.round() as i32,
                nav_w,
                nav_h,
                theme::RADIUS_CONTROL,
                theme::ROW_ACTIVE_TINT,
            );
            c.stroke_rounded_rect(
                nav_x,
                pill_y.round() as i32,
                nav_w,
                nav_h,
                theme::RADIUS_CONTROL,
                Rgba::new(0, 240, 255, 76),
            );
            c.draw_glow_left_bar(nav_x + 1, pill_y.round() as i32, nav_h, theme::ACCENT_CYAN);
        }

        let lang = state.language;
        let items: Vec<(NavTab, HitId, &str)> = if state.standalone_only {
            vec![
                (NavTab::Standalone, HitId::NavStandalone, tr(lang, "Injector")),
                (NavTab::Keybinds, HitId::NavKeybinds, tr(lang, "Keybinds")),
                (NavTab::Settings, HitId::NavSettings, tr(lang, "Settings")),
            ]
        } else {
            vec![
                (NavTab::Dashboard, HitId::NavDashboard, tr(lang, "Dashboard")),
                (NavTab::Standalone, HitId::NavStandalone, tr(lang, "Standalone")),
                (NavTab::Keybinds, HitId::NavKeybinds, tr(lang, "Keybinds")),
                (NavTab::Settings, HitId::NavSettings, tr(lang, "Settings")),
            ]
        };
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
                    Rgba::new(255, 255, 255, 10),
                );
            }
            let ic_col = if active {
                theme::ACCENT_CYAN
            } else {
                theme::TEXT_MUTED
            };
            self.draw_nav_icon(*tab, rc.x + 14, rc.y + 12, ic_col);
            self.draw_text(
                rc.x + 36,
                rc.y + 10,
                rc.x + rc.w - 18,
                if active { FontRole::UiBold } else { FontRole::UiMed },
                14,
                label,
                if active {
                    theme::TEXT_PRIMARY
                } else if hovered {
                    theme::TEXT_SECONDARY
                } else {
                    theme::TEXT_MUTED
                },
            );
            if *tab == NavTab::Keybinds && state.keys_dirty {
                let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
                c.fill_circle_aa((rc.x + rc.w - 12) as f32, (rc.y + 19) as f32, 3.5, theme::SEMANTIC_WARNING);
            } else if *tab == NavTab::Standalone
                && (state.standalone_procs.iter().any(|p| p.is_known_port)
                    || state.auto_inject_standalone)
            {
                let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
                let dot = if state.standalone_procs.iter().any(|p| p.is_known_port) {
                    theme::SEMANTIC_SUCCESS
                } else {
                    theme::ACCENT_CYAN
                };
                c.fill_circle_aa((rc.x + rc.w - 12) as f32, (rc.y + 19) as f32, 3.5, dot);
            }
        }

        // Sidebar Discord Community Card (Issues & Custom Requests -> discord.gg/Uk9EzeqYr)
        let disc_col = Rgba::new(88, 101, 242, 255); // Discord Blurple
        let disc_rc = UiRect::new(12, BASE_H - 186, SIDEBAR_W - 24, 54);
        state.hit_rects.push((disc_rc, HitId::BtnJoinDiscord));
        let disc_hov = state.hover_id == HitId::BtnJoinDiscord;
        let disc_prs = state.pressed_id == HitId::BtnJoinDiscord;
        {
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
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
            theme::TEXT_PRIMARY,
        );
        self.draw_text(
            disc_rc.x + 10,
            disc_rc.y + 36,
            disc_rc.x + disc_rc.w - 6,
            FontRole::UiReg,
            10,
            tr(lang, "Issues & Requests"),
            theme::TEXT_SECONDARY,
        );

        // Sidebar Creator & Support Card (Moiz Chouhan • buymeacoffee.com/m012)
        let sup_rc = UiRect::new(12, BASE_H - 124, SIDEBAR_W - 24, 62);
        state.hit_rects.push((sup_rc, HitId::BtnSupportCreator));
        let sup_hov = state.hover_id == HitId::BtnSupportCreator;
        let sup_prs = state.pressed_id == HitId::BtnSupportCreator;
        {
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            c.fill_rounded_rect(
                sup_rc.x,
                sup_rc.y,
                sup_rc.w,
                sup_rc.h,
                theme::RADIUS_CONTROL,
                if sup_prs {
                    Rgba::new(245, 158, 11, 38)
                } else if sup_hov {
                    Rgba::new(245, 158, 11, 24)
                } else {
                    theme::SURFACE_WELL
                },
            );
            c.stroke_rounded_rect(
                sup_rc.x,
                sup_rc.y,
                sup_rc.w,
                sup_rc.h,
                theme::RADIUS_CONTROL,
                if sup_hov || sup_prs {
                    with_alpha(theme::SEMANTIC_WARNING, 185)
                } else {
                    with_alpha(theme::SEMANTIC_WARNING, 66)
                },
            );
            c.fill_circle_aa(
                (sup_rc.x + 12) as f32,
                (sup_rc.y + 14) as f32,
                2.5,
                theme::SEMANTIC_WARNING,
            );
        }
        self.draw_text(
            sup_rc.x + 20,
            sup_rc.y + 8,
            sup_rc.x + sup_rc.w - 8,
            FontRole::MonoBold,
            9,
            tr(lang, "CREATED BY"),
            theme::TEXT_MUTED,
        );
        self.draw_text(
            sup_rc.x + 10,
            sup_rc.y + 22,
            sup_rc.x + sup_rc.w - 8,
            FontRole::UiBold,
            13,
            m0_mod_menu::updater::CREATOR_NAME,
            theme::TEXT_PRIMARY,
        );
        self.draw_text(
            sup_rc.x + 10,
            sup_rc.y + 42,
            sup_rc.x + sup_rc.w - 6,
            FontRole::MonoBold,
            10,
            tr(lang, "★ Buy Me a Coffee ↗"),
            theme::SEMANTIC_WARNING,
        );

        // Bottom Sidebar Utility: Activity Log drawer toggle button
        let log_rc = UiRect::new(12, BASE_H - 52, SIDEBAR_W - 24, 36);
        state.hit_rects.push((log_rc, HitId::BtnActivityLog));
        let log_hov = state.hover_id == HitId::BtnActivityLog;
        let log_open = state.log_drawer_open;
        let dot_col = if state.download.active {
            theme::ACCENT_CYAN
        } else if state.log_unread_error {
            theme::SEMANTIC_DANGER
        } else if log_open {
            theme::SEMANTIC_SUCCESS
        } else {
            theme::TEXT_MUTED
        };
        {
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            c.fill_rounded_rect(
                log_rc.x,
                log_rc.y,
                log_rc.w,
                log_rc.h,
                theme::RADIUS_CONTROL,
                if log_open {
                    with_alpha(theme::ACCENT_CYAN, 26)
                } else if log_hov {
                    Rgba::new(26, 32, 48, 255)
                } else {
                    theme::SURFACE_CARD
                },
            );
            c.stroke_rounded_rect(
                log_rc.x,
                log_rc.y,
                log_rc.w,
                log_rc.h,
                theme::RADIUS_CONTROL,
                if log_open || log_hov {
                    theme::BORDER_HOVER_CYAN
                } else {
                    theme::BORDER_SUBTLE
                },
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
        self.draw_text(
            log_rc.x + 25,
            log_rc.y + 10,
            log_rc.x + log_rc.w - 28,
            FontRole::UiMed,
            13,
            tr(lang, "Activity Log"),
            if log_open {
                theme::TEXT_PRIMARY
            } else {
                theme::TEXT_SECONDARY
            },
        );
        let cnt_txt = format!("{}", state.logs.len().min(99));
        self.draw_text_right(
            log_rc.x + log_rc.w - 10,
            log_rc.y + 11,
            log_rc.x + 90,
            FontRole::MonoBold,
            11,
            &cnt_txt,
            theme::TEXT_MUTED,
        );
    }

    fn draw_nav_icon(&mut self, tab: NavTab, x: i32, y: i32, col: Rgba) {
        let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
        match tab {
            NavTab::Dashboard => {
                // 2x2 crisp Bento grid icon
                c.fill_rounded_rect(x, y, 6, 6, 2, col);
                c.fill_rounded_rect(x + 8, y, 6, 6, 2, with_alpha(col, 150));
                c.fill_rounded_rect(x, y + 8, 6, 6, 2, with_alpha(col, 150));
                c.fill_rounded_rect(x + 8, y + 8, 6, 6, 2, col);
            }
            NavTab::Standalone => {
                // Target reticle + live inject bolt icon
                c.stroke_rounded_rect(x + 1, y + 1, 12, 12, 6, with_alpha(col, 155));
                c.fill_rect(x + 6, y - 1, 2, 4, col);
                c.fill_rect(x + 6, y + 11, 2, 4, col);
                c.fill_rect(x - 1, y + 6, 4, 2, col);
                c.fill_rect(x + 11, y + 6, 4, 2, col);
                c.fill_circle_aa((x + 7) as f32, (y + 7) as f32, 2.3, col);
            }
            NavTab::Keybinds => {
                // Stylized keycap icon
                c.stroke_rounded_rect(x, y + 1, 14, 12, 3, col);
                c.fill_rect(x + 4, y + 5, 6, 2, col);
                c.fill_rect(x + 3, y + 9, 8, 2, with_alpha(col, 150));
            }
            NavTab::Settings => {
                // 2 slider rails icon
                c.fill_rect(x, y + 3, 14, 2, with_alpha(col, 130));
                c.fill_circle_aa((x + 10) as f32, (y + 4) as f32, 2.6, col);
                c.fill_rect(x, y + 10, 14, 2, with_alpha(col, 130));
                c.fill_circle_aa((x + 4) as f32, (y + 11) as f32, 2.6, col);
            }
        }
    }

    fn draw_dashboard(&mut self, state: &mut LauncherState, draw_path_text: bool) {
        let lang = state.language;
        let pad = 20;
        let cx = CONTENT_X + pad;
        let cw = CONTENT_W - pad * 2; // 576px

        // =========================================================================
        // 1. HARDWARE & AUTO-TUNE BENTO CARD (y = 64..204, h = 140)
        // =========================================================================
        let hw_y = 64;
        let hw_h = 140;
        {
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            c.fill_rounded_rect(cx, hw_y, cw, hw_h, theme::RADIUS_CARD, theme::SURFACE_CARD);
            c.stroke_rounded_rect(cx, hw_y, cw, hw_h, theme::RADIUS_CARD, theme::BORDER_SUBTLE);
        }
        self.draw_text(
            cx + 16,
            hw_y + 13,
            cx + 250,
            FontRole::MonoBold,
            11,
            tr(lang, "HARDWARE & AUTO-TUNE"),
            theme::TEXT_MUTED,
        );
        let tier_badge = i18n_setup::fmt_auto_tune_tier(lang, &state.hw.tuning_tier_label());
        let tbw = (self.measure(FontRole::MonoBold, 11, &tier_badge) + 18).min(320);
        let tbx = cx + cw - tbw - 14;
        {
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            c.fill_rounded_rect(
                tbx,
                hw_y + 10,
                tbw,
                20,
                10,
                with_alpha(theme::ACCENT_CYAN, 26),
            );
            c.stroke_rounded_rect(
                tbx,
                hw_y + 10,
                tbw,
                20,
                10,
                with_alpha(theme::ACCENT_CYAN, 95),
            );
        }
        self.draw_text(
            tbx + 9,
            hw_y + 13,
            tbx + tbw - 6,
            FontRole::MonoBold,
            11,
            &tier_badge,
            theme::ACCENT_CYAN,
        );

        // 3 structured stat pills side-by-side
        let pill_gap = 10;
        let pill_w = (cw - 32 - pill_gap * 2) / 3;
        let pill_y = hw_y + 38;
        let pill_h = 52;
        let gpu_val = format!(
            "{} • {}GB",
            state.hw.short_gpu_name(),
            state.hw.vram_gb_rounded()
        );
        let cpu_raw = state.hw.short_cpu_name();
        let cpu_trim = cpu_raw
            .strip_prefix("AMD ")
            .or_else(|| cpu_raw.strip_prefix("Intel "))
            .unwrap_or(&cpu_raw);
        let cpu_val = format!(
            "{cpu_trim} • {}GB",
            state.hw.total_ram_gb_rounded()
        );
        let disp_val = format!(
            "{}×{} @ {}Hz",
            state.hw.display_w, state.hw.display_h, state.hw.display_hz
        );
        let stats = [
            (tr(lang, "GPU"), gpu_val.as_str(), theme::ACCENT_CYAN),
            (tr(lang, "CPU & RAM"), cpu_val.as_str(), theme::ACCENT_VIOLET),
            (tr(lang, "DISPLAY"), disp_val.as_str(), theme::ACCENT_MAGENTA),
        ];
        for (i, (lbl, val, dot)) in stats.iter().enumerate() {
            let px = cx + 16 + i as i32 * (pill_w + pill_gap);
            {
                let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
                c.fill_rounded_rect(px, pill_y, pill_w, pill_h, 8, theme::SURFACE_WELL);
                c.stroke_rounded_rect(px, pill_y, pill_w, pill_h, 8, theme::BORDER_SUBTLE);
                c.fill_circle_aa((px + 12) as f32, (pill_y + 14) as f32, 2.6, *dot);
            }
            self.draw_text(
                px + 20,
                pill_y + 8,
                px + pill_w - 8,
                FontRole::MonoBold,
                10,
                lbl,
                theme::TEXT_MUTED,
            );
            let val_px = if self.measure(FontRole::MonoBold, 12, val) > pill_w - 18 {
                11
            } else {
                12
            };
            self.draw_text(
                px + 10,
                pill_y + 26,
                px + pill_w - 8,
                FontRole::MonoBold,
                val_px,
                val,
                theme::TEXT_PRIMARY,
            );
        }

        // Highlighted Active Plan Strip
        let plan_y = hw_y + 100;
        let plan_h = 28;
        let plan_up_str = if state.hw.supports_fsr4_ml() {
            "FSR 4.1.2".to_owned()
        } else {
            state.hw.recommended_upscaler().to_ascii_uppercase()
        };
        let plan_fg_str = if state.hw.supports_ada_builtin_mfg_unlock() {
            "4x (Ada MFG)".to_owned()
        } else {
            format!("{}x", state.hw.max_native_fg_mult())
        };
        let plan_txt = i18n_setup::fmt_active_plan(
            lang,
            &plan_up_str,
            &state.hw.recommended_frame_generator().to_ascii_uppercase(),
            &plan_fg_str,
            state.hw.recommended_alias_share().name(),
            state.hw.recommended_console_hint(),
        );
        {
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            c.fill_rounded_rect(
                cx + 16,
                plan_y,
                cw - 32,
                plan_h,
                7,
                Rgba::new(16, 185, 129, 24),
            );
            c.stroke_rounded_rect(
                cx + 16,
                plan_y,
                cw - 32,
                plan_h,
                7,
                Rgba::new(16, 185, 129, 86),
            );
            c.fill_circle_aa(
                (cx + 28) as f32,
                (plan_y + 14) as f32,
                3.0,
                theme::SEMANTIC_SUCCESS,
            );
        }
        self.draw_text(
            cx + 38,
            plan_y + 7,
            cx + cw - 22,
            FontRole::MonoBold,
            11,
            &plan_txt,
            theme::SEMANTIC_SUCCESS,
        );

        // =========================================================================
        // 2. GAME DIRECTORY DROPZONE (y = 216..312, h = 96)
        // =========================================================================
        let dz_y = 216;
        let dz_h = 96;
        let dz_border = if state.dropzone_hover {
            theme::ACCENT_CYAN
        } else if state.path_valid {
            Rgba::new(255, 255, 255, 34)
        } else {
            with_alpha(theme::SEMANTIC_WARNING, 128)
        };
        {
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            c.fill_rounded_rect(
                cx,
                dz_y,
                cw,
                dz_h,
                theme::RADIUS_CARD,
                if state.dropzone_hover {
                    Rgba::new(0, 240, 255, 18)
                } else {
                    theme::SURFACE_CARD
                },
            );
            c.stroke_rounded_rect_dashed(cx, dz_y, cw, dz_h, theme::RADIUS_CARD, dz_border);
            // Input well behind native Win32 EDIT control
            c.fill_rounded_rect(
                PATH_EDIT_X - 6,
                PATH_EDIT_Y - 4,
                PATH_EDIT_W + 12,
                PATH_EDIT_H + 8,
                theme::RADIUS_CONTROL,
                theme::SURFACE_WELL,
            );
            c.stroke_rounded_rect(
                PATH_EDIT_X - 6,
                PATH_EDIT_Y - 4,
                PATH_EDIT_W + 12,
                PATH_EDIT_H + 8,
                theme::RADIUS_CONTROL,
                theme::BORDER_MEDIUM,
            );
        }
        self.draw_text(
            cx + 16,
            dz_y + 11,
            cx + 270,
            FontRole::MonoBold,
            11,
            tr(lang, "LARP FOLDER (DRAG & DROP)"),
            theme::TEXT_MUTED,
        );
        let (st_txt, st_col) = if state.path_valid {
            if state.already_installed {
                (
                    tr(lang, "✓ Valid Larp Folder • Ready to Update"),
                    theme::SEMANTIC_SUCCESS,
                )
            } else {
                (
                    tr(lang, "✓ Valid Larp Folder • Ready to Install"),
                    theme::SEMANTIC_SUCCESS,
                )
            }
        } else {
            (
                tr(lang, "Select Larp folder containing bin\\larp.exe"),
                theme::SEMANTIC_WARNING,
            )
        };
        self.draw_text_right(
            cx + cw - 16,
            dz_y + 11,
            cx + 210,
            FontRole::MonoBold,
            11,
            st_txt,
            st_col,
        );

        if draw_path_text {
            let shown = if state.larp_path_text.is_empty() {
                "D:\\Games\\GTA VI\\Larp"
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
                theme::TEXT_PRIMARY,
            );
        }

        // Sleek Browse button right of input well (aligned flush to card inner right margin)
        let browse_w = 88;
        let browse_x = cx + cw - 16 - browse_w;
        let browse_rc = UiRect::new(browse_x, PATH_EDIT_Y - 4, browse_w, PATH_EDIT_H + 8);
        state.hit_rects.push((browse_rc, HitId::BtnBrowse));
        self.draw_glass_button(
            browse_rc,
            tr(lang, "Browse"),
            theme::ACCENT_CYAN,
            state.hover_id == HitId::BtnBrowse,
            state.pressed_id == HitId::BtnBrowse,
        );

        self.draw_text(
            cx + 16,
            dz_y + 73,
            cx + cw - 16,
            FontRole::UiReg,
            11,
            if state.optiscaler_detected.is_some() {
                tr(
                    lang,
                    "OptiScaler detected — Install uses Standalone mods\\M0ModMenu.dll (zero dxgi.dll conflict, [F4] Mod Menu).",
                )
            } else if state.mod_menu_only {
                tr(
                    lang,
                    "Preserves any existing dxgi.dll as dxgi_chain.dll (leaves options.ini untouched).",
                )
            } else {
                tr(
                    lang,
                    "Preserves any existing dxgi.dll as dxgi_chain.dll and auto-repairs Larp v1.2.4 options.ini.",
                )
            },
            if state.optiscaler_detected.is_some() {
                theme::ACCENT_CYAN
            } else {
                theme::TEXT_MUTED
            },
        );

        // =========================================================================
        // 3. PRESET & DIRECT LAUNCH BENTO PAIR (y = 324..426, h = 102)
        // =========================================================================
        let row3_y = 324;
        let row3_h = 102;
        let left_w = 356;
        let right_x = cx + left_w + 12;
        let right_w = cw - left_w - 12; // 208px

        // Left: Performance Preset Selector Card
        {
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            c.fill_rounded_rect(cx, row3_y, left_w, row3_h, theme::RADIUS_CARD, theme::SURFACE_CARD);
            c.stroke_rounded_rect(
                cx,
                row3_y,
                left_w,
                row3_h,
                theme::RADIUS_CARD,
                if state.mod_menu_only {
                    with_alpha(theme::ACCENT_CYAN, 130)
                } else if state.preset_dirty {
                    with_alpha(theme::SEMANTIC_WARNING, 130)
                } else {
                    theme::BORDER_SUBTLE
                },
            );
        }
        // Compact 1-click "F4 Only" toggle pill flush-right in the card header
        let f4_pill_rc = UiRect::new(cx + left_w - 108, row3_y + 7, 96, 22);
        state.hit_rects.push((f4_pill_rc, HitId::ToggleModMenuOnly));
        {
            let hov = state.hover_id == HitId::ToggleModMenuOnly;
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            let (bg, brd) = if state.mod_menu_only {
                (
                    with_alpha(theme::ACCENT_CYAN, if hov { 56 } else { 42 }),
                    with_alpha(theme::ACCENT_CYAN, if hov { 235 } else { 190 }),
                )
            } else {
                (
                    if hov {
                        Rgba::new(28, 36, 56, 255)
                    } else {
                        theme::SURFACE_WELL
                    },
                    if hov {
                        with_alpha(theme::ACCENT_CYAN, 155)
                    } else {
                        theme::BORDER_MEDIUM
                    },
                )
            };
            c.fill_rounded_rect(f4_pill_rc.x, f4_pill_rc.y, f4_pill_rc.w, f4_pill_rc.h, 11, bg);
            c.stroke_rounded_rect(f4_pill_rc.x, f4_pill_rc.y, f4_pill_rc.w, f4_pill_rc.h, 11, brd);
        }
        let f4_pill_lbl = if state.mod_menu_only {
            tr(lang, "✓ F4 Only")
        } else {
            tr(lang, "F4 Only: OFF")
        };
        let f4_lw = self.measure(FontRole::MonoBold, 10, f4_pill_lbl);
        self.draw_text(
            f4_pill_rc.x + ((f4_pill_rc.w - f4_lw) / 2).max(4),
            f4_pill_rc.y + 5,
            f4_pill_rc.x + f4_pill_rc.w - 4,
            FontRole::MonoBold,
            10,
            f4_pill_lbl,
            if state.mod_menu_only {
                theme::ACCENT_CYAN
            } else {
                theme::TEXT_SECONDARY
            },
        );

        self.draw_text(
            cx + 14,
            row3_y + 11,
            f4_pill_rc.x - 8,
            FontRole::MonoBold,
            11,
            if state.mod_menu_only {
                tr(lang, "MOD MENU [F4] ONLY")
            } else if state.preset_dirty {
                tr(lang, "PERFORMANCE PRESET  •  UNSAVED")
            } else {
                tr(lang, "PERFORMANCE PRESET")
            },
            if state.mod_menu_only {
                theme::ACCENT_CYAN
            } else if state.preset_dirty {
                theme::SEMANTIC_WARNING
            } else {
                theme::TEXT_MUTED
            },
        );
        if state.mod_menu_only {
            let banner_rc = UiRect::new(cx + 14, row3_y + 34, left_w - 28, 34);
            {
                let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
                c.fill_rounded_rect(
                    banner_rc.x,
                    banner_rc.y,
                    banner_rc.w,
                    banner_rc.h,
                    theme::RADIUS_CONTROL,
                    with_alpha(theme::ACCENT_CYAN, 20),
                );
                c.stroke_rounded_rect(
                    banner_rc.x,
                    banner_rc.y,
                    banner_rc.w,
                    banner_rc.h,
                    theme::RADIUS_CONTROL,
                    with_alpha(theme::ACCENT_CYAN, 90),
                );
                c.fill_circle_aa(
                    (banner_rc.x + 14) as f32,
                    (banner_rc.y + 17) as f32,
                    3.2,
                    theme::ACCENT_CYAN,
                );
            }
            self.draw_text(
                banner_rc.x + 24,
                banner_rc.y + 10,
                banner_rc.x + banner_rc.w - 8,
                FontRole::UiBold,
                11,
                tr(lang, "Injects ONLY [F4] Trainer — skips Boost & INI"),
                theme::TEXT_PRIMARY,
            );
            self.draw_text(
                cx + 14,
                row3_y + 75,
                cx + left_w - 12,
                FontRole::UiReg,
                10,
                tr(
                    lang,
                    "Keeps [Insert] free for OptiScaler/ReShade • Click pill to switch",
                ),
                theme::TEXT_MUTED,
            );
        } else {
            let prev_rc = UiRect::new(cx + 14, row3_y + 34, 28, 32);
            let name_rc = UiRect::new(cx + 46, row3_y + 34, 198, 32);
            let next_rc = UiRect::new(cx + 248, row3_y + 34, 28, 32);
            let apply_rc = UiRect::new(cx + 282, row3_y + 34, 60, 32);
            state.hit_rects.push((prev_rc, HitId::BtnPresetPrev));
            state.hit_rects.push((name_rc, HitId::BtnPresetName));
            state.hit_rects.push((next_rc, HitId::BtnPresetNext));
            state.hit_rects.push((apply_rc, HitId::BtnPresetApply));

            self.draw_glass_button(
                prev_rc,
                "‹",
                theme::ACCENT_CYAN,
                state.hover_id == HitId::BtnPresetPrev,
                state.pressed_id == HitId::BtnPresetPrev,
            );
            self.draw_glass_button(
                name_rc,
                i18n_setup::preset_name(lang, state.selected_preset),
                if state.preset_dirty {
                    theme::SEMANTIC_WARNING
                } else {
                    theme::TEXT_SECONDARY
                },
                state.hover_id == HitId::BtnPresetName,
                state.pressed_id == HitId::BtnPresetName,
            );
            self.draw_glass_button(
                next_rc,
                "›",
                theme::ACCENT_CYAN,
                state.hover_id == HitId::BtnPresetNext,
                state.pressed_id == HitId::BtnPresetNext,
            );
            self.draw_glass_button(
                apply_rc,
                if state.preset_dirty {
                    tr(lang, "Apply*")
                } else {
                    tr(lang, "Apply")
                },
                if state.preset_dirty {
                    theme::SEMANTIC_WARNING
                } else {
                    theme::SEMANTIC_SUCCESS
                },
                state.hover_id == HitId::BtnPresetApply,
                state.pressed_id == HitId::BtnPresetApply,
            );
            let summary = i18n_setup::preset_summary(lang, state.selected_preset);
            let sum_px = if self.measure(FontRole::UiReg, 11, summary) > left_w - 28 {
                10
            } else {
                11
            };
            self.draw_text(
                cx + 14,
                row3_y + 74,
                cx + left_w - 12,
                FontRole::UiReg,
                sum_px,
                summary,
                theme::TEXT_MUTED,
            );
        }

        // Right: Direct Game Launcher Card (Series X / Series S)
        {
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            c.fill_rounded_rect(
                right_x,
                row3_y,
                right_w,
                row3_h,
                theme::RADIUS_CARD,
                theme::SURFACE_CARD,
            );
            c.stroke_rounded_rect(
                right_x,
                row3_y,
                right_w,
                row3_h,
                theme::RADIUS_CARD,
                theme::BORDER_SUBTLE,
            );
        }
        self.draw_text(
            right_x + 14,
            row3_y + 11,
            right_x + right_w - 14,
            FontRole::MonoBold,
            11,
            tr(lang, "DIRECT LAUNCH"),
            theme::TEXT_MUTED,
        );
        let lx_rc = UiRect::new(right_x + 12, row3_y + 34, (right_w - 30) / 2, 32);
        let ls_rc = UiRect::new(lx_rc.x + lx_rc.w + 6, row3_y + 34, (right_w - 30) / 2, 32);
        state.hit_rects.push((lx_rc, HitId::BtnLaunchX));
        state.hit_rects.push((ls_rc, HitId::BtnLaunchS));
        self.draw_glass_button(
            lx_rc,
            "▶ Series X",
            if state.path_valid {
                theme::ACCENT_CYAN
            } else {
                theme::TEXT_MUTED
            },
            state.hover_id == HitId::BtnLaunchX,
            state.pressed_id == HitId::BtnLaunchX,
        );
        self.draw_glass_button(
            ls_rc,
            "▶ Series S",
            if state.path_valid {
                theme::ACCENT_MAGENTA
            } else {
                theme::TEXT_MUTED
            },
            state.hover_id == HitId::BtnLaunchS,
            state.pressed_id == HitId::BtnLaunchS,
        );
        self.draw_text(
            right_x + 14,
            row3_y + 74,
            right_x + right_w - 12,
            FontRole::UiReg,
            11,
            tr(lang, "Or use series-x / s.cmd"),
            theme::TEXT_MUTED,
        );

        // =========================================================================
        // 4. PRIMARY ACTION & DEDICATED DOWNLOAD PROGRESS DOCK (y = 438..540)
        // =========================================================================
        let dock_y = 438;
        if state.download.active {
            let dock_h = 84;
            let frac = state.dl_progress_t.clamp(0.0, 1.0);
            let pct = (frac * 100.0).round() as u32;
            {
                let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
                c.fill_rounded_rect(cx, dock_y, cw, dock_h, theme::RADIUS_CARD, theme::SURFACE_CARD);
                c.stroke_rounded_rect(
                    cx,
                    dock_y,
                    cw,
                    dock_h,
                    theme::RADIUS_CARD,
                    with_alpha(theme::ACCENT_CYAN, 115),
                );
                let pulse = 0.65 + 0.35 * (state.anim_clock * 5.0).sin();
                c.fill_circle_aa(
                    (cx + 22) as f32,
                    (dock_y + 22) as f32,
                    4.0,
                    scale_alpha(theme::ACCENT_CYAN, pulse),
                );
                // Full-width gradient progress track (8px high)
                let bx = cx + 16;
                let by = dock_y + 40;
                let bw = cw - 32;
                c.fill_rounded_rect(bx, by, bw, 8, 4, theme::SURFACE_WELL);
                let fill_w = ((bw as f32) * frac).round() as i32;
                if fill_w >= 4 {
                    c.fill_rounded_h_gradient_3(
                        bx,
                        by,
                        fill_w,
                        8,
                        4,
                        theme::ACCENT_CYAN,
                        theme::ACCENT_VIOLET,
                        theme::ACCENT_MAGENTA,
                    );
                }
            }
            let dl_kind = state.download.kind;
            let is_fsr_dl = dl_kind == crate::ui_state::DownloadKind::AmdFsr240;
            let is_amdnr_dl = dl_kind == crate::ui_state::DownloadKind::AmdnrLauncher;
            let is_self_upd = dl_kind == crate::ui_state::DownloadKind::M0SelfUpdate;
            let stage_title: String = if is_self_upd {
                let tag = if state.self_update_tag.is_empty() {
                    "latest"
                } else {
                    state.self_update_tag.as_str()
                };
                i18n_setup::fmt_self_upd_stage(lang, &state.download.stage, tag)
            } else if is_amdnr_dl {
                if state.download.stage.eq_ignore_ascii_case("Verifying") {
                    tr(lang, "Verifying SHA-256 of Official AMDNR 0.3.5.8.30 Launcher...").to_owned()
                } else {
                    tr(lang, "Downloading Official AMDNR 0.3.5.8.30 (Mochi 0.1.1 + XeFG 6x)...").to_owned()
                }
            } else if is_fsr_dl {
                if state.download.stage.eq_ignore_ascii_case("Verifying") {
                    tr(lang, "Verifying SHA-256 & Installing AMD FSR 4.1.2 (SDK 2.4.0)...").to_owned()
                } else {
                    tr(lang, "Downloading AMD FSR 4.1.2 + FG 4.0.2 (SDK 2.4.0)...").to_owned()
                }
            } else if state.download.stage.eq_ignore_ascii_case("Verifying") {
                tr(lang, "Verifying SHA-256 of Official NeuralScreen v2.7.0...").to_owned()
            } else if state.download.stage.eq_ignore_ascii_case("Extracting") {
                tr(lang, "SHA-256 Verified • Extracting 5 Native DLLs...").to_owned()
            } else {
                tr(lang, "Downloading Official NeuralScreen v2.7.0 (DLSS 5)...").to_owned()
            };
            self.draw_text(
                cx + 34,
                dock_y + 13,
                cx + cw - 70,
                FontRole::UiBold,
                13,
                &stage_title,
                theme::TEXT_PRIMARY,
            );
            let pct_s = format!("{pct}%");
            self.draw_text_right(
                cx + cw - 16,
                dock_y + 13,
                cx + cw - 90,
                FontRole::MonoBold,
                14,
                &pct_s,
                theme::ACCENT_CYAN,
            );
            let done_mb = state.download.done_bytes as f64 / (1024.0 * 1024.0);
            let tot_mb = if state.download.total_bytes > 0 {
                state.download.total_bytes as f64 / (1024.0 * 1024.0)
            } else if is_self_upd {
                7.2
            } else if is_amdnr_dl {
                75.7
            } else if is_fsr_dl {
                83.3
            } else {
                218.7
            };
            let mb_txt = format!("{done_mb:.1} / {tot_mb:.1} MB");
            self.draw_text(
                cx + 16,
                dock_y + 57,
                cx + 260,
                FontRole::MonoReg,
                12,
                &mb_txt,
                theme::TEXT_SECONDARY,
            );
            let rate_txt = if is_self_upd && state.download.stage.eq_ignore_ascii_case("Applying") {
                tr(lang, "Atomic Swap  •  Relaunching Updated M0 Setup...").to_owned()
            } else if is_self_upd && state.download.stage.eq_ignore_ascii_case("Verifying") {
                tr(lang, "Checking SHA256SUMS.txt  •  PE Marker Guard").to_owned()
            } else if is_amdnr_dl && state.download.stage.eq_ignore_ascii_case("Verifying") {
                tr(lang, "Checking Pinned SHA-256  •  3zwr1/AMD-NR---OptiScaler").to_owned()
            } else if is_fsr_dl && state.download.stage.eq_ignore_ascii_case("Verifying") {
                tr(lang, "SHA-256 Verified  •  Placing into Larp\\bin\\fsr\\").to_owned()
            } else if state.download.stage.eq_ignore_ascii_case("Verifying") {
                tr(lang, "Checking Pinned SHA-256  •  perseval-BLR/NeuralScreen v2.7.0").to_owned()
            } else if state.download.stage.eq_ignore_ascii_case("Extracting") {
                tr(lang, "SHA-256 + CRC-32 Verified  •  Placing into Larp\\M0ModMenu\\neural\\").to_owned()
            } else if state.download.speed_mbps > 0.05 {
                i18n_setup::fmt_download_speed(lang, state.download.speed_mbps, state.download.eta_secs)
            } else {
                tr(lang, "Connecting to GitHub CDN...").to_owned()
            };
            self.draw_text_right(
                cx + cw - 16,
                dock_y + 57,
                cx + 230,
                FontRole::MonoReg,
                12,
                &rate_txt,
                theme::TEXT_MUTED,
            );
        } else {
            let pri_w = 368;
            let pri_rc = UiRect::new(cx, dock_y, pri_w, 48);
            let dl_rc = UiRect::new(cx + pri_w + 12, dock_y, cw - pri_w - 12, 48);
            state.hit_rects.push((pri_rc, HitId::BtnInstallPrimary));
            state.hit_rects.push((dl_rc, HitId::BtnDlss5));

            let pri_hov = state.hover_id == HitId::BtnInstallPrimary;
            let pri_prs = state.pressed_id == HitId::BtnInstallPrimary;
            let pri_label = if state.mod_menu_only {
                if state.already_installed {
                    tr(lang, "UPDATE F4 MOD MENU ONLY")
                } else {
                    tr(lang, "INSTALL F4 MOD MENU ONLY")
                }
            } else if state.already_installed {
                tr(lang, "UPDATE M0 MOD MENU")
            } else {
                tr(lang, "INSTALL M0 MOD MENU")
            };
            {
                let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
                let bright = if pri_prs { 0.85 } else if pri_hov { 1.0 } else { 0.92 };
                c.fill_rounded_h_gradient_3(
                    pri_rc.x,
                    pri_rc.y,
                    pri_rc.w,
                    pri_rc.h,
                    theme::RADIUS_CONTROL,
                    scale_alpha(theme::ACCENT_CYAN, bright),
                    scale_alpha(theme::ACCENT_VIOLET, bright),
                    scale_alpha(theme::ACCENT_MAGENTA, bright),
                );
                if pri_hov {
                    c.stroke_rounded_rect(
                        pri_rc.x,
                        pri_rc.y,
                        pri_rc.w,
                        pri_rc.h,
                        theme::RADIUS_CONTROL,
                        Rgba::new(255, 255, 255, 130),
                    );
                }
            }
            let plw = self.measure(FontRole::Title, 15, pri_label);
            self.draw_text(
                pri_rc.x + ((pri_rc.w - plw) / 2).max(8),
                pri_rc.y + 15,
                pri_rc.x + pri_rc.w - 8,
                FontRole::Title,
                15,
                pri_label,
                Rgba::new(255, 255, 255, 255),
            );

            let (dl_lbl, dl_accent, foot_hint) = if state.hw.is_nvidia {
                let (lbl, col) = if state.dlss5_ready {
                    (tr(lang, "✓ DLSS 5 Ready"), theme::SEMANTIC_SUCCESS)
                } else {
                    (tr(lang, "Download DLSS 5"), theme::ACCENT_CYAN)
                };
                (
                    lbl,
                    col,
                    tr(
                        lang,
                        "DLSS 5 streams official perseval-BLR/NeuralScreen v2.7.0 (SHA-256 verified). Shift+Click to import local folder.",
                    ),
                )
            } else {
                let (lbl, col) = if state.fsr_latest_ready {
                    (tr(lang, "✓ FSR 4.1.2 Ready"), theme::SEMANTIC_SUCCESS)
                } else {
                    (tr(lang, "Download FSR 4.1.2"), theme::ACCENT_CYAN)
                };
                let hint = if state.amd_nr_backend.is_installed() {
                    tr(
                        lang,
                        "AMD DLSS 5 detected! Coexists cleanly with M0. See Settings for AMDNR 0.3.5.8 / AMDLSS5 / NeuralHub.",
                    )
                } else {
                    tr(
                        lang,
                        "1-click installs FSR 4.1.2 + FG 4.0.2 (RX 9000/7000/6000). See Settings for AMDNR 0.3.5.8 & AMDLSS5.",
                    )
                };
                (lbl, col, hint)
            };
            self.draw_glass_button(
                dl_rc,
                dl_lbl,
                dl_accent,
                state.hover_id == HitId::BtnDlss5,
                state.pressed_id == HitId::BtnDlss5,
            );
            let (caption_txt, caption_col) = if let Some((ref msg, ok, _)) = state.status_banner {
                (
                    msg.as_str(),
                    if ok {
                        theme::SEMANTIC_SUCCESS
                    } else {
                        theme::SEMANTIC_DANGER
                    },
                )
            } else if state.mod_menu_only {
                (
                    tr(
                        lang,
                        "F4-Only Mode: installs dxgi.dll + Trainer DB only (skips Boost, HUD, Governor, DLSS 5 & options.ini).",
                    ),
                    theme::ACCENT_CYAN,
                )
            } else {
                (foot_hint, theme::TEXT_MUTED)
            };
            self.draw_text(
                cx + 2,
                dock_y + 58,
                cx + cw - 2,
                FontRole::UiReg,
                11,
                caption_txt,
                caption_col,
            );
        }
    }

    fn draw_standalone(&mut self, state: &mut LauncherState) {
        let lang = state.language;
        let pad = 20;
        let cx = CONTENT_X + pad;
        let cw = CONTENT_W - pad * 2; // 576px

        self.draw_text(
            cx,
            64,
            cx + cw,
            FontRole::Title,
            18,
            if state.standalone_only {
                tr(lang, "Universal GTA VI Trainer Injector")
            } else {
                tr(lang, "Standalone Universal Injector")
            },
            theme::TEXT_PRIMARY,
        );
        self.draw_text(
            cx,
            89,
            cx + cw,
            FontRole::UiReg,
            12,
            tr(
                lang,
                "Live-inject [F4] Mod Menu into Victory, Foxhunter, Darner, Vodka, Larp & any GTA VI PC port.",
            ),
            theme::TEXT_MUTED,
        );

        // =========================================================================
        // 1. LIVE TARGET PROCESS SCANNER CARD (y = 112..294, h = 182)
        // =========================================================================
        let proc_y = 112;
        let proc_h = 182;
        let has_target = !state.standalone_procs.is_empty();
        {
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            c.fill_rounded_rect(cx, proc_y, cw, proc_h, theme::RADIUS_CARD, theme::SURFACE_CARD);
            c.stroke_rounded_rect(
                cx,
                proc_y,
                cw,
                proc_h,
                theme::RADIUS_CARD,
                if has_target {
                    with_alpha(theme::ACCENT_CYAN, 115)
                } else {
                    theme::BORDER_SUBTLE
                },
            );
            c.fill_rect(cx + 14, proc_y + 142, cw - 28, 1, theme::BORDER_SUBTLE);
        }

        self.draw_text(
            cx + 16,
            proc_y + 12,
            cx + 310,
            FontRole::MonoBold,
            11,
            tr(lang, "TARGET PROCESS  •  ALL GTA VI PC PORTS"),
            theme::TEXT_MUTED,
        );
        let scan_rc = UiRect::new(cx + cw - 86, proc_y + 7, 72, 22);
        state.hit_rects.push((scan_rc, HitId::BtnScanProcesses));
        self.draw_glass_button(
            scan_rc,
            tr(lang, "Refresh"),
            theme::ACCENT_CYAN,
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
            cx + 270,
            FontRole::MonoBold,
            11,
            &status_txt,
            if has_target {
                theme::SEMANTIC_SUCCESS
            } else {
                theme::SEMANTIC_WARNING
            },
        );

        let list_y = proc_y + 36;
        if state.standalone_procs.is_empty() {
            let empty_rc = UiRect::new(cx + 14, list_y + 6, cw - 28, 86);
            {
                let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
                c.fill_rounded_rect(
                    empty_rc.x,
                    empty_rc.y,
                    empty_rc.w,
                    empty_rc.h,
                    theme::RADIUS_CONTROL,
                    theme::SURFACE_WELL,
                );
                c.stroke_rounded_rect(
                    empty_rc.x,
                    empty_rc.y,
                    empty_rc.w,
                    empty_rc.h,
                    theme::RADIUS_CONTROL,
                    theme::BORDER_SUBTLE,
                );
            }
            let l1 = tr(
                lang,
                "Launch Victory, Foxhunter, Darner, Vodka, Larp, or any GTA VI PC port...",
            );
            let w1 = self.measure(FontRole::UiBold, 13, l1);
            self.draw_text(
                empty_rc.x + ((empty_rc.w - w1) / 2).max(12),
                empty_rc.y + 22,
                empty_rc.x + empty_rc.w - 12,
                FontRole::UiBold,
                13,
                l1,
                theme::TEXT_SECONDARY,
            );
            let l2 = tr(
                lang,
                "Auto-detects any running port every 1.5s — or turn on Show All DX12 Apps below.",
            );
            let w2 = self.measure(FontRole::UiReg, 11, l2);
            self.draw_text(
                empty_rc.x + ((empty_rc.w - w2) / 2).max(12),
                empty_rc.y + 48,
                empty_rc.x + empty_rc.w - 12,
                FontRole::UiReg,
                11,
                l2,
                theme::TEXT_MUTED,
            );
        } else {
            let row_hits = [HitId::ProcRow0, HitId::ProcRow1, HitId::ProcRow2];
            let sel_pid = state
                .selected_target()
                .map(|t| t.pid)
                .unwrap_or(0);
            let visible: Vec<_> = state.standalone_procs.iter().take(3).cloned().collect();
            for (idx, proc_info) in visible.iter().enumerate() {
                let ry = list_y + idx as i32 * 34;
                let row_rc = UiRect::new(cx + 14, ry, cw - 28, 30);
                let hit = row_hits[idx];
                state.hit_rects.push((row_rc, hit));
                let selected = proc_info.pid == sel_pid;
                let hovered = state.hover_id == hit;
                let tag_col = match proc_info.port_tag {
                    "VICTORY" => theme::SEMANTIC_WARNING,
                    "FOXHUNTER" => Rgba::new(251, 146, 60, 255),
                    "DARNER" => theme::ACCENT_CYAN,
                    "VODKA" => Rgba::new(56, 189, 248, 255),
                    "LARP" => theme::ACCENT_VIOLET,
                    "CLANCY" => theme::SEMANTIC_SUCCESS,
                    "GTA VI" | "GTA VI PORT" => theme::ACCENT_MAGENTA,
                    _ => theme::TEXT_SECONDARY,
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
                            with_alpha(theme::ACCENT_CYAN, 24)
                        } else if hovered {
                            Rgba::new(26, 32, 48, 255)
                        } else {
                            theme::SURFACE_WELL
                        },
                    );
                    c.stroke_rounded_rect(
                        row_rc.x,
                        row_rc.y,
                        row_rc.w,
                        row_rc.h,
                        theme::RADIUS_CONTROL,
                        if selected {
                            with_alpha(theme::ACCENT_CYAN, 160)
                        } else if hovered {
                            theme::BORDER_MEDIUM
                        } else {
                            theme::BORDER_SUBTLE
                        },
                    );
                    c.fill_circle_aa(
                        (row_rc.x + 14) as f32,
                        (row_rc.y + 15) as f32,
                        3.5,
                        if selected {
                            theme::ACCENT_CYAN
                        } else {
                            theme::TEXT_MUTED
                        },
                    );
                }
                self.draw_text(
                    row_rc.x + 26,
                    row_rc.y + 7,
                    row_rc.x + 245,
                    FontRole::MonoBold,
                    12,
                    &proc_info.exe_name,
                    if selected {
                        theme::TEXT_PRIMARY
                    } else {
                        theme::TEXT_SECONDARY
                    },
                );
                let pid_txt = format!("PID {}", proc_info.pid);
                self.draw_text(
                    row_rc.x + 252,
                    row_rc.y + 8,
                    row_rc.x + 340,
                    FontRole::MonoReg,
                    11,
                    &pid_txt,
                    theme::TEXT_MUTED,
                );
                // Port tag pill
                let tag_w = (self.measure(FontRole::MonoBold, 10, proc_info.port_tag) + 14).max(52);
                let tag_x = row_rc.x + 346;
                {
                    let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
                    c.fill_rounded_rect(
                        tag_x,
                        row_rc.y + 6,
                        tag_w,
                        18,
                        9,
                        with_alpha(tag_col, 28),
                    );
                    c.stroke_rounded_rect(
                        tag_x,
                        row_rc.y + 6,
                        tag_w,
                        18,
                        9,
                        with_alpha(tag_col, 110),
                    );
                }
                self.draw_text(
                    tag_x + 7,
                    row_rc.y + 9,
                    tag_x + tag_w - 4,
                    FontRole::MonoBold,
                    10,
                    proc_info.port_tag,
                    tag_col,
                );
                let (st_lbl, st_col) = if proc_info.already_injected {
                    (tr(lang, "✓ INJECTED"), theme::SEMANTIC_SUCCESS)
                } else if proc_info.access_denied {
                    (tr(lang, "ADMIN REQ"), theme::SEMANTIC_WARNING)
                } else if !proc_info.has_dx12 {
                    (tr(lang, "STARTING..."), theme::TEXT_MUTED)
                } else {
                    (tr(lang, "READY"), theme::ACCENT_CYAN)
                };
                self.draw_text_right(
                    row_rc.x + row_rc.w - 12,
                    row_rc.y + 8,
                    tag_x + tag_w + 8,
                    FontRole::MonoBold,
                    11,
                    st_lbl,
                    st_col,
                );
            }
        }

        // Bottom toggle strip inside Card 1 (y = 258..288)
        let opt_y = proc_y + 149;
        let auto_rc = UiRect::new(cx + 14, opt_y, 266, 26);
        let allp_rc = UiRect::new(cx + 296, opt_y, 266, 26);
        state.hit_rects.push((auto_rc, HitId::ToggleAutoInject));
        state.hit_rects.push((allp_rc, HitId::ToggleShowAllProcs));
        for (rc, hit, lbl, anim_t, on_col) in [
            (
                auto_rc,
                HitId::ToggleAutoInject,
                tr(lang, "Auto-Inject when game starts"),
                state.toggle_auto_inj_t,
                theme::SEMANTIC_SUCCESS,
            ),
            (
                allp_rc,
                HitId::ToggleShowAllProcs,
                tr(lang, "Show all running DX12 apps"),
                state.toggle_all_procs_t,
                theme::ACCENT_CYAN,
            ),
        ] {
            if state.hover_id == hit {
                let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
                c.fill_rounded_rect(rc.x, rc.y, rc.w, rc.h, 6, Rgba::new(255, 255, 255, 8));
            }
            self.draw_text(
                rc.x + 6,
                rc.y + 6,
                rc.x + rc.w - 50,
                FontRole::UiMed,
                12,
                lbl,
                theme::TEXT_SECONDARY,
            );
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            c.draw_toggle_switch(rc.x + rc.w - 44, rc.y + 3, 38, 19, anim_t, on_col, 1.0);
        }

        // =========================================================================
        // 2. STANDALONE PAYLOAD & PORT MODS EXPORT CARD (y = 304..424, h = 120)
        // =========================================================================
        let pay_y = 304;
        let pay_h = 120;
        {
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            c.fill_rounded_rect(cx, pay_y, cw, pay_h, theme::RADIUS_CARD, theme::SURFACE_CARD);
            c.stroke_rounded_rect(cx, pay_y, cw, pay_h, theme::RADIUS_CARD, theme::BORDER_SUBTLE);
        }
        self.draw_text(
            cx + 16,
            pay_y + 11,
            cx + 360,
            FontRole::MonoBold,
            11,
            tr(lang, "STANDALONE PAYLOAD  •  ZERO DXGI.DLL PROXY"),
            theme::TEXT_MUTED,
        );
        self.draw_text_right(
            cx + cw - 16,
            pay_y + 11,
            cx + 360,
            FontRole::MonoBold,
            10,
            if state.custom_dll_path.is_some() {
                tr(lang, "CUSTOM DLL")
            } else {
                tr(lang, "BUILT-IN [F4] ONLY")
            },
            if state.custom_dll_path.is_some() {
                theme::ACCENT_MAGENTA
            } else {
                theme::ACCENT_CYAN
            },
        );

        let well_rc = UiRect::new(cx + 14, pay_y + 34, cw - 28, 34);
        {
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            c.fill_rounded_rect(
                well_rc.x,
                well_rc.y,
                well_rc.w,
                well_rc.h,
                theme::RADIUS_CONTROL,
                theme::SURFACE_WELL,
            );
            c.stroke_rounded_rect(
                well_rc.x,
                well_rc.y,
                well_rc.w,
                well_rc.h,
                theme::RADIUS_CONTROL,
                with_alpha(theme::ACCENT_CYAN, 70),
            );
            c.fill_circle_aa(
                (well_rc.x + 14) as f32,
                (well_rc.y + 17) as f32,
                3.2,
                if state.custom_dll_path.is_some() {
                    theme::ACCENT_MAGENTA
                } else {
                    theme::ACCENT_CYAN
                },
            );
        }
        let pay_desc = if let Some(ref p) = state.custom_dll_path {
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("custom.dll");
            i18n_setup::fmt_custom_dll_desc(lang, name, &p.display().to_string())
        } else {
            tr(
                lang,
                "Built-in M0ModMenu.dll + Trainer DB  •  [F4] Mod Menu Only (skips Boost & INI)",
            )
            .to_owned()
        };
        let well_text_max = if state.custom_dll_path.is_some() {
            well_rc.x + well_rc.w - 94
        } else {
            well_rc.x + well_rc.w - 10
        };
        self.draw_text(
            well_rc.x + 24,
            well_rc.y + 10,
            well_text_max,
            FontRole::UiMed,
            12,
            &pay_desc,
            theme::TEXT_PRIMARY,
        );
        if state.custom_dll_path.is_some() {
            let clr_rc = UiRect::new(well_rc.x + well_rc.w - 86, well_rc.y + 5, 80, 24);
            state.hit_rects.push((clr_rc, HitId::BtnClearCustomDll));
            self.draw_glass_button(
                clr_rc,
                tr(lang, "Use M0"),
                theme::ACCENT_CYAN,
                state.hover_id == HitId::BtnClearCustomDll,
                state.pressed_id == HitId::BtnClearCustomDll,
            );
        }

        // Secondary buttons row inside Card 2 (y = 380..412)
        let btn_y = pay_y + 78;
        let btn_w = (cw - 28 - 10) / 2;
        let custom_rc = UiRect::new(cx + 14, btn_y, btn_w, 32);
        let export_rc = UiRect::new(cx + 14 + btn_w + 10, btn_y, btn_w, 32);
        state.hit_rects.push((custom_rc, HitId::BtnBrowseCustomDll));
        state.hit_rects.push((export_rc, HitId::BtnExportStandalone));
        self.draw_glass_button(
            custom_rc,
            tr(lang, "Pick Custom .dll / .asi Mod"),
            theme::ACCENT_VIOLET,
            state.hover_id == HitId::BtnBrowseCustomDll,
            state.pressed_id == HitId::BtnBrowseCustomDll,
        );
        self.draw_glass_button(
            export_rc,
            tr(lang, "Export M0ModMenu.dll to Port mods\\"),
            theme::ACCENT_CYAN,
            state.hover_id == HitId::BtnExportStandalone,
            state.pressed_id == HitId::BtnExportStandalone,
        );

        // =========================================================================
        // 3. PRIMARY LIVE INJECT ACTION DOCK (y = 438..516)
        // =========================================================================
        let dock_y = 438;
        let inj_rc = UiRect::new(cx, dock_y, cw, 48);
        state.hit_rects.push((inj_rc, HitId::BtnInjectNow));
        let inj_hov = state.hover_id == HitId::BtnInjectNow;
        let inj_prs = state.pressed_id == HitId::BtnInjectNow;

        let inj_label = if let Some(target) = state.selected_target() {
            let exe_up = target.exe_name.to_ascii_uppercase();
            if let Some(ref custom) = state.custom_dll_path {
                let dname = custom
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("DLL")
                    .to_ascii_uppercase();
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
            let bright = if !has_target {
                0.42
            } else if inj_prs {
                0.85
            } else if inj_hov {
                1.0
            } else {
                0.92
            };
            c.fill_rounded_h_gradient_3(
                inj_rc.x,
                inj_rc.y,
                inj_rc.w,
                inj_rc.h,
                theme::RADIUS_CONTROL,
                scale_alpha(theme::ACCENT_CYAN, bright),
                scale_alpha(theme::ACCENT_VIOLET, bright),
                scale_alpha(theme::ACCENT_MAGENTA, bright),
            );
            if inj_hov {
                c.stroke_rounded_rect(
                    inj_rc.x,
                    inj_rc.y,
                    inj_rc.w,
                    inj_rc.h,
                    theme::RADIUS_CONTROL,
                    Rgba::new(255, 255, 255, 130),
                );
            }
        }
        let lbl_px = if self.measure(FontRole::Title, 15, &inj_label) > inj_rc.w - 24 {
            13
        } else {
            15
        };
        let plw = self.measure(FontRole::Title, lbl_px, &inj_label);
        self.draw_text(
            inj_rc.x + ((inj_rc.w - plw) / 2).max(10),
            inj_rc.y + (48 - lbl_px) / 2 - 1,
            inj_rc.x + inj_rc.w - 10,
            FontRole::Title,
            lbl_px,
            &inj_label,
            Rgba::new(255, 255, 255, 255),
        );

        let (caption_txt, caption_col) = if let Some((ref msg, ok, _)) = state.status_banner {
            (
                msg.as_str(),
                if ok {
                    theme::SEMANTIC_SUCCESS
                } else {
                    theme::SEMANTIC_DANGER
                },
            )
        } else {
            (
                tr(
                    lang,
                    "Works on Victory, Foxhunter, Darner, Vodka, Larp, Clancy & all PC ports. Zero dxgi.dll edits.",
                ),
                theme::TEXT_MUTED,
            )
        };
        self.draw_text(
            cx + 2,
            dock_y + 58,
            cx + cw - 2,
            FontRole::UiReg,
            11,
            caption_txt,
            caption_col,
        );
    }

    fn draw_keybinds(&mut self, state: &mut LauncherState) {
        let lang = state.language;
        let pad = 20;
        let cx = CONTENT_X + pad;
        let cw = CONTENT_W - pad * 2;

        self.draw_text(
            cx,
            66,
            cx + cw,
            FontRole::Title,
            18,
            tr(lang, "Hotkey Matrix"),
            theme::TEXT_PRIMARY,
        );
        self.draw_text(
            cx,
            92,
            cx + cw,
            FontRole::UiReg,
            13,
            tr(
                lang,
                "Click any keycap card below, then press a key to bind. Changes write cleanly to M0Config.ini.",
            ),
            theme::TEXT_MUTED,
        );

        let gap = 12;
        let card_w = (cw - gap * 2) / 3;
        let card_y = 126;
        let card_h = 166;
        let slots = [
            (
                1u8,
                HitId::KeyCardMenu,
                tr(lang, "M0 BOOST MENU"),
                vk_display_name(state.open_vk),
                if state.standalone_only {
                    tr(lang, "Disabled (Standalone Mode)")
                } else if state.mod_menu_only {
                    tr(lang, "Disabled (F4-Only Mode)")
                } else {
                    tr(lang, "Open / close Boost overlay")
                },
                if state.mod_menu_only {
                    theme::TEXT_MUTED
                } else {
                    theme::ACCENT_CYAN
                },
            ),
            (
                2u8,
                HitId::KeyCardTrainer,
                tr(lang, "GTA VI TRAINER"),
                vk_display_name(state.trainer_vk),
                tr(lang, "Open Trainer & Swap"),
                theme::ACCENT_VIOLET,
            ),
            (
                3u8,
                HitId::KeyCardWaypoint,
                tr(lang, "WAYPOINT TP"),
                vk_display_name(state.waypoint_vk),
                tr(lang, "Instant map teleport"),
                theme::ACCENT_MAGENTA,
            ),
        ];

        for (i, (slot_id, hit, title, key_name, sub, accent)) in slots.iter().enumerate() {
            let x = cx + i as i32 * (card_w + gap);
            let rc = UiRect::new(x, card_y, card_w, card_h);
            state.hit_rects.push((rc, *hit));
            let capturing = state.capturing_slot == *slot_id;
            let hovered = state.hover_id == *hit;
            let pulse = if capturing {
                0.55 + 0.45 * (state.anim_clock * 6.0).sin()
            } else {
                1.0
            };
            {
                let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
                c.fill_rounded_rect(
                    rc.x,
                    rc.y,
                    rc.w,
                    rc.h,
                    theme::RADIUS_CARD,
                    if capturing {
                        with_alpha(theme::ACCENT_CYAN, 24)
                    } else if hovered {
                        Rgba::new(22, 27, 42, 255)
                    } else {
                        theme::SURFACE_CARD
                    },
                );
                c.stroke_rounded_rect(
                    rc.x,
                    rc.y,
                    rc.w,
                    rc.h,
                    theme::RADIUS_CARD,
                    if capturing {
                        scale_alpha(theme::ACCENT_CYAN, pulse)
                    } else if hovered {
                        with_alpha(*accent, 130)
                    } else {
                        theme::BORDER_SUBTLE
                    },
                );
                // Top accent pill dot
                c.fill_circle_aa((rc.x + 16) as f32, (rc.y + 20) as f32, 3.2, *accent);

                // Interactive physical 3D Keycap Pill centered inside card
                let kw = rc.w - 36;
                let kh = 52;
                let kx = rc.x + 18;
                let ky = rc.y + 52;
                c.fill_rounded_rect(kx, ky + 3, kw, kh, 10, Rgba::new(5, 7, 12, 230));
                c.fill_rounded_rect(kx, ky, kw, kh, 10, theme::SURFACE_KEYCAP);
                c.stroke_rounded_rect(
                    kx,
                    ky,
                    kw,
                    kh,
                    10,
                    if capturing {
                        scale_alpha(theme::ACCENT_CYAN, pulse)
                    } else {
                        with_alpha(*accent, 118)
                    },
                );
                c.fill_rect(kx + 10, ky + 1, kw - 20, 1, Rgba::new(255, 255, 255, 38));
            }
            self.draw_text(
                rc.x + 26,
                rc.y + 13,
                rc.x + rc.w - 10,
                FontRole::MonoBold,
                11,
                title,
                theme::TEXT_MUTED,
            );
            let cap_txt = if capturing {
                tr(lang, "Press any key...")
            } else {
                key_name
            };
            let cap_px = if capturing { 13 } else { 18 };
            let cap_role = if capturing {
                FontRole::UiBold
            } else {
                FontRole::MonoBold
            };
            let tw = self.measure(cap_role, cap_px, cap_txt);
            self.draw_text(
                rc.x + ((rc.w - tw) / 2).max(10),
                rc.y + 52 + (52 - cap_px) / 2 - 2,
                rc.x + rc.w - 10,
                cap_role,
                cap_px,
                cap_txt,
                if capturing {
                    theme::ACCENT_CYAN
                } else {
                    theme::TEXT_PRIMARY
                },
            );
            let sw = self.measure(FontRole::UiReg, 12, sub);
            self.draw_text(
                rc.x + ((rc.w - sw) / 2).max(8),
                rc.y + 124,
                rc.x + rc.w - 8,
                FontRole::UiReg,
                12,
                sub,
                theme::TEXT_MUTED,
            );
        }

        // Conflict Guard Banner
        let guard_y = 308;
        let guard_h = 84;
        {
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            c.fill_rounded_rect(
                cx,
                guard_y,
                cw,
                guard_h,
                theme::RADIUS_CARD,
                Rgba::new(245, 158, 11, 20),
            );
            c.stroke_rounded_rect(
                cx,
                guard_y,
                cw,
                guard_h,
                theme::RADIUS_CARD,
                Rgba::new(245, 158, 11, 95),
            );
            c.draw_warning_icon(cx + 24, guard_y + 26, theme::SEMANTIC_WARNING);
        }
        self.draw_text(
            cx + 42,
            guard_y + 16,
            cx + cw - 16,
            FontRole::UiBold,
            13,
            tr(lang, "Built-In Hotkey Conflict Guard"),
            Rgba::new(253, 224, 138, 255),
        );
        self.draw_text(
            cx + 42,
            guard_y + 38,
            cx + cw - 16,
            FontRole::UiReg,
            12,
            tr(
                lang,
                "Larp reserves F5 & F7–F10 (blocked automatically). Press Esc to cancel key capture.",
            ),
            theme::TEXT_SECONDARY,
        );
        self.draw_text(
            cx + 42,
            guard_y + 56,
            cx + cw - 16,
            FontRole::UiReg,
            12,
            tr(
                lang,
                "Press Backspace or Delete while capturing Waypoint to disable it  •  Tab switches Boost / Trainer.",
            ),
            theme::TEXT_MUTED,
        );

        // Floating Unsaved Changes / Save Keys Bar
        let bar_y = 468;
        let bar_h = 54;
        let save_rc = UiRect::new(cx + cw - 142, bar_y + 9, 130, 36);
        state.hit_rects.push((save_rc, HitId::BtnSaveKeys));
        {
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            c.fill_rounded_rect(
                cx,
                bar_y,
                cw,
                bar_h,
                theme::RADIUS_CARD,
                if state.keys_dirty {
                    Rgba::new(16, 185, 129, 26)
                } else {
                    theme::SURFACE_CARD
                },
            );
            c.stroke_rounded_rect(
                cx,
                bar_y,
                cw,
                bar_h,
                theme::RADIUS_CARD,
                if state.keys_dirty {
                    Rgba::new(16, 185, 129, 120)
                } else {
                    theme::BORDER_SUBTLE
                },
            );
            c.fill_circle_aa(
                (cx + 20) as f32,
                (bar_y + 27) as f32,
                3.6,
                if state.keys_dirty {
                    theme::SEMANTIC_WARNING
                } else {
                    theme::SEMANTIC_SUCCESS
                },
            );
        }
        self.draw_text(
            cx + 32,
            bar_y + 18,
            save_rc.x - 12,
            FontRole::UiBold,
            13,
            if state.keys_dirty {
                tr(lang, "Unsaved hotkey changes — click Save Keys to apply")
            } else if state.standalone_only {
                tr(lang, "Hotkeys synced with Standalone M0Config.ini")
            } else {
                tr(lang, "Hotkeys synced with M0Config.ini")
            },
            if state.keys_dirty {
                theme::TEXT_PRIMARY
            } else {
                theme::TEXT_SECONDARY
            },
        );
        self.draw_glass_button(
            save_rc,
            if state.keys_dirty {
                tr(lang, "Save Keys *")
            } else {
                tr(lang, "Save Keys")
            },
            theme::SEMANTIC_SUCCESS,
            state.hover_id == HitId::BtnSaveKeys,
            state.pressed_id == HitId::BtnSaveKeys,
        );
    }

    fn draw_settings(&mut self, state: &mut LauncherState) {
        use m0_mod_menu::config::Language;

        let lang = state.language;
        let pad = 20;
        let cx = CONTENT_X + pad;
        let cw = CONTENT_W - pad * 2;

        self.draw_text(
            cx,
            62,
            cx + cw,
            FontRole::Title,
            18,
            tr(lang, "Settings & Maintenance"),
            theme::TEXT_PRIMARY,
        );
        self.draw_text(
            cx,
            86,
            cx + cw,
            FontRole::UiReg,
            12,
            if state.standalone_only {
                tr(
                    lang,
                    "Choose injector & in-game language, GitHub auto-updates, and standalone bundle maintenance.",
                )
            } else {
                tr(
                    lang,
                    "Choose launcher & in-game language, manage GitHub auto-updates, config behavior, and uninstallation.",
                )
            },
            theme::TEXT_MUTED,
        );

        // Preferences Card: Language Selector (3 pills) + Toggle Switches
        let pref_y = 108;
        let pref_h = if state.standalone_only { 120 } else { 198 };
        {
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            c.fill_rounded_rect(cx, pref_y, cw, pref_h, theme::RADIUS_CARD, theme::SURFACE_CARD);
            c.stroke_rounded_rect(cx, pref_y, cw, pref_h, theme::RADIUS_CARD, theme::BORDER_SUBTLE);
            c.fill_rect(cx + 16, pref_y + 42, cw - 32, 1, theme::BORDER_SUBTLE);
            c.fill_rect(cx + 16, pref_y + 81, cw - 32, 1, theme::BORDER_SUBTLE);
            if !state.standalone_only {
                c.fill_rect(cx + 16, pref_y + 120, cw - 32, 1, theme::BORDER_SUBTLE);
                c.fill_rect(cx + 16, pref_y + 159, cw - 32, 1, theme::BORDER_SUBTLE);
            }
        }

        // Row 0: Launcher + In-Game UI Language (English | Türkçe | 简体中文)
        let lang_row_y = pref_y + 4;
        self.draw_text(
            cx + 18,
            lang_row_y + 3,
            cx + cw - 270,
            FontRole::UiBold,
            12,
            "UI Language / Dil / 界面语言",
            theme::TEXT_PRIMARY,
        );
        self.draw_text(
            cx + 18,
            lang_row_y + 19,
            cx + cw - 270,
            FontRole::UiReg,
            11,
            tr(lang, "Applies instantly to Launcher & in-game [F4] / [Insert]."),
            theme::TEXT_MUTED,
        );
        let pill_w = 78;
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
            let active = state.language == lang_val;
            let hov = state.hover_id == hit_id;
            let pressed = state.pressed_id == hit_id;
            let (bg, brd, txt_col) = if active {
                (
                    Rgba::new(0, 216, 255, 42),
                    theme::ACCENT_CYAN,
                    theme::TEXT_PRIMARY,
                )
            } else if pressed {
                (
                    Rgba::new(255, 255, 255, 18),
                    theme::BORDER_MEDIUM,
                    theme::TEXT_PRIMARY,
                )
            } else if hov {
                (
                    Rgba::new(255, 255, 255, 12),
                    theme::BORDER_MEDIUM,
                    theme::TEXT_PRIMARY,
                )
            } else {
                (
                    Rgba::new(14, 18, 30, 175),
                    theme::BORDER_SUBTLE,
                    theme::TEXT_SECONDARY,
                )
            };
            {
                let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
                c.fill_rounded_rect(prc.x, prc.y, prc.w, prc.h, 7, bg);
                c.stroke_rounded_rect(prc.x, prc.y, prc.w, prc.h, 7, brd);
            }
            let lbl = if active {
                format!("✓ {label}")
            } else {
                label.to_owned()
            };
            let tw = self.measure(FontRole::UiBold, 11, &lbl);
            let tx = prc.x + ((prc.w - tw) / 2).max(4);
            self.draw_text(tx, prc.y + 6, prc.x + prc.w - 3, FontRole::UiBold, 11, &lbl, txt_col);
        }

        if state.standalone_only {
            let row1_rc = UiRect::new(cx + 8, pref_y + 44, cw - 16, 36);
            let row2_rc = UiRect::new(cx + 8, pref_y + 83, cw - 16, 35);
            state.hit_rects.push((row1_rc, HitId::ToggleAutoUpdate));
            state.hit_rects.push((row2_rc, HitId::ToggleAutoInstall));
            for (rc, hit, title, desc, anim_t, on_col) in [
                (
                    row1_rc,
                    HitId::ToggleAutoUpdate,
                    tr(lang, "Auto-check GitHub for updates on launch"),
                    tr(
                        lang,
                        "Non-blocking WinHTTP check on startup in both Setup and in-game overlay.",
                    ),
                    state.toggle_upd_t,
                    theme::SEMANTIC_SUCCESS,
                ),
                (
                    row2_rc,
                    HitId::ToggleAutoInstall,
                    tr(lang, "Auto-download & install M0 updates (SHA-256 verified)"),
                    tr(
                        lang,
                        "Self-updates Setup EXE & live-swaps dxgi.dll + trainer DB automatically.",
                    ),
                    state.toggle_auto_inst_t,
                    theme::ACCENT_CYAN,
                ),
            ] {
                if state.hover_id == hit {
                    let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
                    c.fill_rounded_rect(rc.x, rc.y, rc.w, rc.h, 8, Rgba::new(255, 255, 255, 8));
                }
                self.draw_text(
                    rc.x + 10,
                    rc.y + 2,
                    rc.x + rc.w - 72,
                    FontRole::UiBold,
                    12,
                    title,
                    theme::TEXT_PRIMARY,
                );
                self.draw_text(
                    rc.x + 10,
                    rc.y + 18,
                    rc.x + rc.w - 72,
                    FontRole::UiReg,
                    11,
                    desc,
                    theme::TEXT_MUTED,
                );
                let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
                c.draw_toggle_switch(rc.x + rc.w - 56, rc.y + 7, 44, 21, anim_t, on_col, 1.0);
            }

            // Universal GTA VI PC Port Compatibility & Staged Bundle Card
            let info_y = 240;
            let info_h = 132;
            {
                let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
                c.fill_rounded_rect(cx, info_y, cw, info_h, theme::RADIUS_CARD, theme::SURFACE_CARD);
                c.stroke_rounded_rect(
                    cx,
                    info_y,
                    cw,
                    info_h,
                    theme::RADIUS_CARD,
                    with_alpha(theme::ACCENT_CYAN, 90),
                );
            }
            self.draw_text(
                cx + 16,
                info_y + 12,
                cx + 360,
                FontRole::MonoBold,
                11,
                tr(lang, "UNIVERSAL GTA VI PC PORT COMPATIBILITY"),
                theme::TEXT_MUTED,
            );
            self.draw_text_right(
                cx + cw - 16,
                info_y + 12,
                cx + 350,
                FontRole::MonoBold,
                10,
                tr(lang, "ZERO DXGI.DLL PROXY"),
                theme::ACCENT_CYAN,
            );
            self.draw_text(
                cx + 16,
                info_y + 34,
                cx + cw - 16,
                FontRole::UiMed,
                12,
                tr(
                    lang,
                    "Supports Victory, Foxhunter, Darner, Vodka, Larp, Clancy & any future DX12 GTA VI PC port.",
                ),
                theme::TEXT_PRIMARY,
            );
            let stage_dir_s = crate::ops::standalone_stage_dir().display().to_string();
            let cfg_display = format!("Bundle: {stage_dir_s}");
            self.draw_text(
                cx + 16,
                info_y + 58,
                cx + cw - 16,
                FontRole::MonoReg,
                11,
                &cfg_display,
                theme::TEXT_MUTED,
            );
            let b_y = info_y + 84;
            let b_w = (cw - 32 - 12) / 2;
            let open_rc = UiRect::new(cx + 16, b_y, b_w, 34);
            let clean_rc = UiRect::new(cx + 16 + b_w + 12, b_y, b_w, 34);
            state.hit_rects.push((open_rc, HitId::BtnOpenStandaloneDir));
            state
                .hit_rects
                .push((clean_rc, HitId::BtnCleanStandaloneCache));
            self.draw_glass_button(
                open_rc,
                tr(lang, "Open Bundle Folder"),
                theme::ACCENT_CYAN,
                state.hover_id == HitId::BtnOpenStandaloneDir,
                state.pressed_id == HitId::BtnOpenStandaloneDir,
            );
            self.draw_glass_button(
                clean_rc,
                tr(lang, "Clean Staged Cache"),
                theme::SEMANTIC_WARNING,
                state.hover_id == HitId::BtnCleanStandaloneCache,
                state.pressed_id == HitId::BtnCleanStandaloneCache,
            );
            return;
        }

        let row1_rc = UiRect::new(cx + 8, pref_y + 44, cw - 16, 36);
        let row2_rc = UiRect::new(cx + 8, pref_y + 83, cw - 16, 36);
        let row3_rc = UiRect::new(cx + 8, pref_y + 122, cw - 16, 36);
        let row4_rc = UiRect::new(cx + 8, pref_y + 161, cw - 16, 35);
        state.hit_rects.push((row1_rc, HitId::ToggleModMenuOnly));
        state.hit_rects.push((row2_rc, HitId::ToggleAutoUpdate));
        state.hit_rects.push((row3_rc, HitId::ToggleAutoInstall));
        state.hit_rects.push((row4_rc, HitId::TogglePurge));

        for (rc, hit, title, desc, anim_t, on_col) in [
            (
                row1_rc,
                HitId::ToggleModMenuOnly,
                tr(lang, "Only inject [F4] Mod Menu (Trainer Only)"),
                tr(
                    lang,
                    "Skips Boost, HUD, Governor, DLSS 5 & options.ini edits; keeps [Insert] free.",
                ),
                state.toggle_mod_only_t,
                theme::ACCENT_CYAN,
            ),
            (
                row2_rc,
                HitId::ToggleAutoUpdate,
                tr(lang, "Auto-check GitHub for updates on launch"),
                tr(
                    lang,
                    "Non-blocking WinHTTP check on startup in both Setup and in-game overlay.",
                ),
                state.toggle_upd_t,
                theme::SEMANTIC_SUCCESS,
            ),
            (
                row3_rc,
                HitId::ToggleAutoInstall,
                tr(lang, "Auto-download & install M0 updates (SHA-256 verified)"),
                tr(
                    lang,
                    "Self-updates Setup EXE & live-swaps dxgi.dll + trainer DB automatically.",
                ),
                state.toggle_auto_inst_t,
                theme::ACCENT_CYAN,
            ),
            (
                row4_rc,
                HitId::TogglePurge,
                tr(lang, "Delete saved M0ModMenu settings when uninstalling"),
                tr(
                    lang,
                    "Also removes M0Config.ini, saved slots, and Protagonist Swap settings.",
                ),
                state.toggle_purge_t,
                theme::SEMANTIC_WARNING,
            ),
        ] {
            if state.hover_id == hit {
                let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
                c.fill_rounded_rect(rc.x, rc.y, rc.w, rc.h, 8, Rgba::new(255, 255, 255, 8));
            }
            self.draw_text(
                rc.x + 10,
                rc.y + 2,
                rc.x + rc.w - 72,
                FontRole::UiBold,
                12,
                title,
                theme::TEXT_PRIMARY,
            );
            self.draw_text(
                rc.x + 10,
                rc.y + 18,
                rc.x + rc.w - 72,
                FontRole::UiReg,
                11,
                desc,
                theme::TEXT_MUTED,
            );
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            c.draw_toggle_switch(rc.x + rc.w - 56, rc.y + 7, 44, 21, anim_t, on_col, 1.0);
        }

        // AMD FSR 4.1.2 & AMD DLSS 5 Add-Ons Card (available on every GPU!)
        let info_y = 314;
        let info_h = 84;
        {
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            c.fill_rounded_rect(cx, info_y, cw, info_h, theme::RADIUS_CARD, theme::SURFACE_CARD);
            c.stroke_rounded_rect(cx, info_y, cw, info_h, theme::RADIUS_CARD, theme::BORDER_SUBTLE);
        }
        self.draw_text(
            cx + 16,
            info_y + 9,
            cx + 340,
            FontRole::MonoBold,
            11,
            tr(lang, "AMD FSR 4.1.2 & AMD DLSS 5 ADD-ONS"),
            theme::TEXT_MUTED,
        );
        let amd_badge_txt = if state.amd_nr_backend.is_installed() {
            format!("✓ {}", state.amd_nr_backend.short_badge())
        } else if state.fsr_latest_ready {
            "✓ FSR 4.1.2 + FG 4.0.2".to_owned()
        } else {
            tr(lang, "SDK 2.4.0 (MIT Signed)").to_owned()
        };
        self.draw_text_right(
            cx + cw - 16,
            info_y + 9,
            cx + 290,
            FontRole::MonoBold,
            10,
            &amd_badge_txt,
            if state.fsr_latest_ready || state.amd_nr_backend.is_installed() {
                theme::SEMANTIC_SUCCESS
            } else {
                theme::ACCENT_CYAN
            },
        );
        let cfg_display = if state.larp_path_text.is_empty() {
            tr(lang, "Config: (Select a Larp folder on Dashboard first)").to_owned()
        } else {
            i18n_setup::fmt_config_path(lang, &state.larp_path_text)
        };
        self.draw_text(
            cx + 16,
            info_y + 26,
            cx + cw - 16,
            FontRole::MonoReg,
            11,
            &cfg_display,
            theme::TEXT_MUTED,
        );
        let btn_y = info_y + 45;
        let btn_h = 30;
        let gap = 8;
        let fsr_w = 138;
        let amdnr_w = 150;
        let amdlss_w = 112;
        let nh_w = (cw - 32 - fsr_w - amdnr_w - amdlss_w - gap * 3).max(96);
        let fsr_rc = UiRect::new(cx + 16, btn_y, fsr_w, btn_h);
        let amdnr_rc = UiRect::new(fsr_rc.x + fsr_w + gap, btn_y, amdnr_w, btn_h);
        let amdlss_rc = UiRect::new(amdnr_rc.x + amdnr_w + gap, btn_y, amdlss_w, btn_h);
        let nh_rc = UiRect::new(amdlss_rc.x + amdlss_w + gap, btn_y, nh_w, btn_h);
        state.hit_rects.push((fsr_rc, HitId::BtnInstallFsr));
        state.hit_rects.push((amdnr_rc, HitId::BtnInstallAmdnr));
        state.hit_rects.push((amdlss_rc, HitId::BtnOpenAmdlss5));
        state.hit_rects.push((nh_rc, HitId::BtnOpenNeuralHub));
        self.draw_glass_button(
            fsr_rc,
            if state.fsr_latest_ready {
                "✓ FSR 4.1.2"
            } else {
                tr(lang, "Install FSR 4.1.2")
            },
            if state.fsr_latest_ready {
                theme::SEMANTIC_SUCCESS
            } else {
                theme::ACCENT_CYAN
            },
            state.hover_id == HitId::BtnInstallFsr,
            state.pressed_id == HitId::BtnInstallFsr,
        );
        self.draw_glass_button(
            amdnr_rc,
            if state.amdnr_launcher_ready {
                tr(lang, "▶ Launch AMDNR")
            } else {
                tr(lang, "AMDNR 0.3.5.8 ↓")
            },
            if state.amd_nr_backend == m0_mod_menu::amd_support::AmdNeuralBackend::AmdnrOptiScaler
                || state.amdnr_launcher_ready
            {
                theme::SEMANTIC_SUCCESS
            } else {
                theme::ACCENT_CYAN
            },
            state.hover_id == HitId::BtnInstallAmdnr,
            state.pressed_id == HitId::BtnInstallAmdnr,
        );
        self.draw_glass_button(
            amdlss_rc,
            "AMDLSS5 ↗",
            theme::ACCENT_VIOLET,
            state.hover_id == HitId::BtnOpenAmdlss5,
            state.pressed_id == HitId::BtnOpenAmdlss5,
        );
        self.draw_glass_button(
            nh_rc,
            "NeuralHub ↗",
            theme::ACCENT_MAGENTA,
            state.hover_id == HitId::BtnOpenNeuralHub,
            state.pressed_id == HitId::BtnOpenNeuralHub,
        );

        // Isolated Red-Tinted Danger Zone Card
        let dz_y = 406;
        let dz_h = 112;
        let uninst_rc = UiRect::new(cx + cw - 178, dz_y + 64, 162, 36);
        state.hit_rects.push((uninst_rc, HitId::BtnDangerUninstall));
        {
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            c.fill_rounded_rect(
                cx,
                dz_y,
                cw,
                dz_h,
                theme::RADIUS_CARD,
                Rgba::new(239, 68, 68, 22),
            );
            c.stroke_rounded_rect(
                cx,
                dz_y,
                cw,
                dz_h,
                theme::RADIUS_CARD,
                Rgba::new(239, 68, 68, 102),
            );
            c.draw_warning_icon(cx + 24, dz_y + 22, theme::SEMANTIC_DANGER);
        }
        self.draw_text(
            cx + 42,
            dz_y + 13,
            cx + cw - 16,
            FontRole::MonoBold,
            12,
            tr(lang, "DANGER ZONE"),
            theme::SEMANTIC_DANGER,
        );
        self.draw_text(
            cx + 16,
            dz_y + 38,
            cx + cw - 16,
            FontRole::UiReg,
            12,
            tr(
                lang,
                "Removes M0 dxgi.dll from Larp\\bin and cleanly restores any chained dxgi_chain.dll.",
            ),
            theme::TEXT_SECONDARY,
        );
        self.draw_text(
            cx + 16,
            dz_y + 74,
            uninst_rc.x - 12,
            FontRole::UiReg,
            11,
            if state.purge_on_uninstall {
                tr(lang, "Purge ON: saved M0ModMenu settings will also be deleted.")
            } else {
                tr(lang, "Purge OFF: your saved M0Config.ini & presets will be kept.")
            },
            theme::TEXT_MUTED,
        );
        self.draw_glass_button(
            uninst_rc,
            tr(lang, "Uninstall M0"),
            theme::SEMANTIC_DANGER,
            state.hover_id == HitId::BtnDangerUninstall,
            state.pressed_id == HitId::BtnDangerUninstall,
        );
    }

    fn draw_activity_drawer(&mut self, state: &mut LauncherState) {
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
            c.fill_rect(dx, dy, dw, dh, theme::TERMINAL_BG);
            c.fill_rect(dx, dy, dw, 1, with_alpha(theme::ACCENT_CYAN, 110));
            c.fill_rect(dx, dy + 1, dw, 35, Rgba::new(11, 14, 22, 255));
            c.fill_rect(dx, dy + 36, dw, 1, theme::BORDER_SUBTLE);
        }
        self.draw_text(
            dx + 14,
            dy + 11,
            dx + 220,
            FontRole::MonoBold,
            11,
            tr(lang, "ACTIVITY LOG  •  CONSOLE"),
            theme::ACCENT_CYAN,
        );
        let copied = state.copied_log_until.is_some();
        self.draw_glass_button(
            copy_rc,
            if copied {
                tr(lang, "✓ Copied!")
            } else {
                tr(lang, "Copy Log")
            },
            if copied {
                theme::SEMANTIC_SUCCESS
            } else {
                theme::ACCENT_CYAN
            },
            state.hover_id == HitId::DrawerCopyLog,
            state.pressed_id == HitId::DrawerCopyLog,
        );
        self.draw_glass_button(
            close_rc,
            "×",
            theme::TEXT_MUTED,
            state.hover_id == HitId::DrawerClose,
            state.pressed_id == HitId::DrawerClose,
        );

        // Render syntax-colored monospace lines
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
                LogSeverity::Info => ("INFO", theme::ACCENT_CYAN),
                LogSeverity::Success => ("OK  ", theme::SEMANTIC_SUCCESS),
                LogSeverity::Warn => ("WARN", theme::SEMANTIC_WARNING),
                LogSeverity::Error => ("ERR ", theme::SEMANTIC_DANGER),
            };
            self.draw_text(
                dx + 14,
                ly,
                dx + 58,
                FontRole::MonoReg,
                11,
                &entry.stamp,
                theme::TEXT_MUTED,
            );
            self.draw_text(dx + 60, ly, dx + 100, FontRole::MonoBold, 11, tag, col);
            self.draw_text(
                dx + 104,
                ly,
                dx + dw - 18,
                FontRole::MonoReg,
                11,
                &entry.text,
                theme::TEXT_SECONDARY,
            );
        }

        // Custom slim scrollbar
        if total > max_lines && area_h > 20 {
            let track_x = dx + dw - 9;
            let thumb_h = ((max_lines as f32 / total as f32) * area_h as f32)
                .round()
                .clamp(20.0, area_h as f32) as i32;
            let frac = 1.0 - (scroll as f32 / max_scroll.max(1) as f32);
            let thumb_y = area_y + ((area_h - thumb_h) as f32 * frac).round() as i32;
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            c.fill_rounded_rect(track_x, area_y, 4, area_h, 2, Rgba::new(255, 255, 255, 18));
            c.fill_rounded_rect(track_x, thumb_y, 4, thumb_h, 2, with_alpha(theme::ACCENT_CYAN, 170));
        }
    }

    fn draw_uninstall_modal(&mut self, state: &mut LauncherState) {
        let lang = state.language;
        let a = state.modal_t.clamp(0.0, 1.0);
        let mw = 420;
        let mh = 200;
        let mx = (BASE_W - mw) / 2;
        let my = (BASE_H - mh) / 2 + ((1.0 - a) * 10.0).round() as i32;

        let cancel_rc = UiRect::new(mx + mw - 270, my + mh - 52, 114, 36);
        let confirm_rc = UiRect::new(mx + mw - 146, my + mh - 52, 130, 36);
        state
            .hit_rects
            .push((UiRect::new(0, 0, BASE_W, BASE_H), HitId::ModalBackdrop));
        state.hit_rects.push((cancel_rc, HitId::ModalCancelUninstall));
        state
            .hit_rects
            .push((confirm_rc, HitId::ModalConfirmUninstall));

        {
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            c.fill_rect(
                0,
                0,
                BASE_W,
                BASE_H,
                Rgba::new(4, 6, 10, (186.0 * a) as u8),
            );
            c.draw_soft_shadow(mx, my, mw, mh, 12, (150.0 * a) as u8);
            c.fill_rounded_rect(
                mx,
                my,
                mw,
                mh,
                12,
                scale_alpha(theme::SURFACE_CARD, a),
            );
            c.fill_rect(
                mx + 12,
                my,
                mw - 24,
                2,
                scale_alpha(theme::SEMANTIC_DANGER, a),
            );
            c.stroke_rounded_rect(
                mx,
                my,
                mw,
                mh,
                12,
                scale_alpha(Rgba::new(239, 68, 68, 135), a),
            );
            c.draw_warning_icon(mx + 28, my + 32, scale_alpha(theme::SEMANTIC_DANGER, a));
        }
        self.draw_text(
            mx + 48,
            my + 22,
            mx + mw - 16,
            FontRole::Title,
            16,
            tr(lang, "Uninstall M0 Mod Menu?"),
            scale_alpha(theme::TEXT_PRIMARY, a),
        );
        self.draw_text(
            mx + 20,
            my + 62,
            mx + mw - 20,
            FontRole::UiReg,
            13,
            tr(lang, "This removes dxgi.dll from Larp\\bin and restores any"),
            scale_alpha(theme::TEXT_SECONDARY, a),
        );
        self.draw_text(
            mx + 20,
            my + 82,
            mx + mw - 20,
            FontRole::UiReg,
            13,
            tr(lang, "chained third-party overlay automatically."),
            scale_alpha(theme::TEXT_SECONDARY, a),
        );
        self.draw_text(
            mx + 20,
            my + 110,
            mx + mw - 20,
            FontRole::MonoBold,
            11,
            if state.purge_on_uninstall {
                tr(lang, "PURGE ENABLED: Saved M0Config.ini & slots will be deleted.")
            } else {
                tr(lang, "Saved M0Config.ini & presets will be preserved.")
            },
            scale_alpha(
                if state.purge_on_uninstall {
                    theme::SEMANTIC_DANGER
                } else {
                    theme::TEXT_MUTED
                },
                a,
            ),
        );
        self.draw_glass_button(
            cancel_rc,
            tr(lang, "Cancel"),
            theme::TEXT_SECONDARY,
            state.hover_id == HitId::ModalCancelUninstall,
            state.pressed_id == HitId::ModalCancelUninstall,
        );
        self.draw_glass_button(
            confirm_rc,
            tr(lang, "Yes, Uninstall"),
            theme::SEMANTIC_DANGER,
            state.hover_id == HitId::ModalConfirmUninstall,
            state.pressed_id == HitId::ModalConfirmUninstall,
        );
    }

    fn draw_glass_button(
        &mut self,
        rc: UiRect,
        label: &str,
        accent: Rgba,
        hovered: bool,
        pressed: bool,
    ) {
        let bg = if pressed {
            with_alpha(accent, 46)
        } else if hovered {
            with_alpha(accent, 30)
        } else {
            theme::SURFACE_WELL
        };
        let border = if hovered || pressed {
            with_alpha(accent, 195)
        } else {
            with_alpha(accent, 92)
        };
        let fg = if hovered || pressed {
            theme::TEXT_PRIMARY
        } else {
            lerp_rgba(theme::TEXT_PRIMARY, accent, 0.35)
        };
        {
            let mut c = CanvasBuf::new(&mut self.pixels, self.w, self.h);
            c.fill_rounded_rect(rc.x, rc.y, rc.w, rc.h, theme::RADIUS_CONTROL, bg);
            c.stroke_rounded_rect(rc.x, rc.y, rc.w, rc.h, theme::RADIUS_CONTROL, border);
        }
        let mut px = if rc.h <= 26 { 11 } else { 13 };
        let mut tw = self.measure(FontRole::UiBold, px, label);
        while px > 10 && tw > rc.w - 10 {
            px -= 1;
            tw = self.measure(FontRole::UiBold, px, label);
        }
        self.draw_text(
            rc.x + ((rc.w - tw) / 2).max(4),
            rc.y + (rc.h - px) / 2 - 2,
            rc.x + rc.w - 4,
            FontRole::UiBold,
            px,
            label,
            fg,
        );
    }

    fn blit_premul(&mut self, dx: i32, dy: i32, iw: usize, ih: usize, src: &[u32]) {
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
                let sa = (sp >> 24) & 0xFF;
                if sa == 0 {
                    continue;
                }
                let di = py as usize * self.w + px as usize;
                if sa == 255 {
                    self.pixels[di] = sp;
                } else {
                    let inv = 255 - sa;
                    let dp = self.pixels[di];
                    let or = (((sp >> 16) & 0xFF) + (((dp >> 16) & 0xFF) * inv + 127) / 255).min(255);
                    let og = (((sp >> 8) & 0xFF) + (((dp >> 8) & 0xFF) * inv + 127) / 255).min(255);
                    let ob = ((sp & 0xFF) + ((dp & 0xFF) * inv + 127) / 255).min(255);
                    self.pixels[di] = (0xFF << 24) | (or << 16) | (og << 8) | ob;
                }
            }
        }
    }

    fn measure(&mut self, role: FontRole, px: i32, text: &str) -> i32 {
        #[cfg(windows)]
        {
            if let Some(ref mut tc) = self.text {
                return tc.rasterize(role, px, text).w as i32;
            }
        }
        (text.len() as i32) * (px / 2).max(6)
    }

    fn draw_text_right(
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

    fn draw_text(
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
        #[cfg(windows)]
        {
            let Some(ref mut tc) = self.text else {
                return;
            };
            let g = tc.rasterize(role, px, text).clone();
            let xlim = max_x.min(self.w as i32);
            for gy in 0..g.h {
                let py = y + gy as i32;
                if py < 0 || py >= self.h as i32 {
                    continue;
                }
                let row_off = py as usize * self.w;
                let m_off = gy * g.w;
                for gx in 0..g.w {
                    let px_x = x + gx as i32;
                    if px_x < 0 {
                        continue;
                    }
                    if px_x >= xlim {
                        break;
                    }
                    let cov = g.alpha[m_off + gx];
                    if cov == 0 {
                        continue;
                    }
                    let a = ((u32::from(cov) * u32::from(color.a) + 127) / 255) as u8;
                    let idx = row_off + px_x as usize;
                    self.pixels[idx] = blend_premul(self.pixels[idx], color.r, color.g, color.b, a);
                }
            }
        }
        #[cfg(not(windows))]
        {
            let _ = (x, y, max_x, role, px, text, color);
        }
    }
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
