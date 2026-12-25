//! M0 Universal Launcher v3.0 — Native 32-bit BGRA 4-Zone Desktop Renderer.
//!
//! Adopts the visual hierarchy, layout, and UX interaction model of the M0 Universal v3.0
//! reference design:
//! - Slim Left Icon Rail (5 views: Home, Graphics, Tuning, Binds, Settings + Discord, Buy Me a Coffee, Language switcher, Activity Log)
//! - Top Command Bar (Real M0 Logo + Active Runtime Switcher + Global Setting Search + Real Hardware Badge + Profile + Update Pill)
//! - Main Scrollable Workspace (Home with 1-Click Fix All & Port-Specific Tools, Graphics + Top 5 Presets, External Fine-Tuning, Keybinds, Settings & Danger Zone)
//! - Right Contextual Inspector (24-LED Live VRAM Budget Meter + Hover Setting Inspector + Show Changed filter)
//! - Sticky Bottom Launch Dock (Version/SHA-256 badge, active runtime & preset summary, Series S/X/PS5 Pro quick pills, Slanted PLAY split button)

use m0_mod_menu::config::{Language, Rgba, vk_display_name};
use m0_mod_menu::theme::with_alpha;
use m0_mod_menu::ui_widgets::CanvasBuf;
use m0_mod_menu::updater::UpdateState;

use crate::i18n_setup::uni_t;
use crate::ui_render::{
    FontRole, LauncherRenderer, draw_uni_logo_globe, draw_uni_logo_terminal, draw_uni_nav_graphics,
    draw_uni_nav_home, draw_uni_nav_keybinds, draw_uni_nav_settings, draw_uni_nav_tuning,
};
use crate::ui_state::{
    HitId, LauncherState, LogSeverity, UNI_DOCK_H, UNI_H, UNI_INSPECT_W, UNI_RAIL_W, UNI_SEARCH_H,
    UNI_SEARCH_W, UNI_SEARCH_X, UNI_SEARCH_Y, UNI_TOP_H, UNI_W, UiRect, UniversalTab,
};
use crate::universal_ops::{
    self, ALL_SETTINGS, ControlKind, GraphicsSubTab, RuntimeTarget, SettingId, Top5Preset,
    TuningSubTab,
};

const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Copy)]
struct UniPalette {
    bg_base: Rgba,
    bg_rail: Rgba,
    bg_topbar: Rgba,
    bg_surface: Rgba,
    bg_elevated: Rgba,
    bg_well: Rgba,
    border_subtle: Rgba,
    border_strong: Rgba,
    accent: Rgba,
    accent_soft: Rgba,
    accent_secondary: Rgba,
    text_primary: Rgba,
    text_secondary: Rgba,
    text_muted: Rgba,
    text_on_accent: Rgba,
    success: Rgba,
    warning: Rgba,
    danger: Rgba,
}

impl UniPalette {
    fn for_hw(is_amd: bool) -> Self {
        let (accent, accent_soft, accent_secondary) = if is_amd {
            (
                Rgba::new(255, 90, 31, 255),  // #FF5A1F Radeon Ember
                Rgba::new(255, 90, 31, 42),   // crisp ember tint
                Rgba::new(245, 158, 11, 255), // amber secondary
            )
        } else {
            (
                Rgba::new(0, 229, 255, 255),  // #00E5FF Electric Cyan
                Rgba::new(0, 229, 255, 38),   // crisp cyan tint
                Rgba::new(139, 92, 246, 255), // #8B5CF6 Violet secondary
            )
        };
        Self {
            bg_base: Rgba::new(8, 10, 15, 255),
            bg_rail: Rgba::new(13, 16, 23, 255),
            bg_topbar: Rgba::new(11, 14, 21, 255),
            bg_surface: Rgba::new(20, 24, 35, 255),
            bg_elevated: Rgba::new(28, 33, 48, 255),
            bg_well: Rgba::new(13, 16, 24, 255),
            border_subtle: Rgba::new(255, 255, 255, 36),
            border_strong: Rgba::new(255, 255, 255, 68),
            accent,
            accent_soft,
            accent_secondary,
            text_primary: Rgba::new(255, 255, 255, 255),
            text_secondary: Rgba::new(212, 222, 238, 255),
            text_muted: Rgba::new(158, 172, 194, 255),
            text_on_accent: Rgba::new(6, 7, 10, 255),
            success: Rgba::new(34, 211, 138, 255),
            warning: Rgba::new(251, 180, 36, 255),
            danger: Rgba::new(248, 86, 86, 255),
        }
    }
}

/// Draws a slanted gaming parallelogram pill (skewX(-10deg) aesthetic from the reference prototype).
fn fill_slanted_pill(c: &mut CanvasBuf<'_>, x: i32, y: i32, w: i32, h: i32, skew: i32, col: Rgba) {
    if w <= 0 || h <= 0 || col.a == 0 {
        return;
    }
    for row in 0..h {
        let t = row as f32 / (h.max(1) as f32);
        let dx = ((1.0 - t) * skew as f32).round() as i32;
        c.fill_rect(x + dx, y + row, w, 1, col);
    }
}

fn stroke_slanted_pill(
    c: &mut CanvasBuf<'_>,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    skew: i32,
    col: Rgba,
) {
    if w <= 2 || h <= 2 || col.a == 0 {
        return;
    }
    // Top and bottom edges
    c.fill_rect(x + skew, y, w, 1, col);
    c.fill_rect(x, y + h - 1, w, 1, col);
    // Left and right slanted edges
    for row in 0..h {
        let t = row as f32 / (h.max(1) as f32);
        let dx = ((1.0 - t) * skew as f32).round() as i32;
        c.fill_rect(x + dx, y + row, 1, 1, col);
        c.fill_rect(x + dx + w - 1, y + row, 1, 1, col);
    }
}

pub fn render_universal(r: &mut LauncherRenderer, state: &mut LauncherState, draw_search_text: bool) {
    state.hit_rects.clear();
    let pal = UniPalette::for_hw(state.hw.is_amd);

    // 1. Base Canvas + Subtle Grid Mesh + Ambient Corner Glow
    {
        let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
        c.fill_rect(0, 0, UNI_W, UNI_H, pal.bg_base);

        // Subtle 36px tactical grid mesh
        let grid_col = Rgba::new(255, 255, 255, 6);
        let mut gx = UNI_RAIL_W;
        while gx < UNI_W {
            c.fill_rect(gx, UNI_TOP_H, 1, UNI_H - UNI_TOP_H - UNI_DOCK_H, grid_col);
            gx += 36;
        }
        let mut gy = UNI_TOP_H;
        while gy < UNI_H - UNI_DOCK_H {
            c.fill_rect(UNI_RAIL_W, gy, UNI_W - UNI_RAIL_W, 1, grid_col);
            gy += 36;
        }

        // Soft ambient top-right accent glow & bottom-left violet glow
        c.fill_rounded_rect(UNI_W - 380, UNI_TOP_H - 60, 420, 220, 110, with_alpha(pal.accent, 14));
        c.fill_rounded_rect(UNI_RAIL_W - 40, UNI_H - 260, 360, 200, 100, with_alpha(pal.accent_secondary, 12));
    }

    let show_inspector = matches!(state.uni_tab, UniversalTab::Graphics | UniversalTab::Tuning);
    let admin_banner_h = if state.admin_banner_reason.is_some() { 48 } else { 0 };
    let main_x = UNI_RAIL_W;
    let main_y = UNI_TOP_H + admin_banner_h;
    let main_w = if show_inspector {
        UNI_W - UNI_RAIL_W - UNI_INSPECT_W
    } else {
        UNI_W - UNI_RAIL_W
    };
    let main_h = UNI_H - main_y - UNI_DOCK_H;

    // 2. Main Scrollable Workspace (drawn BEFORE Top Bar / Admin Banner / Dock so scrolling clips cleanly underneath!)
    match state.uni_tab {
        UniversalTab::Home => draw_home_view(r, state, &pal, main_x, main_y, main_w, main_h),
        UniversalTab::Graphics => {
            draw_settings_view(r, state, &pal, main_x, main_y, main_w, main_h, false)
        }
        UniversalTab::Tuning => {
            draw_settings_view(r, state, &pal, main_x, main_y, main_w, main_h, true)
        }
        UniversalTab::Keybinds => draw_keybinds_view(r, state, &pal, main_x, main_y, main_w, main_h),
        UniversalTab::Settings => {
            draw_settings_tab_view(r, state, &pal, main_x, main_y, main_w, main_h)
        }
    }

    // 3. Right Contextual Inspector (on Graphics & Tuning tabs)
    if show_inspector {
        draw_right_inspector(
            r,
            state,
            &pal,
            UNI_W - UNI_INSPECT_W,
            main_y,
            UNI_INSPECT_W,
            main_h,
        );
    }

    // 3b. Administrator Rights Required Banner (painted above scrolled content, below Top Bar)
    if state.admin_banner_reason.is_some() {
        draw_admin_rights_banner(r, state, &pal, UNI_RAIL_W, UNI_TOP_H, UNI_W - UNI_RAIL_W, admin_banner_h);
    }

    // 4. Slim Left Icon Rail
    draw_left_rail(r, state, &pal);

    // 5. Top Command Bar (painted over scrolled content so top edge clips cleanly)
    draw_top_command_bar(r, state, &pal, draw_search_text);

    // 6. Sticky Bottom Launch Dock (painted over scrolled content so bottom edge clips cleanly)
    draw_sticky_launch_dock(r, state, &pal);

    // 7. Activity Log Drawer (slides up above dock when open)
    if state.drawer_t > 0.01 {
        draw_uni_activity_drawer(r, state, &pal);
    }

    // 8. Direct Launch Popover (above PLAY split button)
    if state.uni_launch_popover {
        draw_launch_popover(r, state, &pal);
    }

    // 9. Confirm Uninstall Modals (Complete Launcher EXE or Active Port)
    if state.confirm_uninstall_launcher_open {
        draw_uni_uninstall_launcher_modal(r, state, &pal);
    } else if state.modal_t > 0.01 {
        draw_uni_uninstall_modal(r, state, &pal);
    }

    // Outer 1px crisp window frame
    {
        let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
        c.stroke_rounded_rect(0, 0, UNI_W, UNI_H, 0, Rgba::new(255, 255, 255, 24));
    }
}

fn draw_admin_rights_banner(
    r: &mut LauncherRenderer,
    state: &mut LauncherState,
    pal: &UniPalette,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) {
    let Some(reason) = state.admin_banner_reason.clone() else {
        return;
    };
    let bx = x + 16;
    let by = y + 6;
    let bw = w - 32;
    let bh = h - 10;
    let btn_dismiss = UiRect::new(bx + bw - 78, by + 5, 68, bh - 10);
    let btn_uac = UiRect::new(btn_dismiss.x - 184, by + 5, 176, bh - 10);
    let hov_uac = state.hover_id == HitId::UniRestartAsAdmin;
    let hov_dis = state.hover_id == HitId::UniDismissAdminBanner;

    {
        let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
        // Solid backdrop behind banner so scrolled content clips cleanly underneath
        c.fill_rect(x, y, w, h, pal.bg_base);
        c.fill_rounded_rect(bx, by, bw, bh, 9, Rgba::new(42, 30, 12, 245));
        c.stroke_rounded_rect(bx, by, bw, bh, 9, pal.warning);
        // Left amber indicator bar
        c.fill_rounded_rect(bx + 1, by + 4, 4, bh - 8, 2, pal.warning);

        // Bright Restart as Admin (UAC) button
        c.fill_rounded_rect(
            btn_uac.x,
            btn_uac.y,
            btn_uac.w,
            btn_uac.h,
            7,
            if hov_uac {
                Rgba::new(255, 204, 72, 255)
            } else {
                pal.warning
            },
        );
        c.stroke_rounded_rect(
            btn_uac.x,
            btn_uac.y,
            btn_uac.w,
            btn_uac.h,
            7,
            Rgba::new(255, 240, 190, 180),
        );

        // Dismiss button
        c.fill_rounded_rect(
            btn_dismiss.x,
            btn_dismiss.y,
            btn_dismiss.w,
            btn_dismiss.h,
            7,
            if hov_dis {
                Rgba::new(255, 255, 255, 26)
            } else {
                Rgba::new(255, 255, 255, 12)
            },
        );
        c.stroke_rounded_rect(
            btn_dismiss.x,
            btn_dismiss.y,
            btn_dismiss.w,
            btn_dismiss.h,
            7,
            pal.border_strong,
        );
    }

    let lang = state.language;
    r.draw_text(
        bx + 14,
        by + 11,
        bx + 210,
        FontRole::UiBold,
        11,
        uni_t(lang, "🛡 Admin Rights Required:"),
        pal.warning,
    );
    r.draw_text_ellipsis(
        bx + 174,
        by + 11,
        btn_uac.x - 12,
        FontRole::UiMed,
        11,
        &reason,
        pal.text_primary,
    );

    let uac_lbl = uni_t(lang, "🛡 Restart as Admin (UAC)");
    let uac_tw = r.measure(FontRole::UiBold, 11, uac_lbl);
    r.draw_text(
        btn_uac.x + ((btn_uac.w - uac_tw) / 2).max(4),
        btn_uac.y + 6,
        btn_uac.x + btn_uac.w - 4,
        FontRole::UiBold,
        11,
        uac_lbl,
        pal.text_on_accent,
    );

    let dis_lbl = uni_t(lang, "Dismiss");
    let dis_tw = r.measure(FontRole::UiBold, 11, dis_lbl);
    r.draw_text(
        btn_dismiss.x + ((btn_dismiss.w - dis_tw) / 2).max(4),
        btn_dismiss.y + 6,
        btn_dismiss.x + btn_dismiss.w - 4,
        FontRole::UiBold,
        11,
        dis_lbl,
        pal.text_primary,
    );

    state.hit_rects.push((btn_uac, HitId::UniRestartAsAdmin));
    state.hit_rects.push((btn_dismiss, HitId::UniDismissAdminBanner));
}

fn is_runtime_installed(state: &LauncherState, rt: RuntimeTarget) -> bool {
    match rt {
        RuntimeTarget::Larp => state.uni_installed[0],
        RuntimeTarget::Vodka => state.uni_installed[1],
        RuntimeTarget::Bogdy => state.uni_installed[2],
        RuntimeTarget::Lmb => state.uni_installed[3],
        RuntimeTarget::TrainerOnly => true,
    }
}

