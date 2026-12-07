//! Clean 1920x1080 premultiplied-BGRA DX12 UI renderer (`v1.0.0`) for `M0 Mod Menu`,
//! featuring the embedded M0 squircle emblem, crisp aligned typography, integrated status badges,
//! clickable Back pill, scrollbar, aligned pill toggles, compact Quick-Info card, and telemetry HUD.

use std::collections::HashMap;
use std::sync::OnceLock;

const M0_BADGE_RAW: &[u8] = include_bytes!("../assets/m0_badge_52.bin");
const M0_BADGE_SZ: usize = 52;

fn m0_badge_pixels() -> &'static [u32] {
    static PIXELS: OnceLock<Vec<u32>> = OnceLock::new();
    PIXELS.get_or_init(|| {
        M0_BADGE_RAW
            .chunks_exact(4)
            .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
            .collect()
    })
}

use crate::config::{HudCorner, Language, Rgba};
use crate::governor;
use crate::i18n;
use crate::injector;
use crate::menu::{
    ApplyMode, BoostMenuState, INFO_W, INFO_X, ItemRight, MAX_VISIBLE_ROWS, MENU_BANNER_H,
    MENU_ROW_H, MENU_SUB_H, MENU_W, MENU_X, MENU_Y, TAB_BOOST_W, TAB_SWITCH_H, TAB_SWITCH_W,
    TAB_SWITCH_X, TAB_SWITCH_Y, TAB_TRAINER_W,
};
use crate::telemetry::{self, BottleneckSeverity};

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

#[inline(always)]
fn pack_premul(r: u8, g: u8, b: u8, a: u8) -> u32 {
    let af = u32::from(a);
    let pr = (u32::from(r) * af + 127) / 255;
    let pg = (u32::from(g) * af + 127) / 255;
    let pb = (u32::from(b) * af + 127) / 255;
    (af << 24) | (pr << 16) | (pg << 8) | pb
}

