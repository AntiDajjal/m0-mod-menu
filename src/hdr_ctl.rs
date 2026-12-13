//! Native Windows DisplayConfig (CCD) HDR10 controller (`Win10` / `Win11 22H2–24H2+`).
//!
//! Solves two real-world Windows 11 HDR bugs with Larp (GTA 6):
//! 1. `larp.exe` (`crates\larp-gpu\src\hdr.rs`) checks `IDXGIOutput6::GetDesc1()` ONCE at boot;
//!    if Windows "Use HDR" is OFF when Larp starts, Larp permanently falls back to 8-bit SDR
//!    (`format=28`) even with `LARP_HDR=1`.
//! 2. Pressing `Win+Alt+B` *inside* an active borderless DirectFlip/MPO game (especially on
//!    Windows 11 24H2 with "Automatically manage color for apps" / ACM active) frequently flashes
//!    HDR ON for 2–3 seconds and immediately reverts back to SDR.
//!
//! When `Native HDR10` is enabled in M0 Mod Menu, Phase A calls `ensure_windows_hdr_enabled_for_boot()`
//! BEFORE `CreateDXGIFactory` executes — using Windows 11 24H2's dedicated `SET_HDR_STATE` (type 16,
//! which works cleanly even with ACM enabled) with automatic fallback to `SET_ADVANCED_COLOR_STATE`
//! (type 10) on older Windows builds — waits for the handshake to settle, and cleanly restores the
//! user's desktop back to SDR when the game closes (only if M0 was the one that turned it ON).

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

static ACTIVE_GAME_HWND: AtomicUsize = AtomicUsize::new(0);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WindowsHdrStatus {
    pub queried: bool,
    pub hdr_supported: bool,
    pub hdr_active: bool,
    pub wcg_acm_active: bool,
    pub used_v2_api: bool,
    pub bits_per_channel: u32,
    pub adapter_low: u32,
    pub adapter_high: i32,
    pub target_id: u32,
}

#[derive(Clone, Copy, Debug)]
struct AutoEnabledTarget {
    adapter_low: u32,
    adapter_high: i32,
    target_id: u32,
    used_v2_api: bool,
}

static AUTO_ENABLED_TARGET: OnceLock<Mutex<Option<AutoEnabledTarget>>> = OnceLock::new();
static SKIP_RESTORE_FOR_RESTART: AtomicBool = AtomicBool::new(false);
static STATUS_CACHE: OnceLock<Mutex<(Instant, WindowsHdrStatus)>> = OnceLock::new();

fn auto_target_lock() -> &'static Mutex<Option<AutoEnabledTarget>> {
    AUTO_ENABLED_TARGET.get_or_init(|| Mutex::new(None))
}

/// Call right before `Sync & Restart Larp` exits the process so M0 keeps Windows HDR active
/// across the relaunch without double-flickering the monitor.
pub fn mark_restarting_keep_hdr() {
    SKIP_RESTORE_FOR_RESTART.store(true, Ordering::Release);
}

/// Returns whether M0 auto-enabled Windows HDR for the current session.
pub fn was_auto_enabled_by_m0() -> bool {
    auto_target_lock()
        .lock()
        .ok()
        .is_some_and(|g| g.is_some())
}

/// Records the active game window handle so HDR queries and boot toggles target
/// the monitor the game is actually running on (multi-monitor safe).
pub fn set_active_hwnd(hwnd: usize) {
    let prev = ACTIVE_GAME_HWND.swap(hwnd, Ordering::AcqRel);
    if prev != hwnd {
        invalidate_status_cache();
    }
}

/// Cached (2-second TTL) Windows Display HDR status safe to call from the UI/render loop.
pub fn cached_windows_hdr_status() -> WindowsHdrStatus {
    let hwnd = ACTIVE_GAME_HWND.load(Ordering::Acquire);
    let lock = STATUS_CACHE.get_or_init(|| {
        Mutex::new((
            Instant::now() - Duration::from_secs(10),
            WindowsHdrStatus::default(),
        ))
    });
    if let Ok(mut g) = lock.lock() {
        if g.0.elapsed() >= Duration::from_secs(2) {
            g.1 = if hwnd != 0 {
                query_display_hdr_status_for_hwnd(hwnd)
            } else {
                query_primary_display_hdr_status()
            };
            g.0 = Instant::now();
        }
        return g.1;
    }
    if hwnd != 0 {
        query_display_hdr_status_for_hwnd(hwnd)
    } else {
        query_primary_display_hdr_status()
    }
}

