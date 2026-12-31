//! `m0-mod-menu` (`v1.0.0`) — Auto-tuning DirectX 12 performance suite, live SDR/HDR10 Neural
//! Clarity shader, live OS/thread governor, F10-synced telemetry HUD, built-in GTA VI 1.0.2.1
//! Trainer with live game-resource vehicle showroom, and crash-shielded Protagonist Swap.

#[allow(dead_code, unused_imports, unused_variables, clippy::all)]
pub mod ada_mfg;
pub mod amd_support;
pub mod animator;
pub mod bcpack;
pub mod bcn_decode;
pub mod config;
pub mod d3d12_quad;
pub mod gamepad;
pub mod governor;
pub mod gpu;
pub mod hdr_ctl;
pub mod i18n;
mod i18n_zh;
pub mod injector;
pub mod menu;
pub mod neural_engine;
pub mod quick_shortcuts;
pub mod render;
pub mod telemetry;
pub mod theme;
pub mod trainer_ui;
pub mod ui_widgets;
pub mod updater;
pub mod veh_preview;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI8, AtomicI32, AtomicU8, AtomicU32, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use config::{BoostConfig, HardwareProfile};
use menu::{BoostMenuState, DeferredIo};
use render::{BoostRenderer, CANVAS_H, CANVAS_W};

struct Runtime {
    menu: BoostMenuState,
    renderer: BoostRenderer,
    last_hud_redraw: Instant,
    last_frame_at: Instant,
    cached_preview_bg: Vec<u32>,
    gpu_has_overlay_pixels: bool,
}

static RUNTIME: OnceLock<Mutex<Runtime>> = OnceLock::new();
static INPUT_STARTED: AtomicBool = AtomicBool::new(false);
static OVERLAY_BOOTED: AtomicBool = AtomicBool::new(false);
static STOP_INPUT: AtomicBool = AtomicBool::new(false);

static MENU_OPEN_MIRROR: AtomicBool = AtomicBool::new(false);
static ANIMATING_MIRROR: AtomicBool = AtomicBool::new(false);
static MOUSE_NAV_MIRROR: AtomicBool = AtomicBool::new(true);
static INPUT_HOOKS_MIRROR: AtomicBool = AtomicBool::new(true);
static HUD_ENABLED_MIRROR: AtomicBool = AtomicBool::new(false);
static MOD_MENU_ONLY_MIRROR: AtomicBool = AtomicBool::new(false);
static TOAST_ACTIVE_MIRROR: AtomicBool = AtomicBool::new(true);
static QUICK_HOTKEYS_MIRROR: AtomicBool = AtomicBool::new(true);
static NEURAL_CLARITY_MIRROR: AtomicU8 = AtomicU8::new(0);
static PIC_PRESET_MIRROR: AtomicU8 = AtomicU8::new(0);
static PIC_SHARPEN_MIRROR: AtomicU8 = AtomicU8::new(0);
static PIC_CLARITY_MIRROR: AtomicU8 = AtomicU8::new(0);
static PIC_DEHAZE_MIRROR: AtomicU8 = AtomicU8::new(0);
static PIC_BRIGHTNESS_MIRROR: AtomicI8 = AtomicI8::new(0);
static PIC_CONTRAST_MIRROR: AtomicI8 = AtomicI8::new(0);
static PIC_GAMMA_MIRROR: AtomicU8 = AtomicU8::new(100);
static PIC_VIBRANCE_MIRROR: AtomicI8 = AtomicI8::new(0);
static PIC_SATURATION_MIRROR: AtomicI8 = AtomicI8::new(0);
static PIC_TEMPERATURE_MIRROR: AtomicI8 = AtomicI8::new(0);
static PIC_SHADOW_LIFT_MIRROR: AtomicI8 = AtomicI8::new(0);
static PIC_VIGNETTE_MIRROR: AtomicI8 = AtomicI8::new(0);
static PIC_SPLIT_MIRROR: AtomicBool = AtomicBool::new(false);
static RS_ANTI_BLUR_MIRROR: AtomicBool = AtomicBool::new(true);
static RS_MOTION_SHARP_PCT_MIRROR: AtomicU32 = AtomicU32::new(45);
static CAMERA_MOTION_X1000: AtomicU32 = AtomicU32::new(0);
static PENDING_MOUSE_PAN_MAG: AtomicU32 = AtomicU32::new(0);
static OPEN_VK_MIRROR: AtomicU32 = AtomicU32::new(0x2D);
static TRAINER_VK_MIRROR: AtomicU32 = AtomicU32::new(0x73);
static WAYPOINT_VK_MIRROR: AtomicU32 = AtomicU32::new(0x75);
static DELIVER_VEH_VK_MIRROR: AtomicU32 = AtomicU32::new(0x00);
static OPEN_PAD_MIRROR: AtomicU32 = AtomicU32::new(gamepad::DEFAULT_OPEN_PAD);
static TRAINER_PAD_MIRROR: AtomicU32 = AtomicU32::new(gamepad::DEFAULT_TRAINER_PAD);
static WAYPOINT_PAD_MIRROR: AtomicU32 = AtomicU32::new(gamepad::DEFAULT_WAYPOINT_PAD);
static DELIVER_VEH_PAD_MIRROR: AtomicU32 = AtomicU32::new(0);
static PAD_CAPTURE_SLOT_MIRROR: AtomicU8 = AtomicU8::new(0);
static PAD_CAPTURE_HOLD_MIRROR: AtomicU32 = AtomicU32::new(0);
static PAD_CONTROLLER_KIND_MIRROR: AtomicU8 = AtomicU8::new(0);
static LAST_INTERNAL_INI_SAVE_MS: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);
static FPS_CAP_MIRROR: AtomicU32 = AtomicU32::new(0);
static OVERLAY_MAP_W_X100: AtomicU32 = AtomicU32::new(192_000);
static OVERLAY_MAP_H_X100: AtomicU32 = AtomicU32::new(108_000);
static PENDING_WHEEL: AtomicI32 = AtomicI32::new(0);
static ACTIVE_HWND: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static MONO_EPOCH: OnceLock<Instant> = OnceLock::new();
static CLOSE_LATCH_UNTIL_MS: AtomicU64 = AtomicU64::new(0);

#[inline]
fn mono_ms() -> u64 {
    MONO_EPOCH.get_or_init(Instant::now).elapsed().as_millis() as u64
}

/// Lock-free hot-path filter called by our `user32!GetAsyncKeyState` / `GetKeyState` /
/// `GetKeyboardState` IAT hooks in `proxy/src/lib.rs` so pressing Arrow Up/Down/Left/Right,
/// Enter, Backspace, Tab, Esc, or Numpad nav keys while the mod menu is open NEVER opens
/// the GTA VI phone, weapon wheel, or pause menu!
#[inline]
pub fn should_block_game_vk(vk: u32) -> bool {
    let mod_only = MOD_MENU_ONLY_MIRROR.load(Ordering::Relaxed);
    let wp = WAYPOINT_VK_MIRROR.load(Ordering::Relaxed);
    let dv = DELIVER_VEH_VK_MIRROR.load(Ordering::Relaxed);
    if (!mod_only && vk == OPEN_VK_MIRROR.load(Ordering::Relaxed))
        || vk == TRAINER_VK_MIRROR.load(Ordering::Relaxed)
        || (wp != 0 && vk == wp)
        || (dv != 0 && vk == dv)
    {
        return true;
    }
    // Full input isolation: while the menu (or its close latch) is active, suppress EVERY
    // non-zero game-bound key. M0's own input paths read the real Win32 APIs directly
    // (raw_key_down resolves the un-hooked user32 export), so menu navigation is unaffected.
    if MENU_OPEN_MIRROR.load(Ordering::Acquire) {
        return vk != 0;
    }
    // During the 300 ms post-close release latch, suppress keyboard keys so releasing
    // Esc/Backspace/Enter/Arrows never leaks into gameplay, while leaving mouse buttons
    // (VK_LBUTTON..=VK_XBUTTON2, 0x01..=0x06) immediately responsive for aiming & shooting.
    let latch = CLOSE_LATCH_UNTIL_MS.load(Ordering::Relaxed);
    latch != 0 && mono_ms() < latch && vk != 0 && !matches!(vk, 0x01..=0x06)
}

/// Translates standard Windows XInput `XINPUT_GAMEPAD.wButtons` bitmasks into Microsoft
/// `GameInputGamepadButtons` masks expected by `m0_trainer_engine` (`MENU=0x0001`, `VIEW=0x0002`,
/// `A=0x0004`, `B=0x0008`, `X=0x0010`, `Y=0x0020`, `UP=0x0040`, `DOWN=0x0080`, `LEFT=0x0100`,
/// `RIGHT=0x0200`, `LB=0x0400`, `RB=0x0800`, `L3=0x1000`, `R3=0x2000`).
///
/// Without this translation, XInput `B` (`0x2000`) collided with GameInput `R3` (`0x2000`),
/// XInput `A` (`0x1000`) collided with `L3`, etc.
#[inline]
pub fn xinput_to_gameinput_buttons(xi: u16) -> u32 {
    let mut gi = 0u32;
    if (xi & 0x0010) != 0 { gi |= 0x0001; } // Start -> Menu
    if (xi & 0x0020) != 0 { gi |= 0x0002; } // Back  -> View
    if (xi & 0x1000) != 0 { gi |= 0x0004; } // A
    if (xi & 0x2000) != 0 { gi |= 0x0008; } // B
    if (xi & 0x4000) != 0 { gi |= 0x0010; } // X
    if (xi & 0x8000) != 0 { gi |= 0x0020; } // Y
    if (xi & 0x0001) != 0 { gi |= 0x0040; } // D-Pad Up
    if (xi & 0x0002) != 0 { gi |= 0x0080; } // D-Pad Down
    if (xi & 0x0004) != 0 { gi |= 0x0100; } // D-Pad Left
    if (xi & 0x0008) != 0 { gi |= 0x0200; } // D-Pad Right
    if (xi & 0x0100) != 0 { gi |= 0x0400; } // LB
    if (xi & 0x0200) != 0 { gi |= 0x0800; } // RB
    if (xi & 0x0040) != 0 { gi |= 0x1000; } // L3 (Left Thumb)
    if (xi & 0x0080) != 0 { gi |= 0x2000; } // R3 (Right Thumb)
    gi
}

/// Lock-free XInput button mask suppressed while the menu is open, during the 300 ms
/// post-close release latch, or while capturing a controller hotkey so D-Pad Up never
/// opens the phone (and LB/RB/A/B never leak into gameplay).
#[inline]
pub fn xinput_suppress_mask() -> u16 {
    if PAD_CAPTURE_SLOT_MIRROR.load(Ordering::Acquire) != 0 {
        return 0xFFFF;
    }
    if MENU_OPEN_MIRROR.load(Ordering::Acquire) {
        // Full pad isolation while the menu is open: every button is masked, and the
        // XInput hooks also zero sticks and triggers in this mode.
        0xFFFF
    } else {
        let until = CLOSE_LATCH_UNTIL_MS.load(Ordering::Relaxed);
        if until != 0 && mono_ms() < until {
            // Keep LB/RB suppressed during close latch so releasing LB+D-Up/D-Right
            // never flashes the weapon wheel or phone.
            0x330F
        } else {
            0
        }
    }
}

/// Maps an `SDL_GamepadButton` enum value (SDL3) to its corresponding XInput button bit.
#[inline]
pub fn sdl_gamepad_button_to_xinput_bit(sdl_button: i32) -> u16 {
    match sdl_button {
        0 => 0x1000,  // SDL_GAMEPAD_BUTTON_SOUTH (A / Cross)
        1 => 0x2000,  // SDL_GAMEPAD_BUTTON_EAST (B / Circle)
        2 => 0x4000,  // SDL_GAMEPAD_BUTTON_WEST (X / Square)
        3 => 0x8000,  // SDL_GAMEPAD_BUTTON_NORTH (Y / Triangle)
        4 => 0x0020,  // SDL_GAMEPAD_BUTTON_BACK (View / Share)
        6 => 0x0010,  // SDL_GAMEPAD_BUTTON_START (Menu / Options)
        7 => 0x0040,  // SDL_GAMEPAD_BUTTON_LEFT_STICK (L3)
        8 => 0x0080,  // SDL_GAMEPAD_BUTTON_RIGHT_STICK (R3)
        9 => 0x0100,  // SDL_GAMEPAD_BUTTON_LEFT_SHOULDER (LB / L1)
        10 => 0x0200, // SDL_GAMEPAD_BUTTON_RIGHT_SHOULDER (RB / R1)
        11 => 0x0001, // SDL_GAMEPAD_BUTTON_DPAD_UP (Phone!)
        12 => 0x0002, // SDL_GAMEPAD_BUTTON_DPAD_DOWN
        13 => 0x0004, // SDL_GAMEPAD_BUTTON_DPAD_LEFT
        14 => 0x0008, // SDL_GAMEPAD_BUTTON_DPAD_RIGHT
        _ => 0,
    }
}

/// Lock-free filter called by our `SDL3!SDL_GetKeyboardState` hook in `proxy/src/lib.rs`.
/// Suppresses SDL3 keyboard polling both while the menu is open and during the 300 ms
/// post-close release latch so releasing Esc/Enter/Backspace never bleeds through.
#[inline]
pub fn should_block_sdl_keyboard() -> bool {
    if MENU_OPEN_MIRROR.load(Ordering::Acquire) {
        return true;
    }
    let latch = CLOSE_LATCH_UNTIL_MS.load(Ordering::Relaxed);
    latch != 0 && mono_ms() < latch
}

/// Lock-free filter called by our `SDL3!SDL_GetGamepadButton` hook in `proxy/src/lib.rs`.
#[inline]
pub fn should_block_sdl_gamepad_button(sdl_button: i32) -> bool {
    let mask = xinput_suppress_mask();
    if mask == 0 {
        return false;
    }
    if mask == 0xFFFF {
        return sdl_button >= 0;
    }
    (mask & sdl_gamepad_button_to_xinput_bit(sdl_button)) != 0
}

/// Returns whether Win32 IAT input hooks are enabled (`true` by default; `input_hooks=0` in
/// `M0Config.ini` disables detours and falls back cleanly to polled input).
#[inline]
pub fn input_hooks_enabled() -> bool {
    INPUT_HOOKS_MIRROR.load(Ordering::Relaxed)
}

#[inline]
pub fn register_window_hwnd(hwnd: usize) {
    let prev = ACTIVE_HWND.swap(hwnd, Ordering::AcqRel);
    hdr_ctl::set_active_hwnd(hwnd);
    neural_engine::register_target_hwnd(hwnd);
    if hwnd != 0 && hwnd != prev
        && let Some(rt_lock) = RUNTIME.get()
        && let Ok(mut rt) = rt_lock.try_lock()
        && rt.menu.hw.update_display_for_hwnd(hwnd)
    {
        neural_engine::report_host_pacing_hints(rt.menu.hw.display_hz, rt.menu.cfg.fps_cap);
        rt.menu.dirty_ui = true;
    }
}

#[cfg(windows)]
fn is_active_hwnd_visible_and_focused() -> bool {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::System::Threading::GetCurrentProcessId;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GA_ROOTOWNER, GetAncestor, GetForegroundWindow, GetWindowThreadProcessId, IsIconic,
        IsWindow, IsWindowVisible,
    };
    let raw = ACTIVE_HWND.load(Ordering::Acquire);
    if raw == 0 {
        return false;
    }
    let hwnd = raw as HWND;
    unsafe {
        if IsWindow(hwnd) == 0 || IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 {
            return false;
        }
        let fg = GetForegroundWindow();
        if fg.is_null() {
            return false;
        }
        let self_pid = GetCurrentProcessId();
        let mut fg_pid = 0u32;
        GetWindowThreadProcessId(fg, &mut fg_pid);
        if fg_pid == self_pid {
            return true;
        }
        let root = GetAncestor(fg, GA_ROOTOWNER);
        if !root.is_null() && root != fg {
            let mut root_pid = 0u32;
            GetWindowThreadProcessId(root, &mut root_pid);
            if root_pid == self_pid {
                return true;
            }
        }
        false
    }
}

