//! M0 Mod Menu Setup — Native Windows "Vice Glass" GUI Companion, Preset Selector,
//! Direct Game Launcher, Visual Keybind Matrix & GitHub Updater (`M0-Mod-Menu-Larp.exe`).
//!
//! Zero external `.cmd`, `.ps1`, or `.sh` scripts required:
//! - Self-contained single `.exe` embedding transparent `dxgi.dll`, `rvas.json`, and `names.json`.
//! - Live hardware auto-detection Bento card (GPU, VRAM, CPU, RAM, Display Hz, Active Plan).
//! - Built-in Performance Preset selector (Auto-Tune, Max FPS Series S, Series X Balanced, Max RT 2K/4K, Stock Clean).
//! - Direct `▶ Series X` and `▶ Series S` game launch buttons (plus normal `series-x.cmd` / `series-s.cmd` support).
//! - Built-in GitHub Releases auto-update check (`AntiDajjal/m0-mod-menu`) via native WinHTTP.
//! - Dedicated animated download progress bar with live MB/s transfer speed and ETA for DLSS 5 Neural Engine Runtime.
//! - Visual interactive Keycap Matrix (Menu, GTA VI Trainer, Waypoint Teleport) with Conflict Guard saved to `M0Config.ini`.
//! - Auto-detects `Larp\` folder, supports modern Windows `Browse` dialog & Drag-and-Drop dropzone.
//! - Also supports silent CLI flags: `--install "<path>" [--f4-only] [--preset <name>] [--menu-key K] [--trainer-key K] [--waypoint-key K] [--no-auto-update]`, `--inject [exe_or_pid] [--dll "<custom.dll>"]`, `--export-standalone "<dir>"`, `--preset "<path>" <name>`, `--download-dlss5 "<path>"`, `--stage-streamline "<larp_or_vodka_dir>" "<sdk_dir_or_zip>" [--sha256 "<manifest.txt>"]`, `--reflex2 <off|reflex1|reflex2> "<larp_or_vodka_dir>" [--no-reflex-sleep]`, `--uninstall "<path>" [--purge]`, and `--snapshot-gui "<dir>"`.

#![allow(clippy::too_many_lines)]

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use crate::{i18n_setup, ops, ui_render, ui_state, universal_ops};

use m0_mod_menu::config::{
    HardwareProfile, is_safe_hotkey_vk, parse_hotkey_name, vk_display_name,
};
use m0_mod_menu::updater::{self, UpdateState};

const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

fn parse_cli_hotkeys(args: &[String]) -> ops::HotkeySettings {
    let mut hk = ops::HotkeySettings::default();
    let mut i = 0usize;
    while i < args.len() {
        let a = args[i].as_str();
        if a.eq_ignore_ascii_case("--menu-key")
            && let Some(v) = args.get(i + 1).and_then(|s| parse_hotkey_name(s))
            && is_safe_hotkey_vk(v, false)
        {
            hk.open_vk = v;
            i += 2;
            continue;
        }
        if a.eq_ignore_ascii_case("--trainer-key")
            && let Some(v) = args.get(i + 1).and_then(|s| parse_hotkey_name(s))
            && is_safe_hotkey_vk(v, false)
        {
            hk.trainer_vk = v;
            i += 2;
            continue;
        }
        if a.eq_ignore_ascii_case("--waypoint-key")
            && let Some(v) = args.get(i + 1).and_then(|s| parse_hotkey_name(s))
            && is_safe_hotkey_vk(v, true)
        {
            hk.waypoint_vk = v;
            i += 2;
            continue;
        }
        if a.eq_ignore_ascii_case("--no-auto-update") {
            hk.auto_check_updates = false;
            hk.auto_install_updates = false;
        }
        if a.eq_ignore_ascii_case("--no-auto-install") {
            hk.auto_install_updates = false;
        }
        if a.eq_ignore_ascii_case("--f4-only") || a.eq_ignore_ascii_case("--mod-menu-only") {
            hk.mod_menu_only = true;
        }
        if a.eq_ignore_ascii_case("--lang")
            && let Some(v) = args.get(i + 1)
        {
            hk.language = m0_mod_menu::config::Language::from_name(v);
            i += 2;
            continue;
        }
        i += 1;
    }
    hk
}

fn parse_cli_preset(args: &[String]) -> Result<Option<ops::PresetChoice>, String> {
    let mut i = 0usize;
    while i < args.len() {
        if args[i].eq_ignore_ascii_case("--preset") {
            let Some(val) = args.get(i + 1) else {
                return Err("Missing value after --preset (valid: auto, max-fps, series-x, max-rt-x-2k, max-rt-s-2k, max-rt-x-4k, max-rt-s-4k, max-visuals, ps5-pro, low-vram, dlss5, stock)".into());
            };
            let Some(choice) = ops::PresetChoice::from_cli(val) else {
                return Err(format!(
                    "Unknown preset '{val}' (valid: auto, max-fps, series-x, max-rt-x-2k, max-rt-s-2k, max-rt-x-4k, max-rt-s-4k, max-visuals, ps5-pro, low-vram, dlss5, stock)"
                ));
            };
            return Ok(Some(choice));
        }
        i += 1;
    }
    Ok(None)
}

/// Renders deterministic Vice Glass PNG snapshots of every Desktop Launcher view for visual QA.
fn export_gui_snapshots(out_dir: &Path, edition: ui_state::AppEdition) -> Result<(), String> {
    use ui_state::{AppEdition, LauncherState, LogSeverity, NavTab};

    let mut hw = HardwareProfile::detect_basic();
    hw.probe_dxgi_now();
    let sample_dir = PathBuf::from(r"C:\Games\GTA VI\Larp");
    let hk = ops::HotkeySettings::default();
    let mut renderer = ui_render::LauncherRenderer::new();

    if edition == AppEdition::Universal {
        use ui_state::UniversalTab;
        use universal_ops::RuntimeTarget;

        let mut nv_hw = hw.clone();
        nv_hw.is_nvidia = true;
        nv_hw.is_amd = false;
        nv_hw.is_intel = false;
        nv_hw.gpu_name = "NVIDIA GeForce RTX 5060 Ti".into();
        nv_hw.vram_mb = 16_384;
        nv_hw.display_w = 2560;
        nv_hw.display_h = 1440;
        nv_hw.display_hz = 240;

        let mut st = LauncherState::new_universal(
            nv_hw.clone(),
            Some(RuntimeTarget::Larp),
            Some(PathBuf::from(r"D:\GTA VI\Larp")),
            hk,
        );
        st.uni_paths.larp = Some(PathBuf::from(r"D:\GTA VI\Larp"));
        st.uni_paths.vodka = Some(PathBuf::from(r"D:\GTA VI\Vodka"));
        st.uni_paths.tequila = Some(PathBuf::from(r"D:\GTA VI\Tequila"));
        st.uni_paths.bogdy = Some(PathBuf::from(r"D:\GTA VI\VIctoryBogdy\v3.1.1"));
        st.uni_paths.lmb = Some(PathBuf::from(r"D:\GTA VI\LarpMoreBetter"));
        st.uni_installed = [true, true, false, false, true, false, false, false, false];
        st.uni_features = universal_ops::inspect_features_hub(
            RuntimeTarget::Larp,
            st.uni_paths.larp.as_deref(),
            &nv_hw,
        );
        if let Some(idx) = RuntimeTarget::Bogdy.port_index() {
            st.port_updates[idx] = universal_ops::PortUpdateState::UpdateAvailable {
                local: Some("v3.1.1".into()),
                latest: "v3.4.1".into(),
                download_url: "https://victorybogdy.xyz/git/victory-bogdy/victory-bogdy/releases/download/v3.4.1/victory-amd.exe".into(),
                html_url: "https://victorybogdy.xyz/git/victory-bogdy/victory-bogdy/releases".into(),
                asset_name: "victory-amd.exe".into(),
                asset_size: 46_000_000,
                sha256sums_url: None,
                notes_line: "VIctory Bogdy v3.4.1 Deluxe".into(),
            };
        }
        if let Some(idx) = RuntimeTarget::Tequila.port_index() {
            st.port_updates[idx] = universal_ops::PortUpdateState::UpToDate {
                local: Some("v1.0.1-rc2".into()),
                latest: "v1.0.0".into(),
                html_url: "https://github.com/recompdev/tequila/releases".into(),
            };
        }
        st.already_installed = true;
        st.dlss5_ready = true;
        st.is_elevated = false;
        st.admin_banner_reason = None;
        st.gh_detected = true;
        st.gh_vise_enabled = true;
        st.uni_can_undo_preset = true;
        st.update_state = UpdateState::UpToDate {
            latest_tag: format!("v{APP_VERSION}"),
        };

        for (file, tab) in [
            ("universal_01_home.png", UniversalTab::Home),
            ("universal_02_graphics.png", UniversalTab::Graphics),
            ("universal_03_tuning.png", UniversalTab::Tuning),
            ("universal_04_keybinds.png", UniversalTab::Keybinds),
            ("universal_05_settings.png", UniversalTab::Settings),
            ("universal_06_saves.png", UniversalTab::Saves),
        ] {
            st.uni_tab = tab;
            st.uni_scroll_y = 0;
            renderer.render(&mut st, true);
            ui_render::write_canvas_png(&out_dir.join(file), &renderer.pixels, renderer.w, renderer.h)
                .map_err(|e| format!("write {file}: {e}"))?;
        }

        // Home with crisp UAC Administrator Rights Required Banner on Bogdy NVIDIA
        let mut bogdy_st = LauncherState::new_universal(
            nv_hw,
            Some(RuntimeTarget::Bogdy),
            Some(PathBuf::from(r"D:\GTA VI\VIctoryBogdy\v3.1.1")),
            hk,
        );
        bogdy_st.uni_paths.larp = Some(PathBuf::from(r"D:\GTA VI\Larp"));
        bogdy_st.uni_paths.vodka = Some(PathBuf::from(r"D:\GTA VI\Vodka"));
        bogdy_st.uni_paths.bogdy = Some(PathBuf::from(r"D:\GTA VI\VIctoryBogdy\v3.1.1"));
        bogdy_st.uni_paths.lmb = Some(PathBuf::from(r"D:\GTA VI\LarpMoreBetter"));
        bogdy_st.uni_installed = [true, true, true, false, false, false, false, false, false];
        if let Some(idx) = RuntimeTarget::Bogdy.port_index() {
            bogdy_st.port_updates[idx] = universal_ops::PortUpdateState::UpdateAvailable {
                local: Some("v3.1.1".into()),
                latest: "v3.4.1".into(),
                download_url: "https://victorybogdy.xyz/git/victory-bogdy/victory-bogdy/releases/download/v3.4.1/victory-amd.exe".into(),
                html_url: "https://victorybogdy.xyz/git/victory-bogdy/victory-bogdy/releases".into(),
                asset_name: "victory-amd.exe".into(),
                asset_size: 46_000_000,
                sha256sums_url: None,
                notes_line: "VIctory Bogdy v3.4.1 Deluxe".into(),
            };
        }
        bogdy_st.already_installed = true;
        bogdy_st.is_elevated = false;
        bogdy_st.admin_banner_reason = Some(
            "Administrator rights required for NVIDIA Driver Shader Heap (nvprofile) and protected folder fixes."
                .into(),
        );
        bogdy_st.uni_tab = UniversalTab::Home;
        bogdy_st.uni_scroll_y = 0;
        bogdy_st.update_state = UpdateState::UpToDate {
            latest_tag: format!("v{APP_VERSION}"),
        };
        renderer.render(&mut bogdy_st, true);
        ui_render::write_canvas_png(
            &out_dir.join("universal_06_admin_banner.png"),
            &renderer.pixels,
            renderer.w,
            renderer.h,
        )
        .map_err(|e| format!("write universal_06_admin_banner.png: {e}"))?;

        // Localized Universal Home snapshots (Turkish + Simplified Chinese)
        st.uni_tab = UniversalTab::Home;
        st.uni_scroll_y = 0;
        for (file, lang) in [
            ("universal_07_tr.png", m0_mod_menu::config::Language::Turkish),
            ("universal_08_zh.png", m0_mod_menu::config::Language::Chinese),
        ] {
            st.language = lang;
            st.uni_cfg.language = lang;
            renderer.render(&mut st, true);
            ui_render::write_canvas_png(&out_dir.join(file), &renderer.pixels, renderer.w, renderer.h)
                .map_err(|e| format!("write {file}: {e}"))?;
        }

        // Uninstalled upstream port (VIctory Suspect) showing 1-click ⬇ Download button
        st.language = m0_mod_menu::config::Language::English;
        st.uni_cfg.language = m0_mod_menu::config::Language::English;
        st.uni_paths.suspect = None;
        st.uni_runtime = RuntimeTarget::Suspect;
        st.uni_tab = UniversalTab::Home;
        st.uni_scroll_y = 0;
        if let Some(idx) = RuntimeTarget::Suspect.port_index() {
            st.port_updates[idx] = universal_ops::PortUpdateState::UpdateAvailable {
                local: None,
                latest: "v3.2.2".into(),
                download_url: "https://github.com/recompdev/suspect/releases/download/v3.2.2/Suspect-Native-v3.2.2.zip".into(),
                html_url: "https://github.com/recompdev/suspect/releases".into(),
                asset_name: "Suspect-Native-v3.2.2.zip".into(),
                asset_size: 48_000_000,
                sha256sums_url: None,
                notes_line: "VIctory Suspect v3.2.2".into(),
            };
        }
        st.sync_universal_runtime_status();
        renderer.render(&mut st, true);
        ui_render::write_canvas_png(
            &out_dir.join("universal_09_suspect_download.png"),
            &renderer.pixels,
            renderer.w,
            renderer.h,
        )
        .map_err(|e| format!("write universal_09_suspect_download.png: {e}"))?;
        return Ok(());
    }

    if edition == AppEdition::VictoryBogdyNvidia {
        let bogdy_sample = PathBuf::from(r"D:\VIctoryBogdy\v3.1.1");
        let mut st = LauncherState::new_bogdy(
            hw,
            Some(bogdy_sample),
            hk,
            ops::PresetChoice::SmartBalanced,
        );
        st.path_valid = true;
        st.already_installed = true;
        st.bogdy_streamline_shield = false;
        st.bogdy_nvprofile_ok = Some(true);
        st.bogdy_env_patched = true;
        st.bogdy_cache_dir = r"D:\VIctoryBogdy\bogdy-cache".into();
        st.bogdy_rt_enabled = true;
        st.bogdy_rt_prepared = true;
        st.bogdy_skip_intro = true;
        st.bogdy_dualsense_on = true;
        st.bogdy_dlssnr_ready = true;
        st.update_state = UpdateState::UpToDate {
            latest_tag: format!("v{APP_VERSION}"),
        };

        st.theme = ui_state::LauncherTheme::CyberViolet;
        renderer.render(&mut st, true);
        ui_render::write_canvas_png(
            &out_dir.join("bogdy_01_dashboard.png"),
            &renderer.pixels,
            renderer.w,
            renderer.h,
        )
        .map_err(|e| format!("write bogdy_01_dashboard.png: {e}"))?;

        st.active_tab = NavTab::Settings;
        st.nav_pill_y = 4.0;
        renderer.render(&mut st, true);
        ui_render::write_canvas_png(
            &out_dir.join("bogdy_02_settings.png"),
            &renderer.pixels,
            renderer.w,
            renderer.h,
        )
        .map_err(|e| format!("write bogdy_02_settings.png: {e}"))?;
        return Ok(());
    }

    if edition == AppEdition::VodkaBooster {
        let vodka_sample = PathBuf::from(r"C:\Games\GTA VI\vodka-win64");
        let mut st = LauncherState::new_vodka(
            hw,
            Some(vodka_sample),
            hk,
            ops::PresetChoice::SmartBalanced,
        );
        st.path_valid = true;
        st.already_installed = false;
        st.dlss5_ready = false;
        st.update_state = UpdateState::UpToDate {
            latest_tag: format!("v{APP_VERSION}"),
        };

        // 1. Reference 1: Obsidian Blue (Dashboard)
        st.theme = ui_state::LauncherTheme::ObsidianBlue;
        renderer.render(&mut st, true);
        ui_render::write_canvas_png(
            &out_dir.join("vodka_01_obsidian.png"),
            &renderer.pixels,
            renderer.w,
            renderer.h,
        )
        .map_err(|e| format!("write vodka_01_obsidian.png: {e}"))?;

        // 2. Reference 2: Monster Plush (Dashboard with DLSS 5 Installed badge)
        st.theme = ui_state::LauncherTheme::MonsterPlush;
        st.dlss5_ready = true;
        renderer.render(&mut st, true);
        ui_render::write_canvas_png(
            &out_dir.join("vodka_02_plush.png"),
            &renderer.pixels,
            renderer.w,
            renderer.h,
        )
        .map_err(|e| format!("write vodka_02_plush.png: {e}"))?;
        st.dlss5_ready = false;

        // 3. Settings Tab (Obsidian Blue) with Language + Launcher Theme selector
        st.theme = ui_state::LauncherTheme::ObsidianBlue;
        st.active_tab = NavTab::Settings;
        st.nav_pill_y = 3.0;
        renderer.render(&mut st, true);
        ui_render::write_canvas_png(
            &out_dir.join("vodka_03_settings_obsidian.png"),
            &renderer.pixels,
            renderer.w,
            renderer.h,
        )
        .map_err(|e| format!("write vodka_03_settings_obsidian.png: {e}"))?;

        // 4. Settings Tab (Monster Plush)
        st.theme = ui_state::LauncherTheme::MonsterPlush;
        renderer.render(&mut st, true);
        ui_render::write_canvas_png(
            &out_dir.join("vodka_04_settings_plush.png"),
            &renderer.pixels,
            renderer.w,
            renderer.h,
        )
        .map_err(|e| format!("write vodka_04_settings_plush.png: {e}"))?;

        // 4b. Cyber Violet (Dashboard + Settings)
        st.theme = ui_state::LauncherTheme::CyberViolet;
        st.active_tab = NavTab::Dashboard;
        st.nav_pill_y = 0.0;
        st.dlss5_ready = true;
        renderer.render(&mut st, true);
        ui_render::write_canvas_png(
            &out_dir.join("vodka_09_cyber_violet.png"),
            &renderer.pixels,
            renderer.w,
            renderer.h,
        )
        .map_err(|e| format!("write vodka_09_cyber_violet.png: {e}"))?;
        st.dlss5_ready = false;

        st.active_tab = NavTab::Settings;
        st.nav_pill_y = 3.0;
        renderer.render(&mut st, true);
        ui_render::write_canvas_png(
            &out_dir.join("vodka_10_settings_cyber.png"),
            &renderer.pixels,
            renderer.w,
            renderer.h,
        )
        .map_err(|e| format!("write vodka_10_settings_cyber.png: {e}"))?;

        // 5. Keybinds Tab (Obsidian Blue)
        st.theme = ui_state::LauncherTheme::ObsidianBlue;
        st.active_tab = NavTab::Keybinds;
        st.nav_pill_y = 2.0;
        st.keys_dirty = true;
        renderer.render(&mut st, true);
        ui_render::write_canvas_png(
            &out_dir.join("vodka_05_keybinds_obsidian.png"),
            &renderer.pixels,
            renderer.w,
            renderer.h,
        )
        .map_err(|e| format!("write vodka_05_keybinds_obsidian.png: {e}"))?;

        // 6. Localized Dashboard PNGs (Turkish + Simplified Chinese)
        st.active_tab = NavTab::Dashboard;
        st.nav_pill_y = 0.0;
        st.keys_dirty = false;
        st.already_installed = true;
        for (tag, lang) in [
            ("tr", m0_mod_menu::config::Language::Turkish),
            ("zh", m0_mod_menu::config::Language::Chinese),
        ] {
            st.language = lang;
            renderer.render(&mut st, true);
            ui_render::write_canvas_png(
                &out_dir.join(format!("vodka_06_{tag}.png")),
                &renderer.pixels,
                renderer.w,
                renderer.h,
            )
            .map_err(|e| format!("write vodka_06_{tag}.png: {e}"))?;
        }
        return Ok(());
    }

    if edition.is_standalone_only() {
        let mut st = LauncherState::new_standalone(hw, hk);
        st.update_state = UpdateState::UpToDate {
            latest_tag: format!("v{APP_VERSION}"),
        };
        st.standalone_procs = vec![
            ops::TargetProcess {
                pid: 18420,
                exe_name: "victory.exe".into(),
                port_tag: "VICTORY",
                already_injected: false,
                is_known_port: true,
                has_dx12: true,
                access_denied: false,
            },
            ops::TargetProcess {
                pid: 12044,
                exe_name: "foxhunter.exe".into(),
                port_tag: "FOXHUNTER",
                already_injected: false,
                is_known_port: true,
                has_dx12: true,
                access_denied: false,
            },
            ops::TargetProcess {
                pid: 9412,
                exe_name: "vodka.exe".into(),
                port_tag: "VODKA",
                already_injected: true,
                is_known_port: true,
                has_dx12: true,
                access_denied: false,
            },
        ];
        st.selected_pid = Some(18420);
        st.auto_inject_standalone = true;
        st.toggle_auto_inj_t = 1.0;

        renderer.render(&mut st, true);
        ui_render::write_canvas_png(
            &out_dir.join("standalone_01_injector.png"),
            &renderer.pixels,
            renderer.w,
            renderer.h,
        )
        .map_err(|e| format!("write standalone_01_injector.png: {e}"))?;

        st.active_tab = NavTab::Keybinds;
        st.nav_pill_y = 1.0;
        renderer.render(&mut st, true);
        ui_render::write_canvas_png(
            &out_dir.join("standalone_02_keybinds.png"),
            &renderer.pixels,
            renderer.w,
            renderer.h,
        )
        .map_err(|e| format!("write standalone_02_keybinds.png: {e}"))?;

        st.active_tab = NavTab::Settings;
        st.nav_pill_y = 2.0;
        renderer.render(&mut st, true);
        ui_render::write_canvas_png(
            &out_dir.join("standalone_03_settings.png"),
            &renderer.pixels,
            renderer.w,
            renderer.h,
        )
        .map_err(|e| format!("write standalone_03_settings.png: {e}"))?;

        for (tag, lang) in [
            ("zh", m0_mod_menu::config::Language::Chinese),
            ("tr", m0_mod_menu::config::Language::Turkish),
        ] {
            st.language = lang;
            st.active_tab = NavTab::Standalone;
            st.nav_pill_y = 0.0;
            renderer.render(&mut st, true);
            ui_render::write_canvas_png(
                &out_dir.join(format!("standalone_04_injector_{tag}.png")),
                &renderer.pixels,
                renderer.w,
                renderer.h,
            )
            .map_err(|e| format!("write standalone_04_injector_{tag}.png: {e}"))?;

            st.active_tab = NavTab::Settings;
            st.nav_pill_y = 2.0;
            renderer.render(&mut st, true);
            ui_render::write_canvas_png(
                &out_dir.join(format!("standalone_05_settings_{tag}.png")),
                &renderer.pixels,
                renderer.w,
                renderer.h,
            )
            .map_err(|e| format!("write standalone_05_settings_{tag}.png: {e}"))?;
        }
        return Ok(());
    }

    // 1. Dashboard (ready to update)
    let mut st = LauncherState::new(
        hw.clone(),
        Some(sample_dir.clone()),
        hk,
        ops::PresetChoice::SmartBalanced,
    );
    st.path_valid = true;
    st.already_installed = true;
    st.dlss5_ready = false;
    st.update_state = UpdateState::UpToDate {
        latest_tag: format!("v{APP_VERSION}"),
    };
    renderer.render(&mut st, true);
    ui_render::write_canvas_png(
        &out_dir.join("setup_01_dashboard.png"),
        &renderer.pixels,
        renderer.w,
        renderer.h,
    )
    .map_err(|e| format!("write setup_01_dashboard.png: {e}"))?;

    // 1a. Dashboard with F4 Mod Menu Only mode active
    st.mod_menu_only = true;
    st.toggle_mod_only_t = 1.0;
    renderer.render(&mut st, true);
    ui_render::write_canvas_png(
        &out_dir.join("setup_01a_dashboard_f4_only.png"),
        &renderer.pixels,
        renderer.w,
        renderer.h,
    )
    .map_err(|e| format!("write setup_01a_dashboard_f4_only.png: {e}"))?;
    st.mod_menu_only = false;
    st.toggle_mod_only_t = 0.0;

    // 1b. AMD Radeon RX 9070 XT Dashboard preview (FSR 4.1.2 + AMD DLSS 5 coexistence)
    let mut hw_amd = hw.clone();
    hw_amd.update_gpu_full(m0_mod_menu::config::DxgiGpuInfo {
        name: "AMD Radeon RX 9070 XT".into(),
        vendor_id: 0x1002,
        device_id: 0x7550,
        vram_mb: 16_384,
    });
    let mut st_amd = LauncherState::new(
        hw_amd,
        Some(sample_dir.clone()),
        hk,
        ops::PresetChoice::SmartBalanced,
    );
    st_amd.path_valid = true;
    st_amd.already_installed = true;
    st_amd.fsr_latest_ready = false;
    st_amd.update_state = UpdateState::UpToDate {
        latest_tag: format!("v{APP_VERSION}"),
    };
    renderer.render(&mut st_amd, true);
    ui_render::write_canvas_png(
        &out_dir.join("setup_01b_dashboard_amd.png"),
        &renderer.pixels,
        renderer.w,
        renderer.h,
    )
    .map_err(|e| format!("write setup_01b_dashboard_amd.png: {e}"))?;

    // 2. Dashboard with Dedicated Download Progress Panel active
    st.download.active = true;
    st.download.stage = "Downloading".to_owned();
    st.download.done_bytes = 48_900_000;
    st.download.total_bytes = 121_950_000;
    st.download.speed_mbps = 18.4;
    st.download.eta_secs = 4;
    st.dl_progress_t = st.download.fraction();
    renderer.render(&mut st, true);
    ui_render::write_canvas_png(
        &out_dir.join("setup_02_dashboard_downloading.png"),
        &renderer.pixels,
        renderer.w,
        renderer.h,
    )
    .map_err(|e| format!("write setup_02_dashboard_downloading.png: {e}"))?;
    st.download.reset();
    st.dl_progress_t = 0.0;

    // 2b. Standalone Universal Injector (all ports: Darner, Larp, Clancy, Victory, etc.)
    st.active_tab = NavTab::Standalone;
    st.nav_pill_y = st.nav_slot_target();
    st.standalone_procs = vec![
        ops::TargetProcess {
            pid: 14820,
            exe_name: "darner.exe".into(),
            port_tag: "DARNER",
            already_injected: false,
            is_known_port: true,
            has_dx12: true,
            access_denied: false,
        },
        ops::TargetProcess {
            pid: 9412,
            exe_name: "larp.exe".into(),
            port_tag: "LARP",
            already_injected: true,
            is_known_port: true,
            has_dx12: true,
            access_denied: false,
        },
    ];
    st.selected_pid = Some(14820);
    st.auto_inject_standalone = true;
    st.toggle_auto_inj_t = 1.0;
    renderer.render(&mut st, true);
    ui_render::write_canvas_png(
        &out_dir.join("setup_02b_standalone.png"),
        &renderer.pixels,
        renderer.w,
        renderer.h,
    )
    .map_err(|e| format!("write setup_02b_standalone.png: {e}"))?;
    st.standalone_procs.clear();
    st.selected_pid = None;
    st.auto_inject_standalone = false;
    st.toggle_auto_inj_t = 0.0;

    // 3. Keybinds Matrix (interactive keycap cards + unsaved bar)
    st.active_tab = NavTab::Keybinds;
    st.nav_pill_y = st.nav_slot_target();
    st.keys_dirty = true;
    st.capturing_slot = 0;
    renderer.render(&mut st, true);
    ui_render::write_canvas_png(
        &out_dir.join("setup_03_keybinds.png"),
        &renderer.pixels,
        renderer.w,
        renderer.h,
    )
    .map_err(|e| format!("write setup_03_keybinds.png: {e}"))?;

    // 4. Settings + Danger Zone + Confirmation Modal
    st.active_tab = NavTab::Settings;
    st.nav_pill_y = st.nav_slot_target();
    st.keys_dirty = false;
    st.toggle_upd_t = 1.0;
    st.toggle_auto_inst_t = 1.0;
    st.toggle_mod_only_t = 1.0;
    st.mod_menu_only = true;
    st.toggle_purge_t = 0.0;
    renderer.render(&mut st, true);
    ui_render::write_canvas_png(
        &out_dir.join("setup_04_settings.png"),
        &renderer.pixels,
        renderer.w,
        renderer.h,
    )
    .map_err(|e| format!("write setup_04_settings.png: {e}"))?;
    st.mod_menu_only = false;
    st.toggle_mod_only_t = 0.0;

    st.confirm_uninstall_open = true;
    st.modal_t = 1.0;
    renderer.render(&mut st, true);
    ui_render::write_canvas_png(
        &out_dir.join("setup_04b_settings_modal.png"),
        &renderer.pixels,
        renderer.w,
        renderer.h,
    )
    .map_err(|e| format!("write setup_04b_settings_modal.png: {e}"))?;
    st.confirm_uninstall_open = false;
    st.modal_t = 0.0;

    // 5. Activity Log Collapsible Terminal Drawer open on Dashboard
    st.active_tab = NavTab::Dashboard;
    st.nav_pill_y = 0.0;
    st.push_log(
        LogSeverity::Success,
        "Installed dxgi.dll (M0 Mod Menu) and verified Larp\\M0ModMenu\\rvas.json",
    );
    st.push_log(
        LogSeverity::Info,
        "Applied Auto-Tune (Smart Balanced): DLSS + FG 4x, Dedicated VRAM.",
    );
    st.push_log(
        LogSeverity::Warn,
        "Optional DLSS 5 Neural Engine Runtime not yet installed (click Download DLSS 5).",
    );
    st.log_drawer_open = true;
    st.drawer_t = 1.0;
    renderer.render(&mut st, true);
    ui_render::write_canvas_png(
        &out_dir.join("setup_05_activity_log.png"),
        &renderer.pixels,
        renderer.w,
        renderer.h,
    )
    .map_err(|e| format!("write setup_05_activity_log.png: {e}"))?;
    st.log_drawer_open = false;
    st.drawer_t = 0.0;

    // 6. Localized Launcher QA snapshots (Simplified Chinese + Turkish)
    for (tag, lang) in [
        ("zh", m0_mod_menu::config::Language::Chinese),
        ("tr", m0_mod_menu::config::Language::Turkish),
    ] {
        st.language = lang;
        st.active_tab = NavTab::Dashboard;
        st.nav_pill_y = 0.0;
        renderer.render(&mut st, true);
        ui_render::write_canvas_png(
            &out_dir.join(format!("setup_06_dashboard_{tag}.png")),
            &renderer.pixels,
            renderer.w,
            renderer.h,
        )
        .map_err(|e| format!("write setup_06_dashboard_{tag}.png: {e}"))?;

        st.active_tab = NavTab::Settings;
        st.nav_pill_y = 3.0;
        renderer.render(&mut st, true);
        ui_render::write_canvas_png(
            &out_dir.join(format!("setup_07_settings_{tag}.png")),
            &renderer.pixels,
            renderer.w,
            renderer.h,
        )
        .map_err(|e| format!("write setup_07_settings_{tag}.png: {e}"))?;

        st.active_tab = NavTab::Keybinds;
        st.nav_pill_y = 2.0;
        renderer.render(&mut st, true);
        ui_render::write_canvas_png(
            &out_dir.join(format!("setup_08_keybinds_{tag}.png")),
            &renderer.pixels,
            renderer.w,
            renderer.h,
        )
        .map_err(|e| format!("write setup_08_keybinds_{tag}.png: {e}"))?;

        st.active_tab = NavTab::Standalone;
        st.nav_pill_y = 1.0;
        renderer.render(&mut st, true);
        ui_render::write_canvas_png(
            &out_dir.join(format!("setup_09_standalone_{tag}.png")),
            &renderer.pixels,
            renderer.w,
            renderer.h,
        )
        .map_err(|e| format!("write setup_09_standalone_{tag}.png: {e}"))?;
    }

    Ok(())
}

fn cleanup_previous_setup_backups_async() {
    let Ok(cur_exe) = std::env::current_exe() else {
        return;
    };
    let Some(dir) = cur_exe.parent().map(Path::to_path_buf) else {
        return;
    };
    let exe_name = cur_exe
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("M0-Mod-Menu-Larp.exe")
        .to_owned();
    let _ = std::thread::Builder::new()
        .name("m0-cleanup-old-exe".into())
        .spawn(move || {
            for attempt in 0..12 {
                let removed = updater::cleanup_stale_old_files(&dir, &exe_name);
                if removed > 0 || attempt >= 11 {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(125));
            }
        });
}

pub fn run_app(edition: ui_state::AppEdition) {
    let args: Vec<String> = std::env::args().collect();
    cleanup_previous_setup_backups_async();

    // Developer visual QA snapshot mode (renders all Vice Glass desktop views to PNGs)
    if args.len() >= 3 && args[1].eq_ignore_ascii_case("--snapshot-gui") {
        let out_dir = PathBuf::from(&args[2]);
        match export_gui_snapshots(&out_dir, edition) {
            Ok(()) => {
                println!("[M0] Exported Vice Glass snapshots to {}", out_dir.display());
                std::process::exit(0);
            }
            Err(e) => {
                eprintln!("[M0 ERROR] {e}");
                std::process::exit(1);
            }
        }
    }

    // Optional silent CLI mode for universal standalone injection (Larp, Darner, Clancy, Victory, etc.)
    if args.len() >= 2 && args[1].eq_ignore_ascii_case("--inject") {
        let mut hw = HardwareProfile::detect_basic();
        hw.probe_dxgi_now();
        let mut hk = parse_cli_hotkeys(&args);
        hk.mod_menu_only = true;
        let mut target_arg: Option<String> = None;
        let mut custom_dll: Option<PathBuf> = None;
        let mut i = 2usize;
        while i < args.len() {
            let a = args[i].as_str();
            if a.eq_ignore_ascii_case("--dll")
                && let Some(v) = args.get(i + 1)
            {
                custom_dll = Some(PathBuf::from(v));
                i += 2;
                continue;
            }
            if !a.starts_with("--") && target_arg.is_none() {
                target_arg = Some(a.to_owned());
            }
            i += 1;
        }
        let procs = ops::scan_injectable_processes(true);
        let chosen = if let Some(ref t) = target_arg {
            if let Ok(pid) = t.parse::<u32>() {
                procs
                    .into_iter()
                    .find(|p| p.pid == pid)
                    .or(Some(ops::TargetProcess {
                        pid,
                        exe_name: format!("PID {pid}"),
                        port_tag: "PID",
                        already_injected: false,
                        is_known_port: false,
                        has_dx12: true,
                        access_denied: false,
                    }))
            } else {
                let tl = t.to_ascii_lowercase();
                procs
                    .into_iter()
                    .find(|p| p.exe_name.to_ascii_lowercase() == tl || p.exe_name.to_ascii_lowercase().contains(&tl))
            }
        } else {
            procs.into_iter().find(|p| p.is_known_port)
        };
        let Some(target) = chosen else {
            eprintln!(
                "[M0 ERROR] No running GTA VI port found (launch Larp, Darner, Clancy, Victory, or pass --inject <exe_or_pid>)."
            );
            std::process::exit(1);
        };
        match ops::inject_standalone_m0(
            target.pid,
            &target.exe_name,
            &hw,
            hk,
            custom_dll.as_deref(),
        ) {
            Ok(lines) => {
                for l in lines {
                    println!("[M0] {l}");
                }
                std::process::exit(0);
            }
            Err(e) => {
                eprintln!("[M0 ERROR] {e}");
                std::process::exit(1);
            }
        }
    }

    if args.len() >= 3 && args[1].eq_ignore_ascii_case("--export-standalone") {
        let dst = PathBuf::from(&args[2]);
        let mut hw = HardwareProfile::detect_basic();
        hw.probe_dxgi_now();
        let mut hk = parse_cli_hotkeys(&args);
        hk.mod_menu_only = true;
        match ops::export_standalone_to_folder(&dst, &hw, hk) {
            Ok(lines) => {
                for l in lines {
                    println!("[M0] {l}");
                }
                std::process::exit(0);
            }
            Err(e) => {
                eprintln!("[M0 ERROR] {e}");
                std::process::exit(1);
            }
        }
    }

    // Safe Launch one-run recovery CLI mode (no FG/RT/RR, scale=0.5, saved config untouched)
    if args.len() >= 3 && args[1].eq_ignore_ascii_case("--safe-start") {
        let p = PathBuf::from(&args[2]);
        match ops::safe_launch_game(&p, edition) {
            Ok(msg) => {
                println!("[M0] {msg}");
                std::process::exit(0);
            }
            Err(e) => {
                eprintln!("[M0 ERROR] {e}");
                std::process::exit(1);
            }
        }
    }

    // Optional silent CLI mode for mod managers / power users
    if args.len() >= 3 && args[1].eq_ignore_ascii_case("--install") {
        let p = PathBuf::from(&args[2]);
        let mut hw = HardwareProfile::detect_basic();
        hw.probe_dxgi_now();
        let hk = parse_cli_hotkeys(&args);
        let cli_preset = match parse_cli_preset(&args[3..]) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("[M0 ERROR] {e}");
                std::process::exit(1);
            }
        };
        let install_res = if edition.is_lmb() {
            ops::install_m0_lmb(
                &p,
                &hw,
                hk,
                cli_preset.unwrap_or(ops::PresetChoice::KeepCurrent),
            )
        } else if edition.is_bogdy() {
            ops::install_m0_bogdy(&p, &hw, hk)
        } else if edition.is_vodka() {
            ops::install_m0_vodka(&p, &hw, hk)
        } else {
            ops::install_m0(&p, &hw, hk)
        };
        match install_res {
            Ok(lines) => {
                for l in lines {
                    println!("[M0] {l}");
                }
                if !edition.is_lmb()
                    && !hk.mod_menu_only
                    && let Some(preset) = cli_preset
                    && preset != ops::PresetChoice::KeepCurrent
                {
                    let preset_res = if edition.is_bogdy() {
                        ops::apply_preset_to_bogdy(&p, &hw, hk, preset)
                    } else if edition.is_vodka() {
                        ops::apply_preset_to_vodka(&p, &hw, hk, preset)
                    } else {
                        ops::apply_preset_to_larp(&p, &hw, hk, preset)
                    };
                    match preset_res {
                        Ok(plines) => {
                            for l in plines {
                                println!("[M0] {l}");
                            }
                        }
                        Err(e) => {
                            eprintln!("[M0 ERROR] {e}");
                            std::process::exit(1);
                        }
                    }
                }
                std::process::exit(0);
            }
            Err(e) => {
                eprintln!("[M0 ERROR] {e}");
                std::process::exit(1);
            }
        }
    }
    if args.len() >= 4 && args[1].eq_ignore_ascii_case("--preset") {
        let p = PathBuf::from(&args[2]);
        let Some(preset) = ops::PresetChoice::from_cli(&args[3]) else {
            eprintln!(
                "[M0 ERROR] Unknown preset '{}' (valid: auto, max-fps, series-x, max-rt-x-2k, max-rt-s-2k, max-rt-x-4k, max-rt-s-4k, max-visuals, ps5-pro, low-vram, dlss5, stock)",
                args[3]
            );
            std::process::exit(1);
        };
        let mut hw = HardwareProfile::detect_basic();
        hw.probe_dxgi_now();
        let norm_dir = if edition.is_lmb() {
            ops::normalize_lmb_dir(&p)
        } else if edition.is_bogdy() {
            ops::normalize_bogdy_dir(&p)
        } else if edition.is_vodka() {
            ops::normalize_vodka_dir(&p)
        } else {
            ops::normalize_larp_dir(&p)
        };
        let mut hk = norm_dir
            .map(|d| ops::load_hotkeys_from_larp(&d, &hw))
            .unwrap_or_default();
        let cli_hk = parse_cli_hotkeys(&args[4..]);
        if args.iter().any(|a| a.eq_ignore_ascii_case("--menu-key")) {
            hk.open_vk = cli_hk.open_vk;
        }
        if args.iter().any(|a| a.eq_ignore_ascii_case("--trainer-key")) {
            hk.trainer_vk = cli_hk.trainer_vk;
        }
        if args.iter().any(|a| a.eq_ignore_ascii_case("--waypoint-key")) {
            hk.waypoint_vk = cli_hk.waypoint_vk;
        }
        if args.iter().any(|a| a.eq_ignore_ascii_case("--no-auto-update")) {
            hk.auto_check_updates = false;
            hk.auto_install_updates = false;
        }
        if args.iter().any(|a| a.eq_ignore_ascii_case("--no-auto-install")) {
            hk.auto_install_updates = false;
        }
        let preset_res = if edition.is_lmb() {
            ops::apply_preset_to_lmb(&p, &hw, hk, preset)
        } else if edition.is_bogdy() {
            ops::apply_preset_to_bogdy(&p, &hw, hk, preset)
        } else if edition.is_vodka() {
            ops::apply_preset_to_vodka(&p, &hw, hk, preset)
        } else {
            ops::apply_preset_to_larp(&p, &hw, hk, preset)
        };
        match preset_res {
            Ok(lines) => {
                for l in lines {
                    println!("[M0] {l}");
                }
                std::process::exit(0);
            }
            Err(e) => {
                eprintln!("[M0 ERROR] {e}");
                std::process::exit(1);
            }
        }
    }
    if args.len() >= 3 && args[1].eq_ignore_ascii_case("--uninstall") {
        let p = PathBuf::from(&args[2]);
        let purge = args.iter().any(|a| a.eq_ignore_ascii_case("--purge"));
        let uninstall_res = if edition.is_lmb() {
            ops::uninstall_m0_lmb(&p, purge)
        } else if edition.is_bogdy() {
            ops::uninstall_m0_bogdy(&p, purge)
        } else if edition.is_vodka() {
            ops::uninstall_m0_vodka(&p, purge)
        } else {
            ops::uninstall_m0(&p, purge)
        };
        match uninstall_res {
            Ok(lines) => {
                for l in lines {
                    println!("[M0] {l}");
                }
                std::process::exit(0);
            }
            Err(e) => {
                eprintln!("[M0 ERROR] {e}");
                std::process::exit(1);
            }
        }
    }

    if args.len() >= 3 && args[1].eq_ignore_ascii_case("--download-dlss5") {
        let p = PathBuf::from(&args[2]);
        match ops::download_and_install_dlss5_runtime(&p, |done, total, stage| {
            if total > 0 {
                let pct = ((done as f64 / total as f64) * 100.0).min(100.0);
                println!(
                    "[M0 DLSS5] {stage}: {pct:.0}% ({:.1} / {:.1} MB)",
                    done as f64 / (1024.0 * 1024.0),
                    total as f64 / (1024.0 * 1024.0)
                );
            } else {
                println!("[M0 DLSS5] {stage}");
            }
        }) {
            Ok(lines) => {
                for l in lines {
                    println!("[M0] {l}");
                }
                std::process::exit(0);
            }
            Err(e) => {
                eprintln!("[M0 ERROR] {e}");
                std::process::exit(1);
            }
        }
    }

    if args.len() >= 3 && args[1].eq_ignore_ascii_case("--download-amdnr") {
        let p = PathBuf::from(&args[2]);
        let auto_launch = args.iter().any(|a| a.eq_ignore_ascii_case("--launch"));
        match ops::download_and_verify_amdnr_launcher(&p, auto_launch, |done, total, stage| {
            if total > 0 {
                let pct = ((done as f64 / total as f64) * 100.0).min(100.0);
                println!(
                    "[M0 AMDNR Launcher] {stage}: {pct:.0}% ({:.1} / {:.1} MB)",
                    done as f64 / (1024.0 * 1024.0),
                    total as f64 / (1024.0 * 1024.0)
                );
            } else {
                println!("[M0 AMDNR Launcher] {stage}");
            }
        }) {
            Ok(lines) => {
                for l in lines {
                    println!("[M0] {l}");
                }
                std::process::exit(0);
            }
            Err(e) => {
                eprintln!("[M0 ERROR] {e}");
                std::process::exit(1);
            }
        }
    }

    if args.len() >= 3 && args[1].eq_ignore_ascii_case("--download-fsr") {
        let p = PathBuf::from(&args[2]);
        match ops::download_and_install_fsr_runtime(&p, |done, total, stage| {
            if total > 0 {
                let pct = ((done as f64 / total as f64) * 100.0).min(100.0);
                println!(
                    "[M0 FSR 4.1.2] {stage}: {pct:.0}% ({:.1} / {:.1} MB)",
                    done as f64 / (1024.0 * 1024.0),
                    total as f64 / (1024.0 * 1024.0)
                );
            } else {
                println!("[M0 FSR 4.1.2] {stage}");
            }
        }) {
            Ok(lines) => {
                for l in lines {
                    println!("[M0] {l}");
                }
                std::process::exit(0);
            }
            Err(e) => {
                eprintln!("[M0 ERROR] {e}");
                std::process::exit(1);
            }
        }
    }

    if args.len() >= 4 && args[1].eq_ignore_ascii_case("--stage-streamline") {
        let port_dir = PathBuf::from(&args[2]);
        let sdk_src = PathBuf::from(&args[3]);
        let mut manifest: Option<PathBuf> = None;
        let mut i = 4usize;
        while i < args.len() {
            if args[i].eq_ignore_ascii_case("--sha256")
                && let Some(v) = args.get(i + 1)
            {
                manifest = Some(PathBuf::from(v));
                i += 2;
                continue;
            }
            i += 1;
        }
        match ops::stage_streamline_runtime(&port_dir, &sdk_src, manifest.as_deref()) {
            Ok(lines) => {
                for l in lines {
                    println!("[M0 Streamline] {l}");
                }
                std::process::exit(0);
            }
            Err(e) => {
                eprintln!("[M0 ERROR] {e}");
                std::process::exit(1);
            }
        }
    }

    if args.len() >= 3 && args[1].eq_ignore_ascii_case("--stage-latewarp") {
        let port_dir = PathBuf::from(&args[2]);
        let src_dll = args.get(3).filter(|a| !a.starts_with("--")).map(PathBuf::from);
        let skip_sig = args.iter().any(|a| a.eq_ignore_ascii_case("--allow-unsigned"));
        match ops::stage_latewarp_ngx_dll(&port_dir, src_dll.as_deref(), !skip_sig) {
            Ok(lines) => {
                for l in lines {
                    println!("[M0 Latewarp] {l}");
                }
                std::process::exit(0);
            }
            Err(e) => {
                eprintln!("[M0 ERROR] {e}");
                std::process::exit(1);
            }
        }
    }

    if args.len() >= 4 && args[1].eq_ignore_ascii_case("--reflex2") {
        let mode = m0_mod_menu::config::ReflexMode::from_str(&args[2]);
        let port_dir = PathBuf::from(&args[3]);
        let reflex_sleep = if args.iter().any(|a| a.eq_ignore_ascii_case("--no-reflex-sleep")) {
            Some(false)
        } else if args.iter().any(|a| a.eq_ignore_ascii_case("--reflex-sleep")) {
            Some(true)
        } else {
            None
        };
        let mut hw = HardwareProfile::detect_basic();
        hw.probe_dxgi_now();
        match ops::apply_reflex_mode_to_port(&port_dir, mode, reflex_sleep, &hw) {
            Ok(lines) => {
                for l in lines {
                    println!("[M0 Reflex] {l}");
                }
                std::process::exit(0);
            }
            Err(e) => {
                eprintln!("[M0 ERROR] {e}");
                std::process::exit(1);
            }
        }
    }

    if args.len() >= 2 && args[1].eq_ignore_ascii_case("--self-update") {
        let mut larp_arg: Option<PathBuf> = None;
        let mut i = 2usize;
        while i < args.len() {
            if args[i].eq_ignore_ascii_case("--larp-dir")
                && let Some(v) = args.get(i + 1)
            {
                larp_arg = Some(PathBuf::from(v));
                i += 2;
                continue;
            }
            i += 1;
        }
        let upd = updater::check_latest_github_release_blocking(APP_VERSION);
        match upd {
            UpdateState::UpToDate { latest_tag } => {
                println!("[M0] Already up to date ({latest_tag}).");
                std::process::exit(0);
            }
            ref st @ UpdateState::UpdateAvailable {
                ref latest_tag,
                ref sha256sums_url,
                ..
            } => {
                let legacy_kind = universal_ops::RuntimeTarget::from_edition(edition).legacy_kind();
                let target_url = st
                    .preferred_universal_exe_url(legacy_kind)
                    .map(str::to_owned);
                let Some(exe_url) = target_url else {
                    eprintln!("[M0 ERROR] Release {latest_tag} has no matching EXE asset.");
                    std::process::exit(1);
                };
                match updater::self_update_setup_exe_blocking(
                    latest_tag,
                    &exe_url,
                    sha256sums_url.as_deref(),
                    larp_arg.as_deref(),
                    |done, total, stage| {
                        if total > 0 {
                            let pct = ((done as f64 / total as f64) * 100.0).min(100.0);
                            println!("[M0 UPDATE] {stage}: {pct:.0}%");
                        } else {
                            println!("[M0 UPDATE] {stage}");
                        }
                    },
                ) {
                    Ok(res) => {
                        println!(
                            "[M0] Updated to {} (SHA-256 verified={}) -> {}",
                            res.latest_tag,
                            res.sha256_verified,
                            res.relaunched_exe.display()
                        );
                        std::process::exit(0);
                    }
                    Err(e) => {
                        eprintln!("[M0 ERROR] Self-update failed: {e}");
                        std::process::exit(1);
                    }
                }
            }
            UpdateState::Offline(e) => {
                eprintln!("[M0 ERROR] GitHub offline: {e}");
                std::process::exit(1);
            }
            _ => std::process::exit(0),
        }
    }

    // Parse optional --post-update <prev_ver> / --larp-dir <path> (from self-update relaunch)
    // or a direct drag-and-drop path onto M0-Mod-Menu-Larp.exe.
    let mut initial_arg: Option<PathBuf> = None;
    let mut post_update_from: Option<String> = None;
    let mut migrated_from_exe: Option<String> = None;
    let mut cli_runtime_override: Option<universal_ops::RuntimeTarget> = None;
    let mut cli_lang_override: Option<m0_mod_menu::config::Language> = None;
    let mut cli_theme_override: Option<ui_state::LauncherTheme> = None;
    let mut idx = 1usize;
    while idx < args.len() {
        let a = args[idx].as_str();
        if a.eq_ignore_ascii_case("--post-update") {
            if let Some(prev) = args.get(idx + 1) {
                post_update_from = Some(prev.clone());
                idx += 2;
                continue;
            }
        } else if a.eq_ignore_ascii_case("--migrated-from") {
            if let Some(prev_exe) = args.get(idx + 1) {
                migrated_from_exe = Some(prev_exe.clone());
                idx += 2;
                continue;
            }
        } else if a.eq_ignore_ascii_case("--runtime") {
            if let Some(rt) = args.get(idx + 1).and_then(|s| universal_ops::RuntimeTarget::from_cli(s)) {
                cli_runtime_override = Some(rt);
                idx += 2;
                continue;
            }
        } else if a.eq_ignore_ascii_case("--larp-dir") {
            if let Some(dir) = args.get(idx + 1) {
                initial_arg = Some(PathBuf::from(dir));
                idx += 2;
                continue;
            }
        } else if a.eq_ignore_ascii_case("--lang") {
            if let Some(v) = args.get(idx + 1) {
                cli_lang_override = Some(m0_mod_menu::config::Language::from_name(v));
                idx += 2;
                continue;
            }
        } else if a.eq_ignore_ascii_case("--theme") {
            if let Some(v) = args.get(idx + 1) {
                cli_theme_override = Some(ui_state::LauncherTheme::from_name(v));
                idx += 2;
                continue;
            }
        } else if !a.starts_with("--") && initial_arg.is_none() {
            initial_arg = Some(PathBuf::from(a));
        }
        idx += 1;
    }

    #[cfg(windows)]
    win_gui::run_gui(
        edition,
        initial_arg,
        post_update_from,
        migrated_from_exe,
        cli_runtime_override,
        cli_lang_override,
        cli_theme_override,
    );
}

const LAUNCH_DEBOUNCE_MS: u64 = 5_000;

/// Single-flight debounce guard preventing accidental double-clicks on PLAY from spawning two
/// separate GTA VI / `Americas` instances while the first process is still initializing.
fn check_launch_single_flight(
    last_launch: Option<std::time::Instant>,
    now: std::time::Instant,
) -> Result<(), u64> {
    if let Some(prev) = last_launch {
        let elapsed_ms = now.saturating_duration_since(prev).as_millis() as u64;
        if elapsed_ms < LAUNCH_DEBOUNCE_MS {
            return Err(LAUNCH_DEBOUNCE_MS - elapsed_ms);
        }
    }
    Ok(())
}

/// Cross-port single-instance guard: returns `true` if ANY GTA VI PC port host (`larp.exe`,
/// `vodka.exe`, `victory-amd.exe`, `tequila.exe`, `suspect-*.exe`, `Mandy.exe`, `leila.exe`,
/// or `game_scarlett_master.exe`) is already running.
fn is_any_game_port_running() -> bool {
    ops::is_larp_running()
        || ops::is_vodka_running()
        || ops::is_bogdy_running()
        || ops::is_tequila_running()
        || ops::is_suspect_running()
        || ops::is_mandy_running()
        || ops::is_leila_running()
}

/// Maps `HitId::UniQuickLaunch(mode)` popover entries (`0 = Series X`, `1 = Series S`) onto
/// `LauncherState::uni_dock_target` (`0 = Series S`, `1 = Series X`, `2 = PS5 Pro`).
#[inline]
const fn map_quick_launch_dock_target(mode: u8) -> u8 {
    match mode {
        0 => 1, // Series X • Full Pipeline
        1 => 0, // Series S • Max FPS
        _ => 1,
    }
}

/// Normalizes a newly downloaded or browsed port directory for `rt`, falling back to `raw`.
fn normalize_port_dir_for_runtime(rt: universal_ops::RuntimeTarget, raw: &Path) -> PathBuf {
    match rt {
        universal_ops::RuntimeTarget::Larp => ops::normalize_larp_dir(raw),
        universal_ops::RuntimeTarget::Vodka => ops::normalize_vodka_dir(raw),
        universal_ops::RuntimeTarget::Bogdy => ops::normalize_bogdy_dir(raw),
        universal_ops::RuntimeTarget::Lmb => ops::normalize_lmb_dir(raw),
        universal_ops::RuntimeTarget::Tequila => ops::normalize_tequila_dir(raw),
        universal_ops::RuntimeTarget::Suspect => ops::normalize_suspect_dir(raw),
        universal_ops::RuntimeTarget::Mandy => ops::normalize_mandy_dir(raw),
        universal_ops::RuntimeTarget::Leila => ops::normalize_leila_dir(raw),
        universal_ops::RuntimeTarget::Cnf => ops::normalize_cnf_dir(raw),
        universal_ops::RuntimeTarget::TrainerOnly => Some(raw.to_path_buf()),
    }
    .unwrap_or_else(|| raw.to_path_buf())
}

/// Returns `true` when switching to `rt` should automatically trigger a background upstream check.
#[inline]
fn should_auto_check_port_on_select(
    rt: universal_ops::RuntimeTarget,
    state: &universal_ops::PortUpdateState,
) -> bool {
    matches!(state, universal_ops::PortUpdateState::Idle)
        && universal_ops::port_upstream_repo(rt).host_kind != universal_ops::RepoHostKind::None
}

/// Resolves the official release page URL to open in the browser when a host rate-limits downloads (HTTP 429).
fn resolve_rate_limit_fallback_url(rt: universal_ops::RuntimeTarget, html_url: &str) -> String {
    let trimmed = html_url.trim();
    if !trimmed.is_empty() {
        trimmed.to_owned()
    } else {
        universal_ops::port_upstream_repo(rt).html_url.to_owned()
    }
}

/// Ensures M0 Mod Menu (embedded DLL + trainer DB) is installed and up to date in `dir` before
/// launching `rt`. Returns `Ok(true)` if M0 was freshly installed or refreshed, `Ok(false)` if
/// already current (zero wasted disk writes on normal Play). Preserves `StockClean` (0 M0 Gfx).
fn ensure_active_port_m0_installed_for_play(
    st: &mut ui_state::LauncherState,
    rt: universal_ops::RuntimeTarget,
    dir: &Path,
) -> Result<bool, String> {
    if rt == universal_ops::RuntimeTarget::TrainerOnly {
        return Ok(false);
    }
    if !universal_ops::port_m0_needs_install_or_refresh(rt, dir) {
        return Ok(false);
    }
    let hw = st.hw.clone();
    let mut hk = st.current_hotkeys();
    if matches!(
        rt,
        universal_ops::RuntimeTarget::Lmb
            | universal_ops::RuntimeTarget::Cnf
            | universal_ops::RuntimeTarget::Leila
    ) {
        hk.mod_menu_only = true;
    } else {
        hk.mod_menu_only = false;
    }
    let stock_clean = st.uni_stock_zero_intervention
        || ui_state::LauncherState::is_stock_zero_intervention(&st.uni_cfg);
    // Under StockClean (0 M0 Gfx) or Custom, pass KeepCurrent to `install_m0_lmb` so auto-install
    // ONLY stages M0ModMenu.dll + trainer DB and performs ZERO edits to `lmb.toml`!
    let lmb_preset = if stock_clean || st.uni_preset == universal_ops::Top5Preset::Custom {
        ops::PresetChoice::KeepCurrent
    } else {
        st.uni_preset.to_preset_choice()
    };
    let res = match rt {
        universal_ops::RuntimeTarget::Larp => ops::install_m0(dir, &hw, hk),
        universal_ops::RuntimeTarget::Vodka => ops::install_m0_vodka(dir, &hw, hk),
        universal_ops::RuntimeTarget::Bogdy => ops::install_m0_bogdy(dir, &hw, hk),
        universal_ops::RuntimeTarget::Lmb => ops::install_m0_lmb(dir, &hw, hk, lmb_preset),
        universal_ops::RuntimeTarget::Tequila => ops::install_m0_tequila(dir, &hw, hk),
        universal_ops::RuntimeTarget::Suspect => ops::install_m0_suspect(dir, &hw, hk),
        universal_ops::RuntimeTarget::Mandy => ops::install_m0_mandy(dir, &hw, hk),
        universal_ops::RuntimeTarget::Leila => ops::install_m0_leila(dir, &hw, hk),
        universal_ops::RuntimeTarget::Cnf => ops::install_m0_cnf(dir, &hw, hk),
        universal_ops::RuntimeTarget::TrainerOnly => return Ok(false),
    };
    match res {
        Ok(lines) => {
            for l in lines {
                if l.starts_with("WARN:") {
                    st.push_log(ui_state::LogSeverity::Warn, l);
                } else {
                    st.push_log(ui_state::LogSeverity::Success, l);
                }
            }
            st.sync_universal_runtime_status();
            st.push_log(
                ui_state::LogSeverity::Success,
                format!("Auto-installed/updated M0 for {} before launch.", rt.short_label()),
            );
            Ok(true)
        }
        Err(e) => {
            let low = e.to_ascii_lowercase();
            if !st.is_elevated
                && (low.contains("access is denied")
                    || low.contains("permission denied")
                    || low.contains("os error 5"))
            {
                st.admin_banner_reason = Some(format!(
                    "Administrator rights required to install M0 into {} ({e}).",
                    dir.display()
                ));
            }
            Err(e)
        }
    }
}

fn is_interactive_hit(hit: ui_state::HitId) -> bool {
    !matches!(
        hit,
        ui_state::HitId::None | ui_state::HitId::TitleDrag | ui_state::HitId::ModalBackdrop
    )
}

fn resolve_mouse_up_click(
    hit: ui_state::HitId,
    was_pressed: ui_state::HitId,
    lx: i32,
    ly: i32,
    press_pos: (i32, i32),
    pressed_rect: Option<ui_state::UiRect>,
) -> ui_state::HitId {
    if hit == was_pressed && hit != ui_state::HitId::None {
        hit
    } else if was_pressed != ui_state::HitId::None && is_interactive_hit(was_pressed) {
        let within_slop = (lx - press_pos.0).abs() <= 6 && (ly - press_pos.1).abs() <= 6;
        let within_rect = pressed_rect.is_some_and(|rc| {
            lx >= rc.x - 4
                && lx < rc.x + rc.w + 4
                && ly >= rc.y - 4
                && ly < rc.y + rc.h + 4
        });
        if within_slop || within_rect {
            was_pressed
        } else {
            ui_state::HitId::None
        }
    } else {
        ui_state::HitId::None
    }
}

#[cfg(windows)]
mod win_gui {
    use super::*;
    use std::cell::{Cell, OnceCell, RefCell};
    use std::ffi::c_void;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::{Duration, Instant};

    use m0_mod_menu::theme;
    use windows::Win32::Foundation::{
        COLORREF, HANDLE, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM,
    };
    use windows::Win32::Graphics::Gdi::*;
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
        CoTaskMemFree, CoUninitialize,
    };
    use windows::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
    use windows::Win32::UI::Controls::WM_MOUSELEAVE;
    use windows::Win32::UI::HiDpi::{
        DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForWindow, SetProcessDpiAwarenessContext,
    };
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        GetKeyState, ReleaseCapture, SetCapture, SetFocus, TME_LEAVE, TRACKMOUSEEVENT,
        TrackMouseEvent,
    };
    use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
    use windows::Win32::UI::Shell::{
        FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, FileOpenDialog, IFileOpenDialog,
        SIGDN_FILESYSPATH,
    };
    use windows::Win32::UI::WindowsAndMessaging::*;
    use windows::core::{PCWSTR, w};

    use crate::ui_render::LauncherRenderer;
    use crate::ui_state::{
        BASE_H, BASE_W, HitId, LauncherState, LogSeverity, NavTab, PATH_EDIT_H, PATH_EDIT_W,
        PATH_EDIT_X, PATH_EDIT_Y, UNI_MIN_H, UNI_MIN_W, UniversalTab,
    };

    #[link(name = "dwmapi")]
    unsafe extern "system" {
        fn DwmSetWindowAttribute(
            hwnd: HWND,
            dw_attribute: u32,
            pv_attribute: *const c_void,
            cb_attribute: u32,
        ) -> i32;
    }

    const WM_APP_UPDATE_DONE: u32 = WM_APP + 1;
    const WM_APP_DLSS5_PROGRESS: u32 = WM_APP + 2;
    const WM_APP_DLSS5_DONE: u32 = WM_APP + 3;
    const WM_APP_SELF_UPDATE_DONE: u32 = WM_APP + 4;
    const WM_APP_BOGDY_NVPROFILE_DONE: u32 = WM_APP + 5;
    const WM_APP_PORT_UPDATE_CHECK_DONE: u32 = WM_APP + 6;
    const WM_APP_PORT_UPDATE_PROGRESS: u32 = WM_APP + 7;
    const WM_APP_PORT_UPDATE_INSTALL_DONE: u32 = WM_APP + 8;
    const WM_APP_FEATURE_PROGRESS: u32 = WM_APP + 9;
    const WM_APP_FEATURE_DONE: u32 = WM_APP + 10;
    const WM_APP_BG_INSTALL_DONE: u32 = WM_APP + 11;
    const WM_APP_NVPROFILE_PROBE_DONE: u32 = WM_APP + 13;

    static NVPROFILE_PROBE_INFLIGHT: AtomicBool = AtomicBool::new(false);
    static NVPROFILE_PROBE_RESULT: OnceLock<
        Mutex<Option<(universal_ops::RuntimeTarget, Option<bool>)>>,
    > = OnceLock::new();
    fn nvprofile_probe_result_lock()
        -> &'static Mutex<Option<(universal_ops::RuntimeTarget, Option<bool>)>>
    {
        NVPROFILE_PROBE_RESULT.get_or_init(|| Mutex::new(None))
    }

    struct BgInstallOutcome {
        logs: Vec<(LogSeverity, String)>,
        banner: String,
        banner_ok: bool,
        perm_err_reason: Option<String>,
        bogdy_nvprofile_dir: Option<PathBuf>,
        trigger_gpu_dl: bool,
    }
    static BG_INSTALL_RESULT: OnceLock<Mutex<Option<BgInstallOutcome>>> = OnceLock::new();
    fn bg_install_result_lock() -> &'static Mutex<Option<BgInstallOutcome>> {
        BG_INSTALL_RESULT.get_or_init(|| Mutex::new(None))
    }
    const ID_EDIT_PATH: i32 = 101;
    const ANIM_TIMER_ID: usize = 1;
    const SCAN_TIMER_ID: usize = 2;
    const CLOSE_ON_PLAY_TIMER_ID: usize = 3;
    const BANNER_TIMER_ID: usize = 4;
    const CF_UNICODETEXT_FMT: u32 = 13;

    #[derive(Clone, Default)]
    struct Dlss5ProgressMsg {
        done: u64,
        total: u64,
        stage: String,
    }

    static DLSS5_PROGRESS: OnceLock<Mutex<Dlss5ProgressMsg>> = OnceLock::new();
    static DLSS5_RESULT: OnceLock<Mutex<Option<Result<Vec<String>, String>>>> = OnceLock::new();
    static SELF_UPDATE_RESULT: OnceLock<Mutex<Option<Result<updater::SelfUpdateResult, String>>>> =
        OnceLock::new();
    static BOGDY_NVPROFILE_RESULT: OnceLock<Mutex<Option<ops::BogdyNvProfileOutcome>>> =
        OnceLock::new();
    #[derive(Clone, Default)]
    struct PortInstallProgressMsg {
        rt: Option<universal_ops::RuntimeTarget>,
        asset_name: Option<String>,
        done: u64,
        total: u64,
        stage: String,
    }

    struct PortInstallOutcome {
        rt: universal_ops::RuntimeTarget,
        target_dir: PathBuf,
        is_fresh_install: bool,
        latest: String,
        html_url: String,
        checked_fallback: Option<universal_ops::PortUpdateState>,
        res: Result<Vec<String>, String>,
    }

    static PORT_CHECK_RESULTS: OnceLock<
        Mutex<Vec<(universal_ops::RuntimeTarget, universal_ops::PortUpdateState)>>,
    > = OnceLock::new();
    static PORT_INSTALL_PROGRESS: OnceLock<Mutex<PortInstallProgressMsg>> = OnceLock::new();
    static PORT_INSTALL_RESULT: OnceLock<Mutex<Option<PortInstallOutcome>>> = OnceLock::new();
    static FEATURE_PROGRESS: OnceLock<Mutex<(Option<universal_ops::FeatureId>, Dlss5ProgressMsg)>> =
        OnceLock::new();
    static FEATURE_RESULT: OnceLock<
        Mutex<Option<(universal_ops::FeatureId, Result<Vec<String>, String>)>>,
    > = OnceLock::new();
    fn port_check_results_lock() -> &'static Mutex<Vec<(universal_ops::RuntimeTarget, universal_ops::PortUpdateState)>> {
        PORT_CHECK_RESULTS.get_or_init(|| Mutex::new(Vec::new()))
    }
    fn port_install_progress_lock() -> &'static Mutex<PortInstallProgressMsg> {
        PORT_INSTALL_PROGRESS.get_or_init(|| Mutex::new(PortInstallProgressMsg::default()))
    }
    fn port_install_result_lock() -> &'static Mutex<Option<PortInstallOutcome>> {
        PORT_INSTALL_RESULT.get_or_init(|| Mutex::new(None))
    }
    fn feature_progress_lock() -> &'static Mutex<(Option<universal_ops::FeatureId>, Dlss5ProgressMsg)> {
        FEATURE_PROGRESS.get_or_init(|| Mutex::new((None, Dlss5ProgressMsg::default())))
    }
    fn feature_result_lock() -> &'static Mutex<Option<(universal_ops::FeatureId, Result<Vec<String>, String>)>> {
        FEATURE_RESULT.get_or_init(|| Mutex::new(None))
    }

    fn trigger_port_upstream_checks(hwnd: HWND, only_target: Option<universal_ops::RuntimeTarget>) {
        let (targets, gpu_vendor): (
            Vec<(universal_ops::RuntimeTarget, Option<PathBuf>)>,
            universal_ops::PortGpuVendor,
        ) = with_app(|ctx| {
            let mut st = ctx.ui.borrow_mut();
            let vendor = universal_ops::PortGpuVendor::from_hw(&st.hw);
            let mut out = Vec::new();
            for rt in universal_ops::RuntimeTarget::ALL {
                let Some(idx) = rt.port_index() else {
                    continue;
                };
                if only_target.is_some_and(|only| only != rt) {
                    continue;
                }
                if matches!(
                    st.port_updates[idx],
                    universal_ops::PortUpdateState::Checking
                        | universal_ops::PortUpdateState::Downloading { .. }
                ) {
                    continue;
                }
                let dir = st.uni_paths.get(rt).map(PathBuf::from);
                let is_active_upstream = rt == st.uni_runtime
                    && universal_ops::port_upstream_repo(rt).host_kind
                        != universal_ops::RepoHostKind::None;
                if only_target.is_none() && dir.is_none() && !is_active_upstream {
                    continue;
                }
                st.port_updates[idx] = universal_ops::PortUpdateState::Checking;
                out.push((rt, dir));
            }
            (out, vendor)
        })
        .unwrap_or((Vec::new(), universal_ops::PortGpuVendor::Nvidia));
        if targets.is_empty() {
            return;
        }
        request_repaint(hwnd);
        let hwnd_raw = hwnd.0 as usize;
        std::thread::spawn(move || {
            for (rt, dir) in targets {
                let state = universal_ops::check_port_upstream_update_for_vendor(
                    rt,
                    dir.as_deref(),
                    gpu_vendor,
                );
                if let Ok(mut g) = port_check_results_lock().lock() {
                    g.push((rt, state));
                }
                unsafe {
                    let _ = PostMessageW(
                        Some(HWND(hwnd_raw as *mut c_void)),
                        WM_APP_PORT_UPDATE_CHECK_DONE,
                        WPARAM(0),
                        LPARAM(0),
                    );
                }
            }
        });
    }

    fn start_port_upstream_update_download(
        hwnd: HWND,
        target_override: Option<universal_ops::RuntimeTarget>,
    ) {
        enum PortDownloadSeed {
            Ready {
                latest: String,
                asset_name: String,
                download_url: String,
                sha256sums_url: Option<String>,
                html_url: String,
            },
            CheckFirst,
        }

        let job = with_app(|ctx| {
            let mut st = ctx.ui.borrow_mut();
            if st.uni_feature_busy.is_some() || st.download.active {
                st.push_log(LogSeverity::Warn, "Another download/update action is already running.");
                return None;
            }
            let rt = target_override.unwrap_or(st.uni_runtime);
            let idx = rt.port_index()?;
            let repo = universal_ops::port_upstream_repo(rt);
            if repo.host_kind == universal_ops::RepoHostKind::None {
                return None;
            }
            let existing_dir = st.uni_paths.get(rt).map(PathBuf::from);
            let is_fresh_install = existing_dir.is_none();
            let target_dir = existing_dir
                .unwrap_or_else(|| universal_ops::default_port_install_dir(rt, &st.uni_paths));

            let (seed, initial_asset, initial_size, initial_stage, busy_label) =
                match &st.port_updates[idx] {
                    universal_ops::PortUpdateState::UpdateAvailable {
                        latest,
                        asset_name,
                        download_url,
                        sha256sums_url,
                        asset_size,
                        html_url,
                        ..
                    } => (
                        PortDownloadSeed::Ready {
                            latest: latest.clone(),
                            asset_name: asset_name.clone(),
                            download_url: download_url.clone(),
                            sha256sums_url: sha256sums_url.clone(),
                            html_url: html_url.clone(),
                        },
                        asset_name.clone(),
                        *asset_size,
                        "Connecting".to_owned(),
                        format!("{} {latest}", rt.short_label()),
                    ),
                    universal_ops::PortUpdateState::Downloading { .. }
                    | universal_ops::PortUpdateState::Checking => return None,
                    _ if is_fresh_install => (
                        PortDownloadSeed::CheckFirst,
                        format!("{} latest", rt.short_label()),
                        0,
                        "Checking release".to_owned(),
                        format!("{} latest", rt.short_label()),
                    ),
                    _ => return None,
                };

            st.port_updates[idx] = universal_ops::PortUpdateState::Downloading {
                asset_name: initial_asset.clone(),
                done_bytes: 0,
                total_bytes: initial_size,
                stage: initial_stage.clone(),
            };
            st.uni_feature_busy = Some((
                None,
                busy_label,
                0,
                initial_size,
                initial_stage,
            ));
            if is_fresh_install {
                st.push_log(
                    LogSeverity::Info,
                    format!(
                        "Downloading fresh {} release into {}...",
                        rt.short_label(),
                        target_dir.display()
                    ),
                );
            } else if let PortDownloadSeed::Ready {
                ref latest,
                ref asset_name,
                ..
            } = seed
            {
                st.push_log(
                    LogSeverity::Info,
                    format!("Downloading {} update {latest} ({asset_name})...", rt.short_label()),
                );
            }
            let gpu_vendor = universal_ops::PortGpuVendor::from_hw(&st.hw);
            Some((rt, target_dir, is_fresh_install, seed, gpu_vendor))
        })
        .flatten();
        let Some((rt, target_dir, is_fresh_install, seed, gpu_vendor)) = job else {
            return;
        };
        request_repaint(hwnd);
        let hwnd_raw = hwnd.0 as usize;
        std::thread::spawn(move || {
            let post_progress = |asset_override: Option<String>, done: u64, total: u64, stage: &str| {
                if let Ok(mut p) = port_install_progress_lock().lock() {
                    p.rt = Some(rt);
                    if asset_override.is_some() {
                        p.asset_name = asset_override;
                    }
                    p.done = done;
                    p.total = total;
                    p.stage = stage.to_owned();
                }
                unsafe {
                    let _ = PostMessageW(
                        Some(HWND(hwnd_raw as *mut c_void)),
                        WM_APP_PORT_UPDATE_PROGRESS,
                        WPARAM(0),
                        LPARAM(0),
                    );
                }
            };

            let resolved = match seed {
                PortDownloadSeed::Ready {
                    latest,
                    asset_name,
                    download_url,
                    sha256sums_url,
                    html_url,
                } => Ok((latest, asset_name, download_url, sha256sums_url, html_url)),
                PortDownloadSeed::CheckFirst => {
                    post_progress(None, 0, 0, "Checking latest release");
                    match universal_ops::check_port_upstream_update_for_vendor(rt, None, gpu_vendor) {
                        universal_ops::PortUpdateState::UpdateAvailable {
                            latest,
                            asset_name,
                            download_url,
                            sha256sums_url,
                            asset_size,
                            html_url,
                            ..
                        } => {
                            post_progress(Some(asset_name.clone()), 0, asset_size, "Connecting");
                            Ok((latest, asset_name, download_url, sha256sums_url, html_url))
                        }
                        other => Err(other),
                    }
                }
            };

            let outcome = match resolved {
                Ok((latest, asset_name, download_url, sha256sums_url, html_url)) => {
                    let mut last_post = Instant::now() - Duration::from_secs(1);
                    let res = universal_ops::download_and_stage_port_update(
                        rt,
                        &target_dir,
                        &latest,
                        &asset_name,
                        &download_url,
                        sha256sums_url.as_deref(),
                        |done, total, stage| {
                            if stage != "Downloading"
                                || last_post.elapsed() >= Duration::from_millis(80)
                            {
                                last_post = Instant::now();
                                post_progress(None, done, total, stage);
                            }
                        },
                    );
                    PortInstallOutcome {
                        rt,
                        target_dir,
                        is_fresh_install,
                        latest,
                        html_url,
                        checked_fallback: None,
                        res,
                    }
                }
                Err(checked_state) => {
                    let fallback_url = checked_state
                        .html_url()
                        .unwrap_or_else(|| universal_ops::port_upstream_repo(rt).html_url)
                        .to_owned();
                    let err_msg = match &checked_state {
                        universal_ops::PortUpdateState::Error(e) => e.clone(),
                        universal_ops::PortUpdateState::NoAssetRelease { latest, .. } => format!(
                            "{} release {latest} has no direct Windows zip/exe asset — open Repo to download manually.",
                            rt.short_label()
                        ),
                        universal_ops::PortUpdateState::NoUpstream { note } => note.clone(),
                        _ => format!(
                            "Could not find a downloadable release asset for {}.",
                            rt.short_label()
                        ),
                    };
                    PortInstallOutcome {
                        rt,
                        target_dir,
                        is_fresh_install,
                        latest: String::new(),
                        html_url: fallback_url,
                        checked_fallback: Some(checked_state),
                        res: Err(err_msg),
                    }
                }
            };

            if let Ok(mut g) = port_install_result_lock().lock() {
                *g = Some(outcome);
            }
            unsafe {
                let _ = PostMessageW(
                    Some(HWND(hwnd_raw as *mut c_void)),
                    WM_APP_PORT_UPDATE_INSTALL_DONE,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
        });
    }

    fn start_feature_install(hwnd: HWND, id: universal_ops::FeatureId) {
        let job = with_app(|ctx| {
            let mut st = ctx.ui.borrow_mut();
            if st.uni_feature_busy.is_some() || st.download.active {
                st.push_log(LogSeverity::Warn, "Another download/runtime action is already running.");
                return None;
            }
            let rt = st.uni_runtime;
            let dir = st.uni_paths.get(rt).map(PathBuf::from);
            let hw = st.hw.clone();
            st.uni_feature_busy = Some((
                Some(id),
                format!("{id:?}"),
                0,
                0,
                "Starting".into(),
            ));
            Some((rt, dir, hw))
        })
        .flatten();
        let Some((rt, dir, hw)) = job else {
            request_repaint(hwnd);
            return;
        };
        request_repaint(hwnd);
        let hwnd_raw = hwnd.0 as usize;
        std::thread::spawn(move || {
            let mut last_post = Instant::now() - Duration::from_secs(1);
            let res = universal_ops::install_feature_action(
                id,
                rt,
                dir.as_deref(),
                &hw,
                |done, total, stage| {
                    if stage != "Downloading" || last_post.elapsed() >= Duration::from_millis(80) {
                        last_post = Instant::now();
                        if let Ok(mut p) = feature_progress_lock().lock() {
                            p.0 = Some(id);
                            p.1.done = done;
                            p.1.total = total;
                            p.1.stage = stage.to_owned();
                        }
                        unsafe {
                            let _ = PostMessageW(
                                Some(HWND(hwnd_raw as *mut c_void)),
                                WM_APP_FEATURE_PROGRESS,
                                WPARAM(0),
                                LPARAM(0),
                            );
                        }
                    }
                },
            );
            if let Ok(mut g) = feature_result_lock().lock() {
                *g = Some((id, res));
            }
            unsafe {
                let _ = PostMessageW(
                    Some(HWND(hwnd_raw as *mut c_void)),
                    WM_APP_FEATURE_DONE,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
        });
    }
    fn dlss5_progress_lock() -> &'static Mutex<Dlss5ProgressMsg> {
        DLSS5_PROGRESS.get_or_init(|| Mutex::new(Dlss5ProgressMsg::default()))
    }

    fn dlss5_result_lock() -> &'static Mutex<Option<Result<Vec<String>, String>>> {
        DLSS5_RESULT.get_or_init(|| Mutex::new(None))
    }

    fn self_update_result_lock() -> &'static Mutex<Option<Result<updater::SelfUpdateResult, String>>> {
        SELF_UPDATE_RESULT.get_or_init(|| Mutex::new(None))
    }

    fn bogdy_nvprofile_result_lock() -> &'static Mutex<Option<ops::BogdyNvProfileOutcome>> {
        BOGDY_NVPROFILE_RESULT.get_or_init(|| Mutex::new(None))
    }

    struct AppContext {
        hwnd_edit_path: HWND,
        brush_well_obsidian: HBRUSH,
        brush_well_plush: HBRUSH,
        brush_well_vice: HBRUSH,
        brush_well_cyber: HBRUSH,
        font_mono: Cell<HFONT>,
        dpi_scale: Cell<f32>,
        updating_path: Cell<bool>,
        tracking_mouse: Cell<bool>,
        mouse_captured: Cell<bool>,
        press_pos: Cell<(i32, i32)>,
        last_edit_geom: Cell<Option<(i32, i32, i32, i32, bool)>>,
        timer_active: Cell<bool>,
        banner_timer_active: Cell<bool>,
        scan_timer_active: Cell<bool>,
        ui: RefCell<LauncherState>,
        renderer: RefCell<LauncherRenderer>,
        pad_poller: RefCell<m0_mod_menu::gamepad::GamepadPoller>,
        pad_capture: RefCell<m0_mod_menu::gamepad::PadCaptureState>,
        pad_cap_active_slot: Cell<u8>,
    }

    thread_local! {
        static APP: OnceCell<AppContext> = const { OnceCell::new() };
    }

    fn with_app<R>(f: impl FnOnce(&AppContext) -> R) -> Option<R> {
        APP.with(|cell| cell.get().map(f))
    }

    fn is_capturing_hotkey() -> bool {
        with_app(|ctx| ctx.ui.borrow().capturing_slot != 0).unwrap_or(false)
    }

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn get_window_text(hwnd: HWND) -> String {
        unsafe {
            let len = GetWindowTextLengthW(hwnd);
            if len <= 0 {
                return String::new();
            }
            let mut buf = vec![0u16; (len + 1) as usize];
            let got = GetWindowTextW(hwnd, &mut buf);
            String::from_utf16_lossy(&buf[..got as usize])
        }
    }

    fn set_window_text(hwnd: HWND, text: &str) {
        let w = to_wide(text);
        unsafe {
            let _ = SetWindowTextW(hwnd, PCWSTR(w.as_ptr()));
        }
    }

    fn copy_text_to_clipboard(hwnd: HWND, text: &str) -> bool {
        let wide = to_wide(text);
        let bytes = wide.len() * std::mem::size_of::<u16>();
        unsafe {
            if OpenClipboard(Some(hwnd)).is_err() {
                return false;
            }
            let _ = EmptyClipboard();
            let ok = match GlobalAlloc(GMEM_MOVEABLE, bytes) {
                Ok(hmem) => {
                    let ptr = GlobalLock(hmem) as *mut u16;
                    if !ptr.is_null() {
                        std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
                        let _ = GlobalUnlock(hmem);
                        SetClipboardData(CF_UNICODETEXT_FMT, Some(HANDLE(hmem.0))).is_ok()
                    } else {
                        false
                    }
                }
                Err(_) => false,
            };
            let _ = CloseClipboard();
            ok
        }
    }

    fn make_mono_font(dpi_scale: f32) -> HFONT {
        let px = (13.0 * dpi_scale).round().max(11.0) as i32;
        let w = to_wide("Cascadia Mono");
        unsafe {
            CreateFontW(
                -px,
                0,
                0,
                0,
                FW_NORMAL.0 as i32,
                0,
                0,
                0,
                FONT_CHARSET(1),
                FONT_OUTPUT_PRECISION(0),
                FONT_CLIP_PRECISION(0),
                FONT_QUALITY(CLEARTYPE_QUALITY.0),
                0,
                PCWSTR(w.as_ptr()),
            )
        }
    }

    fn client_to_logical(hwnd: HWND, px: i32, py: i32) -> (i32, i32) {
        let mut rc = RECT::default();
        unsafe {
            let _ = GetClientRect(hwnd, &mut rc);
        }
        let cw = (rc.right - rc.left).max(1) as f32;
        let ch = (rc.bottom - rc.top).max(1) as f32;
        let info = with_app(|ctx| {
            let st = ctx.ui.try_borrow().ok()?;
            Some((st.is_universal(), ctx.dpi_scale.get(), st.window_size()))
        })
        .flatten();
        match info {
            Some((true, scale, _)) => {
                let s = scale.max(0.5);
                (((px as f32) / s).round() as i32, ((py as f32) / s).round() as i32)
            }
            Some((false, _, (bw, bh))) => (
                ((px as f32) * (bw as f32) / cw) as i32,
                ((py as f32) * (bh as f32) / ch) as i32,
            ),
            None => (
                ((px as f32) * (BASE_W as f32) / cw) as i32,
                ((py as f32) * (BASE_H as f32) / ch) as i32,
            ),
        }
    }

    fn should_show_path_edit(st: &LauncherState) -> bool {
        if st.is_universal() {
            return !st.confirm_uninstall_open
                && !st.confirm_uninstall_launcher_open
                && st.modal_t < 0.05;
        }
        !st.is_standalone_only()
            && st.active_tab == NavTab::Dashboard
            && !st.log_drawer_open
            && !st.confirm_uninstall_open
            && st.drawer_t < 0.05
            && st.modal_t < 0.05
    }

    fn sync_path_edit_visibility(hwnd: HWND) {
        let _ = hwnd;
        let update = with_app(|ctx| {
            let st = ctx.ui.try_borrow().ok()?;
            let visible = should_show_path_edit(&st);
            let scale = ctx.dpi_scale.get();
            let rect = if st.is_universal() {
                st.uni_search_rect()
            } else {
                ui_state::UiRect::new(PATH_EDIT_X, PATH_EDIT_Y, PATH_EDIT_W, PATH_EDIT_H)
            };
            let x = (rect.x as f32 * scale).round() as i32;
            let y = (rect.y as f32 * scale).round() as i32;
            let w = (rect.w as f32 * scale).round() as i32;
            let h = (rect.h as f32 * scale).round() as i32;
            let geom = (x, y, w, h, visible);
            if ctx.last_edit_geom.get() == Some(geom) {
                return None;
            }
            ctx.last_edit_geom.set(Some(geom));
            Some((ctx.hwnd_edit_path, x, y, w, h, visible))
        })
        .flatten();
        if let Some((edit, x, y, w, h, visible)) = update {
            unsafe {
                let _ = MoveWindow(edit, x, y, w, h, visible);
                let _ = ShowWindow(edit, if visible { SW_SHOW } else { SW_HIDE });
            }
        }
    }

    fn sync_animation_timer(hwnd: HWND) {
        let action = with_app(|ctx| {
            let want = ctx.ui.try_borrow().ok()?.needs_animation_timer();
            let cur = ctx.timer_active.get();
            if want && !cur {
                ctx.timer_active.set(true);
                if let Ok(mut st) = ctx.ui.try_borrow_mut() {
                    st.last_tick = Instant::now();
                }
                Some(true)
            } else if !want && cur {
                ctx.timer_active.set(false);
                Some(false)
            } else {
                None
            }
        })
        .flatten();

        match action {
            Some(true) => unsafe {
                let _ = SetTimer(Some(hwnd), ANIM_TIMER_ID, 16, None);
            },
            Some(false) => unsafe {
                let _ = KillTimer(Some(hwnd), ANIM_TIMER_ID);
            },
            None => {}
        }
    }

    fn sync_banner_timer(hwnd: HWND) {
        let action = with_app(|ctx| {
            let want = ctx.ui.try_borrow().ok()?.needs_banner_timer();
            let cur = ctx.banner_timer_active.get();
            if want && !cur {
                ctx.banner_timer_active.set(true);
                Some(true)
            } else if !want && cur {
                ctx.banner_timer_active.set(false);
                Some(false)
            } else {
                None
            }
        })
        .flatten();

        match action {
            Some(true) => unsafe {
                let _ = SetTimer(Some(hwnd), BANNER_TIMER_ID, 250, None);
            },
            Some(false) => unsafe {
                let _ = KillTimer(Some(hwnd), BANNER_TIMER_ID);
            },
            None => {}
        }
    }

    fn sync_scan_timer(hwnd: HWND) {
        let action = with_app(|ctx| {
            let st = ctx.ui.try_borrow().ok()?;
            let uni_trainer_active = st.is_universal()
                && st.uni_tab == UniversalTab::Home
                && st.uni_runtime == universal_ops::RuntimeTarget::TrainerOnly;
            let want = st.active_tab == NavTab::Standalone
                || uni_trainer_active
                || st.auto_inject_standalone;
            let cur = ctx.scan_timer_active.get();
            if want && !cur {
                ctx.scan_timer_active.set(true);
                Some(true)
            } else if !want && cur {
                ctx.scan_timer_active.set(false);
                Some(false)
            } else {
                None
            }
        })
        .flatten();

        match action {
            Some(true) => unsafe {
                let _ = SetTimer(Some(hwnd), SCAN_TIMER_ID, 1500, None);
            },
            Some(false) => unsafe {
                let _ = KillTimer(Some(hwnd), SCAN_TIMER_ID);
            },
            None => {}
        }
    }

    fn run_standalone_scan_tick(hwnd: HWND) {
        let changed = with_app(|ctx| {
            let mut st = ctx.ui.borrow_mut();
            let prev = st.standalone_procs.clone();
            st.refresh_standalone_procs();
            let mut dirty = st.standalone_procs != prev;

            if st.auto_inject_standalone {
                let cand = st
                    .standalone_procs
                    .iter()
                    .find(|p| {
                        p.is_known_port
                            && !p.already_injected
                            && !st.auto_injected_pids.contains(&p.pid)
                            && (p.has_dx12 || p.access_denied)
                    })
                    .cloned();
                if let Some(target) = cand {
                    st.auto_injected_pids.push(target.pid);
                    if target.access_denied {
                        let msg = format!(
                            "{} (PID {}) is running as Administrator — right-click M0-Mod-Menu-Larp.exe → Run as Administrator to auto-inject!",
                            target.exe_name, target.pid
                        );
                        st.push_log(LogSeverity::Warn, msg.clone());
                        st.status_banner = Some((
                            format!("⚠ Run Setup as Admin to inject into {}", target.exe_name),
                            false,
                            Instant::now() + Duration::from_secs(10),
                        ));
                        dirty = true;
                    } else {
                        let hk = st.current_hotkeys();
                        let custom = st.custom_dll_path.clone();
                        match ops::inject_standalone_m0(
                            target.pid,
                            &target.exe_name,
                            &st.hw,
                            hk,
                            custom.as_deref(),
                        ) {
                            Ok(lines) => {
                                for l in lines {
                                    st.push_log(LogSeverity::Success, l);
                                }
                                st.status_banner = Some((
                                    format!(
                                        "✓ Auto-injected into {} (PID {}) — Press [{}] in-game!",
                                        target.exe_name,
                                        target.pid,
                                        vk_display_name(st.trainer_vk),
                                    ),
                                    true,
                                    Instant::now() + Duration::from_secs(8),
                                ));
                                st.refresh_standalone_procs();
                                dirty = true;
                            }
                            Err(err) => {
                                st.push_log(
                                    LogSeverity::Error,
                                    format!("Auto-Inject Error ({}): {err}", target.exe_name),
                                );
                                st.status_banner = Some((
                                    format!("✗ Auto-Inject failed: {err}"),
                                    false,
                                    Instant::now() + Duration::from_secs(8),
                                ));
                                dirty = true;
                            }
                        }
                    }
                }
            }
            dirty
        })
        .unwrap_or(false);
        if changed {
            request_repaint(hwnd);
        }
    }

    fn request_repaint(hwnd: HWND) {
        sync_path_edit_visibility(hwnd);
        sync_animation_timer(hwnd);
        sync_banner_timer(hwnd);
        sync_scan_timer(hwnd);
        unsafe {
            let _ = InvalidateRect(Some(hwnd), None, false);
        }
    }

    fn spawn_async_nvprofile_probe(
        hwnd: HWND,
        rt: universal_ops::RuntimeTarget,
        dir: PathBuf,
    ) {
        if !matches!(
            rt,
            universal_ops::RuntimeTarget::Bogdy | universal_ops::RuntimeTarget::Lmb
        ) {
            return;
        }
        if NVPROFILE_PROBE_INFLIGHT
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return;
        }
        let hwnd_raw = hwnd.0 as isize;
        let _ = std::thread::Builder::new()
            .name("m0-nvprofile-probe".into())
            .spawn(move || {
                let status = match rt {
                    universal_ops::RuntimeTarget::Bogdy => ops::probe_bogdy_nvprofile_status(&dir),
                    universal_ops::RuntimeTarget::Lmb => ops::probe_lmb_nvprofile_status(&dir),
                    _ => None,
                };
                if let Ok(mut g) = nvprofile_probe_result_lock().lock() {
                    *g = Some((rt, status));
                }
                NVPROFILE_PROBE_INFLIGHT.store(false, Ordering::Release);
                unsafe {
                    let _ = PostMessageW(
                        Some(HWND(hwnd_raw as *mut c_void)),
                        WM_APP_NVPROFILE_PROBE_DONE,
                        WPARAM(0),
                        LPARAM(0),
                    );
                }
            });
    }

    fn trigger_github_update_check(hwnd: HWND) {
        let hwnd_raw = hwnd.0 as usize;
        with_app(|ctx| {
            let mut st = ctx.ui.borrow_mut();
            st.update_state = UpdateState::Checking;
        });
        request_repaint(hwnd);
        updater::spawn_check_with_callback(move |_state| unsafe {
            let _ = PostMessageW(
                Some(HWND(hwnd_raw as *mut c_void)),
                WM_APP_UPDATE_DONE,
                WPARAM(0),
                LPARAM(0),
            );
        });
    }

    fn start_setup_self_update(
        hwnd: HWND,
        latest_tag: String,
        setup_exe_url: String,
        sha256sums_url: Option<String>,
    ) {
        let larp_opt = with_app(|ctx| {
            let mut st = ctx.ui.borrow_mut();
            if st.download.active {
                return None;
            }
            st.capturing_slot = 0;
            st.active_tab = NavTab::Dashboard;
            st.self_update_tag = latest_tag.clone();
            st.download.reset();
            st.download.active = true;
            st.download.kind = crate::ui_state::DownloadKind::M0SelfUpdate;
            st.download.stage = "Connecting".to_owned();
            st.download.started_at = Some(Instant::now());
            st.dl_progress_t = 0.0;
            st.update_state = UpdateState::Downloading {
                latest_tag: latest_tag.clone(),
                done_bytes: 0,
                total_bytes: 0,
                stage: "Connecting".to_owned(),
            };
            st.push_log(
                LogSeverity::Info,
                format!(
                    "Auto-updating M0 Mod Menu to {latest_tag} (SHA-256 verified) from GitHub..."
                ),
            );
            let p = PathBuf::from(st.larp_path_text.trim());
            let norm = if st.is_lmb() {
                ops::normalize_lmb_dir(&p)
            } else if st.is_bogdy() {
                ops::normalize_bogdy_dir(&p)
            } else if st.is_vodka() {
                ops::normalize_vodka_dir(&p)
            } else {
                ops::normalize_larp_dir(&p)
            };
            Some(norm)
        })
        .flatten();

        let Some(larp_dir) = larp_opt else {
            return;
        };
        request_repaint(hwnd);

        let hwnd_raw = hwnd.0 as usize;
        let _ = std::thread::Builder::new()
            .name("m0-setup-self-update".into())
            .spawn(move || {
                let res = updater::self_update_setup_exe_blocking(
                    &latest_tag,
                    &setup_exe_url,
                    sha256sums_url.as_deref(),
                    larp_dir.as_deref(),
                    |done, total, stage| {
                        if let Ok(mut g) = dlss5_progress_lock().lock() {
                            g.done = done;
                            g.total = total;
                            g.stage = stage.to_owned();
                        }
                        unsafe {
                            let _ = PostMessageW(
                                Some(HWND(hwnd_raw as *mut c_void)),
                                WM_APP_DLSS5_PROGRESS,
                                WPARAM(0),
                                LPARAM(0),
                            );
                        }
                    },
                );
                if let Ok(mut g) = self_update_result_lock().lock() {
                    *g = Some(res);
                }
                unsafe {
                    let _ = PostMessageW(
                        Some(HWND(hwnd_raw as *mut c_void)),
                        WM_APP_SELF_UPDATE_DONE,
                        WPARAM(0),
                        LPARAM(0),
                    );
                }
            });
    }

    fn sync_gui_hotkeys_from_disk(hwnd: HWND) {
        let repainted = with_app(|ctx| {
            let mut st = ctx.ui.borrow_mut();
            if st.keys_dirty || st.capturing_slot != 0 {
                return false;
            }
            let ini_path = if st.is_standalone_only() {
                ops::standalone_stage_dir().join("M0Config.ini")
            } else if let Some(ref d) = st.last_loaded_dir {
                d.join("M0ModMenu").join("M0Config.ini")
            } else {
                return false;
            };
            let Ok(meta) = std::fs::metadata(&ini_path) else {
                return false;
            };
            let Ok(mtime) = meta.modified() else {
                return false;
            };
            if st.last_loaded_cfg_mtime == Some(mtime) {
                return false;
            }
            st.last_loaded_cfg_mtime = Some(mtime);

            let hk = if st.is_standalone_only() {
                ops::load_standalone_settings(&st.hw)
            } else if let Some(ref d) = st.last_loaded_dir {
                ops::load_hotkeys_from_larp(d, &st.hw)
            } else {
                return false;
            };

            let keys_changed = st.open_vk != hk.open_vk
                || st.trainer_vk != hk.trainer_vk
                || st.waypoint_vk != hk.waypoint_vk
                || st.open_pad != hk.open_pad
                || st.trainer_pad != hk.trainer_pad
                || st.waypoint_pad != hk.waypoint_pad
                || st.mod_menu_only != hk.mod_menu_only;
            let other_changed = st.auto_check_updates != hk.auto_check_updates
                || st.auto_install_updates != hk.auto_install_updates
                || st.language != hk.language;
            if !keys_changed && !other_changed {
                return false;
            }

            st.open_vk = hk.open_vk;
            st.trainer_vk = hk.trainer_vk;
            st.waypoint_vk = hk.waypoint_vk;
            st.open_pad = hk.open_pad;
            st.trainer_pad = hk.trainer_pad;
            st.waypoint_pad = hk.waypoint_pad;
            st.mod_menu_only = hk.mod_menu_only;
            st.auto_check_updates = hk.auto_check_updates;
            st.auto_install_updates = hk.auto_install_updates;
            st.language = hk.language;
            st.toggle_mod_only_t = if hk.mod_menu_only { 1.0 } else { 0.0 };
            st.toggle_upd_t = if hk.auto_check_updates { 1.0 } else { 0.0 };
            st.toggle_auto_inst_t = if hk.auto_install_updates { 1.0 } else { 0.0 };
            if keys_changed {
                st.push_log(
                    LogSeverity::Info,
                    format!(
                        "Synced hotkeys from M0Config.ini: Boost [{}], Trainer [{}], Waypoint [{}].",
                        vk_display_name(hk.open_vk),
                        vk_display_name(hk.trainer_vk),
                        vk_display_name(hk.waypoint_vk),
                    ),
                );
            }
            true
        })
        .unwrap_or(false);
        if repainted {
            request_repaint(hwnd);
        }
    }

    fn refresh_path_status(hwnd: HWND, raw_override: Option<String>) {
        let raw = match raw_override {
            Some(s) => s,
            None => with_app(|ctx| get_window_text(ctx.hwnd_edit_path)).unwrap_or_default(),
        };

        with_app(|ctx| {
            let mut st = ctx.ui.borrow_mut();
            st.larp_path_text = raw.clone();
            let is_vodka = st.is_vodka();
            let is_bogdy = st.is_bogdy();
            let is_lmb = st.is_lmb();
            let norm = if is_lmb {
                ops::normalize_lmb_dir(&PathBuf::from(raw.trim()))
            } else if is_bogdy {
                ops::normalize_bogdy_dir(&PathBuf::from(raw.trim()))
            } else if is_vodka {
                ops::normalize_vodka_dir(&PathBuf::from(raw.trim()))
            } else {
                ops::normalize_larp_dir(&PathBuf::from(raw.trim()))
            };
            st.path_valid = norm.is_some();
            st.already_installed = norm.as_deref().is_some_and(|d| {
                if is_lmb {
                    ops::is_m0_installed_lmb(d)
                } else if is_bogdy {
                    ops::is_m0_installed_bogdy(d)
                } else if is_vodka {
                    ops::is_m0_installed_vodka(d)
                } else {
                    ops::is_m0_installed(d)
                }
            });
            st.optiscaler_detected = if is_lmb {
                None
            } else {
                norm.as_deref().and_then(|d| {
                    if is_bogdy {
                        ops::detect_optiscaler_in_bogdy(d)
                    } else if is_vodka {
                        ops::detect_optiscaler_in_vodka(d)
                    } else {
                        ops::detect_optiscaler_in_larp(d)
                    }
                })
            };
            if is_lmb {
                if let Some(d) = norm.as_deref() {
                    let ls = ops::read_lmb_status(d, st.hw.is_nvidia);
                    st.lmb_profile = ls.profile;
                    st.lmb_rr_raw = ls.rr_raw;
                    st.lmb_rt_crisp = ls.rt_crisp;
                    st.lmb_fg_mult = ls.fg_mult;
                    st.lmb_cache_dir = ls.cache_dir;
                    st.lmb_nvprofile_ok = ls.nvprofile_ok;
                } else {
                    st.lmb_nvprofile_ok = None;
                }
            }
            if is_bogdy {
                st.bogdy_streamline_shield = norm
                    .as_deref()
                    .map(|d| ops::load_bogdy_streamline_shield(d, &st.hw))
                    .unwrap_or(false);
                st.bogdy_env_patched = norm
                    .as_deref()
                    .is_some_and(ops::is_bogdy_env_amd_nvidia_patched);
                if st.hw.is_nvidia {
                    st.bogdy_nvprofile_ok = norm.as_deref().and_then(ops::probe_bogdy_nvprofile_status);
                }
                st.bogdy_cache_dir = ops::resolve_bogdy_cache_dir().display().to_string();
                let (rt_on, rt_prep) = ops::probe_bogdy_rt_status();
                st.bogdy_rt_enabled = rt_on;
                st.bogdy_rt_prepared = rt_prep;
                st.bogdy_skip_intro = ops::probe_bogdy_skip_intro();
                st.bogdy_dualsense_on = norm
                    .as_deref()
                    .map(|d| ops::load_bogdy_dualsense(d, &st.hw))
                    .unwrap_or(true);
                st.bogdy_dlssnr_ready = norm
                    .as_deref()
                    .is_some_and(ops::is_bogdy_dlssnr_present);
            }
            st.dlss5_ready = norm.as_deref().is_some_and(ops::is_dlss5_installed);
            st.dlss5_update_required = norm.as_deref().is_some_and(ops::is_dlss5_update_required);
            st.fsr_latest_ready = norm.as_deref().is_some_and(ops::is_fsr_latest_installed);
            st.fsr_update_required = norm.as_deref().is_some_and(ops::is_fsr_update_required);
            st.amdnr_launcher_ready = norm
                .as_deref()
                .and_then(ops::amdnr_launcher_path)
                .is_some();
            st.amdnr_update_required = norm.as_deref().is_some_and(ops::is_amdnr_update_required);
            st.amd_nr_backend = norm
                .as_deref()
                .map(ops::detect_amd_nr_backend)
                .unwrap_or(m0_mod_menu::amd_support::AmdNeuralBackend::None);
            st.recent_crash_note = norm
                .as_deref()
                .and_then(|d| ops::detect_recent_crash_log(d, st.is_vodka(), st.is_bogdy()));

            if let Some(ref dir) = norm
                && st.last_loaded_dir.as_ref() != Some(dir)
            {
                st.last_loaded_dir = Some(dir.clone());
                let hk = ops::load_hotkeys_from_larp(dir, &st.hw);
                st.open_vk = hk.open_vk;
                st.trainer_vk = hk.trainer_vk;
                st.waypoint_vk = hk.waypoint_vk;
                st.open_pad = hk.open_pad;
                st.trainer_pad = hk.trainer_pad;
                st.waypoint_pad = hk.waypoint_pad;
                st.auto_check_updates = hk.auto_check_updates;
                st.auto_install_updates = hk.auto_install_updates;
                st.mod_menu_only = hk.mod_menu_only;
                if dir.join("M0ModMenu").join("M0Config.ini").is_file() {
                    st.language = hk.language;
                    ops::save_launcher_language(hk.language);
                }
                st.toggle_upd_t = if hk.auto_check_updates { 1.0 } else { 0.0 };
                st.toggle_auto_inst_t = if hk.auto_install_updates { 1.0 } else { 0.0 };
                st.toggle_mod_only_t = if hk.mod_menu_only { 1.0 } else { 0.0 };
                st.keys_dirty = false;
                let preset = if is_lmb {
                    ops::load_preset_from_lmb(dir, &st.hw)
                } else {
                    ops::load_preset_from_larp(dir, &st.hw)
                };
                st.selected_preset = preset;
                st.preset_dirty = false;
            }
        });
        request_repaint(hwnd);
    }

    fn set_path_and_refresh(hwnd: HWND, new_path: &str) {
        let edit = with_app(|ctx| {
            ctx.updating_path.set(true);
            ctx.hwnd_edit_path
        });
        if let Some(h) = edit {
            set_window_text(h, new_path);
        }
        with_app(|ctx| ctx.updating_path.set(false));
        refresh_path_status(hwnd, Some(new_path.to_owned()));
    }

    fn handle_captured_key(hwnd: HWND, vk: u32) {
        let handled = with_app(|ctx| {
            let mut st = ctx.ui.borrow_mut();
            let slot = st.capturing_slot;
            if slot == 0 {
                return false;
            }
            // Escape cancels key or controller capture cleanly
            if vk == 0x1B {
                st.capturing_slot = 0;
                st.pad_capture_hold = 0;
                return true;
            }
            // Backspace or Delete disables Waypoint key (slot 3) OR any Controller/DualShock slot (4..=6)
            if matches!(slot, 4..=6) {
                if matches!(vk, 0x08 | 0x2E) {
                    match slot {
                        4 => st.open_pad = 0,
                        5 => st.trainer_pad = 0,
                        _ => st.waypoint_pad = 0,
                    }
                    st.capturing_slot = 0;
                    st.pad_capture_hold = 0;
                    st.keys_dirty = true;
                    let slot_name = match slot {
                        4 => "Menu Controller",
                        5 => "Trainer Controller",
                        _ => "Waypoint Controller",
                    };
                    st.push_log(
                        LogSeverity::Info,
                        format!("{slot_name} hotkey set to [Off]. Click 'Save Keys' to write M0Config.ini."),
                    );
                }
                return true;
            }
            // Ignore pure modifier keys until an actual key is pressed
            if matches!(vk, 0x10..=0x12 | 0xA0..=0xA5 | 0x5B | 0x5C) {
                return true;
            }
            // Backspace or Delete disables Waypoint hotkey (Off = 0x00)
            if slot == 3 && matches!(vk, 0x08 | 0x2E) {
                st.waypoint_vk = 0x00;
                st.capturing_slot = 0;
                st.keys_dirty = true;
                st.push_log(
                    LogSeverity::Info,
                    "Waypoint Teleport hotkey set to [Off]. Click 'Save Keys' to write M0Config.ini.",
                );
                return true;
            }

            if !is_safe_hotkey_vk(vk, slot == 3) {
                let name = vk_display_name(vk);
                st.capturing_slot = 0;
                st.push_log(
                    LogSeverity::Warn,
                    format!(
                        "Key [{name}] (0x{vk:02X}) is reserved by Larp (F5, F7–F10) or menu/WASD navigation. Pick another key."
                    ),
                );
                return true;
            }

            let mut open = st.open_vk;
            let mut trainer = st.trainer_vk;
            let mut wp = st.waypoint_vk;

            match slot {
                1 => {
                    let prev = open;
                    if trainer == vk {
                        trainer = prev;
                    } else if wp == vk {
                        wp = prev;
                    }
                    open = vk;
                }
                2 => {
                    let prev = trainer;
                    if open == vk {
                        open = prev;
                    } else if wp == vk {
                        wp = prev;
                    }
                    trainer = vk;
                }
                _ => {
                    let prev = wp;
                    if open == vk {
                        open = if prev != 0 { prev } else { 0x2D };
                    } else if trainer == vk {
                        trainer = if prev != 0 { prev } else { 0x73 };
                    }
                    wp = vk;
                }
            }

            st.open_vk = open;
            st.trainer_vk = trainer;
            st.waypoint_vk = wp;
            st.capturing_slot = 0;
            st.keys_dirty = true;

            let slot_name = match slot {
                1 => "M0 Boost Menu",
                2 => "GTA VI Trainer",
                _ => "Waypoint Teleport",
            };
            st.push_log(
                LogSeverity::Info,
                format!(
                    "Bound {slot_name} -> [{}] (Menu=[{}] • Trainer=[{}] • Waypoint=[{}]). Click 'Save Keys' to apply.",
                    vk_display_name(vk),
                    vk_display_name(open),
                    vk_display_name(trainer),
                    vk_display_name(wp),
                ),
            );
            true
        })
        .unwrap_or(false);

        if handled {
            request_repaint(hwnd);
        }
    }

    fn poll_gui_gamepad_tick(hwnd: HWND) -> bool {
        let changed = with_app(|ctx| {
            let pad = ctx.pad_poller.borrow_mut().poll();
            let mut st = ctx.ui.borrow_mut();
            let mut dirty = false;
            if st.pad_kind != pad.kind {
                st.pad_kind = pad.kind;
                dirty = true;
            }

            let cur_slot = st.capturing_slot;
            let prev_slot = ctx.pad_cap_active_slot.get();
            if cur_slot != prev_slot {
                ctx.pad_cap_active_slot.set(cur_slot);
                let mut cap = ctx.pad_capture.borrow_mut();
                if cur_slot != 0 {
                    cap.begin(if pad.connected { pad.buttons } else { 0 }, None, Instant::now());
                } else {
                    cap.reset();
                }
                if st.pad_capture_hold != 0 {
                    st.pad_capture_hold = 0;
                    dirty = true;
                }
            }

            if cur_slot != 0 && pad.connected {
                let mut cap = ctx.pad_capture.borrow_mut();
                match cap.feed(pad.buttons, Instant::now()) {
                    m0_mod_menu::gamepad::PadCaptureEvent::Idle
                    | m0_mod_menu::gamepad::PadCaptureEvent::TimedOut => {}
                    m0_mod_menu::gamepad::PadCaptureEvent::Holding(m) => {
                        // If the user clicked a Keyboard keycap card (1..=3) and pressed controller
                        // buttons instead, seamlessly switch to its Controller/DualShock pill (4..=6)!
                        if (1..=3).contains(&st.capturing_slot) {
                            st.capturing_slot += 3;
                            ctx.pad_cap_active_slot.set(st.capturing_slot);
                            dirty = true;
                        }
                        if st.pad_capture_hold != m {
                            st.pad_capture_hold = m;
                            dirty = true;
                        }
                    }
                    m0_mod_menu::gamepad::PadCaptureEvent::Committed(m) => {
                        let effective_slot = if (4..=6).contains(&st.capturing_slot) {
                            st.capturing_slot - 3
                        } else {
                            st.capturing_slot
                        };
                        st.capturing_slot = 0;
                        st.pad_capture_hold = 0;
                        ctx.pad_cap_active_slot.set(0);
                        dirty = true;
                        let ps = pad.kind.is_playstation();
                        if !m0_mod_menu::gamepad::is_safe_pad_bind(m, false) {
                            let attempted = m0_mod_menu::gamepad::pad_bind_display_name(m, ps);
                            st.push_log(
                                LogSeverity::Warn,
                                format!(
                                    "Controller button [{attempted}] alone conflicts with gameplay — hold 2 buttons together (e.g. {}) or tap Touchpad / Mute / Share!",
                                    if ps { "L1 + R1, L3 + R3, L1 + D-Up" } else { "LB + RB, LS + RS, LB + D-Up" }
                                ),
                            );
                        } else {
                            let mut open_p = st.open_pad;
                            let mut trainer_p = st.trainer_pad;
                            let mut wp_p = st.waypoint_pad;
                            match effective_slot {
                                1 => {
                                    let prev = open_p;
                                    if trainer_p == m {
                                        trainer_p = prev;
                                    } else if wp_p == m {
                                        wp_p = prev;
                                    }
                                    open_p = m;
                                }
                                2 => {
                                    let prev = trainer_p;
                                    if open_p == m {
                                        open_p = prev;
                                    } else if wp_p == m {
                                        wp_p = prev;
                                    }
                                    trainer_p = m;
                                }
                                _ => {
                                    let prev = wp_p;
                                    if open_p == m {
                                        open_p = prev;
                                    } else if trainer_p == m {
                                        trainer_p = prev;
                                    }
                                    wp_p = m;
                                }
                            }
                            st.open_pad = open_p;
                            st.trainer_pad = trainer_p;
                            st.waypoint_pad = wp_p;
                            st.keys_dirty = true;
                            let slot_name = match effective_slot {
                                1 => "M0 Boost Menu",
                                2 => "GTA VI Trainer",
                                _ => "Waypoint Teleport",
                            };
                            let bind_lbl = m0_mod_menu::gamepad::pad_bind_display_name(m, ps);
                            st.push_log(
                                LogSeverity::Success,
                                format!(
                                    "Bound {slot_name} ({}) -> [{bind_lbl}]. Click 'Save Keys' to apply.",
                                    pad.kind.badge()
                                ),
                            );
                        }
                    }
                }
            }
            dirty
        })
        .unwrap_or(false);

        if changed {
            request_repaint(hwnd);
        }
        changed
    }

    fn pick_folder_dialog(owner: HWND, title: &str) -> Option<PathBuf> {
        let title_w = to_wide(title);
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let res: Option<PathBuf> = (|| {
                let dlg: IFileOpenDialog =
                    CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
                let opts = dlg.GetOptions().ok()?;
                dlg.SetOptions(opts | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM)
                    .ok()?;
                dlg.SetTitle(PCWSTR(title_w.as_ptr())).ok()?;
                dlg.Show(Some(owner)).ok()?;
                let item = dlg.GetResult().ok()?;
                let pwstr = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
                let s = pwstr.to_string().ok();
                CoTaskMemFree(Some(pwstr.0.cast()));
                s.map(PathBuf::from)
            })();
            CoUninitialize();
            res
        }
    }

    fn pick_dll_file_dialog(owner: HWND, title: &str) -> Option<PathBuf> {
        let title_w = to_wide(title);
        let filter_name = to_wide("x64 Mod DLL / ASI (*.dll;*.asi)");
        let filter_spec = to_wide("*.dll;*.asi");
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let res: Option<PathBuf> = (|| {
                let dlg: IFileOpenDialog =
                    CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
                let opts = dlg.GetOptions().ok()?;
                dlg.SetOptions(opts | FOS_FORCEFILESYSTEM | FOS_FILEMUSTEXIST)
                    .ok()?;
                let specs = [COMDLG_FILTERSPEC {
                    pszName: PCWSTR(filter_name.as_ptr()),
                    pszSpec: PCWSTR(filter_spec.as_ptr()),
                }];
                let _ = dlg.SetFileTypes(&specs);
                dlg.SetTitle(PCWSTR(title_w.as_ptr())).ok()?;
                dlg.Show(Some(owner)).ok()?;
                let item = dlg.GetResult().ok()?;
                let pwstr = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
                let s = pwstr.to_string().ok();
                CoTaskMemFree(Some(pwstr.0.cast()));
                s.map(PathBuf::from)
            })();
            CoUninitialize();
            res
        }
    }

    /// Syncs ALL port-specific config files (`options.ini`, `settings.ini`, `launcher-config.json`,
    /// `ENV_AMD.ps1`, `lmb.toml`, `OptiScaler.ini`, and `M0Config.ini`) for the active Universal
    /// runtime and chosen preset so switching presets or clicking Play always takes real effect
    /// in-game across Larp, VODKA, VIctory Bogdy, and LarpMoreBetter.
    fn sync_active_universal_port_files(
        st: &mut LauncherState,
        preset: universal_ops::Top5Preset,
    ) -> Option<String> {
        use universal_ops::{RuntimeTarget, Top5Preset};

        let rt = st.uni_runtime;
        if rt == RuntimeTarget::TrainerOnly {
            let _ = universal_ops::save_universal_config(rt, None, &st.uni_cfg);
            return None;
        }
        let Some(dir) = st.uni_paths.get(rt).map(PathBuf::from) else {
            return None;
        };

        // Never overwrite port files, settings.ini, options.ini, lmb.toml, or ENV_AMD.ps1 when
        // Stock (0 M0 Gfx Intervention) is active — only persist M0Config.ini cleanly.
        if st.uni_stock_zero_intervention
            || LauncherState::is_stock_zero_intervention(&st.uni_cfg)
        {
            if rt == RuntimeTarget::Lmb {
                st.uni_cfg.mod_menu_only = true;
            }
            let _ = universal_ops::save_universal_config(rt, Some(&dir), &st.uni_cfg);
            return Some("Stock (0 M0 Gfx) — zero launcher/INI/env overrides applied".into());
        }

        // Ensure M0's booster is enabled on full ports when syncing graphics/presets (never leak
        // TrainerOnly's mod_menu_only=1 into Larp / VODKA / Bogdy!).
        if matches!(
        rt,
        universal_ops::RuntimeTarget::Lmb
            | universal_ops::RuntimeTarget::Cnf
            | universal_ops::RuntimeTarget::Leila
    ) {
            st.uni_cfg.mod_menu_only = true;
        } else {
            st.uni_cfg.mod_menu_only = false;
            st.mod_menu_only = false;
        }

        let hw = st.hw.clone();
        let mut hk = st.current_hotkeys();
        if matches!(
        rt,
        universal_ops::RuntimeTarget::Lmb
            | universal_ops::RuntimeTarget::Cnf
            | universal_ops::RuntimeTarget::Leila
    ) {
            hk.mod_menu_only = true;
        } else {
            hk.mod_menu_only = false;
        }
        let choice = preset.to_preset_choice();
        let mut summary: Option<String> = None;

        // Persist the in-memory st.uni_cfg BEFORE calling ops::apply_preset_to_* so port sync
        // never reads stale disk values (e.g. after UniDockTarget or Custom tuning changes).
        let _ = universal_ops::save_universal_config(rt, Some(&dir), &st.uni_cfg);

        // 1. Run port-native preset/file sync (options.ini, launcher-config.json, ENV_AMD.ps1,
        //    lmb.toml, OptiScaler.ini, and port-native settings.ini).
        let port_res = match rt {
            RuntimeTarget::Larp => ops::apply_preset_to_larp(&dir, &hw, hk, choice),
            RuntimeTarget::Vodka => ops::apply_preset_to_vodka(&dir, &hw, hk, choice),
            RuntimeTarget::Bogdy => ops::apply_preset_to_bogdy(&dir, &hw, hk, choice),
            RuntimeTarget::Lmb => ops::apply_preset_to_lmb(&dir, &hw, hk, choice),
            RuntimeTarget::Cnf => ops::apply_preset_to_cnf(&dir, &hw, hk, choice),
            RuntimeTarget::Tequila => ops::apply_preset_to_tequila(&dir, &hw, hk, choice),
            RuntimeTarget::Suspect | RuntimeTarget::Mandy | RuntimeTarget::Leila | RuntimeTarget::TrainerOnly => {
                Ok(Vec::new())
            }
        };
        match port_res {
            Ok(lines) => {
                for l in lines {
                    let sev = if l.starts_with("WARN:") {
                        LogSeverity::Warn
                    } else {
                        LogSeverity::Success
                    };
                    st.push_log(sev, l);
                }
            }
            Err(e) => {
                st.push_log(
                    LogSeverity::Warn,
                    format!("{} port sync note: {e}", rt.short_label()),
                );
            }
        }

        // 2. Apply Golden Hour template-safe 48-key settings.ini preset (with Undo support)
        //    for Larp, VODKA, Bogdy, and Tequila.
        if preset != Top5Preset::Custom
            && matches!(
                rt,
                RuntimeTarget::Larp
                    | RuntimeTarget::Vodka
                    | RuntimeTarget::Bogdy
                    | RuntimeTarget::Tequila
            )
        {
            match universal_ops::apply_gh_settings_preset(rt, &dir, preset, &hw) {
                Ok(msg) => {
                    st.uni_can_undo_preset = universal_ops::can_undo_gh_preset(rt, &dir);
                    st.push_log(LogSeverity::Success, msg.clone());
                    summary = Some(msg);
                }
                Err(e) => {
                    st.push_log(
                        LogSeverity::Warn,
                        format!("settings.ini preset note: {e}"),
                    );
                }
            }
        }

        // 3. Re-save st.uni_cfg cleanly so any Universal-specific fine-tuning knobs and
        //    mod_menu_only=0 remain authoritative in M0Config.ini.
        if rt == RuntimeTarget::Lmb {
            st.uni_cfg.mod_menu_only = true;
            if let Some(d) = ops::normalize_lmb_dir(&dir) {
                let ls = ops::read_lmb_status(&d, false);
                st.lmb_profile = ls.profile;
                st.lmb_rr_raw = ls.rr_raw;
                st.lmb_rt_crisp = ls.rt_crisp;
                st.lmb_fg_mult = ls.fg_mult;
                st.lmb_cache_dir = ls.cache_dir;
            }
        }
        let _ = universal_ops::save_universal_config(rt, Some(&dir), &st.uni_cfg);
        summary
    }

    fn handle_click(hwnd: HWND, hit: HitId) {
        match hit {
            HitId::None | HitId::TitleDrag => {}
            HitId::BtnMinimize => unsafe {
                let _ = ShowWindow(hwnd, SW_MINIMIZE);
            },
            HitId::BtnMaximize => unsafe {
                if IsZoomed(hwnd).as_bool() {
                    let _ = ShowWindow(hwnd, SW_RESTORE);
                } else {
                    let _ = ShowWindow(hwnd, SW_MAXIMIZE);
                }
                request_repaint(hwnd);
            },
            HitId::BtnClose => unsafe {
                let _ = DestroyWindow(hwnd);
            },
            HitId::BtnUpdatePill => {
                let (busy, edition) = with_app(|ctx| {
                    let st = ctx.ui.borrow();
                    (st.download.active, st.edition)
                })
                .unwrap_or((false, ui_state::AppEdition::LarpSetup));
                if busy {
                    return;
                }
                let shift_down = unsafe { GetKeyState(0x10) < 0 };
                let state = updater::current_state();
                match state {
                    ref st @ UpdateState::UpdateAvailable {
                        ref latest_tag,
                        ref html_url,
                        ref sha256sums_url,
                        ..
                    } => {
                        let legacy_kind = universal_ops::RuntimeTarget::from_edition(edition).legacy_kind();
                        let target_exe_url = st
                            .preferred_universal_exe_url(legacy_kind)
                            .map(str::to_owned);
                        if shift_down || target_exe_url.is_none() {
                            let _ = updater::open_url_in_browser(html_url);
                            with_app(|ctx| {
                                ctx.ui.borrow_mut().push_log(
                                    LogSeverity::Info,
                                    format!("Opened GitHub Release {latest_tag}: {html_url}"),
                                );
                            });
                            request_repaint(hwnd);
                        } else if let Some(exe_url) = target_exe_url {
                            start_setup_self_update(
                                hwnd,
                                latest_tag.clone(),
                                exe_url,
                                sha256sums_url.clone(),
                            );
                        }
                    }
                    UpdateState::Downloading { .. } => {}
                    _ => {
                        with_app(|ctx| {
                            ctx.ui.borrow_mut().push_log(
                                LogSeverity::Info,
                                "Checking GitHub (AntiDajjal/m0-mod-menu) for latest release...",
                            );
                        });
                        trigger_github_update_check(hwnd);
                    }
                }
            }
            HitId::NavDashboard
            | HitId::NavPresets
            | HitId::NavStandalone
            | HitId::NavKeybinds
            | HitId::NavSettings => {
                let next_tab = match hit {
                    HitId::NavDashboard => NavTab::Dashboard,
                    HitId::NavPresets => NavTab::Presets,
                    HitId::NavStandalone => NavTab::Standalone,
                    HitId::NavKeybinds => NavTab::Keybinds,
                    _ => NavTab::Settings,
                };
                with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    st.active_tab = next_tab;
                    st.capturing_slot = 0;
                    st.confirm_uninstall_open = false;
                    if next_tab == NavTab::Standalone {
                        st.refresh_standalone_procs();
                    } else if next_tab == NavTab::Settings {
                        let p = PathBuf::from(st.larp_path_text.trim());
                        st.recent_crash_note = if st.path_valid {
                            ops::detect_recent_crash_log(&p, st.is_vodka(), st.is_bogdy())
                        } else {
                            None
                        };
                        if st.is_lmb() {
                            if let Some(d) = ops::normalize_lmb_dir(&p) {
                                let ls = ops::read_lmb_status(
                                    &d,
                                    st.hw.is_nvidia && st.lmb_nvprofile_ok != Some(true),
                                );
                                st.lmb_profile = ls.profile;
                                st.lmb_rr_raw = ls.rr_raw;
                                st.lmb_rt_crisp = ls.rt_crisp;
                                st.lmb_fg_mult = ls.fg_mult;
                                st.lmb_cache_dir = ls.cache_dir;
                                if st.hw.is_nvidia && ls.nvprofile_ok.is_some() {
                                    st.lmb_nvprofile_ok = ls.nvprofile_ok;
                                }
                            }
                        } else if st.is_bogdy() {
                            let norm = ops::normalize_bogdy_dir(&p);
                            if st.hw.is_nvidia && st.bogdy_nvprofile_ok != Some(true) {
                                st.bogdy_nvprofile_ok = norm
                                    .as_deref()
                                    .and_then(ops::probe_bogdy_nvprofile_status);
                            }
                            let (rt_on, rt_prep) = ops::probe_bogdy_rt_status();
                            st.bogdy_rt_enabled = rt_on;
                            st.bogdy_rt_prepared = rt_prep;
                            st.bogdy_skip_intro = ops::probe_bogdy_skip_intro();
                            st.bogdy_dualsense_on = norm
                                .as_deref()
                                .map(|d| ops::load_bogdy_dualsense(d, &st.hw))
                                .unwrap_or(st.bogdy_dualsense_on);
                            st.bogdy_dlssnr_ready = norm
                                .as_deref()
                                .is_some_and(ops::is_bogdy_dlssnr_present);
                        }
                    }
                });
                if next_tab == NavTab::Keybinds {
                    sync_gui_hotkeys_from_disk(hwnd);
                }
                request_repaint(hwnd);
            }
            HitId::BtnJoinDiscord => {
                let _ = updater::open_url_in_browser(updater::DISCORD_INVITE_URL);
                with_app(|ctx| {
                    ctx.ui.borrow_mut().push_log(
                        LogSeverity::Info,
                        format!(
                            "Opened M0 Discord community (share issues & custom requests): {}",
                            updater::DISCORD_INVITE_URL
                        ),
                    );
                });
                request_repaint(hwnd);
            }
            HitId::BtnSupportCreator => {
                let _ = updater::open_url_in_browser(updater::SUPPORT_URL);
                with_app(|ctx| {
                    ctx.ui.borrow_mut().push_log(
                        LogSeverity::Info,
                        format!(
                            "Opened {}'s support page: {}",
                            updater::CREATOR_NAME,
                            updater::SUPPORT_URL
                        ),
                    );
                });
                request_repaint(hwnd);
            }
            HitId::BtnActivityLog | HitId::DrawerClose => {
                with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    st.log_drawer_open = if hit == HitId::DrawerClose {
                        false
                    } else {
                        !st.log_drawer_open
                    };
                    if st.log_drawer_open {
                        st.log_unread_error = false;
                    }
                });
                request_repaint(hwnd);
            }
            HitId::DrawerCopyLog => {
                let all_text = with_app(|ctx| ctx.ui.borrow().all_log_text()).unwrap_or_default();
                if copy_text_to_clipboard(hwnd, &all_text) {
                    with_app(|ctx| {
                        ctx.ui.borrow_mut().copied_log_until =
                            Some(Instant::now() + Duration::from_secs(2));
                    });
                    request_repaint(hwnd);
                }
            }
            HitId::BtnBrowse => {
                let (is_vodka, is_bogdy, is_lmb) = with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    st.capturing_slot = 0;
                    (st.is_vodka(), st.is_bogdy(), st.is_lmb())
                })
                .unwrap_or((false, false, false));
                // IMPORTANT: Drop all borrows BEFORE opening modal Windows folder dialog!
                let prompt = if is_lmb {
                    "Select your LarpMoreBetter folder (containing larp-launcher.exe & lmb.toml)"
                } else if is_bogdy {
                    "Select your VIctory Bogdy folder (containing victory-amd.exe or v3.1.1)"
                } else if is_vodka {
                    "Select your VODKA folder (containing vodka-continued.exe or vodka.exe)"
                } else {
                    "Select your Larp folder (containing bin\\larp.exe)"
                };
                if let Some(chosen) = pick_folder_dialog(hwnd, prompt) {
                    let resolved = if is_lmb {
                        ops::normalize_lmb_dir(&chosen).unwrap_or(chosen)
                    } else if is_bogdy {
                        ops::normalize_bogdy_dir(&chosen).unwrap_or(chosen)
                    } else if is_vodka {
                        ops::normalize_vodka_dir(&chosen).unwrap_or(chosen)
                    } else {
                        ops::normalize_larp_dir(&chosen).unwrap_or(chosen)
                    };
                    let resolved_s = resolved.to_string_lossy().into_owned();
                    set_path_and_refresh(hwnd, &resolved_s);
                    with_app(|ctx| {
                        let mut st = ctx.ui.borrow_mut();
                        let sev = if st.path_valid {
                            LogSeverity::Success
                        } else {
                            LogSeverity::Warn
                        };
                        st.push_log(sev, format!("Selected folder: {resolved_s}"));
                    });
                    request_repaint(hwnd);
                }
            }
            HitId::PresetCard(preset) => {
                with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    st.capturing_slot = 0;
                    let next = preset.clamp_for_hw(&st.hw);
                    st.selected_preset = next;
                    st.preset_dirty = true;
                    let pname = next.display_name(&st.hw);
                    let psum = next.display_summary(&st.hw);
                    st.push_log(
                        LogSeverity::Info,
                        format!(
                            "Preset selected: {} — {} (Recommended: {}). Click 'Apply Preset' or 'INSTALL / UPDATE'.",
                            pname,
                            psum,
                            next.preferred_launcher_hint(),
                        ),
                    );
                });
                request_repaint(hwnd);
            }
            HitId::PresetQuickAuto
            | HitId::PresetQuickVisuals
            | HitId::PresetQuickBalanced
            | HitId::PresetQuickPerf => {
                let next = match hit {
                    HitId::PresetQuickVisuals => ops::PresetChoice::MaxVisualsRt,
                    HitId::PresetQuickBalanced => ops::PresetChoice::SeriesXBalanced,
                    HitId::PresetQuickPerf => ops::PresetChoice::MaxFpsSeriesS,
                    _ => ops::PresetChoice::SmartBalanced,
                };
                with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    st.capturing_slot = 0;
                    st.selected_preset = next;
                    st.preset_dirty = true;
                    let pname = next.display_name(&st.hw);
                    let psum = next.display_summary(&st.hw);
                    st.push_log(
                        LogSeverity::Info,
                        format!(
                            "Preset selected: {} — {}. Click 'Apply' or 'INSTALL / UPDATE'.",
                            pname,
                            psum,
                        ),
                    );
                    if next == ops::PresetChoice::MaxVisualsRt
                        && st.hw.is_nvidia
                        && !ops::is_dlss5_nr_available_for_mode(
                            &PathBuf::from(st.larp_path_text.trim()),
                            st.is_bogdy(),
                            st.is_vodka(),
                        )
                    {
                        st.push_log(
                            LogSeverity::Warn,
                            "⚠ Top-Notch Visuals: DLSS 5 Neural Rendering (nvngx_dlssnr.dll) not found yet — Ultra GI/RT/Mip/HDR still work, or click 'DOWNLOAD DLSS 5' for full neural rendering.",
                        );
                    }
                });
                request_repaint(hwnd);
            }
            HitId::BtnPresetPrev | HitId::BtnPresetName | HitId::BtnPresetNext => {
                let delta = if hit == HitId::BtnPresetPrev { -1 } else { 1 };
                with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    st.capturing_slot = 0;
                    let next = st.selected_preset.step_for_hw(delta, &st.hw);
                    st.selected_preset = next;
                    st.preset_dirty = true;
                    let pname = next.display_name(&st.hw);
                    let psum = next.display_summary(&st.hw);
                    st.push_log(
                        LogSeverity::Info,
                        format!(
                            "Preset selected: {} — {} (Recommended: {}). Click 'Apply' or 'INSTALL / UPDATE'.",
                            pname,
                            psum,
                            next.preferred_launcher_hint(),
                        ),
                    );
                    if next == ops::PresetChoice::MaxVisualsRt
                        && st.hw.is_nvidia
                        && !ops::is_dlss5_nr_available_for_mode(
                            &PathBuf::from(st.larp_path_text.trim()),
                            st.is_bogdy(),
                            st.is_vodka(),
                        )
                    {
                        st.push_log(
                            LogSeverity::Warn,
                            "⚠ Top-Notch Visuals: DLSS 5 Neural Rendering (nvngx_dlssnr.dll) not found yet — Ultra GI/RT/Mip/HDR still work, or click 'DOWNLOAD DLSS 5' for full neural rendering.",
                        );
                    }
                });
                request_repaint(hwnd);
            }
            HitId::BtnPresetApply => {
                let res = with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    let p = PathBuf::from(st.larp_path_text.trim());
                    let hk = st.current_hotkeys();
                    if st.is_lmb() {
                        let r = ops::apply_preset_to_lmb(&p, &st.hw, hk, st.selected_preset);
                        if r.is_ok()
                            && let Some(d) = ops::normalize_lmb_dir(&p)
                        {
                            let ls = ops::read_lmb_status(&d, false);
                            st.lmb_profile = ls.profile;
                            st.lmb_rr_raw = ls.rr_raw;
                            st.lmb_rt_crisp = ls.rt_crisp;
                            st.lmb_fg_mult = ls.fg_mult;
                            st.lmb_cache_dir = ls.cache_dir;
                        }
                        r
                    } else if st.is_bogdy() {
                        ops::apply_preset_to_bogdy(&p, &st.hw, hk, st.selected_preset)
                    } else if st.is_vodka() {
                        ops::apply_preset_to_vodka(&p, &st.hw, hk, st.selected_preset)
                    } else {
                        ops::apply_preset_to_larp(&p, &st.hw, hk, st.selected_preset)
                    }
                });
                match res {
                    Some(Ok(lines)) => {
                        with_app(|ctx| {
                            let mut st = ctx.ui.borrow_mut();
                            st.preset_dirty = false;
                            st.keys_dirty = false;
                            let has_warn = lines.iter().any(|l| l.starts_with("WARN:"));
                            let banner = if has_warn {
                                format!(
                                    "✓ Applied {} (⚠ DLSS 5 optional — see log)",
                                    st.selected_preset.display_name(&st.hw)
                                )
                            } else {
                                format!(
                                    "✓ Applied preset: {}",
                                    st.selected_preset.display_name(&st.hw)
                                )
                            };
                            st.status_banner =
                                Some((banner, true, Instant::now() + Duration::from_secs(5)));
                            for l in lines {
                                if let Some(msg) = l.strip_prefix("WARN:") {
                                    st.push_log(LogSeverity::Warn, format!("⚠ {}", msg.trim()));
                                } else {
                                    st.push_log(LogSeverity::Success, l);
                                }
                            }
                        });
                    }
                    Some(Err(err)) => {
                        with_app(|ctx| {
                            let mut st = ctx.ui.borrow_mut();
                            st.status_banner = Some((
                                format!("Preset Error: {err}"),
                                false,
                                Instant::now() + Duration::from_secs(6),
                            ));
                            st.push_log(LogSeverity::Error, format!("Preset Error: {err}"));
                        });
                    }
                    None => {}
                }
                request_repaint(hwnd);
            }
            HitId::BtnLaunchX | HitId::BtnLaunchS => {
                let series_s = hit == HitId::BtnLaunchS;
                let now = Instant::now();
                let debounce_block = with_app(|ctx| {
                    let st = ctx.ui.borrow();
                    check_launch_single_flight(st.last_game_launch_at, now).err()
                })
                .flatten();
                if let Some(rem_ms) = debounce_block {
                    with_app(|ctx| {
                        let mut st = ctx.ui.borrow_mut();
                        let msg = format!(
                            "Launch already in progress — wait {:.1}s before clicking Play again.",
                            (rem_ms as f32 / 1000.0).max(0.5)
                        );
                        st.push_log(LogSeverity::Warn, msg.clone());
                        st.status_banner = Some((
                            format!("⏳ {msg}"),
                            false,
                            Instant::now() + Duration::from_secs(4),
                        ));
                    });
                    request_repaint(hwnd);
                    return;
                }
                if is_any_game_port_running() {
                    with_app(|ctx| {
                        let mut st = ctx.ui.borrow_mut();
                        let msg = "A GTA VI game instance is already running! Close the active Americas window before launching again.";
                        st.push_log(LogSeverity::Warn, msg);
                        st.status_banner = Some((
                            format!("⚠ {msg}"),
                            false,
                            Instant::now() + Duration::from_secs(6),
                        ));
                    });
                    request_repaint(hwnd);
                    return;
                }
                let live_edit = with_app(|ctx| get_window_text(ctx.hwnd_edit_path))
                    .unwrap_or_default();
                let res = with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    st.last_game_launch_at = Some(now);
                    st.capturing_slot = 0;
                    if !live_edit.trim().is_empty() && st.larp_path_text.trim() != live_edit.trim() {
                        st.larp_path_text = live_edit.clone();
                    }
                    let p = PathBuf::from(st.larp_path_text.trim());
                    let mut pre_lines = Vec::new();
                    if (!st.mod_menu_only || st.is_lmb())
                        && st.preset_dirty
                        && st.selected_preset != ops::PresetChoice::KeepCurrent
                        && st.already_installed
                    {
                        let hk = st.current_hotkeys();
                        let preset_res = if st.is_lmb() {
                            ops::apply_preset_to_lmb(&p, &st.hw, hk, st.selected_preset)
                        } else if st.is_bogdy() {
                            ops::apply_preset_to_bogdy(&p, &st.hw, hk, st.selected_preset)
                        } else if st.is_vodka() {
                            ops::apply_preset_to_vodka(&p, &st.hw, hk, st.selected_preset)
                        } else {
                            ops::apply_preset_to_larp(&p, &st.hw, hk, st.selected_preset)
                        };
                        match preset_res {
                            Ok(lines) => {
                                st.preset_dirty = false;
                                pre_lines.extend(lines);
                            }
                            Err(e) => return Err(e),
                        }
                    } else if st.keys_dirty && !st.is_standalone_only() && st.path_valid {
                        let hk = st.current_hotkeys();
                        let save_res = if st.is_lmb() {
                            ops::save_hotkeys_to_lmb(&p, &st.hw, hk)
                        } else if st.is_bogdy() {
                            ops::save_hotkeys_to_bogdy(&p, &st.hw, hk)
                        } else if st.is_vodka() {
                            ops::save_hotkeys_to_vodka(&p, &st.hw, hk)
                        } else {
                            ops::save_hotkeys_to_larp(&p, &st.hw, hk)
                        };
                        match save_res {
                            Ok((saved, msg)) => {
                                st.open_vk = saved.open_vk;
                                st.trainer_vk = saved.trainer_vk;
                                st.waypoint_vk = saved.waypoint_vk;
                                st.mod_menu_only = saved.mod_menu_only;
                                st.keys_dirty = false;
                                pre_lines.push(msg);
                            }
                            Err(e) => return Err(e),
                        }
                    }
                    let launched_direct =
                        (st.is_vodka() && series_s)
                            || (st.is_bogdy() && !series_s)
                            || (st.is_lmb() && !series_s);
                    let msg = if st.is_lmb() {
                        // Left button (BtnLaunchX) = Direct Play; Right button (BtnLaunchS) = Official larp-launcher.exe!
                        ops::launch_lmb_game(&p, !series_s)?
                    } else if st.is_bogdy() {
                        // Left button (BtnLaunchX) = Direct Play (NV, zero shader re-scan);
                        // Right button (BtnLaunchS) = Official VIctory-Bogdy-Launcher.exe!
                        let use_s = matches!(
                            st.selected_preset,
                            ops::PresetChoice::MaxFpsSeriesS
                                | ops::PresetChoice::MaxRtSeriesS2k
                                | ops::PresetChoice::MaxRtSeriesS4k
                                | ops::PresetChoice::LowVramSafe
                        );
                        ops::launch_bogdy_game(&p, series_s, use_s)?
                    } else if st.is_vodka() {
                        // Left button (BtnLaunchX) opens VODKA Launcher; right button (BtnLaunchS) Direct Play!
                        let direct_s = if series_s {
                            let use_s = matches!(
                                st.selected_preset,
                                ops::PresetChoice::MaxFpsSeriesS
                                    | ops::PresetChoice::MaxRtSeriesS2k
                                    | ops::PresetChoice::MaxRtSeriesS4k
                                    | ops::PresetChoice::LowVramSafe
                            );
                            Some(use_s)
                        } else {
                            None
                        };
                        ops::launch_vodka_game(&p, direct_s)?
                    } else {
                        ops::launch_larp_game(&p, series_s)?
                    };
                    pre_lines.push(msg);
                    Ok((pre_lines, launched_direct))
                });
                match res {
                    Some(Ok((lines, launched_vodka_direct))) => {
                        let should_close = with_app(|ctx| {
                            let mut st = ctx.ui.borrow_mut();
                            let banner = lines
                                .last()
                                .cloned()
                                .unwrap_or_else(|| "Launched GTA 6 (Larp)!".into());
                            st.status_banner =
                                Some((format!("✓ {banner}"), true, Instant::now() + Duration::from_secs(6)));
                            for l in lines {
                                st.push_log(LogSeverity::Success, l);
                            }
                            st.close_on_play
                        })
                        .unwrap_or(false);
                        if should_close {
                            unsafe {
                                let _ = SetTimer(Some(hwnd), CLOSE_ON_PLAY_TIMER_ID, 1500, None);
                            }
                        } else if launched_vodka_direct {
                            unsafe {
                                let _ = ShowWindow(hwnd, SW_MINIMIZE);
                            }
                        }
                    }
                    Some(Err(err)) => {
                        with_app(|ctx| {
                            let mut st = ctx.ui.borrow_mut();
                            st.last_game_launch_at = None;
                            st.status_banner = Some((
                                format!("✗ Launch Error: {err}"),
                                false,
                                Instant::now() + Duration::from_secs(8),
                            ));
                            st.push_log(LogSeverity::Error, format!("Launch Error: {err}"));
                        });
                    }
                    None => {}
                }
                request_repaint(hwnd);
            }
            HitId::BtnInstallPrimary => {
                let res = with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    st.capturing_slot = 0;
                    let path = PathBuf::from(st.larp_path_text.trim());
                    let hk = st.current_hotkeys();
                    let is_vodka = st.is_vodka();
                    let is_bogdy = st.is_bogdy();
                    let is_lmb = st.is_lmb();
                    let mut lines = if is_lmb {
                        let chosen = if st.preset_dirty {
                            st.selected_preset
                        } else {
                            ops::PresetChoice::KeepCurrent
                        };
                        let l = ops::install_m0_lmb(&path, &st.hw, hk, chosen)?;
                        if chosen != ops::PresetChoice::KeepCurrent {
                            st.preset_dirty = false;
                        }
                        l
                    } else if is_bogdy {
                        ops::install_m0_bogdy(&path, &st.hw, hk)?
                    } else if is_vodka {
                        ops::install_m0_vodka(&path, &st.hw, hk)?
                    } else {
                        ops::install_m0(&path, &st.hw, hk)?
                    };
                    let norm_dir = if is_lmb {
                        ops::normalize_lmb_dir(&path)
                    } else if is_bogdy {
                        ops::normalize_bogdy_dir(&path)
                    } else if is_vodka {
                        ops::normalize_vodka_dir(&path)
                    } else {
                        ops::normalize_larp_dir(&path)
                    }
                    .unwrap_or_else(|| path.clone());
                    let saved_hk = ops::load_hotkeys_from_larp(&norm_dir, &st.hw);
                    st.open_vk = saved_hk.open_vk;
                    st.trainer_vk = saved_hk.trainer_vk;
                    st.waypoint_vk = saved_hk.waypoint_vk;
                    st.mod_menu_only = saved_hk.mod_menu_only;
                    st.keys_dirty = false;
                    if is_lmb {
                        let ls = ops::read_lmb_status(&norm_dir, false);
                        st.lmb_profile = ls.profile;
                        st.lmb_rr_raw = ls.rr_raw;
                        st.lmb_rt_crisp = ls.rt_crisp;
                        st.lmb_fg_mult = ls.fg_mult;
                        st.lmb_cache_dir = ls.cache_dir;
                    } else if !st.mod_menu_only
                        && st.preset_dirty
                        && st.selected_preset != ops::PresetChoice::KeepCurrent
                    {
                        let plines = if is_bogdy {
                            ops::apply_preset_to_bogdy(&path, &st.hw, saved_hk, st.selected_preset)?
                        } else if is_vodka {
                            ops::apply_preset_to_vodka(&path, &st.hw, saved_hk, st.selected_preset)?
                        } else {
                            ops::apply_preset_to_larp(&path, &st.hw, saved_hk, st.selected_preset)?
                        };
                        st.preset_dirty = false;
                        lines.extend(plines);
                    } else if st.mod_menu_only {
                        st.preset_dirty = false;
                    }
                    Ok::<Vec<String>, String>(lines)
                });
                match res {
                    Some(Ok(lines)) => {
                        with_app(|ctx| {
                            let mut st = ctx.ui.borrow_mut();
                            for l in lines {
                                st.push_log(LogSeverity::Success, l);
                            }
                        });
                        refresh_path_status(hwnd, None);
                    }
                    Some(Err(err)) => {
                        with_app(|ctx| {
                            ctx.ui
                                .borrow_mut()
                                .push_log(LogSeverity::Error, format!("Install Error: {err}"));
                        });
                        request_repaint(hwnd);
                    }
                    None => {}
                }
            }
            HitId::BtnInstallAmdnr => {
                let (busy, larp_str) = with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    st.capturing_slot = 0;
                    let path_str = if st.is_universal() {
                        st.uni_paths
                            .get(st.uni_runtime)
                            .map(|p| p.to_string_lossy().into_owned())
                            .unwrap_or_default()
                    } else {
                        st.larp_path_text.clone()
                    };
                    (st.download.active, path_str)
                })
                .unwrap_or((true, String::new()));
                if busy {
                    return;
                }
                let larp_path = PathBuf::from(larp_str.trim());
                if ops::normalize_port_dir_any(&larp_path).is_none() {
                    with_app(|ctx| {
                        ctx.ui.borrow_mut().push_log(
                            LogSeverity::Error,
                            "Please select a valid Larp / VODKA folder before downloading AMDNR Launcher.",
                        );
                    });
                    request_repaint(hwnd);
                    return;
                }
                with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    st.active_tab = NavTab::Dashboard;
                    st.download.reset();
                    st.download.active = true;
                    st.download.kind = crate::ui_state::DownloadKind::AmdnrLauncher;
                    st.download.stage = "Connecting".to_owned();
                    st.download.total_bytes = m0_mod_menu::amd_support::AMDNR_LAUNCHER_SIZE;
                    st.download.started_at = Some(Instant::now());
                    st.dl_progress_t = 0.0;
                    st.push_log(
                        LogSeverity::Info,
                        "Resolving & SHA-256 verifying latest official AMDNR Launcher (GPL-3.0) from 3zwr1/AMD-NR---OptiScaler...",
                    );
                });
                request_repaint(hwnd);

                let hwnd_raw = hwnd.0 as usize;
                let _ = std::thread::Builder::new()
                    .name("m0-amdnr-dl".into())
                    .spawn(move || {
                        let res = ops::download_and_verify_amdnr_launcher(
                            &larp_path,
                            true,
                            |done, total, stage| {
                                if let Ok(mut g) = dlss5_progress_lock().lock() {
                                    g.done = done;
                                    g.total = total;
                                    g.stage = stage.to_owned();
                                }
                                unsafe {
                                    let _ = PostMessageW(
                                        Some(HWND(hwnd_raw as *mut c_void)),
                                        WM_APP_DLSS5_PROGRESS,
                                        WPARAM(0),
                                        LPARAM(0),
                                    );
                                }
                            },
                        );
                        if let Ok(mut g) = dlss5_result_lock().lock() {
                            *g = Some(res);
                        }
                        unsafe {
                            let _ = PostMessageW(
                                Some(HWND(hwnd_raw as *mut c_void)),
                                WM_APP_DLSS5_DONE,
                                WPARAM(0),
                                LPARAM(0),
                            );
                        }
                    });
            }
            HitId::BtnOpenAmdlss5 => {
                let _ = updater::open_url_in_browser(m0_mod_menu::amd_support::AMDLSS5_RELEASES_URL);
                with_app(|ctx| {
                    ctx.ui.borrow_mut().push_log(
                        LogSeverity::Info,
                        format!(
                            "Opened AMDLSS5 (RX 9000/7000 Vulkan NR + 6x Neural Apex): {}",
                            m0_mod_menu::amd_support::AMDLSS5_RELEASES_URL
                        ),
                    );
                });
                request_repaint(hwnd);
            }
            HitId::BtnOpenNeuralHub => {
                let _ = updater::open_url_in_browser(m0_mod_menu::amd_support::NEURALHUB_RELEASES_URL);
                with_app(|ctx| {
                    ctx.ui.borrow_mut().push_log(
                        LogSeverity::Info,
                        format!(
                            "Opened NeuralHub / DLSS-NR-on-AMD (RX 9000/7000/6000): {}",
                            m0_mod_menu::amd_support::NEURALHUB_RELEASES_URL
                        ),
                    );
                });
                request_repaint(hwnd);
            }
            HitId::BtnDlss5 | HitId::BtnInstallFsr => {
                let (busy, larp_str, is_nvidia, fsr_ready, fsr_upd, amdnr_upd, is_uni) =
                    with_app(|ctx| {
                        let mut st = ctx.ui.borrow_mut();
                        st.capturing_slot = 0;
                        let path_str = if st.is_universal() {
                            st.uni_paths
                                .get(st.uni_runtime)
                                .map(|p| p.to_string_lossy().into_owned())
                                .unwrap_or_default()
                        } else {
                            st.larp_path_text.clone()
                        };
                        (
                            st.download.active,
                            path_str,
                            st.hw.is_nvidia,
                            st.fsr_latest_ready,
                            st.fsr_update_required,
                            st.amdnr_update_required,
                            st.is_universal(),
                        )
                    })
                    .unwrap_or((true, String::new(), true, false, false, false, false));
                if busy {
                    return;
                }
                if hit == HitId::BtnDlss5 && !is_nvidia && fsr_ready && !fsr_upd && amdnr_upd {
                    handle_click(hwnd, HitId::BtnInstallAmdnr);
                    return;
                }
                let want_fsr = hit == HitId::BtnInstallFsr || !is_nvidia;
                let larp_path = PathBuf::from(larp_str.trim());
                if ops::normalize_port_dir_any(&larp_path).is_none() {
                    with_app(|ctx| {
                        let msg = if want_fsr {
                            "Please select a valid Larp / VODKA folder before installing AMD FSR 4.1.2."
                        } else {
                            "Please select a valid Larp / VODKA folder before downloading DLSS 5."
                        };
                        let mut st = ctx.ui.borrow_mut();
                        st.push_log(LogSeverity::Error, msg);
                        st.status_banner = Some((msg.to_owned(), false, Instant::now()));
                    });
                    request_repaint(hwnd);
                    return;
                }

                if want_fsr {
                    with_app(|ctx| {
                        let mut st = ctx.ui.borrow_mut();
                        st.active_tab = NavTab::Dashboard;
                        st.download.reset();
                        st.download.active = true;
                        st.download.kind = crate::ui_state::DownloadKind::AmdFsr240;
                        st.download.stage = "Connecting".to_owned();
                        st.download.total_bytes =
                            m0_mod_menu::amd_support::FSR_SDK_240_TOTAL_BYTES;
                        st.download.started_at = Some(Instant::now());
                        st.dl_progress_t = 0.0;
                        st.push_log(
                            LogSeverity::Info,
                            "Downloading official AMD FidelityFX SDK v2.4.0 (FSR 4.1.2 + FSR 3.1.6 + FG 4.0.2, ~83.3 MB, SHA-256 verified)...",
                        );
                    });
                    request_repaint(hwnd);

                    let hwnd_raw = hwnd.0 as usize;
                    let _ = std::thread::Builder::new()
                        .name("m0-fsr240-dl".into())
                        .spawn(move || {
                            let res = ops::download_and_install_fsr_runtime(
                                &larp_path,
                                |done, total, stage| {
                                    if let Ok(mut g) = dlss5_progress_lock().lock() {
                                        g.done = done;
                                        g.total = total;
                                        g.stage = stage.to_owned();
                                    }
                                    unsafe {
                                        let _ = PostMessageW(
                                            Some(HWND(hwnd_raw as *mut c_void)),
                                            WM_APP_DLSS5_PROGRESS,
                                            WPARAM(0),
                                            LPARAM(0),
                                        );
                                    }
                                },
                            );
                            if let Ok(mut g) = dlss5_result_lock().lock() {
                                *g = Some(res);
                            }
                            unsafe {
                                let _ = PostMessageW(
                                    Some(HWND(hwnd_raw as *mut c_void)),
                                    WM_APP_DLSS5_DONE,
                                    WPARAM(0),
                                    LPARAM(0),
                                );
                            }
                        });
                    return;
                }

                // NVIDIA DLSS 5 path: Shift+Click allows importing from an already-extracted local NeuralScreen folder
                let shift_down = unsafe { GetKeyState(0x10) < 0 };
                if shift_down {
                    if let Some(src_dir) = pick_folder_dialog(
                        hwnd,
                        "Select extracted NeuralScreen / DLSS 5 folder (nvngx.dll + nvngx_dlssnr.dll)",
                    ) {
                        match ops::import_dlss5_runtime(&larp_path, &src_dir) {
                            Ok(lines) => {
                                with_app(|ctx| {
                                    let mut st = ctx.ui.borrow_mut();
                                    for l in lines {
                                        st.push_log(LogSeverity::Success, l);
                                    }
                                    if is_uni {
                                        st.sync_universal_runtime_status();
                                    }
                                });
                                if is_uni {
                                    request_repaint(hwnd);
                                } else {
                                    refresh_path_status(hwnd, None);
                                }
                            }
                            Err(err) => {
                                with_app(|ctx| {
                                    ctx.ui.borrow_mut().push_log(
                                        LogSeverity::Error,
                                        format!("DLSS 5 Import Error: {err}"),
                                    );
                                });
                                request_repaint(hwnd);
                            }
                        }
                    }
                    return;
                }

                // Default 1-Click Direct Download from GitHub with live animated progress bar
                with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    st.download.reset();
                    st.download.active = true;
                    st.download.kind = crate::ui_state::DownloadKind::NvidiaDlss5;
                    st.download.stage = "Connecting".to_owned();
                    st.download.started_at = Some(Instant::now());
                    st.dl_progress_t = 0.0;
                    st.push_log(
                        LogSeverity::Info,
                        format!(
                            "Downloading official perseval-BLR/NeuralScreen {} (~219 MB, SHA-256 verified) from {}...",
                            m0_mod_menu::neural_engine::NEURALSCREEN_RELEASE_VERSION,
                            ops::DLSS5_RUNTIME_URL
                        ),
                    );
                });
                request_repaint(hwnd);

                let hwnd_raw = hwnd.0 as usize;
                let _ = std::thread::Builder::new()
                    .name("m0-dlss5-dl".into())
                    .spawn(move || {
                        let res = ops::download_and_install_dlss5_runtime(
                            &larp_path,
                            |done, total, stage| {
                                if let Ok(mut g) = dlss5_progress_lock().lock() {
                                    g.done = done;
                                    g.total = total;
                                    g.stage = stage.to_owned();
                                }
                                unsafe {
                                    let _ = PostMessageW(
                                        Some(HWND(hwnd_raw as *mut c_void)),
                                        WM_APP_DLSS5_PROGRESS,
                                        WPARAM(0),
                                        LPARAM(0),
                                    );
                                }
                            },
                        );
                        if let Ok(mut g) = dlss5_result_lock().lock() {
                            *g = Some(res);
                        }
                        unsafe {
                            let _ = PostMessageW(
                                Some(HWND(hwnd_raw as *mut c_void)),
                                WM_APP_DLSS5_DONE,
                                WPARAM(0),
                                LPARAM(0),
                            );
                        }
                    });
            }
            HitId::BtnBogdyToggleShield => {
                let res = with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    let p = if st.is_universal() {
                        st.uni_paths
                            .get(st.uni_runtime)
                            .or(st.uni_paths.bogdy.as_deref())
                            .map(PathBuf::from)
                            .unwrap_or_default()
                    } else {
                        PathBuf::from(st.larp_path_text.trim())
                    };
                    let next = !st.bogdy_streamline_shield;
                    let r = ops::set_bogdy_streamline_shield(&p, &st.hw, next);
                    if r.is_ok() {
                        st.bogdy_streamline_shield = next;
                        if st.is_universal() {
                            st.uni_cfg.bogdy_streamline_shield = next;
                        }
                        st.bogdy_env_patched = ops::normalize_bogdy_dir(&p)
                            .as_deref()
                            .is_some_and(ops::is_bogdy_env_amd_nvidia_patched);
                    }
                    (next, r)
                });
                match res {
                    Some((next, Ok(lines))) => {
                        with_app(|ctx| {
                            let mut st = ctx.ui.borrow_mut();
                            for l in lines {
                                st.push_log(LogSeverity::Success, l);
                            }
                            st.status_banner = Some((
                                if next {
                                    "✓ Streamline Shield ON (No FG fallback)".into()
                                } else {
                                    "✓ VODKA NVIDIA DLSS FG Active (6-DLL Streamline)".into()
                                },
                                !next,
                                Instant::now() + Duration::from_secs(6),
                            ));
                        });
                    }
                    Some((_, Err(err))) => {
                        with_app(|ctx| {
                            ctx.ui
                                .borrow_mut()
                                .push_log(LogSeverity::Error, format!("Shield Toggle Error: {err}"));
                        });
                    }
                    None => {}
                }
                request_repaint(hwnd);
            }
            HitId::BtnBogdyNvProfile => {
                let target_dir = with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    let p = if st.is_universal() {
                        st.uni_paths
                            .bogdy
                            .clone()
                            .or_else(|| st.uni_paths.get(st.uni_runtime).map(PathBuf::from))
                            .unwrap_or_default()
                    } else {
                        PathBuf::from(st.larp_path_text.trim())
                    };
                    let Some(dir) = ops::normalize_bogdy_dir(&p) else {
                        let err = "Select a valid VIctory Bogdy folder on Dashboard first.";
                        st.push_log(LogSeverity::Error, err);
                        st.status_banner = Some((
                            format!("✗ {err}"),
                            false,
                            Instant::now() + Duration::from_secs(7),
                        ));
                        return None;
                    };
                    if st.is_universal() && !st.is_elevated {
                        st.admin_banner_reason = Some(
                            "Administrator rights required for Bogdy NVIDIA Driver Shader Heap (nvprofile) fix."
                                .into(),
                        );
                    }
                    st.push_log(
                        LogSeverity::Info,
                        format!(
                            "Checking / applying NVIDIA Shader Heap profile ({})...",
                            dir.join("victory-amd.exe").display()
                        ),
                    );
                    st.status_banner = Some((
                        "Checking / applying NVIDIA Shader Heap (accept UAC if prompted)...".into(),
                        true,
                        Instant::now() + Duration::from_secs(15),
                    ));
                    Some(dir)
                })
                .flatten();
                request_repaint(hwnd);
                if let Some(dir) = target_dir {
                    let hwnd_raw = hwnd.0 as isize;
                    std::thread::spawn(move || {
                        let outcome = ops::run_bogdy_nvprofile_fix_elevated_and_wait(&dir);
                        if let Ok(mut g) = bogdy_nvprofile_result_lock().lock() {
                            *g = Some(outcome);
                        }
                        unsafe {
                            let _ = PostMessageW(
                                Some(HWND(hwnd_raw as *mut c_void)),
                                WM_APP_BOGDY_NVPROFILE_DONE,
                                WPARAM(0),
                                LPARAM(0),
                            );
                        }
                    });
                }
            }
            HitId::BtnBogdyPatchEnv => {
                let res = with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    let p = if st.is_universal() {
                        st.uni_paths
                            .get(st.uni_runtime)
                            .or(st.uni_paths.bogdy.as_deref())
                            .map(PathBuf::from)
                            .unwrap_or_default()
                    } else {
                        PathBuf::from(st.larp_path_text.trim())
                    };
                    let Some(dir) = ops::normalize_bogdy_dir(&p) else {
                        return Err("Select a valid VIctory Bogdy folder on Dashboard first.".into());
                    };
                    let r = ops::patch_bogdy_env_amd_nvidia(&dir, &st.hw, st.bogdy_streamline_shield);
                    if r.is_ok() {
                        st.bogdy_env_patched = true;
                    }
                    r
                });
                with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    match res {
                        Some(Ok(msg)) => {
                            st.push_log(LogSeverity::Success, msg.clone());
                            st.status_banner = Some((
                                format!("✓ {msg}"),
                                true,
                                Instant::now() + Duration::from_secs(6),
                            ));
                        }
                        Some(Err(err)) => {
                            st.push_log(LogSeverity::Error, err.clone());
                            st.status_banner =
                                Some((format!("✗ {err}"), false, Instant::now() + Duration::from_secs(6)));
                        }
                        None => {}
                    }
                });
                request_repaint(hwnd);
            }
            HitId::BtnBogdyOpenCache => {
                let dir = ops::resolve_bogdy_cache_dir();
                let _ = std::fs::create_dir_all(&dir);
                let res = ops::launch_local_executable(&dir);
                with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    match res {
                        Ok(msg) => st.push_log(LogSeverity::Info, msg),
                        Err(err) => st.push_log(LogSeverity::Warn, err),
                    }
                });
                request_repaint(hwnd);
            }
            HitId::BtnBogdyToggleRt => {
                let res = with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    let p = if st.is_universal() {
                        st.uni_paths
                            .bogdy
                            .clone()
                            .or_else(|| st.uni_paths.get(st.uni_runtime).map(PathBuf::from))
                            .unwrap_or_default()
                    } else {
                        PathBuf::from(st.larp_path_text.trim())
                    };
                    let next = !st.bogdy_rt_enabled;
                    let r = ops::set_bogdy_ray_tracing(&p, &st.hw, next);
                    if r.is_ok() {
                        st.bogdy_rt_enabled = next;
                        let (_, prep) = ops::probe_bogdy_rt_status();
                        st.bogdy_rt_prepared = prep;
                    }
                    (next, r)
                });
                match res {
                    Some((next, Ok(lines))) => {
                        with_app(|ctx| {
                            let mut st = ctx.ui.borrow_mut();
                            for l in lines {
                                st.push_log(LogSeverity::Success, l);
                            }
                            st.status_banner = Some((
                                if next {
                                    "✓ Bogdy Hardware RT Enabled (with Ray Reconstruction)".into()
                                } else {
                                    "✓ Bogdy Fast Raster Mode Enabled".into()
                                },
                                true,
                                Instant::now() + Duration::from_secs(6),
                            ));
                        });
                    }
                    Some((_, Err(err))) => {
                        with_app(|ctx| {
                            let mut st = ctx.ui.borrow_mut();
                            st.push_log(LogSeverity::Error, format!("Bogdy RT Toggle Error: {err}"));
                            st.status_banner =
                                Some((format!("✗ {err}"), false, Instant::now() + Duration::from_secs(6)));
                        });
                    }
                    None => {}
                }
                request_repaint(hwnd);
            }
            HitId::BtnBogdyToggleSkipIntro => {
                let res = with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    let next = !st.bogdy_skip_intro;
                    let r = ops::set_bogdy_skip_intro(next);
                    if r.is_ok() {
                        st.bogdy_skip_intro = next;
                    }
                    (next, r)
                });
                with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    match res {
                        Some((next, Ok(msg))) => {
                            st.push_log(LogSeverity::Success, msg);
                            st.status_banner = Some((
                                if next {
                                    "✓ Bogdy Skip Intro Enabled".into()
                                } else {
                                    "✓ Bogdy Intro Videos Restored".into()
                                },
                                true,
                                Instant::now() + Duration::from_secs(5),
                            ));
                        }
                        Some((_, Err(err))) => {
                            st.push_log(LogSeverity::Error, err.clone());
                            st.status_banner =
                                Some((format!("✗ {err}"), false, Instant::now() + Duration::from_secs(6)));
                        }
                        None => {}
                    }
                });
                request_repaint(hwnd);
            }
            HitId::BtnBogdyToggleDualSense => {
                let res = with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    let p = if st.is_universal() {
                        st.uni_paths
                            .bogdy
                            .clone()
                            .or_else(|| st.uni_paths.get(st.uni_runtime).map(PathBuf::from))
                            .unwrap_or_default()
                    } else {
                        PathBuf::from(st.larp_path_text.trim())
                    };
                    let next = !st.bogdy_dualsense_on;
                    let r = ops::set_bogdy_dualsense(&p, &st.hw, next);
                    if r.is_ok() {
                        st.bogdy_dualsense_on = next;
                    }
                    (next, r)
                });
                with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    match res {
                        Some((next, Ok(msg))) => {
                            st.push_log(LogSeverity::Success, msg);
                            st.status_banner = Some((
                                if next {
                                    "✓ Native DualSense Haptics & Adaptive Triggers ON".into()
                                } else {
                                    "Native DualSense Haptics OFF".into()
                                },
                                true,
                                Instant::now() + Duration::from_secs(5),
                            ));
                        }
                        Some((_, Err(err))) => {
                            st.push_log(LogSeverity::Error, err.clone());
                            st.status_banner =
                                Some((format!("✗ {err}"), false, Instant::now() + Duration::from_secs(6)));
                        }
                        None => {}
                    }
                });
                request_repaint(hwnd);
            }
            HitId::BtnBogdyBridgeDlssNr => {
                let res = with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    let p = if st.is_universal() {
                        st.uni_paths
                            .bogdy
                            .clone()
                            .or_else(|| st.uni_paths.get(st.uni_runtime).map(PathBuf::from))
                            .unwrap_or_default()
                    } else {
                        PathBuf::from(st.larp_path_text.trim())
                    };
                    let r = ops::bridge_bogdy_dlssnr_from_vodka(&p);
                    if r.is_ok() {
                        st.bogdy_dlssnr_ready = ops::normalize_bogdy_dir(&p)
                            .as_deref()
                            .is_some_and(ops::is_bogdy_dlssnr_present);
                    }
                    r
                });
                with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    match res {
                        Some(Ok(msg)) => {
                            st.push_log(LogSeverity::Success, msg.clone());
                            st.status_banner = Some((
                                "✓ VODKA DLSS Neural Rendering Ready in Bogdy!".into(),
                                true,
                                Instant::now() + Duration::from_secs(6),
                            ));
                        }
                        Some(Err(err)) => {
                            st.push_log(LogSeverity::Warn, err.clone());
                            st.status_banner =
                                Some((format!("⚠ {err}"), false, Instant::now() + Duration::from_secs(7)));
                        }
                        None => {}
                    }
                });
                request_repaint(hwnd);
            }
            HitId::BtnLmbToggleRrRaw => {
                let res = with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    let p = if st.is_universal() {
                        st.uni_paths
                            .lmb
                            .clone()
                            .or_else(|| st.uni_paths.get(st.uni_runtime).map(PathBuf::from))
                            .unwrap_or_default()
                    } else {
                        PathBuf::from(st.larp_path_text.trim())
                    };
                    let r = ops::toggle_lmb_rr_raw(&p);
                    if let Ok((next_rr, _)) = &r {
                        st.lmb_rr_raw = *next_rr;
                        if *next_rr {
                            st.lmb_rt_crisp = true;
                        }
                    }
                    r
                });
                with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    match res {
                        Some(Ok((next_rr, msg))) => {
                            st.push_log(LogSeverity::Success, msg);
                            st.status_banner = Some((
                                if next_rr {
                                    "✓ Beer RR (Raw Reflections) + Crisp RT ON".into()
                                } else {
                                    "Beer RR (Raw Reflections) OFF".into()
                                },
                                true,
                                Instant::now() + Duration::from_secs(5),
                            ));
                        }
                        Some(Err(err)) => {
                            st.push_log(LogSeverity::Warn, err.clone());
                            st.status_banner =
                                Some((format!("⚠ {err}"), false, Instant::now() + Duration::from_secs(6)));
                        }
                        None => {}
                    }
                });
                request_repaint(hwnd);
            }
            HitId::BtnLmbCycleFg => {
                let res = with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    let p = if st.is_universal() {
                        st.uni_paths
                            .lmb
                            .clone()
                            .or_else(|| st.uni_paths.get(st.uni_runtime).map(PathBuf::from))
                            .unwrap_or_default()
                    } else {
                        PathBuf::from(st.larp_path_text.trim())
                    };
                    let r = ops::cycle_lmb_fg_mult(&p);
                    if let Ok((ref mult, _)) = r {
                        st.lmb_fg_mult = mult.clone();
                    }
                    r
                });
                with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    match res {
                        Some(Ok((mult, msg))) => {
                            st.push_log(LogSeverity::Success, msg);
                            st.status_banner = Some((
                                format!("✓ LMB Frame Gen: {mult}"),
                                true,
                                Instant::now() + Duration::from_secs(5),
                            ));
                        }
                        Some(Err(err)) => {
                            st.push_log(LogSeverity::Warn, err.clone());
                            st.status_banner =
                                Some((format!("⚠ {err}"), false, Instant::now() + Duration::from_secs(6)));
                        }
                        None => {}
                    }
                });
                request_repaint(hwnd);
            }
            HitId::BtnLmbNvProfile => {
                let (legacy_nv, res) = with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    let p = if st.is_universal() {
                        st.uni_paths
                            .lmb
                            .clone()
                            .or_else(|| st.uni_paths.get(st.uni_runtime).map(PathBuf::from))
                            .unwrap_or_default()
                    } else {
                        PathBuf::from(st.larp_path_text.trim())
                    };
                    let legacy_nv = ops::lmb_supports_legacy_nvprofile(&p);
                    if legacy_nv && st.is_universal() && !st.is_elevated {
                        st.admin_banner_reason = Some(
                            "Administrator rights required for LMB NVIDIA Driver Shader Heap (nvprofile) fix."
                                .into(),
                        );
                    }
                    (legacy_nv, ops::run_lmb_nv_profile_fix(&p, &st.hw))
                })
                .unwrap_or((false, Err("UI context unavailable.".into())));
                with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    match res {
                        Ok(msg) if !legacy_nv => {
                            if st
                                .admin_banner_reason
                                .as_deref()
                                .is_some_and(|r| r.contains("nvprofile"))
                            {
                                st.admin_banner_reason = None;
                            }
                            st.push_log(LogSeverity::Success, msg.clone());
                            st.status_banner = Some((
                                format!("✓ {msg}"),
                                true,
                                Instant::now() + Duration::from_secs(7),
                            ));
                        }
                        Ok(msg) => {
                            st.push_log(LogSeverity::Info, msg.clone());
                            st.status_banner = Some((
                                "Accept UAC to apply LMB NVIDIA Shader Heap fix...".into(),
                                true,
                                Instant::now() + Duration::from_secs(7),
                            ));
                        }
                        Err(err) => {
                            if legacy_nv && st.is_universal() && !st.is_elevated {
                                st.admin_banner_reason = Some(
                                    "Administrator rights required for LMB NVIDIA Driver Shader Heap (nvprofile) fix."
                                        .into(),
                                );
                            }
                            st.push_log(LogSeverity::Warn, err.clone());
                            st.status_banner =
                                Some((format!("⚠ {err}"), false, Instant::now() + Duration::from_secs(6)));
                        }
                    }
                });
                request_repaint(hwnd);
            }
            HitId::BtnLmbOpenCache => {
                let res = with_app(|ctx| {
                    let st = ctx.ui.borrow();
                    let p = if st.is_universal() {
                        st.uni_paths
                            .lmb
                            .clone()
                            .or_else(|| st.uni_paths.get(st.uni_runtime).map(PathBuf::from))
                            .unwrap_or_default()
                    } else {
                        PathBuf::from(st.larp_path_text.trim())
                    };
                    ops::open_lmb_cache_dir(&p)
                });
                with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    match res {
                        Some(Ok(msg)) => st.push_log(LogSeverity::Info, msg),
                        Some(Err(err)) => st.push_log(LogSeverity::Warn, err),
                        None => {}
                    }
                });
                request_repaint(hwnd);
            }
            HitId::KeyCardMenu | HitId::KeyCardTrainer | HitId::KeyCardWaypoint => {
                let target_slot: u8 = match hit {
                    HitId::KeyCardMenu => 1,
                    HitId::KeyCardTrainer => 2,
                    _ => 3,
                };
                with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    if st.is_standalone_only() && target_slot == 1 {
                        return;
                    }
                    st.pad_capture_hold = 0;
                    st.capturing_slot = if st.capturing_slot == target_slot {
                        0
                    } else {
                        target_slot
                    };
                });
                unsafe {
                    let _ = SetFocus(Some(hwnd));
                }
                request_repaint(hwnd);
            }
            HitId::PadCardMenu | HitId::PadCardTrainer | HitId::PadCardWaypoint => {
                let target_slot: u8 = match hit {
                    HitId::PadCardMenu => 4,
                    HitId::PadCardTrainer => 5,
                    _ => 6,
                };
                with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    if st.is_standalone_only() && target_slot == 4 {
                        return;
                    }
                    st.pad_capture_hold = 0;
                    st.capturing_slot = if st.capturing_slot == target_slot {
                        0
                    } else {
                        target_slot
                    };
                });
                unsafe {
                    let _ = SetFocus(Some(hwnd));
                }
                request_repaint(hwnd);
            }
            HitId::BtnSaveKeys => {
                let res = with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    st.capturing_slot = 0;
                    let hk = st.current_hotkeys();
                    let eff_edition = if st.is_universal() {
                        st.uni_runtime.to_legacy_edition()
                    } else {
                        st.edition
                    };
                    if eff_edition.is_standalone_only() {
                        ops::save_standalone_settings(&st.hw, hk)
                    } else {
                        let p = if st.is_universal() {
                            match st.uni_paths.get(st.uni_runtime) {
                                Some(dir) => dir.to_path_buf(),
                                None => {
                                    return Err(format!(
                                        "Select a valid {} folder on Home before saving keys.",
                                        st.uni_runtime.short_label()
                                    ));
                                }
                            }
                        } else {
                            PathBuf::from(st.larp_path_text.trim())
                        };
                        if eff_edition.is_lmb() {
                            ops::save_hotkeys_to_lmb(&p, &st.hw, hk)
                        } else if eff_edition.is_bogdy() {
                            ops::save_hotkeys_to_bogdy(&p, &st.hw, hk)
                        } else if eff_edition.is_vodka() {
                            ops::save_hotkeys_to_vodka(&p, &st.hw, hk)
                        } else {
                            ops::save_hotkeys_to_larp(&p, &st.hw, hk)
                        }
                    }
                });
                match res {
                    Some(Ok((saved, msg))) => {
                        let live_sync_lines = with_app(|ctx| {
                            let st = ctx.ui.borrow();
                            ops::sync_hotkeys_to_all_running_m0(&st.hw, saved)
                        })
                        .unwrap_or_default();
                        with_app(|ctx| {
                            let mut st = ctx.ui.borrow_mut();
                            st.open_vk = saved.open_vk;
                            st.trainer_vk = saved.trainer_vk;
                            st.waypoint_vk = saved.waypoint_vk;
                            st.open_pad = saved.open_pad;
                            st.trainer_pad = saved.trainer_pad;
                            st.waypoint_pad = saved.waypoint_pad;
                            st.auto_check_updates = saved.auto_check_updates;
                            st.auto_install_updates = saved.auto_install_updates;
                            st.mod_menu_only = saved.mod_menu_only;
                            st.language = saved.language;
                            st.keys_dirty = false;
                            st.push_log(LogSeverity::Success, msg);
                            if !live_sync_lines.is_empty() {
                                for line in &live_sync_lines {
                                    st.push_log(LogSeverity::Success, line.clone());
                                }
                                st.status_banner = Some((
                                    format!(
                                        "✓ Keys saved & live-synced to running game [{}]",
                                        vk_display_name(saved.trainer_vk),
                                    ),
                                    true,
                                    Instant::now() + Duration::from_secs(6),
                                ));
                            } else {
                                st.status_banner = Some((
                                    format!(
                                        "✓ Hotkeys saved (Boost [{}] | Trainer [{}])",
                                        vk_display_name(saved.open_vk),
                                        vk_display_name(saved.trainer_vk),
                                    ),
                                    true,
                                    Instant::now() + Duration::from_secs(5),
                                ));
                            }
                        });
                    }
                    Some(Err(err)) => {
                        with_app(|ctx| {
                            ctx.ui
                                .borrow_mut()
                                .push_log(LogSeverity::Error, format!("Save Keys Error: {err}"));
                        });
                    }
                    None => {}
                }
                request_repaint(hwnd);
            }
            HitId::LangEnglish | HitId::LangTurkish | HitId::LangChinese => {
                use m0_mod_menu::config::Language;
                let chosen = match hit {
                    HitId::LangTurkish => Language::Turkish,
                    HitId::LangChinese => Language::Chinese,
                    _ => Language::English,
                };
                ops::save_launcher_language(chosen);
                with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    st.capturing_slot = 0;
                    st.language = chosen;
                    st.status_banner = Some((
                        i18n_setup::fmt_lang_saved_banner(chosen),
                        true,
                        Instant::now() + Duration::from_secs(5),
                    ));
                    let hk = st.current_hotkeys();
                    if st.is_universal() {
                        st.uni_cfg.language = chosen;
                        let dir = st.uni_paths.get(st.uni_runtime);
                        let _ = universal_ops::save_universal_config(st.uni_runtime, dir, &st.uni_cfg);
                    }
                    let eff_edition = if st.is_universal() {
                        st.uni_runtime.to_legacy_edition()
                    } else {
                        st.edition
                    };
                    let eff_path = if st.is_universal() {
                        st.uni_paths.get(st.uni_runtime).map(PathBuf::from)
                    } else if st.path_valid {
                        Some(PathBuf::from(st.larp_path_text.trim()))
                    } else {
                        None
                    };
                    if eff_edition.is_standalone_only() {
                        match ops::save_standalone_settings(&st.hw, hk) {
                            Ok((_, msg)) => st.push_log(LogSeverity::Success, msg),
                            Err(e) => st.push_log(
                                LogSeverity::Warn,
                                format!("Could not save standalone language: {e}"),
                            ),
                        }
                    } else if let Some(p) = eff_path {
                        let save_res = if eff_edition.is_lmb() {
                            ops::save_hotkeys_to_lmb(&p, &st.hw, hk)
                        } else if eff_edition.is_bogdy() {
                            ops::save_hotkeys_to_bogdy(&p, &st.hw, hk)
                        } else if eff_edition.is_vodka() {
                            ops::save_hotkeys_to_vodka(&p, &st.hw, hk)
                        } else {
                            ops::save_hotkeys_to_larp(&p, &st.hw, hk)
                        };
                        match save_res {
                            Ok(_) => {
                                st.push_log(
                                    LogSeverity::Success,
                                    format!(
                                        "Launcher & in-game UI language set to {} ({}) — saved to M0Config.ini.",
                                        chosen.name(),
                                        chosen.ini_val()
                                    ),
                                );
                            }
                            Err(e) => st.push_log(
                                LogSeverity::Warn,
                                format!("Could not save language to M0Config.ini yet: {e}"),
                            ),
                        }
                    } else {
                        st.push_log(
                            LogSeverity::Info,
                            format!(
                                "Launcher & in-game UI language set to {} ({}) — will also sync to M0Config.ini on install.",
                                chosen.name(),
                                chosen.ini_val()
                            ),
                        );
                    }
                    let hw_clone = st.hw.clone();
                    let hk_sync = st.current_hotkeys();
                    let live = ops::sync_hotkeys_to_all_running_m0(&hw_clone, hk_sync);
                    for l in live {
                        st.push_log(LogSeverity::Success, l);
                    }
                });
                request_repaint(hwnd);
            }
            HitId::ThemeObsidian
            | HitId::ThemeMonsterPlush
            | HitId::ThemeViceGlass
            | HitId::ThemeCyberViolet => {
                use crate::ui_state::LauncherTheme;
                let chosen = match hit {
                    HitId::ThemeMonsterPlush => LauncherTheme::MonsterPlush,
                    HitId::ThemeViceGlass => LauncherTheme::ViceGlass,
                    HitId::ThemeCyberViolet => LauncherTheme::CyberViolet,
                    _ => LauncherTheme::ObsidianBlue,
                };
                ops::save_launcher_theme(chosen);
                let edit_hwnd = with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    st.capturing_slot = 0;
                    st.theme = chosen;
                    let lang = st.language;
                    st.status_banner = Some((
                        crate::i18n_setup::fmt_theme_saved_banner(lang, chosen),
                        true,
                        Instant::now() + Duration::from_secs(5),
                    ));
                    st.push_log(
                        LogSeverity::Success,
                        format!("Launcher theme set to {}.", chosen.display_name()),
                    );
                    ctx.hwnd_edit_path
                });
                if let Some(eh) = edit_hwnd {
                    unsafe {
                        let _ = InvalidateRect(Some(eh), None, true);
                    }
                }
                request_repaint(hwnd);
            }
            HitId::ToggleModMenuOnly => {
                with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    st.capturing_slot = 0;
                    if st.is_lmb() {
                        st.mod_menu_only = true;
                        st.toggle_mod_only_t = 1.0;
                        st.push_log(
                            LogSeverity::Info,
                            "LMB always installs mods\\M0ModMenu.dll (leaves bin\\dxgi.dll intact) while syncing full lmb.toml presets.",
                        );
                        return;
                    }
                    st.mod_menu_only = !st.mod_menu_only;
                    let enabled = st.mod_menu_only;
                    if enabled {
                        st.preset_dirty = false;
                    }
                    if st.path_valid && st.already_installed {
                        let p = PathBuf::from(st.larp_path_text.trim());
                        let hk = st.current_hotkeys();
                        let save_res = if st.is_vodka() {
                            ops::save_hotkeys_to_vodka(&p, &st.hw, hk)
                        } else {
                            ops::save_hotkeys_to_larp(&p, &st.hw, hk)
                        };
                        match save_res {
                            Ok(_) => {
                                let op = vk_display_name(hk.open_vk);
                                let tr = vk_display_name(hk.trainer_vk);
                                let msg = if enabled {
                                    format!(
                                        "{tr} Mod Menu Only ON (saved to M0Config.ini — skips Boost, HUD, Governor, DLSS 5 & options.ini; [{op}] stays free)."
                                    )
                                } else {
                                    format!(
                                        "Full M0 Mod Menu mode restored (saved to M0Config.ini — [{op}] Boost + [{tr}] Trainer enabled)."
                                    )
                                };
                                st.push_log(LogSeverity::Success, msg);
                                st.status_banner = Some((
                                    if enabled {
                                        format!("✓ {tr} Mod Menu Only ON (saved to M0Config.ini)")
                                    } else {
                                        format!("✓ Full Mode ON ([{op}] Boost + [{tr}] Trainer)")
                                    },
                                    true,
                                    Instant::now() + Duration::from_secs(6),
                                ));
                            }
                            Err(e) => st.push_log(
                                LogSeverity::Warn,
                                format!("Could not persist F4-Only mode yet: {e}"),
                            ),
                        }
                    } else {
                        let op = vk_display_name(st.open_vk);
                        let tr = vk_display_name(st.trainer_vk);
                        st.push_log(
                            LogSeverity::Info,
                            if enabled {
                                format!(
                                    "{tr} Mod Menu Only ON — click INSTALL {tr} MOD MENU ONLY to inject only the [{tr}] Trainer (zero Boost/options.ini edits)."
                                )
                            } else {
                                format!("Full M0 Mod Menu mode selected ([{op}] Boost + [{tr}] Trainer).")
                            },
                        );
                    }
                });
                request_repaint(hwnd);
            }
            HitId::ToggleAutoUpdate => {
                with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    st.auto_check_updates = !st.auto_check_updates;
                    let enabled = st.auto_check_updates;
                    if st.is_universal() {
                        st.uni_cfg.auto_check_updates = enabled;
                        let dir = st.uni_paths.get(st.uni_runtime);
                        let _ = universal_ops::save_universal_config(st.uni_runtime, dir, &st.uni_cfg);
                        st.push_log(
                            LogSeverity::Success,
                            format!(
                                "GitHub auto-check on launch set to {} (saved to M0Config.ini).",
                                if enabled { "ON" } else { "OFF" }
                            ),
                        );
                        return;
                    }
                    let hk = st.current_hotkeys();
                    if st.is_standalone_only() {
                        match ops::save_standalone_settings(&st.hw, hk) {
                            Ok((_, msg)) => st.push_log(LogSeverity::Success, msg),
                            Err(e) => st.push_log(LogSeverity::Warn, format!("Could not persist setting yet: {e}")),
                        }
                    } else if st.path_valid && st.already_installed {
                        let p = PathBuf::from(st.larp_path_text.trim());
                        let save_res = if st.is_lmb() {
                            ops::save_hotkeys_to_lmb(&p, &st.hw, hk)
                        } else if st.is_bogdy() {
                            ops::save_hotkeys_to_bogdy(&p, &st.hw, hk)
                        } else if st.is_vodka() {
                            ops::save_hotkeys_to_vodka(&p, &st.hw, hk)
                        } else {
                            ops::save_hotkeys_to_larp(&p, &st.hw, hk)
                        };
                        match save_res {
                            Ok(_) => st.push_log(
                                LogSeverity::Success,
                                format!(
                                    "GitHub auto-check on launch set to {} (saved to M0Config.ini).",
                                    if enabled { "ON" } else { "OFF" }
                                ),
                            ),
                            Err(e) => st.push_log(LogSeverity::Warn, format!("Could not persist setting yet: {e}")),
                        }
                    } else {
                        st.keys_dirty = true;
                        st.push_log(
                            LogSeverity::Info,
                            format!(
                                "GitHub auto-check on launch set to {} (applies on install).",
                                if enabled { "ON" } else { "OFF" }
                            ),
                        );
                    }
                });
                request_repaint(hwnd);
            }
            HitId::ToggleAutoInstall => {
                with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    st.auto_install_updates = !st.auto_install_updates;
                    let enabled = st.auto_install_updates;
                    if st.is_universal() {
                        st.uni_cfg.auto_install_updates = enabled;
                        let dir = st.uni_paths.get(st.uni_runtime);
                        let _ = universal_ops::save_universal_config(st.uni_runtime, dir, &st.uni_cfg);
                        st.push_log(
                            LogSeverity::Success,
                            format!(
                                "Automatic M0 updates (SHA-256 verified) set to {} (saved to M0Config.ini).",
                                if enabled { "ON" } else { "OFF" }
                            ),
                        );
                        return;
                    }
                    let hk = st.current_hotkeys();
                    if st.is_standalone_only() {
                        match ops::save_standalone_settings(&st.hw, hk) {
                            Ok((_, msg)) => st.push_log(LogSeverity::Success, msg),
                            Err(e) => st.push_log(LogSeverity::Warn, format!("Could not persist setting yet: {e}")),
                        }
                    } else if st.path_valid && st.already_installed {
                        let p = PathBuf::from(st.larp_path_text.trim());
                        let save_res = if st.is_lmb() {
                            ops::save_hotkeys_to_lmb(&p, &st.hw, hk)
                        } else if st.is_bogdy() {
                            ops::save_hotkeys_to_bogdy(&p, &st.hw, hk)
                        } else if st.is_vodka() {
                            ops::save_hotkeys_to_vodka(&p, &st.hw, hk)
                        } else {
                            ops::save_hotkeys_to_larp(&p, &st.hw, hk)
                        };
                        match save_res {
                            Ok(_) => st.push_log(
                                LogSeverity::Success,
                                format!(
                                    "Automatic M0 updates (SHA-256 verified) set to {} (saved to M0Config.ini).",
                                    if enabled { "ON" } else { "OFF" }
                                ),
                            ),
                            Err(e) => st.push_log(
                                LogSeverity::Warn,
                                format!("Could not persist setting yet: {e}"),
                            ),
                        }
                    } else {
                        st.keys_dirty = true;
                        st.push_log(
                            LogSeverity::Info,
                            format!(
                                "Automatic M0 updates (SHA-256 verified) set to {} (applies on install).",
                                if enabled { "ON" } else { "OFF" }
                            ),
                        );
                    }
                });
                request_repaint(hwnd);
            }
            HitId::BtnOpenStandaloneDir => {
                let dir = ops::standalone_stage_dir();
                let _ = std::fs::create_dir_all(&dir);
                let res = ops::launch_local_executable(&dir);
                with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    match res {
                        Ok(msg) => st.push_log(LogSeverity::Info, msg),
                        Err(err) => st.push_log(LogSeverity::Warn, err),
                    }
                });
                request_repaint(hwnd);
            }
            HitId::BtnCleanStandaloneCache => {
                let res = ops::clean_standalone_stage_cache(false);
                with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    match res {
                        Ok(msg) => {
                            st.status_banner = Some((
                                format!("✓ {msg}"),
                                true,
                                Instant::now() + Duration::from_secs(6),
                            ));
                            st.push_log(LogSeverity::Success, msg);
                        }
                        Err(err) => {
                            st.status_banner = Some((
                                format!("✗ {err}"),
                                false,
                                Instant::now() + Duration::from_secs(6),
                            ));
                            st.push_log(LogSeverity::Error, err);
                        }
                    }
                });
                request_repaint(hwnd);
            }
            HitId::ToggleCloseOnPlay => {
                with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    st.close_on_play = !st.close_on_play;
                    ops::save_close_on_play(st.close_on_play);
                    let state_str = if st.close_on_play { "ON" } else { "OFF" };
                    st.push_log(
                        LogSeverity::Info,
                        format!("Close launcher automatically when game starts: {state_str}"),
                    );
                });
                request_repaint(hwnd);
            }
            HitId::BtnSafeLaunch => {
                let (valid, p, edition) = with_app(|ctx| {
                    let st = ctx.ui.borrow();
                    if st.is_universal() {
                        let dir = st.uni_paths.get(st.uni_runtime).map(PathBuf::from);
                        (
                            dir.is_some(),
                            dir.unwrap_or_default(),
                            st.uni_runtime.to_legacy_edition(),
                        )
                    } else {
                        (st.path_valid, PathBuf::from(st.larp_path_text.trim()), st.edition)
                    }
                })
                .unwrap_or((false, PathBuf::new(), ui_state::AppEdition::LarpSetup));
                if !valid {
                    with_app(|ctx| {
                        ctx.ui.borrow_mut().push_log(
                            LogSeverity::Error,
                            "Select a valid game folder on the Dashboard before Safe Launch.",
                        );
                    });
                    request_repaint(hwnd);
                    return;
                }
                match ops::safe_launch_game(&p, edition) {
                    Ok(msg) => {
                        let should_close = with_app(|ctx| {
                            let mut st = ctx.ui.borrow_mut();
                            st.status_banner = Some((
                                format!("✓ {msg}"),
                                true,
                                Instant::now() + Duration::from_secs(6),
                            ));
                            st.push_log(LogSeverity::Success, msg);
                            st.close_on_play
                        })
                        .unwrap_or(false);
                        if should_close {
                            unsafe {
                                let _ = SetTimer(Some(hwnd), CLOSE_ON_PLAY_TIMER_ID, 1500, None);
                            }
                        }
                    }
                    Err(e) => {
                        with_app(|ctx| {
                            ctx.ui.borrow_mut().push_log(
                                LogSeverity::Error,
                                format!("Safe Launch Error: {e}"),
                            );
                        });
                    }
                }
                request_repaint(hwnd);
            }
            HitId::TogglePurge => {
                with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    st.purge_on_uninstall = !st.purge_on_uninstall;
                });
                request_repaint(hwnd);
            }
            HitId::BtnDangerUninstall => {
                let (valid, is_vodka, is_bogdy, is_lmb) = with_app(|ctx| {
                    let st = ctx.ui.borrow();
                    (st.path_valid, st.is_vodka(), st.is_bogdy(), st.is_lmb())
                })
                .unwrap_or((false, false, false, false));
                if !valid {
                    with_app(|ctx| {
                        ctx.ui.borrow_mut().push_log(
                            LogSeverity::Error,
                            if is_lmb {
                                "Select a valid LarpMoreBetter folder on the Dashboard before uninstalling."
                            } else if is_bogdy {
                                "Select a valid VIctory Bogdy folder on the Dashboard before uninstalling."
                            } else if is_vodka {
                                "Select a valid VODKA folder on the Dashboard before uninstalling."
                            } else {
                                "Select a valid Larp folder on the Dashboard before uninstalling."
                            },
                        );
                    });
                    request_repaint(hwnd);
                    return;
                }
                with_app(|ctx| {
                    ctx.ui.borrow_mut().confirm_uninstall_open = true;
                });
                request_repaint(hwnd);
            }
            HitId::ModalCancelUninstall | HitId::ModalBackdrop => {
                with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    st.confirm_uninstall_open = false;
                    st.confirm_uninstall_launcher_open = false;
                });
                request_repaint(hwnd);
            }
            HitId::ModalConfirmUninstall => {
                let (is_uni, res) = with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    st.confirm_uninstall_open = false;
                    let purge = st.purge_on_uninstall;
                    if st.is_universal() {
                        let rt = st.uni_runtime;
                        let r = match rt {
                            universal_ops::RuntimeTarget::TrainerOnly => {
                                Ok(vec!["Trainer-Only has no installed game files to uninstall.".into()])
                            }
                            _ => match st.uni_paths.get(rt).map(PathBuf::from) {
                                Some(dir) => match rt {
                                    universal_ops::RuntimeTarget::Larp => {
                                        ops::uninstall_m0(&dir, purge)
                                    }
                                    universal_ops::RuntimeTarget::Vodka => {
                                        ops::uninstall_m0_vodka(&dir, purge)
                                    }
                                    universal_ops::RuntimeTarget::Bogdy => {
                                        ops::uninstall_m0_bogdy(&dir, purge)
                                    }
                                    universal_ops::RuntimeTarget::Lmb => {
                                        ops::uninstall_m0_lmb(&dir, purge)
                                    }
                                    universal_ops::RuntimeTarget::Tequila => {
                                        ops::uninstall_m0_tequila(&dir, purge)
                                    }
                                    universal_ops::RuntimeTarget::Suspect => {
                                        ops::uninstall_m0_suspect(&dir, purge)
                                    }
                                    universal_ops::RuntimeTarget::Mandy => {
                                        ops::uninstall_m0_mandy(&dir, purge)
                                    }
                                    universal_ops::RuntimeTarget::Leila => {
                                        ops::uninstall_m0_leila(&dir, purge)
                                    }
                                    universal_ops::RuntimeTarget::Cnf => {
                                        ops::uninstall_m0_cnf(&dir, purge)
                                    }
                                    universal_ops::RuntimeTarget::TrainerOnly => unreachable!(),
                                },
                                None => Err(format!(
                                    "No valid {} folder configured to uninstall.",
                                    rt.short_label()
                                )),
                            },
                        };
                        (true, r)
                    } else {
                        let p = PathBuf::from(st.larp_path_text.trim());
                        let r = if st.is_lmb() {
                            ops::uninstall_m0_lmb(&p, purge)
                        } else if st.is_bogdy() {
                            ops::uninstall_m0_bogdy(&p, purge)
                        } else if st.is_vodka() {
                            ops::uninstall_m0_vodka(&p, purge)
                        } else {
                            ops::uninstall_m0(&p, purge)
                        };
                        (false, r)
                    }
                })
                .map(|(u, r)| (u, Some(r)))
                .unwrap_or((false, None));
                match res {
                    Some(Ok(lines)) => {
                        with_app(|ctx| {
                            let mut st = ctx.ui.borrow_mut();
                            for l in &lines {
                                st.push_log(LogSeverity::Success, l.as_str());
                            }
                            let done_msg = lines
                                .last()
                                .cloned()
                                .unwrap_or_else(|| "Uninstalled M0 Mod Menu cleanly.".into());
                            if is_uni {
                                st.sync_universal_runtime_status();
                            }
                            st.status_banner = Some((
                                format!("✓ {done_msg}"),
                                true,
                                Instant::now() + Duration::from_secs(7),
                            ));
                        });
                        if !is_uni {
                            refresh_path_status(hwnd, None);
                        }
                        request_repaint(hwnd);
                    }
                    Some(Err(err)) => {
                        with_app(|ctx| {
                            let mut st = ctx.ui.borrow_mut();
                            st.push_log(LogSeverity::Error, format!("Uninstall Error: {err}"));
                            st.status_banner = Some((
                                format!("✗ Uninstall failed: {err}"),
                                false,
                                Instant::now() + Duration::from_secs(8),
                            ));
                        });
                        request_repaint(hwnd);
                    }
                    None => {}
                }
            }
            HitId::ModalConfirmUninstallLauncher => {
                let paths = with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    st.confirm_uninstall_open = false;
                    st.confirm_uninstall_launcher_open = false;
                    st.uni_paths.clone()
                })
                .unwrap_or_default();
                match universal_ops::uninstall_complete_launcher(&paths, true) {
                    Ok(lines) => {
                        with_app(|ctx| {
                            let mut st = ctx.ui.borrow_mut();
                            for l in &lines {
                                st.push_log(LogSeverity::Success, l.as_str());
                            }
                            st.sync_universal_runtime_status();
                            st.status_banner = Some((
                                "✓ Uninstalled M0 Universal Launcher — closing to finish cleanup...".into(),
                                true,
                                Instant::now() + Duration::from_secs(6),
                            ));
                        });
                        unsafe {
                            let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
                        }
                    }
                    Err(err) => {
                        with_app(|ctx| {
                            let mut st = ctx.ui.borrow_mut();
                            st.push_log(
                                LogSeverity::Error,
                                format!("Complete Uninstall Error: {err}"),
                            );
                            st.status_banner = Some((
                                format!("✗ Complete uninstall failed: {err}"),
                                false,
                                Instant::now() + Duration::from_secs(8),
                            ));
                        });
                        request_repaint(hwnd);
                    }
                }
            }
            HitId::BtnScanProcesses => {
                with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    st.refresh_standalone_procs();
                    let n = st.standalone_procs.len();
                    if n == 0 {
                        st.push_log(
                            LogSeverity::Info,
                            "Scan complete: no running Larp / Darner / GTA VI port found yet.",
                        );
                    } else {
                        let found_list = st
                            .standalone_procs
                            .iter()
                            .take(4)
                            .map(|p| format!("{} [{}]", p.exe_name, p.port_tag))
                            .collect::<Vec<_>>()
                            .join(", ");
                        st.push_log(
                            LogSeverity::Success,
                            format!("Found {n} injectable target(s): {found_list}"),
                        );
                    }
                });
                request_repaint(hwnd);
            }
            HitId::ToggleAutoInject => {
                with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    st.auto_inject_standalone = !st.auto_inject_standalone;
                    let on = st.auto_inject_standalone;
                    st.push_log(
                        if on { LogSeverity::Success } else { LogSeverity::Info },
                        if on {
                            "Auto-Inject ON: watching every 1.5s for Larp, Darner, Clancy, Victory or any GTA VI port."
                        } else {
                            "Auto-Inject OFF."
                        },
                    );
                });
                if with_app(|ctx| ctx.ui.borrow().auto_inject_standalone).unwrap_or(false) {
                    run_standalone_scan_tick(hwnd);
                }
                request_repaint(hwnd);
            }
            HitId::ToggleShowAllProcs => {
                with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    st.show_all_procs = !st.show_all_procs;
                    st.refresh_standalone_procs();
                });
                request_repaint(hwnd);
            }
            HitId::ProcRow0 | HitId::ProcRow1 | HitId::ProcRow2 => {
                let row_idx = match hit {
                    HitId::ProcRow0 => 0,
                    HitId::ProcRow1 => 1,
                    _ => 2,
                };
                with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    if let Some(p) = st.standalone_procs.get(row_idx) {
                        st.selected_pid = Some(p.pid);
                    }
                });
                request_repaint(hwnd);
            }
            HitId::BtnBrowseCustomDll => {
                if let Some(chosen) =
                    pick_dll_file_dialog(hwnd, "Select x64 Mod DLL / ASI to Inject")
                {
                    match ops::validate_pe64_dll(&chosen) {
                        Ok(()) => {
                            with_app(|ctx| {
                                let mut st = ctx.ui.borrow_mut();
                                st.push_log(
                                    LogSeverity::Success,
                                    format!("Selected custom standalone DLL: {}", chosen.display()),
                                );
                                st.custom_dll_path = Some(chosen);
                            });
                        }
                        Err(err) => {
                            with_app(|ctx| {
                                ctx.ui
                                    .borrow_mut()
                                    .push_log(LogSeverity::Error, format!("Invalid DLL: {err}"));
                            });
                        }
                    }
                    request_repaint(hwnd);
                }
            }
            HitId::BtnClearCustomDll => {
                with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    st.custom_dll_path = None;
                    let tr = vk_display_name(st.trainer_vk);
                    st.push_log(
                        LogSeverity::Info,
                        format!("Switched payload back to built-in M0 [{tr}] Mod Menu (M0ModMenu.dll)."),
                    );
                });
                request_repaint(hwnd);
            }
            HitId::BtnExportStandalone => {
                if let Some(dst_dir) = pick_folder_dialog(
                    hwnd,
                    "Select any port's mods\\ folder (e.g. Darner\\mods or Larp\\mods) to export M0ModMenu.dll",
                ) {
                    let res = with_app(|ctx| {
                        let st = ctx.ui.borrow();
                        let hk = st.current_hotkeys();
                        ops::export_standalone_to_folder(&dst_dir, &st.hw, hk)
                    });
                    match res {
                        Some(Ok(lines)) => {
                            with_app(|ctx| {
                                let mut st = ctx.ui.borrow_mut();
                                for l in lines {
                                    st.push_log(LogSeverity::Success, l);
                                }
                                st.status_banner = Some((
                                    format!("✓ Exported M0ModMenu.dll -> {}", dst_dir.display()),
                                    true,
                                    Instant::now() + Duration::from_secs(7),
                                ));
                            });
                        }
                        Some(Err(err)) => {
                            with_app(|ctx| {
                                let mut st = ctx.ui.borrow_mut();
                                st.push_log(
                                    LogSeverity::Error,
                                    format!("Standalone Export Error: {err}"),
                                );
                                st.status_banner = Some((
                                    format!("✗ Export failed: {err}"),
                                    false,
                                    Instant::now() + Duration::from_secs(7),
                                ));
                            });
                        }
                        None => {}
                    }
                    request_repaint(hwnd);
                }
            }
            HitId::BtnInjectNow => {
                let target_opt = with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    st.refresh_standalone_procs();
                    st.selected_target().cloned()
                })
                .flatten();

                let Some(target) = target_opt else {
                    with_app(|ctx| {
                        let mut st = ctx.ui.borrow_mut();
                        st.push_log(
                            LogSeverity::Warn,
                            "No running Larp / Darner / GTA VI process detected. Launch your port first or toggle 'Show all running DX12 apps'.",
                        );
                        st.status_banner = Some((
                            "○ No target running — launch Larp / Darner / GTA VI first".to_owned(),
                            false,
                            Instant::now() + Duration::from_secs(5),
                        ));
                    });
                    request_repaint(hwnd);
                    return;
                };

                let res = with_app(|ctx| {
                    let st = ctx.ui.borrow();
                    let hk = st.current_hotkeys();
                    let custom = st.custom_dll_path.clone();
                    ops::inject_standalone_m0(
                        target.pid,
                        &target.exe_name,
                        &st.hw,
                        hk,
                        custom.as_deref(),
                    )
                });
                match res {
                    Some(Ok(lines)) => {
                        with_app(|ctx| {
                            let mut st = ctx.ui.borrow_mut();
                            let live_synced = lines.iter().any(|l| l.contains("already loaded inside"));
                            for l in lines {
                                st.push_log(LogSeverity::Success, l);
                            }
                            if st.is_standalone_only() && st.custom_dll_path.is_none() {
                                st.keys_dirty = false;
                            }
                            let banner = if st.custom_dll_path.is_some() {
                                format!(
                                    "✓ Injected custom DLL into {} (PID {})!",
                                    target.exe_name, target.pid
                                )
                            } else if live_synced {
                                format!(
                                    "✓ Synced M0 [{}] into running {} (PID {})!",
                                    vk_display_name(st.trainer_vk),
                                    target.exe_name,
                                    target.pid
                                )
                            } else {
                                format!(
                                    "✓ Injected M0 [{}] into {} (PID {})!",
                                    vk_display_name(st.trainer_vk),
                                    target.exe_name,
                                    target.pid
                                )
                            };
                            st.status_banner =
                                Some((banner, true, Instant::now() + Duration::from_secs(8)));
                            st.refresh_standalone_procs();
                        });
                    }
                    Some(Err(err)) => {
                        with_app(|ctx| {
                            let mut st = ctx.ui.borrow_mut();
                            st.push_log(LogSeverity::Error, format!("Injection Error: {err}"));
                            st.status_banner = Some((
                                format!("✗ {err}"),
                                false,
                                Instant::now() + Duration::from_secs(8),
                            ));
                        });
                    }
                    None => {}
                }
                request_repaint(hwnd);
            }
            // --- M0 Universal Launcher v3.0 Click Handlers ---
            HitId::UniNav(tab) => {
                with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    st.uni_tab = tab;
                    st.uni_scroll_y = 0;
                    st.uni_launch_popover = false;
                    st.capturing_slot = 0;
                    st.confirm_uninstall_open = false;
                    st.confirm_uninstall_launcher_open = false;
                    if tab == UniversalTab::Home
                        && st.uni_runtime == universal_ops::RuntimeTarget::TrainerOnly
                    {
                        st.refresh_standalone_procs();
                    }
                    if tab == UniversalTab::Saves {
                        st.refresh_save_manager_snapshot();
                    }
                });
                request_repaint(hwnd);
            }
            HitId::UniRuntime(rt) => {
                let follow_up = with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    st.switch_universal_runtime(rt);
                    if rt == universal_ops::RuntimeTarget::TrainerOnly {
                        st.refresh_standalone_procs();
                    }
                    let auto_check = rt.port_index().is_some_and(|idx| {
                        should_auto_check_port_on_select(rt, &st.port_updates[idx])
                    });
                    let nv_probe = if st.hw.is_nvidia {
                        match rt {
                            universal_ops::RuntimeTarget::Bogdy if st.bogdy_nvprofile_ok.is_none() => {
                                st.uni_paths.bogdy.clone().map(|d| (rt, d))
                            }
                            universal_ops::RuntimeTarget::Lmb if st.lmb_nvprofile_ok.is_none() => {
                                st.uni_paths.lmb.clone().map(|d| (rt, d))
                            }
                            _ => None,
                        }
                    } else {
                        None
                    };
                    (auto_check, nv_probe)
                })
                .unwrap_or((false, None));
                if let Some((prt, pdir)) = follow_up.1 {
                    spawn_async_nvprofile_probe(hwnd, prt, pdir);
                }
                if follow_up.0 {
                    trigger_port_upstream_checks(hwnd, Some(rt));
                } else {
                    request_repaint(hwnd);
                }
            }
            HitId::UniPreset(preset) => {
                with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    st.apply_top5_preset(preset);
                    let synced = sync_active_universal_port_files(&mut st, preset);
                    let banner = match synced {
                        Some(msg) => format!("✓ {msg}"),
                        None => format!("✓ Preset: {} ({})", preset.name(), preset.subtitle()),
                    };
                    st.status_banner = Some((banner, true, Instant::now() + Duration::from_secs(5)));
                });
                request_repaint(hwnd);
            }
            HitId::UniUndoPreset => {
                with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    let rt = st.uni_runtime;
                    let Some(dir) = st.uni_paths.get(rt).map(PathBuf::from) else {
                        st.push_log(
                            LogSeverity::Warn,
                            "Select a valid game folder first to undo the last settings.ini preset.",
                        );
                        return;
                    };
                    match universal_ops::undo_gh_settings_preset(rt, &dir) {
                        Ok(msg) => {
                            st.uni_can_undo_preset = universal_ops::can_undo_gh_preset(rt, &dir);
                            st.push_log(LogSeverity::Success, msg);
                            st.status_banner = Some((
                                "↺ Restored previous settings.ini!".into(),
                                true,
                                Instant::now() + Duration::from_secs(5),
                            ));
                        }
                        Err(e) => {
                            st.push_log(LogSeverity::Warn, format!("Undo Preset: {e}"));
                            st.status_banner = Some((
                                format!("⚠ Undo Preset: {e}"),
                                false,
                                Instant::now() + Duration::from_secs(6),
                            ));
                        }
                    }
                });
                request_repaint(hwnd);
            }
            HitId::UniToggleGhViseGuard => {
                with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    let Some(dir) = st.uni_paths.larp.clone() else {
                        st.push_log(
                            LogSeverity::Warn,
                            "Select a valid Larp / Golden Hour folder first to toggle VISE 0.9.8 Trainer.",
                        );
                        return;
                    };
                    let target_enabled = !st.gh_vise_enabled;
                    match universal_ops::set_gh_vise_trainer_enabled(&dir, target_enabled) {
                        Ok(msg) => {
                            st.sync_universal_runtime_status();
                            st.push_log(LogSeverity::Success, msg.clone());
                            st.status_banner = Some((
                                format!("✓ {msg}"),
                                true,
                                Instant::now() + Duration::from_secs(6),
                            ));
                        }
                        Err(e) => {
                            st.push_log(LogSeverity::Warn, format!("VISE Guard: {e}"));
                            st.status_banner = Some((
                                format!("⚠ VISE Guard: {e}"),
                                false,
                                Instant::now() + Duration::from_secs(6),
                            ));
                        }
                    }
                });
                request_repaint(hwnd);
            }
            HitId::UniGfxSub(sub) => {
                with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    st.uni_gfx_sub = sub;
                    st.uni_scroll_y = 0;
                });
                request_repaint(hwnd);
            }
            HitId::UniTuneSub(sub) => {
                with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    st.uni_tune_sub = sub;
                    st.uni_scroll_y = 0;
                });
                request_repaint(hwnd);
            }
            HitId::UniSettingRow(id) => {
                with_app(|ctx| {
                    ctx.ui.borrow_mut().uni_hovered_setting = id;
                });
                request_repaint(hwnd);
            }
            HitId::UniToggleBuildDlss5 => {
                with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    let rt = st.uni_runtime;
                    let hw = st.hw.clone();
                    let dlss_st = universal_ops::build_dlss5_status(
                        rt,
                        &st.uni_cfg,
                        &hw,
                        st.bogdy_amd_only_engine,
                    );
                    match dlss_st {
                        universal_ops::BuildDlss5Status::NonNvidiaGpu => {
                            st.push_log(
                                LogSeverity::Info,
                                "DLSS 5 is NVIDIA RTX only — AMD/Intel uses FSR 4 / XeSS.",
                            );
                        }
                        universal_ops::BuildDlss5Status::UnsupportedBuild => {
                            let msg = format!(
                                "DLSS 5 neural_rendering is not used on {} (uses native Streamline DLSS or F4-only mode).",
                                rt.short_label()
                            );
                            st.push_log(LogSeverity::Info, msg.clone());
                            st.status_banner = Some((msg, true, Instant::now() + Duration::from_secs(5)));
                        }
                        universal_ops::BuildDlss5Status::Enabled => {
                            st.uni_cfg.dlss5_enabled = false;
                            st.uni_cfg.dlss5_fg_mult = 0;
                            st.uni_cfg.dlss5_neural_opt_out = true;
                            let preset = st.uni_preset;
                            let _ = sync_active_universal_port_files(&mut st, preset);
                            let msg = format!(
                                "✓ DLSS 5 turned OFF for {} ({} preset kept active!).",
                                rt.short_label(),
                                preset.name()
                            );
                            st.push_log(LogSeverity::Success, msg.clone());
                            st.status_banner = Some((msg, true, Instant::now() + Duration::from_secs(5)));
                        }
                        universal_ops::BuildDlss5Status::Disabled => {
                            st.uni_cfg.dlss5_enabled = true;
                            st.uni_cfg.dlss5_neural_opt_out = false;
                            let preset = st.uni_preset;
                            let _ = sync_active_universal_port_files(&mut st, preset);
                            let msg = format!(
                                "✓ DLSS 5 turned ON for {} ({} preset).",
                                rt.short_label(),
                                preset.name()
                            );
                            st.push_log(LogSeverity::Success, msg.clone());
                            st.status_banner = Some((msg, true, Instant::now() + Duration::from_secs(5)));
                        }
                    }
                });
                request_repaint(hwnd);
            }
            HitId::BtnCnfOpenData => {
                with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    if let Some(d) = ops::cnf_local_appdata_dir() {
                        let _ = std::fs::create_dir_all(&d);
                        let _ = ops::open_folder_in_explorer(&d);
                        st.push_log(LogSeverity::Info, format!("Opened CNF data folder: {}", d.display()));
                    } else {
                        st.push_log(LogSeverity::Warn, "Could not resolve %LOCALAPPDATA%\\cnf.");
                    }
                });
                request_repaint(hwnd);
            }
            HitId::BtnCnfAutoLinkGame => {
                with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    let Some(cnf_dir) = st.uni_paths.cnf.clone() else {
                        st.push_log(LogSeverity::Warn, "Select a CNF v2 folder first.");
                        return;
                    };
                    let fallbacks: Vec<PathBuf> = [
                        st.uni_paths.larp.clone(),
                        st.uni_paths.vodka.clone(),
                        st.uni_paths.tequila.clone(),
                        st.uni_paths.lmb.clone(),
                    ]
                    .into_iter()
                    .flatten()
                    .collect();
                    match ops::ensure_cnf_game_txt(&cnf_dir, &fallbacks) {
                        Ok(Some(exe)) => {
                            let msg = format!("✓ Linked CNF game.txt -> {}", exe.display());
                            st.push_log(LogSeverity::Success, msg.clone());
                            st.status_banner = Some((msg, true, Instant::now() + Duration::from_secs(6)));
                        }
                        Ok(None) => {
                            st.push_log(LogSeverity::Warn, "Could not find game_scarlett_master.exe automatically — run configure.cmd once.");
                        }
                        Err(e) => {
                            st.push_log(LogSeverity::Error, format!("CNF game.txt link failed: {e}"));
                        }
                    }
                });
                request_repaint(hwnd);
            }
            HitId::UniSettingPrev(id) | HitId::UniSettingNext(id) | HitId::UniSettingToggle(id) => {
                let delta = match hit {
                    HitId::UniSettingPrev(_) => -1,
                    _ => 1,
                };
                with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    let hw = st.hw.clone();
                    let mut cp = st.close_on_play;
                    universal_ops::step_setting(id, delta, &mut st.uni_cfg, &hw, &mut cp);
                    st.close_on_play = cp;
                    st.uni_hovered_setting = id;
                    if id == universal_ops::SettingId::Dlss5Neural {
                        let preset = st.uni_preset;
                        let _ = sync_active_universal_port_files(&mut st, preset);
                    } else {
                        st.uni_preset = universal_ops::Top5Preset::Custom;
                    }
                    st.uni_stock_zero_intervention = false;
                    if st.selected_preset == ops::PresetChoice::StockClean {
                        st.selected_preset = ops::PresetChoice::KeepCurrent;
                    }
                    st.mod_menu_only = st.uni_cfg.mod_menu_only;
                    st.auto_check_updates = st.uni_cfg.auto_check_updates;
                    st.auto_install_updates = st.uni_cfg.auto_install_updates;
                    st.bogdy_streamline_shield = st.uni_cfg.bogdy_streamline_shield;
                    let dir = st.uni_paths.get(st.uni_runtime);
                    let _ = universal_ops::save_universal_config(st.uni_runtime, dir, &st.uni_cfg);
                });
                request_repaint(hwnd);
            }
            HitId::UniResetInspected => {
                with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    let id = st.uni_hovered_setting;
                    let defaults = st.uni_defaults.clone();
                    let mut cp = st.close_on_play;
                    universal_ops::reset_single_setting(id, &mut st.uni_cfg, &defaults, &mut cp);
                    st.close_on_play = cp;
                    let dir = st.uni_paths.get(st.uni_runtime);
                    let _ = universal_ops::save_universal_config(st.uni_runtime, dir, &st.uni_cfg);
                    st.push_log(
                        LogSeverity::Info,
                        format!("Reset '{}' to Auto-Tune default", universal_ops::setting_spec(id).label),
                    );
                });
                request_repaint(hwnd);
            }
            HitId::UniToggleChangedOnly => {
                with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    st.uni_show_changed = !st.uni_show_changed;
                    st.uni_scroll_y = 0;
                });
                request_repaint(hwnd);
            }
            HitId::UniResetSection => {
                with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    st.uni_cfg = st.uni_defaults.clone();
                    st.uni_preset = universal_ops::Top5Preset::Balanced;
                    st.uni_stock_zero_intervention = false;
                    st.selected_preset = ops::PresetChoice::SmartBalanced;
                    st.uni_show_changed = false;
                    let dir = st.uni_paths.get(st.uni_runtime);
                    let _ = universal_ops::save_universal_config(st.uni_runtime, dir, &st.uni_cfg);
                    st.push_log(LogSeverity::Info, "Reset all graphics & tuning overrides to Balanced defaults.");
                });
                request_repaint(hwnd);
            }
            HitId::UniResetStockZeroIntervention => {
                with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    let rt = st.uni_runtime;
                    let dir = st.uni_paths.get(rt).map(PathBuf::from);
                    let hw = st.hw.clone();
                    let res = universal_ops::reset_to_stock_zero_intervention(
                        rt,
                        dir.as_deref(),
                        &mut st.uni_cfg,
                        &hw,
                    );
                    match res {
                        Ok(lines) => {
                            st.uni_stock_zero_intervention = true;
                            st.uni_preset = universal_ops::Top5Preset::Custom;
                            st.selected_preset = ops::PresetChoice::StockClean;
                            st.uni_show_changed = false;
                            st.mod_menu_only = st.uni_cfg.mod_menu_only;
                            st.bogdy_streamline_shield = st.uni_cfg.bogdy_streamline_shield;
                            st.sync_universal_runtime_status();
                            for l in lines {
                                let sev = if l.starts_with("WARN:") {
                                    LogSeverity::Warn
                                } else {
                                    LogSeverity::Success
                                };
                                st.push_log(sev, l);
                            }
                            st.status_banner = Some((
                                "↺ Reset to Stock (0 M0 Gfx) — game files restored & zero M0 graphics overrides!".into(),
                                true,
                                Instant::now() + Duration::from_secs(7),
                            ));
                        }
                        Err(e) => {
                            st.push_log(
                                LogSeverity::Error,
                                format!("Reset to Stock failed: {e}"),
                            );
                            st.status_banner = Some((
                                format!("⚠ Reset to Stock failed: {e}"),
                                false,
                                Instant::now() + Duration::from_secs(7),
                            ));
                        }
                    }
                });
                request_repaint(hwnd);
            }
            HitId::UniSearchClear => {
                with_app(|ctx| {
                    ctx.updating_path.set(true);
                    set_window_text(ctx.hwnd_edit_path, "");
                    ctx.updating_path.set(false);
                    let mut st = ctx.ui.borrow_mut();
                    st.uni_search.clear();
                    st.uni_show_changed = false;
                    st.uni_gfx_sub = universal_ops::GraphicsSubTab::All;
                    st.uni_tune_sub = universal_ops::TuningSubTab::All;
                    st.uni_scroll_y = 0;
                });
                request_repaint(hwnd);
            }
            HitId::UniProfileCycle => {
                with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    st.uni_profile_idx = (st.uni_profile_idx + 1) % 3;
                    let preset = match st.uni_profile_idx {
                        1 => universal_ops::Top5Preset::MaxFps,
                        2 => universal_ops::Top5Preset::TopNotchVisuals,
                        _ => universal_ops::Top5Preset::Balanced,
                    };
                    st.apply_top5_preset(preset);
                    let synced = sync_active_universal_port_files(&mut st, preset);
                    let banner = match synced {
                        Some(msg) => format!("✓ {msg}"),
                        None => format!("✓ Preset: {} ({})", preset.name(), preset.subtitle()),
                    };
                    st.status_banner = Some((banner, true, Instant::now() + Duration::from_secs(5)));
                });
                request_repaint(hwnd);
            }
            HitId::UniLangCycle => {
                let next_hit = with_app(|ctx| {
                    match ctx.ui.borrow().language {
                        m0_mod_menu::config::Language::English => HitId::LangTurkish,
                        m0_mod_menu::config::Language::Turkish => HitId::LangChinese,
                        m0_mod_menu::config::Language::Chinese => HitId::LangEnglish,
                    }
                })
                .unwrap_or(HitId::LangEnglish);
                handle_click(hwnd, next_hit);
            }
            HitId::UniDockTarget(idx) => {
                with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    st.uni_dock_target = idx.min(2);
                    match st.uni_dock_target {
                        0 => {
                            st.uni_cfg.ps5_pro_quality = false;
                            st.uni_cfg.f10_picture_target = if st.hw.display_res_tier() >= 1440 {
                                m0_mod_menu::config::F10PictureTarget::SeriesS1440Quality2xFg
                            } else {
                                m0_mod_menu::config::F10PictureTarget::SeriesS1080Quality2xFg
                            };
                        }
                        2 => {
                            st.uni_cfg.ps5_pro_quality = true;
                        }
                        _ => {
                            st.uni_cfg.ps5_pro_quality = false;
                            st.uni_cfg.f10_picture_target = if st.hw.display_res_tier() >= 2160 {
                                m0_mod_menu::config::F10PictureTarget::SeriesX4kQuality3xFg
                            } else {
                                m0_mod_menu::config::F10PictureTarget::SeriesX1440Quality2xFg
                            };
                        }
                    }
                    let dir = st.uni_paths.get(st.uni_runtime);
                    let _ = universal_ops::save_universal_config(st.uni_runtime, dir, &st.uni_cfg);
                });
                request_repaint(hwnd);
            }
            HitId::UniPlaySplit => {
                with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    st.uni_launch_popover = !st.uni_launch_popover;
                });
                request_repaint(hwnd);
            }
            HitId::UniPlayMain => {
                let now = Instant::now();
                let (rt, dir_opt, dock_target, close_on_play, debounce_block) = with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    st.uni_launch_popover = false;
                    let debounce_err = if st.uni_runtime == universal_ops::RuntimeTarget::TrainerOnly {
                        None
                    } else {
                        check_launch_single_flight(st.last_game_launch_at, now).err()
                    };
                    let dir = st.uni_paths.get(st.uni_runtime).map(PathBuf::from);
                    (
                        st.uni_runtime,
                        dir,
                        st.uni_dock_target,
                        st.close_on_play,
                        debounce_err,
                    )
                })
                .unwrap_or((universal_ops::RuntimeTarget::Larp, None, 1, false, None));

                if rt == universal_ops::RuntimeTarget::TrainerOnly {
                    handle_click(hwnd, HitId::BtnInjectNow);
                    return;
                }
                if let Some(rem_ms) = debounce_block {
                    with_app(|ctx| {
                        let mut st = ctx.ui.borrow_mut();
                        let msg = format!(
                            "Launch already in progress — wait {:.1}s before clicking Play again.",
                            (rem_ms as f32 / 1000.0).max(0.5)
                        );
                        st.push_log(LogSeverity::Warn, msg.clone());
                        st.status_banner = Some((
                            format!("⏳ {msg}"),
                            false,
                            Instant::now() + Duration::from_secs(4),
                        ));
                    });
                    request_repaint(hwnd);
                    return;
                }
                if is_any_game_port_running() {
                    with_app(|ctx| {
                        let mut st = ctx.ui.borrow_mut();
                        let msg = "A GTA VI game instance is already running! Close the active Americas window before launching again.";
                        st.push_log(LogSeverity::Warn, msg);
                        st.status_banner = Some((
                            format!("⚠ {msg}"),
                            false,
                            Instant::now() + Duration::from_secs(6),
                        ));
                    });
                    request_repaint(hwnd);
                    return;
                }
                let Some(dir) = dir_opt else {
                    let repo = universal_ops::port_upstream_repo(rt);
                    if repo.host_kind != universal_ops::RepoHostKind::None {
                        with_app(|ctx| {
                            let mut st = ctx.ui.borrow_mut();
                            st.uni_auto_install_after_port_download = Some(rt);
                            st.uni_tab = UniversalTab::Home;
                            st.push_log(
                                LogSeverity::Info,
                                format!(
                                    "{} is not installed yet — downloading latest release and auto-installing M0...",
                                    rt.short_label()
                                ),
                            );
                            st.status_banner = Some((
                                format!("⬇ Downloading {} & auto-installing M0...", rt.short_label()),
                                true,
                                Instant::now() + Duration::from_secs(8),
                            ));
                        });
                        start_port_upstream_update_download(hwnd, Some(rt));
                    } else {
                        handle_click(hwnd, HitId::UniBrowseRuntime(rt));
                    }
                    return;
                };
                // Auto-install or refresh M0 Mod Menu before launching (after running/debounce
                // checks so we never overwrite a running game's DLL!), then sync config files.
                let auto_install_res = with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    let installed_now = ensure_active_port_m0_installed_for_play(&mut st, rt, &dir)?;
                    // Pass Custom/KeepCurrent on Play so the user's exact st.uni_cfg (including
                    // UniDockTarget Series S/X/PS5 Pro & manual tweaks) is synced without
                    // overwriting it with a preset template. When StockClean is active, sync only
                    // persists M0Config.ini and performs ZERO game/INI/env writes.
                    let _ = sync_active_universal_port_files(&mut st, universal_ops::Top5Preset::Custom);
                    match crate::save_manager::sync_before_play(rt, &st.uni_paths, &st.save_prefs) {
                        Ok(lines) => {
                            for l in lines {
                                st.push_log(LogSeverity::Success, format!("[Save Sync] {l}"));
                            }
                        }
                        Err(e) => {
                            st.push_log(LogSeverity::Warn, format!("[Save Sync] {e}"));
                        }
                    }
                    st.last_game_launch_at = Some(now);
                    Ok::<bool, String>(installed_now)
                });
                let auto_installed = match auto_install_res {
                    Some(Ok(did_install)) => did_install,
                    Some(Err(e)) => {
                        with_app(|ctx| {
                            let mut st = ctx.ui.borrow_mut();
                            st.push_log(
                                LogSeverity::Error,
                                format!("Auto-install failed ({}): {e}", rt.short_label()),
                            );
                            st.status_banner = Some((
                                format!("✗ Auto-install failed ({}): {e}", rt.short_label()),
                                false,
                                Instant::now() + Duration::from_secs(8),
                            ));
                        });
                        request_repaint(hwnd);
                        return;
                    }
                    None => return,
                };
                let series_s = dock_target == 0;
                let res = match rt {
                    universal_ops::RuntimeTarget::Larp => ops::launch_larp_game(&dir, series_s),
                    universal_ops::RuntimeTarget::Vodka => {
                        ops::launch_vodka_game(&dir, Some(series_s))
                    }
                    universal_ops::RuntimeTarget::Bogdy => {
                        ops::launch_bogdy_game(&dir, false, series_s)
                    }
                    universal_ops::RuntimeTarget::Lmb => ops::launch_lmb_game(&dir, true),
                    universal_ops::RuntimeTarget::Tequila => ops::launch_tequila_game(&dir, series_s),
                    universal_ops::RuntimeTarget::Suspect => ops::launch_suspect_game(&dir, series_s),
                    universal_ops::RuntimeTarget::Mandy => ops::launch_mandy_game(&dir, series_s),
                    universal_ops::RuntimeTarget::Leila => ops::launch_leila_game(&dir, series_s),
                    universal_ops::RuntimeTarget::Cnf => ops::launch_cnf_game(&dir, false),
                    universal_ops::RuntimeTarget::TrainerOnly => Ok("Injected".into()),
                };
                match res {
                    Ok(msg) => {
                        with_app(|ctx| {
                            let mut st = ctx.ui.borrow_mut();
                            st.push_log(LogSeverity::Success, msg.clone());
                            let banner = if auto_installed {
                                format!("▶ Auto-installed M0 & {msg}")
                            } else {
                                format!("▶ {msg}")
                            };
                            st.status_banner = Some((
                                banner,
                                true,
                                Instant::now() + Duration::from_secs(6),
                            ));
                        });
                        if close_on_play {
                            unsafe {
                                let _ = SetTimer(Some(hwnd), CLOSE_ON_PLAY_TIMER_ID, 2000, None);
                            }
                        }
                    }
                    Err(e) => {
                        with_app(|ctx| {
                            let mut st = ctx.ui.borrow_mut();
                            st.last_game_launch_at = None;
                            st.push_log(LogSeverity::Error, format!("Launch failed: {e}"));
                            st.status_banner = Some((
                                format!("⚠ {e}"),
                                false,
                                Instant::now() + Duration::from_secs(8),
                            ));
                        });
                    }
                }
                request_repaint(hwnd);
            }
            HitId::UniQuickLaunch(mode) => {
                with_app(|ctx| {
                    ctx.ui.borrow_mut().uni_launch_popover = false;
                });
                match mode {
                    0 | 1 => {
                        let target = map_quick_launch_dock_target(mode);
                        with_app(|ctx| {
                            ctx.ui.borrow_mut().uni_dock_target = target;
                        });
                        handle_click(hwnd, HitId::UniPlayMain);
                    }
                    2 => {
                        let now = Instant::now();
                        let (dir, debounce_block) = with_app(|ctx| {
                            let st = ctx.ui.borrow();
                            (
                                st.uni_paths.vodka.clone(),
                                check_launch_single_flight(st.last_game_launch_at, now).err(),
                            )
                        })
                        .unwrap_or((None, None));
                        if debounce_block.is_some() || is_any_game_port_running() {
                            with_app(|ctx| {
                                ctx.ui.borrow_mut().push_log(
                                    LogSeverity::Warn,
                                    "A GTA VI game instance or launch is already active — close it before launching VODKA.",
                                );
                            });
                            request_repaint(hwnd);
                            return;
                        }
                        if let Some(d) = dir {
                            let prep = with_app(|ctx| {
                                let mut st = ctx.ui.borrow_mut();
                                ensure_active_port_m0_installed_for_play(
                                    &mut st,
                                    universal_ops::RuntimeTarget::Vodka,
                                    &d,
                                )?;
                                st.last_game_launch_at = Some(now);
                                Ok::<(), String>(())
                            });
                            if let Some(Err(e)) = prep {
                                with_app(|ctx| {
                                    let mut st = ctx.ui.borrow_mut();
                                    st.push_log(
                                        LogSeverity::Error,
                                        format!("Auto-install failed (VODKA): {e}"),
                                    );
                                    st.status_banner = Some((
                                        format!("✗ Auto-install failed (VODKA): {e}"),
                                        false,
                                        Instant::now() + Duration::from_secs(8),
                                    ));
                                });
                                request_repaint(hwnd);
                                return;
                            }
                            let res = ops::launch_vodka_game(&d, None);
                            with_app(|ctx| {
                                let mut st = ctx.ui.borrow_mut();
                                match res {
                                    Ok(m) => st.push_log(LogSeverity::Success, m),
                                    Err(e) => {
                                        st.last_game_launch_at = None;
                                        st.push_log(LogSeverity::Error, e);
                                    }
                                }
                            });
                        } else {
                            with_app(|ctx| {
                                let mut st = ctx.ui.borrow_mut();
                                st.uni_auto_install_after_port_download =
                                    Some(universal_ops::RuntimeTarget::Vodka);
                                st.push_log(
                                    LogSeverity::Info,
                                    "VODKA is not installed yet — downloading latest release and auto-installing M0...",
                                );
                            });
                            start_port_upstream_update_download(
                                hwnd,
                                Some(universal_ops::RuntimeTarget::Vodka),
                            );
                            return;
                        }
                        request_repaint(hwnd);
                    }
                    3 => handle_click(hwnd, HitId::BtnInjectNow),
                    _ => handle_click(hwnd, HitId::BtnSafeLaunch),
                }
            }
            HitId::UniBrowseRuntime(rt) => {
                let title = format!("Select {} GTA VI Folder", rt.full_label(false));
                if let Some(chosen) = pick_folder_dialog(hwnd, &title) {
                    let norm = match rt {
                        universal_ops::RuntimeTarget::Larp => ops::normalize_larp_dir(&chosen),
                        universal_ops::RuntimeTarget::Vodka => ops::normalize_vodka_dir(&chosen),
                        universal_ops::RuntimeTarget::Bogdy => ops::normalize_bogdy_dir(&chosen),
                        universal_ops::RuntimeTarget::Lmb => ops::normalize_lmb_dir(&chosen),
                        universal_ops::RuntimeTarget::Tequila => ops::normalize_tequila_dir(&chosen),
                        universal_ops::RuntimeTarget::Suspect => ops::normalize_suspect_dir(&chosen),
                        universal_ops::RuntimeTarget::Mandy => ops::normalize_mandy_dir(&chosen),
                        universal_ops::RuntimeTarget::Leila => ops::normalize_leila_dir(&chosen),
                        universal_ops::RuntimeTarget::Cnf => ops::normalize_cnf_dir(&chosen),
                        universal_ops::RuntimeTarget::TrainerOnly => Some(chosen.clone()),
                    };
                    with_app(|ctx| {
                        let mut st = ctx.ui.borrow_mut();
                        match norm {
                            Some(valid) => {
                                st.uni_paths.set(rt, Some(valid.clone()));
                                st.switch_universal_runtime(rt);
                                st.push_log(
                                    LogSeverity::Success,
                                    format!("Verified {} folder: {}", rt.short_label(), valid.display()),
                                );
                            }
                            None => {
                                let hint = expected_port_files_hint(rt);
                                let msg = format!(
                                    "Not a valid {} folder ({}) — expected {}.",
                                    rt.short_label(),
                                    chosen.display(),
                                    hint
                                );
                                st.push_log(LogSeverity::Warn, msg.clone());
                                st.status_banner = Some((
                                    format!("⚠ {msg}"),
                                    false,
                                    Instant::now() + Duration::from_secs(7),
                                ));
                            }
                        }
                    });
                    request_repaint(hwnd);
                }
            }
            HitId::UniInstallRuntime(rt) => {
                if rt == universal_ops::RuntimeTarget::TrainerOnly {
                    with_app(|ctx| {
                        let mut st = ctx.ui.borrow_mut();
                        st.switch_universal_runtime(rt);
                        st.refresh_standalone_procs();
                        st.push_log(
                            LogSeverity::Info,
                            "Trainer-Only is a live injector (no game-folder install needed) — injecting into running GTA VI process...",
                        );
                    });
                    handle_click(hwnd, HitId::BtnInjectNow);
                    return;
                }

                let existing_dir = with_app(|ctx| {
                    ctx.ui.borrow().uni_paths.get(rt).map(PathBuf::from)
                })
                .flatten();

                let normalize_rt = |p: &Path| match rt {
                    universal_ops::RuntimeTarget::Larp => ops::normalize_larp_dir(p),
                    universal_ops::RuntimeTarget::Vodka => ops::normalize_vodka_dir(p),
                    universal_ops::RuntimeTarget::Bogdy => ops::normalize_bogdy_dir(p),
                    universal_ops::RuntimeTarget::Lmb => ops::normalize_lmb_dir(p),
                    universal_ops::RuntimeTarget::Tequila => ops::normalize_tequila_dir(p),
                    universal_ops::RuntimeTarget::Suspect => ops::normalize_suspect_dir(p),
                    universal_ops::RuntimeTarget::Mandy => ops::normalize_mandy_dir(p),
                    universal_ops::RuntimeTarget::Leila => ops::normalize_leila_dir(p),
                    universal_ops::RuntimeTarget::Cnf => ops::normalize_cnf_dir(p),
                    universal_ops::RuntimeTarget::TrainerOnly => Some(p.to_path_buf()),
                };

                let dir = match existing_dir {
                    Some(d) => match normalize_rt(&d) {
                        Some(valid) => valid,
                        None => {
                            with_app(|ctx| {
                                let mut st = ctx.ui.borrow_mut();
                                let hint = expected_port_files_hint(rt);
                                let msg = format!(
                                    "Saved {} folder is invalid ({}) — expected {}. Please click Browse to re-select.",
                                    rt.short_label(),
                                    d.display(),
                                    hint
                                );
                                st.push_log(LogSeverity::Warn, msg.clone());
                                st.status_banner = Some((
                                    format!("⚠ {msg}"),
                                    false,
                                    Instant::now() + Duration::from_secs(7),
                                ));
                            });
                            request_repaint(hwnd);
                            return;
                        }
                    },
                    None => {
                        let title = format!("Select {} GTA VI Folder to Install M0", rt.full_label(false));
                        let Some(chosen) = pick_folder_dialog(hwnd, &title) else {
                            return;
                        };
                        let Some(valid) = normalize_rt(&chosen) else {
                            with_app(|ctx| {
                                let mut st = ctx.ui.borrow_mut();
                                let hint = expected_port_files_hint(rt);
                                let msg = format!(
                                    "Not a valid {} folder ({}) — expected {}.",
                                    rt.short_label(),
                                    chosen.display(),
                                    hint
                                );
                                st.push_log(LogSeverity::Warn, msg.clone());
                                st.status_banner = Some((
                                    format!("⚠ {msg}"),
                                    false,
                                    Instant::now() + Duration::from_secs(7),
                                ));
                            });
                            request_repaint(hwnd);
                            return;
                        };
                        with_app(|ctx| {
                            let mut st = ctx.ui.borrow_mut();
                            st.uni_paths.set(rt, Some(valid.clone()));
                            st.switch_universal_runtime(rt);
                            st.push_log(
                                LogSeverity::Info,
                                format!("Selected {} folder: {}", rt.short_label(), valid.display()),
                            );
                        });
                        valid
                    }
                };

                let Some((hw, mut hk, preset)) = with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    if st.uni_install_busy {
                        st.status_banner = Some((
                            "⏳ Another install/fix operation is still finishing...".into(),
                            true,
                            Instant::now() + Duration::from_secs(4),
                        ));
                        return None;
                    }
                    if st.uni_runtime != rt {
                        st.switch_universal_runtime(rt);
                    }
                    st.uni_install_busy = true;
                    st.status_banner = Some((
                        format!("⏳ Installing M0 into {}...", rt.short_label()),
                        true,
                        Instant::now() + Duration::from_secs(30),
                    ));
                    Some((st.hw.clone(), st.current_hotkeys(), st.selected_preset))
                }).flatten() else {
                    request_repaint(hwnd);
                    return;
                };
                if rt != universal_ops::RuntimeTarget::Lmb {
                    hk.mod_menu_only = false;
                }
                request_repaint(hwnd);

                let hwnd_raw = hwnd.0 as isize;
                std::thread::spawn(move || {
                    let res = match rt {
                        universal_ops::RuntimeTarget::Larp => ops::install_m0(&dir, &hw, hk),
                        universal_ops::RuntimeTarget::Vodka => ops::install_m0_vodka(&dir, &hw, hk),
                        universal_ops::RuntimeTarget::Bogdy => ops::install_m0_bogdy(&dir, &hw, hk),
                        universal_ops::RuntimeTarget::Lmb => ops::install_m0_lmb(&dir, &hw, hk, preset),
                        universal_ops::RuntimeTarget::Tequila => ops::install_m0_tequila(&dir, &hw, hk),
                        universal_ops::RuntimeTarget::Suspect => ops::install_m0_suspect(&dir, &hw, hk),
                        universal_ops::RuntimeTarget::Mandy => ops::install_m0_mandy(&dir, &hw, hk),
                        universal_ops::RuntimeTarget::Leila => ops::install_m0_leila(&dir, &hw, hk),
                        universal_ops::RuntimeTarget::Cnf => ops::install_m0_cnf(&dir, &hw, hk),
                        universal_ops::RuntimeTarget::TrainerOnly => unreachable!(),
                    };
                    let outcome = match res {
                        Ok(lines) => {
                            let mut warn_msg: Option<String> = None;
                            let mut out_logs = Vec::with_capacity(lines.len());
                            for l in lines {
                                if l.starts_with("WARN:") {
                                    warn_msg = Some(l.clone());
                                    out_logs.push((LogSeverity::Warn, l));
                                } else {
                                    out_logs.push((LogSeverity::Success, l));
                                }
                            }
                            let banner = match warn_msg {
                                Some(w) => format!("✓ Installed into {} — {w}", rt.short_label()),
                                None => format!("✓ Installed M0 Universal into {}!", rt.short_label()),
                            };
                            BgInstallOutcome {
                                logs: out_logs,
                                banner,
                                banner_ok: true,
                                perm_err_reason: None,
                                bogdy_nvprofile_dir: None,
                                trigger_gpu_dl: false,
                            }
                        }
                        Err(e) => BgInstallOutcome {
                            logs: vec![(
                                LogSeverity::Error,
                                format!("Install failed ({}): {e}", rt.short_label()),
                            )],
                            banner: format!("✗ Install failed ({}): {e}", rt.short_label()),
                            banner_ok: false,
                            perm_err_reason: None,
                            bogdy_nvprofile_dir: None,
                            trigger_gpu_dl: false,
                        },
                    };
                    if let Ok(mut g) = bg_install_result_lock().lock() {
                        *g = Some(outcome);
                    }
                    unsafe {
                        let _ = PostMessageW(
                            Some(HWND(hwnd_raw as *mut c_void)),
                            WM_APP_BG_INSTALL_DONE,
                            WPARAM(0),
                            LPARAM(0),
                        );
                    }
                });
            }
            HitId::UniUninstallRuntime(rt) => {
                if rt == universal_ops::RuntimeTarget::TrainerOnly {
                    with_app(|ctx| {
                        let mut st = ctx.ui.borrow_mut();
                        st.push_log(
                            LogSeverity::Info,
                            "Trainer-Only is a live injector with no installed game files — use 'Uninstall Complete Launcher' to remove the launcher EXE.",
                        );
                        st.status_banner = Some((
                            "Trainer-Only has no game files to uninstall.".into(),
                            true,
                            Instant::now() + Duration::from_secs(5),
                        ));
                    });
                    request_repaint(hwnd);
                    return;
                }
                with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    if st.uni_paths.get(rt).is_none() {
                        let msg = format!(
                            "Select a valid {} folder first before uninstalling.",
                            rt.short_label()
                        );
                        st.push_log(LogSeverity::Error, msg.clone());
                        st.status_banner = Some((
                            format!("✗ {msg}"),
                            false,
                            Instant::now() + Duration::from_secs(6),
                        ));
                        return;
                    }
                    st.switch_universal_runtime(rt);
                    st.confirm_uninstall_launcher_open = false;
                    st.confirm_uninstall_open = true;
                });
                request_repaint(hwnd);
            }
            HitId::UniUninstallCompleteLauncher => {
                with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    st.confirm_uninstall_open = false;
                    st.confirm_uninstall_launcher_open = true;
                });
                request_repaint(hwnd);
            }
            HitId::UniOneClickFixAll => {
                let snap = with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    if st.uni_install_busy {
                        st.status_banner = Some((
                            "⏳ 1-Click Fix & Install All is already running...".into(),
                            true,
                            Instant::now() + Duration::from_secs(4),
                        ));
                        return None;
                    }
                    st.uni_install_busy = true;
                    st.capturing_slot = 0;
                    st.status_banner = Some((
                        "⏳ Running 1-Click Fix & Install All Runtimes...".into(),
                        true,
                        Instant::now() + Duration::from_secs(60),
                    ));
                    let admin_reason = universal_ops::admin_requirement_reason(
                        &st.uni_paths,
                        &st.hw,
                        st.uni_runtime,
                    );
                    if let Some(ref reason) = admin_reason
                        && !st.is_elevated
                    {
                        st.admin_banner_reason = Some(reason.clone());
                        st.push_log(
                            LogSeverity::Warn,
                            format!("Administrator rights recommended: {reason}"),
                        );
                    }
                    st.push_log(
                        LogSeverity::Info,
                        "Running 1-Click Fix & Install All Runtimes across detected builds...",
                    );
                    use universal_ops::RuntimeTarget;
                    let will_trigger_gpu_dl = !st.download.active
                        && st.uni_paths.get(st.uni_runtime).is_some()
                        && ((st.hw.is_nvidia
                            && matches!(st.uni_runtime, RuntimeTarget::Larp | RuntimeTarget::Vodka)
                            && !st.dlss5_ready)
                            || (st.hw.is_nvidia
                                && st.uni_runtime == RuntimeTarget::Bogdy
                                && !st.bogdy_amd_only_engine
                                && !st.dlss5_ready)
                            || (st.hw.is_amd
                                && st.uni_runtime != RuntimeTarget::TrainerOnly
                                && st.uni_runtime != RuntimeTarget::Lmb
                                && !st.fsr_latest_ready));
                    Some((
                        st.uni_paths.clone(),
                        st.hw.clone(),
                        st.current_hotkeys(),
                        st.selected_preset,
                        st.is_elevated,
                        admin_reason.is_some(),
                        will_trigger_gpu_dl,
                    ))
                }).flatten();
                let Some((
                    paths,
                    hw,
                    hk,
                    preset,
                    is_elevated,
                    admin_needed,
                    will_trigger_gpu_dl,
                )) = snap
                else {
                    request_repaint(hwnd);
                    return;
                };
                request_repaint(hwnd);

                let hwnd_raw = hwnd.0 as isize;
                std::thread::spawn(move || {
                let mut fixed_ports: Vec<&'static str> = Vec::new();
                let mut logs: Vec<(LogSeverity, String)> = Vec::new();
                let mut had_err = false;
                let mut perm_err_reason: Option<String> = None;
                let mut bogdy_nvprofile_dir: Option<PathBuf> = None;

                let is_perm_err = |err: &str| {
                    let low = err.to_ascii_lowercase();
                    low.contains("access is denied")
                        || low.contains("permission denied")
                        || low.contains("os error 5")
                        || low.contains("administrator")
                        || low.contains("read-only")
                };

                let mut full_port_hk = hk;
                full_port_hk.mod_menu_only = false;

                if let Some(ref dir) = paths.larp {
                    match ops::install_m0(dir, &hw, full_port_hk) {
                        Ok(lines) => {
                            fixed_ports.push("Larp");
                            for l in lines {
                                logs.push((LogSeverity::Success, format!("[Larp] {l}")));
                            }
                        }
                        Err(e) => {
                            had_err = true;
                            if !is_elevated && is_perm_err(&e) {
                                perm_err_reason = Some(format!(
                                    "Administrator rights required to write to protected Larp folder ({}).",
                                    dir.display()
                                ));
                            }
                            logs.push((LogSeverity::Error, format!("[Larp] Install failed: {e}")));
                        }
                    }
                }
                if let Some(ref dir) = paths.vodka {
                    match ops::install_m0_vodka(dir, &hw, full_port_hk) {
                        Ok(lines) => {
                            fixed_ports.push("Vodka");
                            for l in lines {
                                logs.push((LogSeverity::Success, format!("[Vodka] {l}")));
                            }
                        }
                        Err(e) => {
                            had_err = true;
                            if !is_elevated && is_perm_err(&e) {
                                perm_err_reason.get_or_insert_with(|| {
                                    format!(
                                        "Administrator rights required to write to protected VODKA folder ({}).",
                                        dir.display()
                                    )
                                });
                            }
                            logs.push((LogSeverity::Error, format!("[Vodka] Install failed: {e}")));
                        }
                    }
                }
                if let Some(ref dir) = paths.bogdy {
                    match ops::install_m0_bogdy(dir, &hw, full_port_hk) {
                        Ok(lines) => {
                            fixed_ports.push("Bogdy");
                            for l in lines {
                                let sev = if l.starts_with("WARN:") {
                                    LogSeverity::Warn
                                } else {
                                    LogSeverity::Success
                                };
                                logs.push((sev, format!("[Bogdy] {l}")));
                            }
                        }
                        Err(e) => {
                            had_err = true;
                            if !is_elevated && is_perm_err(&e) {
                                perm_err_reason.get_or_insert_with(|| {
                                    format!(
                                        "Administrator rights required to write to protected Bogdy folder ({}).",
                                        dir.display()
                                    )
                                });
                            }
                            logs.push((LogSeverity::Error, format!("[Bogdy] Install failed: {e}")));
                        }
                    }
                    if let Some(norm_bogdy) = ops::normalize_bogdy_dir(dir) {
                        if is_elevated && hw.is_nvidia && !ops::is_bogdy_v3_amd_only(&norm_bogdy) {
                            bogdy_nvprofile_dir = Some(norm_bogdy);
                        }
                    }
                }
                if let Some(ref dir) = paths.tequila {
                    match ops::install_m0_tequila(dir, &hw, full_port_hk) {
                        Ok(lines) => {
                            fixed_ports.push("Tequila");
                            for l in lines {
                                logs.push((LogSeverity::Success, format!("[Tequila] {l}")));
                            }
                        }
                        Err(e) => {
                            had_err = true;
                            logs.push((LogSeverity::Error, format!("[Tequila] Install failed: {e}")));
                        }
                    }
                }
                if let Some(ref dir) = paths.suspect {
                    match ops::install_m0_suspect(dir, &hw, full_port_hk) {
                        Ok(lines) => {
                            fixed_ports.push("Suspect");
                            for l in lines {
                                logs.push((LogSeverity::Success, format!("[Suspect] {l}")));
                            }
                        }
                        Err(e) => {
                            had_err = true;
                            logs.push((LogSeverity::Error, format!("[Suspect] Install failed: {e}")));
                        }
                    }
                }
                if let Some(ref dir) = paths.mandy {
                    match ops::install_m0_mandy(dir, &hw, full_port_hk) {
                        Ok(lines) => {
                            fixed_ports.push("Mandy");
                            for l in lines {
                                logs.push((LogSeverity::Success, format!("[Mandy] {l}")));
                            }
                        }
                        Err(e) => {
                            had_err = true;
                            logs.push((LogSeverity::Error, format!("[Mandy] Install failed: {e}")));
                        }
                    }
                }
                if let Some(ref dir) = paths.leila {
                    match ops::install_m0_leila(dir, &hw, full_port_hk) {
                        Ok(lines) => {
                            fixed_ports.push("Leila");
                            for l in lines {
                                logs.push((LogSeverity::Success, format!("[Leila] {l}")));
                            }
                        }
                        Err(e) => {
                            had_err = true;
                            logs.push((LogSeverity::Error, format!("[Leila] Install failed: {e}")));
                        }
                    }
                }
                if let Some(ref dir) = paths.cnf {
                    match ops::install_m0_cnf(dir, &hw, full_port_hk) {
                        Ok(lines) => {
                            fixed_ports.push("CNF");
                            for l in lines {
                                logs.push((LogSeverity::Success, format!("[CNF] {l}")));
                            }
                        }
                        Err(e) => {
                            had_err = true;
                            logs.push((LogSeverity::Error, format!("[CNF] Install failed: {e}")));
                        }
                    }
                }
                if let Some(ref dir) = paths.lmb {
                    match ops::install_m0_lmb(dir, &hw, hk, preset) {
                        Ok(lines) => {
                            fixed_ports.push("LMB");
                            for l in lines {
                                logs.push((LogSeverity::Success, format!("[LMB] {l}")));
                            }
                        }
                        Err(e) => {
                            had_err = true;
                            if !is_elevated && is_perm_err(&e) {
                                perm_err_reason.get_or_insert_with(|| {
                                    format!(
                                        "Administrator rights required to write to protected LMB folder ({}).",
                                        dir.display()
                                    )
                                });
                            }
                            logs.push((LogSeverity::Error, format!("[LMB] Install failed: {e}")));
                        }
                    }
                    if is_elevated && hw.is_nvidia {
                        if will_trigger_gpu_dl {
                            logs.push((
                                LogSeverity::Info,
                                "[LMB] Deferred NVIDIA Shader Heap fix until GPU runtime download finishes (avoids larp.exe lock).".into(),
                            ));
                        } else {
                            match ops::run_lmb_nv_profile_fix(dir, &hw) {
                                Ok(msg) => logs.push((LogSeverity::Success, format!("[LMB] {msg}"))),
                                Err(e) => logs.push((LogSeverity::Warn, format!("[LMB] nvprofile note: {e}"))),
                            }
                        }
                    }
                }

                let (banner, ok) = if fixed_ports.is_empty() && !had_err {
                    (
                        "⚠ No detected game folders yet — click Browse Folder on Home first."
                            .to_owned(),
                        false,
                    )
                } else if fixed_ports.is_empty() {
                    (
                        "✗ 1-Click Fix hit errors — click Restart as Admin (UAC) or check Log."
                            .to_owned(),
                        false,
                    )
                } else {
                    let list = fixed_ports.join(", ");
                    let suffix = if will_trigger_gpu_dl {
                        " + downloading GPU runtime..."
                    } else if admin_needed && !is_elevated {
                        " (click Restart as Admin for driver fix)"
                    } else {
                        ""
                    };
                    (format!("✓ 1-Click Fixed & Installed: {list}{suffix}"), !had_err)
                };
                if let Ok(mut g) = bg_install_result_lock().lock() {
                    *g = Some(BgInstallOutcome {
                        logs,
                        banner,
                        banner_ok: ok,
                        perm_err_reason,
                        bogdy_nvprofile_dir,
                        trigger_gpu_dl: will_trigger_gpu_dl,
                    });
                }
                unsafe {
                    let _ = PostMessageW(
                        Some(HWND(hwnd_raw as *mut c_void)),
                        WM_APP_BG_INSTALL_DONE,
                        WPARAM(0),
                        LPARAM(0),
                    );
                }
                });
                return;
            }
            HitId::UniRestartAsAdmin => {
                let rt = with_app(|ctx| ctx.ui.borrow().uni_runtime)
                    .unwrap_or(universal_ops::RuntimeTarget::Larp);
                match universal_ops::relaunch_as_administrator(rt) {
                    Ok(()) => {
                        with_app(|ctx| {
                            let mut st = ctx.ui.borrow_mut();
                            st.push_log(
                                LogSeverity::Success,
                                "Restarting M0 Universal Launcher as Administrator...",
                            );
                            st.status_banner = Some((
                                "🛡 Restarting M0 Universal Launcher as Administrator...".into(),
                                true,
                                Instant::now() + Duration::from_secs(5),
                            ));
                        });
                        unsafe {
                            let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
                        }
                    }
                    Err(e) => {
                        with_app(|ctx| {
                            let mut st = ctx.ui.borrow_mut();
                            st.push_log(
                                LogSeverity::Warn,
                                format!("Administrator relaunch cancelled or failed: {e}"),
                            );
                            st.status_banner = Some((
                                format!("⚠ Admin restart not completed: {e}"),
                                false,
                                Instant::now() + Duration::from_secs(6),
                            ));
                        });
                        request_repaint(hwnd);
                    }
                }
            }
            HitId::UniDismissAdminBanner => {
                with_app(|ctx| {
                    ctx.ui.borrow_mut().admin_banner_reason = None;
                });
                request_repaint(hwnd);
            }
            HitId::UniRepairLarpIni => {
                let snap = with_app(|ctx| {
                    let st = ctx.ui.borrow();
                    (
                        st.uni_paths.larp.clone(),
                        st.hw.clone(),
                        st.current_hotkeys(),
                        st.selected_preset,
                    )
                });
                let Some((dir_opt, hw, hk, preset)) = snap else {
                    return;
                };
                let Some(dir) = dir_opt else {
                    with_app(|ctx| {
                        let mut st = ctx.ui.borrow_mut();
                        let msg = "Select a valid Larp folder on Home first to repair Larp INI & launch scripts.";
                        st.push_log(LogSeverity::Error, msg);
                        st.status_banner = Some((
                            format!("✗ {msg}"),
                            false,
                            Instant::now() + Duration::from_secs(6),
                        ));
                    });
                    request_repaint(hwnd);
                    return;
                };
                let repair_preset = match preset {
                    ops::PresetChoice::KeepCurrent => ops::PresetChoice::SmartBalanced,
                    other => other,
                };
                let mut larp_hk = hk;
                larp_hk.mod_menu_only = false;
                let mut combined_lines = Vec::new();
                let res = ops::install_m0(&dir, &hw, larp_hk).and_then(|lines| {
                    combined_lines.extend(lines);
                    if repair_preset != ops::PresetChoice::StockClean {
                        let plines = ops::apply_preset_to_larp(&dir, &hw, larp_hk, repair_preset)?;
                        combined_lines.extend(plines);
                    }
                    Ok(combined_lines)
                });
                with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    match res {
                        Ok(lines) => {
                            for l in lines {
                                st.push_log(LogSeverity::Success, l);
                            }
                            st.sync_universal_runtime_status();
                            st.status_banner = Some((
                                "✓ Repaired Larp options.ini, M0Config.ini & launch scripts!".into(),
                                true,
                                Instant::now() + Duration::from_secs(6),
                            ));
                        }
                        Err(e) => {
                            if !st.is_elevated
                                && (e.to_ascii_lowercase().contains("access is denied")
                                    || e.to_ascii_lowercase().contains("permission denied")
                                    || e.to_ascii_lowercase().contains("os error 5"))
                            {
                                st.admin_banner_reason = Some(
                                    "Administrator rights required to repair Larp INI & launch scripts in this folder."
                                        .into(),
                                );
                            }
                            st.push_log(LogSeverity::Error, format!("Larp Repair Error: {e}"));
                            st.status_banner = Some((
                                format!("✗ Larp Repair failed: {e}"),
                                false,
                                Instant::now() + Duration::from_secs(7),
                            ));
                        }
                    }
                });
                request_repaint(hwnd);
            }
            HitId::UniSaveConfig => {
                with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    let synced =
                        sync_active_universal_port_files(&mut st, universal_ops::Top5Preset::Custom);
                    let dir = st.uni_paths.get(st.uni_runtime);
                    match universal_ops::save_universal_config(st.uni_runtime, dir, &st.uni_cfg) {
                        Ok(p) => {
                            st.push_log(LogSeverity::Success, format!("Saved M0 Universal config -> {}", p.display()));
                            let banner = match synced {
                                Some(msg) => format!("✓ Saved M0Config.ini & {msg}"),
                                None => "✓ Saved M0Config.ini & synced port files!".into(),
                            };
                            st.status_banner = Some((
                                banner,
                                true,
                                Instant::now() + Duration::from_secs(4),
                            ));
                        }
                        Err(e) => st.push_log(LogSeverity::Error, e),
                    }
                });
                request_repaint(hwnd);
            }
            HitId::UniTogglePortPicker => {
                with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    st.uni_port_picker_open = !st.uni_port_picker_open;
                    st.uni_launch_popover = false;
                });
                request_repaint(hwnd);
            }
            HitId::UniCheckPortUpdates => {
                trigger_port_upstream_checks(hwnd, None);
            }
            HitId::UniUpdateActivePort => {
                start_port_upstream_update_download(hwnd, None);
            }
            HitId::UniOpenPortRepo => {
                let url = with_app(|ctx| {
                    let st = ctx.ui.borrow();
                    let rt = st.uni_runtime;
                    let from_state = rt
                        .port_index()
                        .and_then(|idx| st.port_updates[idx].html_url())
                        .map(str::to_owned);
                    from_state.unwrap_or_else(|| universal_ops::port_upstream_repo(rt).html_url.to_owned())
                });
                if let Some(u) = url
                    && !u.is_empty()
                {
                    let _ = ops::open_url_in_browser(&u);
                }
            }
            HitId::UniFeatureTab(tab) => {
                with_app(|ctx| {
                    ctx.ui.borrow_mut().uni_feature_tab = tab.min(2);
                });
                request_repaint(hwnd);
            }
            HitId::UniInstallFeature(id) => {
                start_feature_install(hwnd, id);
            }
            // --- Universal Save Manager Click Handlers ---
            HitId::UniSaveRefresh => {
                with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    st.refresh_save_manager_snapshot();
                    let n = st.save_snapshot.vault_slots.len();
                    st.push_log(
                        LogSeverity::Info,
                        format!("Refreshed Universal Save Manager — {n} slot(s) in Vault."),
                    );
                    st.status_banner = Some((
                        format!("↻ Scanned saves ({n} slot(s) in Universal Vault)"),
                        true,
                        Instant::now() + Duration::from_secs(4),
                    ));
                });
                request_repaint(hwnd);
            }
            HitId::UniSaveOpenVault => {
                let dir = crate::save_manager::universal_saves_root();
                let _ = std::fs::create_dir_all(dir.join("vault"));
                let _ = ops::open_folder_in_explorer(&dir);
                with_app(|ctx| {
                    ctx.ui.borrow_mut().push_log(
                        LogSeverity::Info,
                        format!("Opened Universal Save Vault: {}", dir.display()),
                    );
                });
                request_repaint(hwnd);
            }
            HitId::UniSaveToggleMaster => {
                with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    st.save_prefs.universal_sync_enabled = !st.save_prefs.universal_sync_enabled;
                    let on = st.save_prefs.universal_sync_enabled;
                    let _ = st.save_prefs.save();
                    st.push_log(
                        if on { LogSeverity::Success } else { LogSeverity::Info },
                        format!(
                            "Universal Save Sync (Master Permission): {}",
                            if on { "ENABLED" } else { "OFF" }
                        ),
                    );
                    st.status_banner = Some((
                        format!(
                            "Universal Save Sync permission: {}",
                            if on { "ON" } else { "OFF" }
                        ),
                        true,
                        Instant::now() + Duration::from_secs(4),
                    ));
                });
                request_repaint(hwnd);
            }
            HitId::UniSaveToggleAutoPlay => {
                with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    st.save_prefs.auto_sync_on_play = !st.save_prefs.auto_sync_on_play;
                    let on = st.save_prefs.auto_sync_on_play;
                    let _ = st.save_prefs.save();
                    st.push_log(
                        LogSeverity::Info,
                        format!("Auto-Sync Before Play: {}", if on { "ON" } else { "OFF" }),
                    );
                });
                request_repaint(hwnd);
            }
            HitId::UniSaveToggleBackup => {
                with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    st.save_prefs.auto_backup = !st.save_prefs.auto_backup;
                    let on = st.save_prefs.auto_backup;
                    let _ = st.save_prefs.save();
                    st.push_log(
                        LogSeverity::Info,
                        format!(
                            "Auto-Backup Before Overwrite: {}",
                            if on { "ON" } else { "OFF" }
                        ),
                    );
                });
                request_repaint(hwnd);
            }
            HitId::UniSaveToggleProfile => {
                with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    st.save_prefs.include_profile_settings = !st.save_prefs.include_profile_settings;
                    let on = st.save_prefs.include_profile_settings;
                    let _ = st.save_prefs.save();
                    st.refresh_save_manager_snapshot();
                    st.push_log(
                        LogSeverity::Info,
                        format!(
                            "Include SettingsProfileSettings: {}",
                            if on { "ON" } else { "OFF" }
                        ),
                    );
                });
                request_repaint(hwnd);
            }
            HitId::UniSaveCycleMasterSource => {
                with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    let paths = st.uni_paths.clone();
                    st.save_prefs.cycle_master_source(&paths);
                    let _ = st.save_prefs.save();
                    let lbl = st
                        .save_prefs
                        .master_source
                        .map_or("Auto (Newest Wins)", |rt| rt.short_label());
                    st.push_log(LogSeverity::Info, format!("Save Master Source -> {lbl}"));
                });
                request_repaint(hwnd);
            }
            HitId::UniSaveCyclePortPerm(rt) => {
                with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    let next = st.save_prefs.permission(rt).cycle();
                    st.save_prefs.set_permission(rt, next);
                    let _ = st.save_prefs.save();
                    st.push_log(
                        LogSeverity::Info,
                        format!("Save permission for {} -> {}", rt.short_label(), next.short_label()),
                    );
                });
                request_repaint(hwnd);
            }
            HitId::UniSavePullFromPort(rt) => {
                with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    match crate::save_manager::pull_port_to_vault(rt, &st.uni_paths, &st.save_prefs)
                    {
                        Ok(lines) => {
                            let summary = lines.last().cloned().unwrap_or_default();
                            for l in lines {
                                st.push_log(LogSeverity::Success, format!("[Save Mgr] {l}"));
                            }
                            st.refresh_save_manager_snapshot();
                            st.status_banner = Some((
                                format!("✓ {summary}"),
                                true,
                                Instant::now() + Duration::from_secs(6),
                            ));
                        }
                        Err(e) => {
                            st.push_log(LogSeverity::Warn, format!("[Save Mgr] {e}"));
                            st.status_banner = Some((
                                format!("⚠ {e}"),
                                false,
                                Instant::now() + Duration::from_secs(6),
                            ));
                        }
                    }
                });
                request_repaint(hwnd);
            }
            HitId::UniSavePushToPort(rt) => {
                if is_any_game_port_running() {
                    with_app(|ctx| {
                        let mut st = ctx.ui.borrow_mut();
                        let msg = "Close the running GTA VI game before pushing saves.";
                        st.push_log(LogSeverity::Warn, format!("[Save Mgr] {msg}"));
                        st.status_banner = Some((
                            format!("⚠ {msg}"),
                            false,
                            Instant::now() + Duration::from_secs(6),
                        ));
                    });
                    request_repaint(hwnd);
                    return;
                }
                with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    match crate::save_manager::push_vault_to_port(rt, &st.uni_paths, &st.save_prefs)
                    {
                        Ok(lines) => {
                            let summary = lines.last().cloned().unwrap_or_default();
                            for l in lines {
                                st.push_log(LogSeverity::Success, format!("[Save Mgr] {l}"));
                            }
                            st.refresh_save_manager_snapshot();
                            st.status_banner = Some((
                                format!("✓ {summary}"),
                                true,
                                Instant::now() + Duration::from_secs(6),
                            ));
                        }
                        Err(e) => {
                            st.push_log(LogSeverity::Warn, format!("[Save Mgr] {e}"));
                            st.status_banner = Some((
                                format!("⚠ {e}"),
                                false,
                                Instant::now() + Duration::from_secs(6),
                            ));
                        }
                    }
                });
                request_repaint(hwnd);
            }
            HitId::UniSaveSyncAll => {
                if is_any_game_port_running() {
                    with_app(|ctx| {
                        let mut st = ctx.ui.borrow_mut();
                        let msg = "Close the running GTA VI game before syncing saves across builds.";
                        st.push_log(LogSeverity::Warn, format!("[Save Mgr] {msg}"));
                        st.status_banner = Some((
                            format!("⚠ {msg}"),
                            false,
                            Instant::now() + Duration::from_secs(6),
                        ));
                    });
                    request_repaint(hwnd);
                    return;
                }
                with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    match crate::save_manager::sync_all_permitted_ports(
                        &st.uni_paths,
                        &st.save_prefs,
                    ) {
                        Ok(lines) => {
                            let summary = lines.last().cloned().unwrap_or_default();
                            for l in lines {
                                st.push_log(LogSeverity::Success, format!("[Save Mgr] {l}"));
                            }
                            st.refresh_save_manager_snapshot();
                            st.status_banner = Some((
                                format!("✓ {summary}"),
                                true,
                                Instant::now() + Duration::from_secs(7),
                            ));
                        }
                        Err(e) => {
                            st.push_log(LogSeverity::Warn, format!("[Save Mgr] {e}"));
                            st.status_banner = Some((
                                format!("⚠ {e}"),
                                false,
                                Instant::now() + Duration::from_secs(7),
                            ));
                        }
                    }
                });
                request_repaint(hwnd);
            }
            HitId::UniSaveRestorePort(rt) => {
                if is_any_game_port_running() {
                    with_app(|ctx| {
                        let mut st = ctx.ui.borrow_mut();
                        let msg = "Close the running GTA VI game before restoring a save backup.";
                        st.push_log(LogSeverity::Warn, format!("[Save Mgr] {msg}"));
                        st.status_banner = Some((
                            format!("⚠ {msg}"),
                            false,
                            Instant::now() + Duration::from_secs(6),
                        ));
                    });
                    request_repaint(hwnd);
                    return;
                }
                with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    match crate::save_manager::restore_latest_port_backup(
                        rt,
                        &st.uni_paths,
                        &st.save_prefs,
                    ) {
                        Ok(lines) => {
                            let summary = lines.last().cloned().unwrap_or_default();
                            for l in lines {
                                st.push_log(LogSeverity::Success, format!("[Save Mgr] {l}"));
                            }
                            st.refresh_save_manager_snapshot();
                            st.status_banner = Some((
                                format!("↺ {summary}"),
                                true,
                                Instant::now() + Duration::from_secs(6),
                            ));
                        }
                        Err(e) => {
                            st.push_log(LogSeverity::Warn, format!("[Save Mgr] {e}"));
                            st.status_banner = Some((
                                format!("⚠ {e}"),
                                false,
                                Instant::now() + Duration::from_secs(6),
                            ));
                        }
                    }
                });
                request_repaint(hwnd);
            }
        }
    }

    fn paint_main_window(hwnd: HWND, hdc: HDC) {
        let mut rc = RECT::default();
        unsafe {
            let _ = GetClientRect(hwnd, &mut rc);
        }
        let cw = (rc.right - rc.left).max(1);
        let ch = (rc.bottom - rc.top).max(1);

        with_app(|ctx| {
            let (Ok(mut st), Ok(mut rend)) =
                (ctx.ui.try_borrow_mut(), ctx.renderer.try_borrow_mut())
            else {
                return;
            };
            let draw_path_text = !should_show_path_edit(&st);
            let scale = ctx.dpi_scale.get().max(0.75);
            if st.is_universal() {
                st.uni_view_w = ((cw as f32) / scale).round().max(UNI_MIN_W as f32) as i32;
                st.uni_view_h = ((ch as f32) / scale).round().max(UNI_MIN_H as f32) as i32;
                st.is_maximized = unsafe { IsZoomed(hwnd).as_bool() };
            }
            rend.render_scaled(&mut st, draw_path_text, cw as usize, ch as usize, scale);

            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: rend.w as i32,
                    biHeight: -(rend.h as i32), // top-down DIB matching BGRA pixels
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            unsafe {
                // Only use HALFTONE on legacy non-Universal fixed-size windows; Universal renders 1:1 physical pixels!
                if cw != rend.w as i32 || ch != rend.h as i32 {
                    let _ = SetStretchBltMode(hdc, HALFTONE);
                }
                let _ = StretchDIBits(
                    hdc,
                    0,
                    0,
                    cw,
                    ch,
                    0,
                    0,
                    rend.w as i32,
                    rend.h as i32,
                    Some(rend.pixels.as_ptr().cast()),
                    &bmi,
                    DIB_RGB_COLORS,
                    SRCCOPY,
                );
            }
        });
    }

    fn log_caught_wndproc_panic(msg: u32, payload: Box<dyn std::any::Any + Send>) {
        let text = payload
            .downcast_ref::<&str>()
            .map(|s| (*s).to_owned())
            .or_else(|| payload.downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "unknown panic payload".to_owned());
        let line = format!("[M0 Universal Launcher v{APP_VERSION}] wnd_proc panic on msg=0x{msg:04X}: {text}\r\n");
        let log_path = std::env::temp_dir().join("m0-launcher-panic.log");
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(log_path)
        {
            use std::io::Write;
            let _ = f.write_all(line.as_bytes());
        }
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| unsafe {
            wnd_proc_inner(hwnd, msg, wparam, lparam)
        })) {
            Ok(res) => res,
            Err(payload) => {
                log_caught_wndproc_panic(msg, payload);
                LRESULT(0)
            }
        }
    }

    unsafe fn wnd_proc_inner(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_ERASEBKGND => LRESULT(1),
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let hdc = unsafe { BeginPaint(hwnd, &mut ps) };
                paint_main_window(hwnd, hdc);
                let _ = unsafe { EndPaint(hwnd, &ps) };
                LRESULT(0)
            }
            WM_NCCALCSIZE => {
                let is_uni = with_app(|ctx| ctx.ui.try_borrow().ok().map(|st| st.is_universal()))
                    .flatten()
                    .unwrap_or(false);
                if is_uni && wparam.0 != 0 {
                    // Keep frameless aesthetics while clamping maximized window flush to monitor work area.
                    unsafe {
                        if IsZoomed(hwnd).as_bool() {
                            let params = &mut *(lparam.0 as *mut NCCALCSIZE_PARAMS);
                            let mut mi = MONITORINFO {
                                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                                ..Default::default()
                            };
                            if GetMonitorInfoW(
                                MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST),
                                &mut mi,
                            )
                            .as_bool()
                            {
                                params.rgrc[0] = mi.rcWork;
                            }
                        }
                    }
                    LRESULT(0)
                } else {
                    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
                }
            }
            WM_GETMINMAXINFO => {
                let info = with_app(|ctx| {
                    let st = ctx.ui.try_borrow().ok()?;
                    Some((st.is_universal(), ctx.dpi_scale.get()))
                })
                .flatten();
                if let Some((true, scale)) = info {
                    unsafe {
                        let mmi = &mut *(lparam.0 as *mut MINMAXINFO);
                        mmi.ptMinTrackSize.x = (UNI_MIN_W as f32 * scale).round() as i32;
                        mmi.ptMinTrackSize.y = (UNI_MIN_H as f32 * scale).round() as i32;
                        let mut mi = MONITORINFO {
                            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                            ..Default::default()
                        };
                        if GetMonitorInfoW(
                            MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST),
                            &mut mi,
                        )
                        .as_bool()
                        {
                            mmi.ptMaxPosition.x = mi.rcWork.left - mi.rcMonitor.left;
                            mmi.ptMaxPosition.y = mi.rcWork.top - mi.rcMonitor.top;
                            mmi.ptMaxSize.x = mi.rcWork.right - mi.rcWork.left;
                            mmi.ptMaxSize.y = mi.rcWork.bottom - mi.rcWork.top;
                        }
                    }
                    LRESULT(0)
                } else {
                    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
                }
            }
            WM_SIZE => {
                let cw = (lparam.0 & 0xFFFF) as i32;
                let ch = ((lparam.0 >> 16) & 0xFFFF) as i32;
                let is_uni = with_app(|ctx| {
                    let Ok(mut st) = ctx.ui.try_borrow_mut() else {
                        return false;
                    };
                    if st.is_universal() && cw > 0 && ch > 0 {
                        let scale = ctx.dpi_scale.get().max(0.75);
                        st.uni_view_w = ((cw as f32) / scale).round().max(UNI_MIN_W as f32) as i32;
                        st.uni_view_h = ((ch as f32) / scale).round().max(UNI_MIN_H as f32) as i32;
                        st.is_maximized = unsafe { IsZoomed(hwnd).as_bool() };
                        if st.uni_scroll_y > st.uni_max_scroll {
                            st.uni_scroll_y = st.uni_max_scroll.max(0);
                        }
                        true
                    } else {
                        false
                    }
                })
                .unwrap_or(false);
                if is_uni {
                    sync_path_edit_visibility(hwnd);
                    unsafe {
                        let _ = InvalidateRect(Some(hwnd), None, false);
                    }
                }
                LRESULT(0)
            }
            WM_NCHITTEST => {
                let sx = (lparam.0 & 0xFFFF) as i16 as i32;
                let sy = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
                let mut pt = POINT { x: sx, y: sy };
                let mut rc = RECT::default();
                unsafe {
                    let _ = ScreenToClient(hwnd, &mut pt);
                    let _ = GetClientRect(hwnd, &mut rc);
                }
                let uni_scale = with_app(|ctx| {
                    let st = ctx.ui.try_borrow().ok()?;
                    if st.is_universal() {
                        Some(ctx.dpi_scale.get())
                    } else {
                        None
                    }
                })
                .flatten();
                if let Some(scale) = uni_scale
                    && !unsafe { IsZoomed(hwnd).as_bool() }
                {
                    let b = (8.0 * scale).round().max(6.0) as i32;
                    let on_l = pt.x < b;
                    let on_r = pt.x >= rc.right - b;
                    let on_t = pt.y < b;
                    let on_b = pt.y >= rc.bottom - b;
                    let edge = match (on_l, on_r, on_t, on_b) {
                        (true, _, true, _) => Some(HTTOPLEFT),
                        (_, true, true, _) => Some(HTTOPRIGHT),
                        (true, _, _, true) => Some(HTBOTTOMLEFT),
                        (_, true, _, true) => Some(HTBOTTOMRIGHT),
                        (true, _, _, _) => Some(HTLEFT),
                        (_, true, _, _) => Some(HTRIGHT),
                        (_, _, true, _) => Some(HTTOP),
                        (_, _, _, true) => Some(HTBOTTOM),
                        _ => None,
                    };
                    if let Some(ht) = edge {
                        return LRESULT(ht as isize);
                    }
                }
                let (lx, ly) = client_to_logical(hwnd, pt.x, pt.y);
                let hit = with_app(|ctx| ctx.ui.try_borrow().ok().map(|st| st.hit_test(lx, ly)))
                    .flatten()
                    .unwrap_or(HitId::None);
                if hit == HitId::TitleDrag {
                    LRESULT(HTCAPTION as isize)
                } else {
                    LRESULT(HTCLIENT as isize)
                }
            }
            WM_SETCURSOR => {
                let hit_code = (lparam.0 & 0xFFFF) as u32;
                if hit_code == HTCLIENT {
                    let hovered = with_app(|ctx| ctx.ui.try_borrow().ok().map(|st| st.hover_id))
                        .flatten()
                        .unwrap_or(HitId::None);
                    let cur_id = if is_interactive_hit(hovered) {
                        IDC_HAND
                    } else {
                        IDC_ARROW
                    };
                    unsafe {
                        if let Ok(hcur) = LoadCursorW(None, cur_id) {
                            let _ = SetCursor(Some(hcur));
                            return LRESULT(1);
                        }
                    }
                }
                unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
            }
            WM_MOUSEMOVE => {
                let px = (lparam.0 & 0xFFFF) as i16 as i32;
                let py = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
                let (lx, ly) = client_to_logical(hwnd, px, py);

                let need_track = with_app(|ctx| {
                    if !ctx.tracking_mouse.get() {
                        ctx.tracking_mouse.set(true);
                        true
                    } else {
                        false
                    }
                })
                .unwrap_or(false);
                if need_track {
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    unsafe {
                        let _ = TrackMouseEvent(&mut tme);
                    }
                }

                let changed = with_app(|ctx| {
                    let Ok(mut st) = ctx.ui.try_borrow_mut() else {
                        return false;
                    };
                    let next = st.hit_test(lx, ly);
                    let mut dirty = false;
                    if let HitId::UniSettingRow(id)
                    | HitId::UniSettingPrev(id)
                    | HitId::UniSettingNext(id)
                    | HitId::UniSettingToggle(id) = next
                        && st.uni_hovered_setting != id
                    {
                        st.uni_hovered_setting = id;
                        dirty = true;
                    }
                    if st.hover_id != next {
                        st.hover_id = next;
                        dirty = true;
                    }
                    dirty
                })
                .unwrap_or(false);
                if changed {
                    unsafe {
                        let _ = InvalidateRect(Some(hwnd), None, false);
                    }
                }
                LRESULT(0)
            }
            WM_MOUSELEAVE => {
                with_app(|ctx| {
                    ctx.tracking_mouse.set(false);
                    if let Ok(mut st) = ctx.ui.try_borrow_mut() {
                        st.hover_id = HitId::None;
                        if !ctx.mouse_captured.get() {
                            st.pressed_id = HitId::None;
                        }
                    }
                });
                unsafe {
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
                LRESULT(0)
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                let px = (lparam.0 & 0xFFFF) as i16 as i32;
                let py = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
                let (lx, ly) = client_to_logical(hwnd, px, py);
                let should_capture = with_app(|ctx| {
                    let Ok(mut st) = ctx.ui.try_borrow_mut() else {
                        return false;
                    };
                    ctx.press_pos.set((lx, ly));
                    let hit = st.hit_test(lx, ly);
                    st.hover_id = hit;
                    st.pressed_id = hit;
                    hit != HitId::None && is_interactive_hit(hit)
                })
                .unwrap_or(false);
                if should_capture {
                    with_app(|ctx| ctx.mouse_captured.set(true));
                    unsafe {
                        let _ = SetCapture(hwnd);
                    }
                }
                unsafe {
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                let px = (lparam.0 & 0xFFFF) as i16 as i32;
                let py = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
                let (lx, ly) = client_to_logical(hwnd, px, py);
                // Read & clear pressed_id AND mouse_captured BEFORE calling ReleaseCapture(),
                // because ReleaseCapture() synchronously dispatches WM_CAPTURECHANGED.
                let (clicked, was_captured) = with_app(|ctx| {
                    let was_captured = ctx.mouse_captured.replace(false);
                    let Ok(mut st) = ctx.ui.try_borrow_mut() else {
                        return (HitId::None, was_captured);
                    };
                    let press_pos = ctx.press_pos.get();
                    let hit = st.hit_test(lx, ly);
                    let was = st.pressed_id;
                    st.pressed_id = HitId::None;
                    st.hover_id = hit;
                    let pressed_rect = st.hit_rect_for(was);
                    let resolved =
                        resolve_mouse_up_click(hit, was, lx, ly, press_pos, pressed_rect);
                    (resolved, was_captured)
                })
                .unwrap_or((HitId::None, false));
                if was_captured {
                    unsafe {
                        let _ = ReleaseCapture();
                    }
                }
                if clicked != HitId::None {
                    if !matches!(clicked, HitId::UniTogglePortPicker | HitId::UniRuntime(_)) {
                        with_app(|ctx| {
                            if let Ok(mut st) = ctx.ui.try_borrow_mut() {
                                st.uni_port_picker_open = false;
                            }
                        });
                    }
                    handle_click(hwnd, clicked);
                } else {
                    with_app(|ctx| {
                        if let Ok(mut st) = ctx.ui.try_borrow_mut() {
                            st.uni_port_picker_open = false;
                        }
                    });
                    unsafe {
                        let _ = InvalidateRect(Some(hwnd), None, false);
                    }
                }
                LRESULT(0)
            }
            WM_CAPTURECHANGED => {
                with_app(|ctx| {
                    ctx.mouse_captured.set(false);
                    if let Ok(mut st) = ctx.ui.try_borrow_mut() {
                        st.pressed_id = HitId::None;
                    }
                });
                LRESULT(0)
            }
            WM_CANCELMODE => {
                let was_captured = with_app(|ctx| {
                    let was_captured = ctx.mouse_captured.replace(false);
                    if let Ok(mut st) = ctx.ui.try_borrow_mut() {
                        st.pressed_id = HitId::None;
                    }
                    was_captured
                })
                .unwrap_or(false);
                if was_captured {
                    unsafe {
                        let _ = ReleaseCapture();
                    }
                }
                unsafe {
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
                LRESULT(0)
            }
            WM_MOUSEWHEEL => {
                let delta = ((wparam.0 >> 16) & 0xFFFF) as i16;
                let changed = with_app(|ctx| {
                    let Ok(mut st) = ctx.ui.try_borrow_mut() else {
                        return false;
                    };
                    if st.log_drawer_open && st.drawer_t > 0.25 {
                        if delta > 0 {
                            st.log_scroll = st.log_scroll.saturating_add(2);
                        } else {
                            st.log_scroll = st.log_scroll.saturating_sub(2);
                        }
                        true
                    } else if st.is_universal() && st.uni_max_scroll > 0 {
                        let step = if delta > 0 { -48 } else { 48 };
                        let next = (st.uni_scroll_y + step).clamp(0, st.uni_max_scroll);
                        if next != st.uni_scroll_y {
                            st.uni_scroll_y = next;
                            true
                        } else {
                            false
                        }
                    } else {
                        false
                    }
                })
                .unwrap_or(false);
                if changed {
                    unsafe {
                        let _ = InvalidateRect(Some(hwnd), None, false);
                    }
                }
                LRESULT(0)
            }
            WM_TIMER => {
                if wparam.0 == ANIM_TIMER_ID {
                    let poll_pad = with_app(|ctx| {
                        let st = ctx.ui.try_borrow().ok()?;
                        Some(
                            st.active_tab == NavTab::Keybinds
                                || (st.is_universal() && st.uni_tab == UniversalTab::Keybinds)
                                || st.capturing_slot != 0,
                        )
                    })
                    .flatten()
                    .unwrap_or(false);
                    let pad_moved = if poll_pad {
                        poll_gui_gamepad_tick(hwnd)
                    } else {
                        false
                    };
                    let moved = with_app(|ctx| {
                        let Ok(mut st) = ctx.ui.try_borrow_mut() else {
                            return false;
                        };
                        let now = Instant::now();
                        let dt = now.duration_since(st.last_tick).as_secs_f32();
                        st.last_tick = now;
                        st.step_animations(dt)
                    })
                    .unwrap_or(false);
                    if moved {
                        sync_path_edit_visibility(hwnd);
                    }
                    sync_animation_timer(hwnd);
                    sync_banner_timer(hwnd);
                    if moved || pad_moved {
                        unsafe {
                            let _ = InvalidateRect(Some(hwnd), None, false);
                        }
                    }
                } else if wparam.0 == BANNER_TIMER_ID {
                    let expired = with_app(|ctx| {
                        let Ok(mut st) = ctx.ui.try_borrow_mut() else {
                            return false;
                        };
                        st.expire_timed_notices()
                    })
                    .unwrap_or(false);
                    sync_banner_timer(hwnd);
                    if expired {
                        unsafe {
                            let _ = InvalidateRect(Some(hwnd), None, false);
                        }
                    }
                } else if wparam.0 == SCAN_TIMER_ID {
                    let _ = poll_gui_gamepad_tick(hwnd);
                    run_standalone_scan_tick(hwnd);
                    sync_gui_hotkeys_from_disk(hwnd);
                } else if wparam.0 == CLOSE_ON_PLAY_TIMER_ID {
                    unsafe {
                        let _ = KillTimer(Some(hwnd), CLOSE_ON_PLAY_TIMER_ID);
                        let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
                    }
                }
                LRESULT(0)
            }
            WM_ACTIVATE => {
                if (wparam.0 & 0xFFFF) != 0 {
                    sync_gui_hotkeys_from_disk(hwnd);
                }
                LRESULT(0)
            }
            WM_DPICHANGED => {
                let new_dpi = (wparam.0 & 0xFFFF) as f32;
                let raw_scale = (new_dpi / 96.0).clamp(1.0, 2.0);
                let suggested = unsafe { &*(lparam.0 as *const RECT) };
                let (base_w, base_h) = with_app(|ctx| ctx.ui.borrow().window_size())
                    .unwrap_or((BASE_W, BASE_H));
                let (new_scale, phys_w, phys_h) =
                    compute_clamped_setup_window_size(hwnd, raw_scale, base_w, base_h);
                let old_font = with_app(|ctx| {
                    ctx.dpi_scale.set(new_scale);
                    ctx.renderer.borrow_mut().clear_text_cache();
                    let f = make_mono_font(new_scale);
                    let prev = ctx.font_mono.replace(f);
                    (ctx.hwnd_edit_path, f, prev)
                });
                if let Some((edit, new_f, old_f)) = old_font {
                    unsafe {
                        let _ = SendMessageW(
                            edit,
                            WM_SETFONT,
                            Some(WPARAM(new_f.0 as usize)),
                            Some(LPARAM(1)),
                        );
                        let _ = DeleteObject(old_f.into());
                        let _ = SetWindowPos(
                            hwnd,
                            None,
                            suggested.left,
                            suggested.top,
                            phys_w,
                            phys_h,
                            SWP_NOZORDER | SWP_NOACTIVATE,
                        );
                    }
                }
                sync_path_edit_visibility(hwnd);
                request_repaint(hwnd);
                LRESULT(0)
            }
            WM_APP_UPDATE_DONE => {
                let state = updater::current_state();
                let auto_start: Option<(String, String, Option<String>)> = with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    let mut trigger = None;
                    if let UpdateState::UpdateAvailable {
                        ref latest_tag,
                        ref html_url,
                        ref sha256sums_url,
                        ..
                    } = state
                    {
                        let legacy_kind =
                            universal_ops::RuntimeTarget::from_edition(st.edition).legacy_kind();
                        let target_url = state
                            .preferred_universal_exe_url(legacy_kind)
                            .map(str::to_owned);
                        if st.auto_install_updates
                            && st.post_update_from.is_none()
                            && !st.download.active
                            && let Some(exe_url) = target_url
                        {
                            st.push_log(
                                LogSeverity::Info,
                                format!(
                                    "New GitHub release {latest_tag} found (running v{APP_VERSION}) — starting automatic SHA-256 verified update..."
                                ),
                            );
                            trigger = Some((
                                latest_tag.clone(),
                                exe_url,
                                sha256sums_url.clone(),
                            ));
                        } else {
                            st.push_log(
                                LogSeverity::Warn,
                                format!(
                                    "New GitHub release {latest_tag} available (running v{APP_VERSION}) — click top-right pill to 1-click update (Shift+Click for notes: {html_url})."
                                ),
                            );
                        }
                    } else if let UpdateState::UpToDate { ref latest_tag } = state {
                        st.push_log(
                            LogSeverity::Success,
                            format!("Up to date with GitHub ({latest_tag})."),
                        );
                    }
                    st.update_state = state;
                    trigger
                })
                .flatten();
                if let Some((tag, exe_url, sums_url)) = auto_start {
                    start_setup_self_update(hwnd, tag, exe_url, sums_url);
                } else {
                    request_repaint(hwnd);
                }
                LRESULT(0)
            }
            WM_APP_SELF_UPDATE_DONE => {
                let res = self_update_result_lock()
                    .lock()
                    .ok()
                    .and_then(|mut g| g.take());
                match res {
                    Some(Ok(done)) => {
                        with_app(|ctx| {
                            ctx.ui.borrow_mut().push_log(
                                LogSeverity::Success,
                                format!(
                                    "Updated to {} (SHA-256 verified={}) — relaunching {}...",
                                    done.latest_tag,
                                    done.sha256_verified,
                                    done.relaunched_exe.display()
                                ),
                            );
                        });
                        unsafe {
                            let _ = DestroyWindow(hwnd);
                        }
                    }
                    Some(Err(err)) => {
                        with_app(|ctx| {
                            let mut st = ctx.ui.borrow_mut();
                            st.download.reset();
                            st.dl_progress_t = 0.0;
                            st.update_state = updater::current_state();
                            st.status_banner = Some((
                                format!("✗ Auto-Update Error: {err}"),
                                false,
                                Instant::now() + Duration::from_secs(9),
                            ));
                            st.push_log(LogSeverity::Error, format!("Auto-Update Error: {err}"));
                            st.push_log(
                                LogSeverity::Info,
                                "Tip: Hold Shift + click the top-right update pill to open GitHub Releases in your browser.",
                            );
                        });
                        request_repaint(hwnd);
                    }
                    None => {}
                }
                LRESULT(0)
            }
            WM_APP_DLSS5_PROGRESS => {
                let msg = dlss5_progress_lock()
                    .lock()
                    .map(|g| g.clone())
                    .unwrap_or_default();
                with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    st.download.update_progress(msg.done, msg.total, msg.stage);
                });
                request_repaint(hwnd);
                LRESULT(0)
            }
            WM_APP_DLSS5_DONE => {
                let res = dlss5_result_lock().lock().ok().and_then(|mut g| g.take());
                let is_uni = with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    let dl_kind = st.download.kind;
                    st.download.reset();
                    st.dl_progress_t = 0.0;
                    match res {
                        Some(Ok(lines)) => {
                            for l in lines {
                                st.push_log(LogSeverity::Success, l);
                            }
                            let banner_msg = match dl_kind {
                                crate::ui_state::DownloadKind::AmdFsr240 => {
                                    "✓ AMD FSR 4.1.2 + FG 4.0.2 (SDK 2.4.0) installed & SHA-256 verified!"
                                }
                                crate::ui_state::DownloadKind::AmdnrLauncher => {
                                    "✓ AMDNR Launcher ready!"
                                }
                                _ => {
                                    "✓ DLSS 5 Neural Runtime v2.7.1 installed & SHA-256 verified!"
                                }
                            };
                            st.status_banner =
                                Some((banner_msg.to_owned(), true, Instant::now()));
                        }
                        Some(Err(err)) => {
                            st.status_banner =
                                Some((format!("Download failed: {err}"), false, Instant::now()));
                            if dl_kind == crate::ui_state::DownloadKind::AmdnrLauncher {
                                st.push_log(
                                    LogSeverity::Error,
                                    format!("AMDNR Launcher Download Error: {err}"),
                                );
                                st.push_log(
                                    LogSeverity::Info,
                                    "Tip: Check internet access to github.com (3zwr1/AMD-NR---OptiScaler) or open its official Releases page.",
                                );
                            } else if dl_kind == crate::ui_state::DownloadKind::AmdFsr240 {
                                st.push_log(
                                    LogSeverity::Error,
                                    format!("AMD FSR 4.1.2 Download Error: {err}"),
                                );
                                st.push_log(
                                    LogSeverity::Info,
                                    "Tip: Check internet access to raw.githubusercontent.com (GPUOpen FidelityFX-SDK v2.4.0) and retry.",
                                );
                            } else {
                                st.push_log(
                                    LogSeverity::Error,
                                    format!("DLSS 5 Download Error: {err}"),
                                );
                                st.push_log(
                                    LogSeverity::Info,
                                    "Tip: Hold Shift and click 'Download DLSS 5' to import an already-extracted local folder.",
                                );
                            }
                        }
                        None => {}
                    }
                    if st.is_universal() {
                        st.sync_universal_runtime_status();
                        true
                    } else {
                        false
                    }
                })
                .unwrap_or(false);
                if is_uni {
                    request_repaint(hwnd);
                } else {
                    refresh_path_status(hwnd, None);
                }
                LRESULT(0)
            }
            WM_APP_PORT_UPDATE_CHECK_DONE => {
                let items: Vec<_> = port_check_results_lock()
                    .lock()
                    .map(|mut g| std::mem::take(&mut *g))
                    .unwrap_or_default();
                if !items.is_empty() {
                    with_app(|ctx| {
                        let mut st = ctx.ui.borrow_mut();
                        for (rt, state) in items {
                            if let Some(idx) = rt.port_index() {
                                if let universal_ops::PortUpdateState::UpdateAvailable {
                                    ref latest,
                                    ..
                                } = state
                                {
                                    st.push_log(
                                        LogSeverity::Info,
                                        format!(
                                            "[Port Update] {} -> {latest} available!",
                                            rt.short_label()
                                        ),
                                    );
                                }
                                st.port_updates[idx] = state;
                            }
                        }
                    });
                    request_repaint(hwnd);
                }
                LRESULT(0)
            }
            WM_APP_PORT_UPDATE_PROGRESS => {
                let p = port_install_progress_lock().lock().ok().map(|g| g.clone());
                if let Some(p) = p {
                    with_app(|ctx| {
                        let mut st = ctx.ui.borrow_mut();
                        let target_rt = p.rt.unwrap_or(st.uni_runtime);
                        if let Some(idx) = target_rt.port_index()
                            && let universal_ops::PortUpdateState::Downloading {
                                asset_name,
                                done_bytes,
                                total_bytes,
                                stage,
                            } = &mut st.port_updates[idx]
                        {
                            if let Some(ref a) = p.asset_name {
                                *asset_name = a.clone();
                            }
                            *done_bytes = p.done;
                            *total_bytes = p.total;
                            *stage = p.stage.clone();
                        }
                        if let Some((_, _, done, total, stage)) = &mut st.uni_feature_busy {
                            *done = p.done;
                            *total = p.total;
                            *stage = p.stage;
                        }
                    });
                    request_repaint(hwnd);
                }
                LRESULT(0)
            }
            WM_APP_PORT_UPDATE_INSTALL_DONE => {
                let outcome = port_install_result_lock()
                    .lock()
                    .ok()
                    .and_then(|mut g| g.take());
                if let Some(PortInstallOutcome {
                    rt,
                    target_dir,
                    is_fresh_install,
                    latest,
                    html_url,
                    checked_fallback,
                    res,
                }) = outcome
                {
                    let mut open_fallback_url: Option<String> = None;
                    with_app(|ctx| {
                        let mut st = ctx.ui.borrow_mut();
                        st.uni_feature_busy = None;
                        if let Some(idx) = rt.port_index() {
                            match res {
                                Ok(lines) => {
                                    let resolved_dir =
                                        normalize_port_dir_for_runtime(rt, &target_dir);
                                    if is_fresh_install || st.uni_paths.get(rt).is_none() {
                                        st.uni_paths.set(rt, Some(resolved_dir.clone()));
                                    }
                                    let summary = lines.last().cloned().unwrap_or_else(|| {
                                        if is_fresh_install {
                                            format!(
                                                "Downloaded {} {latest} -> {}",
                                                rt.short_label(),
                                                resolved_dir.display()
                                            )
                                        } else {
                                            format!("Updated {} to {latest}", rt.short_label())
                                        }
                                    });
                                    for l in lines {
                                        st.push_log(LogSeverity::Success, l);
                                    }
                                    st.port_updates[idx] =
                                        universal_ops::PortUpdateState::Installed {
                                            version: latest.clone(),
                                            summary: summary.clone(),
                                        };
                                    st.sync_universal_runtime_status();
                                    let auto_m0 =
                                        st.uni_auto_install_after_port_download == Some(rt);
                                    if auto_m0 {
                                        st.uni_auto_install_after_port_download = None;
                                    }
                                    let banner = if auto_m0 {
                                        match ensure_active_port_m0_installed_for_play(
                                            &mut st,
                                            rt,
                                            &resolved_dir,
                                        ) {
                                            Ok(_) => format!(
                                                "✓ Downloaded {} & installed M0 — click PLAY!",
                                                rt.short_label()
                                            ),
                                            Err(e) => {
                                                st.push_log(
                                                    LogSeverity::Warn,
                                                    format!(
                                                        "Downloaded {} {latest}, but auto-install of M0 failed: {e}",
                                                        rt.short_label()
                                                    ),
                                                );
                                                format!(
                                                    "⚠ Downloaded {} {latest}, M0 install failed: {e}",
                                                    rt.short_label()
                                                )
                                            }
                                        }
                                    } else if is_fresh_install {
                                        format!(
                                            "✓ Downloaded {} {latest} -> ready to Install M0!",
                                            rt.short_label()
                                        )
                                    } else {
                                        format!("✓ Updated {} to {latest}!", rt.short_label())
                                    };
                                    let ok_banner = !banner.starts_with('⚠');
                                    st.status_banner = Some((
                                        banner,
                                        ok_banner,
                                        Instant::now() + Duration::from_secs(8),
                                    ));
                                }
                                Err(e) => {
                                    if st.uni_auto_install_after_port_download == Some(rt) {
                                        st.uni_auto_install_after_port_download = None;
                                    }
                                    if universal_ops::is_port_rate_limited_error(&e) {
                                        let url = resolve_rate_limit_fallback_url(rt, &html_url);
                                        if !url.is_empty() {
                                            open_fallback_url = Some(url);
                                        }
                                        st.push_log(
                                            LogSeverity::Warn,
                                            format!("{} download rate-limited: {e}", rt.short_label()),
                                        );
                                        st.port_updates[idx] =
                                            universal_ops::PortUpdateState::Error(e.clone());
                                        st.status_banner = Some((
                                            format!("⚠ {e}"),
                                            false,
                                            Instant::now() + Duration::from_secs(10),
                                        ));
                                    } else {
                                        st.push_log(
                                            LogSeverity::Error,
                                            format!(
                                                "{} {} failed: {e}",
                                                rt.short_label(),
                                                if is_fresh_install {
                                                    "download"
                                                } else {
                                                    "update"
                                                }
                                            ),
                                        );
                                        st.port_updates[idx] = checked_fallback
                                            .unwrap_or_else(|| {
                                                universal_ops::PortUpdateState::Error(e.clone())
                                            });
                                        st.status_banner = Some((
                                            format!(
                                                "✗ {} {} failed: {e}",
                                                rt.short_label(),
                                                if is_fresh_install {
                                                    "download"
                                                } else {
                                                    "update"
                                                }
                                            ),
                                            false,
                                            Instant::now() + Duration::from_secs(8),
                                        ));
                                    }
                                }
                            }
                        }
                    });
                    if let Some(url) = open_fallback_url {
                        let _ = ops::open_url_in_browser(&url);
                    }
                    request_repaint(hwnd);
                }
                LRESULT(0)
            }
            WM_APP_FEATURE_PROGRESS => {
                let p = feature_progress_lock().lock().ok().map(|g| g.clone());
                if let Some((fid, prog)) = p {
                    with_app(|ctx| {
                        let mut st = ctx.ui.borrow_mut();
                        st.uni_feature_busy = Some((
                            fid,
                            fid.map_or_else(|| "Runtime".into(), |f| format!("{f:?}")),
                            prog.done,
                            prog.total,
                            prog.stage,
                        ));
                    });
                    request_repaint(hwnd);
                }
                LRESULT(0)
            }
            WM_APP_FEATURE_DONE => {
                let outcome = feature_result_lock()
                    .lock()
                    .ok()
                    .and_then(|mut g| g.take());
                if let Some((id, res)) = outcome {
                    with_app(|ctx| {
                        let mut st = ctx.ui.borrow_mut();
                        st.uni_feature_busy = None;
                        match res {
                            Ok(lines) => {
                                for l in lines {
                                    let sev = if l.starts_with("WARN:") {
                                        LogSeverity::Warn
                                    } else {
                                        LogSeverity::Success
                                    };
                                    st.push_log(sev, l);
                                }
                                st.sync_universal_runtime_status();
                                st.status_banner = Some((
                                    format!("✓ Completed {id:?} action!"),
                                    true,
                                    Instant::now() + Duration::from_secs(7),
                                ));
                            }
                            Err(e) => {
                                st.push_log(LogSeverity::Error, format!("{id:?} failed: {e}"));
                                st.status_banner = Some((
                                    format!("✗ {id:?} failed: {e}"),
                                    false,
                                    Instant::now() + Duration::from_secs(8),
                                ));
                            }
                        }
                    });
                    request_repaint(hwnd);
                }
                LRESULT(0)
            }
            WM_APP_BG_INSTALL_DONE => {
                let outcome = bg_install_result_lock()
                    .lock()
                    .ok()
                    .and_then(|mut g| g.take());
                if let Some(BgInstallOutcome {
                    logs,
                    banner,
                    banner_ok,
                    perm_err_reason,
                    bogdy_nvprofile_dir,
                    trigger_gpu_dl,
                }) = outcome
                {
                    let dl_hit = with_app(|ctx| {
                        let mut st = ctx.ui.borrow_mut();
                        st.uni_install_busy = false;
                        for (sev, msg) in logs {
                            st.push_log(sev, msg);
                        }
                        if !st.is_elevated && st.admin_banner_reason.is_none()
                            && let Some(reason) = perm_err_reason
                        {
                            st.admin_banner_reason = Some(reason);
                        }
                        st.sync_universal_runtime_status();
                        st.status_banner =
                            Some((banner, banner_ok, Instant::now() + Duration::from_secs(8)));
                        if trigger_gpu_dl && !st.download.active && st.uni_paths.get(st.uni_runtime).is_some() {
                            use universal_ops::RuntimeTarget;
                            if st.hw.is_nvidia
                                && (matches!(st.uni_runtime, RuntimeTarget::Larp | RuntimeTarget::Vodka)
                                    || (st.uni_runtime == RuntimeTarget::Bogdy && !st.bogdy_amd_only_engine))
                                && !st.dlss5_ready
                            {
                                Some(HitId::BtnDlss5)
                            } else if st.hw.is_amd
                                && st.uni_runtime != RuntimeTarget::TrainerOnly
                                && st.uni_runtime != RuntimeTarget::Lmb
                                && !st.fsr_latest_ready
                            {
                                Some(HitId::BtnInstallFsr)
                            } else {
                                None
                            }
                        } else {
                            None
                        }
                    })
                    .flatten();
                    if let Some(bdir) = bogdy_nvprofile_dir {
                        let hwnd_raw = hwnd.0 as isize;
                        std::thread::spawn(move || {
                            let outcome = ops::run_bogdy_nvprofile_fix_elevated_and_wait(&bdir);
                            if let Ok(mut g) = bogdy_nvprofile_result_lock().lock() {
                                *g = Some(outcome);
                            }
                            unsafe {
                                let _ = PostMessageW(
                                    Some(HWND(hwnd_raw as *mut c_void)),
                                    WM_APP_BOGDY_NVPROFILE_DONE,
                                    WPARAM(0),
                                    LPARAM(0),
                                );
                            }
                        });
                    }
                    if let Some(hit) = dl_hit {
                        handle_click(hwnd, hit);
                    } else {
                        request_repaint(hwnd);
                    }
                }
                LRESULT(0)
            }
            WM_APP_BOGDY_NVPROFILE_DONE => {
                let outcome = bogdy_nvprofile_result_lock()
                    .lock()
                    .ok()
                    .and_then(|mut g| g.take());
                if let Some(res) = outcome {
                    with_app(|ctx| {
                        let mut st = ctx.ui.borrow_mut();
                        st.bogdy_nvprofile_ok = res.status;
                        if !res.ok && st.is_universal() && !st.is_elevated {
                            st.admin_banner_reason = Some(
                                "Administrator rights required to apply NVIDIA Driver Shader Heap (nvprofile)."
                                    .into(),
                            );
                        }
                        let sev = if res.ok {
                            LogSeverity::Success
                        } else {
                            LogSeverity::Warn
                        };
                        st.push_log(sev, res.message.clone());
                        st.status_banner = Some((
                            if res.ok {
                                "✓ NV Shader Heap Verified OK".into()
                            } else {
                                format!("⚠ {}", res.message)
                            },
                            res.ok,
                            Instant::now() + Duration::from_secs(8),
                        ));
                    });
                    request_repaint(hwnd);
                }
                LRESULT(0)
            }
            WM_APP_NVPROFILE_PROBE_DONE => {
                let outcome = nvprofile_probe_result_lock()
                    .lock()
                    .ok()
                    .and_then(|mut g| g.take());
                if let Some((rt, status)) = outcome {
                    with_app(|ctx| {
                        if let Ok(mut st) = ctx.ui.try_borrow_mut() {
                            match rt {
                                universal_ops::RuntimeTarget::Bogdy => {
                                    st.bogdy_nvprofile_ok = status;
                                }
                                universal_ops::RuntimeTarget::Lmb => {
                                    st.lmb_nvprofile_ok = status;
                                }
                                _ => {}
                            }
                        }
                    });
                    request_repaint(hwnd);
                }
                LRESULT(0)
            }
            WM_CTLCOLOREDIT => {
                let hdc = HDC(wparam.0 as *mut c_void);
                with_app(|ctx| unsafe {
                    let cur_theme = ctx
                        .ui
                        .try_borrow()
                        .map(|st| st.theme)
                        .unwrap_or_default();
                    let well_col = crate::ui_render::theme_well_color(cur_theme);
                    let brush = match cur_theme {
                        crate::ui_state::LauncherTheme::ObsidianBlue => ctx.brush_well_obsidian,
                        crate::ui_state::LauncherTheme::MonsterPlush => ctx.brush_well_plush,
                        crate::ui_state::LauncherTheme::ViceGlass => ctx.brush_well_vice,
                        crate::ui_state::LauncherTheme::CyberViolet => ctx.brush_well_cyber,
                    };
                    SetTextColor(hdc, COLORREF(theme::to_colorref(theme::TEXT_PRIMARY)));
                    SetBkColor(hdc, COLORREF(theme::to_colorref(well_col)));
                    LRESULT(brush.0 as isize)
                })
                .unwrap_or_else(|| unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) })
            }
            WM_DROPFILES => {
                let hdrop = wparam.0 as windows_sys::Win32::UI::Shell::HDROP;
                let mut buf = [0u16; 1024];
                let n = unsafe {
                    windows_sys::Win32::UI::Shell::DragQueryFileW(
                        hdrop,
                        0,
                        buf.as_mut_ptr(),
                        buf.len() as u32,
                    )
                };
                unsafe {
                    windows_sys::Win32::UI::Shell::DragFinish(hdrop);
                }
                if n > 0 {
                    let dropped = String::from_utf16_lossy(&buf[..n as usize]);
                    let dropped_path = PathBuf::from(&dropped);
                    let is_dll_drop = dropped_path.is_file()
                        && dropped_path.extension().and_then(|e| e.to_str()).is_some_and(
                            |ext| ext.eq_ignore_ascii_case("dll") || ext.eq_ignore_ascii_case("asi"),
                        );
                    if is_dll_drop {
                        match ops::validate_pe64_dll(&dropped_path) {
                            Ok(()) => {
                                with_app(|ctx| {
                                    let mut st = ctx.ui.borrow_mut();
                                    st.active_tab = NavTab::Standalone;
                                    st.refresh_standalone_procs();
                                    st.push_log(
                                        LogSeverity::Success,
                                        format!("Dropped standalone DLL: {}", dropped_path.display()),
                                    );
                                    st.custom_dll_path = Some(dropped_path);
                                });
                            }
                            Err(err) => {
                                with_app(|ctx| {
                                    ctx.ui.borrow_mut().push_log(
                                        LogSeverity::Error,
                                        format!("Dropped DLL rejected: {err}"),
                                    );
                                });
                            }
                        }
                        request_repaint(hwnd);
                        return LRESULT(0);
                    }
                    let (is_vodka, is_bogdy, is_lmb) = with_app(|ctx| {
                        let st = ctx.ui.borrow();
                        (st.is_vodka(), st.is_bogdy(), st.is_lmb())
                    })
                    .unwrap_or((false, false, false));
                    let display = if is_lmb {
                        ops::normalize_lmb_dir(&dropped_path)
                    } else if is_bogdy {
                        ops::normalize_bogdy_dir(&dropped_path)
                    } else if is_vodka {
                        ops::normalize_vodka_dir(&dropped_path)
                    } else {
                        ops::normalize_larp_dir(&dropped_path)
                    }
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or(dropped);
                    set_path_and_refresh(hwnd, &display);
                    with_app(|ctx| {
                        let mut st = ctx.ui.borrow_mut();
                        st.active_tab = NavTab::Dashboard;
                        let sev = if st.path_valid {
                            LogSeverity::Success
                        } else {
                            LogSeverity::Warn
                        };
                        st.push_log(sev, format!("Dropped folder: {display}"));
                    });
                    request_repaint(hwnd);
                }
                LRESULT(0)
            }
            WM_COMMAND => {
                let id = (wparam.0 & 0xFFFF) as i32;
                let code = ((wparam.0 >> 16) & 0xFFFF) as u32;
                if id == ID_EDIT_PATH && code == EN_CHANGE {
                    let (ignore, is_uni, edit_hwnd) = with_app(|ctx| {
                        (
                            ctx.updating_path.get(),
                            ctx.ui.borrow().is_universal(),
                            ctx.hwnd_edit_path,
                        )
                    })
                    .unwrap_or((true, false, HWND::default()));
                    if !ignore {
                        if is_uni {
                            let q = get_window_text(edit_hwnd);
                            with_app(|ctx| {
                                let mut st = ctx.ui.borrow_mut();
                                st.uni_search = q;
                                st.uni_scroll_y = 0;
                                if !st.uni_search.is_empty()
                                    && st.uni_tab != UniversalTab::Graphics
                                    && st.uni_tab != UniversalTab::Tuning
                                {
                                    st.uni_tab = UniversalTab::Graphics;
                                }
                            });
                            request_repaint(hwnd);
                        } else {
                            refresh_path_status(hwnd, None);
                        }
                    }
                }
                LRESULT(0)
            }
            WM_DESTROY => {
                with_app(|ctx| unsafe {
                    let _ = KillTimer(Some(hwnd), ANIM_TIMER_ID);
                    let _ = KillTimer(Some(hwnd), BANNER_TIMER_ID);
                    let _ = KillTimer(Some(hwnd), SCAN_TIMER_ID);
                    let _ = KillTimer(Some(hwnd), CLOSE_ON_PLAY_TIMER_ID);
                    let _ = DeleteObject(ctx.brush_well_obsidian.into());
                    let _ = DeleteObject(ctx.brush_well_plush.into());
                    let _ = DeleteObject(ctx.brush_well_vice.into());
                    let _ = DeleteObject(ctx.brush_well_cyber.into());
                    let _ = DeleteObject(ctx.font_mono.get().into());
                });
                unsafe { PostQuitMessage(0) };
                LRESULT(0)
            }
            _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
        }
    }

    fn compute_clamped_setup_window_size(
        hwnd: HWND,
        raw_scale: f32,
        base_w: i32,
        base_h: i32,
    ) -> (f32, i32, i32) {
        let mut scale = raw_scale.clamp(1.0, 2.0);
        unsafe {
            let hmon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
            let mut mi = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if GetMonitorInfoW(hmon, &mut mi).as_bool() {
                let work_w = (mi.rcWork.right - mi.rcWork.left).max(640) as f32;
                let work_h = (mi.rcWork.bottom - mi.rcWork.top).max(480) as f32;
                let max_scale_w = (work_w * 0.92) / base_w as f32;
                let max_scale_h = (work_h * 0.92) / base_h as f32;
                scale = scale.min(max_scale_w).min(max_scale_h).max(0.80);
            }
        }
        let phys_w = (base_w as f32 * scale).round() as i32;
        let phys_h = (base_h as f32 * scale).round() as i32;
        (scale, phys_w, phys_h)
    }

    pub fn run_gui(
        edition: ui_state::AppEdition,
        initial_arg: Option<PathBuf>,
        post_update_from: Option<String>,
        migrated_from_exe: Option<String>,
        cli_runtime_override: Option<universal_ops::RuntimeTarget>,
        cli_lang_override: Option<m0_mod_menu::config::Language>,
        cli_theme_override: Option<ui_state::LauncherTheme>,
    ) {
        unsafe {
            let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        }

        let mut hw = HardwareProfile::detect_basic();
        hw.probe_dxgi_now();

        let (initial_dir, mut initial_hk, initial_preset) = if edition.is_standalone_only() {
            (
                None,
                ops::load_standalone_settings(&hw),
                ops::PresetChoice::KeepCurrent,
            )
        } else {
            let is_vodka = edition.is_vodka();
            let is_bogdy = edition.is_bogdy();
            let is_lmb = edition.is_lmb();
            let dir = initial_arg
                .and_then(|p| {
                    if is_lmb {
                        ops::normalize_lmb_dir(&p)
                    } else if is_bogdy {
                        ops::normalize_bogdy_dir(&p)
                    } else if is_vodka {
                        ops::normalize_vodka_dir(&p)
                    } else {
                        ops::normalize_larp_dir(&p)
                    }
                })
                .or_else(|| {
                    if is_lmb {
                        ops::auto_detect_lmb_dir()
                    } else if is_bogdy {
                        ops::auto_detect_bogdy_dir()
                    } else if is_vodka {
                        ops::auto_detect_vodka_dir()
                    } else {
                        ops::auto_detect_larp_dir()
                    }
                });
            let mut hk = dir
                .as_deref()
                .map(|d| ops::load_hotkeys_from_larp(d, &hw))
                .unwrap_or_default();
            let has_cfg = dir
                .as_deref()
                .is_some_and(|d| d.join("M0ModMenu").join("M0Config.ini").is_file());
            if (!has_cfg || edition.is_universal())
                && let Some(saved_lang) = ops::load_saved_launcher_language()
            {
                hk.language = saved_lang;
            }
            let preset = dir
                .as_deref()
                .map(|d| {
                    if is_lmb {
                        ops::load_preset_from_lmb(d, &hw)
                    } else {
                        ops::load_preset_from_larp(d, &hw)
                    }
                })
                .unwrap_or(ops::PresetChoice::SmartBalanced);
            (dir, hk, preset)
        };
        if let Some(lang) = cli_lang_override {
            initial_hk.language = lang;
        }

        let mut ui_state = if edition.is_universal() {
            LauncherState::new_universal(
                hw,
                cli_runtime_override,
                initial_dir.clone(),
                initial_hk,
            )
        } else {
            LauncherState::new_with_edition(
                edition,
                hw,
                initial_dir.clone(),
                initial_hk,
                initial_preset,
            )
        };
        if let Some(t) = cli_theme_override {
            ui_state.theme = t;
        }
        ui_state.post_update_from = post_update_from.clone();
        if let Some(ref prev_exe) = migrated_from_exe {
            ui_state.migrated_from_exe = Some(prev_exe.clone());
            ui_state.push_log(
                LogSeverity::Success,
                format!("OTA migrated seamlessly from legacy {prev_exe} -> M0 Universal v{APP_VERSION}!"),
            );
        }
        let (win_base_w, win_base_h) = ui_state.window_size();
        let renderer = LauncherRenderer::new();

        unsafe {
            let hinst: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
            let class_name = match edition {
                ui_state::AppEdition::Universal => w!("M0ModMenuUniversalV3Wnd"),
                ui_state::AppEdition::TrainerOnly => w!("M0ModMenuViceGlassStandaloneWnd"),
                ui_state::AppEdition::VodkaBooster => w!("M0ModMenuViceGlassVodkaWnd"),
                ui_state::AppEdition::VictoryBogdyNvidia => w!("M0ModMenuViceGlassBogdyNvidiaWnd"),
                ui_state::AppEdition::LarpMoreBetter => w!("M0ModMenuViceGlassLmbWnd"),
                ui_state::AppEdition::LarpSetup => w!("M0ModMenuViceGlassSetupWnd"),
            };
            let app_icon = LoadIconW(Some(hinst), PCWSTR(1 as *const u16)).unwrap_or_default();
            let wc = WNDCLASSW {
                style: CS_HREDRAW | CS_VREDRAW | CS_DBLCLKS,
                lpfnWndProc: Some(wnd_proc),
                hInstance: hinst,
                hIcon: app_icon,
                hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                lpszClassName: class_name,
                ..Default::default()
            };
            RegisterClassW(&wc);

            // Frameless modern companion window: Universal edition supports native edge resize,
            // Aero Snap, and Maximize/Restore while keeping zero OS titlebar chrome via WM_NCCALCSIZE.
            let style = if edition.is_universal() {
                WS_POPUP | WS_THICKFRAME | WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_SYSMENU | WS_CLIPCHILDREN
            } else {
                WS_POPUP | WS_MINIMIZEBOX | WS_SYSMENU | WS_CLIPCHILDREN
            };
            let sx = (GetSystemMetrics(SM_CXSCREEN) - win_base_w) / 2;
            let sy = (GetSystemMetrics(SM_CYSCREEN) - win_base_h) / 2;

            let title_w = to_wide(&match edition {
                ui_state::AppEdition::Universal => format!(
                    "M0 Universal Launcher v{APP_VERSION} — All-in-One GTA VI Mod Platform"
                ),
                ui_state::AppEdition::TrainerOnly => format!(
                    "M0 Trainer Only v{APP_VERSION} — Universal GTA VI Trainer & Visuals Injector"
                ),
                ui_state::AppEdition::VodkaBooster => format!(
                    "M0 VODKA Booster v{APP_VERSION} — Auto-Tuning Booster, Picture Studio & Trainer"
                ),
                ui_state::AppEdition::VictoryBogdyNvidia => format!(
                    "M0 VIctory Bogdy NVIDIA v{APP_VERSION} — NVIDIA Booster, Streamline Shield & Direct Play"
                ),
                ui_state::AppEdition::LarpMoreBetter => format!(
                    "M0 LMB Launcher v{APP_VERSION} — larp-more-better v0.8.1"
                ),
                ui_state::AppEdition::LarpSetup => format!(
                    "M0 Mod Menu v{APP_VERSION} — Full Setup (Booster + Trainer)"
                ),
            });
            let hwnd = CreateWindowExW(
                WS_EX_APPWINDOW,
                class_name,
                PCWSTR(title_w.as_ptr()),
                style,
                sx.max(20),
                sy.max(20),
                win_base_w,
                win_base_h,
                None,
                None,
                Some(hinst),
                None,
            )
            .expect("CreateWindowExW setup");

            // Compute exact Per-Monitor DPI scale clamped safely inside the monitor work area
            // (prevents oversized Setup windows on 4K TVs / monitors at 200–300% Windows scaling!)
            let dpi = GetDpiForWindow(hwnd);
            let raw_scale = if dpi >= 96 {
                (dpi as f32 / 96.0).clamp(1.0, 2.0)
            } else {
                1.0
            };
            let (dpi_scale, phys_w, phys_h) =
                compute_clamped_setup_window_size(hwnd, raw_scale, win_base_w, win_base_h);
            let mut mi = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            let (cx, cy) = if GetMonitorInfoW(
                MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST),
                &mut mi,
            )
            .as_bool()
            {
                let wx = mi.rcWork.left + ((mi.rcWork.right - mi.rcWork.left) - phys_w) / 2;
                let wy = mi.rcWork.top + ((mi.rcWork.bottom - mi.rcWork.top) - phys_h) / 2;
                (wx.max(mi.rcWork.left + 8), wy.max(mi.rcWork.top + 8))
            } else {
                (
                    ((GetSystemMetrics(SM_CXSCREEN) - phys_w) / 2).max(20),
                    ((GetSystemMetrics(SM_CYSCREEN) - phys_h) / 2).max(20),
                )
            };
            let _ = SetWindowPos(
                hwnd,
                None,
                cx,
                cy,
                phys_w,
                phys_h,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );

            // Enable Windows 11 dark mode, rounded corners + native drop shadow, and subtle backdrop hint
            let dark: i32 = 1;
            let _ = DwmSetWindowAttribute(hwnd, 20, (&raw const dark).cast(), 4);
            let corner_round: i32 = 2; // DWMWCP_ROUND
            let _ = DwmSetWindowAttribute(hwnd, 33, (&raw const corner_round).cast(), 4);
            let mica_backdrop: i32 = 2; // DWMSBT_MAINWINDOW (best-effort Win11)
            let _ = DwmSetWindowAttribute(hwnd, 38, (&raw const mica_backdrop).cast(), 4);

            // Accept folder drag-and-drop onto window
            windows_sys::Win32::UI::Shell::DragAcceptFiles(hwnd.0, 1);

            let brush_well_obsidian = CreateSolidBrush(COLORREF(theme::to_colorref(
                crate::ui_render::theme_well_color(ui_state::LauncherTheme::ObsidianBlue),
            )));
            let brush_well_plush = CreateSolidBrush(COLORREF(theme::to_colorref(
                crate::ui_render::theme_well_color(ui_state::LauncherTheme::MonsterPlush),
            )));
            let brush_well_vice = CreateSolidBrush(COLORREF(theme::to_colorref(
                crate::ui_render::theme_well_color(ui_state::LauncherTheme::ViceGlass),
            )));
            let brush_well_cyber = CreateSolidBrush(COLORREF(theme::to_colorref(
                crate::ui_render::theme_well_color(ui_state::LauncherTheme::CyberViolet),
            )));
            let font_mono = make_mono_font(dpi_scale);

            // Single borderless dark native EDIT control for crisp typing/copy-paste of the Larp path
            let hwnd_edit_path = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("EDIT"),
                w!(""),
                WS_CHILD | WS_VISIBLE | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
                (PATH_EDIT_X as f32 * dpi_scale).round() as i32,
                (PATH_EDIT_Y as f32 * dpi_scale).round() as i32,
                (PATH_EDIT_W as f32 * dpi_scale).round() as i32,
                (PATH_EDIT_H as f32 * dpi_scale).round() as i32,
                Some(hwnd),
                Some(HMENU(ID_EDIT_PATH as isize as *mut c_void)),
                Some(hinst),
                None,
            )
            .expect("path edit");

            let _ = SendMessageW(
                hwnd_edit_path,
                WM_SETFONT,
                Some(WPARAM(font_mono.0 as usize)),
                Some(LPARAM(1)),
            );

            ui_state.refresh_standalone_procs();
            if !edition.is_standalone_only()
                && !ui_state.path_valid
                && ui_state.standalone_procs.iter().any(|p| p.is_known_port)
            {
                ui_state.active_tab = NavTab::Standalone;
                ui_state.nav_pill_y = 1.0;
            }
            let init_path_text = ui_state.larp_path_text.clone();
            APP.with(|cell| {
                let _ = cell.set(AppContext {
                    hwnd_edit_path,
                    brush_well_obsidian,
                    brush_well_plush,
                    brush_well_vice,
                    brush_well_cyber,
                    font_mono: Cell::new(font_mono),
                    dpi_scale: Cell::new(dpi_scale),
                    updating_path: Cell::new(false),
                    tracking_mouse: Cell::new(false),
                    mouse_captured: Cell::new(false),
                    press_pos: Cell::new((0, 0)),
                    last_edit_geom: Cell::new(None),
                    timer_active: Cell::new(false),
                    banner_timer_active: Cell::new(false),
                    scan_timer_active: Cell::new(false),
                    ui: RefCell::new(ui_state),
                    renderer: RefCell::new(renderer),
                    pad_poller: RefCell::new(m0_mod_menu::gamepad::GamepadPoller::new()),
                    pad_capture: RefCell::new(m0_mod_menu::gamepad::PadCaptureState::new()),
                    pad_cap_active_slot: Cell::new(0),
                });
            });

            if edition.is_universal() || edition.is_standalone_only() {
                sync_path_edit_visibility(hwnd);
                sync_scan_timer(hwnd);
                request_repaint(hwnd);
            } else {
                if !init_path_text.is_empty() {
                    with_app(|ctx| ctx.updating_path.set(true));
                    set_window_text(hwnd_edit_path, &init_path_text);
                    with_app(|ctx| ctx.updating_path.set(false));
                }
                refresh_path_status(hwnd, Some(init_path_text));
            }

            if let Some(prev_ver) = post_update_from {
                // Newly relaunched after self-update: auto-sync dxgi.dll + trainer DB if
                // M0 is already installed and the host is closed (loop-proof: skip re-check!).
                let sync_res = with_app(|ctx| {
                    let mut st = ctx.ui.borrow_mut();
                    st.update_state = UpdateState::UpToDate {
                        latest_tag: format!("v{APP_VERSION}"),
                    };
                    let host_running = if st.is_lmb() {
                        ops::is_lmb_running()
                    } else if st.is_bogdy() {
                        ops::is_bogdy_running()
                    } else if st.is_vodka() {
                        ops::is_vodka_running()
                    } else {
                        ops::is_larp_running()
                    };
                    let host_name = if st.is_lmb() {
                        "LarpMoreBetter"
                    } else if st.is_bogdy() {
                        "VIctory Bogdy"
                    } else if st.is_vodka() {
                        "VODKA"
                    } else {
                        "Larp"
                    };
                    if st.path_valid && st.already_installed && !host_running {
                        let p = PathBuf::from(st.larp_path_text.trim());
                        let hk = st.current_hotkeys();
                        let res = if st.is_lmb() {
                            ops::install_m0_lmb(&p, &st.hw, hk, ops::PresetChoice::KeepCurrent)
                        } else if st.is_bogdy() {
                            ops::install_m0_bogdy(&p, &st.hw, hk)
                        } else if st.is_vodka() {
                            ops::install_m0_vodka(&p, &st.hw, hk)
                        } else {
                            ops::install_m0(&p, &st.hw, hk)
                        };
                        match res {
                            Ok(lines) => {
                                for l in lines {
                                    st.push_log(LogSeverity::Success, l);
                                }
                                st.status_banner = Some((
                                    format!(
                                        "✓ Auto-updated M0 (v{prev_ver} → v{APP_VERSION}) & synced {host_name}!"
                                    ),
                                    true,
                                    Instant::now() + Duration::from_secs(10),
                                ));
                                true
                            }
                            Err(e) => {
                                st.push_log(
                                    LogSeverity::Warn,
                                    format!("Updated launcher to v{APP_VERSION}; {host_name} sync note: {e}"),
                                );
                                st.status_banner = Some((
                                    format!(
                                        "✓ Updated to v{APP_VERSION}! Click UPDATE M0 to sync {host_name}."
                                    ),
                                    true,
                                    Instant::now() + Duration::from_secs(10),
                                ));
                                false
                            }
                        }
                    } else if st.path_valid && st.already_installed && host_running {
                        st.push_log(
                            LogSeverity::Success,
                            format!(
                                "Updated launcher (v{prev_ver} → v{APP_VERSION}). Close {host_name} & click UPDATE M0 to sync dxgi.dll."
                            ),
                        );
                        st.status_banner = Some((
                            format!(
                                "✓ Updated to v{APP_VERSION}! Close {host_name} & click UPDATE M0."
                            ),
                            true,
                            Instant::now() + Duration::from_secs(10),
                        ));
                        false
                    } else {
                        st.push_log(
                            LogSeverity::Success,
                            format!("Auto-updated M0 Mod Menu Setup (v{prev_ver} → v{APP_VERSION})!"),
                        );
                        st.status_banner = Some((
                            format!(
                                "✓ Auto-updated M0 Mod Menu Setup (v{prev_ver} → v{APP_VERSION})!"
                            ),
                            true,
                            Instant::now() + Duration::from_secs(10),
                        ));
                        false
                    }
                })
                .unwrap_or(false);
                if sync_res {
                    refresh_path_status(hwnd, None);
                } else {
                    request_repaint(hwnd);
                }
            } else if initial_hk.auto_check_updates {
                // Start non-blocking background GitHub Releases update check if enabled
                trigger_github_update_check(hwnd);
                if edition.is_universal() {
                    trigger_port_upstream_checks(hwnd, None);
                }
            } else if edition.is_universal() {
                // Still kick off non-blocking upstream port checks for detected builds.
                trigger_port_upstream_checks(hwnd, None);
            }
            if edition.is_universal() {
                let init_probe = with_app(|ctx| {
                    let st = ctx.ui.try_borrow().ok()?;
                    if !st.hw.is_nvidia {
                        return None;
                    }
                    match st.uni_runtime {
                        universal_ops::RuntimeTarget::Bogdy if st.bogdy_nvprofile_ok.is_none() => {
                            st.uni_paths.bogdy.clone().map(|d| (st.uni_runtime, d))
                        }
                        universal_ops::RuntimeTarget::Lmb if st.lmb_nvprofile_ok.is_none() => {
                            st.uni_paths.lmb.clone().map(|d| (st.uni_runtime, d))
                        }
                        _ => None,
                    }
                })
                .flatten();
                if let Some((rt, dir)) = init_probe {
                    spawn_async_nvprofile_probe(hwnd, rt, dir);
                }
            }

            let _ = ShowWindow(hwnd, SW_SHOW);
            let _ = UpdateWindow(hwnd);

            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
                if msg.message == WM_KEYDOWN || msg.message == WM_SYSKEYDOWN {
                    let vk = msg.wParam.0 as u32;
                    if is_capturing_hotkey() {
                        handle_captured_key(hwnd, vk);
                        continue;
                    }
                    // Escape dismisses Uninstall Modal or Activity Log drawer cleanly
                    if vk == 0x1B {
                        let dismissed = with_app(|ctx| {
                            let mut st = ctx.ui.borrow_mut();
                            if st.confirm_uninstall_open || st.confirm_uninstall_launcher_open {
                                st.confirm_uninstall_open = false;
                                st.confirm_uninstall_launcher_open = false;
                                true
                            } else if st.log_drawer_open {
                                st.log_drawer_open = false;
                                true
                            } else {
                                false
                            }
                        })
                        .unwrap_or(false);
                        if dismissed {
                            request_repaint(hwnd);
                            continue;
                        }
                    }
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }
}

fn expected_port_files_hint(rt: universal_ops::RuntimeTarget) -> &'static str {
    match rt {
        universal_ops::RuntimeTarget::Larp => "bin\\larp.exe or larp.exe",
        universal_ops::RuntimeTarget::Vodka => "vodka.exe or vodka-continued.exe",
        universal_ops::RuntimeTarget::Bogdy => "victory-amd.exe or victory-bogdy.exe",
        universal_ops::RuntimeTarget::Lmb => {
            "larp-launcher.exe, tools\\larp_runtime.dll, larp.exe, or bin\\larp.exe"
        }
        universal_ops::RuntimeTarget::Tequila => "tequila.exe or native\\tequila-native.exe",
        universal_ops::RuntimeTarget::Suspect => {
            "Suspect-Launcher.exe, native\\Suspect-Native-*.exe, or classic\\suspect-classic.exe"
        }
        universal_ops::RuntimeTarget::Mandy => "mandy-launcher.exe, leonida.exe, or Mandy.exe",
        universal_ops::RuntimeTarget::Leila => "leila.exe or Leila.V*.exe",
        universal_ops::RuntimeTarget::Cnf => "bin\\cnf.exe or cnf.exe",
        universal_ops::RuntimeTarget::TrainerOnly => "no folder required",
    }
}

#[cfg(test)]
mod app_launch_guard_tests {
    use super::{
        LAUNCH_DEBOUNCE_MS, check_launch_single_flight, ensure_active_port_m0_installed_for_play,
        map_quick_launch_dock_target, resolve_rate_limit_fallback_url,
        should_auto_check_port_on_select,
    };
    use crate::{
        ops,
        ui_state::LauncherState,
        universal_ops::{PortUpdateState, RuntimeTarget},
    };
    use m0_mod_menu::config::HardwareProfile;
    use std::time::{Duration, Instant};

    #[test]
    fn launch_single_flight_debounce_blocks_rapid_double_clicks_and_allows_after_cooldown() {
        let t0 = Instant::now();
        assert!(check_launch_single_flight(None, t0).is_ok());
        assert!(check_launch_single_flight(Some(t0), t0 + Duration::from_millis(250)).is_err());
        assert!(
            check_launch_single_flight(Some(t0), t0 + Duration::from_millis(LAUNCH_DEBOUNCE_MS - 1))
                .is_err()
        );
        assert!(
            check_launch_single_flight(Some(t0), t0 + Duration::from_millis(LAUNCH_DEBOUNCE_MS))
                .is_ok()
        );
    }

    #[test]
    fn quick_launch_popover_maps_series_x_and_series_s_targets_cleanly() {
        assert_eq!(map_quick_launch_dock_target(0), 1); // Series X
        assert_eq!(map_quick_launch_dock_target(1), 0); // Series S
    }

    #[test]
    fn round13_auto_check_on_select_and_rate_limit_fallback_url() {
        assert!(should_auto_check_port_on_select(
            RuntimeTarget::Suspect,
            &PortUpdateState::Idle
        ));
        assert!(should_auto_check_port_on_select(
            RuntimeTarget::Vodka,
            &PortUpdateState::Idle
        ));
        assert!(!should_auto_check_port_on_select(
            RuntimeTarget::Suspect,
            &PortUpdateState::Checking
        ));
        assert!(should_auto_check_port_on_select(
            RuntimeTarget::Larp,
            &PortUpdateState::Idle
        ));
        assert!(should_auto_check_port_on_select(
            RuntimeTarget::Cnf,
            &PortUpdateState::Idle
        ));
        assert!(should_auto_check_port_on_select(
            RuntimeTarget::Lmb,
            &PortUpdateState::Idle
        ));
        assert!(!should_auto_check_port_on_select(
            RuntimeTarget::TrainerOnly,
            &PortUpdateState::Idle
        ));

        let custom = resolve_rate_limit_fallback_url(
            RuntimeTarget::Vodka,
            "https://git.gtahub.st/ClemEsBot1/vodka-continued/releases/tag/v1.1.5",
        );
        assert!(custom.contains("vodka-continued/releases"));
        let fallback = resolve_rate_limit_fallback_url(RuntimeTarget::Vodka, "   ");
        assert!(fallback.starts_with("https://git.gtahub.st/"));
    }

    #[test]
    fn round15_auto_install_on_play_installs_once_and_preserves_stock_clean() {
        let tmp = std::env::temp_dir().join(format!("m0_r15_auto_play_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let lmb = tmp.join("LarpMoreBetter");
        std::fs::create_dir_all(lmb.join("bin")).unwrap();
        std::fs::write(lmb.join("bin").join("larp.exe"), b"MZdummy").unwrap();
        let stock_toml = "[meta]\nconsole = \"series-x\"\n[graphics]\nupscaler = \"taa\"\n";
        std::fs::write(lmb.join("lmb.toml"), stock_toml).unwrap();

        let hw = HardwareProfile::default();
        let hk = ops::HotkeySettings::default();
        let mut st = LauncherState::new_universal(
            hw,
            Some(RuntimeTarget::Lmb),
            Some(lmb.clone()),
            hk,
        );
        st.uni_paths.lmb = Some(lmb.clone());
        st.uni_stock_zero_intervention = true;
        st.selected_preset = ops::PresetChoice::StockClean;

        // First call installs M0 into LMB cleanly without rewriting stock lmb.toml.
        assert_eq!(
            ensure_active_port_m0_installed_for_play(&mut st, RuntimeTarget::Lmb, &lmb),
            Ok(true)
        );
        assert!(lmb.join("mods").join("M0ModMenu.dll").is_file());
        assert!(lmb.join("M0ModMenu").join("trainer").join("rvas.json").is_file());
        assert!(lmb.join("M0ModMenu").join("trainer").join("names.json").is_file());
        assert_eq!(
            std::fs::read_to_string(lmb.join("lmb.toml")).unwrap(),
            stock_toml,
            "StockClean auto-install must NOT modify lmb.toml"
        );
        assert!(st.uni_installed[RuntimeTarget::Lmb.port_index().unwrap()]);

        // Second call sees current embedded bytes and skips disk writes completely.
        assert_eq!(
            ensure_active_port_m0_installed_for_play(&mut st, RuntimeTarget::Lmb, &lmb),
            Ok(false)
        );

        // TrainerOnly never installs into a folder.
        assert_eq!(
            ensure_active_port_m0_installed_for_play(&mut st, RuntimeTarget::TrainerOnly, &lmb),
            Ok(false)
        );

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn moonshot_auto_install_on_play_works_without_bin_larp_exe_and_preserves_toml() {
        let tmp = std::env::temp_dir().join(format!("m0_moonshot_play_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let lmb = tmp.join("LarpMoreBetter");
        std::fs::create_dir_all(lmb.join("tools")).unwrap();
        std::fs::write(lmb.join("larp-launcher.exe"), b"MZ").unwrap();
        std::fs::write(
            lmb.join("release-manifest.json"),
            r#"{"package_format":"moonshot-v1","version":"0.9.1"}"#,
        )
        .unwrap();
        std::fs::write(lmb.join("tools").join("larp_runtime.dll"), b"MZ").unwrap();
        let stock_toml = "[meta]\nconsole = \"series-x\"\n[graphics]\nupscaler = \"taa\"\n";
        std::fs::write(lmb.join("lmb.toml"), stock_toml).unwrap();

        let hw = HardwareProfile::default();
        let hk = ops::HotkeySettings::default();
        let mut st = LauncherState::new_universal(
            hw,
            Some(RuntimeTarget::Lmb),
            Some(lmb.clone()),
            hk,
        );
        st.uni_paths.lmb = Some(lmb.clone());
        st.uni_stock_zero_intervention = true;
        st.selected_preset = ops::PresetChoice::StockClean;
        assert_eq!(
            ensure_active_port_m0_installed_for_play(&mut st, RuntimeTarget::Lmb, &lmb),
            Ok(true)
        );
        assert!(lmb.join("mods").join("M0ModMenu.dll").is_file());
        assert_eq!(
            std::fs::read_to_string(lmb.join("lmb.toml")).unwrap(),
            stock_toml
        );
        assert!(!lmb.join("options.ini").exists());
        assert_eq!(
            ensure_active_port_m0_installed_for_play(&mut st, RuntimeTarget::Lmb, &lmb),
            Ok(false)
        );

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn multiclick_capture_release_does_not_drop_click() {
        use super::resolve_mouse_up_click;
        use crate::ui_state::{HitId, UiRect, UniversalTab};

        let nav_rc = UiRect::new(10, 80, 56, 48);
        let nav_hit = HitId::UniNav(UniversalTab::Graphics);

        // Normal single click on exact hit
        assert_eq!(
            resolve_mouse_up_click(nav_hit, nav_hit, 30, 100, (30, 100), Some(nav_rc)),
            nav_hit
        );

        // Rapid double/triple click with small hand jitter (<= 6px slop)
        assert_eq!(
            resolve_mouse_up_click(HitId::None, nav_hit, 35, 105, (30, 100), Some(nav_rc)),
            nav_hit
        );

        // Slight overshoot still within +4px expanded hit rect
        assert_eq!(
            resolve_mouse_up_click(HitId::None, nav_hit, 69, 100, (30, 100), Some(nav_rc)),
            nav_hit
        );

        // Dragged completely outside both slop and rect -> cancelled cleanly
        assert_eq!(
            resolve_mouse_up_click(HitId::None, nav_hit, 200, 300, (30, 100), Some(nav_rc)),
            HitId::None
        );

        // External capture loss cleared pressed_id -> never misfires
        assert_eq!(
            resolve_mouse_up_click(nav_hit, HitId::None, 30, 100, (30, 100), Some(nav_rc)),
            HitId::None
        );

        // Non-interactive hit (TitleDrag / ModalBackdrop) never triggers slop fallback
        assert_eq!(
            resolve_mouse_up_click(HitId::None, HitId::TitleDrag, 30, 100, (30, 100), None),
            HitId::None
        );
    }
}

