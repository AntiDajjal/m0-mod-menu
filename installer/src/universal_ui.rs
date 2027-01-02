//! M0 Universal Launcher v3.1.0 — Native 32-bit BGRA 4-Zone Desktop Renderer.
//!
//! Adopts the visual hierarchy, layout, and UX interaction model of the M0 Universal v3.1.0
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
    draw_uni_nav_home, draw_uni_nav_keybinds, draw_uni_nav_saves, draw_uni_nav_settings,
    draw_uni_nav_tuning,
};
use crate::save_manager::{PortSavePermission, format_unix_timestamp};
use crate::ui_state::{
    HitId, LauncherState, LogSeverity, UNI_DOCK_H, UNI_INSPECT_W, UNI_RAIL_W, UNI_TOP_H, UiRect,
    UniversalTab,
};
use crate::universal_ops::{
    self, ALL_SETTINGS, ControlKind, FeatureCategory, FeatureStatus, GraphicsSubTab,
    PortUpdateState, RepoHostKind, RuntimeTarget, SettingId, Top5Preset, TuningSubTab,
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
            text_secondary: Rgba::new(222, 232, 248, 255),
            text_muted: Rgba::new(174, 188, 212, 255),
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
    state.hit_clip = None;
    let pal = UniPalette::for_hw(state.hw.is_amd);
    let (vw, vh) = state.uni_viewport();
    let inspect_w = if vw >= 1480 {
        320
    } else if vw >= 1320 {
        296
    } else {
        UNI_INSPECT_W
    };

    // 1. Base Canvas + Subtle Grid Mesh + Ambient Corner Glow
    {
        let mut c = r.canvas();
        c.fill_rect(0, 0, vw, vh, pal.bg_base);

        // Subtle 36px tactical grid mesh
        let grid_col = Rgba::new(255, 255, 255, 6);
        let mut gx = UNI_RAIL_W;
        while gx < vw {
            c.fill_rect(gx, UNI_TOP_H, 1, vh - UNI_TOP_H - UNI_DOCK_H, grid_col);
            gx += 36;
        }
        let mut gy = UNI_TOP_H;
        while gy < vh - UNI_DOCK_H {
            c.fill_rect(UNI_RAIL_W, gy, vw - UNI_RAIL_W, 1, grid_col);
            gy += 36;
        }

        // Soft ambient top-right accent glow & bottom-left violet glow
        c.fill_rounded_rect(vw - 380, UNI_TOP_H - 60, 420, 220, 110, with_alpha(pal.accent, 14));
        c.fill_rounded_rect(UNI_RAIL_W - 40, vh - 260, 360, 200, 100, with_alpha(pal.accent_secondary, 12));
    }

    let show_inspector = matches!(state.uni_tab, UniversalTab::Graphics | UniversalTab::Tuning);
    let admin_banner_h = if state.admin_banner_reason.is_some() { 48 } else { 0 };
    let main_x = UNI_RAIL_W;
    let main_y = UNI_TOP_H + admin_banner_h;
    let main_w = if show_inspector {
        vw - UNI_RAIL_W - inspect_w
    } else {
        vw - UNI_RAIL_W
    };
    let main_h = (vh - main_y - UNI_DOCK_H).max(120);

    // 2. Main Scrollable Workspace (hit_clip prevents scrolled-away controls from leaking clicks!)
    state.hit_clip = Some(UiRect::new(main_x, main_y, main_w, main_h));
    match state.uni_tab {
        UniversalTab::Home => draw_home_view(r, state, &pal, main_x, main_y, main_w, main_h),
        UniversalTab::Graphics => {
            draw_settings_view(r, state, &pal, main_x, main_y, main_w, main_h, false)
        }
        UniversalTab::Tuning => {
            draw_settings_view(r, state, &pal, main_x, main_y, main_w, main_h, true)
        }
        UniversalTab::Saves => draw_saves_view(r, state, &pal, main_x, main_y, main_w, main_h),
        UniversalTab::Keybinds => draw_keybinds_view(r, state, &pal, main_x, main_y, main_w, main_h),
        UniversalTab::Settings => {
            draw_settings_tab_view(r, state, &pal, main_x, main_y, main_w, main_h)
        }
    }
    state.hit_clip = None;

    // 3. Right Contextual Inspector (on Graphics & Tuning tabs)
    if show_inspector {
        draw_right_inspector(
            r,
            state,
            &pal,
            vw - inspect_w,
            main_y,
            inspect_w,
            main_h,
        );
    }

    // 3b. Administrator Rights Required Banner (painted above scrolled content, below Top Bar)
    if state.admin_banner_reason.is_some() {
        draw_admin_rights_banner(r, state, &pal, UNI_RAIL_W, UNI_TOP_H, vw - UNI_RAIL_W, admin_banner_h);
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

    // 8b. 9-Port Upstream Switcher Popover (below Top Command Bar)
    if state.uni_port_picker_open {
        draw_port_picker_popover(r, state, &pal);
    }

    // 9. Confirm Uninstall Modals (Complete Launcher EXE or Active Port)
    if state.confirm_uninstall_launcher_open {
        draw_uni_uninstall_launcher_modal(r, state, &pal);
    } else if state.modal_t > 0.01 {
        draw_uni_uninstall_modal(r, state, &pal);
    }

    // Outer 1px crisp window frame
    {
        let mut c = r.canvas();
        c.stroke_rounded_rect(0, 0, vw, vh, 0, Rgba::new(255, 255, 255, 24));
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
    state.push_hit(UiRect::new(x, y, w, h), HitId::None);
    let bx = x + 16;
    let by = y + 6;
    let bw = w - 32;
    let bh = h - 10;
    let btn_dismiss = UiRect::new(bx + bw - 78, by + 5, 68, bh - 10);
    let btn_uac = UiRect::new(btn_dismiss.x - 184, by + 5, 176, bh - 10);
    let hov_uac = state.hover_id == HitId::UniRestartAsAdmin;
    let hov_dis = state.hover_id == HitId::UniDismissAdminBanner;

    {
        let mut c = r.canvas();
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

    state.push_hit(btn_uac, HitId::UniRestartAsAdmin);
    state.push_hit(btn_dismiss, HitId::UniDismissAdminBanner);
}

fn is_runtime_installed(state: &LauncherState, rt: RuntimeTarget) -> bool {
    match rt.port_index() {
        Some(idx) => state.uni_installed[idx],
        None => true,
    }
}

fn count_available_port_updates(state: &LauncherState) -> usize {
    state.port_updates.iter().filter(|u| u.can_update()).count()
}

fn draw_port_picker_popover(r: &mut LauncherRenderer, state: &mut LauncherState, pal: &UniPalette) {
    let lang = state.language;
    let px = 198;
    let py = UNI_TOP_H + 4;
    let pw = 574;
    let rows = ((RuntimeTarget::ALL.len() + 2) / 3) as i32;
    let ph = 58 + rows * 65;
    state.push_hit(UiRect::new(px, py, pw, ph), HitId::None);
    {
        let mut c = r.canvas();
        // Subtle drop shadow + panel frame
        c.fill_rounded_rect(px + 2, py + 4, pw, ph, 12, Rgba::new(0, 0, 0, 145));
        c.fill_rounded_rect(px, py, pw, ph, 12, Rgba::new(17, 21, 31, 252));
        c.stroke_rounded_rect(px, py, pw, ph, 12, pal.border_strong);
        c.fill_rect(px + 12, py + 40, pw - 24, 1, pal.border_subtle);
    }
    let picker_title = format!("Select GTA VI Port / Build ({})", RuntimeTarget::ALL.len());
    r.draw_text_ellipsis(
        px + 14,
        py + 12,
        px + pw - 160,
        FontRole::UiBold,
        13,
        &picker_title,
        pal.text_primary,
    );
    let chk_lbl = uni_t(lang, "↻ Check All Repos");
    let chk_w = (r.measure(FontRole::UiBold, 10, chk_lbl) + 18).clamp(112, 152);
    let chk_rc = UiRect::new(px + pw - chk_w - 12, py + 8, chk_w, 24);
    let chk_hov = state.hover_id == HitId::UniCheckPortUpdates;
    {
        let mut c = r.canvas();
        c.fill_rounded_rect(
            chk_rc.x,
            chk_rc.y,
            chk_rc.w,
            chk_rc.h,
            6,
            if chk_hov { pal.accent } else { pal.accent_soft },
        );
        c.stroke_rounded_rect(chk_rc.x, chk_rc.y, chk_rc.w, chk_rc.h, 6, with_alpha(pal.accent, 155));
    }
    let ctw = r.measure(FontRole::UiBold, 10, chk_lbl);
    r.draw_text_ellipsis(
        chk_rc.x + ((chk_rc.w - ctw) / 2).max(4),
        chk_rc.y + 6,
        chk_rc.x + chk_rc.w - 4,
        FontRole::UiBold,
        10,
        chk_lbl,
        if chk_hov { pal.text_on_accent } else { pal.accent },
    );
    state.push_hit(chk_rc, HitId::UniCheckPortUpdates);

    let tile_w = 176;
    let tile_h = 56;
    let gx = 10;
    let gy = 9;
    let start_x = px + 13;
    let start_y = py + 50;
    for (i, &rt) in RuntimeTarget::ALL.iter().enumerate() {
        let col_i = (i % 3) as i32;
        let row_i = (i / 3) as i32;
        let tx = start_x + col_i * (tile_w + gx);
        let ty = start_y + row_i * (tile_h + gy);
        let rc = UiRect::new(tx, ty, tile_w, tile_h);
        let active = state.uni_runtime == rt;
        let hover = state.hover_id == HitId::UniRuntime(rt);
        let installed = is_runtime_installed(state, rt);
        let detected = rt == RuntimeTarget::TrainerOnly || state.uni_paths.get(rt).is_some();
        let upd_state = rt.port_index().map(|idx| &state.port_updates[idx]);
        let has_upd = upd_state.map(|u| u.can_update()).unwrap_or(false);
        let (dot_col, badge_txt, badge_col) = if rt == RuntimeTarget::TrainerOnly {
            (pal.accent, "F4", pal.accent)
        } else if has_upd {
            (pal.warning, uni_t(lang, "UPD!"), pal.warning)
        } else if installed {
            (pal.success, uni_t(lang, "M0 OK"), pal.success)
        } else if detected {
            (pal.warning, uni_t(lang, "FOUND"), pal.warning)
        } else {
            (pal.text_muted, uni_t(lang, "MISSING"), pal.text_muted)
        };
        {
            let mut c = r.canvas();
            let bg = if active {
                pal.accent_soft
            } else if hover {
                pal.bg_elevated
            } else {
                pal.bg_well
            };
            let bd = if active {
                pal.accent
            } else if has_upd {
                with_alpha(pal.warning, 165)
            } else if hover {
                pal.border_strong
            } else {
                pal.border_subtle
            };
            c.fill_rounded_rect(tx, ty, tile_w, tile_h, 8, bg);
            c.stroke_rounded_rect(tx, ty, tile_w, tile_h, 8, bd);
            c.fill_circle_aa((tx + 12) as f32, (ty + 17) as f32, 3.3, dot_col);
        }
        let bw = (r.measure(FontRole::MonoBold, 8, badge_txt) + 10).clamp(32, 62);
        let bx = tx + tile_w - bw - 8;
        r.draw_text_ellipsis(
            tx + 21,
            ty + 10,
            bx - 4,
            FontRole::UiBold,
            12,
            rt.short_label(),
            if active { pal.accent } else { pal.text_primary },
        );
        r.draw_text_right(tx + tile_w - 8, ty + 12, bx, FontRole::MonoBold, 8, badge_txt, badge_col);
        let repo = universal_ops::port_upstream_repo(rt);
        let can_fresh_dl = !detected && repo.host_kind != RepoHostKind::None;
        let sub_line = if rt == RuntimeTarget::TrainerOnly {
            "Live Process Injector".to_owned()
        } else if let Some(u) = upd_state {
            let st = u.short_status();
            if st.is_empty() || matches!(u, PortUpdateState::Idle) {
                if can_fresh_dl {
                    format!("{} • {}", uni_t(lang, "Downloadable"), repo.display_repo)
                } else {
                    repo.display_repo.to_owned()
                }
            } else {
                st
            }
        } else {
            repo.display_repo.to_owned()
        };
        let sub_col = if has_upd {
            pal.warning
        } else if matches!(upd_state, Some(PortUpdateState::UpToDate { .. } | PortUpdateState::Installed { .. })) {
            pal.success
        } else if can_fresh_dl {
            pal.accent
        } else {
            pal.text_muted
        };
        r.draw_text_ellipsis(tx + 10, ty + 32, tx + tile_w - 8, FontRole::MonoReg, 9, &sub_line, sub_col);
        state.push_hit(rc, HitId::UniRuntime(rt));
    }
}

fn draw_top_command_bar(
    r: &mut LauncherRenderer,
    state: &mut LauncherState,
    pal: &UniPalette,
    draw_search_text: bool,
) {
    let (vw, _) = state.uni_viewport();
    state.push_hit(UiRect::new(0, 0, vw, UNI_TOP_H), HitId::TitleDrag);
    {
        let mut c = r.canvas();
        c.fill_rect(0, 0, vw, UNI_TOP_H, pal.bg_topbar);
        c.fill_rect(0, UNI_TOP_H - 1, vw, 1, pal.border_subtle);

        // Soft ambient glow behind the real M0 logo
        c.fill_circle_aa(38.0, 27.0, 22.0, with_alpha(pal.accent, 26));
        // Vertical divider
        c.fill_rect(192, 12, 1, 30, pal.border_subtle);
    }

    // Real embedded M0 Logo (56x30)
    r.draw_m0_logo_scaled(10, 12, 56, 30);

    // Brand text (dynamically spaced so M0 UNIVERSAL and version badge never overlap)
    let brand_lbl = "M0 UNIVERSAL";
    let brand_w = r.measure(FontRole::UiBold, 10, brand_lbl);
    let short_ver = format!(
        "v{}",
        APP_VERSION
            .rsplit_once('.')
            .map(|(maj_min, _)| maj_min)
            .unwrap_or(APP_VERSION)
    );
    let vpill_w = (r.measure(FontRole::MonoBold, 9, &short_ver) + 10).clamp(32, 44);
    let vpill_x = (70 + brand_w + 4).min(190 - vpill_w).max(146);
    r.draw_text_ellipsis(70, 12, vpill_x - 4, FontRole::UiBold, 10, brand_lbl, pal.text_primary);
    {
        let mut c = r.canvas();
        c.fill_rounded_rect(vpill_x, 11, vpill_w, 16, 4, pal.accent_soft);
        c.stroke_rounded_rect(vpill_x, 11, vpill_w, 16, 4, with_alpha(pal.accent, 110));
    }
    let lang = state.language;
    let vp_tw = r.measure(FontRole::MonoBold, 9, &short_ver);
    r.draw_text(
        vpill_x + ((vpill_w - vp_tw) / 2).max(2),
        13,
        vpill_x + vpill_w - 2,
        FontRole::MonoBold,
        9,
        &short_ver,
        pal.accent,
    );
    r.draw_text_ellipsis(
        70,
        29,
        190,
        FontRole::UiReg,
        10,
        uni_t(lang, "Unified Mod Platform"),
        pal.text_muted,
    );

    // Compact 9-Port Active Selector + Quick Check Updates pill (fits cleanly beside search box)
    let sw_x = 198;
    let sw_y = 9;
    let sw_h = 36;
    let pick_w = 220;
    let upd_btn_w = 100;
    let pick_rc = UiRect::new(sw_x, sw_y, pick_w, sw_h);
    let chk_rc = UiRect::new(sw_x + pick_w + 6, sw_y, upd_btn_w, sw_h);
    let active_rt = state.uni_runtime;
    let active_inst = is_runtime_installed(state, active_rt);
    let active_det = active_rt == RuntimeTarget::TrainerOnly || state.uni_paths.get(active_rt).is_some();
    let pick_hov = state.hover_id == HitId::UniTogglePortPicker || state.uni_port_picker_open;
    let chk_hov = state.hover_id == HitId::UniCheckPortUpdates;
    let avail_updates = count_available_port_updates(state);
    let any_checking = state.port_updates.iter().any(|u| matches!(u, PortUpdateState::Checking));
    let dot_col = if active_inst && active_rt != RuntimeTarget::TrainerOnly {
        pal.success
    } else if active_det && active_rt != RuntimeTarget::TrainerOnly {
        pal.warning
    } else {
        pal.accent
    };
    {
        let mut c = r.canvas();
        c.fill_rounded_rect(
            pick_rc.x,
            pick_rc.y,
            pick_rc.w,
            pick_rc.h,
            9,
            if pick_hov { pal.bg_elevated } else { pal.bg_surface },
        );
        c.stroke_rounded_rect(
            pick_rc.x,
            pick_rc.y,
            pick_rc.w,
            pick_rc.h,
            9,
            if state.uni_port_picker_open || pick_hov { pal.accent } else { pal.border_strong },
        );
        c.fill_circle_aa((pick_rc.x + 14) as f32, (pick_rc.y + 18) as f32, 3.8, dot_col);
        // Quick count pill inside selector
        c.fill_rounded_rect(pick_rc.x + pick_rc.w - 46, pick_rc.y + 9, 24, 18, 5, Rgba::new(255, 255, 255, 18));

        let chk_bg = if avail_updates > 0 {
            Rgba::new(251, 180, 36, if chk_hov { 54 } else { 32 })
        } else if chk_hov {
            pal.bg_elevated
        } else {
            pal.bg_surface
        };
        let chk_bd = if avail_updates > 0 {
            pal.warning
        } else if any_checking {
            pal.accent
        } else {
            pal.border_strong
        };
        c.fill_rounded_rect(chk_rc.x, chk_rc.y, chk_rc.w, chk_rc.h, 9, chk_bg);
        c.stroke_rounded_rect(chk_rc.x, chk_rc.y, chk_rc.w, chk_rc.h, 9, chk_bd);
    }
    r.draw_text_ellipsis(
        pick_rc.x + 25,
        pick_rc.y + 10,
        pick_rc.x + pick_rc.w - 52,
        FontRole::UiBold,
        12,
        active_rt.full_label(state.hw.is_amd),
        pal.text_primary,
    );
    let cnt_lbl = format!("{}", RuntimeTarget::ALL.len());
    r.draw_text(
        pick_rc.x + pick_rc.w - 38,
        pick_rc.y + 12,
        pick_rc.x + pick_rc.w - 24,
        FontRole::MonoBold,
        9,
        &cnt_lbl,
        pal.text_secondary,
    );
    r.draw_text(
        pick_rc.x + pick_rc.w - 17,
        pick_rc.y + 11,
        pick_rc.x + pick_rc.w - 5,
        FontRole::UiBold,
        11,
        if state.uni_port_picker_open { "▴" } else { "▾" },
        pal.text_muted,
    );
    let chk_txt = if any_checking {
        uni_t(lang, "Checking...").to_owned()
    } else if avail_updates > 0 {
        format!("{avail_updates} {}", uni_t(lang, "UPD!"))
    } else {
        uni_t(lang, "↻ Ports").to_owned()
    };
    let chk_col = if avail_updates > 0 {
        pal.warning
    } else if any_checking {
        pal.accent
    } else {
        pal.text_secondary
    };
    let chk_tw = r.measure(FontRole::UiBold, 11, &chk_txt);
    r.draw_text_ellipsis(
        chk_rc.x + ((chk_rc.w - chk_tw) / 2).max(4),
        chk_rc.y + 11,
        chk_rc.x + chk_rc.w - 4,
        FontRole::UiBold,
        11,
        &chk_txt,
        chk_col,
    );
    state.push_hit(pick_rc, HitId::UniTogglePortPicker);
    state.push_hit(chk_rc, HitId::UniCheckPortUpdates);

    // Responsive Global Setting Search box (matches native EDIT control `state.uni_search_rect()`)
    let s_rc = state.uni_search_rect();
    {
        let mut c = r.canvas();
        c.fill_rounded_rect(
            s_rc.x - 18,
            s_rc.y - 2,
            s_rc.w + 38,
            s_rc.h + 4,
            8,
            pal.bg_surface,
        );
        let border = if !state.uni_search.is_empty() {
            pal.accent
        } else {
            pal.border_strong
        };
        c.stroke_rounded_rect(
            s_rc.x - 18,
            s_rc.y - 2,
            s_rc.w + 38,
            s_rc.h + 4,
            8,
            border,
        );
        // Magnifier circle
        c.stroke_rounded_rect(s_rc.x - 12, s_rc.y + 6, 9, 9, 4, pal.text_muted);
    }
    if draw_search_text {
        if state.uni_search.is_empty() {
            r.draw_text_ellipsis(
                s_rc.x + 2,
                s_rc.y + 5,
                s_rc.x + s_rc.w,
                FontRole::UiReg,
                11,
                uni_t(lang, "Find a setting, env, or DLL..."),
                pal.text_muted,
            );
        } else {
            r.draw_text_ellipsis(
                s_rc.x + 2,
                s_rc.y + 5,
                s_rc.x + s_rc.w - 6,
                FontRole::UiMed,
                11,
                &state.uni_search,
                pal.text_primary,
            );
        }
    }
    if !state.uni_search.is_empty() {
        let clr_rc = UiRect::new(s_rc.x + s_rc.w, s_rc.y + 2, 18, 22);
        r.draw_text(clr_rc.x + 5, clr_rc.y + 4, clr_rc.x + 18, FontRole::UiBold, 12, "×", pal.text_secondary);
        state.push_hit(clr_rc, HitId::UniSearchClear);
    }

    // Right-anchored cluster (matches `state.uni_search_rect()` math exactly)
    let min_rc = UiRect::new(vw - 88, 12, 24, 28);
    let max_rc = UiRect::new(vw - 60, 12, 24, 28);
    let cls_rc = UiRect::new(vw - 32, 12, 24, 28);
    let upd_w = 104;
    let upd_x = min_rc.x - upd_w - 8;
    let prof_w = 80;
    let prof_x = upd_x - prof_w - 6;
    let hw_w = if vw >= 1440 { 180 } else { 146 };
    let hw_x = prof_x - hw_w - 6;

    // Real Hardware Badge (GPU + VRAM)
    {
        let mut c = r.canvas();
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
        19,
        hw_x + hw_w - 6,
        FontRole::UiBold,
        11,
        &gpu_badge,
        pal.text_primary,
    );

    // Profile Selector Pill
    let prof_rc = UiRect::new(prof_x, 12, prof_w, 30);
    let prof_hover = state.hover_id == HitId::UniProfileCycle;
    {
        let mut c = r.canvas();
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
    r.draw_text_ellipsis(prof_x + 9, 19, prof_x + prof_w - 15, FontRole::UiMed, 11, prof_lbl, pal.text_primary);
    r.draw_text(prof_x + prof_w - 13, 20, prof_x + prof_w - 4, FontRole::UiBold, 10, "▾", pal.text_muted);
    state.push_hit(prof_rc, HitId::UniProfileCycle);

    // Clean Update Status Pill (Check OTA / v4.1.0 OK / Update!)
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
        let mut c = r.canvas();
        c.fill_rounded_rect(upd_x, 12, upd_w, 30, 14, upd_bg);
        c.stroke_rounded_rect(upd_x, 12, upd_w, 30, 14, upd_bd);
        c.fill_circle_aa((upd_x + 12) as f32, 27.0, 2.8, upd_col);
    }
    r.draw_text_ellipsis(upd_x + 20, 20, upd_x + upd_w - 6, FontRole::UiBold, 10, &upd_txt, upd_col);
    state.push_hit(upd_rc, HitId::BtnUpdatePill);

    // Window Minimize, Maximize/Restore & Close buttons
    {
        let mut c = r.canvas();
        if state.hover_id == HitId::BtnMinimize {
            c.fill_rounded_rect(min_rc.x, min_rc.y, min_rc.w, min_rc.h, 6, Rgba::new(255, 255, 255, 26));
        }
        if state.hover_id == HitId::BtnMaximize {
            c.fill_rounded_rect(max_rc.x, max_rc.y, max_rc.w, max_rc.h, 6, Rgba::new(255, 255, 255, 26));
        }
        if state.hover_id == HitId::BtnClose {
            c.fill_rounded_rect(cls_rc.x, cls_rc.y, cls_rc.w, cls_rc.h, 6, pal.danger);
        }
        // Crisp vector maximize/restore glyph
        let mg = if state.hover_id == HitId::BtnMaximize {
            pal.text_primary
        } else {
            pal.text_secondary
        };
        if state.is_maximized {
            c.stroke_rounded_rect(max_rc.x + 8, max_rc.y + 8, 9, 9, 1, mg);
            c.fill_rect(max_rc.x + 6, max_rc.y + 10, 9, 9, if state.hover_id == HitId::BtnMaximize { Rgba::new(40, 46, 60, 255) } else { pal.bg_topbar });
            c.stroke_rounded_rect(max_rc.x + 6, max_rc.y + 10, 9, 9, 1, mg);
        } else {
            c.stroke_rounded_rect(max_rc.x + 7, max_rc.y + 9, 10, 10, 1, mg);
        }
    }
    r.draw_text(min_rc.x + 7, min_rc.y + 5, min_rc.x + 20, FontRole::UiBold, 13, "–", pal.text_primary);
    r.draw_text(
        cls_rc.x + 7,
        cls_rc.y + 5,
        cls_rc.x + 20,
        FontRole::UiBold,
        13,
        "×",
        pal.text_primary,
    );
    state.push_hit(min_rc, HitId::BtnMinimize);
    state.push_hit(max_rc, HitId::BtnMaximize);
    state.push_hit(cls_rc, HitId::BtnClose);
}

fn draw_left_rail(r: &mut LauncherRenderer, state: &mut LauncherState, pal: &UniPalette) {
    let (_, vh) = state.uni_viewport();
    let rail_y = UNI_TOP_H;
    let rail_h = (vh - UNI_TOP_H - UNI_DOCK_H).max(300);
    state.push_hit(UiRect::new(0, rail_y, UNI_RAIL_W, rail_h), HitId::None);
    {
        let mut c = r.canvas();
        c.fill_rect(0, rail_y, UNI_RAIL_W, rail_h, pal.bg_rail);
        c.fill_rect(UNI_RAIL_W - 1, rail_y, 1, rail_h, pal.border_subtle);
    }

    for (idx, &tab) in UniversalTab::ALL.iter().enumerate() {
        let bx = 4;
        let by = rail_y + 8 + (idx as i32) * 48;
        let bw = UNI_RAIL_W - 8;
        let bh = 42;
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
            let mut c = r.canvas();
            if active {
                c.fill_rounded_rect(bx, by, bw, bh, 11, pal.accent_soft);
                c.stroke_rounded_rect(bx, by, bw, bh, 11, with_alpha(pal.accent, 115));
                c.draw_glow_left_bar(0, by + 7, bh - 14, pal.accent);
            } else if hover {
                c.fill_rounded_rect(bx, by, bw, bh, 11, Rgba::new(255, 255, 255, 18));
            }
            let icx = (bx + bw / 2) as f32;
            let icy = (by + 15) as f32;
            match tab {
                UniversalTab::Home => draw_uni_nav_home(&mut c, icx, icy, col),
                UniversalTab::Graphics => draw_uni_nav_graphics(&mut c, icx, icy, col),
                UniversalTab::Tuning => draw_uni_nav_tuning(&mut c, icx, icy, col),
                UniversalTab::Saves => draw_uni_nav_saves(&mut c, icx, icy, col),
                UniversalTab::Keybinds => draw_uni_nav_keybinds(&mut c, icx, icy, col),
                UniversalTab::Settings => draw_uni_nav_settings(&mut c, icx, icy, col),
            }
        }

        let lbl = uni_t(state.language, tab.short_label());
        let lw_ink = (r.measure(FontRole::UiBold, 8, lbl) - 4).max(0);
        let lx = bx + ((bw - lw_ink) / 2).max(2);
        r.draw_text_ellipsis(
            lx,
            by + 27,
            bx + bw - 1,
            FontRole::UiBold,
            8,
            lbl,
            col,
        );
        state.push_hit(rc, HitId::UniNav(tab));
    }

    // Bottom Quick Links: Official Discord Clyde, Official Buy Me a Coffee Cup, Language Globe + tag, Terminal
    let foot_y = (rail_y + rail_h - 196).max(rail_y + 296);
    {
        let mut c = r.canvas();
        c.fill_rect(12, foot_y - 10, UNI_RAIL_W - 24, 1, pal.border_subtle);
    }

    // 1. Official Discord Clyde Logo Tile (dark indigo tile so blurple mark + white eyes pop)
    let dc_rc = UiRect::new(13, foot_y, 42, 36);
    let dc_hov = state.hover_id == HitId::BtnJoinDiscord;
    {
        let mut c = r.canvas();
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
    state.push_hit(dc_rc, HitId::BtnJoinDiscord);

    // 2. Official Buy Me a Coffee Logo Tile (dark warm tile so yellow/white/black cup pops)
    let bmac_rc = UiRect::new(13, foot_y + 46, 42, 36);
    let bmac_hov = state.hover_id == HitId::BtnSupportCreator;
    {
        let mut c = r.canvas();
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
    state.push_hit(bmac_rc, HitId::BtnSupportCreator);

    // 3. World Globe + Corner Language Pill Tile (EN / TR / 中)
    let lang_rc = UiRect::new(13, foot_y + 92, 42, 36);
    let lang_hov = state.hover_id == HitId::UniLangCycle;
    let lang_tag = match state.language {
        Language::English => "EN",
        Language::Turkish => "TR",
        Language::Chinese => "中",
    };
    {
        let mut c = r.canvas();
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
        let px = lang_rc.x + lang_rc.w - pill_w + 1;
        let py = lang_rc.y + lang_rc.h - 13;
        c.fill_rounded_rect(px, py, pill_w, 13, 4, pal.bg_rail);
        c.stroke_rounded_rect(px, py, pill_w, 13, 4, if lang_hov { pal.accent } else { pal.border_strong });
    }
    {
        let pill_w = if state.language == Language::Chinese { 16 } else { 20 };
        let px = lang_rc.x + lang_rc.w - pill_w + 1;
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
    state.push_hit(lang_rc, HitId::UniLangCycle);

    // 4. Terminal Console Window + Non-Overlapping Count Badge Tile
    let log_rc = UiRect::new(13, foot_y + 142, 42, 36);
    let log_hov = state.hover_id == HitId::BtnActivityLog;
    let log_cnt_str = if state.logs.is_empty() {
        None
    } else {
        Some(state.logs.len().min(99).to_string())
    };
    {
        let mut c = r.canvas();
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
            let bx = log_rc.x + log_rc.w - bw + 3;
            let by = log_rc.y - 3;
            c.fill_rounded_rect(bx - 1, by - 1, bw + 2, 16, 8, pal.bg_rail);
            c.fill_rounded_rect(bx, by, bw, 14, 7, pal.accent);
        }
    }
    if let Some(ref cnt) = log_cnt_str {
        let bw = if cnt.len() >= 2 { 20 } else { 15 };
        let bx = log_rc.x + log_rc.w - bw + 3;
        let by = log_rc.y - 3;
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
    state.push_hit(log_rc, HitId::BtnActivityLog);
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
        let active = !state.uni_stock_zero_intervention && state.uni_preset == preset;
        let hover = state.hover_id == HitId::UniPreset(preset);

        {
            let mut c = r.canvas();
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
        state.push_hit(rc, HitId::UniPreset(preset));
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
        let mut c = r.canvas();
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
    let gfx_lbl = uni_t(lang, "◈ Fine-Tune Graphics");
    let fix_lbl = uni_t(lang, "⚡ Fix & Install All Runtimes");
    let fix_w = (r.measure(FontRole::UiBold, 11, fix_lbl) + 24).clamp(228, 276);
    let gfx_w = (r.measure(FontRole::UiBold, 11, gfx_lbl) + 24).clamp(162, 214);
    let btn_fix = UiRect::new(cx + cw - fix_w, cy + 10, fix_w, 34);
    let btn_gfx = UiRect::new(btn_fix.x - gfx_w - 10, cy + 10, gfx_w, 34);
    let hov_gfx = state.hover_id == HitId::UniNav(UniversalTab::Graphics);
    let hov_fix = state.hover_id == HitId::UniOneClickFixAll;
    {
        let mut c = r.canvas();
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
    state.push_hit(btn_gfx, HitId::UniNav(UniversalTab::Graphics));
    state.push_hit(btn_fix, HitId::UniOneClickFixAll);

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
    cy += 22;

    // Port Quick Switcher Strip (all targets immediately visible in 1 click on Home)
    let strip_gap = 6;
    let n_rt = RuntimeTarget::ALL.len() as i32;
    let strip_pw = (cw - strip_gap * (n_rt - 1)) / n_rt;
    let strip_h = 30;
    let strip_x0 = cx + (cw - (strip_pw * n_rt + strip_gap * (n_rt - 1))) / 2;
    for (i, &rt) in RuntimeTarget::ALL.iter().enumerate() {
        let px = strip_x0 + (i as i32) * (strip_pw + strip_gap);
        let rc = UiRect::new(px, cy, strip_pw, strip_h);
        let active = active_rt == rt;
        let hover = state.hover_id == HitId::UniRuntime(rt);
        let inst = is_runtime_installed(state, rt);
        let det = rt == RuntimeTarget::TrainerOnly || state.uni_paths.get(rt).is_some();
        let has_upd = rt.port_index().map(|idx| state.port_updates[idx].can_update()).unwrap_or(false);
        {
            let mut c = r.canvas();
            let bg = if active {
                pal.accent
            } else if hover {
                pal.bg_elevated
            } else {
                pal.bg_surface
            };
            let bd = if active {
                pal.accent
            } else if has_upd {
                with_alpha(pal.warning, 165)
            } else if hover {
                pal.border_strong
            } else {
                pal.border_subtle
            };
            c.fill_rounded_rect(px, cy, strip_pw, strip_h, 7, bg);
            c.stroke_rounded_rect(px, cy, strip_pw, strip_h, 7, bd);
            if !active {
                let dcol = if rt == RuntimeTarget::TrainerOnly {
                    pal.accent
                } else if has_upd {
                    pal.warning
                } else if inst {
                    pal.success
                } else if det {
                    pal.warning
                } else {
                    Rgba::new(255, 255, 255, 55)
                };
                c.fill_circle_aa((px + 10) as f32, (cy + strip_h / 2) as f32, 2.7, dcol);
                if has_upd {
                    c.fill_circle_aa((px + strip_pw - 8) as f32, (cy + 7) as f32, 2.6, pal.warning);
                }
            }
        }
        let lbl = rt.short_label();
        let col = if active {
            pal.text_on_accent
        } else if hover || inst || det {
            pal.text_primary
        } else {
            pal.text_muted
        };
        let lw = r.measure(FontRole::UiBold, 10, lbl);
        let lx = if active {
            px + ((strip_pw - lw) / 2).max(4)
        } else {
            px + 17 + ((strip_pw - 24 - lw) / 2).max(0)
        };
        r.draw_text_ellipsis(lx, cy + 8, px + strip_pw - 5, FontRole::UiBold, 10, lbl, col);
        state.push_hit(rc, HitId::UniRuntime(rt));
    }
    cy += strip_h + 10;

    // 4-Card Real Hardware Telemetry Strip
    let card_gap = 12;
    let card_w = (cw - card_gap * 3) / 4;
    let card_h = 70;
    let dlss5_st = universal_ops::build_dlss5_status(
        active_rt,
        &state.uni_cfg,
        &state.hw,
        state.bogdy_amd_only_engine,
    );
    let gpu_pill = match dlss5_st {
        universal_ops::BuildDlss5Status::Enabled => "DLSS 5 ON",
        universal_ops::BuildDlss5Status::Disabled => "DLSS 5 OFF",
        universal_ops::BuildDlss5Status::UnsupportedBuild => "DLSS 5 N/A",
        universal_ops::BuildDlss5Status::NonNvidiaGpu => {
            if state.hw.is_amd {
                "AMD FSR 4"
            } else {
                "XeSS"
            }
        }
    };
    let cards = [
        (
            uni_t(lang, "GPU PIPELINE"),
            gpu_pill,
            format!("{} • {}GB", state.hw.short_gpu_name(), state.hw.vram_gb_rounded()),
            format!("{}: {:.1}–{:.1} GB", uni_t(lang, "Est. VRAM"), est.vram_low_gb, est.vram_high_gb),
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
            format!("{}: {}", uni_t(lang, "Core Mode"), state.uni_cfg.cores_mode.name()),
            pal.accent_secondary,
        ),
        (
            uni_t(lang, "DISPLAY"),
            if state.hw.display_hz >= 144 { "High-Hz" } else { "VRR" },
            format!("{}×{} @ {}Hz", state.hw.display_w, state.hw.display_h, state.hw.display_hz),
            if state.uni_cfg.fps_cap > 0 {
                format!(
                    "{}: {} • {}",
                    uni_t(lang, "FPS Cap"),
                    state.uni_cfg.fps_cap,
                    if state.uni_cfg.hdr_enabled { "HDR10" } else { "SDR" }
                )
            } else {
                format!(
                    "{} • {}",
                    uni_t(lang, "Uncapped"),
                    if state.uni_cfg.hdr_enabled { "HDR10 Auto" } else { "SDR / VRR" }
                )
            },
            Rgba::new(56, 189, 248, 255),
        ),
        (
            uni_t(lang, "BUILD STATUS"),
            if installed_count > 0 { uni_t(lang, "INSTALLED") } else { uni_t(lang, "READY") },
            format!("{installed_count} / {} {}", universal_ops::PORT_COUNT, uni_t(lang, "Builds")),
            format!("{} {}", state.uni_paths.detected_count(), uni_t(lang, "Port(s) Auto-Detected")),
            pal.success,
        ),
    ];

    for (i, (kicker, pill, main_val, sub_val, col)) in cards.iter().enumerate() {
        let kx = cx + (i as i32) * (card_w + card_gap);
        let pill_w = (r.measure(FontRole::MonoBold, 9, pill) + 12).clamp(48, 92);
        let pill_x = kx + card_w - pill_w - 10;
        let is_dlss_pill = i == 0 && state.hw.is_nvidia;
        let (pill_bg, pill_fg) = if is_dlss_pill {
            match dlss5_st {
                universal_ops::BuildDlss5Status::Enabled => (Rgba::new(34, 211, 138, 40), pal.success),
                universal_ops::BuildDlss5Status::Disabled => (Rgba::new(251, 180, 36, 36), pal.warning),
                _ => (Rgba::new(255, 255, 255, 16), pal.text_muted),
            }
        } else {
            (Rgba::new(255, 255, 255, 18), pal.text_primary)
        };
        {
            let mut c = r.canvas();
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
            c.fill_rounded_rect(pill_x, cy + 7, pill_w, 17, 5, pill_bg);
            if is_dlss_pill {
                c.stroke_rounded_rect(pill_x, cy + 7, pill_w, 17, 5, with_alpha(pill_fg, 140));
            }
        }
        r.draw_text_ellipsis(kx + 12, cy + 9, pill_x - 4, FontRole::UiBold, 10, kicker, *col);
        let pill_tw = r.measure(FontRole::MonoBold, 9, pill);
        r.draw_text_ellipsis(
            pill_x + ((pill_w - pill_tw) / 2).max(4),
            cy + 9,
            pill_x + pill_w - 2,
            FontRole::MonoBold,
            9,
            pill,
            pill_fg,
        );
        if is_dlss_pill
            && matches!(
                dlss5_st,
                universal_ops::BuildDlss5Status::Enabled
                    | universal_ops::BuildDlss5Status::Disabled
            )
        {
            state.push_hit(UiRect::new(pill_x, cy + 7, pill_w, 17), HitId::UniToggleBuildDlss5);
        }
        r.draw_text_ellipsis(kx + 12, cy + 29, kx + card_w - 10, FontRole::UiBold, 13, main_val, pal.text_primary);
        r.draw_text_ellipsis(kx + 12, cy + 48, kx + card_w - 10, FontRole::MonoReg, 10, sub_val, pal.text_secondary);
    }
    cy += card_h + 14;

    // Dedicated Active Build Control Bar (no duplicate 5-build grid; uninstall lives in Settings tab)
    if active_rt == RuntimeTarget::TrainerOnly {
        // Embed Live Trainer-Only Process Scanner & Injector right here on Home!
        let inj_h = 192;
        {
            let mut c = r.canvas();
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
                let mut c = r.canvas();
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
            state.push_hit(rc, hit);
        }

        let proc_hits = [HitId::ProcRow0, HitId::ProcRow1, HitId::ProcRow2];
        if state.standalone_procs.is_empty() {
            {
                let mut c = r.canvas();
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
            let proc_count = state.standalone_procs.len().min(3);
            for i in 0..proc_count {
                let (pid, exe_name, port_tag, already_injected) = {
                    let proc = &state.standalone_procs[i];
                    (proc.pid, proc.exe_name.clone(), proc.port_tag, proc.already_injected)
                };
                let py = cy + 44 + (i as i32) * 34;
                let prc = UiRect::new(cx + 14, py, cw - 28, 28);
                let sel = state.selected_pid == Some(pid);
                {
                    let mut c = r.canvas();
                    c.fill_rounded_rect(prc.x, prc.y, prc.w, prc.h, 7, if sel { pal.accent_soft } else { pal.bg_well });
                    c.stroke_rounded_rect(prc.x, prc.y, prc.w, prc.h, 7, if sel { pal.accent } else { pal.border_subtle });
                }
                let line = format!("{exe_name}  [PID {pid}]  •  {port_tag}");
                r.draw_text_ellipsis(prc.x + 12, prc.y + 7, prc.x + prc.w - 110, FontRole::MonoBold, 11, &line, pal.text_primary);
                r.draw_text_right(
                    prc.x + prc.w - 12,
                    prc.y + 7,
                    prc.x + prc.w - 105,
                    FontRole::MonoBold,
                    10,
                    if already_injected { "INJECTED" } else { "READY" },
                    if already_injected { pal.success } else { pal.accent },
                );
                state.push_hit(prc, proc_hits[i]);
            }
        }

        // Auto-Inject toggle & Custom DLL info at bottom of injector bar
        let auto_rc = UiRect::new(cx + 16, cy + inj_h - 32, 265, 24);
        {
            let mut c = r.canvas();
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
        state.push_hit(auto_rc, HitId::ToggleAutoInject);

        if let Some(ref custom) = state.custom_dll_path {
            let lbl = format!("Custom DLL: {}", custom.display());
            r.draw_text_ellipsis(cx + 294, cy + inj_h - 26, cx + cw - 86, FontRole::MonoReg, 10, &lbl, pal.warning);
            let clr_dll = UiRect::new(cx + cw - 76, cy + inj_h - 32, 62, 24);
            {
                let mut c = r.canvas();
                c.fill_rounded_rect(clr_dll.x, clr_dll.y, clr_dll.w, clr_dll.h, 6, pal.bg_elevated);
                c.stroke_rounded_rect(clr_dll.x, clr_dll.y, clr_dll.w, clr_dll.h, 6, pal.border_strong);
            }
            r.draw_text(clr_dll.x + 14, clr_dll.y + 5, clr_dll.x + clr_dll.w - 4, FontRole::UiBold, 10, uni_t(lang, "Clear"), pal.text_primary);
            state.push_hit(clr_dll, HitId::BtnClearCustomDll);
        }

        cy += inj_h + 14;
    } else {
        // Active Build Control Bar: Path, Browse Folder, Install/Reinstall, Safe Launch
        let show_bogdy_amd_warn =
            active_rt == RuntimeTarget::Bogdy && state.hw.is_nvidia && state.bogdy_amd_only_engine;
        let bar_h = if show_bogdy_amd_warn { 160 } else { 126 };
        let is_installed = is_runtime_installed(state, active_rt);
        let rt_name = active_rt.short_label();
        let bogdy_ver = if state.bogdy_version.is_empty() {
            "v3.1.1".to_owned()
        } else {
            state.bogdy_version.clone()
        };
        let path_str = state
            .uni_paths
            .get(active_rt)
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|| format!("No {rt_name} folder selected — click Browse Folder to locate it."));

        {
            let mut c = r.canvas();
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
                "{} • {} {}  ({})",
                uni_t(lang, "Active Build Control"),
                active_rt.full_label(state.hw.is_amd),
                bogdy_ver,
                active_rt.dock_chip(state.hw.is_amd)
            )
        } else {
            format!(
                "{} • {}  ({})",
                uni_t(lang, "Active Build Control"),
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
                let mut c = r.canvas();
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
                let mut c = r.canvas();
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
            let mut c = r.canvas();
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

        state.push_hit(btn_browse, HitId::UniBrowseRuntime(active_rt));
        state.push_hit(btn_inst, HitId::UniInstallRuntime(active_rt));
        state.push_hit(btn_safe, HitId::BtnSafeLaunch);

        // Upstream Repo & Per-Port Auto-Update / Fresh Download Strip
        let upd_y = cy + 84;
        let upd_h = 30;
        let repo = universal_ops::port_upstream_repo(active_rt);
        let port_dir_missing = state.uni_paths.get(active_rt).is_none();
        let has_upstream = repo.host_kind != RepoHostKind::None;
        let port_upd = active_rt.port_index().map(|idx| state.port_updates[idx].clone());
        let port_upd = port_upd.as_ref();
        let can_upd = port_upd.map(|u| u.can_update()).unwrap_or(false);
        let is_busy_dl = matches!(port_upd, Some(PortUpdateState::Downloading { .. }));
        let is_checking = matches!(port_upd, Some(PortUpdateState::Checking));
        let show_fresh_dl = port_dir_missing && has_upstream && !is_busy_dl;
        let has_repo_url =
            port_upd.and_then(|u| u.html_url()).is_some() || !repo.html_url.is_empty();

        let chk_btn_lbl = uni_t(lang, "↻ Check");
        let act_chk_w = (r.measure(FontRole::UiBold, 10, chk_btn_lbl) + 18).clamp(76, 108);
        let act_chk_rc = UiRect::new(cx + cw - 16 - act_chk_w, upd_y + 3, act_chk_w, 24);

        let dl_upd_lbl: Option<(String, bool, bool)> = if show_fresh_dl {
            let lbl = match port_upd {
                Some(PortUpdateState::UpdateAvailable { latest, .. }) if !latest.is_empty() => {
                    format!("{} {latest}", uni_t(lang, "⬇ Download"))
                }
                _ => uni_t(lang, "⬇ Download").to_owned(),
            };
            Some((lbl, true, is_checking))
        } else if can_upd {
            Some((uni_t(lang, "⬇ Update").to_owned(), false, false))
        } else {
            None
        };
        let dl_upd_rc = dl_upd_lbl.as_ref().map(|(lbl, _, _)| {
            let w = (r.measure(FontRole::UiBold, 10, lbl) + 20).clamp(96, 168);
            UiRect::new(act_chk_rc.x - w - 6, upd_y + 3, w, 24)
        });
        let repo_btn_rc = if has_repo_url {
            let right = dl_upd_rc.map(|rc| rc.x - 6).unwrap_or(act_chk_rc.x - 6);
            let rlbl = uni_t(lang, "Repo ↗");
            let rw = (r.measure(FontRole::UiBold, 10, rlbl) + 18).clamp(64, 90);
            Some(UiRect::new(right - rw, upd_y + 3, rw, 24))
        } else {
            None
        };
        let strip_text_max_x = repo_btn_rc
            .or(dl_upd_rc)
            .map(|rc| rc.x - 10)
            .unwrap_or(act_chk_rc.x - 10);
        {
            let mut c = r.canvas();
            let strip_bd = if can_upd {
                with_alpha(pal.warning, 145)
            } else if show_fresh_dl {
                with_alpha(pal.accent, 145)
            } else {
                pal.border_subtle
            };
            c.fill_rounded_rect(cx + 16, upd_y, cw - 32, upd_h, 7, pal.bg_well);
            c.stroke_rounded_rect(cx + 16, upd_y, cw - 32, upd_h, 7, strip_bd);

            let h_chk = state.hover_id == HitId::UniCheckPortUpdates;
            c.fill_rounded_rect(
                act_chk_rc.x,
                act_chk_rc.y,
                act_chk_rc.w,
                act_chk_rc.h,
                6,
                if h_chk { pal.bg_elevated } else { Rgba::new(255, 255, 255, 14) },
            );
            c.stroke_rounded_rect(act_chk_rc.x, act_chk_rc.y, act_chk_rc.w, act_chk_rc.h, 6, pal.border_strong);

            if let (Some(drc), Some((_, is_fresh, disabled))) = (dl_upd_rc, dl_upd_lbl.as_ref()) {
                let h_d = !*disabled && state.hover_id == HitId::UniUpdateActivePort;
                let (dbg, dbd) = if *disabled {
                    (Rgba::new(255, 255, 255, 10), pal.border_subtle)
                } else if *is_fresh {
                    (
                        with_alpha(pal.accent, if h_d { 245 } else { 215 }),
                        Rgba::new(255, 255, 255, 120),
                    )
                } else {
                    (
                        Rgba::new(251, 180, 36, if h_d { 68 } else { 40 }),
                        pal.warning,
                    )
                };
                c.fill_rounded_rect(drc.x, drc.y, drc.w, drc.h, 6, dbg);
                c.stroke_rounded_rect(drc.x, drc.y, drc.w, drc.h, 6, dbd);
            }

            if let Some(rrc) = repo_btn_rc {
                let h_r = state.hover_id == HitId::UniOpenPortRepo;
                c.fill_rounded_rect(
                    rrc.x,
                    rrc.y,
                    rrc.w,
                    rrc.h,
                    6,
                    if h_r { pal.accent_soft } else { Rgba::new(255, 255, 255, 10) },
                );
                c.stroke_rounded_rect(
                    rrc.x,
                    rrc.y,
                    rrc.w,
                    rrc.h,
                    6,
                    if h_r { pal.accent } else { pal.border_strong },
                );
            }
        }
        let repo_lbl = if repo.display_repo.is_empty() {
            "Local / Manual Build"
        } else {
            repo.display_repo
        };
        let repo_w = (r.measure(FontRole::MonoBold, 10, repo_lbl) + 4).min(240);
        let repo_rc = UiRect::new(cx + 26, upd_y + 4, repo_w, 22);
        r.draw_text_ellipsis(
            repo_rc.x,
            upd_y + 8,
            (repo_rc.x + repo_w).min(strip_text_max_x),
            FontRole::MonoBold,
            10,
            repo_lbl,
            if has_repo_url { pal.accent } else { pal.text_muted },
        );
        if has_repo_url {
            state.push_hit(repo_rc, HitId::UniOpenPortRepo);
        }

        let status_x = repo_rc.x + repo_w + 12;
        if let Some(PortUpdateState::Downloading { done_bytes, total_bytes, stage, .. }) = port_upd {
            if strip_text_max_x > status_x + 120 {
                let frac = if *total_bytes > 0 {
                    (*done_bytes as f32 / *total_bytes as f32).clamp(0.0, 1.0)
                } else {
                    0.35
                };
                let bar_w = (strip_text_max_x - status_x - 160).clamp(80, 240);
                {
                    let mut c = r.canvas();
                    c.fill_rounded_rect(status_x, upd_y + 11, bar_w, 8, 4, Rgba::new(255, 255, 255, 22));
                    c.fill_rounded_rect(
                        status_x,
                        upd_y + 11,
                        ((bar_w as f32) * frac).max(6.0) as i32,
                        8,
                        4,
                        pal.accent,
                    );
                }
                let ptxt = format!(
                    "{:.1}/{:.1} MB • {}",
                    *done_bytes as f64 / 1_048_576.0,
                    *total_bytes as f64 / 1_048_576.0,
                    stage
                );
                r.draw_text_ellipsis(status_x + bar_w + 8, upd_y + 8, strip_text_max_x, FontRole::MonoReg, 10, &ptxt, pal.accent);
            }
        } else {
            let st_txt = match port_upd {
                None | Some(PortUpdateState::Idle) => {
                    if port_dir_missing && has_upstream {
                        uni_t(lang, "Not installed yet — click Download or Browse Folder.").to_owned()
                    } else {
                        uni_t(lang, "Active build uses upstream tracking — click Check to query latest release.").to_owned()
                    }
                }
                Some(other) => other.short_status(),
            };
            let st_col = match port_upd {
                Some(PortUpdateState::UpdateAvailable { .. }) => pal.warning,
                Some(PortUpdateState::UpToDate { .. } | PortUpdateState::Installed { .. }) => pal.success,
                Some(PortUpdateState::Error(_)) => pal.danger,
                Some(PortUpdateState::Checking) => pal.accent,
                _ if port_dir_missing && has_upstream => pal.text_primary,
                _ => pal.text_secondary,
            };
            if strip_text_max_x > status_x + 20 {
                r.draw_text_ellipsis(status_x, upd_y + 8, strip_text_max_x, FontRole::UiMed, 10, &st_txt, st_col);
            }
        }
        let cbtw = r.measure(FontRole::UiBold, 10, chk_btn_lbl);
        r.draw_text_ellipsis(
            act_chk_rc.x + ((act_chk_rc.w - cbtw) / 2).max(4),
            act_chk_rc.y + 6,
            act_chk_rc.x + act_chk_rc.w - 4,
            FontRole::UiBold,
            10,
            chk_btn_lbl,
            pal.text_primary,
        );
        state.push_hit(act_chk_rc, HitId::UniCheckPortUpdates);
        if let (Some(drc), Some((ref dl_lbl, is_fresh, disabled))) = (dl_upd_rc, dl_upd_lbl) {
            let dtw = r.measure(FontRole::UiBold, 10, dl_lbl);
            let dcol = if disabled {
                pal.text_muted
            } else if is_fresh {
                pal.text_on_accent
            } else {
                pal.warning
            };
            r.draw_text_ellipsis(
                drc.x + ((drc.w - dtw) / 2).max(4),
                drc.y + 6,
                drc.x + drc.w - 4,
                FontRole::UiBold,
                10,
                dl_lbl,
                dcol,
            );
            if !disabled {
                state.push_hit(drc, HitId::UniUpdateActivePort);
            }
        }
        if let Some(rrc) = repo_btn_rc {
            let rlbl = uni_t(lang, "Repo ↗");
            let rtw = r.measure(FontRole::UiBold, 10, rlbl);
            r.draw_text_ellipsis(
                rrc.x + ((rrc.w - rtw) / 2).max(4),
                rrc.y + 6,
                rrc.x + rrc.w - 4,
                FontRole::UiBold,
                10,
                rlbl,
                pal.accent,
            );
            state.push_hit(rrc, HitId::UniOpenPortRepo);
        }

        if show_bogdy_amd_warn {
            let warn_y = cy + 120;
            let warn_h = 30;
            let warn_msg = format!(
                "Bogdy {bogdy_ver} is AMD-only — use VODKA/Larp on NVIDIA (or VIctory Suspect for NVIDIA GPUs)"
            );
            {
                let mut c = r.canvas();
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
        let mut c = r.canvas();
        c.fill_rounded_rect(cx, cy, cw, preset_card_h, 14, pal.bg_surface);
        c.stroke_rounded_rect(cx, cy, cw, preset_card_h, 14, pal.border_subtle);
    }
    let ph_lbl = uni_t(lang, "Top 5 Performance Presets");
    let ph_w = r.measure(FontRole::UiBold, 13, ph_lbl).clamp(120, 228);
    r.draw_text_ellipsis(cx + 16, cy + 12, cx + 16 + ph_w, FontRole::UiBold, 13, ph_lbl, pal.text_primary);
    let open_gfx_lbl = uni_t(lang, "Open Graphics Manager →");
    let open_gfx_w = (r.measure(FontRole::UiBold, 11, open_gfx_lbl) + 6).clamp(112, 196);
    let open_gfx_rc = UiRect::new(cx + cw - 16 - open_gfx_w, cy + 10, open_gfx_w, 22);
    let stock_active = state.uni_stock_zero_intervention;
    let stock_lbl = if stock_active {
        uni_t(lang, "✓ Stock (0 M0 Gfx)")
    } else {
        uni_t(lang, "↺ Reset to Stock (0 M0 Gfx)")
    };
    let stock_w = (r.measure(FontRole::UiBold, 10, stock_lbl) + 18).clamp(132, 220);
    let stock_rc = UiRect::new(open_gfx_rc.x - stock_w - 8, cy + 8, stock_w, 24);
    let stock_hov = state.hover_id == HitId::UniResetStockZeroIntervention;
    {
        let mut c = r.canvas();
        let sbg = if stock_active {
            with_alpha(pal.success, if stock_hov { 56 } else { 38 })
        } else if stock_hov {
            with_alpha(pal.success, 30)
        } else {
            Rgba::new(255, 255, 255, 14)
        };
        let sbd = if stock_active || stock_hov {
            pal.success
        } else {
            with_alpha(pal.success, 130)
        };
        c.fill_rounded_rect(stock_rc.x, stock_rc.y, stock_rc.w, stock_rc.h, 7, sbg);
        c.stroke_rounded_rect(stock_rc.x, stock_rc.y, stock_rc.w, stock_rc.h, 7, sbd);
    }
    let stw = r.measure(FontRole::UiBold, 10, stock_lbl);
    r.draw_text_ellipsis(
        stock_rc.x + ((stock_rc.w - stw) / 2).max(4),
        stock_rc.y + 6,
        stock_rc.x + stock_rc.w - 4,
        FontRole::UiBold,
        10,
        stock_lbl,
        if stock_active || stock_hov { pal.success } else { pal.text_primary },
    );
    state.push_hit(stock_rc, HitId::UniResetStockZeroIntervention);
    let sub_max_x = if state.uni_can_undo_preset {
        let ulbl = uni_t(lang, "↺ Undo Preset");
        let uw = (r.measure(FontRole::UiBold, 10, ulbl) + 16).clamp(84, 128);
        let undo_rc = UiRect::new(stock_rc.x - uw - 8, cy + 8, uw, 24);
        let undo_hov = state.hover_id == HitId::UniUndoPreset;
        {
            let mut c = r.canvas();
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
        state.push_hit(undo_rc, HitId::UniUndoPreset);
        undo_rc.x - 10
    } else {
        stock_rc.x - 10
    };
    let mut sub_x = cx + 16 + ph_w + 10;
    // Per-build DLSS 5 indicator & independent toggle pill (works even with Top-Notch active!)
    if state.hw.is_nvidia {
        let (d_lbl, d_col, d_bg, d_clickable) = match dlss5_st {
            universal_ops::BuildDlss5Status::Enabled => (
                "● DLSS 5: ON",
                pal.success,
                Rgba::new(34, 211, 138, 36),
                true,
            ),
            universal_ops::BuildDlss5Status::Disabled => (
                "○ DLSS 5: OFF",
                pal.warning,
                Rgba::new(251, 180, 36, 30),
                true,
            ),
            _ => (
                "○ DLSS 5: N/A",
                pal.text_muted,
                Rgba::new(255, 255, 255, 14),
                false,
            ),
        };
        let d_w = (r.measure(FontRole::MonoBold, 10, d_lbl) + 18).clamp(96, 128);
        if sub_x + d_w <= sub_max_x {
            let d_rc = UiRect::new(sub_x, cy + 8, d_w, 24);
            let d_hov = d_clickable && state.hover_id == HitId::UniToggleBuildDlss5;
            {
                let mut c = r.canvas();
                c.fill_rounded_rect(
                    d_rc.x,
                    d_rc.y,
                    d_rc.w,
                    d_rc.h,
                    7,
                    if d_hov { with_alpha(d_col, 62) } else { d_bg },
                );
                c.stroke_rounded_rect(d_rc.x, d_rc.y, d_rc.w, d_rc.h, 7, with_alpha(d_col, 150));
            }
            let d_tw = r.measure(FontRole::MonoBold, 10, d_lbl);
            r.draw_text_ellipsis(
                d_rc.x + ((d_rc.w - d_tw) / 2).max(4),
                d_rc.y + 6,
                d_rc.x + d_rc.w - 4,
                FontRole::MonoBold,
                10,
                d_lbl,
                d_col,
            );
            state.push_hit(d_rc, HitId::UniToggleBuildDlss5);
            sub_x = d_rc.x + d_rc.w + 10;
        }
    }
    if sub_max_x > sub_x + 60 {
        r.draw_text_ellipsis(
            sub_x,
            cy + 14,
            sub_max_x,
            FontRole::UiReg,
            11,
            uni_t(lang, "Instant one-click graphics presets tuned for your active build & GPU"),
            pal.text_secondary,
        );
    }
    r.draw_text_right(cx + cw - 16, cy + 13, open_gfx_rc.x, FontRole::UiBold, 11, open_gfx_lbl, pal.accent);
    state.push_hit(open_gfx_rc, HitId::UniNav(UniversalTab::Graphics));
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
                    uni_t(lang, if state.fsr_latest_ready { "INSTALLED" } else { "1-CLICK INSTALL" }).into(),
                    HitId::BtnInstallFsr,
                    u8::from(state.fsr_latest_ready),
                ));
                action_items.push((
                    "AMDNR 0.3.5.8 / AMDLSS5 Coexistence".into(),
                    uni_t(lang, if state.amdnr_launcher_ready { "READY" } else { "INSTALL" }).into(),
                    HitId::BtnInstallAmdnr,
                    u8::from(state.amdnr_launcher_ready),
                ));
            } else if state.hw.is_nvidia {
                action_items.push((
                    "NeuralScreen v2.7.1 (DLSS 5)".into(),
                    uni_t(lang, if state.dlss5_ready { "VERIFIED" } else { "1-CLICK INSTALL" }).into(),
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
                let moonshot = state
                    .uni_paths
                    .lmb
                    .as_deref()
                    .is_some_and(crate::ops::is_lmb_moonshot);
                if moonshot {
                    action_items.push((
                        uni_t(lang, "LMB v0.9+ NVIDIA Cache").into(),
                        "LAUNCHER AUTO".into(),
                        HitId::BtnLmbNvProfile,
                        1,
                    ));
                } else {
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
        RuntimeTarget::Cnf => {
            action_items.push((
                uni_t(lang, "CNF Texture + Zlib Caches").into(),
                uni_t(lang, "OPEN DATA").into(),
                HitId::BtnCnfOpenData,
                1,
            ));
            action_items.push((
                uni_t(lang, "Auto-Link GTA VI Path (game.txt)").into(),
                uni_t(lang, "LINK GAME").into(),
                HitId::BtnCnfAutoLinkGame,
                0,
            ));
            action_items.push((
                uni_t(lang, "Launch CNF via launch.cmd").into(),
                uni_t(lang, "SAFE RUN").into(),
                HitId::BtnSafeLaunch,
                0,
            ));
        }
        RuntimeTarget::Tequila
        | RuntimeTarget::Suspect
        | RuntimeTarget::Mandy
        | RuntimeTarget::Leila => {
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

    // Runtimes & Features Hub (3 tabs: Port Tools | Required Runtimes | Upscalers & Add-Ons)
    let feat_tab = state.uni_feature_tab.min(2);
    let hub_feature_idxs: Vec<usize> = if feat_tab == 1 {
        state
            .uni_features
            .iter()
            .enumerate()
            .filter(|(_, f)| f.category == FeatureCategory::RequiredRuntime)
            .map(|(i, _)| i)
            .collect()
    } else if feat_tab == 2 {
        state
            .uni_features
            .iter()
            .enumerate()
            .filter(|(_, f)| {
                matches!(
                    f.category,
                    FeatureCategory::GpuUpscaler | FeatureCategory::GoodToHave
                )
            })
            .map(|(i, _)| i)
            .collect()
    } else {
        Vec::new()
    };

    let item_count = if feat_tab == 0 {
        action_items.len()
    } else {
        hub_feature_idxs.len().max(1)
    };
    let rows = (item_count + 1) / 2;
    let row_step = if feat_tab == 0 { 48 } else { 58 };
    let busy_extra = if state.uni_feature_busy.is_some() { 28 } else { 0 };
    let panel_h = 46 + busy_extra + (rows as i32) * row_step + 10;
    {
        let mut c = r.canvas();
        c.fill_rounded_rect(cx, cy, cw, panel_h, 14, pal.bg_surface);
        c.stroke_rounded_rect(cx, cy, cw, panel_h, 14, pal.border_subtle);
    }

    // Right-aligned 3-tab segmented switcher inside Hub header
    let tab_labels = [
        (0u8, uni_t(lang, "Port Tools")),
        (1u8, uni_t(lang, "Required Runtimes")),
        (2u8, uni_t(lang, "Upscalers & Add-Ons")),
    ];
    let mut tab_x = cx + cw - 14;
    let mut tab_rects: Vec<(UiRect, u8, &str)> = Vec::new();
    for &(tid, tlbl) in tab_labels.iter().rev() {
        let tw = (r.measure(FontRole::UiBold, 10, tlbl) + 20).clamp(86, 172);
        tab_x -= tw;
        tab_rects.push((UiRect::new(tab_x, cy + 9, tw, 24), tid, tlbl));
        tab_x -= 6;
    }
    let tools_hdr = format!("{} — {}", active_rt.short_label(), uni_t(lang, "Runtimes & Features Hub"));
    r.draw_text_ellipsis(cx + 16, cy + 13, tab_x - 8, FontRole::UiBold, 13, &tools_hdr, pal.text_primary);
    for (trc, tid, tlbl) in tab_rects {
        let act = feat_tab == tid;
        let hov = state.hover_id == HitId::UniFeatureTab(tid);
        {
            let mut c = r.canvas();
            c.fill_rounded_rect(
                trc.x,
                trc.y,
                trc.w,
                trc.h,
                6,
                if act {
                    pal.accent_soft
                } else if hov {
                    pal.bg_elevated
                } else {
                    pal.bg_well
                },
            );
            c.stroke_rounded_rect(
                trc.x,
                trc.y,
                trc.w,
                trc.h,
                6,
                if act { pal.accent } else { pal.border_subtle },
            );
        }
        let ltw = r.measure(FontRole::UiBold, 10, tlbl);
        r.draw_text_ellipsis(
            trc.x + ((trc.w - ltw) / 2).max(4),
            trc.y + 6,
            trc.x + trc.w - 4,
            FontRole::UiBold,
            10,
            tlbl,
            if act { pal.accent } else { pal.text_secondary },
        );
        state.push_hit(trc, HitId::UniFeatureTab(tid));
    }

    let mut grid_y = cy + 42;
    if let Some((_, ref blbl, done, total, ref stage)) = state.uni_feature_busy {
        let frac = if total > 0 {
            (done as f32 / total as f32).clamp(0.0, 1.0)
        } else {
            0.35
        };
        let bw = cw - 28;
        {
            let mut c = r.canvas();
            c.fill_rounded_rect(cx + 14, grid_y, bw, 20, 6, pal.bg_well);
            c.fill_rounded_rect(
                cx + 14,
                grid_y,
                ((bw as f32) * frac).max(8.0) as i32,
                20,
                6,
                with_alpha(pal.accent, 65),
            );
            c.stroke_rounded_rect(cx + 14, grid_y, bw, 20, 6, with_alpha(pal.accent, 140));
        }
        let btxt = if total > 0 {
            format!("{blbl}: {:.1}/{:.1} MB • {stage}", done as f64 / 1_048_576.0, total as f64 / 1_048_576.0)
        } else {
            format!("{blbl} • {stage}")
        };
        r.draw_text_ellipsis(cx + 22, grid_y + 4, cx + cw - 22, FontRole::MonoBold, 10, &btxt, pal.accent);
        grid_y += busy_extra;
    }

    let item_gap = 12;
    let item_w = (cw - 28 - item_gap) / 2;
    if feat_tab == 0 {
        for (idx, (title, badge, hit, tone)) in action_items.iter().enumerate() {
            let col_i = (idx % 2) as i32;
            let row_i = (idx / 2) as i32;
            let rx = cx + 14 + col_i * (item_w + item_gap);
            let ry = grid_y + row_i * 48;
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
                let mut c = r.canvas();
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
            state.push_hit(rc, *hit);
        }
    } else if hub_feature_idxs.is_empty() {
        r.draw_text(
            cx + 18,
            grid_y + 16,
            cx + cw - 18,
            FontRole::UiReg,
            12,
            uni_t(lang, "No features in this category."),
            pal.text_muted,
        );
    } else {
        for (idx, &fi) in hub_feature_idxs.iter().enumerate() {
            let spec = &state.uni_features[fi];
            let col_i = (idx % 2) as i32;
            let row_i = (idx / 2) as i32;
            let rx = cx + 14 + col_i * (item_w + item_gap);
            let ry = grid_y + row_i * 58;
            let rc = UiRect::new(rx, ry, item_w, 50);
            let hit = HitId::UniInstallFeature(spec.id);
            let hover = state.hover_id == hit;
            let (st_txt, st_col, st_bg, st_bd) = match &spec.status {
                FeatureStatus::Ready(s) => (
                    s.as_str(),
                    pal.success,
                    Rgba::new(34, 211, 138, 30),
                    with_alpha(pal.success, 120),
                ),
                FeatureStatus::Missing(s) | FeatureStatus::UpdateAvailable(s) => (
                    s.as_str(),
                    pal.warning,
                    Rgba::new(251, 180, 36, 36),
                    with_alpha(pal.warning, 160),
                ),
                FeatureStatus::Optional(s) => (
                    s.as_str(),
                    pal.accent,
                    pal.accent_soft,
                    with_alpha(pal.accent, 115),
                ),
            };
            let act_w = (r.measure(FontRole::MonoBold, 9, spec.action_label) + 18).clamp(84, 132);
            let act_x = rc.x + rc.w - act_w - 10;
            {
                let mut c = r.canvas();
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
                    if hover { pal.accent } else { pal.border_subtle },
                );
                c.fill_rounded_rect(act_x, rc.y + 15, act_w, 20, 6, st_bg);
                c.stroke_rounded_rect(act_x, rc.y + 15, act_w, 20, 6, st_bd);
            }
            let title_max_x = act_x - 8;
            r.draw_text_ellipsis(rc.x + 12, rc.y + 9, title_max_x, FontRole::UiBold, 11, spec.label, pal.text_primary);
            let sub_line = format!("{st_txt} • {}", spec.detail);
            r.draw_text_ellipsis(rc.x + 12, rc.y + 28, title_max_x, FontRole::UiReg, 10, &sub_line, st_col);
            let atw = r.measure(FontRole::MonoBold, 9, spec.action_label);
            r.draw_text_ellipsis(
                act_x + ((act_w - atw) / 2).max(4),
                rc.y + 19,
                act_x + act_w - 4,
                FontRole::MonoBold,
                9,
                spec.action_label,
                st_col,
            );
            state.push_hit(rc, hit);
        }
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
                let mut c = r.canvas();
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
            state.push_hit(rc, HitId::UniTuneSub(sub));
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
                let mut c = r.canvas();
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
            state.push_hit(rc, HitId::UniGfxSub(sub));
            sx += sw + 4;
        }
    }
    cy += 34;
    {
        let mut c = r.canvas();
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
        {
            let mut c = r.canvas();
            c.fill_rounded_rect(cx, cy, cw, adv_h, 8, pal.bg_surface);
            c.stroke_rounded_rect(cx, cy, cw, adv_h, 8, with_alpha(pal.accent, 115));
            c.fill_rounded_rect(cx + 6, cy + 5, adv_badge_w, 20, 5, pal.accent_soft);
            c.stroke_rounded_rect(cx + 6, cy + 5, adv_badge_w, 20, 5, with_alpha(pal.accent, 150));
        }
        let mut right_edge = cx + cw - 6;
        if state.uni_can_undo_preset {
            let ulbl = uni_t(lang, "↺ Undo Preset");
            let uw = (r.measure(FontRole::UiBold, 10, ulbl) + 16).clamp(84, 124);
            let undo_rc = UiRect::new(right_edge - uw, cy + 3, uw, 24);
            let undo_hov = state.hover_id == HitId::UniUndoPreset;
            {
                let mut c = r.canvas();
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
            state.push_hit(undo_rc, HitId::UniUndoPreset);
            right_edge = undo_rc.x - 6;
        }
        if state.uni_stock_zero_intervention {
            let sp_lbl = uni_t(lang, "✓ Stock (0 M0 Gfx)");
            let sp_w = (r.measure(FontRole::UiBold, 10, sp_lbl) + 16).clamp(112, 168);
            let sp_rc = UiRect::new(right_edge - sp_w, cy + 3, sp_w, 24);
            let sp_hov = state.hover_id == HitId::UniResetStockZeroIntervention;
            {
                let mut c = r.canvas();
                c.fill_rounded_rect(
                    sp_rc.x,
                    sp_rc.y,
                    sp_rc.w,
                    sp_rc.h,
                    6,
                    with_alpha(pal.success, if sp_hov { 54 } else { 36 }),
                );
                c.stroke_rounded_rect(sp_rc.x, sp_rc.y, sp_rc.w, sp_rc.h, 6, pal.success);
            }
            let sptw = r.measure(FontRole::UiBold, 10, sp_lbl);
            r.draw_text_ellipsis(
                sp_rc.x + ((sp_rc.w - sptw) / 2).max(4),
                sp_rc.y + 6,
                sp_rc.x + sp_rc.w - 4,
                FontRole::UiBold,
                10,
                sp_lbl,
                pal.success,
            );
            state.push_hit(sp_rc, HitId::UniResetStockZeroIntervention);
            right_edge = sp_rc.x - 6;
        }
        let adv_text_max_x = right_edge - 4;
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
            let mut c = r.canvas();
            c.fill_rounded_rect(box_rc.x, box_rc.y, box_rc.w, box_rc.h, 14, pal.bg_surface);
            c.stroke_rounded_rect(box_rc.x, box_rc.y, box_rc.w, box_rc.h, 14, pal.border_subtle);
        }
        r.draw_text(cx + 24, cy + 28, cx + cw - 24, FontRole::UiBold, 13, uni_t(lang, "No settings match your current filter."), pal.text_secondary);
        let rst = UiRect::new(cx + 24, cy + 56, 136, 28);
        {
            let mut c = r.canvas();
            c.fill_rounded_rect(rst.x, rst.y, rst.w, rst.h, 8, pal.accent_soft);
            c.stroke_rounded_rect(rst.x, rst.y, rst.w, rst.h, 8, pal.accent);
        }
        r.draw_text(rst.x + 18, rst.y + 7, rst.x + rst.w - 6, FontRole::UiBold, 11, uni_t(lang, "Reset Filters"), pal.accent);
        state.push_hit(rst, HitId::UniSearchClear);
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
                let mut c = r.canvas();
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
                let mut c = r.canvas();
                c.fill_rounded_rect(bx, row_rc.y + 12, bw, 18, 5, Rgba::new(255, 255, 255, 14));
            }
            r.draw_text(bx + 6, row_rc.y + 15, bx + bw - 2, FontRole::MonoBold, 9, spec.badge, pal.text_secondary);

            // Register row hover inspection first (controls on top override click!)
            state.push_hit(row_rc, HitId::UniSettingRow(spec.id));

            match spec.kind {
                ControlKind::Toggle => {
                    let is_on = universal_ops::setting_is_on(
                        spec.id,
                        &state.uni_cfg,
                        state.close_on_play,
                    );
                    let tog_rc = UiRect::new(row_rc.x + cw - 58, row_rc.y + 10, 44, 22);
                    {
                        let mut c = r.canvas();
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
                    state.push_hit(tog_rc, HitId::UniSettingToggle(spec.id));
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
                        let mut c = r.canvas();
                        c.fill_rounded_rect(ctl_x, row_rc.y + 7, ctl_w, 28, 7, pal.bg_well);
                        c.stroke_rounded_rect(ctl_x, row_rc.y + 7, ctl_w, 28, 7, pal.border_strong);
                    }
                    r.draw_text(prev_rc.x + 8, prev_rc.y + 7, prev_rc.x + 24, FontRole::UiBold, 12, "‹", pal.text_secondary);
                    r.draw_text(next_rc.x + 9, next_rc.y + 7, next_rc.x + 24, FontRole::UiBold, 12, "›", pal.text_secondary);
                    let vw = r.measure(FontRole::UiBold, 11, &val);
                    let vx = ctl_x + 28 + ((ctl_w - 56 - vw) / 2).max(0);
                    r.draw_text_ellipsis(vx, row_rc.y + 14, ctl_x + ctl_w - 28, FontRole::UiBold, 11, &val, pal.text_primary);
                    state.push_hit(prev_rc, HitId::UniSettingPrev(spec.id));
                    state.push_hit(next_rc, HitId::UniSettingNext(spec.id));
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
    state.push_hit(UiRect::new(x, y, w, h), HitId::None);
    {
        let mut c = r.canvas();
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
        let mut c = r.canvas();
        c.fill_rounded_rect(ix, iy, iw, vram_h, 12, pal.bg_surface);
        c.stroke_rounded_rect(ix, iy, iw, vram_h, 12, pal.border_subtle);

        // 24 LED dots scaled cleanly across inspector width
        let dots = 24usize;
        let led_step = ((iw - 28) as f32) / (dots as f32);
        let filled = ((est.vram_pct as usize) * dots / 100).clamp(1, dots);
        for i in 0..dots {
            let dx = ix + 14 + ((i as f32) * led_step).round() as i32;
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
        let mut c = r.canvas();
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
        let mut c = r.canvas();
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
    state.push_hit(reset_one, HitId::UniResetInspected);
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
        let mut c = r.canvas();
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
    state.push_hit(chg_rc, HitId::UniToggleChangedOnly);
    iy += 42;

    let rst_sec = UiRect::new(ix, iy, iw, 30);
    {
        let mut c = r.canvas();
        if state.hover_id == HitId::UniResetSection {
            c.fill_rounded_rect(rst_sec.x, rst_sec.y, rst_sec.w, rst_sec.h, 8, Rgba::new(255, 255, 255, 12));
        }
    }
    r.draw_text_ellipsis(rst_sec.x + 10, rst_sec.y + 8, rst_sec.x + iw - 8, FontRole::UiMed, 11, uni_t(lang, "Reset section to Balanced defaults"), pal.text_muted);
    state.push_hit(rst_sec, HitId::UniResetSection);
    iy += 38;

    let rst_stock_rc = UiRect::new(ix, iy, iw, 34);
    let rst_stock_hov = state.hover_id == HitId::UniResetStockZeroIntervention;
    let stock_active = state.uni_stock_zero_intervention;
    {
        let mut c = r.canvas();
        let bg = if stock_active {
            with_alpha(pal.success, if rst_stock_hov { 54 } else { 36 })
        } else if rst_stock_hov {
            with_alpha(pal.success, 28)
        } else {
            Rgba::new(255, 255, 255, 10)
        };
        let bd = if stock_active || rst_stock_hov {
            pal.success
        } else {
            with_alpha(pal.success, 130)
        };
        c.fill_rounded_rect(rst_stock_rc.x, rst_stock_rc.y, rst_stock_rc.w, rst_stock_rc.h, 9, bg);
        c.stroke_rounded_rect(rst_stock_rc.x, rst_stock_rc.y, rst_stock_rc.w, rst_stock_rc.h, 9, bd);
    }
    let rst_stock_lbl = if stock_active {
        uni_t(lang, "✓ Stock Active (0 M0 Gfx)")
    } else {
        uni_t(lang, "↺ Reset to Stock (0 M0 Gfx)")
    };
    let rs_tw = r.measure(FontRole::UiBold, 11, rst_stock_lbl);
    r.draw_text_ellipsis(
        rst_stock_rc.x + ((rst_stock_rc.w - rs_tw) / 2).max(6),
        rst_stock_rc.y + 10,
        rst_stock_rc.x + iw - 6,
        FontRole::UiBold,
        11,
        rst_stock_lbl,
        if stock_active || rst_stock_hov { pal.success } else { pal.text_primary },
    );
    state.push_hit(rst_stock_rc, HitId::UniResetStockZeroIntervention);
    iy += 37;
    r.draw_text_ellipsis(
        ix + 4,
        iy,
        ix + iw - 4,
        FontRole::UiReg,
        9,
        uni_t(lang, "Zero M0 preset/INI/env overrides; F4 stays on"),
        if stock_active { pal.success } else { pal.text_muted },
    );
    iy += 20;

    let save_rc = UiRect::new(ix, iy, iw, 34);
    {
        let mut c = r.canvas();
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
    state.push_hit(save_rc, HitId::UniSaveConfig);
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
        let mut c = r.canvas();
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
    state.push_hit(save_rc, HitId::BtnSaveKeys);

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
            let mut c = r.canvas();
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
        state.push_hit(rc, hit);
        cy += 64;
    }

    // F4-Only Quick Mode card
    let f4_rc = UiRect::new(cx, cy + 4, cw, 54);
    {
        let mut c = r.canvas();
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
    state.push_hit(f4_rc, HitId::ToggleModMenuOnly);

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
        let mut c = r.canvas();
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
        let mut c = r.canvas();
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
    state.push_hit(ota_rc, HitId::BtnUpdatePill);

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
            let mut c = r.canvas();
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
        state.push_hit(lrc, *hit);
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
            let mut c = r.canvas();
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
        state.push_hit(row_rc, hit);
        ry += 44;
    }
    cy += card1_h + 10;

    // -------------------------------------------------------------------------
    // Card 2 — Administrator & Elevation Status (compact 84px height)
    // -------------------------------------------------------------------------
    let card2_h = 84;
    {
        let mut c = r.canvas();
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
        let mut c = r.canvas();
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
        let mut c = r.canvas();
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
    state.push_hit(uac_rc, HitId::UniRestartAsAdmin);
    state.push_hit(safe_rc, HitId::BtnSafeLaunch);
    cy += card2_h + 10;

    // -------------------------------------------------------------------------
    // Card 3 — Uninstall & Danger Zone (compact 206px height so all 3 cards fit cleanly!)
    // -------------------------------------------------------------------------
    let card3_h = 206;
    {
        let mut c = r.canvas();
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
        let mut c = r.canvas();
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
    state.push_hit(purge_rc, HitId::TogglePurge);

    // Per-build uninstall row (for currently selected runtime in top bar)
    let active_rt = state.uni_runtime;
    let is_trainer = active_rt == RuntimeTarget::TrainerOnly;
    let is_installed = is_runtime_installed(state, active_rt);
    let build_row = UiRect::new(cx + 14, cy + 92, cw - 28, 48);
    let build_btn = UiRect::new(build_row.x + build_row.w - 196, build_row.y + 8, 182, 32);
    let can_uninst_build = !is_trainer && is_installed;
    let hov_ub = can_uninst_build && state.hover_id == HitId::UniUninstallRuntime(active_rt);
    {
        let mut c = r.canvas();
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
        state.push_hit(build_btn, HitId::UniUninstallRuntime(active_rt));
    }

    // Complete launcher removal row
    let exe_row = UiRect::new(cx + 14, cy + 148, cw - 28, 48);
    let exe_btn = UiRect::new(exe_row.x + exe_row.w - 224, exe_row.y + 8, 210, 32);
    let hov_exe = state.hover_id == HitId::UniUninstallCompleteLauncher;
    {
        let mut c = r.canvas();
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
    state.push_hit(exe_btn, HitId::UniUninstallCompleteLauncher);

    let content_bottom = cy + card3_h + state.uni_scroll_y;
    state.uni_max_scroll = (content_bottom - (y + h) + 20).max(0);
}

fn draw_sticky_launch_dock(r: &mut LauncherRenderer, state: &mut LauncherState, pal: &UniPalette) {
    let (vw, vh) = state.uni_viewport();
    let dy = vh - UNI_DOCK_H;
    state.push_hit(UiRect::new(0, dy, vw, UNI_DOCK_H), HitId::None);
    {
        let mut c = r.canvas();
        c.fill_rect(0, dy, vw, UNI_DOCK_H, pal.bg_topbar);
        c.fill_rect(0, dy, vw, 1, pal.border_strong);
    }

    // Anchor right-side dock controls dynamically to viewport width
    let split_rc = UiRect::new(vw - 52, dy + 11, 38, 42);
    let play_rc = UiRect::new(split_rc.x - 152, dy + 11, 148, 42);
    let pill_x = play_rc.x - 230;
    let text_limit = pill_x - 18;

    // Left: Build / SHA-256 Badge -> opens Activity Log
    let ver_rc = UiRect::new(14, dy + 12, 84, 40);
    {
        let mut c = r.canvas();
        c.fill_rounded_rect(ver_rc.x, ver_rc.y, ver_rc.w, ver_rc.h, 8, pal.bg_elevated);
        c.stroke_rounded_rect(ver_rc.x, ver_rc.y, ver_rc.w, ver_rc.h, 8, pal.border_strong);
    }
    r.draw_text(ver_rc.x + 12, ver_rc.y + 6, ver_rc.x + ver_rc.w - 4, FontRole::MonoBold, 11, &format!("v{APP_VERSION}"), pal.text_primary);
    r.draw_text(ver_rc.x + 10, ver_rc.y + 22, ver_rc.x + ver_rc.w - 4, FontRole::MonoBold, 9, "SHA-256 OK", pal.success);
    state.push_hit(ver_rc, HitId::BtnActivityLog);

    // Status + Runtime Chip + Live Preset Summary (chip placed dynamically after status text)
    let lang = state.language;
    let dock_rt = state.uni_runtime;
    let dock_dot_col = if state.status_banner.is_some() || dock_rt == RuntimeTarget::TrainerOnly {
        pal.success
    } else if state.uni_paths.get(dock_rt).is_some() && !is_runtime_installed(state, dock_rt) {
        pal.accent
    } else if state.uni_paths.get(dock_rt).is_none()
        && universal_ops::port_upstream_repo(dock_rt).host_kind != RepoHostKind::None
    {
        pal.warning
    } else {
        pal.success
    };
    let status_title = if let Some((ref msg, _, _)) = state.status_banner {
        msg.as_str()
    } else if dock_rt != RuntimeTarget::TrainerOnly
        && state.uni_paths.get(dock_rt).is_some()
        && !is_runtime_installed(state, dock_rt)
    {
        uni_t(lang, "Auto-installs M0 on Play")
    } else if dock_rt != RuntimeTarget::TrainerOnly
        && state.uni_paths.get(dock_rt).is_none()
        && universal_ops::port_upstream_repo(dock_rt).host_kind != RepoHostKind::None
    {
        uni_t(lang, "Downloads port on Play")
    } else {
        uni_t(lang, "Ready to play")
    };
    let status_max_w = (text_limit - 126 - 118).max(100);
    let status_w = r.measure(FontRole::UiBold, 13, status_title).clamp(48, status_max_w);
    let chip_x = (126 + status_w + 8).min((text_limit - 112).max(180));
    let chip_w = 160.min((text_limit - chip_x).max(96));
    {
        let mut c = r.canvas();
        c.fill_circle_aa(116.0, (dy + 22) as f32, 4.0, dock_dot_col);
        c.fill_rounded_rect(chip_x, dy + 13, chip_w, 19, 5, Rgba::new(255, 255, 255, 16));
    }
    r.draw_text_ellipsis(126, dy + 15, chip_x - 8, FontRole::UiBold, 13, status_title, pal.text_primary);
    r.draw_text_ellipsis(
        chip_x + 6,
        dy + 16,
        chip_x + chip_w - 6,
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
    let preset_lbl = if state.uni_stock_zero_intervention {
        uni_t(lang, "Stock (0 M0 Gfx)")
    } else {
        uni_t(lang, state.uni_preset.name())
    };
    let summary = format!(
        "{}, {}, {}, {}×{} @ {}Hz",
        preset_lbl,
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
    r.draw_text_ellipsis(112, dy + 37, text_limit - 8, FontRole::UiReg, 11, &summary, pal.text_muted);

    // Quick Console Target Pills (Series S | Series X | PS5 Pro)
    let pill_y = dy + 16;
    {
        let mut c = r.canvas();
        c.fill_rounded_rect(pill_x, pill_y, 216, 32, 8, pal.bg_elevated);
        c.stroke_rounded_rect(pill_x, pill_y, 216, 32, 8, pal.border_strong);
    }
    for (idx, lbl) in ["Series S", "Series X", "PS5 Pro"].iter().enumerate() {
        let rc = UiRect::new(pill_x + 3 + (idx as i32) * 70, pill_y + 3, 68, 26);
        let active = state.uni_dock_target == idx as u8;
        {
            let mut c = r.canvas();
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
        state.push_hit(rc, HitId::UniDockTarget(idx as u8));
    }

    // Slanted Primary PLAY Split Button
    {
        let mut c = r.canvas();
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
    state.push_hit(play_rc, HitId::UniPlayMain);
    state.push_hit(split_rc, HitId::UniPlaySplit);
}

fn draw_launch_popover(r: &mut LauncherRenderer, state: &mut LauncherState, pal: &UniPalette) {
    let (vw, vh) = state.uni_viewport();
    let pw = 256;
    let ph = 204;
    let px = vw - pw - 16;
    let py = vh - UNI_DOCK_H - ph - 8;
    state.push_hit(UiRect::new(px, py, pw, ph), HitId::None);
    {
        let mut c = r.canvas();
        c.fill_rounded_rect(px, py, pw, ph, 12, pal.bg_elevated);
        c.stroke_rounded_rect(px, py, pw, ph, 12, pal.border_strong);
    }
    r.draw_text(px + 14, py + 10, px + pw - 10, FontRole::MonoBold, 10, uni_t(state.language, "DIRECT LAUNCH MODE"), pal.text_muted);

    let opts = [
        (0u8, uni_t(state.language, "Series X • Full Pipeline"), "series-x"),
        (1u8, uni_t(state.language, "Series S • Max FPS"), "series-s"),
        (2u8, uni_t(state.language, "VODKA Launcher / Direct"), "vodka-continued"),
        (3u8, uni_t(state.language, "Trainer-Only Inject (F4)"), "no-gfx"),
        (4u8, uni_t(state.language, "Safe Launch Recovery"), "safe"),
    ];
    for (idx, (id, title, tag)) in opts.iter().enumerate() {
        let rc = UiRect::new(px + 8, py + 30 + (idx as i32) * 33, pw - 16, 30);
        let hover = state.hover_id == HitId::UniQuickLaunch(*id);
        {
            let mut c = r.canvas();
            if hover {
                c.fill_rounded_rect(rc.x, rc.y, rc.w, rc.h, 7, pal.accent_soft);
            }
        }
        r.draw_text(rc.x + 10, rc.y + 8, rc.x + rc.w - 64, FontRole::UiBold, 11, title, pal.text_primary);
        r.draw_text_right(rc.x + rc.w - 8, rc.y + 9, rc.x + rc.w - 64, FontRole::MonoReg, 10, tag, pal.text_muted);
        state.push_hit(rc, HitId::UniQuickLaunch(*id));
    }
}

fn draw_uni_activity_drawer(r: &mut LauncherRenderer, state: &mut LauncherState, pal: &UniPalette) {
    let (vw, vh) = state.uni_viewport();
    let dh = (210.0 * state.drawer_t).round() as i32;
    if dh < 16 {
        return;
    }
    let dx = UNI_RAIL_W + 12;
    let dw = vw - UNI_RAIL_W - 24;
    let dy = vh - UNI_DOCK_H - dh - 8;
    state.push_hit(UiRect::new(dx, dy, dw, dh), HitId::None);
    {
        let mut c = r.canvas();
        c.fill_rounded_rect(dx, dy, dw, dh, 12, Rgba::new(11, 13, 19, 248));
        c.stroke_rounded_rect(dx, dy, dw, dh, 12, pal.border_strong);
    }
    let lang = state.language;
    r.draw_text(dx + 14, dy + 10, dx + 320, FontRole::MonoBold, 11, uni_t(lang, ">_ M0 UNIVERSAL ACTIVITY LOG"), pal.accent);

    let close_rc = UiRect::new(dx + dw - 76, dy + 7, 64, 22);
    let copy_rc = UiRect::new(close_rc.x - 94, dy + 7, 86, 22);
    {
        let mut c = r.canvas();
        c.fill_rounded_rect(copy_rc.x, copy_rc.y, copy_rc.w, copy_rc.h, 6, pal.bg_elevated);
        c.fill_rounded_rect(close_rc.x, close_rc.y, close_rc.w, close_rc.h, 6, pal.bg_elevated);
    }
    let copy_lbl = if state.copied_log_until.is_some() { uni_t(lang, "Copied!") } else { uni_t(lang, "Copy Log") };
    let copy_tw = r.measure(FontRole::UiBold, 10, copy_lbl);
    r.draw_text_ellipsis(
        copy_rc.x + ((copy_rc.w - copy_tw) / 2).max(4),
        copy_rc.y + 4,
        copy_rc.x + copy_rc.w - 4,
        FontRole::UiBold,
        10,
        copy_lbl,
        pal.text_secondary,
    );
    let close_lbl = uni_t(lang, "Close");
    let close_tw = r.measure(FontRole::UiBold, 10, close_lbl);
    r.draw_text_ellipsis(
        close_rc.x + ((close_rc.w - close_tw) / 2).max(4),
        close_rc.y + 4,
        close_rc.x + close_rc.w - 4,
        FontRole::UiBold,
        10,
        close_lbl,
        pal.text_secondary,
    );
    state.push_hit(copy_rc, HitId::DrawerCopyLog);
    state.push_hit(close_rc, HitId::DrawerClose);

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
    let (vw, vh) = state.uni_viewport();
    {
        let mut c = r.canvas();
        c.fill_rect(0, 0, vw, vh, Rgba::new(0, 0, 0, (185.0 * state.modal_t) as u8));
    }
    state.push_hit(UiRect::new(0, 0, vw, vh), HitId::ModalBackdrop);

    let mw = 440;
    let mh = 180;
    let mx = (vw - mw) / 2;
    let my = (vh - mh) / 2;
    {
        let mut c = r.canvas();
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
        uni_t(state.language, "Removes M0 proxy/mod DLL from this build and restores any preserved dxgi_chain.dll cleanly."),
        pal.text_secondary,
    );
    let cancel_rc = UiRect::new(mx + mw - 234, my + mh - 50, 100, 34);
    let confirm_rc = UiRect::new(mx + mw - 124, my + mh - 50, 104, 34);
    {
        let mut c = r.canvas();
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
    state.push_hit(cancel_rc, HitId::ModalCancelUninstall);
    state.push_hit(confirm_rc, HitId::ModalConfirmUninstall);
}

fn draw_uni_uninstall_launcher_modal(
    r: &mut LauncherRenderer,
    state: &mut LauncherState,
    pal: &UniPalette,
) {
    let (vw, vh) = state.uni_viewport();
    let alpha = (195.0 * state.modal_t.max(0.85)).min(220.0) as u8;
    {
        let mut c = r.canvas();
        c.fill_rect(0, 0, vw, vh, Rgba::new(0, 0, 0, alpha));
    }
    state.push_hit(UiRect::new(0, 0, vw, vh), HitId::ModalBackdrop);

    let mw = 468;
    let mh = 196;
    let mx = (vw - mw) / 2;
    let my = (vh - mh) / 2;
    {
        let mut c = r.canvas();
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
        let mut c = r.canvas();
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
    state.push_hit(cancel_rc, HitId::ModalCancelUninstall);
    state.push_hit(confirm_rc, HitId::ModalConfirmUninstallLauncher);
}

#[allow(clippy::too_many_arguments)]
fn draw_saves_view(
    r: &mut LauncherRenderer,
    state: &mut LauncherState,
    pal: &UniPalette,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) {
    let lang = state.language;
    let cx = x + 22;
    let cw = (w - 44).max(600);

    // Pre-compute sorted ports (detected/with-saves first) and dynamic total height
    let mut port_order: Vec<usize> = (0..state.save_snapshot.ports.len()).collect();
    port_order.sort_by_key(|&i| {
        let p = &state.save_snapshot.ports[i];
        let has_saves = p.container_count > 0;
        let has_root = p.save_root.is_some();
        (!has_saves, !has_root, i)
    });

    let card1_h = 92;
    let card2_h = 266;
    let port_row_h = 46;
    let card3_h = 46 + (port_order.len() as i32) * port_row_h + 8;
    let slot_count = state.save_snapshot.vault_slots.len();
    let slot_row_h = 34;
    let card4_h = 46 + if slot_count == 0 { 44 } else { (slot_count as i32) * slot_row_h } + 10;
    let total_h = 18 + card1_h + 12 + card2_h + 12 + card3_h + 12 + card4_h + 22;
    state.uni_max_scroll = (total_h - h).max(0);
    state.uni_scroll_y = state.uni_scroll_y.clamp(0, state.uni_max_scroll);

    let mut cy = y + 16 - state.uni_scroll_y;

    // -------------------------------------------------------------------------
    // Card 1 — Universal Save Vault Banner & Quick Actions
    // -------------------------------------------------------------------------
    let sync_master_on = state.save_prefs.universal_sync_enabled;
    {
        let mut c = r.canvas();
        c.fill_rounded_rect(cx, cy, cw, card1_h, 13, pal.bg_surface);
        c.stroke_rounded_rect(
            cx,
            cy,
            cw,
            card1_h,
            13,
            if sync_master_on {
                with_alpha(pal.accent, 150)
            } else {
                pal.border_strong
            },
        );
        c.fill_rounded_rect(cx + 1, cy + 12, 4, card1_h - 24, 2, pal.accent);
    }
    r.draw_text_ellipsis(
        cx + 18,
        cy + 14,
        cx + cw - 420,
        FontRole::Title,
        17,
        uni_t(lang, "Universal Save Manager"),
        pal.text_primary,
    );
    r.draw_text_ellipsis(
        cx + 18,
        cy + 39,
        cx + cw - 420,
        FontRole::UiReg,
        11,
        uni_t(
            lang,
            "Single Universal Save Vault across all 9 builds with lossless Larp ↔ CNF v2 conversion & rollback backups.",
        ),
        pal.text_secondary,
    );
    let latest_str = match &state.save_snapshot.vault_latest_title {
        Some(t) => format!(
            "Vault: {} slot(s)  ·  Latest: {} ({})  ·  {} rollback backup(s)",
            slot_count,
            t,
            format_unix_timestamp(state.save_snapshot.vault_latest_mtime),
            state.save_snapshot.total_backups
        ),
        None => format!(
            "Vault: Empty  ·  {} rollback backup(s)  ·  Pull from any build below",
            state.save_snapshot.total_backups
        ),
    };
    r.draw_text_ellipsis(
        cx + 18,
        cy + 61,
        cx + cw - 420,
        FontRole::MonoReg,
        10,
        &latest_str,
        pal.accent,
    );

    let open_rc = UiRect::new(cx + cw - 118, cy + 29, 102, 34);
    let sync_rc = UiRect::new(open_rc.x - 196, cy + 29, 186, 34);
    let scan_rc = UiRect::new(sync_rc.x - 84, cy + 29, 76, 34);
    let hov_open = state.hover_id == HitId::UniSaveOpenVault;
    let hov_sync = state.hover_id == HitId::UniSaveSyncAll;
    let hov_scan = state.hover_id == HitId::UniSaveRefresh;
    {
        let mut c = r.canvas();
        c.fill_rounded_rect(
            scan_rc.x,
            scan_rc.y,
            scan_rc.w,
            scan_rc.h,
            8,
            if hov_scan { Rgba::new(40, 48, 68, 255) } else { pal.bg_elevated },
        );
        c.stroke_rounded_rect(scan_rc.x, scan_rc.y, scan_rc.w, scan_rc.h, 8, pal.border_strong);

        let sync_bg = if sync_master_on {
            if hov_sync { Rgba::new(72, 240, 255, 255) } else { pal.accent }
        } else if hov_sync {
            Rgba::new(42, 48, 64, 255)
        } else {
            pal.bg_elevated
        };
        c.fill_rounded_rect(sync_rc.x, sync_rc.y, sync_rc.w, sync_rc.h, 8, sync_bg);
        c.stroke_rounded_rect(
            sync_rc.x,
            sync_rc.y,
            sync_rc.w,
            sync_rc.h,
            8,
            if sync_master_on { pal.accent } else { pal.border_strong },
        );

        c.fill_rounded_rect(
            open_rc.x,
            open_rc.y,
            open_rc.w,
            open_rc.h,
            8,
            if hov_open { Rgba::new(40, 48, 68, 255) } else { pal.bg_elevated },
        );
        c.stroke_rounded_rect(open_rc.x, open_rc.y, open_rc.w, open_rc.h, 8, pal.border_strong);
    }
    for (rc, key, fg) in [
        (scan_rc, "↻ Scan", pal.text_primary),
        (
            sync_rc,
            "⇄ Sync Permitted Builds",
            if sync_master_on { pal.text_on_accent } else { pal.text_secondary },
        ),
        (open_rc, "📂 Open Vault", pal.text_primary),
    ] {
        let lbl = uni_t(lang, key);
        let tw = r.measure(FontRole::UiBold, 10, lbl);
        r.draw_text_ellipsis(
            rc.x + ((rc.w - tw) / 2).max(4),
            rc.y + 10,
            rc.x + rc.w - 4,
            FontRole::UiBold,
            10,
            lbl,
            fg,
        );
    }
    state.push_hit(scan_rc, HitId::UniSaveRefresh);
    state.push_hit(sync_rc, HitId::UniSaveSyncAll);
    state.push_hit(open_rc, HitId::UniSaveOpenVault);
    cy += card1_h + 12;

    // -------------------------------------------------------------------------
    // Card 2 — User Choice & Permissions
    // -------------------------------------------------------------------------
    {
        let mut c = r.canvas();
        c.fill_rounded_rect(cx, cy, cw, card2_h, 13, pal.bg_surface);
        c.stroke_rounded_rect(cx, cy, cw, card2_h, 13, pal.border_subtle);
    }
    r.draw_text(
        cx + 16,
        cy + 12,
        cx + cw - 20,
        FontRole::UiBold,
        13,
        uni_t(lang, "User Choice & Permissions"),
        pal.text_primary,
    );
    let toggles: [(&str, &str, bool, HitId); 4] = [
        (
            "Universal Save Sync (Master Permission)",
            "Master opt-in switch required before multi-build sync or Auto-Sync Before Play can write any saves.",
            state.save_prefs.universal_sync_enabled,
            HitId::UniSaveToggleMaster,
        ),
        (
            "Auto-Sync Before Play",
            "When Master Permission is ON, syncs the active Read+Write build with the Universal Vault right before launch.",
            state.save_prefs.auto_sync_on_play,
            HitId::UniSaveToggleAutoPlay,
        ),
        (
            "Auto-Backup Before Overwrite",
            "Snapshots existing saves before any write (keeps newest 10 rollback backups per build).",
            state.save_prefs.auto_backup,
            HitId::UniSaveToggleBackup,
        ),
        (
            "Include Profile Settings",
            "Includes SettingsProfileSettings when pulling into or pushing from the Universal Vault.",
            state.save_prefs.include_profile_settings,
            HitId::UniSaveToggleProfile,
        ),
    ];
    let mut ry = cy + 38;
    for (title_k, desc_k, is_on, hit) in toggles {
        let row_rc = UiRect::new(cx + 14, ry, cw - 28, 40);
        let hov = state.hover_id == hit;
        {
            let mut c = r.canvas();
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
        r.draw_text(
            row_rc.x + 12,
            row_rc.y + 5,
            row_rc.x + row_rc.w - 72,
            FontRole::UiBold,
            11,
            uni_t(lang, title_k),
            pal.text_primary,
        );
        r.draw_text_ellipsis(
            row_rc.x + 12,
            row_rc.y + 22,
            row_rc.x + row_rc.w - 72,
            FontRole::UiReg,
            10,
            uni_t(lang, desc_k),
            pal.text_muted,
        );
        state.push_hit(row_rc, hit);
        ry += 44;
    }

    // Master Source Selector Row
    let mrow = UiRect::new(cx + 14, ry + 4, cw - 28, 36);
    let mpill = UiRect::new(mrow.x + mrow.w - 208, mrow.y + 5, 198, 26);
    let mhov = state.hover_id == HitId::UniSaveCycleMasterSource;
    let mlabel = match state.save_prefs.master_source {
        None => uni_t(lang, "Auto (Newest Wins)").to_owned(),
        Some(rt) => format!("{} ({})", rt.short_label(), rt.full_label(state.hw.is_amd)),
    };
    {
        let mut c = r.canvas();
        c.fill_rounded_rect(mrow.x, mrow.y, mrow.w, mrow.h, 8, pal.bg_well);
        c.stroke_rounded_rect(mrow.x, mrow.y, mrow.w, mrow.h, 8, pal.border_subtle);
        c.fill_rounded_rect(
            mpill.x,
            mpill.y,
            mpill.w,
            mpill.h,
            6,
            if mhov { pal.accent_soft } else { pal.bg_elevated },
        );
        c.stroke_rounded_rect(
            mpill.x,
            mpill.y,
            mpill.w,
            mpill.h,
            6,
            if mhov { pal.accent } else { pal.border_strong },
        );
    }
    r.draw_text(
        mrow.x + 12,
        mrow.y + 10,
        mpill.x - 10,
        FontRole::UiBold,
        11,
        uni_t(lang, "Master Source:"),
        pal.text_secondary,
    );
    let mtw = r.measure(FontRole::UiBold, 10, &mlabel);
    r.draw_text_ellipsis(
        mpill.x + ((mpill.w - mtw) / 2).max(6),
        mpill.y + 6,
        mpill.x + mpill.w - 6,
        FontRole::UiBold,
        10,
        &mlabel,
        pal.accent,
    );
    state.push_hit(mpill, HitId::UniSaveCycleMasterSource);
    cy += card2_h + 12;

    // -------------------------------------------------------------------------
    // Card 3 — Per-Build Save Permissions & Transfer (All 9 Builds)
    // -------------------------------------------------------------------------
    {
        let mut c = r.canvas();
        c.fill_rounded_rect(cx, cy, cw, card3_h, 13, pal.bg_surface);
        c.stroke_rounded_rect(cx, cy, cw, card3_h, 13, pal.border_subtle);
    }
    r.draw_text(
        cx + 16,
        cy + 13,
        cx + cw - 20,
        FontRole::UiBold,
        13,
        uni_t(lang, "Per-Build Save Permissions & Transfer (9 Builds)"),
        pal.text_primary,
    );
    let mut py = cy + 42;
    for &idx in &port_order {
        let p = state.save_snapshot.ports[idx].clone();
        let perm = state.save_prefs.permission(p.target);
        let row_rc = UiRect::new(cx + 14, py, cw - 28, port_row_h - 6);
        let undo_rc = UiRect::new(row_rc.x + row_rc.w - 72, row_rc.y + 7, 64, 26);
        let push_rc = UiRect::new(undo_rc.x - 72, row_rc.y + 7, 66, 26);
        let pull_rc = UiRect::new(push_rc.x - 72, row_rc.y + 7, 66, 26);
        let perm_rc = UiRect::new(pull_rc.x - 122, row_rc.y + 7, 114, 26);

        let (perm_col, perm_bg) = match perm {
            PortSavePermission::FullSync => (pal.success, Rgba::new(34, 211, 138, 28)),
            PortSavePermission::ReadOnly => (pal.warning, Rgba::new(251, 180, 36, 26)),
            PortSavePermission::Isolated => (pal.danger, Rgba::new(248, 86, 86, 26)),
        };
        let can_pull = perm.can_read() && p.container_count > 0;
        let can_push = perm.can_write() && p.save_root.is_some() && slot_count > 0;
        let can_undo = perm.can_write() && p.backup_count > 0;
        let status_dot = if p.in_sync_with_vault && slot_count > 0 {
            pal.success
        } else if p.container_count > 0 {
            pal.accent
        } else {
            pal.text_muted
        };

        {
            let mut c = r.canvas();
            c.fill_rounded_rect(row_rc.x, row_rc.y, row_rc.w, row_rc.h, 8, pal.bg_well);
            c.stroke_rounded_rect(row_rc.x, row_rc.y, row_rc.w, row_rc.h, 8, pal.border_subtle);
            c.fill_circle_aa((row_rc.x + 14) as f32, (row_rc.y + 20) as f32, 3.6, status_dot);

            // Dialect pill
            let dcol = if p.dialect == crate::save_manager::SaveDialect::Cnf {
                pal.accent_secondary
            } else {
                pal.accent
            };
            c.fill_rounded_rect(row_rc.x + 104, row_rc.y + 11, 52, 18, 4, with_alpha(dcol, 32));
            c.stroke_rounded_rect(row_rc.x + 104, row_rc.y + 11, 52, 18, 4, with_alpha(dcol, 110));

            // Permission pill
            let perm_hov = state.hover_id == HitId::UniSaveCyclePortPerm(p.target);
            c.fill_rounded_rect(perm_rc.x, perm_rc.y, perm_rc.w, perm_rc.h, 6, perm_bg);
            c.stroke_rounded_rect(
                perm_rc.x,
                perm_rc.y,
                perm_rc.w,
                perm_rc.h,
                6,
                if perm_hov { pal.text_primary } else { with_alpha(perm_col, 145) },
            );

            // Pull / Push / Undo buttons
            for (brc, active, bhit) in [
                (pull_rc, can_pull, HitId::UniSavePullFromPort(p.target)),
                (push_rc, can_push, HitId::UniSavePushToPort(p.target)),
                (undo_rc, can_undo, HitId::UniSaveRestorePort(p.target)),
            ] {
                let bhov = active && state.hover_id == bhit;
                c.fill_rounded_rect(
                    brc.x,
                    brc.y,
                    brc.w,
                    brc.h,
                    6,
                    if bhov {
                        pal.accent_soft
                    } else if active {
                        pal.bg_elevated
                    } else {
                        Rgba::new(255, 255, 255, 6)
                    },
                );
                c.stroke_rounded_rect(
                    brc.x,
                    brc.y,
                    brc.w,
                    brc.h,
                    6,
                    if bhov {
                        pal.accent
                    } else if active {
                        pal.border_strong
                    } else {
                        pal.border_subtle
                    },
                );
            }
        }

        r.draw_text(
            row_rc.x + 26,
            row_rc.y + 12,
            row_rc.x + 100,
            FontRole::UiBold,
            11,
            p.target.short_label(),
            pal.text_primary,
        );
        let d_lbl = p.dialect.label();
        let d_tw = r.measure(FontRole::MonoBold, 9, d_lbl);
        r.draw_text(
            row_rc.x + 104 + ((52 - d_tw) / 2).max(2),
            row_rc.y + 13,
            row_rc.x + 154,
            FontRole::MonoBold,
            9,
            d_lbl,
            if p.dialect == crate::save_manager::SaveDialect::Cnf {
                pal.accent_secondary
            } else {
                pal.accent
            },
        );
        let info = if p.container_count > 0 {
            let sync_tag = if p.in_sync_with_vault && slot_count > 0 {
                " · SYNCED"
            } else {
                ""
            };
            format!(
                "{} save(s) · {}{}",
                p.container_count,
                p.latest_title.as_deref().unwrap_or("OK"),
                sync_tag
            )
        } else if p.save_root.is_some() {
            "Ready — no saves yet".to_owned()
        } else {
            "Folder not set on Home".to_owned()
        };
        r.draw_text_ellipsis(
            row_rc.x + 166,
            row_rc.y + 12,
            perm_rc.x - 10,
            FontRole::UiReg,
            10,
            &info,
            if p.container_count > 0 { pal.text_secondary } else { pal.text_muted },
        );

        let perm_lbl = uni_t(lang, perm.short_label());
        let ptw = r.measure(FontRole::UiBold, 10, perm_lbl);
        r.draw_text_ellipsis(
            perm_rc.x + ((perm_rc.w - ptw) / 2).max(3),
            perm_rc.y + 6,
            perm_rc.x + perm_rc.w - 3,
            FontRole::UiBold,
            10,
            perm_lbl,
            perm_col,
        );

        for (brc, key, active) in [
            (pull_rc, "↓ Pull", can_pull),
            (push_rc, "↑ Push", can_push),
            (undo_rc, "↺ Undo", can_undo),
        ] {
            let lbl = uni_t(lang, key);
            let tw = r.measure(FontRole::UiBold, 10, lbl);
            r.draw_text_ellipsis(
                brc.x + ((brc.w - tw) / 2).max(2),
                brc.y + 6,
                brc.x + brc.w - 2,
                FontRole::UiBold,
                10,
                lbl,
                if active { pal.text_primary } else { pal.text_muted },
            );
        }

        state.push_hit(perm_rc, HitId::UniSaveCyclePortPerm(p.target));
        state.push_hit(pull_rc, HitId::UniSavePullFromPort(p.target));
        state.push_hit(push_rc, HitId::UniSavePushToPort(p.target));
        state.push_hit(undo_rc, HitId::UniSaveRestorePort(p.target));
        py += port_row_h;
    }
    cy += card3_h + 12;

    // -------------------------------------------------------------------------
    // Card 4 — Universal Vault Slots
    // -------------------------------------------------------------------------
    {
        let mut c = r.canvas();
        c.fill_rounded_rect(cx, cy, cw, card4_h, 13, pal.bg_surface);
        c.stroke_rounded_rect(cx, cy, cw, card4_h, 13, pal.border_subtle);
    }
    r.draw_text(
        cx + 16,
        cy + 13,
        cx + cw - 20,
        FontRole::UiBold,
        13,
        uni_t(lang, "Universal Vault Slots"),
        pal.text_primary,
    );
    let mut sy = cy + 42;
    if state.save_snapshot.vault_slots.is_empty() {
        r.draw_text_ellipsis(
            cx + 16,
            sy + 8,
            cx + cw - 16,
            FontRole::UiReg,
            11,
            uni_t(
                lang,
                "Vault is empty — click ↓ Pull on any build with saves to populate it.",
            ),
            pal.text_muted,
        );
    } else {
        for slot in state.save_snapshot.vault_slots.clone() {
            let src = UiRect::new(cx + 14, sy, cw - 28, slot_row_h - 4);
            {
                let mut c = r.canvas();
                c.fill_rounded_rect(src.x, src.y, src.w, src.h, 7, pal.bg_well);
                c.stroke_rounded_rect(src.x, src.y, src.w, src.h, 7, pal.border_subtle);
            }
            r.draw_text(
                src.x + 12,
                src.y + 8,
                src.x + 185,
                FontRole::MonoBold,
                10,
                &slot.name,
                if slot.is_profile_settings { pal.warning } else { pal.accent },
            );
            r.draw_text_ellipsis(
                src.x + 190,
                src.y + 8,
                src.x + src.w - 200,
                FontRole::UiMed,
                10,
                &slot.title,
                pal.text_primary,
            );
            let meta = format!(
                "{} KB  ·  {}",
                (slot.size_bytes + 1023) / 1024,
                format_unix_timestamp(slot.mtime_unix)
            );
            r.draw_text_right(
                src.x + src.w - 12,
                src.y + 8,
                src.x + src.w - 196,
                FontRole::MonoReg,
                10,
                &meta,
                pal.text_muted,
            );
            sy += slot_row_h;
        }
    }
}