#[cfg(not(windows))]
fn is_active_hwnd_visible_and_focused() -> bool {
    false
}

/// Signals completed host `SwapChain::Present()` and advances the cold-boot DLSS 5 readiness gate.
#[inline]
pub fn on_host_present_completed() {
    neural_engine::notify_host_present();
    if !neural_engine::is_boot_render_ready() {
        neural_engine::step_boot_render_gate(
            mono_ms(),
            is_active_hwnd_visible_and_focused(),
            is_menu_open(),
        );
    }
}

pub fn report_swapchain_hdr(is_hdr: bool) {
    neural_engine::report_swapchain_hdr(is_hdr);
}

#[inline]
pub fn is_windows_hdr_enabled() -> bool {
    hdr_ctl::is_windows_hdr_enabled()
}

pub fn on_game_window_destroyed(hwnd: usize) {
    let active = ACTIVE_HWND.load(Ordering::Acquire);
    if active == 0 || active == hwnd {
        hdr_ctl::restore_windows_hdr_on_exit();
    }
}

#[cfg(windows)]
fn wake_window_loop() {
    let hwnd = ACTIVE_HWND.load(Ordering::Acquire);
    if hwnd != 0 {
        unsafe {
            let _ = windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(
                hwnd as windows_sys::Win32::Foundation::HWND,
                0, // WM_NULL
                0,
                0,
            );
        }
    }
}

#[cfg(not(windows))]
fn wake_window_loop() {}

fn runtime() -> &'static Mutex<Runtime> {
    RUNTIME.get_or_init(|| {
        let hw = HardwareProfile::detect_basic();
        let stuff = config::resolve_stuff_dir();
        let (cfg, needs_first_boot_tune) = BoostConfig::load_with_status(&stuff, &hw);
        let menu = BoostMenuState::new_with_boot_flag(cfg, hw, needs_first_boot_tune);
        sync_mirrors(&menu);
        Mutex::new(Runtime {
            menu,
            renderer: BoostRenderer::new(),
            last_hud_redraw: Instant::now() - Duration::from_secs(1),
            last_frame_at: Instant::now(),
            cached_preview_bg: Vec::new(),
            gpu_has_overlay_pixels: false,
        })
    })
}

fn sync_mirrors(menu: &BoostMenuState) {
    let was_open = MENU_OPEN_MIRROR.swap(menu.open, Ordering::AcqRel);
    if menu.open != was_open {
        if was_open && !menu.open {
            // 300 ms release latch so releasing Backspace/Esc/Arrows after closing never bleeds!
            CLOSE_LATCH_UNTIL_MS.store(mono_ms().saturating_add(300), Ordering::Relaxed);
            // Arm ANIMATING_MIRROR immediately so the closing fade & GPU texture clear run right away
            // even when HUD/toasts are off and the menu had already settled idle at open_t = 1.0!
            ANIMATING_MIRROR.store(true, Ordering::Release);
        }
        wake_window_loop();
    }
    m0_trainer_engine::sync_menu_open(menu.open);
    neural_engine::sync_menu_open(menu.open && menu.submenu == menu::SubmenuId::Dlss5Engine);
    let mod_only = menu.cfg.mod_menu_only;
    MOD_MENU_ONLY_MIRROR.store(mod_only, Ordering::Release);
    MOUSE_NAV_MIRROR.store(menu.cfg.mouse_nav, Ordering::Relaxed);
    INPUT_HOOKS_MIRROR.store(menu.cfg.input_hooks, Ordering::Relaxed);
    HUD_ENABLED_MIRROR.store(menu.cfg.hud_enabled && !mod_only, Ordering::Release);
    TOAST_ACTIVE_MIRROR.store(menu.toast.is_some(), Ordering::Release);
    telemetry::set_reflex2_active(
        !mod_only
            && menu.hw.supports_reflex2()
            && menu.cfg.reflex_mode == config::ReflexMode::Reflex2FrameWarp,
    );
    QUICK_HOTKEYS_MIRROR.store(menu.cfg.quick_hotkeys && !mod_only, Ordering::Relaxed);
    NEURAL_CLARITY_MIRROR.store(
        if mod_only {
            0
        } else {
            menu.cfg.neural_clarity as u8
        },
        Ordering::Relaxed,
    );
    PIC_PRESET_MIRROR.store(menu.cfg.picture.preset as u8, Ordering::Relaxed);
    let pic = menu
        .cfg
        .picture
        .resolve_effective(m0_trainer_engine::cached_world_clock_hm());
    PIC_SHARPEN_MIRROR.store(pic.sharpen_pct, Ordering::Relaxed);
    PIC_CLARITY_MIRROR.store(pic.clarity_pct, Ordering::Relaxed);
    PIC_DEHAZE_MIRROR.store(pic.dehaze_pct, Ordering::Relaxed);
    PIC_BRIGHTNESS_MIRROR.store(pic.brightness_pct, Ordering::Relaxed);
    PIC_CONTRAST_MIRROR.store(pic.contrast_pct, Ordering::Relaxed);
    PIC_GAMMA_MIRROR.store(pic.gamma_pct, Ordering::Relaxed);
    PIC_VIBRANCE_MIRROR.store(pic.vibrance_pct, Ordering::Relaxed);
    PIC_SATURATION_MIRROR.store(pic.saturation_pct, Ordering::Relaxed);
    PIC_TEMPERATURE_MIRROR.store(pic.temperature_pct, Ordering::Relaxed);
    PIC_SHADOW_LIFT_MIRROR.store(pic.shadow_lift_pct, Ordering::Relaxed);
    PIC_VIGNETTE_MIRROR.store(pic.vignette_pct, Ordering::Relaxed);
    PIC_SPLIT_MIRROR.store(pic.split_compare, Ordering::Relaxed);
    RS_ANTI_BLUR_MIRROR.store(menu.cfg.rs_anti_blur, Ordering::Relaxed);
    RS_MOTION_SHARP_PCT_MIRROR.store(menu.cfg.rs_motion_sharpness_pct.min(100), Ordering::Relaxed);
    OPEN_VK_MIRROR.store(menu.cfg.open_vk, Ordering::Relaxed);
    TRAINER_VK_MIRROR.store(menu.cfg.trainer_vk, Ordering::Relaxed);
    WAYPOINT_VK_MIRROR.store(menu.cfg.waypoint_vk, Ordering::Relaxed);
    DELIVER_VEH_VK_MIRROR.store(menu.cfg.deliver_veh_vk, Ordering::Relaxed);
    OPEN_PAD_MIRROR.store(menu.cfg.open_pad, Ordering::Relaxed);
    TRAINER_PAD_MIRROR.store(menu.cfg.trainer_pad, Ordering::Relaxed);
    WAYPOINT_PAD_MIRROR.store(menu.cfg.waypoint_pad, Ordering::Relaxed);
    DELIVER_VEH_PAD_MIRROR.store(menu.cfg.deliver_veh_pad, Ordering::Relaxed);
    FPS_CAP_MIRROR.store(if mod_only { 0 } else { menu.cfg.fps_cap }, Ordering::Relaxed);
    neural_engine::report_host_pacing_hints(
        menu.hw.display_hz,
        if mod_only { 0 } else { menu.cfg.fps_cap },
    );
}

fn resolve_trainer_data_dir() -> PathBuf {
    let primary = config::resolve_stuff_dir().join("trainer");
    if primary.join("rvas.json").is_file() {
        return primary;
    }
    if let Ok(exe) = std::env::current_exe() {
        for anc in exe.ancestors().skip(1).take(4) {
            let cand = anc.join("assets").join("trainer");
            if cand.join("rvas.json").is_file() {
                return cand;
            }
        }
    }
    primary
}

#[inline]
pub fn try_consume_telekinesis_wheel(delta: i32) -> bool {
    if m0_trainer_engine::telekinesis_wheel_capture_active() {
        m0_trainer_engine::push_telekinesis_wheel_delta(delta);
        true
    } else {
        false
    }
}

fn sync_host_config_silent(cfg: &config::BoostConfig, hw: &config::HardwareProfile) {
    if injector::is_lmb_process() {
        return;
    }
    if injector::is_vodka_process() || injector::is_bogdy_process() {
        let _ = injector::sync_to_larp_files(cfg, hw);
    } else {
        let _ = injector::sync_options_ini_at(&injector::resolve_options_ini_path(), cfg, hw);
    }
}

fn run_deferred_io(io: DeferredIo) {
    let stuff_dir = config::resolve_stuff_dir();
    let mark_internal_save = || {
        LAST_INTERNAL_INI_SAVE_MS.store(mono_ms(), Ordering::Relaxed);
    };
    match io {
        DeferredIo::None => {}
        DeferredIo::SaveIniSilent(cfg) => {
            mark_internal_save();
            let _ = cfg.save(&stuff_dir);
        }
        DeferredIo::SaveAndSyncOptionsSilent(cfg, hw) => {
            mark_internal_save();
            let _ = cfg.save(&stuff_dir);
            sync_host_config_silent(&cfg, &hw);
        }
        DeferredIo::SaveIniWithToast(cfg) => {
            mark_internal_save();
            let res = cfg.save(&stuff_dir);
            let mut rt = runtime().lock().unwrap_or_else(|e| e.into_inner());
            match res {
                Ok(p) => rt.menu.push_toast(
                    format!(
                        "Saved {}",
                        p.file_name().unwrap_or_default().to_string_lossy()
                    ),
                    true,
                ),
                Err(e) => rt.menu.push_toast(format!("Save failed: {e}"), false),
            }
            sync_mirrors(&rt.menu);
        }
        DeferredIo::SaveCustomSlot(cfg, slot) => {
            let res = cfg.save_custom_slot(&stuff_dir, slot);
            let _ = cfg.save(&stuff_dir);
            let mut rt = runtime().lock().unwrap_or_else(|e| e.into_inner());
            rt.menu.refresh_slot_flags();
            rt.menu.rebuild_items();
            match res {
                Ok(_) => rt
                    .menu
                    .push_toast(format!("Saved current profile -> Custom Slot #{slot}"), true),
                Err(e) => rt
                    .menu
                    .push_toast(format!("Slot #{slot} save failed: {e}"), false),
            }
            sync_mirrors(&rt.menu);
        }
        DeferredIo::LoadCustomSlot(slot, hw) => {
            match BoostConfig::load_custom_slot(&stuff_dir, slot, &hw) {
                Ok(mut loaded) => {
                    loaded.mark_vodka_sync(config::VodkaSyncMask::ALL);
                    let _ = loaded.save(&stuff_dir);
                    sync_host_config_silent(&loaded, &hw);
                    loaded.clear_vodka_sync();
                    governor::update_config(&loaded);
                    if loaded.dlss5_enabled {
                        neural_engine::mark_boot_ready_and_start(&loaded);
                    } else {
                        neural_engine::update_config(&loaded);
                    }
                    let mut rt = runtime().lock().unwrap_or_else(|e| e.into_inner());
                    rt.menu.cfg = loaded;
                    rt.menu.restart_needed = true;
                    rt.menu.refresh_slot_flags();
                    rt.menu.rebuild_items();
                    rt.menu.push_toast(
                        format!(
                            "Loaded Custom Slot #{slot} — click Sync & Restart for engine switches!"
                        ),
                        true,
                    );
                    sync_mirrors(&rt.menu);
                }
                Err(e) => {
                    let mut rt = runtime().lock().unwrap_or_else(|e| e.into_inner());
                    rt.menu.push_toast(format!("{e}"), false);
                    sync_mirrors(&rt.menu);
                }
            }
        }
        DeferredIo::SyncLarpFiles(cfg, hw) => {
            let _ = cfg.save(&stuff_dir);
            let res = injector::sync_to_larp_files(&cfg, &hw);
            let mut rt = runtime().lock().unwrap_or_else(|e| e.into_inner());
            match res {
                Ok(what) => {
                    rt.menu.push_toast(format!("Synced -> {what} (Apply & Restart Larp!)"), true);
                }
                Err(e) => rt.menu.push_toast(format!("Sync failed: {e}"), false),
            }
            sync_mirrors(&rt.menu);
        }
        DeferredIo::SyncAndRestartLarp(cfg, hw) => {
            neural_engine::shutdown();
            match injector::sync_and_restart_larp(&cfg, &hw) {
                Ok(()) => {
                    let mut rt = runtime().lock().unwrap_or_else(|e| e.into_inner());
                    rt.menu
                        .push_toast("Synced Larp config — restarting cleanly...", true);
                    sync_mirrors(&rt.menu);
                }
                Err(e) => {
                    let mut rt = runtime().lock().unwrap_or_else(|e| e.into_inner());
                    rt.menu.push_toast(format!("{e}"), false);
                    sync_mirrors(&rt.menu);
                }
            }
        }
        DeferredIo::LaunchNvidiaHeapFix => {
            let res = injector::launch_nvidia_heap_fix();
            let mut rt = runtime().lock().unwrap_or_else(|e| e.into_inner());
            match res {
                Ok(msg) => rt.menu.push_toast(msg, true),
                Err(e) => rt.menu.push_toast(e, false),
            }
            sync_mirrors(&rt.menu);
        }
        DeferredIo::ZipSanitizedLogs => {
            let res = injector::run_larp_zip_logs();
            let mut rt = runtime().lock().unwrap_or_else(|e| e.into_inner());
            match res {
                Ok(msg) => rt.menu.push_toast(msg, true),
                Err(e) => rt.menu.push_toast(e, false),
            }
            sync_mirrors(&rt.menu);
        }
        DeferredIo::LaunchNeuralScreen => {
            let res = injector::launch_external_neuralscreen();
            let mut rt = runtime().lock().unwrap_or_else(|e| e.into_inner());
            match res {
                Ok(msg) => rt.menu.push_toast(msg, true),
                Err(e) => rt.menu.push_toast(e, false),
            }
            sync_mirrors(&rt.menu);
        }
        DeferredIo::LaunchZroxMod => {
            let res = injector::launch_zrox_mod();
            let mut rt = runtime().lock().unwrap_or_else(|e| e.into_inner());
            match res {
                Ok(msg) => rt.menu.push_toast(msg, true),
                Err(e) => rt.menu.push_toast(e, false),
            }
            sync_mirrors(&rt.menu);
        }
        DeferredIo::CheckGithubUpdateNow => {
            updater::spawn_check_with_callback(|st| {
                let mut rt = runtime().lock().unwrap_or_else(|e| e.into_inner());
                let (msg, ok) = match st {
                    updater::UpdateState::UpdateAvailable { latest_tag, .. } => (
                        format!(
                            "M0 Update Available: {latest_tag}! Click 'Download & Install M0 Update' in Diagnostics."
                        ),
                        true,
                    ),
                    updater::UpdateState::UpdateApplied { latest_tag, .. } => (
                        format!(
                            "M0 {latest_tag} already installed! Click 'Apply & Restart Larp' to load it."
                        ),
                        true,
                    ),
                    updater::UpdateState::Downloading { latest_tag, .. } => (
                        format!("Downloading M0 {latest_tag} in background..."),
                        true,
                    ),
                    updater::UpdateState::UpToDate { latest_tag } => {
                        (format!("M0 Mod Menu is up to date ({latest_tag})!"), true)
                    }
                    updater::UpdateState::Offline(err) => {
                        (format!("Update check offline: {err}"), false)
                    }
                    _ => ("Checking GitHub for updates...".into(), true),
                };
                rt.menu.push_toast(msg, ok);
                rt.menu.rebuild_items();
                sync_mirrors(&rt.menu);
            });
        }
        DeferredIo::InstallGithubUpdateNow => {
            updater::spawn_in_game_install_update(|res| {
                let mut rt = runtime().lock().unwrap_or_else(|e| e.into_inner());
                match res {
                    Ok(msg) => rt.menu.push_toast(msg, true),
                    Err(e) => rt.menu.push_toast(e, false),
                }
                rt.menu.rebuild_items();
                sync_mirrors(&rt.menu);
            });
        }
        DeferredIo::OpenReleasePage(url) => {
            let res = updater::open_url_in_browser(&url);
            let mut rt = runtime().lock().unwrap_or_else(|e| e.into_inner());
            match res {
                Ok(()) => {
                    let msg = if url.contains("AntiDajjal/m0-mod-menu") {
                        "Opened M0 Mod Menu GitHub Releases in your browser!"
                    } else if url.contains("AMDLSS5") {
                        "Opened Wehaveall/AMDLSS5 Releases in your browser!"
                    } else if url.contains("DLSS-NR-on-AMD") {
                        "Opened danielblnc/DLSS-NR-on-AMD (NeuralHub) Releases in your browser!"
                    } else if url.contains("FidelityFX-SDK") {
                        "Opened AMD FidelityFX SDK v2.4.0 (FSR 4.1.2) in your browser!"
                    } else {
                        "Opened link in your browser!"
                    };
                    rt.menu.push_toast(msg, true);
                }
                Err(e) => rt.menu.push_toast(e, false),
            }
            sync_mirrors(&rt.menu);
        }
        DeferredIo::ApplyAmdF10Profile(disable_f10_fg) => {
            let res = injector::apply_amd_f10_profile(disable_f10_fg);
            let mut rt = runtime().lock().unwrap_or_else(|e| e.into_inner());
            let _ = rt.menu.cfg.save(&stuff_dir);
            sync_host_config_silent(&rt.menu.cfg, &rt.menu.hw);
            rt.menu.cfg.clear_vodka_sync();
            match res {
                Ok(msg) => rt.menu.push_toast(msg, true),
                Err(e) => rt.menu.push_toast(e, false),
            }
            rt.menu.rebuild_items();
            rt.menu.dirty_ui = true;
            sync_mirrors(&rt.menu);
        }
        DeferredIo::OptimizeOptiScalerV10(cfg, hw) => {
            let res = injector::optimize_optiscaler_v10_in_larp(&cfg, &hw);
            let mut rt = runtime().lock().unwrap_or_else(|e| e.into_inner());
            let _ = cfg.save(&stuff_dir);
            match res {
                Ok(msg) => rt.menu.push_toast(msg, true),
                Err(e) => rt.menu.push_toast(e, false),
            }
            rt.menu.rebuild_items();
            rt.menu.dirty_ui = true;
            sync_mirrors(&rt.menu);
        }
        DeferredIo::DisableLarpF10Fg => {
            let res = injector::set_larp_f10_framegen_off();
            let mut rt = runtime().lock().unwrap_or_else(|e| e.into_inner());
            // Keep F10 profile on KeepUserCurrent so next sync won't immediately re-enable F10 FG.
            rt.menu.cfg.f10_picture_target = config::F10PictureTarget::KeepUserCurrent;
            let _ = rt.menu.cfg.save(&stuff_dir);
            neural_engine::update_config(&rt.menu.cfg);
            match res {
                Ok(msg) => rt.menu.push_toast(msg, true),
                Err(e) => rt.menu.push_toast(e, false),
            }
            rt.menu.rebuild_items();
            rt.menu.dirty_ui = true;
            sync_mirrors(&rt.menu);
        }
    }
}

