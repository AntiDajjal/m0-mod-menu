//! Zero-allocation anti-aliased SDF 2D UI widget primitives for premultiplied-BGRA canvases.
//!
//! Shared by BOTH the In-Game Overlay (`render.rs`) and Desktop Setup Launcher (`m0-setup`)
//! so every rounded card, glass border, 3-stop accent gradient, animated toggle switch,
//! hybrid gradient slider, keycap badge, and callout pill looks identical and butter-smooth.

use crate::config::Rgba;
use crate::theme::{self, TOGGLE_OFF_TRACK, gradient_3, lerp_rgba, scale_alpha, with_alpha};

#[inline(always)]
pub fn pack_premul(r: u8, g: u8, b: u8, a: u8) -> u32 {
    let af = u32::from(a);
    let pr = (u32::from(r) * af + 127) / 255;
    let pg = (u32::from(g) * af + 127) / 255;
    let pb = (u32::from(b) * af + 127) / 255;
    (af << 24) | (pr << 16) | (pg << 8) | pb
}

#[inline(always)]
pub fn blend_premul(dst: u32, r: u8, g: u8, b: u8, a: u8) -> u32 {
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

/// Lightweight zero-allocation view over any 32-bit premultiplied-BGRA pixel buffer.
/// When `scale == 1.0`, all coordinates are 1:1 physical pixels; when `scale != 1.0`,
/// public drawing methods scale logical DIP coordinates into crisp physical pixels once.
pub struct CanvasBuf<'a> {
    pub pixels: &'a mut [u32],
    pub w: usize,
    pub h: usize,
    pub scale: f32,
}

impl<'a> CanvasBuf<'a> {
    #[inline]
    pub fn new(pixels: &'a mut [u32], w: usize, h: usize) -> Self {
        Self {
            pixels,
            w,
            h,
            scale: 1.0,
        }
    }

    #[inline]
    pub fn new_scaled(pixels: &'a mut [u32], w: usize, h: usize, scale: f32) -> Self {
        Self {
            pixels,
            w,
            h,
            scale: scale.clamp(0.5, 4.0),
        }
    }

    #[inline(always)]
    fn is_unscaled(&self) -> bool {
        (self.scale - 1.0).abs() < 1e-3
    }

    #[inline(always)]
    fn sx(&self, v: i32) -> i32 {
        if self.is_unscaled() {
            v
        } else {
            (v as f32 * self.scale).round() as i32
        }
    }

    #[inline(always)]
    fn sd(&self, v: i32) -> i32 {
        if v <= 0 {
            0
        } else if self.is_unscaled() {
            v
        } else {
            ((v as f32 * self.scale).round() as i32).max(1)
        }
    }

    #[inline(always)]
    fn sf(&self, v: f32) -> f32 {
        if self.is_unscaled() {
            v
        } else {
            v * self.scale
        }
    }

    #[inline(always)]
    fn blend_px(&mut self, x: usize, y: usize, c: Rgba, cov: f32) {
        if x >= self.w || y >= self.h {
            return;
        }
        let a = (f32::from(c.a) * cov.clamp(0.0, 1.0) + 0.5) as u8;
        if a == 0 {
            return;
        }
        let idx = y * self.w + x;
        self.pixels[idx] = blend_premul(self.pixels[idx], c.r, c.g, c.b, a);
    }

    /// Unscaled physical-pixel solid/translucent axis-aligned fill.
    #[inline]
    fn fill_rect_raw(&mut self, x: i32, y: i32, w: i32, h: i32, c: Rgba) {
        if w <= 0 || h <= 0 || c.a == 0 {
            return;
        }
        let x0 = x.max(0) as usize;
        let y0 = y.max(0) as usize;
        let x1 = (x + w).min(self.w as i32).max(0) as usize;
        let y1 = (y + h).min(self.h as i32).max(0) as usize;
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        if c.a == 255 {
            let p = pack_premul(c.r, c.g, c.b, 255);
            for py in y0..y1 {
                self.pixels[py * self.w + x0..py * self.w + x1].fill(p);
            }
        } else {
            for py in y0..y1 {
                let row = &mut self.pixels[py * self.w + x0..py * self.w + x1];
                for dst in row.iter_mut() {
                    *dst = blend_premul(*dst, c.r, c.g, c.b, c.a);
                }
            }
        }
    }