fn draw_top_command_bar(
    r: &mut LauncherRenderer,
    state: &mut LauncherState,
    pal: &UniPalette,
    draw_search_text: bool,
) {
    {
        let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
        c.fill_rect(0, 0, UNI_W, UNI_TOP_H, pal.bg_topbar);
        c.fill_rect(0, UNI_TOP_H - 1, UNI_W, 1, pal.border_subtle);

        // Soft ambient glow behind the real M0 logo
        c.fill_circle_aa(38.0, 27.0, 22.0, with_alpha(pal.accent, 26));
        // Vertical divider
        c.fill_rect(192, 12, 1, 30, pal.border_subtle);
    }

    // Real embedded M0 Logo (56x30)
    r.draw_m0_logo_scaled(10, 12, 56, 30);

    // Brand text (dynamically spaced so M0 UNIVERSAL and v3.0 badge never overlap)
    let brand_lbl = "M0 UNIVERSAL";
    let brand_w = r.measure(FontRole::UiBold, 11, brand_lbl);
    let vpill_x = (70 + brand_w + 1).min(160);
    r.draw_text(70, 12, vpill_x - 2, FontRole::UiBold, 11, brand_lbl, pal.text_primary);
    {
        let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
        c.fill_rounded_rect(vpill_x, 11, 30, 16, 4, pal.accent_soft);
        c.stroke_rounded_rect(vpill_x, 11, 30, 16, 4, with_alpha(pal.accent, 110));
    }
    let lang = state.language;
    r.draw_text(vpill_x + 4, 13, vpill_x + 29, FontRole::MonoBold, 9, "v3.0", pal.accent);
    r.draw_text_ellipsis(
        70,
        29,
        190,
        FontRole::UiReg,
        10,
        uni_t(lang, "Unified Mod Platform"),
        pal.text_muted,
    );

    // High-contrast 5-Build Switcher Bar (Larp | Vodka | Bogdy | LMB | Trainer)
    let sw_x = 198;
    let sw_y = 9;
    let sw_h = 36;
    let pill_w = 64;
    let sw_w = pill_w * 5 + 6;
    {
        let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
        c.fill_rounded_rect(sw_x, sw_y, sw_w, sw_h, 9, pal.bg_surface);
        c.stroke_rounded_rect(sw_x, sw_y, sw_w, sw_h, 9, pal.border_strong);
    }
    for (i, &rt) in RuntimeTarget::ALL.iter().enumerate() {
        let px = sw_x + 3 + (i as i32) * pill_w;
        let py = sw_y + 3;
        let pw = pill_w - 2;
        let ph = sw_h - 6;
        let rc = UiRect::new(px, py, pw, ph);
        let active = state.uni_runtime == rt;
        let hover = state.hover_id == HitId::UniRuntime(rt);
        let installed = is_runtime_installed(state, rt);
        let detected = rt == RuntimeTarget::TrainerOnly || state.uni_paths.get(rt).is_some();
        {
            let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
            if active {
                c.fill_rounded_rect(px, py, pw, ph, 7, pal.accent);
                c.stroke_rounded_rect(px, py, pw, ph, 7, Rgba::new(255, 255, 255, 130));
            } else if hover {
                c.fill_rounded_rect(px, py, pw, ph, 7, Rgba::new(255, 255, 255, 26));
                c.stroke_rounded_rect(px, py, pw, ph, 7, pal.border_strong);
            } else {
                c.fill_rounded_rect(px, py, pw, ph, 7, Rgba::new(255, 255, 255, 8));
                c.stroke_rounded_rect(px, py, pw, ph, 7, Rgba::new(255, 255, 255, 18));
            }
            if !active {
                if installed && rt != RuntimeTarget::TrainerOnly {
                    c.fill_circle_aa((px + pw - 6) as f32, (py + 6) as f32, 2.5, pal.success);
                } else if detected && rt != RuntimeTarget::TrainerOnly {
                    c.fill_circle_aa((px + pw - 6) as f32, (py + 6) as f32, 2.2, pal.warning);
                }
            }
        }
        let col = if active {
            pal.text_on_accent
        } else if hover {
            pal.text_primary
        } else {
            pal.text_secondary
        };
        let lbl = rt.short_label();
        let tw = r.measure(FontRole::UiBold, 11, lbl);
        r.draw_text(
            px + ((pw - tw) / 2).max(3),
            py + 8,
            px + pw - 2,
            FontRole::UiBold,
            11,
            lbl,
            col,
        );
        state.hit_rects.push((rc, HitId::UniRuntime(rt)));
    }

    // Global Setting Search box (matches native EDIT control UNI_SEARCH_*)
    {
        let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
        c.fill_rounded_rect(
            UNI_SEARCH_X - 18,
            UNI_SEARCH_Y - 2,
            UNI_SEARCH_W + 38,
            UNI_SEARCH_H + 4,
            8,
            pal.bg_surface,
        );
        let border = if !state.uni_search.is_empty() {
            pal.accent
        } else {
            pal.border_strong
        };
        c.stroke_rounded_rect(
            UNI_SEARCH_X - 18,
            UNI_SEARCH_Y - 2,
            UNI_SEARCH_W + 38,
            UNI_SEARCH_H + 4,
            8,
            border,
        );
        // Magnifier circle
        c.stroke_rounded_rect(UNI_SEARCH_X - 12, UNI_SEARCH_Y + 6, 9, 9, 4, pal.text_muted);
    }
    if draw_search_text {
        if state.uni_search.is_empty() {
            r.draw_text_ellipsis(
                UNI_SEARCH_X + 2,
                UNI_SEARCH_Y + 6,
                UNI_SEARCH_X + UNI_SEARCH_W,
                FontRole::UiReg,
                11,
                uni_t(lang, "Find a setting, env, or DLL..."),
                pal.text_muted,
            );
        } else {
            r.draw_text_ellipsis(
                UNI_SEARCH_X + 2,
                UNI_SEARCH_Y + 6,
                UNI_SEARCH_X + UNI_SEARCH_W - 6,
                FontRole::UiMed,
                11,
                &state.uni_search,
                pal.text_primary,
            );
        }
    }
    if !state.uni_search.is_empty() {
        let clr_rc = UiRect::new(UNI_SEARCH_X + UNI_SEARCH_W, UNI_SEARCH_Y + 2, 18, 22);
        r.draw_text(clr_rc.x + 5, clr_rc.y + 4, clr_rc.x + 18, FontRole::UiBold, 12, "×", pal.text_secondary);
        state.hit_rects.push((clr_rc, HitId::UniSearchClear));
    }

    // Real Hardware Badge (GPU + VRAM)
    let hw_x = 792;
    let hw_w = 146;
    {
        let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
        c.fill_rounded_rect(hw_x, 12, hw_w, 30, 8, pal.bg_elevated);
        c.stroke_rounded_rect(hw_x, 12, hw_w, 30, 8, pal.border_strong);
        let dot_col = if state.hw.is_amd {
            Rgba::new(255, 90, 31, 255)
        } else if state.hw.is_intel {
            Rgba::new(56, 189, 248, 255)
        } else {
            pal.success
        };
        c.fill_circle_aa((hw_x + 12) as f32, 27.0, 3.5, dot_col);
    }
    let gpu_badge = format!("{} • {}G", state.hw.short_gpu_name(), state.hw.vram_gb_rounded());
    r.draw_text_ellipsis(
        hw_x + 22,
        20,
        hw_x + hw_w - 6,
        FontRole::UiBold,
        11,
        &gpu_badge,
        pal.text_primary,
    );

    // Profile Selector Pill
    let prof_x = 944;
    let prof_w = 80;
    let prof_rc = UiRect::new(prof_x, 12, prof_w, 30);
    let prof_hover = state.hover_id == HitId::UniProfileCycle;
    {
        let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
        c.fill_rounded_rect(
            prof_x,
            12,
            prof_w,
            30,
            8,
            if prof_hover { Rgba::new(38, 46, 66, 255) } else { pal.bg_elevated },
        );
        c.stroke_rounded_rect(prof_x, 12, prof_w, 30, 8, pal.border_strong);
    }
    let prof_lbl = match state.uni_profile_idx % 3 {
        1 => "Competitive",
        2 => "Ultra RT",
        _ => uni_t(lang, "Profile 1"),
    };
    r.draw_text_ellipsis(prof_x + 9, 20, prof_x + prof_w - 15, FontRole::UiMed, 11, prof_lbl, pal.text_primary);
    r.draw_text(prof_x + prof_w - 13, 20, prof_x + prof_w - 4, FontRole::UiBold, 10, "▾", pal.text_muted);
    state.hit_rects.push((prof_rc, HitId::UniProfileCycle));

    // Clean Update Status Pill (Check OTA / v3.1.0 OK / Update!)
    let upd_x = 1030;
    let upd_w = 104;
    let upd_rc = UiRect::new(upd_x, 12, upd_w, 30);
    let upd_hover = state.hover_id == HitId::BtnUpdatePill;
    let (upd_bg, upd_bd, upd_col, upd_txt) = match &state.update_state {
        UpdateState::UpdateAvailable { .. } => (
            Rgba::new(251, 180, 36, 40),
            pal.warning,
            pal.warning,
            uni_t(lang, "Update!").to_owned(),
        ),
        UpdateState::Downloading { .. } => (
            pal.accent_soft,
            pal.accent,
            pal.accent,
            uni_t(lang, "Updating...").to_owned(),
        ),
        UpdateState::Checking => (
            pal.accent_soft,
            with_alpha(pal.accent, 180),
            pal.accent,
            uni_t(lang, "Checking...").to_owned(),
        ),
        UpdateState::UpToDate { .. } | UpdateState::UpdateApplied { .. } => (
            Rgba::new(34, 211, 138, 30),
            with_alpha(pal.success, 165),
            pal.success,
            format!("v{APP_VERSION} OK"),
        ),
        UpdateState::Offline(_) => (
            pal.bg_elevated,
            pal.border_strong,
            pal.text_muted,
            uni_t(lang, "Offline").to_owned(),
        ),
        UpdateState::Idle => (
            if upd_hover { pal.accent_soft } else { pal.bg_elevated },
            if upd_hover { pal.accent } else { pal.border_strong },
            if upd_hover { pal.accent } else { pal.text_primary },
            uni_t(lang, "Check OTA").to_owned(),
        ),
    };
    {
        let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
        c.fill_rounded_rect(upd_x, 12, upd_w, 30, 14, upd_bg);
        c.stroke_rounded_rect(upd_x, 12, upd_w, 30, 14, upd_bd);
        c.fill_circle_aa((upd_x + 12) as f32, 27.0, 2.8, upd_col);
    }
    r.draw_text_ellipsis(upd_x + 20, 20, upd_x + upd_w - 6, FontRole::UiBold, 10, &upd_txt, upd_col);
    state.hit_rects.push((upd_rc, HitId::BtnUpdatePill));

    // Window Minimize & Close buttons
    let min_rc = UiRect::new(UNI_W - 60, 12, 24, 28);
    let cls_rc = UiRect::new(UNI_W - 32, 12, 24, 28);
    {
        let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
        if state.hover_id == HitId::BtnMinimize {
            c.fill_rounded_rect(min_rc.x, min_rc.y, min_rc.w, min_rc.h, 6, Rgba::new(255, 255, 255, 26));
        }
        if state.hover_id == HitId::BtnClose {
            c.fill_rounded_rect(cls_rc.x, cls_rc.y, cls_rc.w, cls_rc.h, 6, pal.danger);
        }
    }
    r.draw_text(min_rc.x + 8, min_rc.y + 5, min_rc.x + 20, FontRole::UiBold, 13, "–", pal.text_primary);
    r.draw_text(
        cls_rc.x + 7,
        cls_rc.y + 5,
        cls_rc.x + 20,
        FontRole::UiBold,
        13,
        "×",
        pal.text_primary,
    );
    state.hit_rects.push((min_rc, HitId::BtnMinimize));
    state.hit_rects.push((cls_rc, HitId::BtnClose));
}

fn draw_left_rail(r: &mut LauncherRenderer, state: &mut LauncherState, pal: &UniPalette) {
    let rail_y = UNI_TOP_H;
    let rail_h = UNI_H - UNI_TOP_H - UNI_DOCK_H;
    {
        let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
        c.fill_rect(0, rail_y, UNI_RAIL_W, rail_h, pal.bg_rail);
        c.fill_rect(UNI_RAIL_W - 1, rail_y, 1, rail_h, pal.border_subtle);
    }

    for (idx, &tab) in UniversalTab::ALL.iter().enumerate() {
        let bx = 8;
        let by = rail_y + 12 + (idx as i32) * 56;
        let bw = UNI_RAIL_W - 16;
        let bh = 48;
        let rc = UiRect::new(bx, by, bw, bh);
        let active = state.uni_tab == tab;
        let hover = state.hover_id == HitId::UniNav(tab);

        let col = if active {
            pal.accent
        } else if hover {
            pal.text_primary
        } else {
            pal.text_secondary
        };

        {
            let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
            if active {
                c.fill_rounded_rect(bx, by, bw, bh, 11, pal.accent_soft);
                c.stroke_rounded_rect(bx, by, bw, bh, 11, with_alpha(pal.accent, 115));
                c.draw_glow_left_bar(0, by + 8, bh - 16, pal.accent);
            } else if hover {
                c.fill_rounded_rect(bx, by, bw, bh, 11, Rgba::new(255, 255, 255, 18));
            }
            let icx = (bx + bw / 2) as f32;
            let icy = (by + 16) as f32;
            match tab {
                UniversalTab::Home => draw_uni_nav_home(&mut c, icx, icy, col),
                UniversalTab::Graphics => draw_uni_nav_graphics(&mut c, icx, icy, col),
                UniversalTab::Tuning => draw_uni_nav_tuning(&mut c, icx, icy, col),
                UniversalTab::Keybinds => draw_uni_nav_keybinds(&mut c, icx, icy, col),
                UniversalTab::Settings => draw_uni_nav_settings(&mut c, icx, icy, col),
            }
        }

        let lbl = uni_t(state.language, tab.short_label());
        let lw = r.measure(FontRole::UiBold, 10, lbl);
        r.draw_text_ellipsis(
            bx + ((bw - lw) / 2).max(2),
            by + 30,
            bx + bw - 1,
            FontRole::UiBold,
            10,
            lbl,
            col,
        );
        state.hit_rects.push((rc, HitId::UniNav(tab)));
    }

    // Bottom Quick Links: Official Discord Clyde, Official Buy Me a Coffee Cup, Language Globe + tag, Terminal
    let foot_y = rail_y + rail_h - 186;
    {
        let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
        c.fill_rect(12, foot_y - 10, UNI_RAIL_W - 24, 1, pal.border_subtle);
    }

    // 1. Official Discord Clyde Logo Tile (dark indigo tile so blurple mark + white eyes pop)
    let dc_rc = UiRect::new(13, foot_y, 42, 36);
    let dc_hov = state.hover_id == HitId::BtnJoinDiscord;
    {
        let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
        let tile_bg = if dc_hov {
            Rgba::new(46, 53, 102, 255)
        } else {
            Rgba::new(32, 36, 66, 255)
        };
        c.fill_rounded_rect(dc_rc.x, dc_rc.y, dc_rc.w, dc_rc.h, 10, tile_bg);
        c.stroke_rounded_rect(
            dc_rc.x,
            dc_rc.y,
            dc_rc.w,
            dc_rc.h,
            10,
            if dc_hov {
                Rgba::new(121, 132, 245, 220)
            } else {
                Rgba::new(88, 101, 242, 145)
            },
        );
    }
    r.draw_discord_logo_scaled(dc_rc.x + 9, dc_rc.y + 6, 24);
    state.hit_rects.push((dc_rc, HitId::BtnJoinDiscord));

    // 2. Official Buy Me a Coffee Logo Tile (dark warm tile so yellow/white/black cup pops)
    let bmac_rc = UiRect::new(13, foot_y + 44, 42, 36);
    let bmac_hov = state.hover_id == HitId::BtnSupportCreator;
    {
        let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
        let tile_bg = if bmac_hov {
            Rgba::new(61, 51, 27, 255)
        } else {
            Rgba::new(42, 36, 22, 255)
        };
        c.fill_rounded_rect(bmac_rc.x, bmac_rc.y, bmac_rc.w, bmac_rc.h, 10, tile_bg);
        c.stroke_rounded_rect(
            bmac_rc.x,
            bmac_rc.y,
            bmac_rc.w,
            bmac_rc.h,
            10,
            if bmac_hov {
                Rgba::new(255, 221, 0, 220)
            } else {
                Rgba::new(245, 184, 46, 145)
            },
        );
    }
    r.draw_bmac_logo_scaled(bmac_rc.x + 8, bmac_rc.y + 5, 26);
    state.hit_rects.push((bmac_rc, HitId::BtnSupportCreator));

    // 3. World Globe + Corner Language Pill Tile (EN / TR / 中)
    let lang_rc = UiRect::new(13, foot_y + 88, 42, 36);
    let lang_hov = state.hover_id == HitId::UniLangCycle;
    let lang_tag = match state.language {
        Language::English => "EN",
        Language::Turkish => "TR",
        Language::Chinese => "中",
    };
    {
        let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
        let tile_bg = if lang_hov {
            Rgba::new(42, 50, 68, 255)
        } else {
            Rgba::new(26, 31, 44, 255)
        };
        let globe_col = if lang_hov { pal.accent } else { pal.text_primary };
        c.fill_rounded_rect(lang_rc.x, lang_rc.y, lang_rc.w, lang_rc.h, 10, tile_bg);
        c.stroke_rounded_rect(
            lang_rc.x,
            lang_rc.y,
            lang_rc.w,
            lang_rc.h,
            10,
            if lang_hov { pal.accent } else { pal.border_strong },
        );
        // Shift globe slightly upper-left so bottom-right corner language badge sits cleanly with zero overlap
        draw_uni_logo_globe(
            &mut c,
            (lang_rc.x + 17) as f32,
            (lang_rc.y + 15) as f32,
            globe_col,
        );
        // Crisp corner language pill in bottom-right of tile
        let pill_w = if state.language == Language::Chinese { 16 } else { 20 };
        let px = lang_rc.x + lang_rc.w - pill_w + 3;
        let py = lang_rc.y + lang_rc.h - 13;
        c.fill_rounded_rect(px, py, pill_w, 13, 4, pal.bg_rail);
        c.stroke_rounded_rect(px, py, pill_w, 13, 4, if lang_hov { pal.accent } else { pal.border_strong });
    }
    {
        let pill_w = if state.language == Language::Chinese { 16 } else { 20 };
        let px = lang_rc.x + lang_rc.w - pill_w + 3;
        let py = lang_rc.y + lang_rc.h - 13;
        let tw = r.measure(FontRole::MonoBold, 8, lang_tag);
        r.draw_text(
            px + ((pill_w - tw) / 2).max(1),
            py + 2,
            px + pill_w - 1,
            FontRole::MonoBold,
            8,
            lang_tag,
            if lang_hov { pal.accent } else { pal.text_primary },
        );
    }
    state.hit_rects.push((lang_rc, HitId::UniLangCycle));

    // 4. Terminal Console Window + Non-Overlapping Count Badge Tile
    let log_rc = UiRect::new(13, foot_y + 132, 42, 36);
    let log_hov = state.hover_id == HitId::BtnActivityLog;
    let log_cnt_str = if state.logs.is_empty() {
        None
    } else {
        Some(state.logs.len().min(99).to_string())
    };
    {
        let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
        let tile_bg = if state.log_drawer_open {
            pal.accent_soft
        } else if log_hov {
            Rgba::new(42, 50, 68, 255)
        } else {
            Rgba::new(26, 31, 44, 255)
        };
        let term_col = if state.log_drawer_open || log_hov {
            pal.accent
        } else {
            pal.text_secondary
        };
        c.fill_rounded_rect(log_rc.x, log_rc.y, log_rc.w, log_rc.h, 10, tile_bg);
        c.stroke_rounded_rect(
            log_rc.x,
            log_rc.y,
            log_rc.w,
            log_rc.h,
            10,
            if state.log_drawer_open || log_hov {
                pal.accent
            } else {
                pal.border_strong
            },
        );
        // Shift terminal slightly lower-left when count badge is visible so zero overlap occurs
        let t_off_x = if log_cnt_str.is_some() { -2.0 } else { 0.0 };
        let t_off_y = if log_cnt_str.is_some() { 2.0 } else { 0.0 };
        draw_uni_logo_terminal(
            &mut c,
            (log_rc.x + log_rc.w / 2) as f32 + t_off_x,
            (log_rc.y + log_rc.h / 2) as f32 + t_off_y,
            term_col,
        );
        if let Some(ref cnt) = log_cnt_str {
            let bw = if cnt.len() >= 2 { 20 } else { 15 };
            let bx = log_rc.x + log_rc.w - bw + 5;
            let by = log_rc.y - 5;
            c.fill_rounded_rect(bx - 1, by - 1, bw + 2, 16, 8, pal.bg_rail);
            c.fill_rounded_rect(bx, by, bw, 14, 7, pal.accent);
        }
    }
    if let Some(ref cnt) = log_cnt_str {
        let bw = if cnt.len() >= 2 { 20 } else { 15 };
        let bx = log_rc.x + log_rc.w - bw + 5;
        let by = log_rc.y - 5;
        let tw = r.measure(FontRole::MonoBold, 9, cnt);
        r.draw_text(
            bx + ((bw - tw) / 2).max(1),
            by + 2,
            bx + bw - 1,
            FontRole::MonoBold,
            9,
            cnt,
            pal.text_on_accent,
        );
    }
    state.hit_rects.push((log_rc, HitId::BtnActivityLog));
}