#[inline]
pub fn is_rs_anti_blur_enabled() -> bool {
    RS_ANTI_BLUR_MIRROR.load(Ordering::Relaxed)
}

/// Lock-free accumulator called from `proxy/src/lib.rs` `WndProc` (`WM_INPUT` raw mouse look)
/// whenever the menu is closed so mouse camera pans also trigger Motion-Adaptive Luma RCAS.
#[inline]
pub fn report_mouse_camera_delta(dx: i32, dy: i32) {
    if !RS_ANTI_BLUR_MIRROR.load(Ordering::Relaxed) {
        return;
    }
    let mag = dx.unsigned_abs().saturating_add(dy.unsigned_abs()).min(400);
    if mag > 0 {
        PENDING_MOUSE_PAN_MAG.fetch_add(mag, Ordering::Relaxed);
    }
}

/// Pure lock-free helper that computes effective `(sharpen, local_contrast, shadow_lift, vibrance)`
/// combining static `NeuralClarityMode` + OptiScaler v10-style Motion-Adaptive Luma RCAS driven by
/// live Right-Stick (`s_thumb_rx`/`s_thumb_ry`) & mouse camera angular velocity.
/// Returns `None` when `NeuralClarity == Off` AND camera is still -> literal **0.00 ms** GPU cost!
#[inline]
pub fn compute_clarity_and_motion_params(
    mode: config::NeuralClarityMode,
    rs_anti_blur: bool,
    rs_motion_sharpness_pct: u32,
    camera_motion_x1000: u32,
) -> Option<[f32; 4]> {
    let base = mode.shader_params();
    let motion_boost = if rs_anti_blur && camera_motion_x1000 >= 35 {
        let vel = (camera_motion_x1000.min(1000) as f32) / 1000.0;
        let strength = (rs_motion_sharpness_pct.min(100) as f32) / 100.0;
        (vel * strength * 1.10).clamp(0.0, 0.95)
    } else {
        0.0
    };
    match base {
        Some([s, lc, sl, vib]) => Some([(s + motion_boost * 0.65).min(1.0), lc, sl, vib]),
        None if motion_boost >= 0.04 => Some([motion_boost, 0.0, 0.0, 0.0]),
        None => None,
    }
}

/// Pure lock-free helper combining the live `PictureSettings` studio, legacy `NeuralClarityMode`,
/// and OptiScaler v10-style Motion-Adaptive Luma RCAS driven by Right-Stick & mouse camera pans.
/// Returns `None` when all visual controls are neutral AND camera is still -> **0.00 ms** GPU cost!
#[inline]
pub fn compute_picture_and_motion_params(
    pic: config::PictureSettings,
    mode: config::NeuralClarityMode,
    rs_anti_blur: bool,
    rs_motion_sharpness_pct: u32,
    camera_motion_x1000: u32,
) -> Option<[f32; 12]> {
    let motion_boost = if rs_anti_blur && camera_motion_x1000 >= 35 {
        let vel = (camera_motion_x1000.min(1000) as f32) / 1000.0;
        let strength = (rs_motion_sharpness_pct.min(100) as f32) / 100.0;
        (vel * strength * 1.10).clamp(0.0, 0.95)
    } else {
        0.0
    };
    if !pic.is_neutral() {
        let mut p = pic.to_shader_params();
        p[0] = (p[0] + motion_boost * 0.65).min(1.0);
        return Some(p);
    }
    match mode.shader_params() {
        Some([s, lc, sl, vib]) => Some([
            (s + motion_boost * 0.65).min(1.0),
            lc,
            sl,
            vib,
            0.0,
            0.0,
            1.0,
            0.0,
            0.0,
            0.0,
            0.0,
            if pic.split_compare { 0.5 } else { 0.0 },
        ]),
        None if motion_boost >= 0.04 => Some([
            motion_boost,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            1.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
        ]),
        None => None,
    }
}

#[inline]
pub fn neural_clarity_params() -> Option<[f32; 12]> {
    if neural_engine::should_pause_clarity_shader() {
        return None;
    }
    let preset = config::PicturePreset::from_u8(PIC_PRESET_MIRROR.load(Ordering::Relaxed));
    let pic = if preset == config::PicturePreset::AutoDayNight {
        config::PictureSettings {
            preset,
            split_compare: PIC_SPLIT_MIRROR.load(Ordering::Relaxed),
            ..config::PictureSettings::from_preset(preset)
        }
        .resolve_effective(m0_trainer_engine::cached_world_clock_hm())
    } else {
        config::PictureSettings {
            preset: config::PicturePreset::Custom,
            sharpen_pct: PIC_SHARPEN_MIRROR.load(Ordering::Relaxed),
            clarity_pct: PIC_CLARITY_MIRROR.load(Ordering::Relaxed),
            dehaze_pct: PIC_DEHAZE_MIRROR.load(Ordering::Relaxed),
            brightness_pct: PIC_BRIGHTNESS_MIRROR.load(Ordering::Relaxed),
            contrast_pct: PIC_CONTRAST_MIRROR.load(Ordering::Relaxed),
            gamma_pct: PIC_GAMMA_MIRROR.load(Ordering::Relaxed),
            vibrance_pct: PIC_VIBRANCE_MIRROR.load(Ordering::Relaxed),
            saturation_pct: PIC_SATURATION_MIRROR.load(Ordering::Relaxed),
            temperature_pct: PIC_TEMPERATURE_MIRROR.load(Ordering::Relaxed),
            shadow_lift_pct: PIC_SHADOW_LIFT_MIRROR.load(Ordering::Relaxed),
            vignette_pct: PIC_VIGNETTE_MIRROR.load(Ordering::Relaxed),
            split_compare: PIC_SPLIT_MIRROR.load(Ordering::Relaxed),
        }
    };
    compute_picture_and_motion_params(
        pic,
        config::NeuralClarityMode::from_u8(NEURAL_CLARITY_MIRROR.load(Ordering::Relaxed)),
        RS_ANTI_BLUR_MIRROR.load(Ordering::Relaxed),
        RS_MOTION_SHARP_PCT_MIRROR.load(Ordering::Relaxed),
        CAMERA_MOTION_X1000.load(Ordering::Relaxed),
    )
}

#[inline]
pub fn has_overlay_to_draw() -> bool {
    MENU_OPEN_MIRROR.load(Ordering::Acquire)
        || ANIMATING_MIRROR.load(Ordering::Acquire)
        || HUD_ENABLED_MIRROR.load(Ordering::Acquire)
        || TOAST_ACTIVE_MIRROR.load(Ordering::Acquire)
        || m0_trainer_engine::chaos_hud_active()
        || neural_clarity_params().is_some()
}

#[inline]
pub fn is_menu_open() -> bool {
    MENU_OPEN_MIRROR.load(Ordering::Acquire)
}

#[inline]
pub fn is_mod_menu_only() -> bool {
    MOD_MENU_ONLY_MIRROR.load(Ordering::Relaxed)
}

#[inline]
pub fn is_mouse_nav_enabled() -> bool {
    MOUSE_NAV_MIRROR.load(Ordering::Relaxed)
}

#[inline]
pub fn open_key_vk() -> u32 {
    OPEN_VK_MIRROR.load(Ordering::Relaxed)
}

#[inline]
pub fn trainer_key_vk() -> u32 {
    TRAINER_VK_MIRROR.load(Ordering::Relaxed)
}

#[inline]
pub fn waypoint_key_vk() -> u32 {
    WAYPOINT_VK_MIRROR.load(Ordering::Relaxed)
}

#[inline]
pub fn deliver_veh_key_vk() -> u32 {
    DELIVER_VEH_VK_MIRROR.load(Ordering::Relaxed)
}

#[inline]
pub fn open_pad_mask() -> u32 {
    OPEN_PAD_MIRROR.load(Ordering::Relaxed)
}

#[inline]
pub fn trainer_pad_mask() -> u32 {
    TRAINER_PAD_MIRROR.load(Ordering::Relaxed)
}

#[inline]
pub fn waypoint_pad_mask() -> u32 {
    WAYPOINT_PAD_MIRROR.load(Ordering::Relaxed)
}

#[inline]
pub fn deliver_veh_pad_mask() -> u32 {
    DELIVER_VEH_PAD_MIRROR.load(Ordering::Relaxed)
}

#[inline]
pub fn pad_capture_slot() -> u8 {
    PAD_CAPTURE_SLOT_MIRROR.load(Ordering::Acquire)
}

#[inline]
pub fn set_pad_capture_slot(slot: u8) {
    PAD_CAPTURE_HOLD_MIRROR.store(0, Ordering::Relaxed);
    PAD_CAPTURE_SLOT_MIRROR.store(slot, Ordering::Release);
}

#[inline]
pub fn pad_capture_hold_mask() -> u32 {
    PAD_CAPTURE_HOLD_MIRROR.load(Ordering::Relaxed)
}

#[inline]
pub fn detected_controller_kind() -> gamepad::ControllerKind {
    gamepad::ControllerKind::from_u8(PAD_CONTROLLER_KIND_MIRROR.load(Ordering::Relaxed))
}

#[inline]
pub fn fps_cap() -> u32 {
    if MOD_MENU_ONLY_MIRROR.load(Ordering::Relaxed) {
        return 0;
    }
    let user_cap = FPS_CAP_MIRROR.load(Ordering::Relaxed);
    if user_cap > 0 {
        user_cap
    } else {
        neural_engine::active_auto_game_fps_cap()
    }
}

/// Live virtual canvas map size `(map_w, map_h)` corresponding to the full client window rect
/// for exact inverse mouse hit-testing at any resolution (4K, 1440p, 1080p, ultrawide) & UI scale.
#[inline]
pub fn overlay_canvas_map_size() -> (f32, f32) {
    let w = (OVERLAY_MAP_W_X100.load(Ordering::Relaxed) as f32 / 100.0).max(640.0);
    let h = (OVERLAY_MAP_H_X100.load(Ordering::Relaxed) as f32 / 100.0).max(360.0);
    (w, h)
}

pub fn push_mouse_wheel(delta: i32) {
    PENDING_WHEEL.fetch_add(delta, Ordering::Relaxed);
}

pub fn on_canvas_mouse_move(cx: i32, cy: i32) {
    if !is_menu_open() || !is_mouse_nav_enabled() {
        return;
    }
    let io = {
        let mut rt = runtime().lock().unwrap_or_else(|e| e.into_inner());
        let io = rt.menu.on_mouse_hover(cx, cy);
        sync_mirrors(&rt.menu);
        io
    };
    run_deferred_io(io);
}

pub fn on_canvas_mouse_up() {
    let mut rt = runtime().lock().unwrap_or_else(|e| e.into_inner());
    rt.menu.on_mouse_up();
}

pub fn on_canvas_mouse_click(cx: i32, cy: i32, is_right: bool) -> bool {
    if !is_menu_open() || !is_mouse_nav_enabled() {
        return false;
    }
    let (consumed, io) = {
        let mut rt = runtime().lock().unwrap_or_else(|e| e.into_inner());
        if !is_right && rt.menu.hit_test_preset_chip(cx, cy) {
            let io = rt.menu.cycle_quick_preset();
            sync_mirrors(&rt.menu);
            (true, io)
        } else if !is_right && let Some(to_trainer) = rt.menu.hit_test_mode_tabs(cx, cy) {
            rt.menu.switch_mode_tab(to_trainer);
            sync_mirrors(&rt.menu);
            (true, DeferredIo::None)
        } else if !is_right && let Some(tab) = rt.menu.hit_test_subtabs(cx, cy) {
            rt.menu.set_active_subtab(tab);
            sync_mirrors(&rt.menu);
            (true, DeferredIo::None)
        } else if !is_right && rt.menu.hit_test_back_button(cx, cy) {
            rt.menu.go_back();
            sync_mirrors(&rt.menu);
            (true, DeferredIo::None)
        } else if !is_right && let Some((idx, frac)) = rt.menu.hit_test_slider_track(cx, cy) {
            rt.menu.dragging_slider_idx = Some(idx);
            let io = rt.menu.set_slider_fraction(idx, frac);
            sync_mirrors(&rt.menu);
            (true, io)
        } else if let Some(idx) = rt.menu.hit_test_canvas(cx, cy) {
            rt.menu.cursor = idx;
            let io = if is_right {
                if !rt.menu.items[idx].action.is_non_stepper_button()
                    && matches!(
                        rt.menu.items[idx].right,
                        menu::ItemRight::Value(_)
                            | menu::ItemRight::Slider { .. }
                            | menu::ItemRight::Segmented { .. }
                    )
                {
                    rt.menu.activate(-1)
                } else if matches!(rt.menu.items[idx].right, menu::ItemRight::Toggle(_)) {
                    rt.menu.activate(0)
                } else {
                    rt.menu.go_back();
                    DeferredIo::None
                }
            } else {
                let delta = rt.menu.hit_test_value_click_delta(cx, idx);
                rt.menu.activate(delta)
            };
            sync_mirrors(&rt.menu);
            (true, io)
        } else if rt.menu.is_inside_menu_card(cx, cy) {
            if is_right {
                rt.menu.go_back();
                sync_mirrors(&rt.menu);
            }
            (true, DeferredIo::None)
        } else {
            (false, DeferredIo::None)
        }
    };
    run_deferred_io(io);
    consumed
}