/// Returns `true` when Windows Display HDR is currently active on the primary monitor (cached 2s).
#[inline]
pub fn is_windows_hdr_enabled() -> bool {
    cached_windows_hdr_status().hdr_active
}

pub fn invalidate_status_cache() {
    if let Some(lock) = STATUS_CACHE.get()
        && let Ok(mut g) = lock.lock()
    {
        g.0 = Instant::now() - Duration::from_secs(10);
    }
}

#[cfg(windows)]
mod win_ccd {
    use super::*;
    use std::ffi::c_void;

    const QDC_ONLY_ACTIVE_PATHS: u32 = 0x0000_0002;
    const ERROR_SUCCESS: i32 = 0;
    const ERROR_INSUFFICIENT_BUFFER: i32 = 122;

    const DISPLAYCONFIG_MODE_INFO_TYPE_SOURCE: u32 = 1;
    const DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME: u32 = 1;
    const DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO: u32 = 9;
    const DISPLAYCONFIG_DEVICE_INFO_SET_ADVANCED_COLOR_STATE: u32 = 10;
    const DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO_2: u32 = 15;
    const DISPLAYCONFIG_DEVICE_INFO_SET_HDR_STATE: u32 = 16;

    const DISPLAYCONFIG_ADVANCED_COLOR_MODE_WCG: u32 = 1;
    const DISPLAYCONFIG_ADVANCED_COLOR_MODE_HDR: u32 = 2;

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct Luid {
        low_part: u32,
        high_part: i32,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct Rational {
        numerator: u32,
        denominator: u32,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct PathSourceInfo {
        adapter_id: Luid,
        id: u32,
        mode_info_idx: u32,
        status_flags: u32,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct PathTargetInfo {
        adapter_id: Luid,
        id: u32,
        mode_info_idx: u32,
        output_technology: u32,
        rotation: u32,
        scaling: u32,
        refresh_rate: Rational,
        scanline_ordering: u32,
        target_available: i32,
        status_flags: u32,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct PathInfo {
        source_info: PathSourceInfo,
        target_info: PathTargetInfo,
        flags: u32,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct ModeInfo {
        info_type: u32,
        id: u32,
        adapter_id: Luid,
        payload: [u64; 6], // 48-byte union (TargetMode / SourceMode / DesktopImageInfo), 8-byte aligned
    }

    impl Default for ModeInfo {
        fn default() -> Self {
            Self {
                info_type: 0,
                id: 0,
                adapter_id: Luid::default(),
                payload: [0; 6],
            }
        }
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct SourceMode {
        width: u32,
        height: u32,
        pixel_format: u32,
        pos_x: i32,
        pos_y: i32,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct DeviceInfoHeader {
        typ: u32,
        size: u32,
        adapter_id: Luid,
        id: u32,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct GetAdvancedColorInfo {
        header: DeviceInfoHeader,
        value: u32,
        color_encoding: u32,
        bits_per_color_channel: u32,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct SetAdvancedColorState {
        header: DeviceInfoHeader,
        value: u32,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct GetAdvancedColorInfo2 {
        header: DeviceInfoHeader,
        value: u32,
        color_encoding: u32,
        bits_per_color_channel: u32,
        active_color_mode: u32,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct SourceDeviceName {
        header: DeviceInfoHeader,
        view_gdi_device_name: [u16; 32],
    }

    impl Default for SourceDeviceName {
        fn default() -> Self {
            Self {
                header: DeviceInfoHeader::default(),
                view_gdi_device_name: [0; 32],
            }
        }
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct MonitorInfoExW {
        cb_size: u32,
        rc_monitor: Rect,
        rc_work: Rect,
        dw_flags: u32,
        sz_device: [u16; 32],
    }

    impl Default for MonitorInfoExW {
        fn default() -> Self {
            Self {
                cb_size: std::mem::size_of::<MonitorInfoExW>() as u32,
                rc_monitor: Rect::default(),
                rc_work: Rect::default(),
                dw_flags: 0,
                sz_device: [0; 32],
            }
        }
    }

    const MONITOR_DEFAULTTONEAREST: u32 = 2;

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct SetHdrState {
        header: DeviceInfoHeader,
        value: u32,
    }

    // Compile-time ABI verification pinned directly against Windows SDK 10.0.26100.0 `wingdi.h`!
    const _: () = {
        assert!(std::mem::size_of::<Luid>() == 8);
        assert!(std::mem::size_of::<PathSourceInfo>() == 20);
        assert!(std::mem::size_of::<PathTargetInfo>() == 48);
        assert!(std::mem::size_of::<PathInfo>() == 72);
        assert!(std::mem::size_of::<ModeInfo>() == 64);
        assert!(std::mem::size_of::<DeviceInfoHeader>() == 20);
        assert!(std::mem::size_of::<GetAdvancedColorInfo>() == 32);
        assert!(std::mem::size_of::<SetAdvancedColorState>() == 24);
        assert!(std::mem::size_of::<GetAdvancedColorInfo2>() == 36);
        assert!(std::mem::size_of::<SetHdrState>() == 24);
        assert!(std::mem::size_of::<SourceDeviceName>() == 84);
        assert!(std::mem::size_of::<MonitorInfoExW>() == 104);
    };

    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetDisplayConfigBufferSizes(
            flags: u32,
            num_path_array_elements: *mut u32,
            num_mode_info_array_elements: *mut u32,
        ) -> i32;
        fn QueryDisplayConfig(
            flags: u32,
            num_path_array_elements: *mut u32,
            path_array: *mut PathInfo,
            num_mode_info_array_elements: *mut u32,
            mode_info_array: *mut ModeInfo,
            current_topology_id: *mut u32,
        ) -> i32;
        fn DisplayConfigGetDeviceInfo(request_packet: *mut c_void) -> i32;
        fn DisplayConfigSetDeviceInfo(set_packet: *const c_void) -> i32;
        fn MonitorFromWindow(hwnd: *mut c_void, dw_flags: u32) -> *mut c_void;
        fn GetMonitorInfoW(h_monitor: *mut c_void, lpmi: *mut MonitorInfoExW) -> i32;
    }

    fn query_active_paths() -> Option<(Vec<PathInfo>, Vec<ModeInfo>)> {
        for _ in 0..3 {
            let mut path_cnt = 0u32;
            let mut mode_cnt = 0u32;
            let rc = unsafe {
                GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut path_cnt, &mut mode_cnt)
            };
            if rc != ERROR_SUCCESS || path_cnt == 0 {
                return None;
            }
            let mut paths = vec![PathInfo::default(); path_cnt as usize];
            let mut modes = vec![ModeInfo::default(); mode_cnt.max(1) as usize];
            let qrc = unsafe {
                QueryDisplayConfig(
                    QDC_ONLY_ACTIVE_PATHS,
                    &mut path_cnt,
                    paths.as_mut_ptr(),
                    &mut mode_cnt,
                    modes.as_mut_ptr(),
                    std::ptr::null_mut(),
                )
            };
            if qrc == ERROR_SUCCESS {
                paths.truncate(path_cnt as usize);
                modes.truncate(mode_cnt as usize);
                return Some((paths, modes));
            }
            if qrc != ERROR_INSUFFICIENT_BUFFER {
                return None;
            }
        }
        None
    }

    fn pick_primary_target(paths: &[PathInfo], modes: &[ModeInfo]) -> Option<(Luid, u32)> {
        // Primary Windows monitor always has source desktop position (0, 0).
        for p in paths {
            let src_idx = p.source_info.mode_info_idx as usize;
            if src_idx < modes.len() && modes[src_idx].info_type == DISPLAYCONFIG_MODE_INFO_TYPE_SOURCE
            {
                let sm: SourceMode = unsafe {
                    std::ptr::read_unaligned(modes[src_idx].payload.as_ptr().cast::<SourceMode>())
                };
                if sm.pos_x == 0 && sm.pos_y == 0 {
                    return Some((p.target_info.adapter_id, p.target_info.id));
                }
            }
        }
        paths
            .first()
            .map(|p| (p.target_info.adapter_id, p.target_info.id))
    }

    fn query_target_hdr(adapter_id: Luid, target_id: u32) -> WindowsHdrStatus {
        // 1. Prefer Windows 11 24H2+ GET_ADVANCED_COLOR_INFO_2 (distinguishes true HDR from ACM/WCG!)
        let mut info2 = GetAdvancedColorInfo2 {
            header: DeviceInfoHeader {
                typ: DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO_2,
                size: std::mem::size_of::<GetAdvancedColorInfo2>() as u32,
                adapter_id,
                id: target_id,
            },
            ..Default::default()
        };
        let rc2 = unsafe { DisplayConfigGetDeviceInfo((&mut info2 as *mut GetAdvancedColorInfo2).cast()) };
        if rc2 == ERROR_SUCCESS {
            let v = info2.value;
            let hdr_supported = (v & (1 << 4)) != 0;
            let hdr_active = info2.active_color_mode == DISPLAYCONFIG_ADVANCED_COLOR_MODE_HDR;
            let wcg_acm_active = info2.active_color_mode == DISPLAYCONFIG_ADVANCED_COLOR_MODE_WCG;
            return WindowsHdrStatus {
                queried: true,
                hdr_supported,
                hdr_active,
                wcg_acm_active,
                used_v2_api: true,
                bits_per_channel: info2.bits_per_color_channel,
                adapter_low: adapter_id.low_part,
                adapter_high: adapter_id.high_part,
                target_id,
            };
        }

        // 2. Fallback to Win10 / Win11 22H2–23H2 GET_ADVANCED_COLOR_INFO (type = 9)
        let mut info1 = GetAdvancedColorInfo {
            header: DeviceInfoHeader {
                typ: DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO,
                size: std::mem::size_of::<GetAdvancedColorInfo>() as u32,
                adapter_id,
                id: target_id,
            },
            ..Default::default()
        };
        let rc1 = unsafe { DisplayConfigGetDeviceInfo((&mut info1 as *mut GetAdvancedColorInfo).cast()) };
        if rc1 == ERROR_SUCCESS {
            let v = info1.value;
            let supported = (v & 1) != 0;
            let enabled = (v & 2) != 0;
            let wcg_enforced = (v & 4) != 0;
            return WindowsHdrStatus {
                queried: true,
                hdr_supported: supported,
                hdr_active: enabled && !wcg_enforced,
                wcg_acm_active: wcg_enforced,
                used_v2_api: false,
                bits_per_channel: info1.bits_per_color_channel,
                adapter_low: adapter_id.low_part,
                adapter_high: adapter_id.high_part,
                target_id,
            };
        }

        WindowsHdrStatus::default()
    }

    fn set_target_hdr(adapter_id: Luid, target_id: u32, enable: bool, prefer_v2: bool) -> Result<bool, i32> {
        let bit = u32::from(enable);
        if prefer_v2 {
            let pkt2 = SetHdrState {
                header: DeviceInfoHeader {
                    typ: DISPLAYCONFIG_DEVICE_INFO_SET_HDR_STATE,
                    size: std::mem::size_of::<SetHdrState>() as u32,
                    adapter_id,
                    id: target_id,
                },
                value: bit,
            };
            let rc2 = unsafe { DisplayConfigSetDeviceInfo((&pkt2 as *const SetHdrState).cast()) };
            if rc2 == ERROR_SUCCESS {
                return Ok(true);
            }
        }
        let pkt1 = SetAdvancedColorState {
            header: DeviceInfoHeader {
                typ: DISPLAYCONFIG_DEVICE_INFO_SET_ADVANCED_COLOR_STATE,
                size: std::mem::size_of::<SetAdvancedColorState>() as u32,
                adapter_id,
                id: target_id,
            },
            value: bit,
        };
        let rc1 = unsafe { DisplayConfigSetDeviceInfo((&pkt1 as *const SetAdvancedColorState).cast()) };
        if rc1 == ERROR_SUCCESS {
            Ok(false)
        } else {
            Err(rc1)
        }
    }

    fn utf16_z_slice(buf: &[u16]) -> &[u16] {
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        &buf[..len]
    }

    pub fn monitor_gdi_device_for_hwnd(hwnd: usize) -> Option<[u16; 32]> {
        if hwnd == 0 {
            return None;
        }
        let hmon = unsafe { MonitorFromWindow(hwnd as *mut c_void, MONITOR_DEFAULTTONEAREST) };
        if hmon.is_null() {
            return None;
        }
        let mut mi = MonitorInfoExW::default();
        if unsafe { GetMonitorInfoW(hmon, &mut mi) } == 0 {
            return None;
        }
        if mi.sz_device[0] == 0 {
            return None;
        }
        Some(mi.sz_device)
    }

    fn query_source_gdi_device_name(path: &PathInfo) -> Option<[u16; 32]> {
        let mut req = SourceDeviceName {
            header: DeviceInfoHeader {
                typ: DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
                size: std::mem::size_of::<SourceDeviceName>() as u32,
                adapter_id: path.source_info.adapter_id,
                id: path.source_info.id,
            },
            view_gdi_device_name: [0; 32],
        };
        let rc = unsafe { DisplayConfigGetDeviceInfo((&mut req as *mut SourceDeviceName).cast()) };
        if rc == ERROR_SUCCESS {
            Some(req.view_gdi_device_name)
        } else {
            None
        }
    }

    fn pick_target_for_gdi_device(
        paths: &[PathInfo],
        modes: &[ModeInfo],
        device_name: &[u16; 32],
    ) -> Option<(Luid, u32)> {
        let want = utf16_z_slice(device_name);
        if !want.is_empty() {
            for p in paths {
                if let Some(src_dev) = query_source_gdi_device_name(p)
                    && utf16_z_slice(&src_dev) == want
                {
                    return Some((p.target_info.adapter_id, p.target_info.id));
                }
            }
        }
        pick_primary_target(paths, modes)
    }

    pub fn query_primary() -> WindowsHdrStatus {
        let Some((paths, modes)) = query_active_paths() else {
            return WindowsHdrStatus::default();
        };
        let Some((adapter_id, target_id)) = pick_primary_target(&paths, &modes) else {
            return WindowsHdrStatus::default();
        };
        query_target_hdr(adapter_id, target_id)
    }

    pub fn query_for_hwnd(hwnd: usize) -> WindowsHdrStatus {
        let Some(dev) = monitor_gdi_device_for_hwnd(hwnd) else {
            return query_primary();
        };
        let Some((paths, modes)) = query_active_paths() else {
            return WindowsHdrStatus::default();
        };
        let Some((adapter_id, target_id)) = pick_target_for_gdi_device(&paths, &modes, &dev) else {
            return WindowsHdrStatus::default();
        };
        query_target_hdr(adapter_id, target_id)
    }

    pub fn enable_for_boot() -> Result<String, String> {
        let hwnd = ACTIVE_GAME_HWND.load(Ordering::Acquire);
        let st = if hwnd != 0 {
            query_for_hwnd(hwnd)
        } else {
            query_primary()
        };
        if !st.queried {
            return Err("Could not query Windows DisplayConfig HDR state".into());
        }
        if !st.hdr_supported {
            return Err("Primary monitor does not advertise Windows HDR support".into());
        }
        if st.hdr_active {
            invalidate_status_cache();
            return Ok("Windows Display HDR already active".into());
        }

        let adapter_id = Luid {
            low_part: st.adapter_low,
            high_part: st.adapter_high,
        };
        let used_v2 = set_target_hdr(adapter_id, st.target_id, true, st.used_v2_api)
            .map_err(|rc| format!("DisplayConfigSetDeviceInfo(HDR=ON) failed (win32={rc})"))?;

        // Wait up to 1.8s for Windows DWM / DXGI output to finish switching to HDR10 (G2084_P2020)
        // BEFORE larp.exe executes CreateDXGIFactory & IDXGIOutput6::GetDesc1()!
        let deadline = Instant::now() + Duration::from_millis(1800);
        let mut confirmed = false;
        while Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(60));
            let now_st = query_target_hdr(adapter_id, st.target_id);
            if now_st.hdr_active {
                confirmed = true;
                break;
            }
        }
        if confirmed {
            // Brief 150ms settle so IDXGIOutput6 metadata catches up cleanly.
            std::thread::sleep(Duration::from_millis(150));
            if let Ok(mut g) = auto_target_lock().lock() {
                *g = Some(AutoEnabledTarget {
                    adapter_low: st.adapter_low,
                    adapter_high: st.adapter_high,
                    target_id: st.target_id,
                    used_v2_api: used_v2,
                });
            }
            invalidate_status_cache();
            Ok(format!(
                "Auto-enabled Windows Display HDR ({}) before Larp boot — will auto-restore on exit",
                if used_v2 { "Win11 SET_HDR_STATE" } else { "CCD AdvancedColor" }
            ))
        } else {
            invalidate_status_cache();
            Err(if st.wcg_acm_active {
                "Windows refused HDR switch (Win11 'Automatically manage color for apps' / ACM active — turn ACM Off in Settings > Display > Color management)".into()
            } else {
                "Monitor did not settle into HDR mode (check HDMI 2.1 / DP 1.4 cable & Windows HDR setting)".into()
            })
        }
    }

    pub fn restore_on_exit() {
        if SKIP_RESTORE_FOR_RESTART.load(Ordering::Acquire) {
            return;
        }
        let target = auto_target_lock().lock().ok().and_then(|mut g| g.take());
        let Some(t) = target else {
            return;
        };
        let adapter_id = Luid {
            low_part: t.adapter_low,
            high_part: t.adapter_high,
        };
        let _ = set_target_hdr(adapter_id, t.target_id, false, t.used_v2_api);
        invalidate_status_cache();
    }
}

pub fn query_primary_display_hdr_status() -> WindowsHdrStatus {
    #[cfg(windows)]
    {
        win_ccd::query_primary()
    }
    #[cfg(not(windows))]
    {
        WindowsHdrStatus::default()
    }
}

pub fn query_display_hdr_status_for_hwnd(hwnd: usize) -> WindowsHdrStatus {
    #[cfg(windows)]
    {
        win_ccd::query_for_hwnd(hwnd)
    }
    #[cfg(not(windows))]
    {
        let _ = hwnd;
        WindowsHdrStatus::default()
    }
}

#[cfg(windows)]
pub fn monitor_gdi_device_for_hwnd(hwnd: usize) -> Option<[u16; 32]> {
    win_ccd::monitor_gdi_device_for_hwnd(hwnd)
}

pub fn ensure_windows_hdr_enabled_for_boot() -> Result<String, String> {
    #[cfg(windows)]
    {
        win_ccd::enable_for_boot()
    }
    #[cfg(not(windows))]
    {
        Err("Windows CCD HDR API only available on Windows".into())
    }
}

pub fn restore_windows_hdr_on_exit() {
    #[cfg(windows)]
    {
        win_ccd::restore_on_exit();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_display_config_hdr_status_succeeds_without_mutating_display() {
        let st = query_primary_display_hdr_status();
        // On any real Windows session with an active display, QueryDisplayConfig must succeed.
        // (Headless CI runners without an active monitor may return queried=false cleanly.)
        if st.queried {
            assert!(st.bits_per_channel == 0 || (6..=16).contains(&st.bits_per_channel));
            assert!(!(st.hdr_active && st.wcg_acm_active));
        }
        let hwnd_zero = query_display_hdr_status_for_hwnd(0);
        assert_eq!(hwnd_zero.queried, st.queried);
        set_active_hwnd(0);
    }
}