fn draw_top5_preset_bar(
    r: &mut LauncherRenderer,
    state: &mut LauncherState,
    pal: &UniPalette,
    x: i32,
    y: i32,
    w: i32,
) {
    let gap = 10;
    let card_w = (w - gap * 4 - 8) / 5;
    let card_h = 52;
    let skew = 8;

    for (i, &preset) in Top5Preset::ALL.iter().enumerate() {
        let px = x + (i as i32) * (card_w + gap);
        let rc = UiRect::new(px, y, card_w + skew, card_h);
        let active = state.uni_preset == preset;
        let hover = state.hover_id == HitId::UniPreset(preset);

        {
            let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
            let bg = if active {
                pal.accent
            } else if hover {
                Rgba::new(28, 34, 51, 255)
            } else {
                pal.bg_surface
            };
            let bd = if active {
                pal.accent
            } else if hover {
                pal.border_strong
            } else {
                pal.border_subtle
            };
            fill_slanted_pill(&mut c, px, y, card_w, card_h, skew, bg);
            stroke_slanted_pill(&mut c, px, y, card_w, card_h, skew, bd);
            if preset == Top5Preset::Balanced && !active {
                c.fill_circle_aa((px + card_w - 6) as f32, (y + 12) as f32, 3.0, pal.accent);
            }
        }

        let title_col = if active { pal.text_on_accent } else { pal.text_primary };
        let sub_col = if active {
            Rgba::new(6, 7, 10, 195)
        } else {
            pal.text_muted
        };
        r.draw_text_ellipsis(
            px + 14,
            y + 9,
            px + card_w - 6,
            FontRole::UiBold,
            13,
            uni_t(state.language, preset.name()),
            title_col,
        );
        r.draw_text_ellipsis(
            px + 12,
            y + 30,
            px + card_w - 4,
            FontRole::UiReg,
            10,
            uni_t(state.language, preset.subtitle()),
            sub_col,
        );
        state.hit_rects.push((rc, HitId::UniPreset(preset)));
    }
}