pub fn on_dxgi_early_init(dll_dir: Option<PathBuf>) {
    if let Some(dir) = dll_dir {
        config::set_base_dir(dir);
    }
    let (cfg, hw, lmb_host) = {
        let mut rt = runtime().lock().unwrap_or_else(|e| e.into_inner());
        let lmb = injector::is_lmb_process();
        if lmb {
            rt.menu.cfg.mod_menu_only = true;
        }
        (rt.menu.cfg.clone(), rt.menu.hw.clone(), lmb)
    };
    if cfg.mod_menu_only {
        config::append_boost_log(if lmb_host {
            "larp-more-better (LMB) host detected — F4 Trainer + Live Picture Studio mode active (LarpCity Boost/INI overrides disabled)"
        } else {
            "F4 Mod Menu Only mode active — skipped Phase A Larp INI/env performance injection"
        });
        return;
    }
    injector::apply_phase_a_early(&cfg, &hw);
}

/// Initializes M0 when loaded outside `bin\dxgi.dll` (`Larp\mods\M0ModMenu.dll` for crash-free
/// AMDNR / OptiScaler coexistence on Larp, OR live-injected into Darner / Victory / Foxhunter /
/// Vodka / Clancy / Larp via `M0-Trainer-Only.exe`).
///
/// - On **Larp (`larp.exe`)** with `mod_menu_only = false` (installed by `M0-Mod-Menu-Larp.exe`
///   alongside AMDNR / OptiScaler): keeps the **FULL Booster + AMD Hub + Picture Settings + HUD +
///   Trainer** active with zero `bin\dxgi.dll` conflict!
/// - On **all other PC ports** (Darner, Victory, Foxhunter, Vodka, Clancy) or when `mod_menu_only`
///   is enabled (`M0-Trainer-Only.exe`): runs pure **`[F4]` Trainer + Live Picture Settings** with
///   zero Larp INI/env/Boost/HUD interference.
pub fn on_standalone_init(dll_dir: Option<PathBuf>) {
    if let Some(dir) = dll_dir {
        config::set_base_dir(dir);
    }
    let larp_host = injector::is_larp_process();
    let lmb_host = injector::is_lmb_process();
    let cfg = {
        let mut rt = runtime().lock().unwrap_or_else(|e| e.into_inner());
        if !larp_host || lmb_host {
            rt.menu.cfg.mod_menu_only = true;
        }
        if rt.menu.cfg.mod_menu_only {
            rt.menu.pending_first_boot_tune = false;
            rt.menu.submenu = menu::SubmenuId::TrainerHome;
            rt.menu.stack.clear();
            rt.menu.cursor = 0;
        } else {
            // Full Booster coexistence via Larp\mods\M0ModMenu.dll (alongside AMDNR / OptiScaler):
            // probe real DXGI GPU/VRAM so AMD Radeon RX 6000/7000/9000 + AMD Hub render accurately!
            if rt.menu.hw.vram_mb == 0 {
                rt.menu.hw.probe_dxgi_now();
            }
            if rt.menu.maybe_apply_first_boot_auto_tune() {
                let _ = rt.menu.cfg.save(&config::resolve_stuff_dir());
            }
        }
        rt.menu.rebuild_items();
        rt.menu.dirty_ui = true;
        sync_mirrors(&rt.menu);
        rt.menu.cfg.clone()
    };
    if !OVERLAY_BOOTED.swap(true, Ordering::AcqRel) {
        if !cfg.mod_menu_only {
            governor::start(cfg.clone());
            updater::spawn_background_check_and_auto_update(
                cfg.auto_check_updates,
                cfg.auto_install_updates,
            );
        }
        m0_trainer_engine::set_log_callback(config::append_boost_log);
        m0_trainer_engine::init(resolve_trainer_data_dir());
        veh_preview::init();
        updater::cleanup_stale_larp_update_files();
        ensure_input_thread();
    }
    if cfg.mod_menu_only {
        config::append_boost_log(
            "Trainer-Only injection mode active — universal GTA VI [F4] Trainer & Live Picture Settings ready (zero dxgi.dll proxy / INI edits)",
        );
    } else {
        let host_label = if injector::is_bogdy_process() {
            "VIctory Bogdy"
        } else if injector::is_vodka_process() {
            "VODKA"
        } else {
            "Larp"
        };
        config::append_boost_log(&format!(
            "{host_label} Coexistence Full Mode active via mods\\M0ModMenu.dll — [{}] Booster + Visuals  |  [{}] Trainer (OptiScaler/AMDNR dxgi.dll untouched)",
            config::vk_display_name(cfg.open_vk),
            config::vk_display_name(cfg.trainer_vk),
        ));
    }
}

/// Displays a fresh confirmation toast as soon as the live DX12 swapchain attaches in `mods\`
/// coexistence or Trainer-Only injection mode so the user immediately sees their active hotkeys.
pub fn push_standalone_attached_toast() {
    let mut rt = runtime().lock().unwrap_or_else(|e| e.into_inner());
    let op_k = config::vk_display_name(rt.menu.cfg.open_vk);
    let tr_k = config::vk_display_name(rt.menu.cfg.trainer_vk);
    let wp_k = config::vk_display_name(rt.menu.cfg.waypoint_vk);
    let msg = if !rt.menu.cfg.mod_menu_only {
        if wp_k == "Off" {
            format!(
                "M0 v{} Ready  •  [{}] Boost & Visuals  •  [{}] Trainer",
                env!("CARGO_PKG_VERSION"),
                op_k,
                tr_k,
            )
        } else {
            format!(
                "M0 v{} Ready  •  [{}] Boost  •  [{}] Trainer  •  [{}] Waypoint",
                env!("CARGO_PKG_VERSION"),
                op_k,
                tr_k,
                wp_k,
            )
        }
    } else if wp_k == "Off" {
        format!(
            "M0 v{} Trainer Ready  •  Press [{}] for Trainer & Picture Settings",
            env!("CARGO_PKG_VERSION"),
            tr_k,
        )
    } else {
        format!(
            "M0 v{} Trainer Ready  •  [{}] Trainer & Visuals  •  [{}] Waypoint",
            env!("CARGO_PKG_VERSION"),
            tr_k,
            wp_k,
        )
    };
    rt.menu.push_toast(msg, true);
    rt.menu.dirty_ui = true;
    sync_mirrors(&rt.menu);
}

pub fn on_dxgi_pre_device_check(probed_gpu: Option<config::DxgiGpuInfo>) {
    let (cfg, hw, should_save) = {
        let mut rt = runtime().lock().unwrap_or_else(|e| e.into_inner());
        let mut saved = false;
        if let Some(info) = probed_gpu
            && rt.menu.hw.vram_mb == 0
        {
            rt.menu.hw.update_gpu_full(info);
            if !rt.menu.cfg.mod_menu_only {
                saved = rt.menu.maybe_apply_first_boot_auto_tune();
            }
            sync_mirrors(&rt.menu);
        }
        (rt.menu.cfg.clone(), rt.menu.hw.clone(), saved)
    };
    if cfg.mod_menu_only {
        return;
    }
    if should_save {
        let _ = cfg.save(&config::resolve_stuff_dir());
    }
    injector::maybe_apply_phase_b_pre_device(&cfg, &hw);
}

pub fn boot_overlay_runtime(gpu_info: Option<config::DxgiGpuInfo>) {
    let first_boot = !OVERLAY_BOOTED.swap(true, Ordering::AcqRel);
    if first_boot {
        m0_trainer_engine::set_log_callback(config::append_boost_log);
        m0_trainer_engine::init(resolve_trainer_data_dir());
        veh_preview::init();
    }
    let hwnd = ACTIVE_HWND.load(Ordering::Acquire);
    let (cfg, hw_snap, is_nv, should_save) = {
        let mut rt = runtime().lock().unwrap_or_else(|e| e.into_inner());
        if injector::is_lmb_process() {
            rt.menu.cfg.mod_menu_only = true;
        }
        let mut saved = false;
        let disp_changed = if hwnd != 0 {
            rt.menu.hw.update_display_for_hwnd(hwnd)
        } else {
            false
        };
        if let Some(info) = gpu_info {
            rt.menu.hw.update_gpu_full(info);
            if !rt.menu.cfg.mod_menu_only {
                saved = rt.menu.maybe_apply_first_boot_auto_tune();
            }
            rt.menu.rebuild_items();
            rt.menu.dirty_ui = true;
        } else if disp_changed {
            if !rt.menu.cfg.mod_menu_only {
                saved = rt.menu.maybe_apply_first_boot_auto_tune();
            }
            rt.menu.rebuild_items();
            rt.menu.dirty_ui = true;
        }
        sync_mirrors(&rt.menu);
        (rt.menu.cfg.clone(), rt.menu.hw.clone(), rt.menu.hw.is_nvidia, saved)
    };
    if should_save {
        let _ = cfg.save(&config::resolve_stuff_dir());
    }
    if !first_boot {
        return;
    }
    let auto_check_upd = cfg.auto_check_updates;
    let auto_install_upd = cfg.auto_install_updates;
    if let Some(msg) = ada_mfg::take_pending_log() {
        config::append_boost_log(&msg);
    }
    updater::cleanup_stale_larp_update_files();
    if cfg.mod_menu_only {
        config::append_boost_log(
            "F4 Mod Menu Only mode active — GTA VI Trainer [F4] ready (Boost/Governor/DLSS-5/HUD/INI injection disabled)",
        );
    } else {
        neural_engine::report_gpu_arch(&hw_snap);
        neural_engine::report_host_pacing_hints(hw_snap.display_hz, cfg.fps_cap);
        neural_engine::arm_deferred_start(&cfg);
        governor::start(cfg);
        injector::spawn_nv_heap_probe(is_nv);
    }
    updater::spawn_background_check_and_auto_update(auto_check_upd, auto_install_upd);
    ensure_input_thread();
}

#[cfg(windows)]
pub fn record_present_overlay(
    device: &windows::Win32::Graphics::Direct3D12::ID3D12Device,
    list: &windows::Win32::Graphics::Direct3D12::ID3D12GraphicsCommandList,
    back: &windows::Win32::Graphics::Direct3D12::ID3D12Resource,
    upload: &mut gpu::OverlayUploadState,
    slot: usize,
) -> bool {
    let mut rt = runtime().lock().unwrap_or_else(|e| e.into_inner());
    rt.menu.tick_periodic();
    if let Some(msg) = ada_mfg::take_pending_log() {
        config::append_boost_log(&msg);
    }
    sync_mirrors(&rt.menu);

    let now = Instant::now();
    let dt = now.duration_since(rt.last_frame_at).as_secs_f32().clamp(0.0005, 0.05);
    rt.last_frame_at = now;

    let menu_visible = rt.renderer.is_menu_visible(&rt.menu);
    let animating = rt.renderer.is_animating();

    let chaos_hud = m0_trainer_engine::chaos_hud_active();
    let hud_on = rt.menu.cfg.hud_enabled && !rt.menu.cfg.mod_menu_only;
    let want_draw = menu_visible || hud_on || rt.menu.toast.is_some() || chaos_hud;
    if !want_draw && !rt.gpu_has_overlay_pixels {
        ANIMATING_MIRROR.store(false, Ordering::Release);
        return false;
    }

    let hud_tick = (hud_on || chaos_hud)
        && rt.last_hud_redraw.elapsed() >= Duration::from_millis(if chaos_hud { 100 } else { 200 });
    // Gentle 20Hz live pulse refresh when the inspector LIVE badge is visible; full frame-rate when animating!
    let live_pulse_tick = rt.menu.open
        && rt.menu.cfg.show_impact_card
        && rt.last_hud_redraw.elapsed() >= Duration::from_millis(50);
    let dirty = if !want_draw || rt.menu.dirty_ui || animating || hud_tick || live_pulse_tick {
        rt.menu.dirty_ui = false;
        if hud_tick || live_pulse_tick {
            rt.last_hud_redraw = now;
        }
        let Runtime { menu, renderer, .. } = &mut *rt;
        let d = renderer.render_animated(menu, dt);
        Some(d)
    } else {
        None
    };
    let still_anim =
        rt.renderer.is_animating() || (rt.renderer.is_menu_visible(&rt.menu) && !rt.menu.open);
    ANIMATING_MIRROR.store(still_anim, Ordering::Release);

    let ui_scale = rt.menu.cfg.ui_scale;
    let (drew, map_w, map_h) = upload.record_upload_and_draw(
        device,
        list,
        back,
        &rt.renderer.pixels,
        dirty,
        rt.renderer.active_regions(),
        ui_scale,
        slot,
    );
    rt.gpu_has_overlay_pixels = !rt.renderer.active_regions().is_empty();
    OVERLAY_MAP_W_X100.store((map_w * 100.0).round().clamp(64_000.0, 1_000_000.0) as u32, Ordering::Relaxed);
    OVERLAY_MAP_H_X100.store((map_h * 100.0).round().clamp(36_000.0, 1_000_000.0) as u32, Ordering::Relaxed);
    drew
}

pub fn shutdown() {
    STOP_INPUT.store(true, Ordering::Release);
    ada_mfg::disarm_temporal_midpoint_fix();
    veh_preview::shutdown();
    m0_trainer_engine::shutdown();
    neural_engine::shutdown();
    governor::shutdown();
}

pub fn init_standalone_preview() {
    m0_trainer_engine::init(resolve_trainer_data_dir());
    veh_preview::init();
    let cfg = {
        let mut rt = runtime().lock().unwrap_or_else(|e| e.into_inner());
        if rt.menu.hw.vram_mb == 0 {
            rt.menu.hw.probe_dxgi_now();
        }
        let _ = rt.menu.maybe_apply_first_boot_auto_tune();
        rt.menu.open = true;
        rt.menu.rebuild_items();
        rt.menu.dirty_ui = true;
        sync_mirrors(&rt.menu);
        rt.menu.cfg.clone()
    };
    governor::start(cfg);
}

pub fn handle_preview_key(vk: u32) {
    let io = {
        let mut rt = runtime().lock().unwrap_or_else(|e| e.into_inner());
        let io = apply_nav_vk(&mut rt.menu, vk);
        sync_mirrors(&rt.menu);
        io
    };
    run_deferred_io(io);
}

pub fn tick_preview_frame() {
    let mut rt = runtime().lock().unwrap_or_else(|e| e.into_inner());
    rt.menu.tick_periodic();
    rt.menu.dirty_ui = true;
    sync_mirrors(&rt.menu);
}

pub fn render_snapshot_png(
    path: &std::path::Path,
    submenu: menu::SubmenuId,
    theme: config::ThemeId,
) -> std::io::Result<()> {
    render_snapshot_png_lang(path, submenu, theme, config::Language::English)
}

pub fn render_snapshot_png_lang(
    path: &std::path::Path,
    submenu: menu::SubmenuId,
    theme: config::ThemeId,
    lang: config::Language,
) -> std::io::Result<()> {
    m0_trainer_engine::init(resolve_trainer_data_dir());
    let sample_ms = [
        24.2, 25.0, 23.8, 24.6, 25.5, 24.1, 24.8, 26.0, 24.4, 23.9, 24.0, 25.2, 28.1, 24.0,
        23.5, 24.3, 24.4, 25.7, 24.1, 25.0, 26.2, 24.5, 23.9, 24.8, 25.3, 25.6, 24.9, 23.2,
        24.1, 25.0, 31.4, 25.1, 24.7, 24.5, 23.8, 25.2, 24.0, 24.3, 25.8, 24.6, 24.9, 23.4,
        24.2, 25.5, 24.6, 24.8, 25.2, 24.1, 23.7, 24.4, 25.1, 24.5, 24.0, 25.9, 24.2, 23.6,
    ];
    for &ms in &sample_ms {
        telemetry::push_sample_ms(ms);
    }
    let (ws, commit, free, total) = telemetry::query_process_and_system_ram();

    let mut rt = runtime().lock().unwrap_or_else(|e| e.into_inner());
    if rt.menu.hw.vram_mb == 0 {
        rt.menu.hw.probe_dxgi_now();
    }
    let hw_vram = rt.menu.hw.vram_mb.max(8_192);
    telemetry::update_memory(
        (hw_vram as f32 * 0.66) as u32,
        (hw_vram as f32 * 0.90) as u32,
        92,
        ws.max(10_400),
        commit.max(11_100),
        free.max(8_192),
        total.max(16_384),
    );
    let hw_clone = rt.menu.hw.clone();
    rt.menu.cfg.apply_hardware_auto_tune(&hw_clone);
    rt.menu.cfg.language = lang;
    rt.menu.cfg.theme = theme;
    rt.menu.cfg.hud_enabled = true;
    rt.menu.cfg.hud_sparkline = true;
    rt.menu.cfg.show_impact_card = true;
    rt.menu.open = true;
    rt.menu.submenu = submenu;
    rt.menu.cursor = if submenu == menu::SubmenuId::Main { 0 } else { 2 };
    rt.menu.rebuild_items();
    if submenu == menu::SubmenuId::TrainerVehicles {
        if let Some(pos) = rt.menu.items.iter().position(|it| {
            matches!(
                it.action,
                menu::ItemAction::Trainer(trainer_ui::TrainerAction::SpawnVehicle(_))
            ) && it.label.to_ascii_lowercase().contains("carbonizzare")
        }) {
            rt.menu.cursor = pos;
        } else if let Some(pos) = rt.menu.items.iter().position(|it| {
            matches!(
                it.action,
                menu::ItemAction::Trainer(trainer_ui::TrainerAction::SpawnVehicle(_))
            )
        }) {
            rt.menu.cursor = pos;
        }
        if let Some(h64) = rt.menu.selected_vehicle_hash() {
            let _ = veh_preview::decode_sync(h64);
        }
    }
    let Runtime { menu, renderer, .. } = &mut *rt;
    let _ = renderer.render(menu);
    gpu::write_preview_png(path, &renderer.pixels)
}

