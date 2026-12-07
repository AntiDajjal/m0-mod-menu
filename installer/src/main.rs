//! M0 Mod Menu Setup — Native Windows GUI Installer & Uninstaller (`M0-Mod-Menu-Setup.exe`).
//!
//! Zero external `.cmd`, `.ps1`, or `.sh` scripts required:
//! - Self-contained single `.exe` embedding compressed `dxgi.dll`, `rvas.json`, and `names.json`.
//! - Live hardware auto-detection preview right inside the installer (GPU, VRAM, CPU, RAM, Hz).
//! - Auto-detects `Larp\` folder, supports modern Windows `Browse...` dialog & Drag-and-Drop.
//! - Also supports silent CLI flags: `--install "<path>"` and `--uninstall "<path>" [--purge]`.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ops;

use std::path::PathBuf;
use std::sync::OnceLock;

use m0_mod_menu::config::HardwareProfile;

const M0_BADGE_RAW: &[u8] = include_bytes!("../../assets/m0_badge_52.bin");
const M0_BADGE_SZ: i32 = 52;

fn main() {
    let args: Vec<String> = std::env::args().collect();

    // Optional silent CLI mode for mod managers / power users
    if args.len() >= 3 && args[1].eq_ignore_ascii_case("--install") {
        let p = PathBuf::from(&args[2]);
        match ops::install_m0(&p) {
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

    use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
    use windows::Win32::Graphics::Gdi::*;
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
        CoTaskMemFree, CoUninitialize,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::Controls::{DRAWITEMSTRUCT, ODS_SELECTED};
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

    const ID_EDIT_PATH: i32 = 101;
    const ID_BTN_BROWSE: i32 = 102;
    const ID_BTN_INSTALL: i32 = 103;
    const ID_BTN_UNINSTALL: i32 = 104;
    const ID_CHK_PURGE: i32 = 105;
    const ID_EDIT_LOG: i32 = 106;

    const WIN_W: i32 = 640;
    const WIN_H: i32 = 548;

    const BG_DARK: u32 = 0x0018_0E0B; // RGB(11, 14, 24)
    const CARD_DARK: u32 = 0x0026_1712; // RGB(18, 23, 38)
    const INPUT_DARK: u32 = 0x0020_140F; // RGB(15, 20, 32)
    const TEXT_MAIN: u32 = 0x00FF_F4EA; // RGB(234, 244, 255)
    const TEXT_DIM: u32 = 0x00C8_B29C; // RGB(156, 178, 200)
    const ACCENT_CYAN: u32 = 0x00FF_E018; // RGB(24, 224, 255)
    const ACCENT_PINK: u32 = 0x008E_1ADE; // RGB(222, 26, 142)
    const ACCENT_GREEN: u32 = 0x009E_F248; // RGB(72, 242, 158)
    const ACCENT_AMBER: u32 = 0x004A_C6FF; // RGB(255, 198, 74)

    /// Reentrancy-proof GUI state: immutable handles + `Cell<bool>` flags (ZERO `RefCell` borrows!).
    struct AppState {
        hw: HardwareProfile,
        hwnd_edit_path: HWND,
        hwnd_chk_purge: HWND,
        hwnd_edit_log: HWND,
        hwnd_btn_install: HWND,
        hwnd_btn_uninstall: HWND,
        brush_bg: HBRUSH,
        brush_input: HBRUSH,
        font_title: HFONT,
        font_bold: HFONT,
        font_ui: HFONT,
        font_mono: HFONT,
        path_valid: Cell<bool>,
        already_installed: Cell<bool>,
        updating_path: Cell<bool>,
    }

    thread_local! {
        static APP: OnceCell<AppState> = const { OnceCell::new() };
    }

    fn with_app<R>(f: impl FnOnce(&AppState) -> R) -> Option<R> {
        APP.with(|cell| cell.get().map(f))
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

    fn pick_folder_dialog(owner: HWND) -> Option<PathBuf> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let res: Option<PathBuf> = (|| {
                let dlg: IFileOpenDialog =
                    CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
                let opts = dlg.GetOptions().ok()?;
                dlg.SetOptions(opts | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM)
                    .ok()?;
                dlg.SetTitle(w!("Select your Larp folder (containing bin\\larp.exe)"))
                    .ok()?;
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
        with_app(|st| {
            let raw = get_window_text(st.hwnd_edit_path);
            let norm = ops::normalize_larp_dir(&PathBuf::from(raw.trim()));
            let valid = norm.is_some();
            let installed = norm.as_deref().is_some_and(ops::is_m0_installed);
            st.path_valid.set(valid);
            st.already_installed.set(installed);

            let install_lbl = if installed {
                "UPDATE M0 MOD MENU"
            } else {
                "INSTALL M0 MOD MENU"
            };
            if get_window_text(st.hwnd_btn_install) != install_lbl {
                set_window_text(st.hwnd_btn_install, install_lbl);
            }
            unsafe {
                let _ = InvalidateRect(Some(st.hwnd_btn_install), None, false);
                let _ = InvalidateRect(Some(st.hwnd_btn_uninstall), None, false);
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
        });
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

        let (bg, border, fg) = match dis.CtlID as i32 {
            ID_BTN_INSTALL => {
                if pressed {
                    (0x00C8_920A, ACCENT_CYAN, 0x0016_0D09)
                } else {
                    (0x00E8_B414, ACCENT_CYAN, 0x0016_0D09)
                }
            }
            ID_BTN_UNINSTALL => {
                if pressed {
                    (0x0034_2034, ACCENT_PINK, TEXT_MAIN)
                } else {
                    (0x0026_1726, ACCENT_PINK, TEXT_MAIN)
                }
            }
            _ => {
                if pressed {
                    (0x0034_2822, ACCENT_CYAN, TEXT_MAIN)
                } else {
                    (0x0028_1C16, 0x006A_5040, TEXT_MAIN)
                }
            }
        };

        fill_solid(hdc, rc.left, rc.top, w, h, bg);
        draw_border(hdc, rc.left, rc.top, w, h, border);

        let text = get_window_text(dis.hwndItem);
        with_app(|st| unsafe {
            let old = SelectObject(hdc, st.font_bold.into());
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

        // Top Neon Cyan -> Vice Magenta Gradient Header (78px)
        let banner_h = 78;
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
                13,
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
                12,
                cw - 104,
                34,
                "M0 MOD MENU  v1.0.0",
            );
            draw_text(
                hdc,
                st.font_ui,
                0x00FF_F4EA,
                85,
                48,
                cw - 104,
                20,
                "GTA 6 PC Port (Larp)  •  DLSS 4.5 / DLSS 5  •  Auto-Tune  •  Trainer",
            );

            // Hardware Auto-Detection Card
            let card_x = 20;
            let card_y = 96;
            let card_w = cw - 40;
            let card_h = 104;
            fill_solid(hdc, card_x, card_y, card_w, card_h, CARD_DARK);
            fill_solid(hdc, card_x, card_y, 4, card_h, ACCENT_CYAN);
            draw_border(hdc, card_x, card_y, card_w, card_h, 0x004E_3428);

            draw_text(
                hdc,
                st.font_mono,
                ACCENT_CYAN,
                card_x + 16,
                card_y + 10,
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
            draw_text(hdc, st.font_ui, TEXT_MAIN, card_x + 16, card_y + 33, card_w - 28, 20, &gpu_line);
            draw_text(hdc, st.font_ui, TEXT_DIM, card_x + 16, card_y + 54, card_w - 28, 20, &cpu_line);
            draw_text(hdc, st.font_mono, ACCENT_GREEN, card_x + 16, card_y + 77, card_w - 28, 18, &tune_line);

            // Larp Folder Label & Live Validation Indicator
            draw_text(
                hdc,
                st.font_bold,
                TEXT_MAIN,
                20,
                214,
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
            draw_text(hdc, st.font_mono, badge_col, 20, 274, card_w, 18, badge_txt);

            // Crisp custom-painted checkbox label (immune to Win11 light-theme black checkbox text!)
            draw_text(
                hdc,
                st.font_ui,
                TEXT_DIM,
                42,
                349,
                card_w - 24,
                20,
                "Also delete saved M0ModMenu settings when uninstalling",
            );

            // Status Log Label
            draw_text(hdc, st.font_bold, TEXT_DIM, 20, 374, card_w, 20, "Install / Status Log:");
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
            WM_CTLCOLOREDIT | WM_CTLCOLORSTATIC => {
                let hdc = HDC(wparam.0 as *mut c_void);
                let ctrl = HWND(lparam.0 as *mut c_void);
                with_app(|st| unsafe {
                    SetTextColor(hdc, COLORREF(TEXT_MAIN));
                    if ctrl == st.hwnd_chk_purge {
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
                    ID_BTN_BROWSE => {
                        if let Some(chosen) = pick_folder_dialog(hwnd) {
                            let resolved = ops::normalize_larp_dir(&chosen).unwrap_or(chosen);
                            with_app(|st| {
                                st.updating_path.set(true);
                                set_window_text(st.hwnd_edit_path, &resolved.to_string_lossy());
                                st.updating_path.set(false);
                            });
                            refresh_path_status(hwnd);
                        }
                    }
                    ID_BTN_INSTALL => {
                        let path_str = with_app(|st| get_window_text(st.hwnd_edit_path))
                            .unwrap_or_default();
                        match ops::install_m0(&PathBuf::from(path_str.trim())) {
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
                    ID_BTN_UNINSTALL => {
                        let (path_str, purge) = with_app(|st| {
                            let p = get_window_text(st.hwnd_edit_path);
                            let chk = unsafe {
                                SendMessageW(
                                    st.hwnd_chk_purge,
                                    BM_GETCHECK,
                                    Some(WPARAM(0)),
                                    Some(LPARAM(0)),
                                )
                                .0
                                    != 0
                            };
                            (p, chk)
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
                if (38..=440).contains(&mx) && (346..=370).contains(&my) {
                    with_app(|st| unsafe {
                        let cur = SendMessageW(
                            st.hwnd_chk_purge,
                            BM_GETCHECK,
                            Some(WPARAM(0)),
                            Some(LPARAM(0)),
                        )
                        .0;
                        let next = if cur != 0 { 0usize } else { 1usize };
                        let _ = SendMessageW(
                            st.hwnd_chk_purge,
                            BM_SETCHECK,
                            Some(WPARAM(next)),
                            Some(LPARAM(0)),
                        );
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

            let hwnd = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                class_name,
                w!("M0 Mod Menu v1.0.0 — Setup"),
                style,
                sx.max(40),
                sy.max(40),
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

            let brush_bg = CreateSolidBrush(COLORREF(BG_DARK));
            let brush_input = CreateSolidBrush(COLORREF(INPUT_DARK));

            let hwnd_edit_path = CreateWindowExW(
                WS_EX_CLIENTEDGE,
                w!("EDIT"),
                w!(""),
                WS_CHILD | WS_VISIBLE | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
                20,
                238,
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
                238,
                94,
                28,
                Some(hwnd),
                Some(HMENU(ID_BTN_BROWSE as isize as *mut c_void)),
                Some(hinst),
                None,
            )
            .expect("browse btn");

            let hwnd_btn_install = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("BUTTON"),
                w!("INSTALL M0 MOD MENU"),
                WS_CHILD | WS_VISIBLE | WINDOW_STYLE(BS_OWNERDRAW as u32),
                20,
                302,
                396,
                40,
                Some(hwnd),
                Some(HMENU(ID_BTN_INSTALL as isize as *mut c_void)),
                Some(hinst),
                None,
            )
            .expect("install btn");

            let hwnd_btn_uninstall = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("BUTTON"),
                w!("UNINSTALL M0"),
                WS_CHILD | WS_VISIBLE | WINDOW_STYLE(BS_OWNERDRAW as u32),
                428,
                302,
                WIN_W - 448,
                40,
                Some(hwnd),
                Some(HMENU(ID_BTN_UNINSTALL as isize as *mut c_void)),
                Some(hinst),
                None,
            )
            .expect("uninstall btn");

            let hwnd_chk_purge = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("BUTTON"),
                w!(""),
                WS_CHILD | WS_VISIBLE | WINDOW_STYLE(BS_AUTOCHECKBOX as u32),
                20,
                350,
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
                398,
                WIN_W - 40,
                WIN_H - 416,
                Some(hwnd),
                Some(HMENU(ID_EDIT_LOG as isize as *mut c_void)),
                Some(hinst),
                None,
            )
            .expect("log edit");

            for (ctrl, f) in [
                (hwnd_edit_path, font_ui),
                (hwnd_btn_browse, font_bold),
                (hwnd_btn_install, font_bold),
                (hwnd_btn_uninstall, font_bold),
                (hwnd_chk_purge, font_ui),
                (hwnd_edit_log, font_mono),
            ] {
                let _ = SendMessageW(ctrl, WM_SETFONT, Some(WPARAM(f.0 as usize)), Some(LPARAM(1)));
            }

            // Initialize reentrancy-free OnceCell BEFORE showing the window!
            APP.with(|cell| {
                let _ = cell.set(AppState {
                    hw,
                    hwnd_edit_path,
                    hwnd_chk_purge,
                    hwnd_edit_log,
                    hwnd_btn_install,
                    hwnd_btn_uninstall,
                    brush_bg,
                    brush_input,
                    font_title,
                    font_bold,
                    font_ui,
                    font_mono,
                    path_valid: Cell::new(false),
                    already_installed: Cell::new(false),
                    updating_path: Cell::new(false),
                });
            });

            let init_log = if let Some(ref dir) = initial_dir {
                with_app(|st| {
                    st.updating_path.set(true);
                    set_window_text(st.hwnd_edit_path, &dir.to_string_lossy());
                    st.updating_path.set(false);
                });
                format!(
                    "Auto-detected Larp folder:\r\n{}\r\n\r\nClick 'INSTALL M0 MOD MENU' above to install (game does NOT need to be running).\r\nIn-game: [Insert] M0 Menu  |  [F4] GTA VI Trainer  |  [Tab] Switch  |  [F6] Waypoint",
                    dir.display()
                )
            } else {
                "Click 'Browse...' or drag & drop your Larp folder (containing bin\\larp.exe) onto this window.\r\n\r\nIn-game: [Insert] M0 Menu  |  [F4] GTA VI Trainer  |  [Tab] Switch  |  [F6] Waypoint".into()
            };
            set_window_text(hwnd_edit_log, &init_log);
            refresh_path_status(hwnd);

            let _ = ShowWindow(hwnd, SW_SHOW);
            let _ = UpdateWindow(hwnd);

            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }
}