fn draw_home_view(
    r: &mut LauncherRenderer,
    state: &mut LauncherState,
    pal: &UniPalette,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) {
    let pad = 22;
    let cx = x + pad;
    let cw = w - pad * 2;
    let mut cy = y + 16 - state.uni_scroll_y;
    let lang = state.language;
    let est = universal_ops::estimate_vram_and_fps(&state.uni_cfg, &state.hw, state.uni_runtime);
    let installed_count = state.uni_installed.iter().filter(|&&b| b).count();
    let active_rt = state.uni_runtime;

    // Subtle real M0 logo watermark in the upper-right hero corner
    r.draw_m0_logo_watermark(cx + cw - 140, cy - 2, 0.14);

    // Hero Header Pill
    {
        let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
        c.fill_rounded_rect(cx, cy, 248, 22, 11, pal.accent_soft);
        c.stroke_rounded_rect(cx, cy, 248, 22, 11, with_alpha(pal.accent, 115));
        c.fill_circle_aa((cx + 12) as f32, (cy + 11) as f32, 3.0, pal.accent);
    }
    let arch_tag = format!(
        "{} • {} ({}G)",
        uni_t(lang, "SYSTEM READY"),
        if state.hw.is_amd {
            "RADEON"
        } else if state.hw.is_intel {
            "INTEL ARC"
        } else {
            "NVIDIA RTX"
        },
        state.hw.vram_gb_rounded()
    );
    r.draw_text_ellipsis(cx + 22, cy + 4, cx + 242, FontRole::MonoBold, 10, &arch_tag, pal.accent);

    // Top-right prominent actions: "Fine-Tune Graphics" + "⚡ Fix & Install All Runtimes"
    let btn_fix = UiRect::new(cx + cw - 242, cy + 10, 242, 34);
    let btn_gfx = UiRect::new(btn_fix.x - 156, cy + 10, 146, 34);
    let hov_gfx = state.hover_id == HitId::UniNav(UniversalTab::Graphics);
    let hov_fix = state.hover_id == HitId::UniOneClickFixAll;
    {
        let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
        c.fill_rounded_rect(
            btn_gfx.x,
            btn_gfx.y,
            btn_gfx.w,
            btn_gfx.h,
            9,
            if hov_gfx { Rgba::new(38, 46, 66, 255) } else { pal.bg_elevated },
        );
        c.stroke_rounded_rect(
            btn_gfx.x,
            btn_gfx.y,
            btn_gfx.w,
            btn_gfx.h,
            9,
            if hov_gfx { pal.accent } else { pal.border_strong },
        );
        c.fill_rounded_rect(
            btn_fix.x,
            btn_fix.y,
            btn_fix.w,
            btn_fix.h,
            9,
            if hov_fix {
                pal.accent
            } else {
                with_alpha(pal.accent, 238)
            },
        );
        c.stroke_rounded_rect(
            btn_fix.x,
            btn_fix.y,
            btn_fix.w,
            btn_fix.h,
            9,
            Rgba::new(255, 255, 255, 135),
        );
    }
    let gfx_lbl = uni_t(lang, "◈ Fine-Tune Graphics");
    let gfx_tw = r.measure(FontRole::UiBold, 11, gfx_lbl);
    r.draw_text_ellipsis(
        btn_gfx.x + ((btn_gfx.w - gfx_tw) / 2).max(4),
        btn_gfx.y + 10,
        btn_gfx.x + btn_gfx.w - 4,
        FontRole::UiBold,
        11,
        gfx_lbl,
        pal.text_primary,
    );
    let fix_lbl = uni_t(lang, "⚡ Fix & Install All Runtimes");
    let fix_tw = r.measure(FontRole::UiBold, 11, fix_lbl);
    r.draw_text_ellipsis(
        btn_fix.x + ((btn_fix.w - fix_tw) / 2).max(4),
        btn_fix.y + 10,
        btn_fix.x + btn_fix.w - 4,
        FontRole::UiBold,
        11,
        fix_lbl,
        pal.text_on_accent,
    );
    state.hit_rects.push((btn_gfx, HitId::UniNav(UniversalTab::Graphics)));
    state.hit_rects.push((btn_fix, HitId::UniOneClickFixAll));

    cy += 26;
    let hero_title = format!("{} {}", active_rt.full_label(state.hw.is_amd), uni_t(lang, "Command Center"));
    r.draw_text_ellipsis(
        cx,
        cy,
        btn_gfx.x - 14,
        FontRole::Title,
        22,
        &hero_title,
        pal.text_primary,
    );
    cy += 27;
    r.draw_text_ellipsis(
        cx,
        cy,
        btn_gfx.x - 14,
        FontRole::UiReg,
        12,
        uni_t(lang, "Switch builds in the top bar — install, repair, pick a preset, or launch directly with one click."),
        pal.text_secondary,
    );
    cy += 24;

    // 4-Card Real Hardware Telemetry Strip
    let card_gap = 12;
    let card_w = (cw - card_gap * 3) / 4;
    let card_h = 70;
    let cards = [
        (
            uni_t(lang, "GPU PIPELINE"),
            if state.hw.is_amd {
                "AMD FSR 4"
            } else if state.hw.is_intel {
                "XeSS"
            } else {
                "DLSS 5"
            },
            format!("{} • {}GB", state.hw.short_gpu_name(), state.hw.vram_gb_rounded()),
            format!("Est. VRAM: {:.1}–{:.1} GB", est.vram_low_gb, est.vram_high_gb),
            pal.accent,
        ),
        (
            uni_t(lang, "CPU & MEMORY"),
            if state.uni_cfg.cores_mode == m0_mod_menu::config::CoresMode::Ccd {
                "Ryzen CCD"
            } else {
                "Multi-Core"
            },
            format!("{} Threads • {}GB RAM", state.hw.logical_cpus, state.hw.total_ram_gb_rounded()),
            format!("Core Mode: {}", state.uni_cfg.cores_mode.name()),
            pal.accent_secondary,
        ),
        (
            uni_t(lang, "DISPLAY"),
            if state.hw.display_hz >= 144 { "High-Hz" } else { "VRR" },
            format!("{}×{} @ {}Hz", state.hw.display_w, state.hw.display_h, state.hw.display_hz),
            if state.uni_cfg.fps_cap > 0 {
                format!(
                    "FPS Cap: {} • {}",
                    state.uni_cfg.fps_cap,
                    if state.uni_cfg.hdr_enabled { "HDR10" } else { "SDR" }
                )
            } else {
                format!(
                    "Uncapped • {}",
                    if state.uni_cfg.hdr_enabled { "HDR10 Auto" } else { "SDR / VRR" }
                )
            },
            Rgba::new(56, 189, 248, 255),
        ),
        (
            uni_t(lang, "BUILD STATUS"),
            if installed_count > 0 { uni_t(lang, "INSTALLED") } else { uni_t(lang, "READY") },
            format!("{installed_count} / 4 Builds"),
            format!("{} Port(s) Auto-Detected", state.uni_paths.detected_count()),
            pal.success,
        ),
    ];

    for (i, (kicker, pill, main_val, sub_val, col)) in cards.iter().enumerate() {
        let kx = cx + (i as i32) * (card_w + card_gap);
        {
            let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
            c.fill_rounded_rect(kx, cy, card_w, card_h, 12, pal.bg_surface);
            c.stroke_rounded_rect(
                kx,
                cy,
                card_w,
                card_h,
                12,
                if i == 3 && installed_count > 0 {
                    with_alpha(pal.success, 120)
                } else {
                    pal.border_subtle
                },
            );
            c.fill_rounded_rect(kx + card_w - 72, cy + 7, 62, 17, 5, Rgba::new(255, 255, 255, 18));
        }
        r.draw_text(kx + 12, cy + 9, kx + card_w - 76, FontRole::UiBold, 10, kicker, *col);
        r.draw_text_ellipsis(
            kx + card_w - 68,
            cy + 9,
            kx + card_w - 12,
            FontRole::MonoBold,
            9,
            pill,
            pal.text_primary,
        );
        r.draw_text_ellipsis(kx + 12, cy + 29, kx + card_w - 10, FontRole::UiBold, 13, main_val, pal.text_primary);
        r.draw_text_ellipsis(kx + 12, cy + 48, kx + card_w - 10, FontRole::MonoReg, 10, sub_val, pal.text_secondary);
    }
    cy += card_h + 14;

    // Dedicated Active Build Control Bar (no duplicate 5-build grid; uninstall lives in Settings tab)
    if active_rt == RuntimeTarget::TrainerOnly {
        // Embed Live Trainer-Only Process Scanner & Injector right here on Home!
        let inj_h = 192;
        {
            let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
            c.fill_rounded_rect(cx, cy, cw, inj_h, 14, pal.bg_surface);
            c.stroke_rounded_rect(cx, cy, cw, inj_h, 14, with_alpha(pal.accent, 145));
        }
        r.draw_text(
            cx + 16,
            cy + 12,
            cx + 470,
            FontRole::UiBold,
            13,
            "Live Trainer-Only Process Scanner & Injector (F4)",
            pal.text_primary,
        );

        let scan_rc = UiRect::new(cx + cw - 404, cy + 8, 86, 28);
        let dll_rc = UiRect::new(cx + cw - 310, cy + 8, 102, 28);
        let exp_rc = UiRect::new(cx + cw - 200, cy + 8, 96, 28);
        let inj_rc = UiRect::new(cx + cw - 96, cy + 8, 82, 28);
        for (rc, hit, lbl, is_accent) in [
            (scan_rc, HitId::BtnScanProcesses, "↻ Scan", false),
            (dll_rc, HitId::BtnBrowseCustomDll, "+ Custom DLL", false),
            (exp_rc, HitId::BtnExportStandalone, "Export DLL", false),
            (inj_rc, HitId::BtnInjectNow, "Inject", true),
        ] {
            let hov = state.hover_id == hit;
            {
                let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
                c.fill_rounded_rect(
                    rc.x,
                    rc.y,
                    rc.w,
                    rc.h,
                    7,
                    if is_accent {
                        pal.accent
                    } else if hov {
                        Rgba::new(40, 48, 68, 255)
                    } else {
                        pal.bg_elevated
                    },
                );
                c.stroke_rounded_rect(
                    rc.x,
                    rc.y,
                    rc.w,
                    rc.h,
                    7,
                    if is_accent { pal.accent } else { pal.border_strong },
                );
            }
            let tw = r.measure(FontRole::UiBold, 11, lbl);
            r.draw_text(
                rc.x + ((rc.w - tw) / 2).max(4),
                rc.y + 7,
                rc.x + rc.w - 4,
                FontRole::UiBold,
                11,
                lbl,
                if is_accent { pal.text_on_accent } else { pal.text_primary },
            );
            state.hit_rects.push((rc, hit));
        }

        let proc_hits = [HitId::ProcRow0, HitId::ProcRow1, HitId::ProcRow2];
        if state.standalone_procs.is_empty() {
            {
                let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
                c.fill_rounded_rect(cx + 14, cy + 44, cw - 28, 98, 9, pal.bg_well);
                c.stroke_rounded_rect(cx + 14, cy + 44, cw - 28, 98, 9, pal.border_subtle);
            }
            r.draw_text(
                cx + 28,
                cy + 74,
                cx + cw - 28,
                FontRole::UiBold,
                12,
                "No running GTA VI port detected yet.",
                pal.text_primary,
            );
            r.draw_text_ellipsis(
                cx + 28,
                cy + 96,
                cx + cw - 28,
                FontRole::UiReg,
                11,
                "Launch Larp, VODKA, Victory, Darner, Foxhunter, Clancy, or game_scarlett_master.exe and click Scan.",
                pal.text_secondary,
            );
        } else {
            for (i, proc) in state.standalone_procs.iter().take(3).enumerate() {
                let py = cy + 44 + (i as i32) * 34;
                let prc = UiRect::new(cx + 14, py, cw - 28, 28);
                let sel = state.selected_pid == Some(proc.pid);
                {
                    let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
                    c.fill_rounded_rect(prc.x, prc.y, prc.w, prc.h, 7, if sel { pal.accent_soft } else { pal.bg_well });
                    c.stroke_rounded_rect(prc.x, prc.y, prc.w, prc.h, 7, if sel { pal.accent } else { pal.border_subtle });
                }
                let line = format!("{}  [PID {}]  •  {}", proc.exe_name, proc.pid, proc.port_tag);
                r.draw_text_ellipsis(prc.x + 12, prc.y + 7, prc.x + prc.w - 110, FontRole::MonoBold, 11, &line, pal.text_primary);
                r.draw_text_right(
                    prc.x + prc.w - 12,
                    prc.y + 7,
                    prc.x + prc.w - 105,
                    FontRole::MonoBold,
                    10,
                    if proc.already_injected { "INJECTED" } else { "READY" },
                    if proc.already_injected { pal.success } else { pal.accent },
                );
                state.hit_rects.push((prc, proc_hits[i]));
            }
        }

        // Auto-Inject toggle & Custom DLL info at bottom of injector bar
        let auto_rc = UiRect::new(cx + 16, cy + inj_h - 32, 265, 24);
        {
            let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
            c.fill_rounded_rect(
                auto_rc.x,
                auto_rc.y,
                auto_rc.w,
                auto_rc.h,
                6,
                if state.auto_inject_standalone {
                    Rgba::new(34, 211, 138, 28)
                } else {
                    Rgba::new(255, 255, 255, 12)
                },
            );
            c.stroke_rounded_rect(
                auto_rc.x,
                auto_rc.y,
                auto_rc.w,
                auto_rc.h,
                6,
                if state.auto_inject_standalone {
                    with_alpha(pal.success, 140)
                } else {
                    pal.border_subtle
                },
            );
        }
        r.draw_text(
            auto_rc.x + 10,
            auto_rc.y + 5,
            auto_rc.x + auto_rc.w - 6,
            FontRole::UiBold,
            11,
            if state.auto_inject_standalone {
                "● Auto-Inject on Game Launch: ON"
            } else {
                "○ Auto-Inject on Game Launch: OFF"
            },
            if state.auto_inject_standalone { pal.success } else { pal.text_secondary },
        );
        state.hit_rects.push((auto_rc, HitId::ToggleAutoInject));

        if let Some(ref custom) = state.custom_dll_path {
            let lbl = format!("Custom DLL: {}", custom.display());
            r.draw_text_ellipsis(cx + 294, cy + inj_h - 26, cx + cw - 86, FontRole::MonoReg, 10, &lbl, pal.warning);
            let clr_dll = UiRect::new(cx + cw - 76, cy + inj_h - 32, 62, 24);
            {
                let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
                c.fill_rounded_rect(clr_dll.x, clr_dll.y, clr_dll.w, clr_dll.h, 6, pal.bg_elevated);
                c.stroke_rounded_rect(clr_dll.x, clr_dll.y, clr_dll.w, clr_dll.h, 6, pal.border_strong);
            }
            r.draw_text(clr_dll.x + 14, clr_dll.y + 5, clr_dll.x + clr_dll.w - 4, FontRole::UiBold, 10, uni_t(lang, "Clear"), pal.text_primary);
            state.hit_rects.push((clr_dll, HitId::BtnClearCustomDll));
        }

        cy += inj_h + 14;
    } else {
        // Active Build Control Bar: Path, Browse Folder, Install/Reinstall, Safe Launch
        let show_bogdy_amd_warn =
            active_rt == RuntimeTarget::Bogdy && state.hw.is_nvidia && state.bogdy_amd_only_engine;
        let bar_h = if show_bogdy_amd_warn { 126 } else { 92 };
        let is_installed = is_runtime_installed(state, active_rt);
        let rt_name = active_rt.short_label();
        let bogdy_ver = if state.bogdy_version.is_empty() {
            "v3.1.1"
        } else {
            state.bogdy_version.as_str()
        };
        let path_str = state
            .uni_paths
            .get(active_rt)
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|| format!("No {rt_name} folder selected — click Browse Folder to locate it."));

        {
            let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
            c.fill_rounded_rect(cx, cy, cw, bar_h, 14, pal.bg_surface);
            c.stroke_rounded_rect(
                cx,
                cy,
                cw,
                bar_h,
                14,
                if show_bogdy_amd_warn {
                    pal.warning
                } else {
                    with_alpha(pal.accent, 145)
                },
            );
        }

        let hdr = if active_rt == RuntimeTarget::Bogdy {
            format!(
                "Active Build Control • {} {}  ({})",
                active_rt.full_label(state.hw.is_amd),
                bogdy_ver,
                active_rt.dock_chip(state.hw.is_amd)
            )
        } else {
            format!(
                "Active Build Control • {}  ({})",
                active_rt.full_label(state.hw.is_amd),
                active_rt.dock_chip(state.hw.is_amd)
            )
        };
        let show_gh_badge = active_rt == RuntimeTarget::Larp && state.gh_detected;
        let show_bogdy_ver_badge = active_rt == RuntimeTarget::Bogdy;
        let hdr_max_x = if show_gh_badge {
            cx + cw - 292
        } else if show_bogdy_ver_badge {
            cx + cw - 262
        } else {
            cx + cw - 170
        };
        r.draw_text_ellipsis(cx + 16, cy + 11, hdr_max_x, FontRole::UiBold, 13, &hdr, pal.text_primary);
        if show_gh_badge {
            let hdr_w = r.measure(FontRole::UiBold, 13, &hdr).min((hdr_max_x - (cx + 16)).max(0));
            let gh_x = cx + 16 + hdr_w + 10;
            let gh_w = 98;
            {
                let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
                c.fill_rounded_rect(gh_x, cy + 9, gh_w, 20, 6, Rgba::new(251, 180, 36, 44));
                c.stroke_rounded_rect(gh_x, cy + 9, gh_w, 20, 6, pal.warning);
            }
            let gh_lbl = "GOLDEN HOUR";
            let gh_tw = r.measure(FontRole::MonoBold, 9, gh_lbl);
            r.draw_text(
                gh_x + ((gh_w - gh_tw) / 2).max(4),
                cy + 13,
                gh_x + gh_w - 3,
                FontRole::MonoBold,
                9,
                gh_lbl,
                pal.warning,
            );
        } else if show_bogdy_ver_badge {
            let hdr_w = r.measure(FontRole::UiBold, 13, &hdr).min((hdr_max_x - (cx + 16)).max(0));
            let bv_x = cx + 16 + hdr_w + 10;
            let bv_lbl = if state.bogdy_amd_only_engine {
                format!("{bogdy_ver} AMD")
            } else {
                bogdy_ver.to_owned()
            };
            let bv_w = (r.measure(FontRole::MonoBold, 9, &bv_lbl) + 16).clamp(56, 108);
            let (bv_bg, bv_bd, bv_fg) = if show_bogdy_amd_warn {
                (Rgba::new(251, 180, 36, 44), pal.warning, pal.warning)
            } else {
                (pal.accent_soft, with_alpha(pal.accent, 140), pal.accent)
            };
            {
                let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
                c.fill_rounded_rect(bv_x, cy + 9, bv_w, 20, 6, bv_bg);
                c.stroke_rounded_rect(bv_x, cy + 9, bv_w, 20, 6, bv_bd);
            }
            let bv_tw = r.measure(FontRole::MonoBold, 9, &bv_lbl);
            r.draw_text(
                bv_x + ((bv_w - bv_tw) / 2).max(4),
                cy + 13,
                bv_x + bv_w - 3,
                FontRole::MonoBold,
                9,
                &bv_lbl,
                bv_fg,
            );
        }

        let badge_txt = if is_installed {
            uni_t(lang, "● M0 INSTALLED")
        } else if state.uni_paths.get(active_rt).is_some() {
            uni_t(lang, "○ READY TO INSTALL")
        } else {
            uni_t(lang, "○ FOLDER NOT SET")
        };
        let badge_col = if is_installed {
            pal.success
        } else if state.uni_paths.get(active_rt).is_some() {
            pal.warning
        } else {
            pal.text_muted
        };
        r.draw_text_right(cx + cw - 16, cy + 12, cx + cw - 170, FontRole::MonoBold, 10, badge_txt, badge_col);

        // Folder path well + 3 clean action buttons (Browse Folder, Install/Reinstall, Safe Launch)
        let btn_safe = UiRect::new(cx + cw - 124, cy + 42, 110, 34);
        let btn_inst = UiRect::new(btn_safe.x - 144, cy + 42, 136, 34);
        let btn_browse = UiRect::new(btn_inst.x - 122, cy + 42, 114, 34);
        let path_w = (btn_browse.x - (cx + 16) - 10).max(160);

        {
            let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
            c.fill_rounded_rect(cx + 16, cy + 42, path_w, 34, 8, pal.bg_well);
            c.stroke_rounded_rect(cx + 16, cy + 42, path_w, 34, 8, pal.border_strong);

            let hov_b = state.hover_id == HitId::UniBrowseRuntime(active_rt);
            c.fill_rounded_rect(
                btn_browse.x,
                btn_browse.y,
                btn_browse.w,
                btn_browse.h,
                8,
                if hov_b { Rgba::new(40, 48, 68, 255) } else { pal.bg_elevated },
            );
            c.stroke_rounded_rect(btn_browse.x, btn_browse.y, btn_browse.w, btn_browse.h, 8, pal.border_strong);

            let hov_i = state.hover_id == HitId::UniInstallRuntime(active_rt);
            c.fill_rounded_rect(
                btn_inst.x,
                btn_inst.y,
                btn_inst.w,
                btn_inst.h,
                8,
                if hov_i { pal.accent } else { with_alpha(pal.accent, 235) },
            );
            c.stroke_rounded_rect(btn_inst.x, btn_inst.y, btn_inst.w, btn_inst.h, 8, Rgba::new(255, 255, 255, 110));

            let hov_s = state.hover_id == HitId::BtnSafeLaunch;
            c.fill_rounded_rect(
                btn_safe.x,
                btn_safe.y,
                btn_safe.w,
                btn_safe.h,
                8,
                if hov_s { Rgba::new(40, 48, 68, 255) } else { pal.bg_elevated },
            );
            c.stroke_rounded_rect(btn_safe.x, btn_safe.y, btn_safe.w, btn_safe.h, 8, pal.border_strong);
        }

        r.draw_text_ellipsis(
            cx + 26,
            cy + 52,
            cx + 16 + path_w - 10,
            FontRole::MonoReg,
            11,
            &path_str,
            if state.uni_paths.get(active_rt).is_some() {
                pal.text_primary
            } else {
                pal.text_muted
            },
        );

        let browse_lbl = uni_t(lang, "Browse Folder");
        let bw_m = r.measure(FontRole::UiBold, 11, browse_lbl);
        r.draw_text_ellipsis(
            btn_browse.x + ((btn_browse.w - bw_m) / 2).max(4),
            btn_browse.y + 10,
            btn_browse.x + btn_browse.w - 4,
            FontRole::UiBold,
            11,
            browse_lbl,
            pal.text_primary,
        );

        let inst_lbl = if is_installed {
            format!("{} {rt_name}", uni_t(lang, "INSTALL"))
        } else {
            format!("{} {rt_name}", uni_t(lang, "INSTALL"))
        };
        let iw_m = r.measure(FontRole::UiBold, 11, &inst_lbl);
        r.draw_text_ellipsis(
            btn_inst.x + ((btn_inst.w - iw_m) / 2).max(4),
            btn_inst.y + 10,
            btn_inst.x + btn_inst.w - 4,
            FontRole::UiBold,
            11,
            &inst_lbl,
            pal.text_on_accent,
        );

        let safe_lbl = uni_t(lang, "Safe Launch");
        let sw_m = r.measure(FontRole::UiBold, 11, safe_lbl);
        r.draw_text_ellipsis(
            btn_safe.x + ((btn_safe.w - sw_m) / 2).max(4),
            btn_safe.y + 10,
            btn_safe.x + btn_safe.w - 4,
            FontRole::UiBold,
            11,
            safe_lbl,
            pal.text_secondary,
        );

        state.hit_rects.push((btn_browse, HitId::UniBrowseRuntime(active_rt)));
        state.hit_rects.push((btn_inst, HitId::UniInstallRuntime(active_rt)));
        state.hit_rects.push((btn_safe, HitId::BtnSafeLaunch));

        if show_bogdy_amd_warn {
            let warn_y = cy + 84;
            let warn_h = 30;
            let warn_msg = format!(
                "Bogdy {bogdy_ver} is AMD-only — use VODKA/Larp on NVIDIA (or VIctory Suspect for NVIDIA GPUs)"
            );
            {
                let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
                c.fill_rounded_rect(cx + 16, warn_y, cw - 32, warn_h, 7, Rgba::new(48, 34, 14, 240));
                c.stroke_rounded_rect(cx + 16, warn_y, cw - 32, warn_h, 7, pal.warning);
                c.fill_rounded_rect(cx + 17, warn_y + 4, 3, warn_h - 8, 2, pal.warning);
            }
            r.draw_text_ellipsis(
                cx + 28,
                warn_y + 8,
                cx + cw - 24,
                FontRole::UiBold,
                11,
                &warn_msg,
                pal.warning,
            );
        }

        cy += bar_h + 14;
    }

    // Top 5 Performance Presets Card
    let preset_card_h = 104;
    {
        let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
        c.fill_rounded_rect(cx, cy, cw, preset_card_h, 14, pal.bg_surface);
        c.stroke_rounded_rect(cx, cy, cw, preset_card_h, 14, pal.border_subtle);
    }
    r.draw_text_ellipsis(cx + 16, cy + 12, cx + 220, FontRole::UiBold, 13, uni_t(lang, "Top 5 Performance Presets"), pal.text_primary);
    let open_gfx_rc = UiRect::new(cx + cw - 190, cy + 10, 176, 22);
    let sub_max_x = if state.uni_can_undo_preset {
        let undo_rc = UiRect::new(open_gfx_rc.x - 118, cy + 8, 108, 24);
        let undo_hov = state.hover_id == HitId::UniUndoPreset;
        {
            let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
            c.fill_rounded_rect(
                undo_rc.x,
                undo_rc.y,
                undo_rc.w,
                undo_rc.h,
                7,
                if undo_hov {
                    Rgba::new(251, 180, 36, 52)
                } else {
                    Rgba::new(251, 180, 36, 26)
                },
            );
            c.stroke_rounded_rect(undo_rc.x, undo_rc.y, undo_rc.w, undo_rc.h, 7, pal.warning);
        }
        let ulbl = uni_t(lang, "↺ Undo Preset");
        let utw = r.measure(FontRole::UiBold, 10, ulbl);
        r.draw_text_ellipsis(
            undo_rc.x + ((undo_rc.w - utw) / 2).max(4),
            undo_rc.y + 6,
            undo_rc.x + undo_rc.w - 4,
            FontRole::UiBold,
            10,
            ulbl,
            pal.warning,
        );
        state.hit_rects.push((undo_rc, HitId::UniUndoPreset));
        undo_rc.x - 10
    } else {
        open_gfx_rc.x - 10
    };
    r.draw_text_ellipsis(
        cx + 224,
        cy + 14,
        sub_max_x,
        FontRole::UiReg,
        11,
        uni_t(lang, "Instant one-click graphics presets tuned for your active build & GPU"),
        pal.text_secondary,
    );
    r.draw_text_right(cx + cw - 16, cy + 13, open_gfx_rc.x, FontRole::UiBold, 11, uni_t(lang, "Open Graphics Manager →"), pal.accent);
    state.hit_rects.push((open_gfx_rc, HitId::UniNav(UniversalTab::Graphics)));
    draw_top5_preset_bar(r, state, pal, cx + 14, cy + 40, cw - 28);
    cy += preset_card_h + 14;

    // Port-Specific Runtimes & Tools Panel (strictly tailored to active_rt + GPU vendor — NO Bogdy labels on Larp/Vodka/LMB!)
    // Tuple: (title, badge, hit_id, status_tone: 0=accent, 1=success, 2=warning)
    let mut action_items: Vec<(String, String, HitId, u8)> = Vec::new();
    match active_rt {
        RuntimeTarget::Larp => {
            if state.hw.is_amd {
                action_items.push((
                    "AMD FSR 4.1.2 + FSR-FG 4.0.2".into(),
                    if state.fsr_latest_ready { "INSTALLED" } else { "1-CLICK INSTALL" }.into(),
                    HitId::BtnInstallFsr,
                    u8::from(state.fsr_latest_ready),
                ));
                action_items.push((
                    "AMDNR 0.3.5.8 / AMDLSS5 Coexistence".into(),
                    if state.amdnr_launcher_ready { "READY" } else { "INSTALL" }.into(),
                    HitId::BtnInstallAmdnr,
                    u8::from(state.amdnr_launcher_ready),
                ));
            } else if state.hw.is_nvidia {
                action_items.push((
                    "NeuralScreen v2.7.1 (DLSS 5)".into(),
                    if state.dlss5_ready { "VERIFIED" } else { "1-CLICK INSTALL" }.into(),
                    HitId::BtnDlss5,
                    u8::from(state.dlss5_ready),
                ));
            }
            if state.gh_detected {
                action_items.push((
                    uni_t(lang, "VISE 0.9.8 Trainer (F4/Insert Guard)").into(),
                    uni_t(
                        lang,
                        if state.gh_vise_enabled {
                            "CLASH (DISABLE)"
                        } else {
                            "OFF (M0 F4 SAFE)"
                        },
                    )
                    .into(),
                    HitId::UniToggleGhViseGuard,
                    if state.gh_vise_enabled { 2 } else { 1 },
                ));
            }
            action_items.push((
                uni_t(lang, "Auto-Repair Larp INI & Launch Script").into(),
                uni_t(lang, "REPAIR INI").into(),
                HitId::UniRepairLarpIni,
                u8::from(state.uni_installed[0]),
            ));
            action_items.push((
                uni_t(lang, "Safe Launch Recovery (No FG/RT)").into(),
                uni_t(lang, "SAFE RUN").into(),
                HitId::BtnSafeLaunch,
                0,
            ));
        }
        RuntimeTarget::Vodka => {
            if state.hw.is_amd {
                action_items.push((
                    "AMD FSR 4.1.2 + FSR-FG 4.0.2".into(),
                    uni_t(lang, if state.fsr_latest_ready { "INSTALLED" } else { "INSTALL" }).into(),
                    HitId::BtnInstallFsr,
                    u8::from(state.fsr_latest_ready),
                ));
            } else if state.hw.is_nvidia {
                action_items.push((
                    "NeuralScreen v2.7.1 (DLSS 5)".into(),
                    uni_t(lang, if state.dlss5_ready { "VERIFIED" } else { "INSTALL" }).into(),
                    HitId::BtnDlss5,
                    u8::from(state.dlss5_ready),
                ));
            }
            action_items.push((
                uni_t(lang, "Safe Launch Recovery (No FG/RT)").into(),
                uni_t(lang, "SAFE RUN").into(),
                HitId::BtnSafeLaunch,
                0,
            ));
        }
        RuntimeTarget::Bogdy => {
            if state.hw.is_nvidia {
                action_items.push((
                    uni_t(lang, "Bogdy NVIDIA Shader Heap Fix (nvprofile)").into(),
                    if state.bogdy_nvprofile_ok == Some(true) {
                        "1024M+ OK"
                    } else {
                        uni_t(lang, "RUN FIX")
                    }
                    .into(),
                    HitId::BtnBogdyNvProfile,
                    u8::from(state.bogdy_nvprofile_ok == Some(true)),
                ));
                action_items.push((
                    uni_t(lang, "Bogdy Streamline 6-DLL Crash Shield").into(),
                    uni_t(
                        lang,
                        if state.uni_cfg.bogdy_streamline_shield {
                            "SHIELD ON"
                        } else {
                            "DLSS FG ON"
                        },
                    )
                    .into(),
                    HitId::BtnBogdyToggleShield,
                    u8::from(!state.uni_cfg.bogdy_streamline_shield),
                ));
            } else if state.hw.is_amd {
                action_items.push((
                    "AMD FSR 4.1.2 + FSR-FG 4.0.2".into(),
                    uni_t(lang, if state.fsr_latest_ready { "INSTALLED" } else { "INSTALL" }).into(),
                    HitId::BtnInstallFsr,
                    u8::from(state.fsr_latest_ready),
                ));
                action_items.push((
                    "AMDNR 0.3.5.8 / AMDLSS5 Coexistence".into(),
                    uni_t(lang, if state.amdnr_launcher_ready { "READY" } else { "INSTALL" }).into(),
                    HitId::BtnInstallAmdnr,
                    u8::from(state.amdnr_launcher_ready),
                ));
            }
            action_items.push((
                uni_t(lang, "Patch Bogdy ENV_AMD.ps1").into(),
                uni_t(lang, if state.bogdy_env_patched { "PATCHED" } else { "PATCH" }).into(),
                HitId::BtnBogdyPatchEnv,
                u8::from(state.bogdy_env_patched),
            ));
            action_items.push((
                uni_t(lang, "Open bogdy-cache Folder").into(),
                uni_t(lang, "OPEN DIR").into(),
                HitId::BtnBogdyOpenCache,
                0,
            ));
        }
        RuntimeTarget::Lmb => {
            if state.hw.is_nvidia {
                action_items.push((
                    uni_t(lang, "LMB NVIDIA Shader Heap Fix (nvprofile)").into(),
                    if state.lmb_nvprofile_ok == Some(true) {
                        "1024M+ OK"
                    } else {
                        uni_t(lang, "RUN FIX")
                    }
                    .into(),
                    HitId::BtnLmbNvProfile,
                    u8::from(state.lmb_nvprofile_ok == Some(true)),
                ));
            }
            action_items.push((
                uni_t(lang, "Toggle Beer RR Raw").into(),
                if state.lmb_rr_raw { "RR RAW ON" } else { "RR RAW OFF" }.into(),
                HitId::BtnLmbToggleRrRaw,
                u8::from(state.lmb_rr_raw),
            ));
            action_items.push((
                uni_t(lang, "Cycle LMB FG Multiplier").into(),
                if state.lmb_fg_mult.is_empty() { "AUTO".into() } else { state.lmb_fg_mult.to_uppercase() },
                HitId::BtnLmbCycleFg,
                u8::from(!state.lmb_fg_mult.is_empty() && !state.lmb_fg_mult.eq_ignore_ascii_case("off")),
            ));
            action_items.push((
                uni_t(lang, "Open LMB Cache").into(),
                uni_t(lang, "OPEN DIR").into(),
                HitId::BtnLmbOpenCache,
                0,
            ));
        }
        RuntimeTarget::TrainerOnly => {
            action_items.push((
                "Open Unified Keybinds & [F4] Shortcuts".into(),
                "KEYBINDS".into(),
                HitId::UniNav(UniversalTab::Keybinds),
                1,
            ));
            action_items.push((
                "Open External Fine-Tuning & Boosters".into(),
                "TUNING".into(),
                HitId::UniNav(UniversalTab::Tuning),
                0,
            ));
        }
    }

    let rows = (action_items.len() + 1) / 2;
    let panel_h = 46 + (rows as i32) * 48 + 8;
    {
        let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
        c.fill_rounded_rect(cx, cy, cw, panel_h, 14, pal.bg_surface);
        c.stroke_rounded_rect(cx, cy, cw, panel_h, 14, pal.border_subtle);
    }
    let tools_hdr = format!("{} — {}", active_rt.full_label(state.hw.is_amd), uni_t(lang, "Port Runtimes & Tools"));
    r.draw_text_ellipsis(cx + 16, cy + 13, cx + cw - 200, FontRole::UiBold, 13, &tools_hdr, pal.text_primary);
    let open_set_rc = UiRect::new(cx + cw - 190, cy + 11, 176, 22);
    r.draw_text_right(cx + cw - 16, cy + 14, cx + cw - 190, FontRole::UiBold, 11, uni_t(lang, "Settings"), pal.text_muted);
    state.hit_rects.push((open_set_rc, HitId::UniNav(UniversalTab::Settings)));

    let item_gap = 12;
    let item_w = (cw - 28 - item_gap) / 2;
    for (idx, (title, badge, hit, tone)) in action_items.iter().enumerate() {
        let col_i = (idx % 2) as i32;
        let row_i = (idx / 2) as i32;
        let rx = cx + 14 + col_i * (item_w + item_gap);
        let ry = cy + 42 + row_i * 48;
        let rc = UiRect::new(rx, ry, item_w, 40);
        let hover = state.hover_id == *hit;
        let badge_w = (r.measure(FontRole::MonoBold, 9, badge) + 18).clamp(96, 134);
        let badge_x = rc.x + rc.w - badge_w - 10;
        let (badge_bg, badge_fg, badge_bd) = match *tone {
            1 => (Rgba::new(34, 211, 138, 32), pal.success, with_alpha(pal.success, 110)),
            2 => (Rgba::new(251, 180, 36, 38), pal.warning, with_alpha(pal.warning, 165)),
            _ => (pal.accent_soft, pal.accent, with_alpha(pal.accent, 110)),
        };
        {
            let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
            c.fill_rounded_rect(
                rc.x,
                rc.y,
                rc.w,
                rc.h,
                9,
                if hover { pal.bg_elevated } else { pal.bg_well },
            );
            c.stroke_rounded_rect(
                rc.x,
                rc.y,
                rc.w,
                rc.h,
                9,
                if *tone == 2 {
                    with_alpha(pal.warning, 145)
                } else if hover {
                    pal.border_strong
                } else {
                    pal.border_subtle
                },
            );
            c.fill_rounded_rect(badge_x, rc.y + 10, badge_w, 20, 6, badge_bg);
            c.stroke_rounded_rect(badge_x, rc.y + 10, badge_w, 20, 6, badge_bd);
        }
        r.draw_text_ellipsis(rc.x + 12, rc.y + 13, badge_x - 8, FontRole::UiBold, 11, title, pal.text_primary);
        let btw = r.measure(FontRole::MonoBold, 9, badge);
        r.draw_text(
            badge_x + ((badge_w - btw) / 2).max(4),
            rc.y + 14,
            badge_x + badge_w - 4,
            FontRole::MonoBold,
            9,
            badge,
            badge_fg,
        );
        state.hit_rects.push((rc, *hit));
    }

    let content_bottom = cy + panel_h + state.uni_scroll_y;
    state.uni_max_scroll = (content_bottom - (y + h) + 24).max(0);
}