pub fn render_vehicle_snapshot_png(
    path: &std::path::Path,
    name_substr: &str,
    theme: config::ThemeId,
) -> std::io::Result<()> {
    m0_trainer_engine::init(resolve_trainer_data_dir());
    let mut rt = runtime().lock().unwrap_or_else(|e| e.into_inner());
    if rt.menu.hw.vram_mb == 0 {
        rt.menu.hw.probe_dxgi_now();
    }
    rt.menu.cfg.theme = theme;
    rt.menu.cfg.hud_enabled = true;
    rt.menu.cfg.hud_sparkline = true;
    rt.menu.cfg.show_impact_card = true;
    rt.menu.open = true;
    rt.menu.submenu = menu::SubmenuId::TrainerVehicles;
    rt.menu.cursor = 0;
    rt.menu.rebuild_items();
    let needle = name_substr.to_ascii_lowercase();
    if let Some(pos) = rt.menu.items.iter().position(|it| {
        matches!(
            it.action,
            menu::ItemAction::Trainer(trainer_ui::TrainerAction::SpawnVehicle(_))
        ) && it.label.to_ascii_lowercase().contains(&needle)
    }) {
        rt.menu.cursor = pos;
    }
    if let Some(h64) = rt.menu.selected_vehicle_hash() {
        let _ = veh_preview::decode_sync(h64);
    }
    let Runtime { menu, renderer, .. } = &mut *rt;
    let _ = renderer.render(menu);
    gpu::write_preview_png(path, &renderer.pixels)
}

pub fn render_weapon_snapshot_png(
    path: &std::path::Path,
    name_substr: &str,
    theme: config::ThemeId,
) -> std::io::Result<()> {
    m0_trainer_engine::init(resolve_trainer_data_dir());
    let mut rt = runtime().lock().unwrap_or_else(|e| e.into_inner());
    if rt.menu.hw.vram_mb == 0 {
        rt.menu.hw.probe_dxgi_now();
    }
    rt.menu.cfg.theme = theme;
    rt.menu.cfg.hud_enabled = true;
    rt.menu.cfg.hud_sparkline = true;
    rt.menu.cfg.show_impact_card = true;
    rt.menu.open = true;
    rt.menu.submenu = menu::SubmenuId::TrainerWeapons;
    rt.menu.cursor = 0;
    rt.menu.rebuild_items();
    let needle = name_substr.to_ascii_lowercase();
    if let Some(pos) = rt.menu.items.iter().position(|it| {
        matches!(
            it.action,
            menu::ItemAction::Trainer(trainer_ui::TrainerAction::GiveWeapon(_, _, _))
        ) && it.label.to_ascii_lowercase().contains(&needle)
    }) {
        rt.menu.cursor = pos;
    }
    if let Some(h32) = rt.menu.selected_weapon_hash() {
        let _ = veh_preview::decode_weapon_sync(h32);
    }
    let Runtime { menu, renderer, .. } = &mut *rt;
    let _ = renderer.render(menu);
    gpu::write_preview_png(path, &renderer.pixels)
}

pub fn render_weapon_armory_snapshot_png(
    path: &std::path::Path,
    name_substr: &str,
    theme: config::ThemeId,
) -> std::io::Result<()> {
    m0_trainer_engine::init(resolve_trainer_data_dir());
    let mut rt = runtime().lock().unwrap_or_else(|e| e.into_inner());
    if rt.menu.hw.vram_mb == 0 {
        rt.menu.hw.probe_dxgi_now();
    }
    rt.menu.cfg.theme = theme;
    rt.menu.cfg.hud_enabled = false;
    rt.menu.cfg.show_impact_card = true;
    rt.menu.open = true;
    rt.menu.submenu = menu::SubmenuId::TrainerWeaponArmory;
    rt.menu.cursor = 0;
    rt.menu.rebuild_items();
    let needle = name_substr.to_ascii_lowercase();
    if let Some(pos) = rt.menu.items.iter().position(|it| {
        matches!(
            it.action,
            menu::ItemAction::Trainer(trainer_ui::TrainerAction::GiveWeapon(_, _, _))
        ) && it.label.to_ascii_lowercase().contains(&needle)
    }) {
        rt.menu.cursor = pos;
    }
    if let Some(h32) = rt.menu.selected_weapon_hash() {
        let _ = veh_preview::decode_weapon_sync(h32);
    }
    let Runtime { menu, renderer, .. } = &mut *rt;
    let _ = renderer.render(menu);
    gpu::write_preview_png(path, &renderer.pixels)
}

pub fn render_dlss5_tab_snapshot_png(
    path: &std::path::Path,
    tab: u8,
    cursor: usize,
    theme: config::ThemeId,
) -> std::io::Result<()> {
    let mut rt = runtime().lock().unwrap_or_else(|e| e.into_inner());
    if rt.menu.hw.vram_mb == 0 {
        rt.menu.hw.probe_dxgi_now();
    }
    let hw_clone = rt.menu.hw.clone();
    rt.menu.cfg.apply_hardware_auto_tune(&hw_clone);
    rt.menu.cfg.theme = theme;
    rt.menu.cfg.hud_enabled = true;
    rt.menu.cfg.hud_sparkline = true;
    rt.menu.cfg.show_impact_card = true;
    rt.menu.open = true;
    rt.menu.submenu = menu::SubmenuId::Dlss5Engine;
    rt.menu.dlss5_tab = tab.min(3);
    rt.menu.rebuild_items();
    rt.menu.cursor = cursor.min(rt.menu.items.len().saturating_sub(1));
    let Runtime { menu, renderer, .. } = &mut *rt;
    let _ = renderer.render(menu);
    gpu::write_preview_png(path, &renderer.pixels)
}

pub fn render_animal_snapshot_png(
    path: &std::path::Path,
    name_substr: &str,
    theme: config::ThemeId,
) -> std::io::Result<()> {
    m0_trainer_engine::init(resolve_trainer_data_dir());
    let mut rt = runtime().lock().unwrap_or_else(|e| e.into_inner());
    if rt.menu.hw.vram_mb == 0 {
        rt.menu.hw.probe_dxgi_now();
    }
    rt.menu.cfg.theme = theme;
    rt.menu.cfg.hud_enabled = false;
    rt.menu.cfg.show_impact_card = true;
    rt.menu.open = true;
    rt.menu.submenu = menu::SubmenuId::TrainerAnimals;
    rt.menu.cursor = 0;
    rt.menu.rebuild_items();
    let needle = name_substr.to_ascii_lowercase();
    if let Some(pos) = rt.menu.items.iter().position(|it| {
        matches!(
            it.action,
            menu::ItemAction::Trainer(trainer_ui::TrainerAction::SelectAnimal(_, _))
        ) && it.label.to_ascii_lowercase().contains(&needle)
    }) {
        rt.menu.cursor = pos;
    }
    if let Some(h64) = rt.menu.selected_animal_hash() {
        let _ = veh_preview::decode_animal_sync(h64);
    }
    let Runtime { menu, renderer, .. } = &mut *rt;
    let _ = renderer.render(menu);
    gpu::write_preview_png(path, &renderer.pixels)
}

pub fn with_rendered_preview_pixels<F: FnOnce(&[u32])>(f: F) {
    let mut rt = runtime().lock().unwrap_or_else(|e| e.into_inner());
    if rt.menu.dirty_ui {
        rt.menu.dirty_ui = false;
        let Runtime { menu, renderer, .. } = &mut *rt;
        let _ = renderer.render(menu);
    }
    let w = CANVAS_W;
    let h = CANVAS_H;
    if rt.cached_preview_bg.len() != w * h {
        rt.cached_preview_bg.resize(w * h, 0);
    }
    let Runtime {
        renderer,
        cached_preview_bg,
        ..
    } = &mut *rt;
    for y in 0..h {
        let ty = y as f32 / h as f32;
        for x in 0..w {
            let tx = x as f32 / w as f32;
            let bg_r = (18.0 + 38.0 * (1.0 - ty) * (0.4 + 0.6 * tx)) as u32;
            let bg_g = (22.0 + 28.0 * (1.0 - ty)) as u32;
            let bg_b = (36.0 + 54.0 * (1.0 - ty) * (1.0 - 0.3 * tx)) as u32;
            let px = renderer.pixels[y * w + x];
            let sa = (px >> 24) & 0xFF;
            let sr = (px >> 16) & 0xFF;
            let sg = (px >> 8) & 0xFF;
            let sb = px & 0xFF;
            let inv = 255 - sa;
            let r = (sr + (bg_r * inv + 127) / 255).min(255);
            let g = (sg + (bg_g * inv + 127) / 255).min(255);
            let b = (sb + (bg_b * inv + 127) / 255).min(255);
            cached_preview_bg[y * w + x] = (0xFF << 24) | (r << 16) | (g << 8) | b;
        }
    }
    f(&rt.cached_preview_bg);
}

/// Returns `true` when `vk` is currently bound as an M0 hotkey (`open_vk`, `trainer_vk`, or
/// `waypoint_vk`), so `NAV_VKS` must skip it rather than double-toggling or calling `go_back()`
/// on keys that overlap with nav keys (e.g. `Num 0`, `Home`, `End`, `PgUp`, `PgDn`).
#[inline]
fn should_skip_nav_vk(
    vk: u32,
    open_vk: u32,
    trainer_vk: u32,
    waypoint_vk: u32,
    mod_menu_only: bool,
) -> bool {
    let dv = deliver_veh_key_vk();
    (!mod_menu_only && vk == open_vk)
        || vk == trainer_vk
        || (waypoint_vk != 0 && vk == waypoint_vk)
        || (dv != 0 && vk == dv)
}

/// Applies externally updated hotkeys / UI mode flags loaded from `M0Config.ini` without clobbering
/// unrelated live GPU/DLSS state. Returns `true` if any synchronized setting actually changed.
fn sync_hotkeys_from_disk_cfg(menu: &mut BoostMenuState, disk: &config::BoostConfig) -> bool {
    let keys_changed = menu.cfg.open_vk != disk.open_vk
        || menu.cfg.trainer_vk != disk.trainer_vk
        || menu.cfg.waypoint_vk != disk.waypoint_vk
        || menu.cfg.deliver_veh_vk != disk.deliver_veh_vk
        || menu.cfg.open_pad != disk.open_pad
        || menu.cfg.trainer_pad != disk.trainer_pad
        || menu.cfg.waypoint_pad != disk.waypoint_pad
        || menu.cfg.deliver_veh_pad != disk.deliver_veh_pad
        || menu.cfg.mod_menu_only != disk.mod_menu_only;
    let ui_changed = menu.cfg.language != disk.language
        || menu.cfg.theme != disk.theme
        || menu.cfg.quick_hotkeys != disk.quick_hotkeys
        || menu.cfg.input_hooks != disk.input_hooks;

    if !keys_changed && !ui_changed {
        return false;
    }

    menu.cfg.open_vk = disk.open_vk;
    menu.cfg.trainer_vk = disk.trainer_vk;
    menu.cfg.waypoint_vk = disk.waypoint_vk;
    menu.cfg.deliver_veh_vk = disk.deliver_veh_vk;
    menu.cfg.open_pad = disk.open_pad;
    menu.cfg.trainer_pad = disk.trainer_pad;
    menu.cfg.waypoint_pad = disk.waypoint_pad;
    menu.cfg.deliver_veh_pad = disk.deliver_veh_pad;
    menu.cfg.mod_menu_only = disk.mod_menu_only;
    menu.cfg.language = disk.language;
    menu.cfg.theme = disk.theme;
    menu.cfg.quick_hotkeys = disk.quick_hotkeys;
    menu.cfg.input_hooks = disk.input_hooks;
    menu.cfg.sanitize_guardrails();
    menu.rebuild_items();
    menu.dirty_ui = true;

    if keys_changed {
        let tr = config::vk_display_name(menu.cfg.trainer_vk);
        let wp = config::vk_display_name(menu.cfg.waypoint_vk);
        if menu.cfg.mod_menu_only {
            menu.push_toast(
                format!("Synced hotkeys: Trainer [{tr}] | Waypoint [{wp}]"),
                true,
            );
        } else {
            let op = config::vk_display_name(menu.cfg.open_vk);
            menu.push_toast(
                format!("Synced hotkeys: Boost [{op}] | Trainer [{tr}] | Waypoint [{wp}]"),
                true,
            );
        }
    }
    true
}

fn poll_live_m0_config_ini(
    last_check: &mut Option<std::time::Instant>,
    last_mtime: &mut Option<std::time::SystemTime>,
) {
    if last_check.is_some_and(|t| t.elapsed() < Duration::from_millis(450)) {
        return;
    }
    *last_check = Some(std::time::Instant::now());

    // Skip briefly right after our own internal SaveIniSilent so an external-reload check
    // cannot observe a stale snapshot while we are finishing writing disk.
    let last_internal = LAST_INTERNAL_INI_SAVE_MS.load(Ordering::Relaxed);
    if last_internal != 0 && mono_ms().saturating_sub(last_internal) < 1000 {
        return;
    }

    let ini_path = config::resolve_stuff_dir().join("M0Config.ini");
    let Ok(meta) = std::fs::metadata(&ini_path) else {
        return;
    };
    let Ok(mtime) = meta.modified() else {
        return;
    };
    if *last_mtime == Some(mtime) {
        return;
    }
    *last_mtime = Some(mtime);

    let hw = {
        let rt = runtime().lock().unwrap_or_else(|e| e.into_inner());
        rt.menu.hw.clone()
    };
    let disk = config::BoostConfig::load_from_file(&ini_path, &hw);
    let mut rt = runtime().lock().unwrap_or_else(|e| e.into_inner());
    if sync_hotkeys_from_disk_cfg(&mut rt.menu, &disk) {
        sync_mirrors(&rt.menu);
    }
}

fn apply_nav_vk(menu: &mut BoostMenuState, vk: u32) -> DeferredIo {
    apply_nav_vk_ex(menu, vk, true)
}