    /// Fast solid/translucent axis-aligned fill (edge-to-edge rounding avoids 1px seams).
    pub fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: Rgba) {
        if w <= 0 || h <= 0 || c.a == 0 {
            return;
        }
        if self.is_unscaled() {
            self.fill_rect_raw(x, y, w, h, c);
        } else {
            let x0 = self.sx(x);
            let y0 = self.sx(y);
            let x1 = self.sx(x + w);
            let y1 = self.sx(y + h);
            let pw = (x1 - x0).max(1);
            let ph = (y1 - y0).max(1);
            self.fill_rect_raw(x0, y0, pw, ph, c);
        }
    }

    /// Anti-aliased SDF rounded rectangle fill (fast interior span + AA corner arcs).
    pub fn fill_rounded_rect(&mut self, x: i32, y: i32, w: i32, h: i32, radius: i32, c: Rgba) {
        if w <= 0 || h <= 0 || c.a == 0 {
            return;
        }
        let (x, y, w, h, radius) = if self.is_unscaled() {
            (x, y, w, h, radius)
        } else {
            let x0 = self.sx(x);
            let y0 = self.sx(y);
            let x1 = self.sx(x + w);
            let y1 = self.sx(y + h);
            (x0, y0, (x1 - x0).max(1), (y1 - y0).max(1), self.sd(radius))
        };
        self.fill_rounded_rect_raw(x, y, w, h, radius, c);
    }

    fn fill_rounded_rect_raw(&mut self, x: i32, y: i32, w: i32, h: i32, radius: i32, c: Rgba) {
        let r = radius.min(w / 2).min(h / 2).max(0);
        if r <= 1 {
            self.fill_rect_raw(x, y, w, h, c);
            return;
        }
        let rf = r as f32;
        let x0 = x.max(0);
        let y0 = y.max(0);
        let x1 = (x + w).min(self.w as i32);
        let y1 = (y + h).min(self.h as i32);
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        let inner_left = x + r;
        let inner_right = x + w - r;
        let inner_top = y + r;
        let inner_bot = y + h - r;

        // Fast middle band (full width, zero SDF math!)
        let mid_y0 = inner_top.clamp(y0, y1);
        let mid_y1 = inner_bot.clamp(mid_y0, y1);
        if mid_y1 > mid_y0 {
            self.fill_rect_raw(x0, mid_y0, x1 - x0, mid_y1 - mid_y0, c);
        }

        // Top and bottom corner bands
        for py in (y0..mid_y0).chain(mid_y1..y1) {
            // Fast horizontal inner span between corners
            let sx0 = inner_left.max(x0);
            let sx1 = inner_right.min(x1);
            if sx1 > sx0 {
                self.fill_rect_raw(sx0, py, sx1 - sx0, 1, c);
            }
            let cy = if py < inner_top {
                inner_top as f32 - 0.5
            } else {
                inner_bot as f32 - 0.5
            };
            let dy = (py as f32 + 0.5) - cy;
            // Left corner
            for px in x0..sx0.min(x1) {
                let dx = (px as f32 + 0.5) - (inner_left as f32 - 0.5);
                let dist = (dx * dx + dy * dy).sqrt() - rf;
                let cov = (0.5 - dist).clamp(0.0, 1.0);
                if cov > 0.0 {
                    self.blend_px(px as usize, py as usize, c, cov);
                }
            }
            // Right corner
            for px in sx1.max(x0)..x1 {
                let dx = (px as f32 + 0.5) - (inner_right as f32 - 0.5);
                let dist = (dx * dx + dy * dy).sqrt() - rf;
                let cov = (0.5 - dist).clamp(0.0, 1.0);
                if cov > 0.0 {
                    self.blend_px(px as usize, py as usize, c, cov);
                }
            }
        }
    }

    /// Anti-aliased `1px` (scaled cleanly on high-DPI) rounded rectangle border stroke.
    pub fn stroke_rounded_rect(&mut self, x: i32, y: i32, w: i32, h: i32, radius: i32, c: Rgba) {
        if w <= 1 || h <= 1 || c.a == 0 {
            return;
        }
        let (x, y, w, h, radius) = if self.is_unscaled() {
            (x, y, w, h, radius)
        } else {
            let x0 = self.sx(x);
            let y0 = self.sx(y);
            let x1 = self.sx(x + w);
            let y1 = self.sx(y + h);
            (x0, y0, (x1 - x0).max(2), (y1 - y0).max(2), self.sd(radius))
        };
        let t = (self.scale.round() as i32).clamp(1, 2);
        let r = radius.min(w / 2).min(h / 2).max(0);
        if r <= 1 {
            self.fill_rect_raw(x, y, w, t, c);
            self.fill_rect_raw(x, y + h - t, w, t, c);
            self.fill_rect_raw(x, y + t, t, (h - t * 2).max(0), c);
            self.fill_rect_raw(x + w - t, y + t, t, (h - t * 2).max(0), c);
            return;
        }
        let rf = r as f32 - 0.5 * t as f32;
        let half_t = 0.5 * t as f32;
        let inner_left = x + r;
        let inner_right = x + w - r;
        let inner_top = y + r;
        let inner_bot = y + h - r;

        // Straight edges
        self.fill_rect_raw(inner_left, y, (inner_right - inner_left).max(0), t, c);
        self.fill_rect_raw(
            inner_left,
            y + h - t,
            (inner_right - inner_left).max(0),
            t,
            c,
        );
        self.fill_rect_raw(x, inner_top, t, (inner_bot - inner_top).max(0), c);
        self.fill_rect_raw(
            x + w - t,
            inner_top,
            t,
            (inner_bot - inner_top).max(0),
            c,
        );

        // 4 anti-aliased corner rings
        let corners = [
            (x, inner_left, y, inner_top, inner_left as f32 - 0.5, inner_top as f32 - 0.5),
            (
                inner_right,
                x + w,
                y,
                inner_top,
                inner_right as f32 - 0.5,
                inner_top as f32 - 0.5,
            ),
            (
                x,
                inner_left,
                inner_bot,
                y + h,
                inner_left as f32 - 0.5,
                inner_bot as f32 - 0.5,
            ),
            (
                inner_right,
                x + w,
                inner_bot,
                y + h,
                inner_right as f32 - 0.5,
                inner_bot as f32 - 0.5,
            ),
        ];
        for (bx0, bx1, by0, by1, cx, cy) in corners {
            let py0 = by0.max(0);
            let py1 = by1.min(self.h as i32);
            let px0 = bx0.max(0);
            let px1 = bx1.min(self.w as i32);
            for py in py0..py1 {
                let dy = (py as f32 + 0.5) - cy;
                for px in px0..px1 {
                    let dx = (px as f32 + 0.5) - cx;
                    let dist = ((dx * dx + dy * dy).sqrt() - rf).abs();
                    let cov = (half_t + 0.5 - dist).clamp(0.0, 1.0);
                    if cov > 0.0 {
                        self.blend_px(px as usize, py as usize, c, cov);
                    }
                }
            }
        }
    }

    /// Dashed rounded rectangle border (for Drag-and-Drop Game Folder dropzones).
    pub fn stroke_rounded_rect_dashed(
        &mut self,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        radius: i32,
        c: Rgba,
    ) {
        if w <= 2 || h <= 2 || c.a == 0 {
            return;
        }
        let (x, y, w, h, radius) = if self.is_unscaled() {
            (x, y, w, h, radius)
        } else {
            let x0 = self.sx(x);
            let y0 = self.sx(y);
            let x1 = self.sx(x + w);
            let y1 = self.sx(y + h);
            (x0, y0, (x1 - x0).max(2), (y1 - y0).max(2), self.sd(radius))
        };
        let t = (self.scale.round() as i32).clamp(1, 2);
        let r = radius.min(w / 2).min(h / 2).max(2);
        let dash = self.sd(8);
        let gap = self.sd(5);
        let stride = dash + gap;

        let mut sx = x + r;
        while sx < x + w - r {
            let seg = dash.min((x + w - r) - sx);
            self.fill_rect_raw(sx, y, seg, t, c);
            self.fill_rect_raw(sx, y + h - t, seg, t, c);
            sx += stride;
        }
        let mut sy = y + r;
        while sy < y + h - r {
            let seg = dash.min((y + h - r) - sy);
            self.fill_rect_raw(x, sy, t, seg, c);
            self.fill_rect_raw(x + w - t, sy, t, seg, c);
            sy += stride;
        }
        // Subtle solid rounded corners to keep geometry crisp
        let rf = r as f32 - 0.5 * t as f32;
        let half_t = 0.5 * t as f32;
        let inner_left = x + r;
        let inner_right = x + w - r;
        let inner_top = y + r;
        let inner_bot = y + h - r;
        let corners = [
            (x, inner_left, y, inner_top, inner_left as f32 - 0.5, inner_top as f32 - 0.5),
            (
                inner_right,
                x + w,
                y,
                inner_top,
                inner_right as f32 - 0.5,
                inner_top as f32 - 0.5,
            ),
            (
                x,
                inner_left,
                inner_bot,
                y + h,
                inner_left as f32 - 0.5,
                inner_bot as f32 - 0.5,
            ),
            (
                inner_right,
                x + w,
                inner_bot,
                y + h,
                inner_right as f32 - 0.5,
                inner_bot as f32 - 0.5,
            ),
        ];
        for (bx0, bx1, by0, by1, cx, cy) in corners {
            for py in by0.max(0)..by1.min(self.h as i32) {
                let dy = (py as f32 + 0.5) - cy;
                for px in bx0.max(0)..bx1.min(self.w as i32) {
                    let dx = (px as f32 + 0.5) - cx;
                    let dist = ((dx * dx + dy * dy).sqrt() - rf).abs();
                    let cov = (half_t + 0.5 - dist).clamp(0.0, 1.0);
                    if cov > 0.0 {
                        self.blend_px(px as usize, py as usize, c, cov);
                    }
                }
            }
        }
    }

    /// 3-stop horizontal gradient inside an anti-aliased rounded rectangle (`c0 -> c1 -> c2`).
    #[allow(clippy::too_many_arguments)]
    pub fn fill_rounded_h_gradient_3(
        &mut self,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        radius: i32,
        c0: Rgba,
        c1: Rgba,
        c2: Rgba,
    ) {
        if w <= 0 || h <= 0 {
            return;
        }
        let (x, y, w, h, radius) = if self.is_unscaled() {
            (x, y, w, h, radius)
        } else {
            let x0 = self.sx(x);
            let y0 = self.sx(y);
            let x1 = self.sx(x + w);
            let y1 = self.sx(y + h);
            (x0, y0, (x1 - x0).max(1), (y1 - y0).max(1), self.sd(radius))
        };
        let r = radius.min(w / 2).min(h / 2).max(0);
        let rf = r as f32;
        let x0 = x.max(0);
        let y0 = y.max(0);
        let x1 = (x + w).min(self.w as i32);
        let y1 = (y + h).min(self.h as i32);
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        let denom = (w - 1).max(1) as f32;
        let inner_left = x + r;
        let inner_right = x + w - r;
        let inner_top = y + r;
        let inner_bot = y + h - r;

        for px in x0..x1 {
            let t = ((px - x) as f32 / denom).clamp(0.0, 1.0);
            let col = gradient_3(c0, c1, c2, t);
            if col.a == 0 {
                continue;
            }
            let in_x_corner = px < inner_left || px >= inner_right;
            let cx = if px < inner_left {
                inner_left as f32 - 0.5
            } else {
                inner_right as f32 - 0.5
            };
            let dx = (px as f32 + 0.5) - cx;

            for py in y0..y1 {
                if r > 1 && in_x_corner && (py < inner_top || py >= inner_bot) {
                    let cy = if py < inner_top {
                        inner_top as f32 - 0.5
                    } else {
                        inner_bot as f32 - 0.5
                    };
                    let dy = (py as f32 + 0.5) - cy;
                    let cov = (0.5 - ((dx * dx + dy * dy).sqrt() - rf)).clamp(0.0, 1.0);
                    if cov > 0.0 {
                        self.blend_px(px as usize, py as usize, col, cov);
                    }
                } else {
                    let idx = py as usize * self.w + px as usize;
                    self.pixels[idx] = blend_premul(self.pixels[idx], col.r, col.g, col.b, col.a);
                }
            }
        }
    }

    /// Top `1–2px` signature Vice Glass gradient hairline inset inside a rounded panel's top edge.
    pub fn draw_top_accent_line(
        &mut self,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        inset_x: i32,
        c0: Rgba,
        c1: Rgba,
        c2: Rgba,
    ) {
        let lx = x + inset_x;
        let lw = (w - inset_x * 2).max(2);
        self.fill_rounded_h_gradient_3(lx, y, lw, h, 0, c0, c1, c2);
    }

    /// Anti-aliased circle fill (crisp thumbs, glowing indicator dots, radio beacons).
    pub fn fill_circle_aa(&mut self, cx: f32, cy: f32, radius: f32, c: Rgba) {
        if radius <= 0.0 || c.a == 0 {
            return;
        }
        let cx = self.sf(cx);
        let cy = self.sf(cy);
        let radius = self.sf(radius);
        let x0 = ((cx - radius - 1.5).floor() as i32).max(0);
        let y0 = ((cy - radius - 1.5).floor() as i32).max(0);
        let x1 = ((cx + radius + 1.5).ceil() as i32).min(self.w as i32);
        let y1 = ((cy + radius + 1.5).ceil() as i32).min(self.h as i32);
        for py in y0..y1 {
            let dy = (py as f32 + 0.5) - cy;
            for px in x0..x1 {
                let dx = (px as f32 + 0.5) - cx;
                let cov = (0.5 - ((dx * dx + dy * dy).sqrt() - radius)).clamp(0.0, 1.0);
                if cov > 0.0 {
                    self.blend_px(px as usize, py as usize, c, cov);
                }
            }
        }
    }

    /// Subtle dark ambient drop shadow around a floating glass card.
    pub fn draw_soft_shadow(&mut self, x: i32, y: i32, w: i32, h: i32, radius: i32, alpha: u8) {
        if alpha == 0 {
            return;
        }
        for step in (1..=4).rev() {
            let expand = step * 2;
            let a = (u32::from(alpha) * (5 - step as u32) / 14) as u8;
            self.fill_rounded_rect(
                x - expand / 2,
                y + step,
                w + expand,
                h + expand / 2,
                radius + step,
                Rgba::new(0, 0, 0, a),
            );
        }
    }

    /// Glowing `3px` left active indicator bar with soft horizontal cyan bloom.
    pub fn draw_glow_left_bar(&mut self, x: i32, y: i32, h: i32, accent: Rgba) {
        if h <= 4 || accent.a == 0 {
            return;
        }
        // Soft rightward halo
        for dx in 3..14 {
            let falloff = (1.0 - (dx - 3) as f32 / 11.0).powi(2);
            let a = (f32::from(accent.a) * 0.22 * falloff) as u8;
            if a > 0 {
                self.fill_rect(x + dx, y + 2, 1, (h - 4).max(1), with_alpha(accent, a));
            }
        }
        // Crisp 3px pill bar
        self.fill_rounded_rect(x, y + 3, 3, (h - 6).max(4), 2, accent);
    }

    /// Animated pill toggle switch (`anim_t` in `0.0..=1.0`: `#232938` -> `on_color`).
    pub fn draw_toggle_switch(
        &mut self,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        anim_t: f32,
        on_color: Rgba,
        alpha_mul: f32,
    ) {
        let t = anim_t.clamp(0.0, 1.0);
        let track = scale_alpha(lerp_rgba(TOGGLE_OFF_TRACK, on_color, t), alpha_mul);
        let r = h / 2;
        self.fill_rounded_rect(x, y, w, h, r, track);
        let border_col = scale_alpha(
            lerp_rgba(
                Rgba::new(255, 255, 255, 36),
                with_alpha(on_color, 180),
                t,
            ),
            alpha_mul,
        );
        self.stroke_rounded_rect(x, y, w, h, r, border_col);

        let thumb_r = (h as f32 * 0.5) - 3.0;
        let min_cx = x as f32 + 3.0 + thumb_r;
        let max_cx = (x + w) as f32 - 3.0 - thumb_r;
        let cx = min_cx + (max_cx - min_cx) * t;
        let cy = y as f32 + h as f32 * 0.5;
        // Subtle glow under thumb when ON
        if t > 0.1 {
            self.fill_circle_aa(
                cx,
                cy,
                thumb_r + 2.5,
                scale_alpha(with_alpha(on_color, (72.0 * t) as u8), alpha_mul),
            );
        }
        self.fill_circle_aa(
            cx,
            cy,
            thumb_r,
            scale_alpha(Rgba::new(248, 252, 255, 255), alpha_mul),
        );
    }

    /// Hybrid `4px` gradient-filled progress slider track with glowing circular thumb.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_slider_track(
        &mut self,
        x: i32,
        cy: i32,
        w: i32,
        frac: f32,
        c0: Rgba,
        c1: Rgba,
        c2: Rgba,
        selected: bool,
        alpha_mul: f32,
    ) {
        let f = frac.clamp(0.0, 1.0);
        let ty = cy - 2;
        self.fill_rounded_rect(x, ty, w, 4, 2, scale_alpha(theme::SLIDER_TRACK_BG, alpha_mul));
        let fill_w = ((w as f32) * f).round() as i32;
        if fill_w >= 3 {
            self.fill_rounded_h_gradient_3(
                x,
                ty,
                fill_w,
                4,
                2,
                scale_alpha(c0, alpha_mul),
                scale_alpha(c1, alpha_mul),
                scale_alpha(c2, alpha_mul),
            );
        }
        let thumb_x = x as f32 + (w as f32) * f;
        let thumb_r = if selected { 5.5 } else { 4.2 };
        if selected {
            self.fill_circle_aa(
                thumb_x,
                cy as f32,
                thumb_r + 3.2,
                scale_alpha(with_alpha(c0, 76), alpha_mul),
            );
        }
        self.fill_circle_aa(
            thumb_x,
            cy as f32,
            thumb_r,
            scale_alpha(Rgba::new(246, 250, 255, 255), alpha_mul),
        );
    }

    /// Subtle step dots indicating current selection out of total choices for segmented enums.
    pub fn draw_step_dots(
        &mut self,
        right_x: i32,
        y: i32,
        index: usize,
        count: usize,
        accent: Rgba,
        alpha_mul: f32,
    ) {
        let n = count.clamp(2, 8);
        let active = index.min(n - 1);
        let dot_w = 5i32;
        let active_w = 11i32;
        let gap = 3i32;
        let total_w = (n as i32 - 1) * (dot_w + gap) + active_w;
        let mut cx = right_x - total_w;
        for i in 0..n {
            let (w, col) = if i == active {
                (active_w, scale_alpha(accent, alpha_mul))
            } else {
                (dot_w, scale_alpha(Rgba::new(255, 255, 255, 46), alpha_mul))
            };
            self.fill_rounded_rect(cx, y, w, 3, 1, col);
            cx += w + gap;
        }
    }

    /// Crisp vector amber warning triangle + exclamation mark for inspector callout pills.
    pub fn draw_warning_icon(&mut self, cx: i32, cy: i32, color: Rgba) {
        // Simple filled anti-aliased triangle (top: cy-6, base: cy+5, half-w: 6)
        for dy in -6..=5 {
            let t = (dy + 6) as f32 / 11.0;
            let hw = (t * 6.5).round() as i32;
            let py = cy + dy;
            if dy == -6 || dy == 5 {
                self.fill_rect(cx - hw, py, hw * 2 + 1, 1, color);
            } else {
                self.fill_rect(cx - hw, py, hw * 2 + 1, 1, with_alpha(color, (u32::from(color.a) * 52 / 255) as u8));
                self.fill_rect(cx - hw, py, 2, 1, color);
                self.fill_rect(cx + hw - 1, py, 2, 1, color);
            }
        }
        // Exclamation bar + dot
        self.fill_rect(cx, cy - 3, 1, 4, color);
        self.fill_rect(cx, cy + 2, 1, 2, color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aa_widgets_draw_cleanly_within_bounds_without_panic() {
        let mut buf = vec![0u32; 200 * 120];
        let mut c = CanvasBuf::new(&mut buf, 200, 120);
        c.draw_soft_shadow(12, 12, 160, 80, 12, 90);
        c.fill_rounded_rect(12, 12, 160, 80, 12, theme::BASE_GLASS_OVERLAY);
        c.draw_top_accent_line(12, 12, 160, 2, 10, theme::ACCENT_CYAN, theme::ACCENT_VIOLET, theme::ACCENT_MAGENTA);
        c.stroke_rounded_rect(12, 12, 160, 80, 12, theme::BORDER_SUBTLE);
        c.draw_glow_left_bar(14, 24, 34, theme::ACCENT_CYAN);
        c.draw_toggle_switch(120, 28, 40, 20, 0.85, theme::SEMANTIC_SUCCESS, 1.0);
        c.draw_slider_track(30, 66, 100, 0.65, theme::ACCENT_CYAN, theme::ACCENT_VIOLET, theme::ACCENT_MAGENTA, true, 1.0);
        c.draw_step_dots(160, 78, 2, 5, theme::ACCENT_CYAN, 1.0);
        c.draw_warning_icon(24, 24, theme::SEMANTIC_WARNING);
        assert!(buf.iter().any(|&p| p != 0));
    }

    #[test]
    fn scaled_canvas_maps_coordinates_2x_without_double_scaling() {
        let mut buf = vec![0u32; 400 * 240];
        let mut c = CanvasBuf::new_scaled(&mut buf, 400, 240, 2.0);
        c.fill_rounded_rect(10, 20, 50, 30, 6, theme::ACCENT_CYAN);
        // Logical [10..60, 20..50] -> Physical [20..120, 40..100]
        assert_eq!(c.pixels[39 * 400 + 70], 0);
        assert_ne!(c.pixels[45 * 400 + 70], 0);
        assert_eq!(c.pixels[101 * 400 + 70], 0);
        assert_eq!(c.pixels[70 * 400 + 18], 0);
        assert_eq!(c.pixels[70 * 400 + 122], 0);
        // Verify all widgets draw cleanly at 2x scale without panics
        c.stroke_rounded_rect(10, 20, 50, 30, 6, theme::BORDER_SUBTLE);
        c.stroke_rounded_rect_dashed(70, 20, 60, 30, 6, theme::ACCENT_VIOLET);
        c.draw_toggle_switch(10, 60, 40, 20, 1.0, theme::SEMANTIC_SUCCESS, 1.0);
        c.draw_slider_track(60, 70, 80, 0.5, theme::ACCENT_CYAN, theme::ACCENT_VIOLET, theme::ACCENT_MAGENTA, true, 1.0);
        c.draw_glow_left_bar(4, 20, 30, theme::ACCENT_CYAN);
        c.draw_warning_icon(160, 70, theme::SEMANTIC_WARNING);
    }
}