fn draw_settings_view(
    r: &mut LauncherRenderer,
    state: &mut LauncherState,
    pal: &UniPalette,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    is_tuning: bool,
) {
    let pad = 22;
    let cx = x + pad;
    let cw = w - pad * 2;
    let mut cy = y + 14 - state.uni_scroll_y;

    // Sub-tab bar
    let lang = state.language;
    let mut sx = cx;
    if is_tuning {
        for &sub in TuningSubTab::ALL.iter() {
            let lbl = uni_t(lang, sub.label());
            let sw = r.measure(FontRole::UiBold, 11, lbl) + 22;
            let rc = UiRect::new(sx, cy, sw, 28);
            let active = state.uni_tune_sub == sub;
            let hover = state.hover_id == HitId::UniTuneSub(sub);
            {
                let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
                if active {
                    c.fill_rounded_rect(rc.x, rc.y, rc.w, rc.h, 7, pal.accent_soft);
                    c.fill_rect(rc.x + 8, rc.y + rc.h - 2, rc.w - 16, 2, pal.accent);
                } else if hover {
                    c.fill_rounded_rect(rc.x, rc.y, rc.w, rc.h, 7, Rgba::new(255, 255, 255, 12));
                }
            }
            r.draw_text(
                rc.x + 11,
                rc.y + 7,
                rc.x + rc.w - 6,
                FontRole::UiBold,
                11,
                lbl,
                if active { pal.text_primary } else { pal.text_muted },
            );
            state.hit_rects.push((rc, HitId::UniTuneSub(sub)));
            sx += sw + 6;
        }
    } else {
        for &sub in GraphicsSubTab::ALL.iter() {
            let lbl = uni_t(lang, sub.label());
            let sw = r.measure(FontRole::UiBold, 11, lbl) + 20;
            let rc = UiRect::new(sx, cy, sw, 28);
            let active = state.uni_gfx_sub == sub;
            let hover = state.hover_id == HitId::UniGfxSub(sub);
            {
                let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
                if active {
                    c.fill_rounded_rect(rc.x, rc.y, rc.w, rc.h, 7, pal.accent_soft);
                    c.fill_rect(rc.x + 8, rc.y + rc.h - 2, rc.w - 16, 2, pal.accent);
                } else if hover {
                    c.fill_rounded_rect(rc.x, rc.y, rc.w, rc.h, 7, Rgba::new(255, 255, 255, 12));
                }
            }
            r.draw_text(
                rc.x + 10,
                rc.y + 7,
                rc.x + rc.w - 6,
                FontRole::UiBold,
                11,
                lbl,
                if active { pal.text_primary } else { pal.text_muted },
            );
            state.hit_rects.push((rc, HitId::UniGfxSub(sub)));
            sx += sw + 4;
        }
    }
    cy += 34;
    {
        let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
        c.fill_rect(cx, cy - 4, cw, 1, pal.border_subtle);
    }

    // Headline
    if is_tuning {
        r.draw_text(cx, cy + 4, cx + cw, FontRole::Title, 19, uni_t(lang, "External Fine-Tuning & Boosters"), pal.text_primary);
        cy += 28;
        r.draw_text_ellipsis(
            cx,
            cy,
            cx + cw,
            FontRole::UiReg,
            11,
            "Real LARP_* engine switches, Windows 11 24H2 ACM-Safe HDR10, Ryzen CCD affinity & DXGI proxy safety.",
            pal.text_secondary,
        );
        cy += 22;
    } else {
        let headline = if state.hw.is_amd {
            format!("Radeon mix tuned for your {}", state.hw.short_gpu_name())
        } else {
            format!("Your mix fits your {}", state.hw.short_gpu_name())
        };
        r.draw_text(cx, cy + 4, cx + cw, FontRole::Title, 19, &headline, pal.text_primary);
        cy += 28;
        r.draw_text(
            cx,
            cy,
            cx + cw,
            FontRole::UiReg,
            11,
            "Pick one of the Top 5 presets or customize individual real M0 graphics settings below.",
            pal.text_secondary,
        );
        cy += 18;

        // Compact Smart Hardware Preset Advisor Bar (Golden Hour v0.6.8)
        let adv_h = 30;
        let adv_badge = format!("SUGGESTED: {}", state.gh_advice.tier.name().to_ascii_uppercase());
        let adv_badge_w = (r.measure(FontRole::MonoBold, 9, &adv_badge) + 16).clamp(112, 168);
        let first_reason = state
            .gh_advice
            .reasons
            .first()
            .map(|s| s.split('.').next().unwrap_or(s.as_str()).trim())
            .filter(|s| !s.is_empty());
        let adv_summary = if let Some(reason) = first_reason {
            format!(
                "{} • {} • FG {} — {}",
                state.gh_advice.upscaler,
                state.gh_advice.upscaler_mode,
                state.gh_advice.frame_generation,
                reason
            )
        } else {
            format!(
                "{} • {} • FG {}",
                state.gh_advice.upscaler,
                state.gh_advice.upscaler_mode,
                state.gh_advice.frame_generation
            )
        };
        let adv_text_max_x = if state.uni_can_undo_preset {
            let undo_rc = UiRect::new(cx + cw - 110, cy + 3, 104, 24);
            let undo_hov = state.hover_id == HitId::UniUndoPreset;
            {
                let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
                c.fill_rounded_rect(cx, cy, cw, adv_h, 8, pal.bg_surface);
                c.stroke_rounded_rect(cx, cy, cw, adv_h, 8, with_alpha(pal.accent, 115));
                c.fill_rounded_rect(cx + 6, cy + 5, adv_badge_w, 20, 5, pal.accent_soft);
                c.stroke_rounded_rect(cx + 6, cy + 5, adv_badge_w, 20, 5, with_alpha(pal.accent, 150));
                c.fill_rounded_rect(
                    undo_rc.x,
                    undo_rc.y,
                    undo_rc.w,
                    undo_rc.h,
                    6,
                    if undo_hov {
                        Rgba::new(251, 180, 36, 52)
                    } else {
                        Rgba::new(251, 180, 36, 26)
                    },
                );
                c.stroke_rounded_rect(undo_rc.x, undo_rc.y, undo_rc.w, undo_rc.h, 6, pal.warning);
            }
            let ulbl = uni_t(lang, "↺ Undo Preset");
            let utw = r.measure(FontRole::UiBold, 10, ulbl);
            r.draw_text_ellipsis(
                undo_rc.x + ((undo_rc.w - utw) / 2).max(4),
                undo_rc.y + 6,
                undo_rc.x + undo_rc.w - 4,
                FontRole::UiBold,
                10,
                ulbl,
                pal.warning,
            );
            state.hit_rects.push((undo_rc, HitId::UniUndoPreset));
            undo_rc.x - 10
        } else {
            {
                let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
                c.fill_rounded_rect(cx, cy, cw, adv_h, 8, pal.bg_surface);
                c.stroke_rounded_rect(cx, cy, cw, adv_h, 8, with_alpha(pal.accent, 115));
                c.fill_rounded_rect(cx + 6, cy + 5, adv_badge_w, 20, 5, pal.accent_soft);
                c.stroke_rounded_rect(cx + 6, cy + 5, adv_badge_w, 20, 5, with_alpha(pal.accent, 150));
            }
            cx + cw - 10
        };
        let btw = r.measure(FontRole::MonoBold, 9, &adv_badge);
        r.draw_text(
            cx + 6 + ((adv_badge_w - btw) / 2).max(4),
            cy + 9,
            cx + 6 + adv_badge_w - 4,
            FontRole::MonoBold,
            9,
            &adv_badge,
            pal.accent,
        );
        r.draw_text_ellipsis(
            cx + 14 + adv_badge_w,
            cy + 8,
            adv_text_max_x,
            FontRole::UiMed,
            10,
            &adv_summary,
            pal.text_secondary,
        );
        cy += adv_h + 8;

        draw_top5_preset_bar(r, state, pal, cx, cy, cw);
        cy += 64;
    }

    // Filter real BoostConfig settings by tab, sub-tab, vendor, search query, and Show Changed
    let q = state.uni_search.trim().to_ascii_lowercase();
    let visible: Vec<_> = ALL_SETTINGS
        .iter()
        .filter(|s| s.is_tuning == is_tuning)
        .filter(|s| universal_ops::setting_visible_for(s.id, state.uni_runtime, &state.hw))
        .filter(|s| {
            if is_tuning {
                state.uni_tune_sub == TuningSubTab::All || s.tune_sub == state.uni_tune_sub
            } else {
                state.uni_gfx_sub == GraphicsSubTab::All || s.gfx_sub == state.uni_gfx_sub
            }
        })
        .filter(|s| {
            !state.uni_show_changed
                || universal_ops::is_setting_modified(
                    s.id,
                    &state.uni_cfg,
                    &state.uni_defaults,
                    state.close_on_play,
                )
        })
        .filter(|s| {
            q.is_empty()
                || s.label.to_ascii_lowercase().contains(&q)
                || s.group.to_ascii_lowercase().contains(&q)
                || s.badge.to_ascii_lowercase().contains(&q)
                || s.desc.to_ascii_lowercase().contains(&q)
        })
        .collect();

    if visible.is_empty() {
        let box_rc = UiRect::new(cx, cy + 8, cw, 92);
        {
            let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
            c.fill_rounded_rect(box_rc.x, box_rc.y, box_rc.w, box_rc.h, 14, pal.bg_surface);
            c.stroke_rounded_rect(box_rc.x, box_rc.y, box_rc.w, box_rc.h, 14, pal.border_subtle);
        }
        r.draw_text(cx + 24, cy + 28, cx + cw - 24, FontRole::UiBold, 13, uni_t(lang, "No settings match your current filter."), pal.text_secondary);
        let rst = UiRect::new(cx + 24, cy + 56, 136, 28);
        {
            let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
            c.fill_rounded_rect(rst.x, rst.y, rst.w, rst.h, 8, pal.accent_soft);
            c.stroke_rounded_rect(rst.x, rst.y, rst.w, rst.h, 8, pal.accent);
        }
        r.draw_text(rst.x + 18, rst.y + 7, rst.x + rst.w - 6, FontRole::UiBold, 11, uni_t(lang, "Reset Filters"), pal.accent);
        state.hit_rects.push((rst, HitId::UniSearchClear));
        state.uni_max_scroll = 0;
        return;
    }

    let mut cur_group: &str = "";
    for spec in visible {
        if spec.group != cur_group {
            if !cur_group.is_empty() {
                cy += 10;
            }
            cur_group = spec.group;
            if cy + 22 > y && cy < y + h {
                r.draw_text(cx + 6, cy + 4, cx + cw, FontRole::MonoBold, 10, cur_group, pal.text_muted);
            }
            cy += 24;
        }

        let row_h = 42;
        if cy + row_h > y && cy < y + h {
            let row_rc = UiRect::new(cx, cy, cw, row_h);
            let selected = state.uni_hovered_setting == spec.id;
            let modified = universal_ops::is_setting_modified(
                spec.id,
                &state.uni_cfg,
                &state.uni_defaults,
                state.close_on_play,
            );
            {
                let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
                c.fill_rounded_rect(
                    row_rc.x,
                    row_rc.y,
                    row_rc.w,
                    row_rc.h,
                    10,
                    if selected { pal.bg_elevated } else { pal.bg_surface },
                );
                c.stroke_rounded_rect(
                    row_rc.x,
                    row_rc.y,
                    row_rc.w,
                    row_rc.h,
                    10,
                    if selected { pal.border_strong } else { pal.border_subtle },
                );
                if modified {
                    c.fill_circle_aa((row_rc.x + 12) as f32, (row_rc.y + row_h / 2) as f32, 3.0, pal.accent);
                }
            }

            let label_x = row_rc.x + if modified { 22 } else { 14 };
            r.draw_text_ellipsis(
                label_x,
                row_rc.y + 13,
                row_rc.x + cw - 290,
                FontRole::UiBold,
                12,
                spec.label,
                pal.text_primary,
            );

            // Badge chip
            let bw = r.measure(FontRole::MonoBold, 9, spec.badge) + 12;
            let bx = row_rc.x + cw - 216 - bw - 10;
            {
                let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
                c.fill_rounded_rect(bx, row_rc.y + 12, bw, 18, 5, Rgba::new(255, 255, 255, 14));
            }
            r.draw_text(bx + 6, row_rc.y + 15, bx + bw - 2, FontRole::MonoBold, 9, spec.badge, pal.text_secondary);

            // Register row hover inspection first (controls on top override click!)
            state.hit_rects.push((row_rc, HitId::UniSettingRow(spec.id)));

            match spec.kind {
                ControlKind::Toggle => {
                    let is_on = universal_ops::setting_is_on(
                        spec.id,
                        &state.uni_cfg,
                        state.close_on_play,
                    );
                    let tog_rc = UiRect::new(row_rc.x + cw - 58, row_rc.y + 10, 44, 22);
                    {
                        let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
                        c.draw_toggle_switch(
                            tog_rc.x,
                            tog_rc.y,
                            tog_rc.w,
                            tog_rc.h,
                            if is_on { 1.0 } else { 0.0 },
                            pal.accent,
                            1.0,
                        );
                    }
                    state.hit_rects.push((tog_rc, HitId::UniSettingToggle(spec.id)));
                }
                ControlKind::Cycle => {
                    let val = universal_ops::format_setting_value(
                        spec.id,
                        &state.uni_cfg,
                        &state.hw,
                        state.close_on_play,
                    );
                    let ctl_x = row_rc.x + cw - 208;
                    let ctl_w = 196;
                    let prev_rc = UiRect::new(ctl_x, row_rc.y + 7, 26, 28);
                    let next_rc = UiRect::new(ctl_x + ctl_w - 26, row_rc.y + 7, 26, 28);
                    {
                        let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
                        c.fill_rounded_rect(ctl_x, row_rc.y + 7, ctl_w, 28, 7, pal.bg_well);
                        c.stroke_rounded_rect(ctl_x, row_rc.y + 7, ctl_w, 28, 7, pal.border_strong);
                    }
                    r.draw_text(prev_rc.x + 8, prev_rc.y + 7, prev_rc.x + 24, FontRole::UiBold, 12, "‹", pal.text_secondary);
                    r.draw_text(next_rc.x + 9, next_rc.y + 7, next_rc.x + 24, FontRole::UiBold, 12, "›", pal.text_secondary);
                    let vw = r.measure(FontRole::UiBold, 11, &val);
                    let vx = ctl_x + 28 + ((ctl_w - 56 - vw) / 2).max(0);
                    r.draw_text_ellipsis(vx, row_rc.y + 14, ctl_x + ctl_w - 28, FontRole::UiBold, 11, &val, pal.text_primary);
                    state.hit_rects.push((prev_rc, HitId::UniSettingPrev(spec.id)));
                    state.hit_rects.push((next_rc, HitId::UniSettingNext(spec.id)));
                }
            }
        }
        cy += row_h + 6;
    }

    let content_bottom = cy + state.uni_scroll_y;
    state.uni_max_scroll = (content_bottom - (y + h) + 24).max(0);
}