fn apply_nav_vk_ex(menu: &mut BoostMenuState, vk: u32, allow_tab_repeat: bool) -> DeferredIo {
    if vk == menu.cfg.open_vk {
        menu.toggle_open();
        return DeferredIo::None;
    }
    if vk == menu.cfg.trainer_vk {
        menu.toggle_trainer();
        return DeferredIo::None;
    }
    if menu.cfg.waypoint_vk != 0 && vk == menu.cfg.waypoint_vk {
        let (msg, ok) = trainer_ui::trainer_quick_waypoint();
        menu.push_toast(msg, ok);
        return DeferredIo::None;
    }
    if menu.cfg.deliver_veh_vk != 0 && vk == menu.cfg.deliver_veh_vk {
        let (msg, ok) = trainer_ui::trainer_quick_deliver_registered_veh();
        menu.push_toast(msg, ok);
        return DeferredIo::None;
    }
    if !menu.open {
        return DeferredIo::None;
    }
    match vk {
        0x09 => {
            menu.switch_mode_tab(!menu.submenu.is_trainer());
            DeferredIo::None
        }
        0x51 | 0xDB if menu.has_subtabs() => {
            menu.cycle_active_subtab(-1);
            DeferredIo::None
        }
        0x45 | 0xDD if menu.has_subtabs() => {
            menu.cycle_active_subtab(1);
            DeferredIo::None
        }
        0x26 | 0x68 => {
            menu.move_cursor(-1);
            DeferredIo::None
        }
        0x28 | 0x62 => {
            menu.move_cursor(1);
            DeferredIo::None
        }
        0x21 => {
            menu.move_page(false);
            DeferredIo::None
        }
        0x22 => {
            menu.move_page(true);
            DeferredIo::None
        }
        0x24 => {
            menu.move_edge(false);
            DeferredIo::None
        }
        0x23 => {
            menu.move_edge(true);
            DeferredIo::None
        }
        0x25 | 0x64 => menu.navigate_lr(-1, allow_tab_repeat),
        0x27 | 0x66 => menu.navigate_lr(1, allow_tab_repeat),
        0x0D | 0x65 => menu.activate(0),
        0x08 | 0x1B | 0x60 => {
            menu.go_back();
            DeferredIo::None
        }
        _ => DeferredIo::None,
    }
}

#[cfg(windows)]
fn ensure_input_thread() {
    if INPUT_STARTED.swap(true, Ordering::AcqRel) {
        return;
    }
    let _ = std::thread::Builder::new()
        .name("m0-input".into())
        .spawn(input_poll_loop);
}

#[cfg(not(windows))]
fn ensure_input_thread() {}

#[cfg(windows)]
fn is_our_process_foreground() -> bool {
    use windows_sys::Win32::System::Threading::GetCurrentProcessId;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, GetWindowThreadProcessId,
    };
    unsafe {
        let fg = GetForegroundWindow();
        if fg.is_null() {
            return false;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(fg, &mut pid);
        pid == GetCurrentProcessId()
    }
}

#[cfg(windows)]
type RealGetAsyncKeyStateFn = unsafe extern "system" fn(i32) -> i16;

#[cfg(windows)]
fn resolve_real_get_async_key_state() -> Option<RealGetAsyncKeyStateFn> {
    use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleA, GetProcAddress};
    static FN: OnceLock<Option<RealGetAsyncKeyStateFn>> = OnceLock::new();
    *FN.get_or_init(|| unsafe {
        let h = GetModuleHandleA(b"user32.dll\0".as_ptr());
        if h.is_null() {
            return None;
        }
        GetProcAddress(h, b"GetAsyncKeyState\0".as_ptr()).map(|p| {
            std::mem::transmute::<unsafe extern "system" fn() -> isize, RealGetAsyncKeyStateFn>(p)
        })
    })
}

#[cfg(windows)]
#[inline]
fn raw_key_down(vk: i32) -> bool {
    if let Some(f) = resolve_real_get_async_key_state() {
        (unsafe { f(vk) } as u16 & 0x8000) != 0
    } else {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
        (unsafe { GetAsyncKeyState(vk) } as u16 & 0x8000) != 0
    }
}

