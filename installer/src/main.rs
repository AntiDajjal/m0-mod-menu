//! M0 Mod Menu Setup — Native Windows GUI Installer, Preset Selector, Direct Game Launcher,
//! Keybind Configurator & GitHub Updater (`M0-Mod-Menu-Setup.exe`).
//!
//! Zero external `.cmd`, `.ps1`, or `.sh` scripts required:
//! - Self-contained single `.exe` embedding transparent `dxgi.dll`, `rvas.json`, and `names.json`.
//! - Live hardware auto-detection preview right inside the installer (GPU, VRAM, CPU, RAM, Hz).
//! - Built-in Performance Preset selector (Auto-Tune, Max FPS Series S, Series X Balanced, Max RT 2K/4K, Stock Clean).
//! - Direct `▶ LAUNCH SERIES X` and `▶ LAUNCH SERIES S` Open Game buttons (plus normal `series-x.cmd` / `series-s.cmd` support).
//! - Built-in GitHub Releases auto-update check (`AntiDajjal/m0-mod-menu`) via native WinHTTP.
//! - Interactive click-to-bind Hotkey Configurator (Menu, GTA VI Trainer, Waypoint Teleport) saved to `M0Config.ini`.
//! - Auto-detects `Larp\` folder, supports modern Windows `Browse...` dialog & Drag-and-Drop.
//! - Also supports silent CLI flags: `--install "<path>" [--preset <name>] [--menu-key K] [--trainer-key K] [--waypoint-key K] [--no-auto-update]`, `--preset "<path>" <name>`, `--download-dlss5 "<path>"`, and `--uninstall "<path>" [--purge]`.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ops;

use std::path::PathBuf;
use std::sync::OnceLock;

use m0_mod_menu::config::{
    HardwareProfile, is_safe_hotkey_vk, parse_hotkey_name, vk_display_name,
};
use m0_mod_menu::updater::{self, UpdateState};