fn draw_right_inspector(
    r: &mut LauncherRenderer,
    state: &mut LauncherState,
    pal: &UniPalette,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) {
    {
        let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
        c.fill_rect(x, y, w, h, pal.bg_rail);
        c.fill_rect(x, y, 1, h, pal.border_subtle);
    }

    let ix = x + 14;
    let iw = w - 28;
    let mut iy = y + 16;

    // 1. Live VRAM Budget Meter (24 LED Dots)
    let est = universal_ops::estimate_vram_and_fps(&state.uni_cfg, &state.hw, state.uni_runtime);
    let vram_h = 94;
    {
        let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
        c.fill_rounded_rect(ix, iy, iw, vram_h, 12, pal.bg_surface);
        c.stroke_rounded_rect(ix, iy, iw, vram_h, 12, pal.border_subtle);

        // 24 LED dots
        let dots = 24usize;
        let filled = ((est.vram_pct as usize) * dots / 100).clamp(1, dots);
        for i in 0..dots {
            let dx = ix + 14 + (i as i32) * 9;
            let dy = iy + 48;
            let col = if i < filled {
                if i < 15 {
                    pal.success
                } else if i < 20 {
                    pal.warning
                } else {
                    pal.danger
                }
            } else {
                Rgba::new(255, 255, 255, 26)
            };
            c.fill_circle_aa(dx as f32, dy as f32, 2.7, col);
        }
        c.fill_rect(ix + 12, iy + 64, iw - 24, 1, pal.border_subtle);
    }
    let lang = state.language;
    r.draw_text(ix + 12, iy + 12, ix + 110, FontRole::UiBold, 11, uni_t(lang, "VRAM Budget"), pal.text_secondary);
    let vram_val = format!("{:.1}–{:.1} / {:.0} GB", est.vram_low_gb, est.vram_high_gb, est.vram_total_gb);
    r.draw_text_right(ix + iw - 12, iy + 12, ix + 100, FontRole::MonoBold, 11, &vram_val, pal.text_primary);
    r.draw_text(ix + 12, iy + 72, ix + 110, FontRole::UiReg, 10, uni_t(lang, "Input Latency"), pal.text_muted);
    r.draw_text_right(ix + iw - 12, iy + 72, ix + 100, FontRole::MonoReg, 10, est.latency_label, pal.text_secondary);
    iy += vram_h + 14;

    // 2. Live Hover/Focus Setting Inspector
    let spec = universal_ops::setting_spec(state.uni_hovered_setting);
    let insp_h = 256;
    {
        let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
        c.fill_rounded_rect(ix, iy, iw, insp_h, 12, pal.bg_surface);
        c.stroke_rounded_rect(ix, iy, iw, insp_h, 12, pal.border_subtle);
        c.fill_rect(ix + 12, iy + 150, iw - 24, 1, pal.border_subtle);
    }
    r.draw_text(ix + 12, iy + 12, ix + 140, FontRole::MonoBold, 10, uni_t(lang, "LIVE INSPECTOR"), pal.accent);
    r.draw_text_right(
        ix + iw - 12,
        iy + 12,
        ix + 140,
        FontRole::MonoReg,
        10,
        spec.badge,
        pal.text_muted,
    );
    r.draw_text_ellipsis(ix + 12, iy + 32, ix + iw - 12, FontRole::UiBold, 13, spec.label, pal.text_primary);

    // Simple word-wrapped description (up to 5 crisp lines)
    let mut line = String::new();
    let mut ly = iy + 56;
    let mut lines_drawn = 0;
    for word in spec.desc.split_whitespace() {
        let cand = if line.is_empty() {
            word.to_owned()
        } else {
            format!("{line} {word}")
        };
        if r.measure(FontRole::UiReg, 11, &cand) > iw - 24 && !line.is_empty() {
            r.draw_text(ix + 12, ly, ix + iw - 12, FontRole::UiReg, 11, &line, pal.text_secondary);
            ly += 17;
            lines_drawn += 1;
            if lines_drawn >= 5 {
                line.clear();
                break;
            }
            line = word.to_owned();
        } else {
            line = cand;
        }
    }
    if !line.is_empty() && lines_drawn < 5 {
        r.draw_text_ellipsis(ix + 12, ly, ix + iw - 12, FontRole::UiReg, 11, &line, pal.text_secondary);
    }

    r.draw_text(ix + 12, iy + 160, ix + 150, FontRole::UiReg, 11, uni_t(lang, "Perf Impact"), pal.text_muted);
    r.draw_text_right(ix + iw - 12, iy + 160, ix + 120, FontRole::UiBold, 11, spec.fps_impact, pal.text_primary);
    r.draw_text(ix + 12, iy + 182, ix + 150, FontRole::UiReg, 11, uni_t(lang, "VRAM Effect"), pal.text_muted);
    r.draw_text_right(ix + iw - 12, iy + 182, ix + 120, FontRole::MonoReg, 11, spec.vram_delta, pal.text_secondary);

    let reset_one = UiRect::new(ix + 12, iy + 212, iw - 24, 30);
    let hover_r1 = state.hover_id == HitId::UniResetInspected;
    {
        let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
        c.fill_rounded_rect(
            reset_one.x,
            reset_one.y,
            reset_one.w,
            reset_one.h,
            8,
            if hover_r1 { pal.bg_elevated } else { Rgba::new(255, 255, 255, 14) },
        );
        c.stroke_rounded_rect(reset_one.x, reset_one.y, reset_one.w, reset_one.h, 8, pal.border_strong);
    }
    let rst1_lbl = uni_t(lang, "Reset Setting to Auto");
    let rst1_tw = r.measure(FontRole::UiBold, 11, rst1_lbl);
    r.draw_text_ellipsis(
        reset_one.x + ((reset_one.w - rst1_tw) / 2).max(6),
        reset_one.y + 8,
        reset_one.x + reset_one.w - 6,
        FontRole::UiBold,
        11,
        rst1_lbl,
        pal.text_primary,
    );
    state.hit_rects.push((reset_one, HitId::UniResetInspected));
    iy += insp_h + 14;

    // 3. Show Changed (N) + Reset Section + Save Config
    let changed_n = universal_ops::count_modified_settings(
        &state.uni_cfg,
        &state.uni_defaults,
        state.uni_runtime,
        &state.hw,
        state.close_on_play,
    );
    let chg_rc = UiRect::new(ix, iy, iw, 34);
    {
        let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
        c.fill_rounded_rect(
            chg_rc.x,
            chg_rc.y,
            chg_rc.w,
            chg_rc.h,
            9,
            if state.uni_show_changed { pal.accent_soft } else { pal.bg_surface },
        );
        c.stroke_rounded_rect(
            chg_rc.x,
            chg_rc.y,
            chg_rc.w,
            chg_rc.h,
            9,
            if state.uni_show_changed { pal.accent } else { pal.border_strong },
        );
    }
    r.draw_text_ellipsis(
        chg_rc.x + 12,
        chg_rc.y + 10,
        chg_rc.x + iw - 50,
        FontRole::UiBold,
        11,
        uni_t(lang, "Show changed"),
        if state.uni_show_changed { pal.accent } else { pal.text_primary },
    );
    let cnt_str = format!("({changed_n})");
    r.draw_text_right(
        chg_rc.x + iw - 12,
        chg_rc.y + 10,
        chg_rc.x + iw - 60,
        FontRole::MonoBold,
        11,
        &cnt_str,
        if state.uni_show_changed { pal.accent } else { pal.text_secondary },
    );
    state.hit_rects.push((chg_rc, HitId::UniToggleChangedOnly));
    iy += 42;

    let rst_sec = UiRect::new(ix, iy, iw, 30);
    {
        let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
        if state.hover_id == HitId::UniResetSection {
            c.fill_rounded_rect(rst_sec.x, rst_sec.y, rst_sec.w, rst_sec.h, 8, Rgba::new(255, 255, 255, 12));
        }
    }
    r.draw_text_ellipsis(rst_sec.x + 10, rst_sec.y + 8, rst_sec.x + iw - 8, FontRole::UiMed, 11, uni_t(lang, "Reset section to Balanced defaults"), pal.text_muted);
    state.hit_rects.push((rst_sec, HitId::UniResetSection));
    iy += 38;

    let save_rc = UiRect::new(ix, iy, iw, 34);
    {
        let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
        c.fill_rounded_rect(save_rc.x, save_rc.y, save_rc.w, save_rc.h, 9, pal.accent_soft);
        c.stroke_rounded_rect(save_rc.x, save_rc.y, save_rc.w, save_rc.h, 9, pal.accent);
    }
    let save_lbl = uni_t(lang, "Apply & Save Config");
    let save_tw = r.measure(FontRole::UiBold, 11, save_lbl);
    r.draw_text_ellipsis(
        save_rc.x + ((save_rc.w - save_tw) / 2).max(6),
        save_rc.y + 10,
        save_rc.x + iw - 6,
        FontRole::UiBold,
        11,
        save_lbl,
        pal.accent,
    );
    state.hit_rects.push((save_rc, HitId::UniSaveConfig));
}

fn draw_keybinds_view(
    r: &mut LauncherRenderer,
    state: &mut LauncherState,
    pal: &UniPalette,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) {
    let pad = 26;
    let cx = x + pad;
    let cw = (w - pad * 2).min(860);
    let mut cy = y + 20 - state.uni_scroll_y;

    let lang = state.language;
    r.draw_text_ellipsis(cx, cy, cx + cw - 144, FontRole::Title, 20, uni_t(lang, "Unified Keybinds & Trainer Shortcuts"), pal.text_primary);
    let save_rc = UiRect::new(cx + cw - 134, cy, 134, 32);
    {
        let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
        c.fill_rounded_rect(save_rc.x, save_rc.y, save_rc.w, save_rc.h, 9, pal.accent);
    }
    let sk_lbl = uni_t(lang, "Save Keybinds");
    let sk_tw = r.measure(FontRole::UiBold, 11, sk_lbl);
    r.draw_text_ellipsis(
        save_rc.x + ((save_rc.w - sk_tw) / 2).max(4),
        save_rc.y + 9,
        save_rc.x + save_rc.w - 4,
        FontRole::UiBold,
        11,
        sk_lbl,
        pal.text_on_accent,
    );
    state.hit_rects.push((save_rc, HitId::BtnSaveKeys));

    cy += 28;
    r.draw_text(
        cx,
        cy,
        cx + cw,
        FontRole::UiReg,
        11,
        "Click any keycap or controller combo below and press a key/button to rebind live. [Insert] stays free when OptiScaler/AMDNR is active.",
        pal.text_secondary,
    );
    cy += 26;

    let is_ps = state.pad_kind.is_playstation();
    let binds: [(&str, &str, String, HitId, u8); 6] = [
        (
            uni_t(lang, "Open M0 Booster & Visual Studio"),
            "Keyboard (Default: Home / Insert)",
            vk_display_name(state.open_vk).to_owned(),
            HitId::KeyCardMenu,
            1,
        ),
        (
            uni_t(lang, "Open GTA VI Trainer (Wardrobe, Protagonist Swap, Showroom)"),
            "Keyboard (Default: F4)",
            vk_display_name(state.trainer_vk).to_owned(),
            HitId::KeyCardTrainer,
            2,
        ),
        (
            uni_t(lang, "Instant Waypoint Teleport"),
            "Keyboard (Default: F6 / Custom)",
            if state.waypoint_vk == 0 { "OFF".into() } else { vk_display_name(state.waypoint_vk).to_owned() },
            HitId::KeyCardWaypoint,
            3,
        ),
        (
            uni_t(lang, "Controller — Open M0 Booster"),
            "DualSense / Xbox Combo",
            m0_mod_menu::gamepad::pad_bind_display_name(state.open_pad, is_ps),
            HitId::PadCardMenu,
            4,
        ),
        (
            uni_t(lang, "Controller — Open GTA VI Trainer"),
            "DualSense / Xbox Combo",
            m0_mod_menu::gamepad::pad_bind_display_name(state.trainer_pad, is_ps),
            HitId::PadCardTrainer,
            5,
        ),
        (
            uni_t(lang, "Controller — Waypoint Teleport"),
            "DualSense / Xbox Combo",
            m0_mod_menu::gamepad::pad_bind_display_name(state.waypoint_pad, is_ps),
            HitId::PadCardWaypoint,
            6,
        ),
    ];

    for (title, sub, key_txt, hit, slot) in binds {
        let rc = UiRect::new(cx, cy, cw, 56);
        let capturing = state.capturing_slot == slot;
        let hover = state.hover_id == hit;
        {
            let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
            c.fill_rounded_rect(rc.x, rc.y, rc.w, rc.h, 12, pal.bg_surface);
            c.stroke_rounded_rect(
                rc.x,
                rc.y,
                rc.w,
                rc.h,
                12,
                if capturing { pal.accent } else if hover { pal.border_strong } else { pal.border_subtle },
            );
            let krc = UiRect::new(rc.x + rc.w - 154, rc.y + 12, 140, 32);
            c.fill_rounded_rect(krc.x, krc.y, krc.w, krc.h, 8, if capturing { pal.accent } else { pal.bg_well });
            c.stroke_rounded_rect(krc.x, krc.y, krc.w, krc.h, 8, if capturing { pal.accent } else { pal.border_strong });
        }
        r.draw_text(rc.x + 16, rc.y + 11, rc.x + rc.w - 170, FontRole::UiBold, 13, title, pal.text_primary);
        r.draw_text(rc.x + 16, rc.y + 31, rc.x + rc.w - 170, FontRole::UiReg, 11, sub, pal.text_muted);
        let disp = if capturing { "Press key...".to_owned() } else { key_txt };
        let tw = r.measure(FontRole::MonoBold, 11, &disp);
        r.draw_text(
            rc.x + rc.w - 154 + ((140 - tw) / 2).max(6),
            rc.y + 21,
            rc.x + rc.w - 18,
            FontRole::MonoBold,
            11,
            &disp,
            if capturing { pal.text_on_accent } else { pal.text_primary },
        );
        state.hit_rects.push((rc, hit));
        cy += 64;
    }

    // F4-Only Quick Mode card
    let f4_rc = UiRect::new(cx, cy + 4, cw, 54);
    {
        let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
        c.fill_rounded_rect(f4_rc.x, f4_rc.y, f4_rc.w, f4_rc.h, 12, pal.bg_surface);
        c.stroke_rounded_rect(f4_rc.x, f4_rc.y, f4_rc.w, f4_rc.h, 12, pal.border_subtle);
        c.draw_toggle_switch(
            f4_rc.x + cw - 58,
            f4_rc.y + 16,
            44,
            22,
            if state.mod_menu_only { 1.0 } else { 0.0 },
            pal.accent,
            1.0,
        );
    }
    r.draw_text(f4_rc.x + 16, f4_rc.y + 10, f4_rc.x + cw - 80, FontRole::UiBold, 12, "F4-Only Minimal Trainer Mode", pal.text_primary);
    r.draw_text(
        f4_rc.x + 16,
        f4_rc.y + 30,
        f4_rc.x + cw - 80,
        FontRole::UiReg,
        11,
        "Keeps [Insert] and graphics hooks untouched — runs only [F4] Trainer + Live Picture Studio.",
        pal.text_muted,
    );
    state.hit_rects.push((f4_rc, HitId::ToggleModMenuOnly));

    let content_bottom = cy + 68 + state.uni_scroll_y;
    state.uni_max_scroll = (content_bottom - (y + h) + 24).max(0);
}