#[cfg(windows)]
fn input_poll_loop() {
    const NAV_VKS: [u32; 22] = [
        0x09, 0x26, 0x28, 0x25, 0x27, 0x21, 0x22, 0x24, 0x23, 0x0D, 0x08, 0x1B, 0x68, 0x62, 0x64,
        0x66, 0x65, 0x60, 0x51, 0x45, 0xDB, 0xDD,
    ];
    let mut prev_open_down = false;
    let mut prev_f4_down = false;
    let mut prev_f5_down = false;
    let mut prev_f6_down = false;
    let mut prev_dv_down = false;
    let mut prev_nav_down = [false; 22];
    let mut hold_since: [Option<Instant>; 22] = [None; 22];
    let mut last_rep: [Instant; 22] = [Instant::now(); 22];

    let mut pad_poller = gamepad::GamepadPoller::new();
    let mut pad_capture = gamepad::PadCaptureState::new();
    let mut active_capture_slot: u8 = 0;
    let mut prev_pad_open_chord = false;
    let mut prev_pad_trainer_chord = false;
    let mut prev_pad_tp_chord = false;
    let mut prev_pad_dv_chord = false;
    let mut prev_pad_buttons: u32 = 0;
    // Hold-to-scroll for the D-pad (Up, Down, Left, Right), like holding an arrow key.
    let mut pad_hold_since: [Option<Instant>; 4] = [None; 4];
    let mut pad_last_rep: [Instant; 4] = [Instant::now(); 4];
    let mut trainer_autoload_done = false;
    let mut last_autoload_probe = Instant::now() - Duration::from_secs(2);
    let mut cam_vel_smooth: f32 = 0.0;

    let mut was_menu_open = false;
    let mut last_ini_check: Option<std::time::Instant> = None;
    let mut last_ini_mtime: Option<std::time::SystemTime> = None;

    while !STOP_INPUT.load(Ordering::Acquire) {
        std::thread::sleep(Duration::from_millis(8));
        poll_live_m0_config_ini(&mut last_ini_check, &mut last_ini_mtime);

        // Auto-load saved Trainer Preset ONCE per live session as soon as the player spawns into
        // the world (runs even when HUD is off, menu is closed, or user Alt-Tabbed during load!).
        if last_autoload_probe.elapsed() >= Duration::from_secs(1) {
            last_autoload_probe = Instant::now();
            if let Some(msg) = m0_trainer_engine::take_boot_restored_vehicle_toast() {
                let mut rt = runtime().lock().unwrap_or_else(|e| e.into_inner());
                rt.menu.push_toast(msg, true);
                rt.menu.rebuild_items();
                rt.menu.dirty_ui = true;
                sync_mirrors(&rt.menu);
            }
            if !m0_trainer_engine::live_player_ready() {
                trainer_autoload_done = false;
            } else if !trainer_autoload_done {
                let slot = m0_trainer_engine::trainer_autoload_slot();
                if (1..=m0_trainer_engine::presets::TRAINER_PRESET_SLOTS as u8).contains(&slot) {
                    trainer_autoload_done = true;
                    let stuff_dir = m0_trainer_engine::config::resolve_stuff_dir();
                    if let Some(preset) = m0_trainer_engine::load_trainer_preset_slot(slot)
                        && preset.active_toggle_count() > 0
                    {
                        let mut rt = runtime().lock().unwrap_or_else(|e| e.into_inner());
                        let active = trainer_ui::apply_trainer_preset(&mut rt.menu.trainer, &preset);
                        rt.menu.push_toast(
                            format!(
                                "Auto-loaded Trainer Preset #{slot} ({active} option{} ON)",
                                if active == 1 { "" } else { "s" }
                            ),
                            true,
                        );
                        rt.menu.rebuild_items();
                        rt.menu.dirty_ui = true;
                        sync_mirrors(&rt.menu);
                        config::append_boost_log(&format!(
                            "Trainer Auto-Load: applied Preset Slot #{slot} ({active} option(s) ON) from {}",
                            stuff_dir.join("Presets").display()
                        ));
                    } else {
                        config::append_boost_log(&format!(
                            "Trainer Auto-Load: skipped Slot #{slot} (missing/empty preset in {})",
                            stuff_dir.join("Presets").display()
                        ));
                    }
                }
            }
        }

        if !is_our_process_foreground() {
            prev_open_down = false;
            prev_f4_down = false;
            prev_f5_down = false;
            prev_f6_down = false;
            prev_dv_down = false;
            prev_nav_down = [false; 22];
            prev_pad_open_chord = false;
            prev_pad_trainer_chord = false;
            prev_pad_tp_chord = false;
            prev_pad_dv_chord = false;
            prev_pad_buttons = 0;
            pad_hold_since = [None; 4];
            if active_capture_slot != 0 {
                active_capture_slot = 0;
                pad_capture.reset();
                set_pad_capture_slot(0);
            }
            cam_vel_smooth = 0.0;
            PENDING_MOUSE_PAN_MAG.store(0, Ordering::Relaxed);
            CAMERA_MOTION_X1000.store(0, Ordering::Relaxed);
            continue;
        }

        let shift_down = raw_key_down(0x10);
        let ctrl_down = raw_key_down(0x11);
        let alt_down = raw_key_down(0x12);

        let trainer_vk = trainer_key_vk();
        let f4_down = raw_key_down(trainer_vk as i32);
        if f4_down && !prev_f4_down && !alt_down && !shift_down {
            if ctrl_down {
                // Ctrl + F4: Instant Chaos Roll (works even while menu is closed!)
                let (msg, ok) = trainer_ui::trainer_quick_chaos_roll();
                let mut rt = runtime().lock().unwrap_or_else(|e| e.into_inner());
                rt.menu.push_toast(msg, ok);
                rt.menu.dirty_ui = true;
                sync_mirrors(&rt.menu);
            } else {
                let mut rt = runtime().lock().unwrap_or_else(|e| e.into_inner());
                rt.menu.toggle_trainer();
                sync_mirrors(&rt.menu);
            }
        }
        prev_f4_down = f4_down;

        // Ctrl + F5: 1-Click Panic Sober-Up (strictly requires Ctrl so bare Larp F5 is NEVER touched!)
        let f5_down = raw_key_down(0x74);
        if f5_down && !prev_f5_down && ctrl_down && !alt_down && !shift_down {
            let (msg, ok) = trainer_ui::trainer_quick_sober_up();
            let mut rt = runtime().lock().unwrap_or_else(|e| e.into_inner());
            rt.menu.push_toast(msg, ok);
            rt.menu.rebuild_items();
            rt.menu.dirty_ui = true;
            sync_mirrors(&rt.menu);
        }
        prev_f5_down = f5_down;

        let waypoint_vk = waypoint_key_vk();
        let f6_down = waypoint_vk != 0 && raw_key_down(waypoint_vk as i32);
        if f6_down && !prev_f6_down && !alt_down && !shift_down {
            let (msg, ok) = if ctrl_down {
                // Ctrl + F6: Repeat Last Goofy Action
                trainer_ui::trainer_quick_repeat_last_goofy()
            } else {
                trainer_ui::trainer_quick_waypoint()
            };
            let mut rt = runtime().lock().unwrap_or_else(|e| e.into_inner());
            rt.menu.push_toast(msg, ok);
            rt.menu.dirty_ui = true;
            sync_mirrors(&rt.menu);
        }
        prev_f6_down = f6_down;

        let deliver_veh_vk = deliver_veh_key_vk();
        let dv_down = deliver_veh_vk != 0 && raw_key_down(deliver_veh_vk as i32);
        if dv_down && !prev_dv_down && !ctrl_down && !alt_down && !shift_down {
            let (msg, ok) = trainer_ui::trainer_quick_deliver_registered_veh();
            let mut rt = runtime().lock().unwrap_or_else(|e| e.into_inner());
            rt.menu.push_toast(msg, ok);
            rt.menu.dirty_ui = true;
            sync_mirrors(&rt.menu);
        }
        prev_dv_down = dv_down;

        let mod_only = MOD_MENU_ONLY_MIRROR.load(Ordering::Relaxed);
        let open_vk = open_key_vk();
        let open_down = !mod_only && raw_key_down(open_vk as i32);
        if open_down && !prev_open_down {
            let shift = shift_down;
            let ctrl = ctrl_down;
            let alt = alt_down;
            let quick = QUICK_HOTKEYS_MIRROR.load(Ordering::Relaxed);
            let io = {
                let mut rt = runtime().lock().unwrap_or_else(|e| e.into_inner());
                let io = if quick && ctrl && !alt && !shift {
                    rt.menu.cfg.hud_enabled = !rt.menu.cfg.hud_enabled;
                    rt.menu.rebuild_items();
                    let on = rt.menu.cfg.hud_enabled;
                    rt.menu.push_toast(
                        format!(
                            "Telemetry HUD {}",
                            if on { "ENABLED" } else { "HIDDEN (0.00ms)" }
                        ),
                        true,
                    );
                    DeferredIo::SaveIniSilent(rt.menu.cfg.clone())
                } else if quick && alt && !ctrl && !shift {
                    rt.menu.cycle_quick_preset()
                } else if quick && shift && !ctrl && !alt {
                    rt.menu.cfg.dlss5_enabled = !rt.menu.cfg.dlss5_enabled;
                    let on = rt.menu.cfg.dlss5_enabled;
                    let mut sync_ini = false;
                    if on && (rt.menu.hw.vram_mb == 0 || rt.menu.hw.vram_mb <= 18_432) {
                        rt.menu.cfg.vodka_ray_reconstruction = false;
                        rt.menu.cfg.vodka_async_compute = false;
                        sync_ini = true;
                    }
                    if on && rt.menu.cfg.dlss5_fg_mult >= 2 {
                        rt.menu.cfg.mark_vodka_sync(config::VodkaSyncMask::REFLEX);
                        injector::enforce_live_dlss5_fg_exclusion(&rt.menu.cfg, &rt.menu.hw);
                        sync_ini = true;
                    }
                    neural_engine::update_config(&rt.menu.cfg);
                    rt.menu.rebuild_items();
                    let needs_restart = on
                        && (std::env::var("LARP_ASYNC_COMPUTE")
                            .ok()
                            .is_some_and(|v| v.trim() == "1")
                            || std::env::var("BOGDY_ASYNC_COMPUTE")
                                .ok()
                                .is_some_and(|v| v.trim() == "1")
                            || std::env::var("LARP_FILLED_LEVELS")
                                .ok()
                                .is_some_and(|v| v.trim() == "1")
                            || std::env::var("BOGDY_FILLED_LEVELS")
                                .ok()
                                .is_some_and(|v| v.trim() == "1"));
                    rt.menu.push_toast(
                        if on && needs_restart {
                            "DLSS 5 ON (restart game once to apply Async Compute / VRAM guards!)"
                        } else if on {
                            "DLSS 5 Neural Engine ON"
                        } else {
                            "DLSS 5 Neural Engine OFF"
                        },
                        true,
                    );
                    if sync_ini {
                        DeferredIo::SaveAndSyncOptionsSilent(
                            rt.menu.cfg.clone(),
                            rt.menu.hw.clone(),
                        )
                    } else {
                        DeferredIo::SaveIniSilent(rt.menu.cfg.clone())
                    }
                } else if !ctrl && !alt && !shift {
                    rt.menu.toggle_open();
                    DeferredIo::None
                } else {
                    DeferredIo::None
                };
                sync_mirrors(&rt.menu);
                io
            };
            run_deferred_io(io);
        }
        prev_open_down = open_down;

        let mut rs_vel = 0.0f32;
        let pad = pad_poller.poll();
        let prev_kind_u8 = PAD_CONTROLLER_KIND_MIRROR.swap(pad.kind as u8, Ordering::Relaxed);
        if prev_kind_u8 != (pad.kind as u8) && is_menu_open() {
            if let Ok(mut rt) = runtime().try_lock() {
                rt.menu.rebuild_items();
                rt.menu.dirty_ui = true;
            }
        }
        let pad_btns = if pad.connected { pad.buttons } else { 0 };

        // Live in-game Controller / DualShock / DualSense hotkey capture mode
        let mut want_cap = pad_capture_slot();
        if want_cap != 0 && !is_menu_open() {
            set_pad_capture_slot(0);
            pad_capture.reset();
            active_capture_slot = 0;
            want_cap = 0;
        }
        if want_cap != active_capture_slot {
            active_capture_slot = want_cap;
            if want_cap != 0 {
                pad_capture.begin(pad_btns, Some(Duration::from_secs(7)), Instant::now());
            } else {
                pad_capture.reset();
                PAD_CAPTURE_HOLD_MIRROR.store(0, Ordering::Relaxed);
            }
        }

        if active_capture_slot != 0 {
            let mut finish_io = DeferredIo::None;
            let esc_down = raw_key_down(0x1B);
            let clear_down = raw_key_down(0x08) || raw_key_down(0x2E);
            if esc_down {
                set_pad_capture_slot(0);
                pad_capture.reset();
                active_capture_slot = 0;
                let mut rt = runtime().lock().unwrap_or_else(|e| e.into_inner());
                rt.menu.push_toast("Controller bind cancelled.", true);
                rt.menu.rebuild_items();
                rt.menu.dirty_ui = true;
                sync_mirrors(&rt.menu);
            } else if clear_down {
                let slot = active_capture_slot;
                set_pad_capture_slot(0);
                pad_capture.reset();
                active_capture_slot = 0;
                let mut rt = runtime().lock().unwrap_or_else(|e| e.into_inner());
                match slot {
                    1 => rt.menu.cfg.open_pad = 0,
                    2 => rt.menu.cfg.trainer_pad = 0,
                    3 => rt.menu.cfg.waypoint_pad = 0,
                    _ => rt.menu.cfg.deliver_veh_pad = 0,
                }
                rt.menu.cfg.sanitize_guardrails();
                let label = match slot {
                    1 => "Menu Controller",
                    2 => "Trainer Controller",
                    3 => "Waypoint Controller",
                    _ => "Registered Ride Controller",
                };
                rt.menu.push_toast(format!("{label} set to [Off]"), true);
                rt.menu.rebuild_items();
                rt.menu.dirty_ui = true;
                sync_mirrors(&rt.menu);
                finish_io = DeferredIo::SaveIniSilent(rt.menu.cfg.clone());
            } else {
                match pad_capture.feed(pad_btns, Instant::now()) {
                    gamepad::PadCaptureEvent::Idle => {}
                    gamepad::PadCaptureEvent::Holding(m) => {
                        if PAD_CAPTURE_HOLD_MIRROR.swap(m, Ordering::Relaxed) != m {
                            let mut rt = runtime().lock().unwrap_or_else(|e| e.into_inner());
                            rt.menu.rebuild_items();
                            rt.menu.dirty_ui = true;
                        }
                    }
                    gamepad::PadCaptureEvent::Committed(m) => {
                        let slot = active_capture_slot;
                        set_pad_capture_slot(0);
                        active_capture_slot = 0;
                        let mut rt = runtime().lock().unwrap_or_else(|e| e.into_inner());
                        let ps = pad.kind.is_playstation()
                            || rt.menu.cfg.prompts_mode == config::PromptsModeOpt::PlayStation;
                        if !gamepad::is_safe_pad_bind(m, false) {
                            let attempted = gamepad::pad_bind_display_name(m, ps);
                            rt.menu.push_toast(
                                format!(
                                    "[{attempted}] alone conflicts with gameplay — hold 2 buttons (e.g. {}) or press Touchpad / Share / Mute!",
                                    if ps { "L1 + R1, L3 + R3" } else { "LB + RB, LS + RS" }
                                ),
                                false,
                            );
                            rt.menu.rebuild_items();
                            rt.menu.dirty_ui = true;
                        } else {
                            let mut open_p = rt.menu.cfg.open_pad;
                            let mut trainer_p = rt.menu.cfg.trainer_pad;
                            let mut wp_p = rt.menu.cfg.waypoint_pad;
                            let mut dv_p = rt.menu.cfg.deliver_veh_pad;
                            match slot {
                                1 => {
                                    let prev = open_p;
                                    if trainer_p == m {
                                        trainer_p = prev;
                                    } else if wp_p == m {
                                        wp_p = prev;
                                    } else if dv_p == m {
                                        dv_p = prev;
                                    }
                                    open_p = m;
                                }
                                2 => {
                                    let prev = trainer_p;
                                    if open_p == m {
                                        open_p = prev;
                                    } else if wp_p == m {
                                        wp_p = prev;
                                    } else if dv_p == m {
                                        dv_p = prev;
                                    }
                                    trainer_p = m;
                                }
                                3 => {
                                    let prev = wp_p;
                                    if open_p == m {
                                        open_p = prev;
                                    } else if trainer_p == m {
                                        trainer_p = prev;
                                    } else if dv_p == m {
                                        dv_p = prev;
                                    }
                                    wp_p = m;
                                }
                                _ => {
                                    let prev = dv_p;
                                    if open_p == m {
                                        open_p = prev;
                                    } else if trainer_p == m {
                                        trainer_p = prev;
                                    } else if wp_p == m {
                                        wp_p = prev;
                                    }
                                    dv_p = m;
                                }
                            }
                            rt.menu.cfg.open_pad = open_p;
                            rt.menu.cfg.trainer_pad = trainer_p;
                            rt.menu.cfg.waypoint_pad = wp_p;
                            rt.menu.cfg.deliver_veh_pad = dv_p;
                            rt.menu.cfg.sanitize_guardrails();
                            let slot_lbl = match slot {
                                1 => "Menu Controller",
                                2 => "Trainer Controller",
                                3 => "Waypoint Controller",
                                _ => "Registered Ride Controller",
                            };
                            let bind_lbl = gamepad::pad_bind_display_name(m, ps);
                            rt.menu
                                .push_toast(format!("{slot_lbl} bound to [{bind_lbl}]"), true);
                            rt.menu.rebuild_items();
                            rt.menu.dirty_ui = true;
                            sync_mirrors(&rt.menu);
                            finish_io = DeferredIo::SaveIniSilent(rt.menu.cfg.clone());
                        }
                    }
                    gamepad::PadCaptureEvent::TimedOut => {
                        set_pad_capture_slot(0);
                        active_capture_slot = 0;
                        let mut rt = runtime().lock().unwrap_or_else(|e| e.into_inner());
                        rt.menu
                            .push_toast("Controller bind timed out (no buttons pressed).", false);
                        rt.menu.rebuild_items();
                        rt.menu.dirty_ui = true;
                    }
                }
            }
            run_deferred_io(finish_io);
            prev_pad_buttons = pad_btns;
            // Sync keyboard nav prev states so releasing Esc/Enter never double-fires on exit
            for (i, &vk) in NAV_VKS.iter().enumerate() {
                prev_nav_down[i] = raw_key_down(vk as i32);
                hold_since[i] = None;
            }
            continue;
        }

        if pad.connected && !is_menu_open() {
            let r_mag = (pad.rx * pad.rx + pad.ry * pad.ry).sqrt();
            if r_mag > 0.14 {
                rs_vel = ((r_mag - 0.14) / 0.86).clamp(0.0, 1.0);
            }
            m0_trainer_engine::sync_gamepad(
                xinput_to_gameinput_buttons(pad.xinput_buttons()),
                pad.lt,
                pad.rt,
                pad.lx,
                pad.ly,
            );
        } else {
            m0_trainer_engine::sync_gamepad(0, 0, 0, 0.0, 0.0);
        }

        let open_pad = open_pad_mask();
        let trainer_pad = trainer_pad_mask();
        let wp_pad = waypoint_pad_mask();
        let dv_pad = deliver_veh_pad_mask();

        let open_chord = open_pad != 0 && (pad_btns & open_pad) == open_pad;
        let trainer_chord = trainer_pad != 0 && (pad_btns & trainer_pad) == trainer_pad;
        let tp_chord = wp_pad != 0 && (pad_btns & wp_pad) == wp_pad;
        let dv_chord = dv_pad != 0 && (pad_btns & dv_pad) == dv_pad;
        let mut any_pad_hotkey = false;

        if open_chord && !prev_pad_open_chord {
            any_pad_hotkey = true;
            let mut rt = runtime().lock().unwrap_or_else(|e| e.into_inner());
            if rt.menu.cfg.mod_menu_only {
                rt.menu.toggle_trainer();
            } else {
                rt.menu.toggle_open();
            }
            sync_mirrors(&rt.menu);
        }
        prev_pad_open_chord = open_chord;

        if trainer_chord && !prev_pad_trainer_chord && !any_pad_hotkey {
            any_pad_hotkey = true;
            let mut rt = runtime().lock().unwrap_or_else(|e| e.into_inner());
            rt.menu.toggle_trainer();
            sync_mirrors(&rt.menu);
        }
        prev_pad_trainer_chord = trainer_chord;

        // Controller Waypoint Teleport (menu closed).
        // When using the default LB/L1 + D-Left bind, LB/L1 must be held first so the game's
        // radio wheel (hold D-Left, then tap L1/R1) never accidentally teleports.
        let radio_safe = if wp_pad == gamepad::DEFAULT_WAYPOINT_PAD {
            (prev_pad_buttons & gamepad::DEFAULT_WAYPOINT_PAD) == gamepad::PAD_LB
        } else {
            true
        };
        if tp_chord && !prev_pad_tp_chord && radio_safe && !is_menu_open() && !any_pad_hotkey {
            any_pad_hotkey = true;
            let (msg, ok) = trainer_ui::trainer_quick_waypoint();
            let mut rt = runtime().lock().unwrap_or_else(|e| e.into_inner());
            rt.menu.push_toast(msg, ok);
            rt.menu.dirty_ui = true;
            sync_mirrors(&rt.menu);
        }
        prev_pad_tp_chord = tp_chord;

        if dv_chord && !prev_pad_dv_chord && !is_menu_open() && !any_pad_hotkey {
            any_pad_hotkey = true;
            let (msg, ok) = trainer_ui::trainer_quick_deliver_registered_veh();
            let mut rt = runtime().lock().unwrap_or_else(|e| e.into_inner());
            rt.menu.push_toast(msg, ok);
            rt.menu.dirty_ui = true;
            sync_mirrors(&rt.menu);
        }
        prev_pad_dv_chord = dv_chord;

        // Quick shortcuts (QuickShortcuts.ini) run with the menu closed; M0's own combos win.
        let quick = quick_shortcuts::poll(
            if pad.connected { pad_btns } else { 0 },
            is_menu_open() || any_pad_hotkey,
            raw_key_down,
        );
        if !quick.is_empty() {
            any_pad_hotkey = true;
            let mut rt = runtime().lock().unwrap_or_else(|e| e.into_inner());
            for action in quick {
                if let Some((msg, ok)) = trainer_ui::execute_trainer_action(action, 0, &mut rt.menu.trainer) {
                    rt.menu.push_toast(msg, ok);
                }
            }
            rt.menu.dirty_ui = true;
            sync_mirrors(&rt.menu);
        }

        if pad.connected && is_menu_open() && !open_chord && !trainer_chord && !any_pad_hotkey {
            let fresh = pad_btns & !prev_pad_buttons;
            let mut newly = fresh;
            // Holding a D-pad direction repeats it: after 0.4 s, Up/Down every 70 ms and
            // Left/Right (which change values live) every 110 ms. Only one direction at a time.
            let now_pad = Instant::now();
            let held_dirs = pad_btns & 0x000F;
            for (i, bit) in [0x0001u32, 0x0002, 0x0004, 0x0008].into_iter().enumerate() {
                if (pad_btns & bit) == 0 || held_dirs.count_ones() != 1 {
                    pad_hold_since[i] = None;
                    continue;
                }
                if (newly & bit) != 0 {
                    pad_hold_since[i] = Some(now_pad);
                    pad_last_rep[i] = now_pad;
                    continue;
                }
                let every = if bit <= 0x0002 { 70 } else { 110 };
                if let Some(t0) = pad_hold_since[i]
                    && now_pad.duration_since(t0) >= Duration::from_millis(400)
                    && now_pad.duration_since(pad_last_rep[i]) >= Duration::from_millis(every)
                {
                    pad_last_rep[i] = now_pad;
                    newly |= bit;
                }
            }
            if newly != 0 {
                let io = {
                    let mut rt = runtime().lock().unwrap_or_else(|e| e.into_inner());
                    let io = if (newly & gamepad::PAD_LB) != 0 {
                        rt.menu.switch_mode_tab(false);
                        DeferredIo::None
                    } else if (newly & gamepad::PAD_RB) != 0 {
                        rt.menu.switch_mode_tab(true);
                        DeferredIo::None
                    } else if (newly & gamepad::PAD_LT) != 0 && rt.menu.has_subtabs() {
                        rt.menu.cycle_active_subtab(-1);
                        DeferredIo::None
                    } else if (newly & gamepad::PAD_RT) != 0 && rt.menu.has_subtabs() {
                        rt.menu.cycle_active_subtab(1);
                        DeferredIo::None
                    } else if (newly & gamepad::PAD_DPAD_UP) != 0 {
                        rt.menu.move_cursor(-1);
                        DeferredIo::None
                    } else if (newly & gamepad::PAD_DPAD_DOWN) != 0 {
                        rt.menu.move_cursor(1);
                        DeferredIo::None
                    } else if (newly & gamepad::PAD_DPAD_LEFT) != 0 {
                        rt.menu.navigate_lr(-1, (fresh & gamepad::PAD_DPAD_LEFT) != 0)
                    } else if (newly & gamepad::PAD_DPAD_RIGHT) != 0 {
                        rt.menu.navigate_lr(1, (fresh & gamepad::PAD_DPAD_RIGHT) != 0)
                    } else if (newly & gamepad::PAD_A) != 0 {
                        rt.menu.activate(0)
                    } else if (newly & gamepad::PAD_B) != 0 {
                        rt.menu.go_back();
                        DeferredIo::None
                    } else {
                        DeferredIo::None
                    };
                    sync_mirrors(&rt.menu);
                    io
                };
                run_deferred_io(io);
            }
        } else {
            pad_hold_since = [None; 4];
        }
        prev_pad_buttons = pad_btns;

        // Smooth camera angular velocity envelope from Right-Stick + Raw Mouse Look:
        // fast ~16 ms attack catches the first pan frame; ~180 ms smooth decay covers
        // DLSS/FSR temporal disocclusion settle frames; snaps to 0.00ms when still!
        let mouse_mag = PENDING_MOUSE_PAN_MAG.swap(0, Ordering::Relaxed);
        let mouse_vel = if !is_menu_open() && mouse_mag >= 4 {
            ((mouse_mag as f32) / 26.0).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let target_vel = rs_vel.max(mouse_vel);
        if target_vel > cam_vel_smooth {
            cam_vel_smooth += (target_vel - cam_vel_smooth) * 0.55;
        } else {
            cam_vel_smooth *= 0.88;
            if cam_vel_smooth < 0.035 {
                cam_vel_smooth = 0.0;
            }
        }
        CAMERA_MOTION_X1000.store(
            (cam_vel_smooth * 1000.0).round() as u32,
            Ordering::Relaxed,
        );

        if !is_menu_open() {
            was_menu_open = false;
            PENDING_WHEEL.store(0, Ordering::Relaxed);
            prev_nav_down = [false; 22];
            hold_since = [None; 22];
            continue;
        }
        if !was_menu_open {
            // Seed current key states on closed->open transition and skip nav dispatch for
            // this tick so pressing a key that is also in NAV_VKS (e.g. Num 0 / Home / End)
            // never immediately re-toggles or invokes go_back() on open.
            was_menu_open = true;
            for (i, &vk) in NAV_VKS.iter().enumerate() {
                prev_nav_down[i] = raw_key_down(vk as i32);
                hold_since[i] = None;
            }
            continue;
        }

        let wheel = PENDING_WHEEL.swap(0, Ordering::Relaxed);
        if wheel != 0 {
            let steps = (wheel / 120).clamp(-5, 5);
            if steps != 0 {
                let io = {
                    let mut rt = runtime().lock().unwrap_or_else(|e| e.into_inner());
                    let mx = rt.menu.last_mouse_cx;
                    let my = rt.menu.last_mouse_cy;
                    let mut last_io = DeferredIo::None;
                    if rt.menu.is_hovering_value_control(mx, my) {
                        let delta = if steps > 0 { 1 } else { -1 };
                        for _ in 0..steps.abs() {
                            last_io = rt.menu.activate(delta);
                        }
                    } else {
                        let dir = if steps > 0 { -1 } else { 1 };
                        for _ in 0..steps.abs() {
                            rt.menu.move_cursor(dir);
                        }
                    }
                    sync_mirrors(&rt.menu);
                    last_io
                };
                run_deferred_io(io);
            }
        }

        let now = Instant::now();
        let cur_mod_only = is_mod_menu_only();
        let cur_open_vk = open_key_vk();
        let cur_trainer_vk = trainer_key_vk();
        let cur_waypoint_vk = waypoint_key_vk();
        for (i, &vk) in NAV_VKS.iter().enumerate() {
            let down = raw_key_down(vk as i32);
            if should_skip_nav_vk(
                vk,
                cur_open_vk,
                cur_trainer_vk,
                cur_waypoint_vk,
                cur_mod_only,
            ) {
                prev_nav_down[i] = down;
                hold_since[i] = None;
                continue;
            }
            let mut fire = false;
            let mut is_repeat = false;
            if down && !prev_nav_down[i] {
                fire = true;
                hold_since[i] = Some(now);
                last_rep[i] = now;
            } else if down {
                let repeatable =
                    matches!(vk, 0x26 | 0x28 | 0x25 | 0x27 | 0x68 | 0x62 | 0x64 | 0x66);
                if repeatable
                    && let Some(t0) = hold_since[i]
                    && now.duration_since(t0) >= Duration::from_millis(420)
                    && now.duration_since(last_rep[i]) >= Duration::from_millis(75)
                {
                    fire = true;
                    is_repeat = true;
                    last_rep[i] = now;
                }
            } else {
                hold_since[i] = None;
            }
            prev_nav_down[i] = down;

            if fire {
                let io = {
                    let mut rt = runtime().lock().unwrap_or_else(|e| e.into_inner());
                    let io = apply_nav_vk_ex(&mut rt.menu, vk, !is_repeat);
                    sync_mirrors(&rt.menu);
                    io
                };
                run_deferred_io(io);
            }
        }
    }
}

#[cfg(test)]
mod lib_tests {
    use super::*;

    static TEST_MIRROR_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn xinput_to_gameinput_maps_all_14_buttons_without_b_to_r3_collision() {
        assert_eq!(xinput_to_gameinput_buttons(0), 0);
        // XInput B (0x2000) MUST map to GameInput B (0x0008), NEVER GameInput R3 (0x2000)!
        assert_eq!(xinput_to_gameinput_buttons(0x2000), 0x0008);
        assert_eq!(xinput_to_gameinput_buttons(0x0080), 0x2000); // R3
        assert_eq!(xinput_to_gameinput_buttons(0x0040), 0x1000); // L3
        assert_eq!(xinput_to_gameinput_buttons(0x1000), 0x0004); // A
        assert_eq!(xinput_to_gameinput_buttons(0x4000), 0x0010); // X
        assert_eq!(xinput_to_gameinput_buttons(0x8000), 0x0020); // Y
        assert_eq!(xinput_to_gameinput_buttons(0x0001), 0x0040); // Up
        assert_eq!(xinput_to_gameinput_buttons(0x0002), 0x0080); // Down
        assert_eq!(xinput_to_gameinput_buttons(0x0004), 0x0100); // Left
        assert_eq!(xinput_to_gameinput_buttons(0x0008), 0x0200); // Right
        assert_eq!(xinput_to_gameinput_buttons(0x0100), 0x0400); // LB
        assert_eq!(xinput_to_gameinput_buttons(0x0200), 0x0800); // RB
        assert_eq!(xinput_to_gameinput_buttons(0x0010), 0x0001); // Start -> Menu
        assert_eq!(xinput_to_gameinput_buttons(0x0020), 0x0002); // Back  -> View
        // Combined chord LB + X (0x0100 | 0x4000) -> GameInput LB | X (0x0400 | 0x0010)
        assert_eq!(xinput_to_gameinput_buttons(0x4100), 0x0410);
    }

    #[test]
    fn rs_motion_adaptive_rcas_is_zero_cost_when_still_and_engages_on_camera_pan() {
        use config::NeuralClarityMode;
        // 1. Default (Clarity Off + RS Anti-Blur ON) with still camera -> None (0.00ms GPU cost!)
        assert_eq!(
            compute_clarity_and_motion_params(NeuralClarityMode::Off, true, 45, 0),
            None
        );
        assert_eq!(
            compute_clarity_and_motion_params(NeuralClarityMode::Off, true, 45, 20),
            None
        );
        // 2. Pushing Right-Stick full deflection -> 5-tap Luma-Only RCAS fast path ([sharpen, 0, 0, 0])!
        let pan = compute_clarity_and_motion_params(NeuralClarityMode::Off, true, 45, 1000)
            .expect("RCAS must engage during RS pan");
        assert!((pan[0] - 0.495).abs() < 0.01, "expected ~0.495, got {}", pan[0]);
        assert_eq!(pan[1], 0.0);
        assert_eq!(pan[2], 0.0);
        assert_eq!(pan[3], 0.0);
        // 3. Disabling RS Anti-Blur disables motion RCAS cleanly
        assert_eq!(
            compute_clarity_and_motion_params(NeuralClarityMode::Off, false, 45, 1000),
            None
        );
        // 4. Static Natural Clarity + RS pan boosts sharpness cleanly without breaking grading params
        let nat_still = compute_clarity_and_motion_params(NeuralClarityMode::Natural, true, 45, 0).unwrap();
        let nat_pan = compute_clarity_and_motion_params(NeuralClarityMode::Natural, true, 45, 1000).unwrap();
        assert!(nat_pan[0] > nat_still[0] + 0.25);
        assert_eq!(nat_pan[1], nat_still[1]);
    }

    #[test]
    fn should_block_game_vk_isolates_arrows_phone_tabs_and_mouse_when_open() {
        let _guard = TEST_MIRROR_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let prev_open = MENU_OPEN_MIRROR.load(Ordering::Acquire);
        let prev_latch = CLOSE_LATCH_UNTIL_MS.load(Ordering::Relaxed);

        MENU_OPEN_MIRROR.store(true, Ordering::Release);
        CLOSE_LATCH_UNTIL_MS.store(0, Ordering::Relaxed);

        for vk in [
            0x26u32, // VK_UP (Phone)
            0x28,    // VK_DOWN
            0x25,    // VK_LEFT
            0x27,    // VK_RIGHT
            0x0D,    // VK_RETURN
            0x08,    // VK_BACK
            0x09,    // VK_TAB
            0x1B,    // VK_ESCAPE
            0x51,    // Q
            0x45,    // E
            0xDB,    // [
            0xDD,    // ]
            0x01,    // VK_LBUTTON
            0x02,    // VK_RBUTTON
            0x04,    // VK_MBUTTON
            0x05,    // VK_XBUTTON1
            0x06,    // VK_XBUTTON2
        ] {
            assert!(
                should_block_game_vk(vk),
                "expected vk=0x{vk:02X} to be blocked while menu is open"
            );
        }
        // Full isolation: regular gameplay keys like W/A/Space are also blocked while open.
        for vk in [0x57u32, 0x41, 0x20] {
            assert!(
                should_block_game_vk(vk),
                "expected gameplay vk=0x{vk:02X} to be blocked while menu is open"
            );
        }
        // VK 0 (sentinel / unset) is never blocked
        assert!(!should_block_game_vk(0));

        // While post-close release latch is active, keyboard VKs remain blocked while mouse buttons
        // (VK_LBUTTON..=VK_XBUTTON2) stay immediately responsive for in-game aiming & clicking.
        MENU_OPEN_MIRROR.store(false, Ordering::Release);
        CLOSE_LATCH_UNTIL_MS.store(mono_ms().saturating_add(500), Ordering::Relaxed);
        assert!(should_block_game_vk(0x26));
        assert!(should_block_game_vk(0x57));
        assert!(!should_block_game_vk(0x01));
        assert!(!should_block_game_vk(0x02));
        assert!(!should_block_game_vk(0));

        // Outside open + latch, nav/gameplay/mouse keys are unblocked (configured hotkeys stay blocked)
        CLOSE_LATCH_UNTIL_MS.store(0, Ordering::Relaxed);
        assert!(!should_block_game_vk(0x26));
        assert!(!should_block_game_vk(0x57));
        assert!(!should_block_game_vk(0x01));
        assert!(!should_block_game_vk(0x51));

        MENU_OPEN_MIRROR.store(prev_open, Ordering::Release);
        CLOSE_LATCH_UNTIL_MS.store(prev_latch, Ordering::Relaxed);
    }

    #[test]
    fn xinput_and_sdl_suppress_mask_blocks_phone_and_nav_when_open_latched_or_capturing() {
        let _guard = TEST_MIRROR_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let prev_open = MENU_OPEN_MIRROR.load(Ordering::Acquire);
        let prev_latch = CLOSE_LATCH_UNTIL_MS.load(Ordering::Relaxed);
        let prev_cap = PAD_CAPTURE_SLOT_MIRROR.load(Ordering::Acquire);

        // Open state: full pad isolation (0xFFFF) blocks every valid SDL gamepad button.
        PAD_CAPTURE_SLOT_MIRROR.store(0, Ordering::Release);
        MENU_OPEN_MIRROR.store(true, Ordering::Release);
        CLOSE_LATCH_UNTIL_MS.store(0, Ordering::Relaxed);
        assert_eq!(xinput_suppress_mask(), 0xFFFF);
        for btn in [0, 1, 2, 3, 6, 9, 10, 11, 12, 13, 14, 15] {
            assert!(
                should_block_sdl_gamepad_button(btn),
                "expected SDL button {btn} blocked while menu open"
            );
        }
        assert!(!should_block_sdl_gamepad_button(-1));

        // Post-close release latch: keeps 0x330F suppressed including LB/RB.
        MENU_OPEN_MIRROR.store(false, Ordering::Release);
        CLOSE_LATCH_UNTIL_MS.store(mono_ms().saturating_add(500), Ordering::Relaxed);
        assert_eq!(xinput_suppress_mask(), 0x330F);
        assert!(should_block_sdl_gamepad_button(11)); // D-Pad Up (Phone)
        assert!(should_block_sdl_gamepad_button(9)); // LB
        assert!(should_block_sdl_gamepad_button(10)); // RB
        assert!(!should_block_sdl_gamepad_button(2)); // X
        assert!(should_block_sdl_keyboard()); // SDL keyboard stays suppressed during latch

        // Pad capture mode: suppresses ALL controller buttons (0xFFFF).
        PAD_CAPTURE_SLOT_MIRROR.store(1, Ordering::Release);
        CLOSE_LATCH_UNTIL_MS.store(0, Ordering::Relaxed);
        assert_eq!(xinput_suppress_mask(), 0xFFFF);
        assert!(should_block_sdl_gamepad_button(11));
        assert!(should_block_sdl_gamepad_button(2));
        assert!(should_block_sdl_gamepad_button(3));
        assert!(should_block_sdl_gamepad_button(6));
        assert!(should_block_sdl_gamepad_button(15)); // Misc/Touchpad/etc.
        assert!(!should_block_sdl_gamepad_button(-1));

        // Closed & unlatched & not capturing: nothing blocked.
        PAD_CAPTURE_SLOT_MIRROR.store(0, Ordering::Release);
        MENU_OPEN_MIRROR.store(false, Ordering::Release);
        CLOSE_LATCH_UNTIL_MS.store(0, Ordering::Relaxed);
        assert_eq!(xinput_suppress_mask(), 0);
        assert!(!should_block_sdl_keyboard());
        for btn in [0, 1, 2, 3, 6, 9, 10, 11, 12, 13, 14] {
            assert!(!should_block_sdl_gamepad_button(btn));
        }

        MENU_OPEN_MIRROR.store(prev_open, Ordering::Release);
        CLOSE_LATCH_UNTIL_MS.store(prev_latch, Ordering::Relaxed);
        PAD_CAPTURE_SLOT_MIRROR.store(prev_cap, Ordering::Release);
    }

    #[test]
    fn nav_vks_skip_bound_numpad0_and_home_keys() {
        // When user binds Num 0 (0x60) to Trainer and Home (0x24) to Boost, NAV_VKS must skip them
        // so opening the menu with Num 0 / Home does not self-close or call go_back() on tick 0.
        assert!(should_skip_nav_vk(0x60, 0x24, 0x60, 0x75, false));
        assert!(should_skip_nav_vk(0x24, 0x24, 0x60, 0x75, false));
        // In mod-menu-only mode, open_vk is inactive so Home stays available as a normal key.
        assert!(!should_skip_nav_vk(0x24, 0x24, 0x60, 0x75, true));
        assert!(should_skip_nav_vk(0x60, 0x24, 0x60, 0x75, true));
        // Default F4/Insert: Num 0 remains available as Back nav key.
        assert!(!should_skip_nav_vk(0x60, 0x2D, 0x73, 0x75, false));
    }

    #[test]
    fn sync_hotkeys_from_disk_cfg_updates_and_notifies_only_on_change() {
        let hw = config::HardwareProfile::default();
        let mut menu = menu::BoostMenuState::new(config::BoostConfig::for_hardware(&hw), hw.clone());
        let mut disk = menu.cfg.clone();
        assert!(!sync_hotkeys_from_disk_cfg(&mut menu, &disk));

        disk.trainer_vk = 0x60; // Num 0
        disk.open_vk = 0x24;    // Home
        assert!(sync_hotkeys_from_disk_cfg(&mut menu, &disk));
        assert_eq!(menu.cfg.trainer_vk, 0x60);
        assert_eq!(menu.cfg.open_vk, 0x24);
        let msg = menu
            .toast
            .as_ref()
            .map(|t| t.text.clone())
            .expect("hotkey sync toast should be queued");
        assert!(msg.contains("Num 0"), "toast should name new key: {msg}");
        // Re-applying identical disk config is a no-op.
        assert!(!sync_hotkeys_from_disk_cfg(&mut menu, &disk));
    }

    #[test]
    fn closing_settled_menu_arms_animating_mirror_so_has_overlay_to_draw_stays_true() {
        let _guard = TEST_MIRROR_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let prev_open = MENU_OPEN_MIRROR.load(Ordering::Acquire);
        let prev_anim = ANIMATING_MIRROR.load(Ordering::Acquire);
        let prev_hud = HUD_ENABLED_MIRROR.load(Ordering::Acquire);
        let prev_toast = TOAST_ACTIVE_MIRROR.load(Ordering::Acquire);
        let prev_mod_only = MOD_MENU_ONLY_MIRROR.load(Ordering::Relaxed);
        let prev_latch = CLOSE_LATCH_UNTIL_MS.load(Ordering::Relaxed);
        let prev_cam = CAMERA_MOTION_X1000.load(Ordering::Relaxed);
        let prev_clarity = NEURAL_CLARITY_MIRROR.load(Ordering::Relaxed);

        let hw = config::HardwareProfile::default();
        let mut cfg = config::BoostConfig::for_hardware(&hw);
        cfg.hud_enabled = false;
        cfg.auto_open_banner_toast = false;
        let mut menu = menu::BoostMenuState::new(cfg, hw);
        menu.toast = None;

        // Simulate idle open menu (open_t settled at 1.0, ANIMATING_MIRROR = false).
        MENU_OPEN_MIRROR.store(false, Ordering::Release);
        ANIMATING_MIRROR.store(false, Ordering::Release);
        CAMERA_MOTION_X1000.store(0, Ordering::Relaxed);
        NEURAL_CLARITY_MIRROR.store(0, Ordering::Relaxed);
        menu.open = true;
        sync_mirrors(&menu);
        assert!(has_overlay_to_draw());
        ANIMATING_MIRROR.store(false, Ordering::Release);

        // Closing idle menu MUST arm ANIMATING_MIRROR immediately so the closing fade & GPU
        // clear run on the very next Present instead of resurrecting later when camera pans.
        menu.open = false;
        sync_mirrors(&menu);
        assert!(ANIMATING_MIRROR.load(Ordering::Acquire));
        assert!(has_overlay_to_draw());

        MENU_OPEN_MIRROR.store(prev_open, Ordering::Release);
        ANIMATING_MIRROR.store(prev_anim, Ordering::Release);
        HUD_ENABLED_MIRROR.store(prev_hud, Ordering::Release);
        TOAST_ACTIVE_MIRROR.store(prev_toast, Ordering::Release);
        MOD_MENU_ONLY_MIRROR.store(prev_mod_only, Ordering::Relaxed);
        CLOSE_LATCH_UNTIL_MS.store(prev_latch, Ordering::Relaxed);
        CAMERA_MOTION_X1000.store(prev_cam, Ordering::Relaxed);
        NEURAL_CLARITY_MIRROR.store(prev_clarity, Ordering::Relaxed);
    }
}