#[inline(always)]
fn blend_premul(dst: u32, r: u8, g: u8, b: u8, a: u8) -> u32 {
    if a == 0 {
        return dst;
    }
    if a == 255 || dst == 0 {
        return pack_premul(r, g, b, a);
    }
    let sa = u32::from(a);
    let inv = 255 - sa;
    let sr = (u32::from(r) * sa + 127) / 255;
    let sg = (u32::from(g) * sa + 127) / 255;
    let sb = (u32::from(b) * sa + 127) / 255;

    let da = (dst >> 24) & 0xFF;
    let dr = (dst >> 16) & 0xFF;
    let dg = (dst >> 8) & 0xFF;
    let db = dst & 0xFF;

    let oa = (sa + (da * inv + 127) / 255).min(255);
    let or = (sr + (dr * inv + 127) / 255).min(255);
    let og = (sg + (dg * inv + 127) / 255).min(255);
    let ob = (sb + (db * inv + 127) / 255).min(255);
    (oa << 24) | (or << 16) | (og << 8) | ob
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FontKind {
    Banner,
    UiBold,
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
    fonts: HashMap<(FontKind, i32), windows::Win32::Graphics::Gdi::HFONT>,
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

    fn font_for(&mut self, kind: FontKind, px_h: i32) -> windows::Win32::Graphics::Gdi::HFONT {
        use windows::Win32::Graphics::Gdi::{
            ANTIALIASED_QUALITY, CreateFontW, FONT_CHARSET, FONT_CLIP_PRECISION,
            FONT_OUTPUT_PRECISION, FONT_QUALITY, FW_BOLD, FW_HEAVY, FW_NORMAL, FW_SEMIBOLD,
        };
        use windows::core::PCWSTR;
        if let Some(&f) = self.fonts.get(&(kind, px_h)) {
            return f;
        }
        let (face, weight, italic) = match kind {
            FontKind::Banner => ("Impact", FW_HEAVY.0 as i32, 0u32),
            FontKind::UiBold => ("Bahnschrift SemiCondensed", FW_SEMIBOLD.0 as i32, 0),
            FontKind::UiRegular => ("Segoe UI", FW_NORMAL.0 as i32, 0),
            FontKind::MonoBold => ("Consolas", FW_BOLD.0 as i32, 0),
            FontKind::Italic => ("Segoe UI", FW_SEMIBOLD.0 as i32, 1),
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
                FONT_CHARSET(1), // DEFAULT_CHARSET: full Unicode support (Turkish Ç Ğ İ Ö Ş Ü, etc.)
                FONT_OUTPUT_PRECISION(0),
                FONT_CLIP_PRECISION(0),
                FONT_QUALITY(ANTIALIASED_QUALITY.0),
                0,
                PCWSTR(wide.as_ptr()),
            )
        };
        self.fonts.insert((kind, px_h), hfont);
        hfont
    }

    fn rasterize(&mut self, kind: FontKind, px_h: i32, text: &str) -> &CachedGlyph {
        let key = (kind, px_h, text.to_owned());
        if self.cache.len() > 512 && !self.cache.contains_key(&key) {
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
            DT_LEFT, DT_NOCLIP, DT_NOPREFIX, DT_SINGLELINE, DrawTextW, GdiFlush,
            GetTextExtentPoint32W, SelectObject, SetTextColor,
        };
        let hfont = self.font_for(kind, px_h);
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
            let w = (sz.cx as usize + 6).min(TEXT_SCRATCH_W);
            let h = (sz.cy as usize + 4).max(px_h.max(1) as usize).min(TEXT_SCRATCH_H);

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

pub struct BoostRenderer {
    pub pixels: Vec<u32>,
    pub prev_dirty: DirtyRect,
    #[cfg(windows)]
    gdi: Option<GdiTextEngine>,
}

impl BoostRenderer {
    pub fn new() -> Self {
        Self {
            pixels: vec![0u32; CANVAS_W * CANVAS_H],
            prev_dirty: DirtyRect::empty(),
            #[cfg(windows)]
            gdi: GdiTextEngine::new(),
        }
    }

    pub fn render(&mut self, state: &BoostMenuState) -> DirtyRect {
        if !self.prev_dirty.is_empty() {
            let d = self.prev_dirty;
            for y in d.y0 as usize..d.y1 as usize {
                self.pixels[y * CANVAS_W + d.x0 as usize..y * CANVAS_W + d.x1 as usize].fill(0);
            }
        }

        let mut cur_dirty = DirtyRect::empty();
        let pal = state.cfg.theme.palette();

        if state.open {
            self.draw_main_menu(state, &pal, &mut cur_dirty);
            if state.cfg.show_impact_card {
                self.draw_impact_card(state, &pal, &mut cur_dirty);
            }
        }

        let mut hud_bottom_right_top = None;
        if state.cfg.hud_enabled {
            hud_bottom_right_top = self.draw_telemetry_hud(state, &pal, &mut cur_dirty);
        }

        if let Some(ref toast) = state.toast {
            let toast_txt = i18n::tr(state.cfg.language, toast.text.as_str());
            self.draw_toast(
                toast_txt.as_ref(),
                toast.accent_ok,
                hud_bottom_right_top,
                &pal,
                &mut cur_dirty,
            );
        }

        let upload = self.prev_dirty.union(cur_dirty);
        self.prev_dirty = cur_dirty;
        upload
    }

    fn draw_main_menu(
        &mut self,
        state: &BoostMenuState,
        pal: &crate::config::ThemePalette,
        dirty: &mut DirtyRect,
    ) {
        let x = MENU_X;
        let y = MENU_Y;
        let w = MENU_W;

        let banner_h = MENU_BANNER_H;
        self.fill_h_gradient(x, y, w, banner_h, pal.banner_left, pal.banner_right);
        self.draw_halftone_dots(
            x + w - 156,
            y + 6,
            148,
            banner_h - 12,
            Rgba::new(255, 255, 255, 32),
        );
        self.fill_rect(x, y, w, 2, Rgba::new(255, 255, 255, 115));

        let lang = state.cfg.language;
        let is_trainer = state.submenu.is_trainer();
        let tr_st = m0_trainer_engine::status();

        // Sleek top-right segmented mode switcher: [ BOOST | TRAINER ]
        self.fill_rect(
            TAB_SWITCH_X,
            TAB_SWITCH_Y,
            TAB_SWITCH_W,
            TAB_SWITCH_H,
            Rgba::new(8, 12, 20, 212),
        );
        if !is_trainer {
            self.fill_rect(
                TAB_SWITCH_X + 1,
                TAB_SWITCH_Y + 1,
                TAB_BOOST_W - 1,
                TAB_SWITCH_H - 2,
                Rgba::new(244, 250, 255, 248),
            );
            self.fill_rect(
                TAB_SWITCH_X + 1,
                TAB_SWITCH_Y + TAB_SWITCH_H - 3,
                TAB_BOOST_W - 1,
                2,
                pal.accent,
            );
        } else {
            self.fill_rect(
                TAB_SWITCH_X + TAB_BOOST_W,
                TAB_SWITCH_Y + 1,
                TAB_TRAINER_W - 1,
                TAB_SWITCH_H - 2,
                Rgba::new(244, 250, 255, 248),
            );
            self.fill_rect(
                TAB_SWITCH_X + TAB_BOOST_W,
                TAB_SWITCH_Y + TAB_SWITCH_H - 3,
                TAB_TRAINER_W - 1,
                2,
                pal.accent,
            );
        }
        self.stroke_rect(
            TAB_SWITCH_X,
            TAB_SWITCH_Y,
            TAB_SWITCH_W,
            TAB_SWITCH_H,
            Rgba::new(255, 255, 255, 130),
        );
        let boost_tab_txt = i18n::tab_boost_label(lang);
        let btw = self.measure_width(FontKind::MonoBold, 12, boost_tab_txt);
        self.draw_text_clipped(
            TAB_SWITCH_X + ((TAB_BOOST_W - btw) / 2).max(4),
            TAB_SWITCH_Y + 5,
            TAB_SWITCH_X + TAB_BOOST_W - 3,
            FontKind::MonoBold,
            12,
            boost_tab_txt,
            if !is_trainer {
                pal.selection_text
            } else {
                Rgba::new(218, 232, 246, 232)
            },
            false,
        );
        let trainer_tab_txt = i18n::tab_trainer_label(tr_st.active_cheats, lang);
        let ttw = self.measure_width(FontKind::MonoBold, 12, &trainer_tab_txt);
        let tx = TAB_SWITCH_X + TAB_BOOST_W;
        self.draw_text_clipped(
            tx + ((TAB_TRAINER_W - ttw) / 2).max(4),
            TAB_SWITCH_Y + 5,
            tx + TAB_TRAINER_W - 3,
            FontKind::MonoBold,
            12,
            &trainer_tab_txt,
            if is_trainer {
                pal.selection_text
            } else if tr_st.active_cheats > 0 {
                Rgba::new(112, 252, 174, 255)
            } else {
                Rgba::new(218, 232, 246, 232)
            },
            false,
        );

        // Crisp embedded M0 carbon-glass squircle emblem inside top-left of banner
        self.blit_premul_image(x + 12, y + 12, M0_BADGE_SZ, M0_BADGE_SZ, m0_badge_pixels());

        let title_str = i18n::submenu_title(state.submenu, lang);
        let avail_title_w = (TAB_SWITCH_X - 8) - (x + 74);
        let mut title_px = 30;
        for cand in [30, 27, 24, 22] {
            title_px = cand;
            if self.measure_width(FontKind::Banner, cand, title_str) <= avail_title_w {
                break;
            }
        }
        let title_y = y + 8 + (30 - title_px) / 2;
        self.draw_text_clipped(
            x + 74,
            title_y,
            TAB_SWITCH_X - 8,
            FontKind::Banner,
            title_px,
            title_str,
            Rgba::new(255, 255, 255, 255),
            true,
        );

        let (status_raw, status_col) = if is_trainer {
            if tr_st.attached {
                (
                    format!("LIVE • {} RVAs", tr_st.rva_count),
                    Rgba::new(124, 255, 186, 255),
                )
            } else if tr_st.rvas_loaded {
                (
                    format!("READY • {} RVAs", tr_st.rva_count),
                    Rgba::new(230, 248, 255, 245),
                )
            } else {
                ("RVAS MISSING".to_owned(), Rgba::new(255, 156, 160, 255))
            }
        } else if state.needs_restart() {
            (
                "RESTART NEEDED".to_owned(),
                Rgba::new(255, 224, 122, 255),
            )
        } else {
            (
                state.cfg.active_profile.badge().to_owned(),
                Rgba::new(236, 248, 255, 242),
            )
        };
        let status_txt = i18n::tr(lang, &status_raw);
        let status_w = self.measure_width(FontKind::MonoBold, 12, &status_txt);
        let subtitle = if is_trainer {
            format!("GTA VI 1.0.2.1  •  v{}", env!("CARGO_PKG_VERSION"))
        } else {
            format!("M0 ENGINE  •  v{}", env!("CARGO_PKG_VERSION"))
        };
        self.draw_text_clipped(
            x + 74,
            y + 54,
            x + w - status_w - 28,
            FontKind::MonoBold,
            12,
            &subtitle,
            Rgba::new(236, 248, 255, 232),
            true,
        );
        self.draw_text_right(
            x + w - 14,
            y + 54,
            x + 180,
            FontKind::MonoBold,
            12,
            &status_txt,
            status_col,
        );

        let sub_y = y + banner_h;
        let sub_h = MENU_SUB_H;
        self.fill_rect(x, sub_y, w, sub_h, Rgba::new(12, 16, 24, 246));
        self.fill_rect(x, sub_y + sub_h - 1, w, 1, pal.border);
        let (sel_num, sel_total) = state.selectable_counts();
        let count_str = format!("{sel_num} / {sel_total}");
        let count_w = self.measure_width(FontKind::MonoBold, 13, &count_str);
        let crumb_max_x = x + w - count_w - 24;
        if !state.submenu.is_root() {
            let bx = x + 12;
            let by = sub_y + 5;
            let bw = 74;
            let bh = 22;
            self.fill_rect(bx, by, bw, bh, Rgba::new(255, 255, 255, 16));
            self.stroke_rect(
                bx,
                by,
                bw,
                bh,
                Rgba::new(pal.accent.r, pal.accent.g, pal.accent.b, 165),
            );
            let back_txt = i18n::back_label(lang);
            let btw = self.measure_width(FontKind::UiBold, 13, back_txt);
            self.draw_text_clipped(
                bx + ((bw - btw) / 2).max(4),
                by + 3,
                bx + bw - 4,
                FontKind::UiBold,
                13,
                back_txt,
                pal.accent,
                false,
            );
            self.draw_text_clipped(
                x + 96,
                sub_y + 7,
                crumb_max_x,
                FontKind::UiBold,
                14,
                i18n::submenu_breadcrumb(state.submenu, lang),
                Rgba::new(216, 232, 248, 245),
                false,
            );
        } else {
            self.draw_text_clipped(
                x + 18,
                sub_y + 7,
                crumb_max_x,
                FontKind::UiBold,
                14,
                i18n::submenu_breadcrumb(state.submenu, lang),
                pal.accent,
                false,
            );
        }
        self.draw_text_right(
            x + w - 16,
            sub_y + 8,
            x + 16,
            FontKind::MonoBold,
            13,
            &count_str,
            Rgba::new(186, 204, 224, 235),
        );

        let (start, end) = state.visible_window();
        let has_scroll = state.items.len() > MAX_VISIBLE_ROWS;
        let body_y = sub_y + sub_h;
        let row_h = MENU_ROW_H;
        let body_h = (end - start) as i32 * row_h + 6;
        self.fill_rect(x, body_y, w, body_h, pal.body_bg);

        let right_pad_x = if has_scroll { x + w - 22 } else { x + w - 16 };
        let row_fill_w = if has_scroll { w - 12 } else { w - 4 };

        for (slot, idx) in (start..end).enumerate() {
            let item = &state.items[idx];
            let ry = body_y + 3 + (slot as i32) * row_h;
            let selected = idx == state.cursor;

            if item.is_divider {
                let tr_div = i18n::tr(lang, &item.label);
                let div_txt = i18n::uppercase(lang, tr_div.as_ref());
                let tw = self.measure_width(FontKind::MonoBold, 12, &div_txt).min(w - 56);
                self.draw_text_clipped(
                    x + 18,
                    ry + 13,
                    right_pad_x,
                    FontKind::MonoBold,
                    12,
                    &div_txt,
                    pal.accent,
                    false,
                );
                let line_x = x + 18 + tw + 10;
                if line_x < right_pad_x {
                    self.fill_rect(
                        line_x,
                        ry + 20,
                        right_pad_x - line_x,
                        1,
                        Rgba::new(150, 175, 200, 62),
                    );
                }
                continue;
            }

            if selected {
                self.fill_rect(x + 2, ry + 1, row_fill_w, row_h - 2, pal.selection_bg);
                self.fill_rect(x + 2, ry + 1, 4, row_h - 2, pal.accent);
            } else if slot % 2 == 1 {
                self.fill_rect(
                    x + 2,
                    ry + 1,
                    row_fill_w,
                    row_h - 2,
                    Rgba::new(255, 255, 255, 7),
                );
            }

            let toggle_pw = if lang == Language::Turkish { 58 } else { 48 };
            let right_reserve = match &item.right {
                ItemRight::None => 22,
                ItemRight::Submenu => 38,
                ItemRight::SubmenuBadge(tag, _) => {
                    let ttag = i18n::tr(lang, tag);
                    let tw = (self.measure_width(FontKind::MonoBold, 12, ttag.as_ref()) + 14).max(40);
                    tw + 40
                }
                ItemRight::Toggle(_) => toggle_pw + 26,
                ItemRight::Value(val) => {
                    let tval = i18n::tr(lang, val);
                    let f = format!("‹  {}  ›", tval);
                    (self.measure_width(FontKind::UiBold, 16, &f) + 28).min(246)
                }
                ItemRight::StatusOk(val, _) => {
                    let tval = i18n::tr(lang, val);
                    (self.measure_width(FontKind::MonoBold, 14, tval.as_ref()) + 28).min(246)
                }
            };

            let fg = if selected {
                pal.selection_text
            } else {
                Rgba::new(236, 242, 250, 248)
            };
            let tr_label = i18n::tr(lang, &item.label);
            self.draw_text_clipped(
                x + 18,
                ry + 9,
                right_pad_x - right_reserve + 10,
                FontKind::UiBold,
                17,
                tr_label.as_ref(),
                fg,
                false,
            );

            match &item.right {
                ItemRight::None => {}
                ItemRight::Submenu => {
                    let chev_col = if selected { pal.selection_text } else { pal.accent };
                    self.draw_text_right(
                        right_pad_x,
                        ry + 7,
                        right_pad_x - 24,
                        FontKind::UiBold,
                        20,
                        "›",
                        chev_col,
                    );
                }
                ItemRight::SubmenuBadge(tag, ok) => {
                    let ttag = i18n::tr(lang, tag);
                    let tag_w = (self.measure_width(FontKind::MonoBold, 12, ttag.as_ref()) + 14).max(40);
                    let px = right_pad_x - 18 - tag_w;
                    let py = ry + 9;
                    let ph = 20;
                    let (bg, border, txt_col) = if selected {
                        (
                            Rgba::new(10, 16, 26, 170),
                            Rgba::new(255, 255, 255, 110),
                            if *ok {
                                Rgba::new(118, 252, 178, 255)
                            } else {
                                Rgba::new(226, 236, 248, 245)
                            },
                        )
                    } else if *ok {
                        (
                            Rgba::new(16, 84, 52, 225),
                            Rgba::new(66, 232, 146, 220),
                            Rgba::new(138, 255, 192, 255),
                        )
                    } else {
                        (
                            Rgba::new(26, 32, 44, 220),
                            Rgba::new(118, 138, 164, 120),
                            Rgba::new(178, 194, 212, 235),
                        )
                    };
                    self.fill_rect(px, py, tag_w, ph, bg);
                    self.stroke_rect(px, py, tag_w, ph, border);
                    let tw = self.measure_width(FontKind::MonoBold, 12, ttag.as_ref());
                    self.draw_text_clipped(
                        px + ((tag_w - tw) / 2).max(4),
                        py + 3,
                        px + tag_w - 3,
                        FontKind::MonoBold,
                        12,
                        ttag.as_ref(),
                        txt_col,
                        false,
                    );
                    let chev_col = if selected { pal.selection_text } else { pal.accent };
                    self.draw_text_right(
                        right_pad_x,
                        ry + 7,
                        right_pad_x - 20,
                        FontKind::UiBold,
                        20,
                        "›",
                        chev_col,
                    );
                }
                ItemRight::Toggle(on) => {
                    let pw = toggle_pw;
                    let ph = 22;
                    let px = right_pad_x - pw;
                    let py = ry + 8;
                    let tag = i18n::toggle_label(*on, lang);
                    let (bg, border, txt_col) = if *on {
                        (
                            Rgba::new(22, 138, 78, 248),
                            Rgba::new(98, 248, 170, 255),
                            Rgba::new(255, 255, 255, 255),
                        )
                    } else {
                        (
                            Rgba::new(34, 38, 48, 242),
                            Rgba::new(152, 86, 94, 195),
                            Rgba::new(240, 152, 158, 245),
                        )
                    };
                    self.fill_rect(px, py, pw, ph, bg);
                    self.stroke_rect(px, py, pw, ph, border);
                    let tw = self.measure_width(FontKind::MonoBold, 13, tag);
                    self.draw_text_clipped(
                        px + ((pw - tw) / 2).max(4),
                        py + 3,
                        px + pw - 3,
                        FontKind::MonoBold,
                        13,
                        tag,
                        txt_col,
                        false,
                    );
                }
                ItemRight::Value(val) => {
                    let tval = i18n::tr(lang, val);
                    let formatted = format!("‹  {}  ›", tval);
                    let val_col = if selected { pal.selection_text } else { pal.accent };
                    self.draw_text_right(
                        right_pad_x,
                        ry + 10,
                        right_pad_x - right_reserve + 18,
                        FontKind::UiBold,
                        16,
                        &formatted,
                        val_col,
                    );
                }
                ItemRight::StatusOk(val, ok) => {
                    let tval = i18n::tr(lang, val);
                    let col = if selected {
                        pal.selection_text
                    } else if *ok {
                        Rgba::new(82, 240, 152, 255)
                    } else {
                        Rgba::new(255, 176, 78, 255)
                    };
                    self.draw_text_right(
                        right_pad_x,
                        ry + 10,
                        right_pad_x - right_reserve + 18,
                        FontKind::MonoBold,
                        14,
                        tval.as_ref(),
                        col,
                    );
                }
            }
        }

        if has_scroll {
            let total = state.items.len();
            let track_x = x + w - 7;
            let track_y = body_y + 6;
            let track_h = (body_h - 12).max(24);
            self.fill_rect(track_x, track_y, 3, track_h, Rgba::new(255, 255, 255, 24));
            let thumb_h = ((MAX_VISIBLE_ROWS as f32 / total as f32) * track_h as f32)
                .round()
                .clamp(24.0, track_h as f32) as i32;
            let max_start = (total - MAX_VISIBLE_ROWS).max(1) as f32;
            let thumb_y = track_y
                + ((start as f32 / max_start) * (track_h - thumb_h) as f32).round() as i32;
            self.fill_rect(track_x, thumb_y, 3, thumb_h, pal.accent);
        }

        let foot_y = body_y + body_h;
        let foot_h = 28;
        self.fill_h_gradient(x, foot_y, w, foot_h, pal.banner_left, pal.footer_bg);
        let open_k = crate::config::vk_display_name(state.cfg.open_vk);
        let tr_k = crate::config::vk_display_name(state.cfg.trainer_vk);
        let wp_k = crate::config::vk_display_name(state.cfg.waypoint_vk);
        let hint = i18n::footer_hint(
            lang,
            is_trainer,
            &open_k,
            &tr_k,
            &wp_k,
            state.cfg.waypoint_vk != 0,
        );
        let hw = self.measure_width(FontKind::UiBold, 13, &hint);
        let hx = (x + (w - hw) / 2).max(x + 10);
        self.draw_text_clipped(
            hx,
            foot_y + 6,
            x + w - 10,
            FontKind::UiBold,
            13,
            &hint,
            Rgba::new(248, 252, 255, 245),
            true,
        );

        let total_h = (foot_y + foot_h) - y;
        self.stroke_rect(x, y, w, total_h, pal.border);
        dirty.include(x - 2, y - 2, x + w + 2, foot_y + foot_h + 4);
    }

    fn draw_impact_card(
        &mut self,
        state: &BoostMenuState,
        pal: &crate::config::ThemePalette,
        dirty: &mut DirtyRect,
    ) {
        let Some(item) = state.selected_item() else {
            return;
        };
        let lang = state.cfg.language;
        let x = INFO_X;
        let y = MENU_Y;
        let w = INFO_W;
        let max_text_x = x + w - 14;

        let tr_impact = i18n::tr(lang, item.impact);
        let impact_lines = if tr_impact.is_empty() {
            Vec::new()
        } else {
            wrap_text(tr_impact.as_ref(), 46)
        };
        let impact_box_h = if impact_lines.is_empty() {
            0
        } else {
            10 + (impact_lines.len().min(2) as i32) * 18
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
        let (preview_box_h, preview_gap) = match &catalog_preview {
            Some(crate::veh_preview::PreviewLookup::Ready(t)) => (t.h as i32, 12),
            Some(crate::veh_preview::PreviewLookup::Loading) => {
                (crate::veh_preview::THUMB_H as i32, 12)
            }
            Some(crate::veh_preview::PreviewLookup::Unavailable) => (38, 10),
            None => (0, 0),
        };
        let tr_detail = i18n::tr(lang, &item.detail);
        let detail_lines = wrap_text(tr_detail.as_ref(), 50);
        let detail_h = (detail_lines.len().min(3) as i32) * 19;
        let footer_extra = if is_trainer { 22 } else { 0 };
        let h = (118 + preview_box_h + preview_gap + impact_box_h + detail_h + footer_extra)
            .max(if is_trainer { 196 } else { 172 });

        self.fill_rect(x, y, w, h, pal.card_bg);
        self.fill_h_gradient(x, y, w, 3, pal.banner_left, pal.banner_right);
        self.stroke_rect(x, y, w, h, pal.border);

        let badge_col = match item.mode {
            ApplyMode::LiveInstant => Rgba::new(42, 224, 134, 255),
            ApplyMode::PreDeviceAuto => pal.accent,
            ApplyMode::SyncSettings => Rgba::new(252, 188, 56, 255),
            ApplyMode::Action => Rgba::new(186, 138, 255, 255),
            ApplyMode::Info => Rgba::new(152, 182, 212, 255),
        };
        let badge_txt = i18n::apply_mode_badge(item.mode, lang);
        let badge_w = (self.measure_width(FontKind::MonoBold, 12, badge_txt) + 26).min(w - 28);
        self.fill_rect(x + 14, y + 12, badge_w, 20, Rgba::new(255, 255, 255, 14));
        self.stroke_rect(
            x + 14,
            y + 12,
            badge_w,
            20,
            Rgba::new(badge_col.r, badge_col.g, badge_col.b, 120),
        );
        self.fill_circle(x + 24, y + 22, 2, badge_col);
        self.draw_text_clipped(
            x + 31,
            y + 15,
            x + 14 + badge_w - 4,
            FontKind::MonoBold,
            12,
            badge_txt,
            badge_col,
            false,
        );

        if let Some(crate::veh_preview::PreviewLookup::Ready(ref thumb)) = catalog_preview {
            let meta_tag = format!("{}×{} {}", thumb.src_w, thumb.src_h, thumb.fmt_tag);
            self.draw_text_right(
                max_text_x,
                y + 15,
                x + 14 + badge_w + 8,
                FontKind::MonoBold,
                12,
                &meta_tag,
                pal.accent,
            );
        }

        let tr_card_label = i18n::tr(lang, &item.label);
        self.draw_text_clipped(
            x + 14,
            y + 40,
            max_text_x,
            FontKind::UiBold,
            19,
            tr_card_label.as_ref(),
            Rgba::new(246, 250, 255, 255),
            false,
        );

        let mut cy = y + 68;
        if let Some(lookup) = catalog_preview {
            let pw = (w - 28).min(crate::veh_preview::THUMB_W as i32);
            match lookup {
                crate::veh_preview::PreviewLookup::Ready(thumb) => {
                    self.blit_premul_image(x + 14, cy, thumb.w, thumb.h, &thumb.pixels);
                    // Subtle bottom scrim + crisp resource badge
                    self.fill_rect(
                        x + 15,
                        cy + thumb.h as i32 - 22,
                        pw - 2,
                        21,
                        Rgba::new(8, 12, 20, 152),
                    );
                    let src_badge = i18n::tr(
                        lang,
                        match preview_kind {
                            PreviewKind::Weapon => "GAME RESOURCE  •  TTDB_UI ARMORY",
                            PreviewKind::Animal => "GAME RESOURCE  •  TTDB_UI WILDLIFE",
                            PreviewKind::Vehicle => "GAME RESOURCE  •  TTDB_UI SHOWROOM",
                        },
                    );
                    self.draw_text_clipped(
                        x + 22,
                        cy + thumb.h as i32 - 18,
                        x + 14 + pw - 8,
                        FontKind::MonoBold,
                        11,
                        src_badge.as_ref(),
                        Rgba::new(232, 246, 255, 240),
                        false,
                    );
                    self.stroke_rect(
                        x + 14,
                        cy,
                        pw,
                        thumb.h as i32,
                        Rgba::new(pal.accent.r, pal.accent.g, pal.accent.b, 185),
                    );
                    cy += thumb.h as i32 + preview_gap;
                }
                crate::veh_preview::PreviewLookup::Loading => {
                    let ph = crate::veh_preview::THUMB_H as i32;
                    self.fill_rect(x + 14, cy, pw, ph, Rgba::new(14, 18, 28, 232));
                    self.stroke_rect(
                        x + 14,
                        cy,
                        pw,
                        ph,
                        Rgba::new(pal.accent.r, pal.accent.g, pal.accent.b, 120),
                    );
                    let msg = i18n::tr(lang, "LOADING FROM TTDB_UI.TTPF...");
                    let mw = self.measure_width(FontKind::MonoBold, 12, msg.as_ref());
                    self.draw_text_clipped(
                        x + 14 + ((pw - mw) / 2).max(8),
                        cy + (ph / 2) - 7,
                        x + 14 + pw - 8,
                        FontKind::MonoBold,
                        12,
                        msg.as_ref(),
                        pal.accent,
                        false,
                    );
                    cy += ph + preview_gap;
                }
                crate::veh_preview::PreviewLookup::Unavailable => {
                    let ph = 38;
                    self.fill_rect(x + 14, cy, pw, ph, Rgba::new(16, 20, 30, 224));
                    self.stroke_rect(x + 14, cy, pw, ph, Rgba::new(130, 150, 178, 110));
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
                        x + 14 + ((pw - mw) / 2).max(6),
                        cy + 12,
                        x + 14 + pw - 6,
                        FontKind::MonoBold,
                        11,
                        msg.as_ref(),
                        Rgba::new(186, 204, 224, 230),
                        false,
                    );
                    cy += ph + preview_gap;
                }
            }
        }
        if !impact_lines.is_empty() {
            self.fill_rect(x + 14, cy, w - 28, impact_box_h, pal.accent_dim);
            self.fill_rect(x + 14, cy, 3, impact_box_h, pal.accent);
            for (i, line) in impact_lines.iter().take(2).enumerate() {
                self.draw_text_clipped(
                    x + 23,
                    cy + 5 + (i as i32) * 18,
                    max_text_x - 4,
                    FontKind::UiBold,
                    14,
                    line,
                    Rgba::new(242, 252, 255, 255),
                    false,
                );
            }
            cy += impact_box_h + 10;
        }

        for (i, line) in detail_lines.iter().take(3).enumerate() {
            self.draw_text_clipped(
                x + 14,
                cy + (i as i32) * 19,
                max_text_x,
                FontKind::UiRegular,
                14,
                line,
                Rgba::new(206, 220, 234, 242),
                false,
            );
        }

        let sep_y = y + h - if is_trainer { 52 } else { 32 };
        self.fill_rect(x + 14, sep_y, w - 28, 1, Rgba::new(255, 255, 255, 24));
        if is_trainer {
            let tr = m0_trainer_engine::status();
            let (hook_raw, hook_col) = if tr.attached {
                (
                    format!("HOOK: ATTACHED ({} RVAs)", tr.rva_count),
                    Rgba::new(82, 246, 158, 255),
                )
            } else if tr.rvas_loaded {
                (
                    format!("HOOK: STANDBY ({} RVAs)", tr.rva_count),
                    pal.accent,
                )
            } else {
                (
                    "HOOK: RVAS MISSING".to_owned(),
                    Rgba::new(255, 118, 122, 255),
                )
            };
            let hook_txt = i18n::tr(lang, &hook_raw);
            let cheats_raw = format!("{} ACTIVE", tr.active_cheats);
            let cheats_txt = i18n::tr(lang, &cheats_raw);
            let cheats_col = if tr.active_cheats > 0 {
                Rgba::new(108, 252, 174, 255)
            } else {
                Rgba::new(172, 192, 212, 225)
            };
            let cw = self.measure_width(FontKind::MonoBold, 12, cheats_txt.as_ref());
            self.draw_text_clipped(
                x + 14,
                sep_y + 8,
                max_text_x - cw - 8,
                FontKind::MonoBold,
                12,
                hook_txt.as_ref(),
                hook_col,
                false,
            );
            self.draw_text_right(
                max_text_x,
                sep_y + 8,
                x + 14,
                FontKind::MonoBold,
                12,
                cheats_txt.as_ref(),
                cheats_col,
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
                format!(
                    "ATLAS {}  •  [F6] İŞARET  •  [F5] GÜVENLİ DEĞİŞİM",
                    tr.location_count
                )
            } else {
                format!(
                    "ATLAS {}  •  [F6] WAYPOINT  •  [F5] SWAP SAFE",
                    tr.location_count
                )
            };
            self.draw_text_clipped(
                x + 14,
                sep_y + 27,
                max_text_x,
                FontKind::MonoBold,
                12,
                &line2,
                Rgba::new(186, 206, 224, 235),
                false,
            );
        } else {
            let status_line = format!(
                "{} {}G  •  {}T  •  {}G RAM  •  {}",
                state.hw.short_gpu_name(),
                state.hw.vram_gb_rounded(),
                state.hw.logical_cpus,
                state.hw.total_ram_gb_rounded(),
                state.hw.recommended_upscaler().to_ascii_uppercase(),
            );
            self.draw_text_clipped(
                x + 14,
                sep_y + 9,
                max_text_x,
                FontKind::MonoBold,
                12,
                &status_line,
                pal.accent,
                false,
            );
        }

        dirty.include(x - 2, y - 2, x + w + 2, y + h + 2);
    }

    fn draw_telemetry_hud(
        &mut self,
        state: &BoostMenuState,
        pal: &crate::config::ThemePalette,
        dirty: &mut DirtyRect,
    ) -> Option<i32> {
        let t = telemetry::latest();
        let gov = governor::snapshot();
        let ns = crate::neural_engine::snapshot();
        let show_dlss5_row = state.cfg.dlss5_enabled
            || ns.phase != crate::neural_engine::EnginePhase::Off;
        let fg_mult = injector::active_framegen_multiplier();
        let w = 464i32;
        let base_h = if state.cfg.hud_sparkline { 160 } else { 118 };
        let h = if show_dlss5_row { base_h + 18 } else { base_h };
        let margin = 36i32;
        let (x, y) = match state.cfg.hud_corner {
            HudCorner::BottomLeft => (44, CANVAS_H as i32 - h - margin),
            HudCorner::TopRight => (CANVAS_W as i32 - w - 44, 48),
            HudCorner::BottomRight => (CANVAS_W as i32 - w - 44, CANVAS_H as i32 - h - margin),
            HudCorner::TopLeft => {
                if state.open {
                    (44, CANVAS_H as i32 - h - margin)
                } else {
                    (44, 48)
                }
            }
        };
        let max_x = x + w - 12;

        self.fill_rect(x, y, w, h, pal.card_bg);
        self.fill_h_gradient(x, y, w, 3, pal.banner_left, pal.banner_right);
        self.stroke_rect(x, y, w, h, pal.border);

        let base_fps = match fg_mult {
            Some(m) if m >= 2 => t.fps / (m as f32),
            _ => t.fps,
        };
        let fps_col = if base_fps < 1.0 {
            Rgba::new(180, 198, 216, 255)
        } else if base_fps < 15.0 {
            Rgba::new(255, 78, 86, 255)
        } else if base_fps < 20.0 {
            Rgba::new(255, 198, 66, 255)
        } else {
            Rgba::new(66, 242, 152, 255)
        };
        let fps_txt = if t.fps > 0.5 {
            format!("{:5.1} FPS", t.fps)
        } else {
            "  --.- FPS".into()
        };
        self.draw_text_clipped(
            x + 12,
            y + 8,
            x + 150,
            FontKind::MonoBold,
            24,
            &fps_txt,
            fps_col,
            true,
        );

        let ft_txt = if let Some(mult) = fg_mult
            && t.fps > 0.5
        {
            format!(
                "{}xFG ~{:.1}b | {:.1}ms | 1% {:.0}",
                mult, base_fps, t.frame_ms, t.one_pct_low_fps
            )
        } else {
            format!(
                "{:.1}ms  (med {:.1} | 1% {:.0})",
                t.frame_ms, t.median_ms, t.one_pct_low_fps
            )
        };
        self.draw_text_clipped(
            x + 152,
            y + 14,
            max_x,
            FontKind::MonoBold,
            13,
            &ft_txt,
            Rgba::new(212, 224, 236, 240),
            false,
        );

        let (b_bg, b_fg) = match t.bottleneck.severity {
            BottleneckSeverity::Optimal => {
                (Rgba::new(18, 88, 56, 220), Rgba::new(98, 248, 170, 255))
            }
            BottleneckSeverity::Info => (Rgba::new(22, 68, 98, 220), pal.accent),
            BottleneckSeverity::Warn => (Rgba::new(112, 74, 14, 225), Rgba::new(255, 206, 86, 255)),
            BottleneckSeverity::Critical => {
                (Rgba::new(124, 24, 30, 235), Rgba::new(255, 118, 122, 255))
            }
        };
        let lang = state.cfg.language;
        let b_badge = i18n::tr(lang, t.bottleneck.badge);
        let badge_w =
            (self.measure_width(FontKind::MonoBold, 12, b_badge.as_ref()) + 14).min(176);
        let bx = x + w - badge_w - 10;
        self.fill_rect(bx, y + 36, badge_w, 19, b_bg);
        self.draw_text_clipped(
            bx + 7,
            y + 39,
            bx + badge_w - 4,
            FontKind::MonoBold,
            12,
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
            y + 39,
            bx - 6,
            FontKind::MonoBold,
            12,
            &stut,
            if restart_req {
                Rgba::new(255, 206, 86, 255)
            } else {
                Rgba::new(168, 188, 208, 235)
            },
            false,
        );

        let mut cursor_y = y + 60;
        if state.cfg.hud_sparkline {
            let gx = x + 12;
            let gw = w - 24;
            let gh = 36;
            self.fill_rect(gx, cursor_y, gw, gh, Rgba::new(5, 8, 13, 210));
            self.stroke_rect(gx, cursor_y, gw, gh, Rgba::new(255, 255, 255, 26));

            let fg_div = fg_mult.unwrap_or(1).max(1) as f32;
            let max_ms = 90.0f32 / fg_div;
            let thresh_30 = 33.3f32 / fg_div;
            let thresh_warn = 46.0f32 / fg_div;
            let thresh_15 = 66.7f32 / fg_div;
            let y_30 = cursor_y + gh - ((thresh_30 / max_ms) * gh as f32) as i32;
            let y_15 = cursor_y + gh - ((thresh_15 / max_ms) * gh as f32) as i32;
            self.fill_rect(gx + 1, y_30, gw - 2, 1, Rgba::new(66, 224, 152, 55));
            self.fill_rect(gx + 1, y_15, gw - 2, 1, Rgba::new(255, 78, 86, 85));

            let n = t.sparkline_len;
            if n > 0 {
                let bar_w = (gw as f32 / telemetry::SPARKLINE_LEN as f32).max(2.0);
                for i in 0..n {
                    let ms = t.sparkline[i].clamp(1.0, max_ms);
                    let bh = ((ms / max_ms) * (gh - 2) as f32).round() as i32;
                    let sx = gx + 1 + (i as f32 * bar_w) as i32;
                    let bw = (bar_w as i32 - 1).max(2).min(gx + gw - 1 - sx);
                    if bw <= 0 {
                        continue;
                    }
                    let col = if ms >= thresh_15 {
                        Rgba::new(255, 78, 86, 235)
                    } else if ms >= thresh_warn {
                        Rgba::new(255, 198, 66, 225)
                    } else {
                        pal.accent
                    };
                    self.fill_rect(sx, cursor_y + gh - 1 - bh, bw, bh.max(1), col);
                }
            }
            cursor_y += gh + 6;
        }

        let vram_pct = if t.vram_budget_mb > 0 {
            (t.vram_used_mb as f32 / t.vram_budget_mb as f32).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let vram_bar_col = if t.shared_vram_mb >= 1024 || vram_pct >= 0.92 {
            Rgba::new(255, 78, 86, 240)
        } else if vram_pct >= 0.84 {
            Rgba::new(255, 198, 66, 235)
        } else {
            Rgba::new(56, 226, 152, 230)
        };
        let vram_lbl = format!(
            "VRAM {:.1}/{:.1}G | PC:{:.2}G",
            t.vram_used_mb as f32 / 1024.0,
            t.vram_budget_mb as f32 / 1024.0,
            t.shared_vram_mb as f32 / 1024.0
        );
        let bar_x = x + 332;
        let bar_w = w - 344;
        self.draw_text_clipped(
            x + 12,
            cursor_y,
            bar_x - 8,
            FontKind::MonoBold,
            13,
            &vram_lbl,
            Rgba::new(220, 234, 246, 245),
            false,
        );
        self.fill_rect(bar_x, cursor_y + 4, bar_w, 8, Rgba::new(255, 255, 255, 24));
        self.fill_rect(
            bar_x,
            cursor_y + 4,
            ((bar_w as f32) * vram_pct) as i32,
            8,
            vram_bar_col,
        );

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
        let ram_col = if ram_paging {
            Rgba::new(255, 198, 66, 250)
        } else {
            Rgba::new(182, 202, 222, 235)
        };
        self.draw_text_clipped(
            x + 12,
            cursor_y + 18,
            max_x,
            FontKind::MonoBold,
            12,
            &ram_lbl,
            ram_col,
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
            x + 12,
            cursor_y + 35,
            max_x,
            FontKind::MonoBold,
            12,
            &gov_lbl,
            pal.accent,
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
                crate::neural_engine::EnginePhase::Active => Rgba::new(98, 248, 170, 255),
                crate::neural_engine::EnginePhase::Error
                | crate::neural_engine::EnginePhase::Unavailable => Rgba::new(255, 118, 122, 255),
                _ => Rgba::new(255, 206, 86, 255),
            };
            self.draw_text_clipped(
                x + 12,
                cursor_y + 52,
                max_x,
                FontKind::MonoBold,
                12,
                &ns_line,
                ns_col,
                false,
            );
        }

        dirty.include(x - 2, y - 2, x + w + 2, y + h + 2);
        (state.cfg.hud_corner == HudCorner::BottomRight).then_some(y)
    }

    fn draw_toast(
        &mut self,
        text: &str,
        accent_ok: bool,
        hud_br_top: Option<i32>,
        pal: &crate::config::ThemePalette,
        dirty: &mut DirtyRect,
    ) {
        let max_w = 780i32;
        let tw = self.measure_width(FontKind::UiBold, 16, text).clamp(240, max_w - 36);
        let w = (tw + 36).min(max_w);
        let h = 38;
        let x = CANVAS_W as i32 - w - 44;
        let y = match hud_br_top {
            Some(top) => top - h - 12,
            None => CANVAS_H as i32 - h - 36,
        };
        let bar = if accent_ok {
            pal.accent
        } else {
            Rgba::new(255, 92, 92, 255)
        };
        self.fill_rect(x, y, w, h, Rgba::new(10, 14, 22, 238));
        self.fill_rect(x, y, 5, h, bar);
        self.stroke_rect(x, y, w, h, bar);
        self.draw_text_clipped(
            x + 16,
            y + 9,
            x + w - 12,
            FontKind::UiBold,
            16,
            text,
            Rgba::new(242, 248, 255, 255),
            false,
        );
        dirty.include(x - 2, y - 2, x + w + 2, y + h + 2);
    }

    fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: Rgba) {
        if w <= 0 || h <= 0 || c.a == 0 {
            return;
        }
        let x0 = x.max(0) as usize;
        let y0 = y.max(0) as usize;
        let x1 = (x + w).min(CANVAS_W as i32).max(0) as usize;
        let y1 = (y + h).min(CANVAS_H as i32).max(0) as usize;
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        if c.a == 255 {
            let p = pack_premul(c.r, c.g, c.b, 255);
            for py in y0..y1 {
                self.pixels[py * CANVAS_W + x0..py * CANVAS_W + x1].fill(p);
            }
        } else {
            for py in y0..y1 {
                let row = &mut self.pixels[py * CANVAS_W + x0..py * CANVAS_W + x1];
                for dst in row.iter_mut() {
                    *dst = blend_premul(*dst, c.r, c.g, c.b, c.a);
                }
            }
        }
    }

    fn fill_h_gradient(&mut self, x: i32, y: i32, w: i32, h: i32, left: Rgba, right: Rgba) {
        if w <= 0 || h <= 0 {
            return;
        }
        let x0 = x.max(0) as usize;
        let y0 = y.max(0) as usize;
        let x1 = (x + w).min(CANVAS_W as i32).max(0) as usize;
        let y1 = (y + h).min(CANVAS_H as i32).max(0) as usize;
        let denom = (w - 1).max(1) as f32;
        for px in x0..x1 {
            let t = ((px as i32 - x) as f32 / denom).clamp(0.0, 1.0);
            let r = (left.r as f32 + (right.r as f32 - left.r as f32) * t) as u8;
            let g = (left.g as f32 + (right.g as f32 - left.g as f32) * t) as u8;
            let b = (left.b as f32 + (right.b as f32 - left.b as f32) * t) as u8;
            let a = (left.a as f32 + (right.a as f32 - left.a as f32) * t) as u8;
            for py in y0..y1 {
                let idx = py * CANVAS_W + px;
                self.pixels[idx] = blend_premul(self.pixels[idx], r, g, b, a);
            }
        }
    }

    fn stroke_rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: Rgba) {
        self.fill_rect(x, y, w, 1, c);
        self.fill_rect(x, y + h - 1, w, 1, c);
        self.fill_rect(x, y, 1, h, c);
        self.fill_rect(x + w - 1, y, 1, h, c);
    }

    fn blit_premul_image(&mut self, dx: i32, dy: i32, img_w: usize, img_h: usize, src: &[u32]) {
        if img_w == 0 || img_h == 0 || src.len() < img_w * img_h {
            return;
        }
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
                let sa = (sp >> 24) & 0xFF;
                if sa == 0 {
                    continue;
                }
                let di = dst_row + px as usize;
                if sa == 255 {
                    self.pixels[di] = sp;
                } else {
                    let inv = 255 - sa;
                    let dp = self.pixels[di];
                    let da = (dp >> 24) & 0xFF;
                    let dr = (dp >> 16) & 0xFF;
                    let dg = (dp >> 8) & 0xFF;
                    let db = dp & 0xFF;
                    let oa = (sa + (da * inv + 127) / 255).min(255);
                    let or = (((sp >> 16) & 0xFF) + (dr * inv + 127) / 255).min(255);
                    let og = (((sp >> 8) & 0xFF) + (dg * inv + 127) / 255).min(255);
                    let ob = ((sp & 0xFF) + (db * inv + 127) / 255).min(255);
                    self.pixels[di] = (oa << 24) | (or << 16) | (og << 8) | ob;
                }
            }
        }
    }

    fn fill_circle(&mut self, cx: i32, cy: i32, radius: i32, c: Rgba) {
        let r2 = radius * radius;
        for dy in -radius..=radius {
            let py = cy + dy;
            if py < 0 || py >= CANVAS_H as i32 {
                continue;
            }
            for dx in -radius..=radius {
                let px = cx + dx;
                if px < 0 || px >= CANVAS_W as i32 {
                    continue;
                }
                if dx * dx + dy * dy <= r2 {
                    let idx = py as usize * CANVAS_W + px as usize;
                    self.pixels[idx] = blend_premul(self.pixels[idx], c.r, c.g, c.b, c.a);
                }
            }
        }
    }

    fn draw_halftone_dots(&mut self, x: i32, y: i32, w: i32, h: i32, c: Rgba) {
        let step = 11;
        for gy in (0..h).step_by(step) {
            for gx in (0..w).step_by(step) {
                let t = gx as f32 / w.max(1) as f32;
                let r = if t > 0.65 {
                    3
                } else if t > 0.30 {
                    2
                } else {
                    1
                };
                let alpha = ((c.a as f32) * (0.35 + 0.65 * t)) as u8;
                self.fill_circle(x + gx + 4, y + gy + 4, r, Rgba::new(c.r, c.g, c.b, alpha));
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
        if max_x <= x {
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
                    x + 2,
                    y + 2,
                    max_x,
                    glyph.w,
                    glyph.h,
                    &glyph.alpha,
                    Rgba::new(0, 0, 0, (color.a as u16 * 190 / 255) as u8),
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

fn wrap_text(s: &str, max_chars: usize) -> Vec<String> {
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
    lines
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
}