fn draw_settings_tab_view(
    r: &mut LauncherRenderer,
    state: &mut LauncherState,
    pal: &UniPalette,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) {
    let pad = 22;
    let cx = x + pad;
    let cw = (w - pad * 2).min(960);
    let mut cy = y + 12 - state.uni_scroll_y;
    let lang = state.language;

    r.draw_text(
        cx,
        cy,
        cx + cw,
        FontRole::Title,
        19,
        uni_t(lang, "Launcher Settings, Elevation & Uninstall"),
        pal.text_primary,
    );
    cy += 24;
    r.draw_text_ellipsis(
        cx,
        cy,
        cx + cw,
        FontRole::UiReg,
        11,
        uni_t(lang, "Configure language, OTA updates, Administrator elevation, and per-build or complete launcher removal."),
        pal.text_secondary,
    );
    cy += 20;

    // -------------------------------------------------------------------------
    // Card 1 — Launcher Preferences & Language (compact 218px height)
    // -------------------------------------------------------------------------
    let card1_h = 218;
    {
        let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
        c.fill_rounded_rect(cx, cy, cw, card1_h, 13, pal.bg_surface);
        c.stroke_rounded_rect(cx, cy, cw, card1_h, 13, pal.border_subtle);
        c.fill_rect(cx + 16, cy + 36, cw - 32, 1, pal.border_subtle);
    }
    r.draw_text(
        cx + 16,
        cy + 11,
        cx + cw - 190,
        FontRole::UiBold,
        13,
        uni_t(lang, "Launcher Preferences & Language"),
        pal.text_primary,
    );

    // Check GitHub OTA button in Card 1 header right
    let ota_rc = UiRect::new(cx + cw - 182, cy + 5, 168, 26);
    let ota_hov = state.hover_id == HitId::BtnUpdatePill;
    let ota_lbl = uni_t(
        lang,
        match &state.update_state {
            UpdateState::Checking => "Checking OTA...",
            UpdateState::UpdateAvailable { .. } => "Install OTA Update",
            UpdateState::Downloading { .. } => "Downloading...",
            UpdateState::UpToDate { .. } | UpdateState::UpdateApplied { .. } => "✓ Check GitHub OTA",
            UpdateState::Offline(_) => "Retry GitHub OTA",
            UpdateState::Idle => "Check GitHub OTA",
        },
    );
    {
        let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
        c.fill_rounded_rect(
            ota_rc.x,
            ota_rc.y,
            ota_rc.w,
            ota_rc.h,
            7,
            if ota_hov { pal.accent_soft } else { pal.bg_elevated },
        );
        c.stroke_rounded_rect(
            ota_rc.x,
            ota_rc.y,
            ota_rc.w,
            ota_rc.h,
            7,
            if state.update_state.is_update_available() {
                pal.warning
            } else if ota_hov {
                pal.accent
            } else {
                pal.border_strong
            },
        );
    }
    let ota_tw = r.measure(FontRole::UiBold, 11, ota_lbl);
    r.draw_text(
        ota_rc.x + ((ota_rc.w - ota_tw) / 2).max(4),
        ota_rc.y + 6,
        ota_rc.x + ota_rc.w - 4,
        FontRole::UiBold,
        11,
        ota_lbl,
        if state.update_state.is_update_available() {
            pal.warning
        } else {
            pal.text_primary
        },
    );
    state.hit_rects.push((ota_rc, HitId::BtnUpdatePill));

    // Language selector row
    let mut ry = cy + 44;
    r.draw_text(cx + 16, ry + 6, cx + 220, FontRole::UiBold, 12, uni_t(lang, "Interface Language"), pal.text_primary);
    for (i, (lang, lbl, hit)) in [
        (Language::English, "English", HitId::LangEnglish),
        (Language::Turkish, "Türkçe", HitId::LangTurkish),
        (Language::Chinese, "简体中文", HitId::LangChinese),
    ]
    .iter()
    .enumerate()
    {
        let lrc = UiRect::new(cx + cw - 300 + (i as i32) * 96, ry, 90, 28);
        let act = state.language == *lang;
        let hov = state.hover_id == *hit;
        {
            let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
            c.fill_rounded_rect(
                lrc.x,
                lrc.y,
                lrc.w,
                lrc.h,
                7,
                if act {
                    pal.accent
                } else if hov {
                    Rgba::new(40, 48, 68, 255)
                } else {
                    pal.bg_elevated
                },
            );
            c.stroke_rounded_rect(
                lrc.x,
                lrc.y,
                lrc.w,
                lrc.h,
                7,
                if act { pal.accent } else { pal.border_strong },
            );
        }
        let tw = r.measure(FontRole::UiBold, 11, lbl);
        r.draw_text(
            lrc.x + ((lrc.w - tw) / 2).max(4),
            lrc.y + 7,
            lrc.x + lrc.w - 4,
            FontRole::UiBold,
            11,
            lbl,
            if act { pal.text_on_accent } else { pal.text_primary },
        );
        state.hit_rects.push((lrc, *hit));
    }
    ry += 36;

    let pref_toggles: [(&str, &str, bool, HitId); 3] = [
        (
            uni_t(lang, "Auto-Check GitHub Updates on Startup"),
            uni_t(lang, "Queries the latest verified M0 Universal release tag in the background on launch."),
            state.auto_check_updates,
            HitId::ToggleAutoUpdate,
        ),
        (
            uni_t(lang, "Auto-Install Verified DLL Updates"),
            uni_t(lang, "Automatically stages SHA-256 verified DLSS 5 / FSR 4 runtime updates when available."),
            state.auto_install_updates,
            HitId::ToggleAutoInstall,
        ),
        (
            uni_t(lang, "Close Launcher Automatically on Play"),
            uni_t(lang, "Minimizes memory overhead by closing M0 Universal Launcher after launching GTA VI."),
            state.close_on_play,
            HitId::ToggleCloseOnPlay,
        ),
    ];

    for (title, desc, is_on, hit) in pref_toggles {
        let row_rc = UiRect::new(cx + 14, ry, cw - 28, 40);
        let hov = state.hover_id == hit;
        {
            let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
            c.fill_rounded_rect(
                row_rc.x,
                row_rc.y,
                row_rc.w,
                row_rc.h,
                8,
                if hov { pal.bg_elevated } else { pal.bg_well },
            );
            c.stroke_rounded_rect(
                row_rc.x,
                row_rc.y,
                row_rc.w,
                row_rc.h,
                8,
                if hov { pal.border_strong } else { pal.border_subtle },
            );
            c.draw_toggle_switch(
                row_rc.x + row_rc.w - 56,
                row_rc.y + 9,
                44,
                22,
                if is_on { 1.0 } else { 0.0 },
                pal.accent,
                1.0,
            );
        }
        r.draw_text(row_rc.x + 12, row_rc.y + 5, row_rc.x + row_rc.w - 72, FontRole::UiBold, 11, title, pal.text_primary);
        r.draw_text_ellipsis(row_rc.x + 12, row_rc.y + 22, row_rc.x + row_rc.w - 72, FontRole::UiReg, 10, desc, pal.text_muted);
        state.hit_rects.push((row_rc, hit));
        ry += 44;
    }
    cy += card1_h + 10;

    // -------------------------------------------------------------------------
    // Card 2 — Administrator & Elevation Status (compact 84px height)
    // -------------------------------------------------------------------------
    let card2_h = 84;
    {
        let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
        c.fill_rounded_rect(cx, cy, cw, card2_h, 13, pal.bg_surface);
        c.stroke_rounded_rect(
            cx,
            cy,
            cw,
            card2_h,
            13,
            if state.is_elevated {
                with_alpha(pal.success, 130)
            } else {
                with_alpha(pal.warning, 130)
            },
        );
    }
    r.draw_text(
        cx + 16,
        cy + 12,
        cx + 280,
        FontRole::UiBold,
        13,
        uni_t(lang, "Administrator & Elevation Status"),
        pal.text_primary,
    );

    let (el_txt, el_col, el_bg) = if state.is_elevated {
        (
            uni_t(lang, "✓ Running as Administrator"),
            pal.success,
            Rgba::new(34, 211, 138, 30),
        )
    } else {
        (
            uni_t(lang, "Standard User — UAC needed for driver profile / Program Files fixes"),
            pal.warning,
            Rgba::new(251, 180, 36, 28),
        )
    };
    let el_w = (r.measure(FontRole::UiBold, 10, el_txt) + 20).min(cw - 290);
    let el_x = cx + cw - 14 - el_w;
    {
        let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
        c.fill_rounded_rect(el_x, cy + 9, el_w, 22, 6, el_bg);
        c.stroke_rounded_rect(el_x, cy + 9, el_w, 22, 6, with_alpha(el_col, 145));
    }
    r.draw_text_ellipsis(el_x + 10, cy + 13, el_x + el_w - 6, FontRole::UiBold, 10, el_txt, el_col);

    // Bottom action row inside Card 2: Restart as Administrator (UAC) + Safe Launch Recovery
    let uac_rc = UiRect::new(cx + 16, cy + 42, 224, 30);
    let safe_rc = UiRect::new(uac_rc.x + uac_rc.w + 12, cy + 42, 168, 30);
    let hov_uac = state.hover_id == HitId::UniRestartAsAdmin;
    let hov_safe = state.hover_id == HitId::BtnSafeLaunch;
    {
        let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
        c.fill_rounded_rect(
            uac_rc.x,
            uac_rc.y,
            uac_rc.w,
            uac_rc.h,
            8,
            if state.is_elevated {
                pal.bg_elevated
            } else if hov_uac {
                Rgba::new(255, 204, 72, 255)
            } else {
                pal.warning
            },
        );
        c.stroke_rounded_rect(
            uac_rc.x,
            uac_rc.y,
            uac_rc.w,
            uac_rc.h,
            8,
            if state.is_elevated { pal.border_strong } else { pal.warning },
        );
        c.fill_rounded_rect(
            safe_rc.x,
            safe_rc.y,
            safe_rc.w,
            safe_rc.h,
            8,
            if hov_safe { Rgba::new(40, 48, 68, 255) } else { pal.bg_elevated },
        );
        c.stroke_rounded_rect(safe_rc.x, safe_rc.y, safe_rc.w, safe_rc.h, 8, pal.border_strong);
    }
    let uac_lbl = uni_t(lang, "🛡 Restart as Administrator (UAC)");
    let uac_tw = r.measure(FontRole::UiBold, 11, uac_lbl);
    r.draw_text_ellipsis(
        uac_rc.x + ((uac_rc.w - uac_tw) / 2).max(4),
        uac_rc.y + 8,
        uac_rc.x + uac_rc.w - 4,
        FontRole::UiBold,
        11,
        uac_lbl,
        if state.is_elevated { pal.text_secondary } else { pal.text_on_accent },
    );
    let safe_lbl = uni_t(lang, "Safe Launch Recovery");
    let safe_tw = r.measure(FontRole::UiBold, 11, safe_lbl);
    r.draw_text_ellipsis(
        safe_rc.x + ((safe_rc.w - safe_tw) / 2).max(4),
        safe_rc.y + 8,
        safe_rc.x + safe_rc.w - 4,
        FontRole::UiBold,
        11,
        safe_lbl,
        pal.text_primary,
    );
    state.hit_rects.push((uac_rc, HitId::UniRestartAsAdmin));
    state.hit_rects.push((safe_rc, HitId::BtnSafeLaunch));
    cy += card2_h + 10;

    // -------------------------------------------------------------------------
    // Card 3 — Uninstall & Danger Zone (compact 206px height so all 3 cards fit cleanly!)
    // -------------------------------------------------------------------------
    let card3_h = 206;
    {
        let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
        c.fill_rounded_rect(cx, cy, cw, card3_h, 13, pal.bg_surface);
        c.stroke_rounded_rect(cx, cy, cw, card3_h, 13, with_alpha(pal.danger, 145));
        c.fill_rect(cx + 16, cy + 34, cw - 32, 1, with_alpha(pal.danger, 70));
    }
    r.draw_text(
        cx + 16,
        cy + 10,
        cx + cw - 16,
        FontRole::UiBold,
        13,
        uni_t(lang, "Uninstall & Danger Zone"),
        pal.danger,
    );

    // Toggle: Purge M0Config.ini & saved presets on uninstall
    let purge_rc = UiRect::new(cx + 14, cy + 42, cw - 28, 42);
    let hov_p = state.hover_id == HitId::TogglePurge;
    {
        let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
        c.fill_rounded_rect(
            purge_rc.x,
            purge_rc.y,
            purge_rc.w,
            purge_rc.h,
            8,
            if hov_p { pal.bg_elevated } else { pal.bg_well },
        );
        c.stroke_rounded_rect(
            purge_rc.x,
            purge_rc.y,
            purge_rc.w,
            purge_rc.h,
            8,
            if hov_p { pal.border_strong } else { pal.border_subtle },
        );
        c.draw_toggle_switch(
            purge_rc.x + purge_rc.w - 56,
            purge_rc.y + 10,
            44,
            22,
            if state.purge_on_uninstall { 1.0 } else { 0.0 },
            pal.danger,
            1.0,
        );
    }
    r.draw_text_ellipsis(
        purge_rc.x + 12,
        purge_rc.y + 6,
        purge_rc.x + purge_rc.w - 72,
        FontRole::UiBold,
        11,
        uni_t(lang, "Purge M0Config.ini & saved presets on uninstall"),
        pal.text_primary,
    );
    r.draw_text_ellipsis(
        purge_rc.x + 12,
        purge_rc.y + 23,
        purge_rc.x + purge_rc.w - 72,
        FontRole::UiReg,
        10,
        uni_t(lang, "When enabled, also deletes M0 INI preferences & custom preset profiles during build uninstall."),
        pal.text_muted,
    );
    state.hit_rects.push((purge_rc, HitId::TogglePurge));

    // Per-build uninstall row (for currently selected runtime in top bar)
    let active_rt = state.uni_runtime;
    let is_trainer = active_rt == RuntimeTarget::TrainerOnly;
    let is_installed = is_runtime_installed(state, active_rt);
    let build_row = UiRect::new(cx + 14, cy + 92, cw - 28, 48);
    let build_btn = UiRect::new(build_row.x + build_row.w - 196, build_row.y + 8, 182, 32);
    let can_uninst_build = !is_trainer && is_installed;
    let hov_ub = can_uninst_build && state.hover_id == HitId::UniUninstallRuntime(active_rt);
    {
        let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
        c.fill_rounded_rect(build_row.x, build_row.y, build_row.w, build_row.h, 8, pal.bg_well);
        c.stroke_rounded_rect(build_row.x, build_row.y, build_row.w, build_row.h, 8, pal.border_subtle);
        if can_uninst_build {
            c.fill_rounded_rect(
                build_btn.x,
                build_btn.y,
                build_btn.w,
                build_btn.h,
                8,
                if hov_ub { Rgba::new(248, 86, 86, 70) } else { Rgba::new(248, 86, 86, 38) },
            );
            c.stroke_rounded_rect(build_btn.x, build_btn.y, build_btn.w, build_btn.h, 8, pal.danger);
        } else {
            c.fill_rounded_rect(build_btn.x, build_btn.y, build_btn.w, build_btn.h, 8, Rgba::new(255, 255, 255, 10));
            c.stroke_rounded_rect(build_btn.x, build_btn.y, build_btn.w, build_btn.h, 8, pal.border_subtle);
        }
    }
    let build_title = if is_trainer {
        uni_t(lang, "Active Build: Trainer Only (No Installed DLL)").to_owned()
    } else {
        format!("{} {}", uni_t(lang, "Uninstall"), active_rt.full_label(state.hw.is_amd))
    };
    let build_sub = if is_trainer {
        uni_t(lang, "Trainer Only injects live into running processes — select Larp, Vodka, Bogdy, or LMB in the top bar to uninstall a build.").to_owned()
    } else if is_installed {
        format!("{} ({})", uni_t(lang, "Removes M0 proxy/mod DLL from this build and restores any preserved dxgi_chain.dll cleanly."), active_rt.short_label())
    } else {
        format!("{} — {}", active_rt.full_label(state.hw.is_amd), uni_t(lang, "Nothing to Uninstall"))
    };
    r.draw_text_ellipsis(build_row.x + 12, build_row.y + 8, build_btn.x - 12, FontRole::UiBold, 12, &build_title, pal.text_primary);
    r.draw_text_ellipsis(build_row.x + 12, build_row.y + 26, build_btn.x - 12, FontRole::UiReg, 10, &build_sub, pal.text_muted);

    let ub_lbl = if is_trainer {
        uni_t(lang, "Nothing to Uninstall").to_owned()
    } else {
        format!("{} {}", uni_t(lang, "Uninstall"), active_rt.short_label())
    };
    let ub_tw = r.measure(FontRole::UiBold, 11, &ub_lbl);
    r.draw_text_ellipsis(
        build_btn.x + ((build_btn.w - ub_tw) / 2).max(4),
        build_btn.y + 9,
        build_btn.x + build_btn.w - 4,
        FontRole::UiBold,
        11,
        &ub_lbl,
        if can_uninst_build { pal.danger } else { pal.text_muted },
    );
    if can_uninst_build {
        state.hit_rects.push((build_btn, HitId::UniUninstallRuntime(active_rt)));
    }

    // Complete launcher removal row
    let exe_row = UiRect::new(cx + 14, cy + 148, cw - 28, 48);
    let exe_btn = UiRect::new(exe_row.x + exe_row.w - 224, exe_row.y + 8, 210, 32);
    let hov_exe = state.hover_id == HitId::UniUninstallCompleteLauncher;
    {
        let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
        c.fill_rounded_rect(exe_row.x, exe_row.y, exe_row.w, exe_row.h, 8, Rgba::new(36, 16, 20, 235));
        c.stroke_rounded_rect(exe_row.x, exe_row.y, exe_row.w, exe_row.h, 8, with_alpha(pal.danger, 140));
        c.fill_rounded_rect(
            exe_btn.x,
            exe_btn.y,
            exe_btn.w,
            exe_btn.h,
            8,
            if hov_exe { Rgba::new(255, 96, 96, 255) } else { pal.danger },
        );
    }
    r.draw_text_ellipsis(
        exe_row.x + 12,
        exe_row.y + 8,
        exe_btn.x - 12,
        FontRole::UiBold,
        12,
        uni_t(lang, "Uninstall Complete Launcher EXE"),
        pal.danger,
    );
    r.draw_text_ellipsis(
        exe_row.x + 12,
        exe_row.y + 26,
        exe_btn.x - 12,
        FontRole::UiReg,
        10,
        uni_t(lang, "Uninstalls all detected builds, cleans %LOCALAPPDATA%\\M0ModMenu\\, and deletes M0-Universal-Launcher.exe."),
        pal.text_secondary,
    );
    let exe_lbl = uni_t(lang, "Uninstall Complete Launcher EXE");
    let exe_tw = r.measure(FontRole::UiBold, 11, exe_lbl);
    r.draw_text_ellipsis(
        exe_btn.x + ((exe_btn.w - exe_tw) / 2).max(4),
        exe_btn.y + 9,
        exe_btn.x + exe_btn.w - 4,
        FontRole::UiBold,
        11,
        exe_lbl,
        pal.text_primary,
    );
    state.hit_rects.push((exe_btn, HitId::UniUninstallCompleteLauncher));

    let content_bottom = cy + card3_h + state.uni_scroll_y;
    state.uni_max_scroll = (content_bottom - (y + h) + 20).max(0);
}