const M0_BADGE_RAW: &[u8] = include_bytes!("../../assets/m0_badge_52.bin");
const M0_BADGE_SZ: i32 = 52;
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
                return Err("Missing value after --preset (valid: auto, max-fps, series-x, max-rt-x-2k, max-rt-s-2k, max-rt-x-4k, max-rt-s-4k, stock)".into());
            };
            let Some(choice) = ops::PresetChoice::from_cli(val) else {
                return Err(format!(
                    "Unknown preset '{val}' (valid: auto, max-fps, series-x, max-rt-x-2k, max-rt-s-2k, max-rt-x-4k, max-rt-s-4k, stock)"
                ));
            };
            return Ok(Some(choice));
        }
        i += 1;
    }
    Ok(None)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();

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
        match ops::install_m0(&p, &hw, hk) {
            Ok(lines) => {
                for l in lines {
                    println!("[M0] {l}");
                }
                if let Some(preset) = cli_preset
                    && preset != ops::PresetChoice::KeepCurrent
                {
                    match ops::apply_preset_to_larp(&p, &hw, hk, preset) {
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
                "[M0 ERROR] Unknown preset '{}' (valid: auto, max-fps, series-x, max-rt-x-2k, max-rt-s-2k, max-rt-x-4k, max-rt-s-4k, stock)",
                args[3]
            );
            std::process::exit(1);
        };
        let mut hw = HardwareProfile::detect_basic();
        hw.probe_dxgi_now();
        let mut hk = ops::normalize_larp_dir(&p)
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
        }
        match ops::apply_preset_to_larp(&p, &hw, hk, preset) {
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
        match ops::uninstall_m0(&p, purge) {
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

    // Optional drag-and-drop onto M0-Mod-Menu-Setup.exe icon
    let initial_arg = args.get(1).map(PathBuf::from);
    #[cfg(windows)]
    win_gui::run_gui(initial_arg);
}

#[cfg(windows)]
mod win_gui {
    use super::*;
    use std::cell::{Cell, OnceCell};
    use std::ffi::c_void;
    use std::sync::Mutex;

    use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
    use windows::Win32::Graphics::Gdi::*;
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
        CoTaskMemFree, CoUninitialize,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::Controls::{DRAWITEMSTRUCT, ODS_SELECTED};
    use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
    use windows::Win32::UI::Shell::{
        FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, FileOpenDialog, IFileOpenDialog, SIGDN_FILESYSPATH,
    };
    use windows::Win32::UI::WindowsAndMessaging::*;
    use windows::core::{PCWSTR, w};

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

    static DLSS5_PROGRESS: OnceLock<Mutex<(String, String)>> = OnceLock::new();
    static DLSS5_RESULT: OnceLock<Mutex<Option<Result<Vec<String>, String>>>> = OnceLock::new();

    fn dlss5_progress_lock() -> &'static Mutex<(String, String)> {
        DLSS5_PROGRESS.get_or_init(|| Mutex::new((String::new(), String::new())))
    }

    fn dlss5_result_lock() -> &'static Mutex<Option<Result<Vec<String>, String>>> {
        DLSS5_RESULT.get_or_init(|| Mutex::new(None))
    }

    const ID_EDIT_PATH: i32 = 101;
    const ID_BTN_BROWSE: i32 = 102;
    const ID_BTN_INSTALL: i32 = 103;
    const ID_BTN_UNINSTALL: i32 = 104;
    const ID_CHK_PURGE: i32 = 105;
    const ID_EDIT_LOG: i32 = 106;
    const ID_BTN_UPDATE: i32 = 107;
    const ID_BTN_KEY_MENU: i32 = 108;
    const ID_BTN_KEY_TRAINER: i32 = 109;
    const ID_BTN_KEY_WAYPOINT: i32 = 110;
    const ID_BTN_SAVE_KEYS: i32 = 111;
    const ID_CHK_AUTO_UPD: i32 = 112;
    const ID_BTN_IMPORT_DLSS5: i32 = 113;
    const ID_BTN_PRESET_PREV: i32 = 114;
    const ID_BTN_PRESET_NAME: i32 = 115;
    const ID_BTN_PRESET_NEXT: i32 = 116;
    const ID_BTN_PRESET_APPLY: i32 = 117;
    const ID_BTN_LAUNCH_X: i32 = 118;
    const ID_BTN_LAUNCH_S: i32 = 119;

    const WIN_W: i32 = 640;
    const WIN_H: i32 = 796;

    const BG_DARK: u32 = 0x0018_0E0B; // RGB(11, 14, 24)
    const CARD_DARK: u32 = 0x0026_1712; // RGB(18, 23, 38)
    const INPUT_DARK: u32 = 0x0020_140F; // RGB(15, 20, 32)
    const TEXT_MAIN: u32 = 0x00FF_F4EA; // RGB(234, 244, 255)
    const TEXT_DIM: u32 = 0x00C8_B29C; // RGB(156, 178, 200)
    const ACCENT_CYAN: u32 = 0x00FF_E018; // RGB(24, 224, 255)
    const ACCENT_PINK: u32 = 0x008E_1ADE; // RGB(222, 26, 142)
    const ACCENT_GREEN: u32 = 0x009E_F248; // RGB(72, 242, 158)
    const ACCENT_AMBER: u32 = 0x004A_C6FF; // RGB(255, 198, 74)

    /// Reentrancy-proof GUI state: immutable handles + `Cell<T>` flags (ZERO `RefCell` borrows!).
    struct AppState {
        hw: HardwareProfile,
        hwnd_edit_path: HWND,
        hwnd_chk_auto_upd: HWND,
        hwnd_chk_purge: HWND,
        hwnd_edit_log: HWND,
        hwnd_btn_install: HWND,
        hwnd_btn_import_dlss5: HWND,
        hwnd_btn_uninstall: HWND,
        hwnd_btn_update: HWND,
        hwnd_btn_key_menu: HWND,
        hwnd_btn_key_trainer: HWND,
        hwnd_btn_key_waypoint: HWND,
        hwnd_btn_save_keys: HWND,
        hwnd_btn_preset_name: HWND,
        hwnd_btn_preset_apply: HWND,
        hwnd_btn_launch_x: HWND,
        hwnd_btn_launch_s: HWND,
        brush_bg: HBRUSH,
        brush_input: HBRUSH,
        font_title: HFONT,
        font_bold: HFONT,
        font_ui: HFONT,
        font_mono: HFONT,
        font_small: HFONT,
        path_valid: Cell<bool>,
        already_installed: Cell<bool>,
        dlss5_ready: Cell<bool>,
        dlss5_downloading: Cell<bool>,
        updating_path: Cell<bool>,
        open_vk: Cell<u32>,
        trainer_vk: Cell<u32>,
        waypoint_vk: Cell<u32>,
        selected_preset: Cell<ops::PresetChoice>,
        preset_dirty: Cell<bool>,
        /// `0` = idle, `1` = capturing Menu key, `2` = Trainer key, `3` = Waypoint key.
        capturing_slot: Cell<u8>,
        last_loaded_dir: Mutex<Option<PathBuf>>,
    }

    thread_local! {
        static APP: OnceCell<AppState> = const { OnceCell::new() };
    }

    fn with_app<R>(f: impl FnOnce(&AppState) -> R) -> Option<R> {
        APP.with(|cell| cell.get().map(f))
    }

    fn is_capturing_hotkey() -> bool {
        with_app(|st| st.capturing_slot.get() != 0).unwrap_or(false)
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

    fn get_checkbox(hwnd: HWND) -> bool {
        unsafe {
            SendMessageW(hwnd, BM_GETCHECK, Some(WPARAM(0)), Some(LPARAM(0))).0 != 0
        }
    }

    fn set_checkbox(hwnd: HWND, checked: bool) {
        unsafe {
            let _ = SendMessageW(
                hwnd,
                BM_SETCHECK,
                Some(WPARAM(usize::from(checked))),
                Some(LPARAM(0)),
            );
        }
    }

    fn current_hotkeys(st: &AppState) -> ops::HotkeySettings {
        ops::HotkeySettings {
            open_vk: st.open_vk.get(),
            trainer_vk: st.trainer_vk.get(),
            waypoint_vk: st.waypoint_vk.get(),
            auto_check_updates: get_checkbox(st.hwnd_chk_auto_upd),
        }
    }

    fn refresh_hotkey_buttons(hwnd: HWND) {
        with_app(|st| {
            let cap = st.capturing_slot.get();
            let menu_lbl = if cap == 1 {
                "Menu: Press key...".to_owned()
            } else {
                format!("Menu: {}", vk_display_name(st.open_vk.get()))
            };
            let trainer_lbl = if cap == 2 {
                "Trainer: Press key...".to_owned()
            } else {
                format!("Trainer: {}", vk_display_name(st.trainer_vk.get()))
            };
            let wp_lbl = if cap == 3 {
                "Waypoint: Press key...".to_owned()
            } else {
                format!("Waypoint: {}", vk_display_name(st.waypoint_vk.get()))
            };

            set_window_text(st.hwnd_btn_key_menu, &menu_lbl);
            set_window_text(st.hwnd_btn_key_trainer, &trainer_lbl);
            set_window_text(st.hwnd_btn_key_waypoint, &wp_lbl);

            unsafe {
                let _ = InvalidateRect(Some(st.hwnd_btn_key_menu), None, false);
                let _ = InvalidateRect(Some(st.hwnd_btn_key_trainer), None, false);
                let _ = InvalidateRect(Some(st.hwnd_btn_key_waypoint), None, false);
                let _ = InvalidateRect(Some(st.hwnd_btn_save_keys), None, false);
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
        });
    }

    fn refresh_preset_ui(hwnd: HWND) {
        with_app(|st| {
            let preset = st.selected_preset.get();
            let dirty = st.preset_dirty.get();
            let name_txt = preset.name();
            if get_window_text(st.hwnd_btn_preset_name) != name_txt {
                set_window_text(st.hwnd_btn_preset_name, name_txt);
            }
            let apply_txt = if dirty { "Apply Preset *" } else { "Apply Preset" };
            if get_window_text(st.hwnd_btn_preset_apply) != apply_txt {
                set_window_text(st.hwnd_btn_preset_apply, apply_txt);
            }
            unsafe {
                let _ = InvalidateRect(Some(st.hwnd_btn_preset_name), None, false);
                let _ = InvalidateRect(Some(st.hwnd_btn_preset_apply), None, false);
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
        });
    }

    fn refresh_update_button() {
        let state = updater::current_state();
        let label = match &state {
            UpdateState::Idle => "Check GitHub Updates".to_owned(),
            UpdateState::Checking => "Checking GitHub...".to_owned(),
            UpdateState::UpToDate { latest_tag } => format!("Up to date ({latest_tag})"),
            UpdateState::UpdateAvailable { latest_tag, .. } => format!("Update {latest_tag}!"),
            UpdateState::Offline(_) => "Check Updates (Offline)".to_owned(),
        };
        with_app(|st| {
            set_window_text(st.hwnd_btn_update, &label);
            unsafe {
                let _ = InvalidateRect(Some(st.hwnd_btn_update), None, false);
            }
        });
    }

    fn trigger_github_update_check(hwnd: HWND) {
        let hwnd_raw = hwnd.0 as usize;
        with_app(|st| {
            set_window_text(st.hwnd_btn_update, "Checking GitHub...");
            unsafe {
                let _ = InvalidateRect(Some(st.hwnd_btn_update), None, false);
            }
        });
        updater::spawn_check_with_callback(move |_state| {
            unsafe {
                let _ = PostMessageW(
                    Some(HWND(hwnd_raw as *mut c_void)),
                    WM_APP_UPDATE_DONE,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
        });
    }

    fn handle_captured_key(hwnd: HWND, vk: u32) {
        let slot = with_app(|st| st.capturing_slot.get()).unwrap_or(0);
        if slot == 0 {
            return;
        }
        // Escape cancels key capture cleanly
        if vk == 0x1B {
            with_app(|st| st.capturing_slot.set(0));
            refresh_hotkey_buttons(hwnd);
            return;
        }
        // Ignore pure modifier keys until actual key is pressed
        if matches!(vk, 0x10..=0x12 | 0xA0..=0xA5 | 0x5B | 0x5C) {
            return;
        }

        // Backspace or Delete disables Waypoint hotkey (sets to Off = 0x00)
        if slot == 3 && matches!(vk, 0x08 | 0x2E) {
            with_app(|st| {
                st.waypoint_vk.set(0x00);
                st.capturing_slot.set(0);
                set_window_text(
                    st.hwnd_edit_log,
                    "Waypoint Teleport hotkey set to [Off]. Click 'Save Keys' or 'INSTALL / UPDATE M0' to write M0Config.ini.",
                );
            });
            refresh_hotkey_buttons(hwnd);
            return;
        }

        if !is_safe_hotkey_vk(vk, slot == 3) {
            let name = vk_display_name(vk);
            with_app(|st| {
                st.capturing_slot.set(0);
                set_window_text(
                    st.hwnd_edit_log,
                    &format!(
                        "Key [{name}] (0x{vk:02X}) is reserved by Larp (F5, F7-F10) or menu/WASD navigation.\r\nPlease pick another key (e.g. Insert, Home, End, PgUp, PgDn, F1-F4, F6, F11, F12, Numpad, or letters)."
                    ),
                );
            });
            refresh_hotkey_buttons(hwnd);
            return;
        }

        let log_msg = with_app(|st| {
            let mut open = st.open_vk.get();
            let mut trainer = st.trainer_vk.get();
            let mut wp = st.waypoint_vk.get();

            // Swap cleanly if another slot already uses this key!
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

            st.open_vk.set(open);
            st.trainer_vk.set(trainer);
            st.waypoint_vk.set(wp);
            st.capturing_slot.set(0);

            let slot_name = match slot {
                1 => "M0 Menu",
                2 => "GTA VI Trainer",
                _ => "Waypoint Teleport",
            };
            format!(
                "Bound {slot_name} -> [{}]  (Menu=[{}] | Trainer=[{}] | Waypoint=[{}]).\r\nClick 'Save Keys' to apply immediately, or 'INSTALL / UPDATE M0' to install & save.",
                vk_display_name(vk),
                vk_display_name(open),
                vk_display_name(trainer),
                vk_display_name(wp),
            )
        });

        if let Some(msg) = log_msg {
            with_app(|st| set_window_text(st.hwnd_edit_log, &msg));
        }
        refresh_hotkey_buttons(hwnd);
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

    fn m0_badge_bgra_on_gradient() -> &'static [u32] {
        static COMPOSITED: OnceLock<Vec<u32>> = OnceLock::new();
        COMPOSITED.get_or_init(|| {
            let mut out = vec![0u32; (M0_BADGE_SZ * M0_BADGE_SZ) as usize];
            for y in 0..M0_BADGE_SZ as usize {
                for x in 0..M0_BADGE_SZ as usize {
                    let off = (y * M0_BADGE_SZ as usize + x) * 4;
                    let pb = u32::from(M0_BADGE_RAW[off]);
                    let pg = u32::from(M0_BADGE_RAW[off + 1]);
                    let pr = u32::from(M0_BADGE_RAW[off + 2]);
                    let a = u32::from(M0_BADGE_RAW[off + 3]);
                    let t = ((18 + x) as f32 / WIN_W as f32).clamp(0.0, 1.0);
                    let br = (0.0 + 222.0 * t) as u32;
                    let bg = (174.0 + (26.0 - 174.0) * t) as u32;
                    let bb = (232.0 + (142.0 - 232.0) * t) as u32;
                    let inv = 255 - a;
                    let r = (pr + (br * inv + 127) / 255).min(255);
                    let g = (pg + (bg * inv + 127) / 255).min(255);
                    let b = (pb + (bb * inv + 127) / 255).min(255);
                    out[y * M0_BADGE_SZ as usize + x] = (r << 16) | (g << 8) | b;
                }
            }
            out
        })
    }

    fn refresh_path_status(hwnd: HWND) {
        let mut reloaded_hotkeys: Option<ops::HotkeySettings> = None;
        let mut reloaded_preset: Option<ops::PresetChoice> = None;
        with_app(|st| {
            let raw = get_window_text(st.hwnd_edit_path);
            let norm = ops::normalize_larp_dir(&PathBuf::from(raw.trim()));
            let valid = norm.is_some();
            let installed = norm.as_deref().is_some_and(ops::is_m0_installed);
            let dlss5_ok = norm.as_deref().is_some_and(ops::is_dlss5_installed);
            st.path_valid.set(valid);
            st.already_installed.set(installed);
            st.dlss5_ready.set(dlss5_ok);

            // Auto-load saved hotkeys & preset from Larp\M0ModMenu\M0Config.ini when switching folders
            if let Some(ref dir) = norm {
                let changed = st
                    .last_loaded_dir
                    .lock()
                    .map(|mut g| {
                        if g.as_ref() != Some(dir) {
                            *g = Some(dir.clone());
                            true
                        } else {
                            false
                        }
                    })
                    .unwrap_or(false);
                if changed {
                    reloaded_hotkeys = Some(ops::load_hotkeys_from_larp(dir, &st.hw));
                    reloaded_preset = Some(ops::load_preset_from_larp(dir, &st.hw));
                }
            }

            let install_lbl = if installed {
                "UPDATE M0 MOD MENU"
            } else {
                "INSTALL M0 MOD MENU"
            };
            if get_window_text(st.hwnd_btn_install) != install_lbl {
                set_window_text(st.hwnd_btn_install, install_lbl);
            }
            let dlss5_lbl = if st.dlss5_downloading.get() {
                get_window_text(st.hwnd_btn_import_dlss5)
            } else if dlss5_ok {
                "✓ DLSS 5 READY".to_owned()
            } else {
                "DOWNLOAD DLSS 5".to_owned()
            };
            if get_window_text(st.hwnd_btn_import_dlss5) != dlss5_lbl {
                set_window_text(st.hwnd_btn_import_dlss5, &dlss5_lbl);
            }
            unsafe {
                let _ = InvalidateRect(Some(st.hwnd_btn_install), None, false);
                let _ = InvalidateRect(Some(st.hwnd_btn_import_dlss5), None, false);
                let _ = InvalidateRect(Some(st.hwnd_btn_uninstall), None, false);
                let _ = InvalidateRect(Some(st.hwnd_btn_launch_x), None, false);
                let _ = InvalidateRect(Some(st.hwnd_btn_launch_s), None, false);
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
        });

        if let Some(hk) = reloaded_hotkeys {
            with_app(|st| {
                st.open_vk.set(hk.open_vk);
                st.trainer_vk.set(hk.trainer_vk);
                st.waypoint_vk.set(hk.waypoint_vk);
                set_checkbox(st.hwnd_chk_auto_upd, hk.auto_check_updates);
            });
            refresh_hotkey_buttons(hwnd);
        }
        if let Some(preset) = reloaded_preset {
            with_app(|st| {
                st.selected_preset.set(preset);
                st.preset_dirty.set(false);
            });
            refresh_preset_ui(hwnd);
        }
    }

    fn draw_text(hdc: HDC, font: HFONT, color: u32, x: i32, y: i32, w: i32, h: i32, text: &str) {
        unsafe {
            let old = SelectObject(hdc, font.into());
            SetBkMode(hdc, TRANSPARENT);
            SetTextColor(hdc, COLORREF(color));
            let mut wide: Vec<u16> = text.encode_utf16().collect();
            let mut rc = RECT {
                left: x,
                top: y,
                right: x + w,
                bottom: y + h,
            };
            let _ = DrawTextW(
                hdc,
                &mut wide,
                &mut rc,
                DT_LEFT | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
            );
            let _ = SelectObject(hdc, old);
        }
    }

    fn fill_solid(hdc: HDC, x: i32, y: i32, w: i32, h: i32, color: u32) {
        unsafe {
            let br = CreateSolidBrush(COLORREF(color));
            let rc = RECT {
                left: x,
                top: y,
                right: x + w,
                bottom: y + h,
            };
            FillRect(hdc, &rc, br);
            let _ = DeleteObject(br.into());
        }
    }

    fn draw_border(hdc: HDC, x: i32, y: i32, w: i32, h: i32, color: u32) {
        unsafe {
            let pen = CreatePen(PS_SOLID, 1, COLORREF(color));
            let old_p = SelectObject(hdc, pen.into());
            let old_b = SelectObject(hdc, GetStockObject(NULL_BRUSH));
            let _ = Rectangle(hdc, x, y, x + w, y + h);
            let _ = SelectObject(hdc, old_b);
            let _ = SelectObject(hdc, old_p);
            let _ = DeleteObject(pen.into());
        }
    }

    fn paint_owner_button(dis: &DRAWITEMSTRUCT) {
        let hdc = dis.hDC;
        let rc = dis.rcItem;
        let w = rc.right - rc.left;
        let h = rc.bottom - rc.top;
        let pressed = (dis.itemState.0 & ODS_SELECTED.0) != 0;
        let cap = with_app(|st| st.capturing_slot.get()).unwrap_or(0);

        let (bg, border, fg, use_small) = match dis.CtlID as i32 {
            ID_BTN_INSTALL => {
                if pressed {
                    (0x00C8_920A, ACCENT_CYAN, 0x0016_0D09, false)
                } else {
                    (0x00E8_B414, ACCENT_CYAN, 0x0016_0D09, false)
                }
            }
            ID_BTN_IMPORT_DLSS5 => {
                let (ready, busy) = with_app(|st| (st.dlss5_ready.get(), st.dlss5_downloading.get()))
                    .unwrap_or((false, false));
                if busy {
                    (0x0024_324A, ACCENT_AMBER, ACCENT_AMBER, true)
                } else if ready {
                    if pressed {
                        (0x0022_3E28, ACCENT_GREEN, ACCENT_GREEN, true)
                    } else {
                        (0x0018_2E20, ACCENT_GREEN, ACCENT_GREEN, true)
                    }
                } else if pressed {
                    (0x0034_2822, ACCENT_CYAN, ACCENT_CYAN, true)
                } else {
                    (0x0024_1A16, ACCENT_CYAN, TEXT_MAIN, true)
                }
            }
            ID_BTN_UNINSTALL => {
                if pressed {
                    (0x0034_2034, ACCENT_PINK, TEXT_MAIN, false)
                } else {
                    (0x0026_1726, ACCENT_PINK, TEXT_MAIN, false)
                }
            }
            ID_BTN_UPDATE => match updater::current_state() {
                UpdateState::UpdateAvailable { .. } => {
                    if pressed {
                        (0x0032_A4E0, 0x0080_E4FF, 0x0014_0D08, true)
                    } else {
                        (0x0046_C0FF, 0x0090_EBFF, 0x0014_0D08, true)
                    }
                }
                UpdateState::UpToDate { .. } => {
                    if pressed {
                        (0x0024_361B, ACCENT_GREEN, ACCENT_GREEN, true)
                    } else {
                        (0x001C_2815, ACCENT_GREEN, ACCENT_GREEN, true)
                    }
                }
                _ => {
                    if pressed {
                        (0x0030_1C28, ACCENT_CYAN, TEXT_MAIN, true)
                    } else {
                        (0x0022_141C, 0x00A0_7888, TEXT_MAIN, true)
                    }
                }
            },
            ID_BTN_KEY_MENU | ID_BTN_KEY_TRAINER | ID_BTN_KEY_WAYPOINT => {
                let slot = match dis.CtlID as i32 {
                    ID_BTN_KEY_MENU => 1,
                    ID_BTN_KEY_TRAINER => 2,
                    _ => 3,
                };
                if cap == slot {
                    (0x0024_324A, ACCENT_AMBER, ACCENT_AMBER, true)
                } else if pressed {
                    (0x0036_241C, ACCENT_CYAN, TEXT_MAIN, true)
                } else {
                    (0x0020_140F, 0x006C_5444, TEXT_MAIN, true)
                }
            }
            ID_BTN_SAVE_KEYS => {
                if pressed {
                    (0x0022_3E28, ACCENT_GREEN, ACCENT_GREEN, true)
                } else {
                    (0x0018_2E20, ACCENT_GREEN, ACCENT_GREEN, true)
                }
            }
            ID_BTN_PRESET_PREV | ID_BTN_PRESET_NEXT => {
                if pressed {
                    (0x0044_3020, ACCENT_CYAN, ACCENT_CYAN, false)
                } else {
                    (0x002C_1E16, ACCENT_CYAN, ACCENT_CYAN, false)
                }
            }
            ID_BTN_PRESET_NAME => {
                let dirty = with_app(|st| st.preset_dirty.get()).unwrap_or(false);
                if dirty {
                    if pressed {
                        (0x0034_2418, ACCENT_AMBER, TEXT_MAIN, true)
                    } else {
                        (0x0024_1812, ACCENT_AMBER, TEXT_MAIN, true)
                    }
                } else if pressed {
                    (0x0036_241C, ACCENT_CYAN, TEXT_MAIN, true)
                } else {
                    (INPUT_DARK, 0x0078_5830, TEXT_MAIN, true)
                }
            }
            ID_BTN_PRESET_APPLY => {
                let dirty = with_app(|st| st.preset_dirty.get()).unwrap_or(false);
                if dirty {
                    if pressed {
                        (0x0028_445C, ACCENT_AMBER, ACCENT_AMBER, true)
                    } else {
                        (0x001E_3448, ACCENT_AMBER, ACCENT_AMBER, true)
                    }
                } else if pressed {
                    (0x0022_3E28, ACCENT_GREEN, ACCENT_GREEN, true)
                } else {
                    (0x0018_2E20, ACCENT_GREEN, ACCENT_GREEN, true)
                }
            }
            ID_BTN_LAUNCH_X => {
                let valid = with_app(|st| st.path_valid.get()).unwrap_or(false);
                if !valid {
                    (0x0020_1612, 0x0054_4034, TEXT_DIM, false)
                } else if pressed {
                    (0x0056_3E18, ACCENT_CYAN, 0x00FF_F4EA, false)
                } else {
                    (0x003E_2C10, ACCENT_CYAN, 0x00FF_E860, false)
                }
            }
            ID_BTN_LAUNCH_S => {
                let valid = with_app(|st| st.path_valid.get()).unwrap_or(false);
                if !valid {
                    (0x0020_1612, 0x0054_4034, TEXT_DIM, false)
                } else if pressed {
                    (0x003E_1C4A, ACCENT_PINK, 0x00FF_F4EA, false)
                } else {
                    (0x002E_1436, ACCENT_PINK, 0x00D8_88FF, false)
                }
            }
            _ => {
                if pressed {
                    (0x0034_2822, ACCENT_CYAN, TEXT_MAIN, false)
                } else {
                    (0x0028_1C16, 0x006A_5040, TEXT_MAIN, false)
                }
            }
        };

        fill_solid(hdc, rc.left, rc.top, w, h, bg);
        draw_border(hdc, rc.left, rc.top, w, h, border);

        let text = get_window_text(dis.hwndItem);
        with_app(|st| unsafe {
            let font = if use_small { st.font_small } else { st.font_bold };
            let old = SelectObject(hdc, font.into());
            SetBkMode(hdc, TRANSPARENT);
            SetTextColor(hdc, COLORREF(fg));
            let mut wide: Vec<u16> = text.encode_utf16().collect();
            let mut trc = rc;
            let _ = DrawTextW(
                hdc,
                &mut wide,
                &mut trc,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );
            let _ = SelectObject(hdc, old);
        });
    }

    fn paint_main_window(hwnd: HWND, hdc: HDC) {
        let mut rc = RECT::default();
        unsafe {
            let _ = GetClientRect(hwnd, &mut rc);
        }
        let cw = rc.right - rc.left;
        let ch = rc.bottom - rc.top;

        // Background
        fill_solid(hdc, 0, 0, cw, ch, BG_DARK);

        // Top Neon Cyan -> Vice Magenta Gradient Header (76px)
        let banner_h = 76;
        for col in 0..cw {
            let t = (col as f32 / cw.max(1) as f32).clamp(0.0, 1.0);
            let r = (0.0 + 222.0 * t) as u32;
            let g = (174.0 + (26.0 - 174.0) * t) as u32;
            let b = (232.0 + (142.0 - 232.0) * t) as u32;
            fill_solid(hdc, col, 0, 1, banner_h, (b << 16) | (g << 8) | r);
        }
        fill_solid(hdc, 0, banner_h, cw, 2, ACCENT_CYAN);

        // Blit crisp 52x52 M0 squircle icon onto header
        let badge = m0_badge_bgra_on_gradient();
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: M0_BADGE_SZ,
                biHeight: -M0_BADGE_SZ,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        unsafe {
            let _ = SetDIBitsToDevice(
                hdc,
                18,
                12,
                M0_BADGE_SZ as u32,
                M0_BADGE_SZ as u32,
                0,
                0,
                0,
                M0_BADGE_SZ as u32,
                badge.as_ptr().cast(),
                &bmi,
                DIB_RGB_COLORS,
            );
        }

        with_app(|st| {
            draw_text(
                hdc,
                st.font_title,
                0x00FF_FFFF,
                84,
                10,
                350,
                34,
                &format!("M0 MOD MENU  v{APP_VERSION}"),
            );
            draw_text(
                hdc,
                st.font_ui,
                0x00FF_F4EA,
                85,
                46,
                cw - 104,
                20,
                "GTA 6 PC Port (Larp)  •  Presets & Launcher  •  DLSS 4.5 / DLSS 5  •  Trainer",
            );

            // Hardware Auto-Detection Card
            let card_x = 20;
            let card_y = 88;
            let card_w = cw - 40;
            let card_h = 94;
            fill_solid(hdc, card_x, card_y, card_w, card_h, CARD_DARK);
            fill_solid(hdc, card_x, card_y, 4, card_h, ACCENT_CYAN);
            draw_border(hdc, card_x, card_y, card_w, card_h, 0x004E_3428);

            draw_text(
                hdc,
                st.font_mono,
                ACCENT_CYAN,
                card_x + 16,
                card_y + 7,
                card_w - 30,
                18,
                &format!("DETECTED HARDWARE AUTO-TUNE  •  {}", st.hw.tuning_tier_label()),
            );

            let gpu_line = format!(
                "GPU : {} ({} GB VRAM • {})",
                st.hw.short_gpu_name(),
                st.hw.vram_gb_rounded(),
                st.hw.gpu_arch.short_name()
            );
            let cpu_line = format!(
                "CPU : {} ({}T)  •  {} GB RAM  •  {}x{} @ {}Hz",
                st.hw.short_cpu_name(),
                st.hw.logical_cpus,
                st.hw.total_ram_gb_rounded(),
                st.hw.display_w,
                st.hw.display_h,
                st.hw.display_hz
            );
            let tune_line = format!(
                "PLAN: {} + {} FG ({}x) • {} VRAM • {}",
                st.hw.recommended_upscaler().to_ascii_uppercase(),
                st.hw.recommended_frame_generator().to_ascii_uppercase(),
                st.hw.max_native_fg_mult(),
                st.hw.recommended_alias_share().name(),
                st.hw.recommended_console_hint()
            );
            draw_text(hdc, st.font_ui, TEXT_MAIN, card_x + 16, card_y + 28, card_w - 28, 20, &gpu_line);
            draw_text(hdc, st.font_ui, TEXT_DIM, card_x + 16, card_y + 48, card_w - 28, 20, &cpu_line);
            draw_text(hdc, st.font_mono, ACCENT_GREEN, card_x + 16, card_y + 69, card_w - 28, 18, &tune_line);

            // Larp Folder Label & Live Validation Indicator
            draw_text(
                hdc,
                st.font_bold,
                TEXT_MAIN,
                20,
                190,
                card_w,
                20,
                "Larp Folder (or drag & drop folder here):",
            );
            let (badge_txt, badge_col) = if st.path_valid.get() {
                if st.already_installed.get() {
                    ("✓ Valid Larp folder  •  M0 Already Installed (Ready to Update)", ACCENT_GREEN)
                } else {
                    ("✓ Valid Larp folder  •  Ready to Install M0 Mod Menu", ACCENT_GREEN)
                }
            } else {
                ("Select your Larp folder containing bin\\larp.exe", ACCENT_AMBER)
            };
            draw_text(hdc, st.font_mono, badge_col, 20, 243, card_w, 18, badge_txt);

            // Hotkey Keybinds Card
            let hk_y = 266;
            let hk_h = 84;
            fill_solid(hdc, card_x, hk_y, card_w, hk_h, CARD_DARK);
            fill_solid(hdc, card_x, hk_y, 4, hk_h, ACCENT_PINK);
            draw_border(hdc, card_x, hk_y, card_w, hk_h, 0x004E_3428);

            let (hk_hdr, hk_hdr_col) = if st.capturing_slot.get() != 0 {
                ("LISTENING FOR KEY...  Press any safe key (Esc cancels)", ACCENT_AMBER)
            } else {
                ("HOTKEY KEYBINDS  •  Click any key button, then press a new key", ACCENT_CYAN)
            };
            draw_text(
                hdc,
                st.font_mono,
                hk_hdr_col,
                card_x + 14,
                hk_y + 7,
                card_w - 24,
                18,
                hk_hdr,
            );
            draw_text(
                hdc,
                st.font_ui,
                TEXT_DIM,
                card_x + 14,
                hk_y + 62,
                card_w - 24,
                18,
                "Larp reserves F5 & F7-F10  •  Backspace disables Waypoint  •  Tab switches Menu/Trainer",
            );

            // Performance Preset Selector Card
            let pr_y = 358;
            let pr_h = 88;
            let pr_dirty = st.preset_dirty.get();
            let cur_preset = st.selected_preset.get();
            fill_solid(hdc, card_x, pr_y, card_w, pr_h, CARD_DARK);
            fill_solid(
                hdc,
                card_x,
                pr_y,
                4,
                pr_h,
                if pr_dirty { ACCENT_AMBER } else { ACCENT_CYAN },
            );
            draw_border(hdc, card_x, pr_y, card_w, pr_h, 0x004E_3428);

            let (pr_hdr, pr_hdr_col) = if pr_dirty {
                (
                    "PERFORMANCE PRESET  •  Modified — click 'Apply Preset' or 'INSTALL / UPDATE'",
                    ACCENT_AMBER,
                )
            } else {
                (
                    "PERFORMANCE PRESET  •  Pick preset before launch (or press [Insert] in-game)",
                    ACCENT_CYAN,
                )
            };
            draw_text(
                hdc,
                st.font_mono,
                pr_hdr_col,
                card_x + 14,
                pr_y + 7,
                card_w - 24,
                18,
                pr_hdr,
            );
            draw_text(
                hdc,
                st.font_ui,
                TEXT_DIM,
                card_x + 14,
                pr_y + 64,
                card_w - 24,
                18,
                cur_preset.summary(),
            );

            // Open Game Direct Launcher Card
            let lg_y = 502;
            let lg_h = 86;
            fill_solid(hdc, card_x, lg_y, card_w, lg_h, CARD_DARK);
            fill_solid(hdc, card_x, lg_y, 4, lg_h, ACCENT_GREEN);
            draw_border(hdc, card_x, lg_y, card_w, lg_h, 0x004E_3428);

            draw_text(
                hdc,
                st.font_mono,
                ACCENT_GREEN,
                card_x + 14,
                lg_y + 7,
                card_w - 24,
                18,
                "OPEN GAME (DIRECT LAUNCHER)  •  Xbox Series X / Xbox Series S",
            );
            draw_text(
                hdc,
                st.font_ui,
                TEXT_DIM,
                card_x + 14,
                lg_y + 64,
                card_w - 24,
                18,
                "You may also launch normally anytime via series-x.cmd or series-s.cmd in your Larp folder.",
            );

            // Crisp custom-painted checkbox labels (immune to Win11 light-theme black checkbox text!)
            draw_text(
                hdc,
                st.font_ui,
                TEXT_MAIN,
                44,
                595,
                card_w - 26,
                20,
                "Auto-check GitHub for updates on launch (in-game & setup)",
            );
            draw_text(
                hdc,
                st.font_ui,
                TEXT_DIM,
                44,
                618,
                card_w - 26,
                20,
                "Also delete saved M0ModMenu settings when uninstalling",
            );

            // Status Log Label
            draw_text(hdc, st.font_bold, TEXT_DIM, 20, 644, card_w, 20, "Install / Status Log:");
        });
    }

    unsafe extern "system" fn wnd_proc(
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
            WM_APP_UPDATE_DONE => {
                refresh_update_button();
                if let UpdateState::UpdateAvailable {
                    latest_tag,
                    html_url,
                    ..
                } = updater::current_state()
                {
                    let cur_log = with_app(|st| get_window_text(st.hwnd_edit_log)).unwrap_or_default();
                    let notice = format!(
                        "★ NEW GITHUB UPDATE AVAILABLE: {latest_tag} (running v{APP_VERSION})!\r\nClick the gold 'Update {latest_tag}!' button in the top-right to open:\r\n{html_url}\r\n\r\n{cur_log}"
                    );
                    with_app(|st| set_window_text(st.hwnd_edit_log, &notice));
                }
                LRESULT(0)
            }
            WM_APP_DLSS5_PROGRESS => {
                let (btn_txt, log_txt) = dlss5_progress_lock()
                    .lock()
                    .map(|g| g.clone())
                    .unwrap_or_default();
                with_app(|st| {
                    if !btn_txt.is_empty() {
                        set_window_text(st.hwnd_btn_import_dlss5, &btn_txt);
                    }
                    if !log_txt.is_empty() {
                        set_window_text(st.hwnd_edit_log, &log_txt);
                    }
                    unsafe {
                        let _ = InvalidateRect(Some(st.hwnd_btn_import_dlss5), None, false);
                    }
                });
                LRESULT(0)
            }
            WM_APP_DLSS5_DONE => {
                with_app(|st| st.dlss5_downloading.set(false));
                let res = dlss5_result_lock().lock().ok().and_then(|mut g| g.take());
                match res {
                    Some(Ok(lines)) => {
                        let msg = lines.join("\r\n");
                        with_app(|st| set_window_text(st.hwnd_edit_log, &msg));
                    }
                    Some(Err(err)) => {
                        with_app(|st| {
                            set_window_text(
                                st.hwnd_edit_log,
                                &format!("[DLSS 5 DOWNLOAD ERROR]\r\n{err}\r\n\r\nTip: You can also hold Shift and click 'DOWNLOAD DLSS 5' to import an already-extracted local NeuralScreen folder."),
                            );
                        });
                    }
                    None => {}
                }
                refresh_path_status(hwnd);
                LRESULT(0)
            }
            WM_CTLCOLOREDIT | WM_CTLCOLORSTATIC => {
                let hdc = HDC(wparam.0 as *mut c_void);
                let ctrl = HWND(lparam.0 as *mut c_void);
                with_app(|st| unsafe {
                    SetTextColor(hdc, COLORREF(TEXT_MAIN));
                    if ctrl == st.hwnd_chk_purge || ctrl == st.hwnd_chk_auto_upd {
                        SetBkColor(hdc, COLORREF(BG_DARK));
                        return LRESULT(st.brush_bg.0 as isize);
                    }
                    SetBkColor(hdc, COLORREF(INPUT_DARK));
                    LRESULT(st.brush_input.0 as isize)
                })
                .unwrap_or_else(|| unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) })
            }
            WM_DRAWITEM => {
                let dis = unsafe { &*(lparam.0 as *const DRAWITEMSTRUCT) };
                paint_owner_button(dis);
                LRESULT(1)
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
                    let display = ops::normalize_larp_dir(&PathBuf::from(&dropped))
                        .map(|p| p.to_string_lossy().into_owned())
                        .unwrap_or(dropped);
                    with_app(|st| {
                        st.updating_path.set(true);
                        set_window_text(st.hwnd_edit_path, &display);
                        st.updating_path.set(false);
                    });
                    refresh_path_status(hwnd);
                }
                LRESULT(0)
            }
            WM_COMMAND => {
                let id = (wparam.0 & 0xFFFF) as i32;
                let code = ((wparam.0 >> 16) & 0xFFFF) as u32;
                if id == ID_EDIT_PATH && code == EN_CHANGE {
                    let ignore = with_app(|st| st.updating_path.get()).unwrap_or(false);
                    if !ignore {
                        refresh_path_status(hwnd);
                    }
                    return LRESULT(0);
                }
                match id {
                    ID_BTN_UPDATE => match updater::current_state() {
                        UpdateState::UpdateAvailable {
                            latest_tag,
                            html_url,
                            setup_exe_url,
                        } => {
                            let target = setup_exe_url.as_deref().unwrap_or(&html_url);
                            let _ = updater::open_url_in_browser(&html_url);
                            with_app(|st| {
                                set_window_text(
                                    st.hwnd_edit_log,
                                    &format!(
                                        "Opened GitHub Release {latest_tag} in your browser:\r\n{html_url}\r\n\r\nDirect Setup EXE:\r\n{target}"
                                    ),
                                );
                            });
                        }
                        _ => {
                            trigger_github_update_check(hwnd);
                            with_app(|st| {
                                set_window_text(
                                    st.hwnd_edit_log,
                                    "Checking GitHub (AntiDajjal/m0-mod-menu) for the latest release...",
                                );
                            });
                        }
                    },
                    ID_BTN_KEY_MENU | ID_BTN_KEY_TRAINER | ID_BTN_KEY_WAYPOINT => {
                        let target_slot: u8 = match id {
                            ID_BTN_KEY_MENU => 1,
                            ID_BTN_KEY_TRAINER => 2,
                            _ => 3,
                        };
                        with_app(|st| {
                            let next = if st.capturing_slot.get() == target_slot {
                                0
                            } else {
                                target_slot
                            };
                            st.capturing_slot.set(next);
                        });
                        unsafe {
                            let _ = SetFocus(Some(hwnd));
                        }
                        refresh_hotkey_buttons(hwnd);
                    }
                    ID_BTN_SAVE_KEYS => {
                        with_app(|st| st.capturing_slot.set(0));
                        refresh_hotkey_buttons(hwnd);
                        let res = with_app(|st| {
                            let p = get_window_text(st.hwnd_edit_path);
                            let hk = current_hotkeys(st);
                            ops::save_hotkeys_to_larp(&PathBuf::from(p.trim()), &st.hw, hk)
                        });
                        match res {
                            Some(Ok((saved, msg))) => {
                                with_app(|st| {
                                    st.open_vk.set(saved.open_vk);
                                    st.trainer_vk.set(saved.trainer_vk);
                                    st.waypoint_vk.set(saved.waypoint_vk);
                                    set_checkbox(st.hwnd_chk_auto_upd, saved.auto_check_updates);
                                    set_window_text(st.hwnd_edit_log, &msg);
                                });
                                refresh_hotkey_buttons(hwnd);
                            }
                            Some(Err(err)) => {
                                with_app(|st| {
                                    set_window_text(st.hwnd_edit_log, &format!("[ERROR]\r\n{err}"));
                                });
                            }
                            None => {}
                        }
                    }
                    ID_BTN_BROWSE => {
                        with_app(|st| st.capturing_slot.set(0));
                        refresh_hotkey_buttons(hwnd);
                        if let Some(chosen) = pick_folder_dialog(
                            hwnd,
                            "Select your Larp folder (containing bin\\larp.exe)",
                        ) {
                            let resolved = ops::normalize_larp_dir(&chosen).unwrap_or(chosen);
                            with_app(|st| {
                                st.updating_path.set(true);
                                set_window_text(st.hwnd_edit_path, &resolved.to_string_lossy());
                                st.updating_path.set(false);
                            });
                            refresh_path_status(hwnd);
                        }
                    }
                    ID_BTN_IMPORT_DLSS5 => {
                        with_app(|st| st.capturing_slot.set(0));
                        refresh_hotkey_buttons(hwnd);
                        let busy = with_app(|st| st.dlss5_downloading.get()).unwrap_or(false);
                        if busy {
                            return LRESULT(0);
                        }
                        let larp_str = with_app(|st| get_window_text(st.hwnd_edit_path))
                            .unwrap_or_default();
                        let larp_path = PathBuf::from(larp_str.trim());
                        if ops::normalize_larp_dir(&larp_path).is_none() {
                            with_app(|st| {
                                set_window_text(
                                    st.hwnd_edit_log,
                                    "[DLSS 5]\r\nPlease select your valid Larp folder (containing bin\\larp.exe) first!",
                                );
                            });
                            return LRESULT(0);
                        }

                        // Hold Shift + Click to import from a local extracted NeuralScreen folder instead of GitHub download
                        let shift_down = unsafe {
                            windows::Win32::UI::Input::KeyboardAndMouse::GetKeyState(0x10) < 0
                        };
                        if shift_down {
                            if let Some(src_dir) = pick_folder_dialog(
                                hwnd,
                                "Select extracted NeuralScreen / DLSS 5 folder (nvngx.dll + nvngx_dlssnr.dll)",
                            ) {
                                match ops::import_dlss5_runtime(&larp_path, &src_dir) {
                                    Ok(lines) => {
                                        let msg = lines.join("\r\n");
                                        with_app(|st| set_window_text(st.hwnd_edit_log, &msg));
                                        refresh_path_status(hwnd);
                                    }
                                    Err(err) => {
                                        with_app(|st| {
                                            set_window_text(
                                                st.hwnd_edit_log,
                                                &format!("[DLSS 5 IMPORT]\r\n{err}"),
                                            );
                                        });
                                    }
                                }
                            }
                            return LRESULT(0);
                        }

                        // Default 1-Click Direct Download & Place from GitHub!
                        with_app(|st| {
                            st.dlss5_downloading.set(true);
                            set_window_text(st.hwnd_btn_import_dlss5, "CONNECTING...");
                            set_window_text(
                                st.hwnd_edit_log,
                                &format!(
                                    "Downloading DLSS 5 Neural Engine Runtime (~116 MB) from GitHub...\r\n{}\r\nPlease wait (verifying CRC-32 & placing DLLs into Larp\\M0ModMenu\\neural\\)...",
                                    ops::DLSS5_RUNTIME_URL
                                ),
                            );
                            unsafe {
                                let _ = InvalidateRect(Some(st.hwnd_btn_import_dlss5), None, false);
                            }
                        });

                        let hwnd_raw = hwnd.0 as usize;
                        let _ = std::thread::Builder::new()
                            .name("m0-dlss5-dl".into())
                            .spawn(move || {
                                let res = ops::download_and_install_dlss5_runtime(
                                    &larp_path,
                                    |done, total, stage| {
                                        let (btn, log) = if stage == "Extracting" {
                                            (
                                                "EXTRACTING...".to_owned(),
                                                format!(
                                                    "Download complete ({:.1} MB) — verifying CRC-32 & extracting DLLs into Larp\\M0ModMenu\\neural\\...",
                                                    done as f64 / (1024.0 * 1024.0)
                                                ),
                                            )
                                        } else if total > 0 {
                                            let pct = ((done as f64 / total as f64) * 100.0).min(100.0);
                                            (
                                                format!("DL {pct:.0}%..."),
                                                format!(
                                                    "Downloading DLSS 5 Neural Engine Runtime from GitHub...\r\nProgress: {pct:.0}% ({:.1} / {:.1} MB)",
                                                    done as f64 / (1024.0 * 1024.0),
                                                    total as f64 / (1024.0 * 1024.0)
                                                ),
                                            )
                                        } else {
                                            (
                                                "CONNECTING...".to_owned(),
                                                format!("DLSS 5 Download: {stage}"),
                                            )
                                        };
                                        if let Ok(mut g) = dlss5_progress_lock().lock() {
                                            *g = (btn, log);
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
                    ID_BTN_PRESET_PREV | ID_BTN_PRESET_NAME | ID_BTN_PRESET_NEXT => {
                        with_app(|st| {
                            st.capturing_slot.set(0);
                            let delta = if id == ID_BTN_PRESET_PREV { -1 } else { 1 };
                            let next = st.selected_preset.get().step(delta);
                            st.selected_preset.set(next);
                            st.preset_dirty.set(true);
                            set_window_text(
                                st.hwnd_edit_log,
                                &format!(
                                    "Selected Preset: {}\r\n{}\r\nRecommended launcher: {} (you can launch from the buttons below or your normal series-x.cmd / series-s.cmd).\r\nClick 'Apply Preset' to write M0Config.ini / options.ini / F10 settings now, or click 'INSTALL / UPDATE M0'.",
                                    next.name(),
                                    next.summary(),
                                    next.preferred_launcher_hint(),
                                ),
                            );
                        });
                        refresh_hotkey_buttons(hwnd);
                        refresh_preset_ui(hwnd);
                    }
                    ID_BTN_PRESET_APPLY => {
                        with_app(|st| st.capturing_slot.set(0));
                        refresh_hotkey_buttons(hwnd);
                        let res = with_app(|st| {
                            let p = get_window_text(st.hwnd_edit_path);
                            let hk = current_hotkeys(st);
                            let preset = st.selected_preset.get();
                            ops::apply_preset_to_larp(&PathBuf::from(p.trim()), &st.hw, hk, preset)
                        });
                        match res {
                            Some(Ok(lines)) => {
                                let msg = lines.join("\r\n");
                                with_app(|st| {
                                    st.preset_dirty.set(false);
                                    set_window_text(st.hwnd_edit_log, &msg);
                                });
                                refresh_preset_ui(hwnd);
                            }
                            Some(Err(err)) => {
                                with_app(|st| {
                                    set_window_text(st.hwnd_edit_log, &format!("[ERROR]\r\n{err}"));
                                });
                            }
                            None => {}
                        }
                    }
                    ID_BTN_LAUNCH_X | ID_BTN_LAUNCH_S => {
                        let series_s = id == ID_BTN_LAUNCH_S;
                        with_app(|st| st.capturing_slot.set(0));
                        refresh_hotkey_buttons(hwnd);
                        let launch_out = with_app(|st| {
                            let p_str = get_window_text(st.hwnd_edit_path);
                            let p = PathBuf::from(p_str.trim());
                            let mut pre_lines = Vec::new();
                            if st.preset_dirty.get()
                                && st.selected_preset.get() != ops::PresetChoice::KeepCurrent
                                && st.already_installed.get()
                            {
                                let hk = current_hotkeys(st);
                                let preset = st.selected_preset.get();
                                match ops::apply_preset_to_larp(&p, &st.hw, hk, preset) {
                                    Ok(lines) => {
                                        st.preset_dirty.set(false);
                                        pre_lines.extend(lines);
                                    }
                                    Err(e) => return Err(e),
                                }
                            }
                            let msg = ops::launch_larp_game(&p, series_s)?;
                            if pre_lines.is_empty() {
                                Ok(msg)
                            } else {
                                pre_lines.push(String::new());
                                pre_lines.push(msg);
                                Ok(pre_lines.join("\r\n"))
                            }
                        });
                        match launch_out {
                            Some(Ok(msg)) => {
                                with_app(|st| set_window_text(st.hwnd_edit_log, &msg));
                                refresh_preset_ui(hwnd);
                            }
                            Some(Err(err)) => {
                                with_app(|st| {
                                    set_window_text(
                                        st.hwnd_edit_log,
                                        &format!("[LAUNCH ERROR]\r\n{err}"),
                                    );
                                });
                            }
                            None => {}
                        }
                    }
                    ID_BTN_INSTALL => {
                        with_app(|st| st.capturing_slot.set(0));
                        refresh_hotkey_buttons(hwnd);
                        let res = with_app(|st| {
                            let path_str = get_window_text(st.hwnd_edit_path);
                            let path = PathBuf::from(path_str.trim());
                            let hk = current_hotkeys(st);
                            let mut lines = ops::install_m0(&path, &st.hw, hk)?;
                            if st.preset_dirty.get()
                                && st.selected_preset.get() != ops::PresetChoice::KeepCurrent
                            {
                                let plines = ops::apply_preset_to_larp(
                                    &path,
                                    &st.hw,
                                    hk,
                                    st.selected_preset.get(),
                                )?;
                                st.preset_dirty.set(false);
                                lines.push(String::new());
                                lines.extend(plines);
                            }
                            Ok::<Vec<String>, String>(lines)
                        });
                        match res {
                            Some(Ok(lines)) => {
                                let msg = lines.join("\r\n");
                                with_app(|st| set_window_text(st.hwnd_edit_log, &msg));
                                refresh_path_status(hwnd);
                                refresh_preset_ui(hwnd);
                            }
                            Some(Err(err)) => {
                                with_app(|st| {
                                    set_window_text(st.hwnd_edit_log, &format!("[ERROR]\r\n{err}"));
                                });
                            }
                            None => {}
                        }
                    }
                    ID_BTN_UNINSTALL => {
                        with_app(|st| st.capturing_slot.set(0));
                        refresh_hotkey_buttons(hwnd);
                        let (path_str, purge) = with_app(|st| {
                            (
                                get_window_text(st.hwnd_edit_path),
                                get_checkbox(st.hwnd_chk_purge),
                            )
                        })
                        .unwrap_or_default();
                        match ops::uninstall_m0(&PathBuf::from(path_str.trim()), purge) {
                            Ok(lines) => {
                                let msg = lines.join("\r\n");
                                with_app(|st| set_window_text(st.hwnd_edit_log, &msg));
                                refresh_path_status(hwnd);
                            }
                            Err(err) => {
                                with_app(|st| {
                                    set_window_text(st.hwnd_edit_log, &format!("[ERROR]\r\n{err}"));
                                });
                            }
                        }
                    }
                    _ => {}
                }
                LRESULT(0)
            }
            WM_LBUTTONDOWN => {
                let mx = (lparam.0 & 0xFFFF) as i16 as i32;
                let my = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
                if (40..=480).contains(&mx) && (592..=615).contains(&my) {
                    with_app(|st| {
                        let cur = get_checkbox(st.hwnd_chk_auto_upd);
                        set_checkbox(st.hwnd_chk_auto_upd, !cur);
                    });
                } else if (40..=460).contains(&mx) && (616..=639).contains(&my) {
                    with_app(|st| {
                        let cur = get_checkbox(st.hwnd_chk_purge);
                        set_checkbox(st.hwnd_chk_purge, !cur);
                    });
                }
                LRESULT(0)
            }
            WM_DESTROY => {
                unsafe { PostQuitMessage(0) };
                LRESULT(0)
            }
            _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
        }
    }

    fn make_font(face: &str, px: i32, weight: i32) -> HFONT {
        let w = to_wide(face);
        unsafe {
            CreateFontW(
                -px,
                0,
                0,
                0,
                weight,
                0,
                0,
                0,
                FONT_CHARSET(0),
                FONT_OUTPUT_PRECISION(0),
                FONT_CLIP_PRECISION(0),
                FONT_QUALITY(CLEARTYPE_QUALITY.0),
                0,
                PCWSTR(w.as_ptr()),
            )
        }
    }

    pub fn run_gui(initial_arg: Option<PathBuf>) {
        let mut hw = HardwareProfile::detect_basic();
        hw.probe_dxgi_now();

        let initial_dir = initial_arg
            .and_then(|p| ops::normalize_larp_dir(&p))
            .or_else(ops::auto_detect_larp_dir);

        let initial_hk = initial_dir
            .as_deref()
            .map(|d| ops::load_hotkeys_from_larp(d, &hw))
            .unwrap_or_default();
        let initial_preset = initial_dir
            .as_deref()
            .map(|d| ops::load_preset_from_larp(d, &hw))
            .unwrap_or(ops::PresetChoice::SmartBalanced);

        unsafe {
            let hinst: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
            let class_name = w!("M0ModMenuSetupWnd");
            let app_icon = LoadIconW(Some(hinst), PCWSTR(1 as *const u16)).unwrap_or_default();
            let wc = WNDCLASSW {
                style: CS_HREDRAW | CS_VREDRAW,
                lpfnWndProc: Some(wnd_proc),
                hInstance: hinst,
                hIcon: app_icon,
                hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                lpszClassName: class_name,
                ..Default::default()
            };
            RegisterClassW(&wc);

            // Create hidden first so ZERO WM_PAINT / WM_DRAWITEM fires before APP is initialized!
            let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
            let mut wr = RECT {
                left: 0,
                top: 0,
                right: WIN_W,
                bottom: WIN_H,
            };
            let _ = AdjustWindowRect(&mut wr, style, false);
            let outer_w = wr.right - wr.left;
            let outer_h = wr.bottom - wr.top;
            let sx = (GetSystemMetrics(SM_CXSCREEN) - outer_w) / 2;
            let sy = (GetSystemMetrics(SM_CYSCREEN) - outer_h) / 2;

            let title_w = to_wide(&format!("M0 Mod Menu v{APP_VERSION} — Setup"));
            let hwnd = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                class_name,
                PCWSTR(title_w.as_ptr()),
                style,
                sx.max(20),
                sy.max(20),
                outer_w,
                outer_h,
                None,
                None,
                Some(hinst),
                None,
            )
            .expect("CreateWindowExW setup");

            // Enable native Windows 10/11 dark title bar
            let dark: i32 = 1;
            let _ = DwmSetWindowAttribute(hwnd, 20, (&raw const dark).cast(), 4);

            // Accept folder drag-and-drop onto window
            windows_sys::Win32::UI::Shell::DragAcceptFiles(hwnd.0, 1);

            let font_title = make_font("Segoe UI", 26, FW_BOLD.0 as i32);
            let font_bold = make_font("Segoe UI", 15, FW_SEMIBOLD.0 as i32);
            let font_ui = make_font("Segoe UI", 14, FW_NORMAL.0 as i32);
            let font_mono = make_font("Consolas", 13, FW_BOLD.0 as i32);
            let font_small = make_font("Segoe UI", 13, FW_SEMIBOLD.0 as i32);

            let brush_bg = CreateSolidBrush(COLORREF(BG_DARK));
            let brush_input = CreateSolidBrush(COLORREF(INPUT_DARK));

            // Header GitHub Update Status / Action Pill
            let hwnd_btn_update = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("BUTTON"),
                w!("Checking GitHub..."),
                WS_CHILD | WS_VISIBLE | WINDOW_STYLE(BS_OWNERDRAW as u32),
                WIN_W - 188,
                13,
                170,
                28,
                Some(hwnd),
                Some(HMENU(ID_BTN_UPDATE as isize as *mut c_void)),
                Some(hinst),
                None,
            )
            .expect("update btn");

            let hwnd_edit_path = CreateWindowExW(
                WS_EX_CLIENTEDGE,
                w!("EDIT"),
                w!(""),
                WS_CHILD | WS_VISIBLE | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
                20,
                211,
                WIN_W - 144,
                28,
                Some(hwnd),
                Some(HMENU(ID_EDIT_PATH as isize as *mut c_void)),
                Some(hinst),
                None,
            )
            .expect("path edit");

            let hwnd_btn_browse = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("BUTTON"),
                w!("Browse..."),
                WS_CHILD | WS_VISIBLE | WINDOW_STYLE(BS_OWNERDRAW as u32),
                WIN_W - 114,
                211,
                94,
                28,
                Some(hwnd),
                Some(HMENU(ID_BTN_BROWSE as isize as *mut c_void)),
                Some(hinst),
                None,
            )
            .expect("browse btn");

            // Hotkey Keybinds Row inside card (y = 294, h = 30)
            let hwnd_btn_key_menu = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("BUTTON"),
                w!("Menu: Insert"),
                WS_CHILD | WS_VISIBLE | WINDOW_STYLE(BS_OWNERDRAW as u32),
                34,
                294,
                148,
                30,
                Some(hwnd),
                Some(HMENU(ID_BTN_KEY_MENU as isize as *mut c_void)),
                Some(hinst),
                None,
            )
            .expect("menu key btn");

            let hwnd_btn_key_trainer = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("BUTTON"),
                w!("Trainer: F4"),
                WS_CHILD | WS_VISIBLE | WINDOW_STYLE(BS_OWNERDRAW as u32),
                190,
                294,
                152,
                30,
                Some(hwnd),
                Some(HMENU(ID_BTN_KEY_TRAINER as isize as *mut c_void)),
                Some(hinst),
                None,
            )
            .expect("trainer key btn");

            let hwnd_btn_key_waypoint = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("BUTTON"),
                w!("Waypoint: F6"),
                WS_CHILD | WS_VISIBLE | WINDOW_STYLE(BS_OWNERDRAW as u32),
                350,
                294,
                152,
                30,
                Some(hwnd),
                Some(HMENU(ID_BTN_KEY_WAYPOINT as isize as *mut c_void)),
                Some(hinst),
                None,
            )
            .expect("waypoint key btn");

            let hwnd_btn_save_keys = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("BUTTON"),
                w!("Save Keys"),
                WS_CHILD | WS_VISIBLE | WINDOW_STYLE(BS_OWNERDRAW as u32),
                510,
                294,
                96,
                30,
                Some(hwnd),
                Some(HMENU(ID_BTN_SAVE_KEYS as isize as *mut c_void)),
                Some(hinst),
                None,
            )
            .expect("save keys btn");

            // Performance Preset Selector Row inside card (y = 387, h = 30)
            let hwnd_btn_preset_prev = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("BUTTON"),
                w!("<"),
                WS_CHILD | WS_VISIBLE | WINDOW_STYLE(BS_OWNERDRAW as u32),
                34,
                387,
                34,
                30,
                Some(hwnd),
                Some(HMENU(ID_BTN_PRESET_PREV as isize as *mut c_void)),
                Some(hinst),
                None,
            )
            .expect("preset prev btn");

            let hwnd_btn_preset_name = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("BUTTON"),
                w!("Auto-Tune (Smart Balanced)"),
                WS_CHILD | WS_VISIBLE | WINDOW_STYLE(BS_OWNERDRAW as u32),
                72,
                387,
                392,
                30,
                Some(hwnd),
                Some(HMENU(ID_BTN_PRESET_NAME as isize as *mut c_void)),
                Some(hinst),
                None,
            )
            .expect("preset name btn");

            let hwnd_btn_preset_next = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("BUTTON"),
                w!(">"),
                WS_CHILD | WS_VISIBLE | WINDOW_STYLE(BS_OWNERDRAW as u32),
                468,
                387,
                34,
                30,
                Some(hwnd),
                Some(HMENU(ID_BTN_PRESET_NEXT as isize as *mut c_void)),
                Some(hinst),
                None,
            )
            .expect("preset next btn");

            let hwnd_btn_preset_apply = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("BUTTON"),
                w!("Apply Preset"),
                WS_CHILD | WS_VISIBLE | WINDOW_STYLE(BS_OWNERDRAW as u32),
                508,
                387,
                98,
                30,
                Some(hwnd),
                Some(HMENU(ID_BTN_PRESET_APPLY as isize as *mut c_void)),
                Some(hinst),
                None,
            )
            .expect("preset apply btn");

            // Primary Setup Row (y = 454, h = 40)
            let hwnd_btn_install = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("BUTTON"),
                w!("INSTALL M0 MOD MENU"),
                WS_CHILD | WS_VISIBLE | WINDOW_STYLE(BS_OWNERDRAW as u32),
                20,
                454,
                296,
                40,
                Some(hwnd),
                Some(HMENU(ID_BTN_INSTALL as isize as *mut c_void)),
                Some(hinst),
                None,
            )
            .expect("install btn");

            let hwnd_btn_import_dlss5 = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("BUTTON"),
                w!("DOWNLOAD DLSS 5"),
                WS_CHILD | WS_VISIBLE | WINDOW_STYLE(BS_OWNERDRAW as u32),
                326,
                454,
                148,
                40,
                Some(hwnd),
                Some(HMENU(ID_BTN_IMPORT_DLSS5 as isize as *mut c_void)),
                Some(hinst),
                None,
            )
            .expect("import dlss5 btn");

            let hwnd_btn_uninstall = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("BUTTON"),
                w!("UNINSTALL M0"),
                WS_CHILD | WS_VISIBLE | WINDOW_STYLE(BS_OWNERDRAW as u32),
                484,
                454,
                WIN_W - 504,
                40,
                Some(hwnd),
                Some(HMENU(ID_BTN_UNINSTALL as isize as *mut c_void)),
                Some(hinst),
                None,
            )
            .expect("uninstall btn");

            // Open Game Direct Launcher Row inside card (y = 531, h = 32)
            let hwnd_btn_launch_x = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("BUTTON"),
                w!("▶ LAUNCH SERIES X"),
                WS_CHILD | WS_VISIBLE | WINDOW_STYLE(BS_OWNERDRAW as u32),
                34,
                531,
                282,
                32,
                Some(hwnd),
                Some(HMENU(ID_BTN_LAUNCH_X as isize as *mut c_void)),
                Some(hinst),
                None,
            )
            .expect("launch series x btn");

            let hwnd_btn_launch_s = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("BUTTON"),
                w!("▶ LAUNCH SERIES S"),
                WS_CHILD | WS_VISIBLE | WINDOW_STYLE(BS_OWNERDRAW as u32),
                324,
                531,
                282,
                32,
                Some(hwnd),
                Some(HMENU(ID_BTN_LAUNCH_S as isize as *mut c_void)),
                Some(hinst),
                None,
            )
            .expect("launch series s btn");

            let hwnd_chk_auto_upd = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("BUTTON"),
                w!(""),
                WS_CHILD | WS_VISIBLE | WINDOW_STYLE(BS_AUTOCHECKBOX as u32),
                20,
                596,
                18,
                18,
                Some(hwnd),
                Some(HMENU(ID_CHK_AUTO_UPD as isize as *mut c_void)),
                Some(hinst),
                None,
            )
            .expect("auto update checkbox");

            let hwnd_chk_purge = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("BUTTON"),
                w!(""),
                WS_CHILD | WS_VISIBLE | WINDOW_STYLE(BS_AUTOCHECKBOX as u32),
                20,
                619,
                18,
                18,
                Some(hwnd),
                Some(HMENU(ID_CHK_PURGE as isize as *mut c_void)),
                Some(hinst),
                None,
            )
            .expect("purge checkbox");

            let hwnd_edit_log = CreateWindowExW(
                WS_EX_CLIENTEDGE,
                w!("EDIT"),
                w!(""),
                WS_CHILD
                    | WS_VISIBLE
                    | WS_VSCROLL
                    | WINDOW_STYLE((ES_MULTILINE | ES_READONLY | ES_AUTOVSCROLL) as u32),
                20,
                666,
                WIN_W - 40,
                WIN_H - 682,
                Some(hwnd),
                Some(HMENU(ID_EDIT_LOG as isize as *mut c_void)),
                Some(hinst),
                None,
            )
            .expect("log edit");

            for (ctrl, f) in [
                (hwnd_btn_update, font_small),
                (hwnd_edit_path, font_ui),
                (hwnd_btn_browse, font_bold),
                (hwnd_btn_key_menu, font_small),
                (hwnd_btn_key_trainer, font_small),
                (hwnd_btn_key_waypoint, font_small),
                (hwnd_btn_save_keys, font_small),
                (hwnd_btn_preset_prev, font_bold),
                (hwnd_btn_preset_name, font_small),
                (hwnd_btn_preset_next, font_bold),
                (hwnd_btn_preset_apply, font_small),
                (hwnd_btn_install, font_bold),
                (hwnd_btn_import_dlss5, font_small),
                (hwnd_btn_uninstall, font_bold),
                (hwnd_btn_launch_x, font_bold),
                (hwnd_btn_launch_s, font_bold),
                (hwnd_chk_auto_upd, font_ui),
                (hwnd_chk_purge, font_ui),
                (hwnd_edit_log, font_mono),
            ] {
                let _ = SendMessageW(ctrl, WM_SETFONT, Some(WPARAM(f.0 as usize)), Some(LPARAM(1)));
            }

            set_checkbox(hwnd_chk_auto_upd, initial_hk.auto_check_updates);

            // Initialize reentrancy-free OnceCell BEFORE showing the window!
            APP.with(|cell| {
                let _ = cell.set(AppState {
                    hw,
                    hwnd_edit_path,
                    hwnd_chk_auto_upd,
                    hwnd_chk_purge,
                    hwnd_edit_log,
                    hwnd_btn_install,
                    hwnd_btn_import_dlss5,
                    hwnd_btn_uninstall,
                    hwnd_btn_update,
                    hwnd_btn_key_menu,
                    hwnd_btn_key_trainer,
                    hwnd_btn_key_waypoint,
                    hwnd_btn_save_keys,
                    hwnd_btn_preset_name,
                    hwnd_btn_preset_apply,
                    hwnd_btn_launch_x,
                    hwnd_btn_launch_s,
                    brush_bg,
                    brush_input,
                    font_title,
                    font_bold,
                    font_ui,
                    font_mono,
                    font_small,
                    path_valid: Cell::new(false),
                    already_installed: Cell::new(false),
                    dlss5_ready: Cell::new(false),
                    dlss5_downloading: Cell::new(false),
                    updating_path: Cell::new(false),
                    open_vk: Cell::new(initial_hk.open_vk),
                    trainer_vk: Cell::new(initial_hk.trainer_vk),
                    waypoint_vk: Cell::new(initial_hk.waypoint_vk),
                    selected_preset: Cell::new(initial_preset),
                    preset_dirty: Cell::new(false),
                    capturing_slot: Cell::new(0),
                    last_loaded_dir: Mutex::new(initial_dir.clone()),
                });
            });

            refresh_hotkey_buttons(hwnd);
            refresh_preset_ui(hwnd);

            let init_log = if let Some(ref dir) = initial_dir {
                with_app(|st| {
                    st.updating_path.set(true);
                    set_window_text(st.hwnd_edit_path, &dir.to_string_lossy());
                    st.updating_path.set(false);
                });
                format!(
                    "Auto-detected Larp folder: {}\r\nActive Preset: {}  |  Hotkeys: [{}] Menu • [{}] Trainer • [{}] Waypoint\r\nPick any Performance Preset or Hotkey above, click 'INSTALL / UPDATE M0', then click 'LAUNCH SERIES X' / 'LAUNCH SERIES S' — or launch normally via series-x.cmd / series-s.cmd anytime.",
                    dir.display(),
                    initial_preset.name(),
                    vk_display_name(initial_hk.open_vk),
                    vk_display_name(initial_hk.trainer_vk),
                    vk_display_name(initial_hk.waypoint_vk),
                )
            } else {
                format!(
                    "Click 'Browse...' or drag & drop your Larp folder (containing bin\\larp.exe) onto this window.\r\nPick any Performance Preset above, install M0, then launch via 'LAUNCH SERIES X' / 'LAUNCH SERIES S' or your normal series-x.cmd / series-s.cmd.\r\nActive Hotkeys: [{}] M0 Menu  |  [{}] GTA VI Trainer  |  [Tab] Switch  |  [{}] Waypoint",
                    vk_display_name(initial_hk.open_vk),
                    vk_display_name(initial_hk.trainer_vk),
                    vk_display_name(initial_hk.waypoint_vk),
                )
            };
            set_window_text(hwnd_edit_log, &init_log);
            refresh_path_status(hwnd);

            // Start non-blocking background GitHub Releases update check!
            if initial_hk.auto_check_updates {
                trigger_github_update_check(hwnd);
            } else {
                refresh_update_button();
            }

            let _ = ShowWindow(hwnd, SW_SHOW);
            let _ = UpdateWindow(hwnd);

            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
                if (msg.message == WM_KEYDOWN || msg.message == WM_SYSKEYDOWN)
                    && is_capturing_hotkey()
                {
                    handle_captured_key(hwnd, msg.wParam.0 as u32);
                    continue;
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }
}