fn draw_sticky_launch_dock(r: &mut LauncherRenderer, state: &mut LauncherState, pal: &UniPalette) {
    let dy = UNI_H - UNI_DOCK_H;
    {
        let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
        c.fill_rect(0, dy, UNI_W, UNI_DOCK_H, pal.bg_topbar);
        c.fill_rect(0, dy, UNI_W, 1, pal.border_strong);
    }

    // Left: Build / SHA-256 Badge -> opens Activity Log
    let ver_rc = UiRect::new(14, dy + 12, 84, 40);
    {
        let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
        c.fill_rounded_rect(ver_rc.x, ver_rc.y, ver_rc.w, ver_rc.h, 8, pal.bg_elevated);
        c.stroke_rounded_rect(ver_rc.x, ver_rc.y, ver_rc.w, ver_rc.h, 8, pal.border_strong);
    }
    r.draw_text(ver_rc.x + 12, ver_rc.y + 6, ver_rc.x + ver_rc.w - 4, FontRole::MonoBold, 11, &format!("v{APP_VERSION}"), pal.text_primary);
    r.draw_text(ver_rc.x + 10, ver_rc.y + 22, ver_rc.x + ver_rc.w - 4, FontRole::MonoBold, 9, "SHA-256 OK", pal.success);
    state.hit_rects.push((ver_rc, HitId::BtnActivityLog));

    // Status + Runtime Chip + Live Preset Summary
    {
        let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
        c.fill_circle_aa(116.0, (dy + 22) as f32, 4.0, pal.success);
        c.fill_rounded_rect(236, dy + 13, 156, 19, 5, Rgba::new(255, 255, 255, 16));
    }
    let lang = state.language;
    let status_title = if let Some((ref msg, _, _)) = state.status_banner {
        msg.as_str()
    } else {
        uni_t(lang, "Ready to play")
    };
    r.draw_text_ellipsis(126, dy + 15, 230, FontRole::UiBold, 13, status_title, pal.text_primary);
    r.draw_text_ellipsis(
        242,
        dy + 16,
        388,
        FontRole::MonoBold,
        10,
        state.uni_runtime.dock_chip(state.hw.is_amd),
        pal.text_secondary,
    );

    let target_lbl = match state.uni_dock_target {
        0 => "Series S",
        2 => "PS5 Pro",
        _ => "Series X",
    };
    let summary = format!(
        "{}, {}, {}, {}×{} @ {}Hz",
        state.uni_preset.name(),
        target_lbl,
        universal_ops::format_setting_value(
            SettingId::UpscalerEngine,
            &state.uni_cfg,
            &state.hw,
            state.close_on_play,
        ),
        state.hw.display_w,
        state.hw.display_h,
        state.hw.display_hz
    );
    r.draw_text_ellipsis(112, dy + 37, 740, FontRole::UiReg, 11, &summary, pal.text_muted);

    // Quick Console Target Pills (Series S | Series X | PS5 Pro)
    let pill_x = 766;
    let pill_y = dy + 16;
    {
        let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
        c.fill_rounded_rect(pill_x, pill_y, 216, 32, 8, pal.bg_elevated);
        c.stroke_rounded_rect(pill_x, pill_y, 216, 32, 8, pal.border_strong);
    }
    for (idx, lbl) in ["Series S", "Series X", "PS5 Pro"].iter().enumerate() {
        let rc = UiRect::new(pill_x + 3 + (idx as i32) * 70, pill_y + 3, 68, 26);
        let active = state.uni_dock_target == idx as u8;
        {
            let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
            if active {
                c.fill_rounded_rect(rc.x, rc.y, rc.w, rc.h, 6, Rgba::new(255, 255, 255, 32));
            }
        }
        r.draw_text(
            rc.x + 10,
            rc.y + 6,
            rc.x + rc.w - 4,
            FontRole::UiBold,
            11,
            lbl,
            if active { pal.text_primary } else { pal.text_muted },
        );
        state.hit_rects.push((rc, HitId::UniDockTarget(idx as u8)));
    }

    // Slanted Primary PLAY Split Button
    let play_rc = UiRect::new(996, dy + 11, 148, 42);
    let split_rc = UiRect::new(1148, dy + 11, 38, 42);
    {
        let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
        fill_slanted_pill(&mut c, play_rc.x, play_rc.y, play_rc.w - 8, play_rc.h, 8, pal.accent);
        fill_slanted_pill(
            &mut c,
            split_rc.x,
            split_rc.y,
            split_rc.w - 8,
            split_rc.h,
            8,
            with_alpha(pal.accent, 220),
        );
    }
    let play_lbl = uni_t(lang, "▶  PLAY");
    let play_tw = r.measure(FontRole::Title, 15, play_lbl);
    r.draw_text_ellipsis(
        play_rc.x + ((play_rc.w - 8 - play_tw) / 2).max(12),
        play_rc.y + 12,
        play_rc.x + play_rc.w - 8,
        FontRole::Title,
        15,
        play_lbl,
        pal.text_on_accent,
    );
    r.draw_text(split_rc.x + 12, split_rc.y + 13, split_rc.x + split_rc.w - 2, FontRole::UiBold, 13, "▲", pal.text_on_accent);
    state.hit_rects.push((play_rc, HitId::UniPlayMain));
    state.hit_rects.push((split_rc, HitId::UniPlaySplit));
}

fn draw_launch_popover(r: &mut LauncherRenderer, state: &mut LauncherState, pal: &UniPalette) {
    let pw = 256;
    let ph = 204;
    let px = UNI_W - pw - 16;
    let py = UNI_H - UNI_DOCK_H - ph - 8;
    {
        let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
        c.fill_rounded_rect(px, py, pw, ph, 12, pal.bg_elevated);
        c.stroke_rounded_rect(px, py, pw, ph, 12, pal.border_strong);
    }
    r.draw_text(px + 14, py + 10, px + pw - 10, FontRole::MonoBold, 10, uni_t(state.language, "DIRECT LAUNCH MODE"), pal.text_muted);

    let opts = [
        (0u8, uni_t(state.language, "Series X • Full Pipeline"), "series-x"),
        (1u8, uni_t(state.language, "Series S • Max FPS"), "series-s"),
        (2u8, uni_t(state.language, "VODKA Launcher / Direct"), "vodka.exe"),
        (3u8, uni_t(state.language, "Trainer-Only Inject (F4)"), "no-gfx"),
        (4u8, uni_t(state.language, "Safe Launch Recovery"), "safe"),
    ];
    for (idx, (id, title, tag)) in opts.iter().enumerate() {
        let rc = UiRect::new(px + 8, py + 30 + (idx as i32) * 33, pw - 16, 30);
        let hover = state.hover_id == HitId::UniQuickLaunch(*id);
        {
            let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
            if hover {
                c.fill_rounded_rect(rc.x, rc.y, rc.w, rc.h, 7, pal.accent_soft);
            }
        }
        r.draw_text(rc.x + 10, rc.y + 8, rc.x + rc.w - 64, FontRole::UiBold, 11, title, pal.text_primary);
        r.draw_text_right(rc.x + rc.w - 8, rc.y + 9, rc.x + rc.w - 64, FontRole::MonoReg, 10, tag, pal.text_muted);
        state.hit_rects.push((rc, HitId::UniQuickLaunch(*id)));
    }
}

fn draw_uni_activity_drawer(r: &mut LauncherRenderer, state: &mut LauncherState, pal: &UniPalette) {
    let dh = (210.0 * state.drawer_t).round() as i32;
    if dh < 16 {
        return;
    }
    let dx = UNI_RAIL_W + 12;
    let dw = UNI_W - UNI_RAIL_W - 24;
    let dy = UNI_H - UNI_DOCK_H - dh - 8;
    {
        let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
        c.fill_rounded_rect(dx, dy, dw, dh, 12, Rgba::new(11, 13, 19, 248));
        c.stroke_rounded_rect(dx, dy, dw, dh, 12, pal.border_strong);
    }
    let lang = state.language;
    r.draw_text(dx + 14, dy + 10, dx + 320, FontRole::MonoBold, 11, uni_t(lang, ">_ M0 UNIVERSAL ACTIVITY LOG"), pal.accent);

    let copy_rc = UiRect::new(dx + dw - 150, dy + 7, 84, 22);
    let close_rc = UiRect::new(dx + dw - 58, dy + 7, 46, 22);
    {
        let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
        c.fill_rounded_rect(copy_rc.x, copy_rc.y, copy_rc.w, copy_rc.h, 6, pal.bg_elevated);
        c.fill_rounded_rect(close_rc.x, close_rc.y, close_rc.w, close_rc.h, 6, pal.bg_elevated);
    }
    r.draw_text_ellipsis(
        copy_rc.x + 10,
        copy_rc.y + 4,
        copy_rc.x + copy_rc.w - 4,
        FontRole::UiBold,
        10,
        if state.copied_log_until.is_some() { uni_t(lang, "Copied!") } else { uni_t(lang, "Copy Log") },
        pal.text_secondary,
    );
    r.draw_text_ellipsis(close_rc.x + 8, close_rc.y + 4, close_rc.x + close_rc.w - 4, FontRole::UiBold, 10, uni_t(lang, "Close"), pal.text_secondary);
    state.hit_rects.push((copy_rc, HitId::DrawerCopyLog));
    state.hit_rects.push((close_rc, HitId::DrawerClose));

    let max_lines = ((dh - 42) / 18).max(1) as usize;
    let start = state.logs.len().saturating_sub(max_lines + state.log_scroll);
    let end = state.logs.len().saturating_sub(state.log_scroll);
    let mut ly = dy + 36;
    for entry in &state.logs[start..end] {
        let col = match entry.severity {
            LogSeverity::Info => pal.text_secondary,
            LogSeverity::Success => pal.success,
            LogSeverity::Warn => pal.warning,
            LogSeverity::Error => pal.danger,
        };
        let line = format!("[{}] {}", entry.stamp, entry.text);
        r.draw_text_ellipsis(dx + 14, ly, dx + dw - 14, FontRole::MonoReg, 11, &line, col);
        ly += 18;
    }
}

fn draw_uni_uninstall_modal(r: &mut LauncherRenderer, state: &mut LauncherState, pal: &UniPalette) {
    {
        let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
        c.fill_rect(0, 0, UNI_W, UNI_H, Rgba::new(0, 0, 0, (185.0 * state.modal_t) as u8));
    }
    state.hit_rects.push((UiRect::new(0, 0, UNI_W, UNI_H), HitId::ModalBackdrop));

    let mw = 440;
    let mh = 180;
    let mx = (UNI_W - mw) / 2;
    let my = (UNI_H - mh) / 2;
    {
        let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
        c.fill_rounded_rect(mx, my, mw, mh, 14, pal.bg_elevated);
        c.stroke_rounded_rect(mx, my, mw, mh, 14, pal.danger);
    }
    let title = format!("Uninstall M0 from {}?", state.uni_runtime.full_label(state.hw.is_amd));
    r.draw_text_ellipsis(mx + 20, my + 18, mx + mw - 20, FontRole::UiBold, 15, &title, pal.text_primary);
    r.draw_text_ellipsis(
        mx + 20,
        my + 50,
        mx + mw - 20,
        FontRole::UiReg,
        11,
        "Removes M0 proxy/mod DLL from this build and restores any preserved dxgi_chain.dll cleanly.",
        pal.text_secondary,
    );
    let cancel_rc = UiRect::new(mx + mw - 234, my + mh - 50, 100, 34);
    let confirm_rc = UiRect::new(mx + mw - 124, my + mh - 50, 104, 34);
    {
        let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
        c.fill_rounded_rect(cancel_rc.x, cancel_rc.y, cancel_rc.w, cancel_rc.h, 8, pal.bg_surface);
        c.stroke_rounded_rect(cancel_rc.x, cancel_rc.y, cancel_rc.w, cancel_rc.h, 8, pal.border_strong);
        c.fill_rounded_rect(confirm_rc.x, confirm_rc.y, confirm_rc.w, confirm_rc.h, 8, pal.danger);
    }
    let c_lbl = uni_t(state.language, "Cancel");
    let c_tw = r.measure(FontRole::UiBold, 11, c_lbl);
    r.draw_text(cancel_rc.x + ((cancel_rc.w - c_tw) / 2).max(4), cancel_rc.y + 10, cancel_rc.x + cancel_rc.w - 4, FontRole::UiBold, 11, c_lbl, pal.text_primary);
    let u_lbl = uni_t(state.language, "Uninstall");
    let u_tw = r.measure(FontRole::UiBold, 11, u_lbl);
    r.draw_text(confirm_rc.x + ((confirm_rc.w - u_tw) / 2).max(4), confirm_rc.y + 10, confirm_rc.x + confirm_rc.w - 4, FontRole::UiBold, 11, u_lbl, pal.text_primary);
    state.hit_rects.push((cancel_rc, HitId::ModalCancelUninstall));
    state.hit_rects.push((confirm_rc, HitId::ModalConfirmUninstall));
}

fn draw_uni_uninstall_launcher_modal(
    r: &mut LauncherRenderer,
    state: &mut LauncherState,
    pal: &UniPalette,
) {
    let alpha = (195.0 * state.modal_t.max(0.85)).min(220.0) as u8;
    {
        let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
        c.fill_rect(0, 0, UNI_W, UNI_H, Rgba::new(0, 0, 0, alpha));
    }
    state.hit_rects.push((UiRect::new(0, 0, UNI_W, UNI_H), HitId::ModalBackdrop));

    let mw = 468;
    let mh = 196;
    let mx = (UNI_W - mw) / 2;
    let my = (UNI_H - mh) / 2;
    {
        let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
        c.fill_rounded_rect(mx, my, mw, mh, 14, pal.bg_elevated);
        c.stroke_rounded_rect(mx, my, mw, mh, 14, pal.danger);
    }
    let lang = state.language;
    r.draw_text(
        mx + 22,
        my + 20,
        mx + mw - 22,
        FontRole::UiBold,
        15,
        uni_t(lang, "Uninstall Complete Launcher EXE?"),
        pal.text_primary,
    );
    r.draw_text_ellipsis(
        mx + 22,
        my + 52,
        mx + mw - 22,
        FontRole::UiReg,
        11,
        uni_t(lang, "This will cleanly remove M0-Universal-Launcher.exe and its local launcher settings."),
        pal.text_secondary,
    );
    r.draw_text_ellipsis(
        mx + 22,
        my + 74,
        mx + mw - 22,
        FontRole::UiReg,
        11,
        uni_t(lang, "Your GTA VI game installations and save files will NOT be modified or deleted."),
        pal.text_muted,
    );

    let cancel_rc = UiRect::new(mx + mw - 278, my + mh - 52, 104, 34);
    let confirm_rc = UiRect::new(mx + mw - 164, my + mh - 52, 142, 34);
    {
        let mut c = CanvasBuf::new(&mut r.pixels, r.w, r.h);
        c.fill_rounded_rect(cancel_rc.x, cancel_rc.y, cancel_rc.w, cancel_rc.h, 8, pal.bg_surface);
        c.stroke_rounded_rect(cancel_rc.x, cancel_rc.y, cancel_rc.w, cancel_rc.h, 8, pal.border_strong);
        c.fill_rounded_rect(confirm_rc.x, confirm_rc.y, confirm_rc.w, confirm_rc.h, 8, pal.danger);
    }
    let cancel_lbl = uni_t(lang, "Cancel");
    let cancel_tw = r.measure(FontRole::UiBold, 11, cancel_lbl);
    r.draw_text(
        cancel_rc.x + ((cancel_rc.w - cancel_tw) / 2).max(4),
        cancel_rc.y + 10,
        cancel_rc.x + cancel_rc.w - 4,
        FontRole::UiBold,
        11,
        cancel_lbl,
        pal.text_primary,
    );
    let conf_lbl = uni_t(lang, "Uninstall Launcher");
    let conf_tw = r.measure(FontRole::UiBold, 11, conf_lbl);
    r.draw_text(
        confirm_rc.x + ((confirm_rc.w - conf_tw) / 2).max(4),
        confirm_rc.y + 10,
        confirm_rc.x + confirm_rc.w - 4,
        FontRole::UiBold,
        11,
        conf_lbl,
        pal.text_primary,
    );
    state.hit_rects.push((cancel_rc, HitId::ModalCancelUninstall));
    state.hit_rects.push((confirm_rc, HitId::ModalConfirmUninstallLauncher));
}
