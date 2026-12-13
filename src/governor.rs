//! Live OS & Larp Thread Smart Governor — applies instant, measurable, and 100% RESTORABLE
//! Windows scheduler optimizations to any `larp.exe` process with zero restarts and zero `.exe` offsets.
//!
//! Recognizes real Larp worker thread names directly from `larp`'s runtime:
//! - Audio         : `larp XMA decoder`, `*xma*`, `*audio*`, `*wasapi*` -> `HIGHEST (+2)`
//! - HotRender     : `larp-frame-pacer`, `larp-late-wait`, `larp-land`, `larp-relay`,
//!                   `larp-value-wait`, `larp-textures`, `larp-wide-*`, `title-main` -> `+1`
//! - DirectStorage : `dstorage *`, `dstorage store` -> configurable (`0` or `+1`)
//! - Compiler      : `larp-pipelines-*`, `larp-pipeline-blobs`, `larp-pipelines-listed`,
//!                   `larp-pipelines-progress` -> `Auto` / `-1` / `-2`
//!
//! Safety guarantees:
//! - Records every modified thread's original priority `(tid -> orig_prio)` and restores it cleanly
//!   when disabled (`Stock Clean` A/B benchmarking is 100% authentic!).
//! - Saves original working-set bounds before applying RAM Guard and releases cleanly without
//!   ever emptying RAM to disk.
//! - Loads `winmm.dll` strictly from `System32` (`LOAD_LIBRARY_SEARCH_SYSTEM32`) so third-party
//!   `winmm.dll` mod/MFG proxies are never accidentally loaded.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::Duration;

use crate::config::{BoostConfig, CompilerThrottle, ProcessPrio};

#[derive(Clone, Debug)]
pub struct ThreadInfo {
    pub tid: u32,
    pub name: String,
    pub role: &'static str,
    pub priority: i32,
}

#[derive(Clone, Debug, Default)]
pub struct GovernorSnapshot {
    pub active: bool,
    pub total_threads: u32,
    pub audio_threads: u32,
    pub render_threads: u32,
    pub dstorage_threads: u32,
    pub compiler_threads: u32,
    pub tuned_threads: u32,
    pub process_prio_label: &'static str,
    pub eco_qos_disabled: bool,
    pub timer_1ms_active: bool,
    pub ram_guard_label: String,
    pub named_threads: Vec<ThreadInfo>,
}

struct GovernorShared {
    cfg: BoostConfig,
    snap: GovernorSnapshot,
    dirty: bool,
}

struct GovernorState {
    inner: Mutex<GovernorShared>,
    wake: Condvar,
    stop: AtomicBool,
    started: AtomicBool,
}

static GOVERNOR: OnceLock<Arc<GovernorState>> = OnceLock::new();
static TIMER_1MS_LIVE: AtomicBool = AtomicBool::new(false);

pub fn is_timer_1ms_active() -> bool {
    TIMER_1MS_LIVE.load(Ordering::Relaxed)
}

fn state() -> &'static Arc<GovernorState> {
    GOVERNOR.get_or_init(|| {
        Arc::new(GovernorState {
            inner: Mutex::new(GovernorShared {
                cfg: BoostConfig::default(),
                snap: GovernorSnapshot {
                    process_prio_label: "Normal",
                    ram_guard_label: "Off".into(),
                    ..Default::default()
                },
                dirty: true,
            }),
            wake: Condvar::new(),
            stop: AtomicBool::new(false),
            started: AtomicBool::new(false),
        })
    })
}

pub fn start(initial_cfg: BoostConfig) {
    let st = state();
    if let Ok(mut g) = st.inner.lock() {
        g.cfg = initial_cfg;
        g.dirty = true;
    }
    if st.started.swap(true, Ordering::AcqRel) {
        st.wake.notify_one();
        return;
    }
    let st_arc = Arc::clone(st);
    let _ = std::thread::Builder::new()
        .name("m0-governor".into())
        .spawn(move || governor_loop(st_arc));
}

pub fn update_config(cfg: &BoostConfig) {
    let st = state();
    if let Ok(mut g) = st.inner.lock() {
        g.cfg = cfg.clone();
        g.dirty = true;
    }
    st.wake.notify_one();
}

pub fn snapshot() -> GovernorSnapshot {
    state()
        .inner
        .lock()
        .map(|g| g.snap.clone())
        .unwrap_or_default()
}

pub fn shutdown() {
    if let Some(st) = GOVERNOR.get() {
        st.stop.store(true, Ordering::Release);
        st.wake.notify_all();
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThreadRole {
    Audio,
    HotRender,
    DirectStorage,
    Compiler,
    Other,
}

pub fn classify_thread_name(name: &str) -> ThreadRole {
    let low = name.trim().to_ascii_lowercase();
    if low.is_empty() || low.starts_with("larp-boost-") || low == "larp-reaper" {
        return ThreadRole::Other;
    }
    if low.contains("xma")
        || low.contains("audio")
        || low.contains("wasapi")
        || low == "larp-apu"
        || low == "larp-dsp"
    {
        return ThreadRole::Audio;
    }
    if low.starts_with("larp-pipelines")
        || low.starts_with("larp-pipeline-")
        || low.contains("shader")
        || low.contains("compile")
        || low.contains("dxil")
        || low.contains("pso")
        || low.contains("preload")
    {
        return ThreadRole::Compiler;
    }
    if low.starts_with("dstorage") {
        return ThreadRole::DirectStorage;
    }
    if low == "title-main"
        || low == "larp-frame-pacer"
        || low == "larp-late-wait"
        || low == "larp-land"
        || low == "larp-relay"
        || low == "larp-value-wait"
        || low == "larp-textures"
        || low.starts_with("larp-wide-")
    {
        return ThreadRole::HotRender;
    }
    ThreadRole::Other
}

#[derive(Default)]
struct GovernorTracker {
    timer_active: bool,
    applied_ram_gb: u32,
    applied_ram_hard: bool,
    attempted_ram_gb: u32,
    attempted_ram_hard: bool,
    ram_guard_refused: bool,
    orig_ws_bounds: Option<(usize, usize)>,
    orig_thread_prios: HashMap<u32, i32>,
}

fn governor_loop(st: Arc<GovernorState>) {
    let mut tracker = GovernorTracker::default();

    while !st.stop.load(Ordering::Acquire) {
        let cfg = {
            let mut g = st.inner.lock().unwrap_or_else(|e| e.into_inner());
            g.dirty = false;
            g.cfg.clone()
        };

        let snap = apply_governor_pass(&cfg, &mut tracker);
        if let Ok(mut g) = st.inner.lock() {
            g.snap = snap;
        }

        let g = st.inner.lock().unwrap_or_else(|e| e.into_inner());
        if !g.dirty && !st.stop.load(Ordering::Acquire) {
            let _ = st.wake.wait_timeout(g, Duration::from_millis(1500));
        }
    }

    if tracker.timer_active {
        set_timer_period_1ms(false);
        TIMER_1MS_LIVE.store(false, Ordering::Relaxed);
    }
}

#[cfg(windows)]
fn apply_governor_pass(cfg: &BoostConfig, tr: &mut GovernorTracker) -> GovernorSnapshot {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE, LocalFree};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next,
    };
    use windows_sys::Win32::System::Memory::{
        GetProcessWorkingSetSizeEx, SetProcessWorkingSetSizeEx,
    };
    use windows_sys::Win32::System::Power::{
        ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED, SetThreadExecutionState,
    };
    use windows_sys::Win32::System::Threading::{
        ABOVE_NORMAL_PRIORITY_CLASS, GetCurrentProcess, GetCurrentProcessId, GetThreadPriority,
        HIGH_PRIORITY_CLASS, NORMAL_PRIORITY_CLASS, OpenThread,
        PROCESS_POWER_THROTTLING_CURRENT_VERSION, PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
        PROCESS_POWER_THROTTLING_STATE, ProcessPowerThrottling, SetPriorityClass,
        SetProcessInformation, SetThreadPriority, THREAD_QUERY_LIMITED_INFORMATION,
        THREAD_SET_INFORMATION,
    };

    const QUOTA_LIMITS_HARDWS_MIN_ENABLE: u32 = 0x1;
    const QUOTA_LIMITS_HARDWS_MIN_DISABLE: u32 = 0x2;
    const QUOTA_LIMITS_HARDWS_MAX_DISABLE: u32 = 0x8;

    let mut snap = GovernorSnapshot {
        active: cfg.governor_enabled,
        process_prio_label: "Normal",
        ram_guard_label: "Off".into(),
        ..Default::default()
    };

    // 1. High-Res 1ms Timer (huge pacing win for `larp-frame-pacer` & Hybrid FPS Limiter!)
    let want_timer = (cfg.governor_enabled && cfg.high_res_timer_1ms)
        || cfg.fps_cap > 0
        || crate::neural_engine::active_auto_game_fps_cap() > 0;
    if want_timer != tr.timer_active {
        if set_timer_period_1ms(want_timer) {
            tr.timer_active = want_timer;
            TIMER_1MS_LIVE.store(want_timer, Ordering::Relaxed);
        }
    }
    snap.timer_1ms_active = tr.timer_active;

    // 2. Process priority class
    let prio_class = if !cfg.governor_enabled {
        NORMAL_PRIORITY_CLASS
    } else {
        match cfg.process_priority {
            ProcessPrio::Normal => NORMAL_PRIORITY_CLASS,
            ProcessPrio::AboveNormal => ABOVE_NORMAL_PRIORITY_CLASS,
            ProcessPrio::High => HIGH_PRIORITY_CLASS,
        }
    };
    unsafe {
        if SetPriorityClass(GetCurrentProcess(), prio_class) != 0 {
            snap.process_prio_label = if cfg.governor_enabled {
                cfg.process_priority.name()
            } else {
                "Normal"
            };
        }
    }

    // 3. Anti-EcoQoS
    let want_no_eco = cfg.governor_enabled && cfg.disable_eco_qos;
    let mut throttle = PROCESS_POWER_THROTTLING_STATE {
        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        ControlMask: if want_no_eco {
            PROCESS_POWER_THROTTLING_EXECUTION_SPEED
        } else {
            0
        },
        StateMask: 0,
    };
    let eco_ok = unsafe {
        SetProcessInformation(
            GetCurrentProcess(),
            ProcessPowerThrottling,
            (&mut throttle as *mut PROCESS_POWER_THROTTLING_STATE).cast(),
            std::mem::size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
        ) != 0
    };
    snap.eco_qos_disabled = want_no_eco && eco_ok;

    // 4. Keep Awake
    if cfg.governor_enabled && cfg.keep_awake {
        unsafe {
            let _ = SetThreadExecutionState(
                ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED,
            );
        }
    } else {
        unsafe {
            let _ = SetThreadExecutionState(ES_CONTINUOUS);
        }
    }

    // 5. Safe Working-Set RAM Floor Guard
    let want_ram_gb = if cfg.governor_enabled {
        cfg.keep_ram_gb
    } else {
        0
    };
    // Only request a HARD working-set lock on 64 GB+ configs (`>= 12 GB` floor) when DLSS 5's
    // separate worker process is NOT competing for physical RAM & commit headroom. On <=32 GB
    // systems or whenever DLSS 5 is active, use a soft working-set floor so Windows never starves
    // `nvngx.dll` or NVIDIA's `nvgpucomp64.dll` shader compiler threads during commit spikes.
    let allow_hard_ws = !cfg.dlss5_enabled && want_ram_gb >= 12;
    if want_ram_gb != tr.attempted_ram_gb
        || (want_ram_gb > 0 && allow_hard_ws != tr.attempted_ram_hard)
    {
        tr.attempted_ram_gb = want_ram_gb;
        tr.attempted_ram_hard = allow_hard_ws;
        tr.ram_guard_refused = false;
        if want_ram_gb > 0 {
            let (mut cur_min, mut cur_max, mut cur_flags) = (0usize, 0usize, 0u32);
            let got_cur = unsafe {
                GetProcessWorkingSetSizeEx(
                    GetCurrentProcess(),
                    &mut cur_min,
                    &mut cur_max,
                    &mut cur_flags,
                ) != 0
            };
            if tr.orig_ws_bounds.is_none() && got_cur && cur_min > 0 && cur_max >= cur_min {
                tr.orig_ws_bounds = Some((cur_min, cur_max));
            }
            // Never shrink below current OS/Larp quota so v1.1.8 LARP_AUDIO_LOCK stays intact!
            let min = ((want_ram_gb as usize) << 30).max(if got_cur { cur_min } else { 0 });
            let max = min.saturating_mul(2).max(if got_cur { cur_max } else { 0 });
            let hard_ok = allow_hard_ws
                && unsafe {
                    SetProcessWorkingSetSizeEx(
                        GetCurrentProcess(),
                        min,
                        max,
                        QUOTA_LIMITS_HARDWS_MIN_ENABLE | QUOTA_LIMITS_HARDWS_MAX_DISABLE,
                    ) != 0
                };
            let ok = if hard_ok {
                true
            } else {
                unsafe {
                    SetProcessWorkingSetSizeEx(
                        GetCurrentProcess(),
                        min,
                        max,
                        QUOTA_LIMITS_HARDWS_MIN_DISABLE | QUOTA_LIMITS_HARDWS_MAX_DISABLE,
                    ) != 0
                }
            };
            if ok {
                tr.applied_ram_gb = want_ram_gb;
                tr.applied_ram_hard = hard_ok;
            } else {
                tr.ram_guard_refused = true;
                tr.applied_ram_hard = false;
            }
        } else if tr.applied_ram_gb > 0 {
            let (restore_min, restore_max) = tr.orig_ws_bounds.unwrap_or((64 << 20, 512 << 20));
            unsafe {
                let _ = SetProcessWorkingSetSizeEx(
                    GetCurrentProcess(),
                    restore_min,
                    restore_max,
                    QUOTA_LIMITS_HARDWS_MIN_DISABLE | QUOTA_LIMITS_HARDWS_MAX_DISABLE,
                );
            }
            tr.applied_ram_gb = 0;
            tr.applied_ram_hard = false;
        }
    }
    snap.ram_guard_label = if tr.ram_guard_refused {
        format!("{} GB Refused by OS", want_ram_gb)
    } else if tr.applied_ram_gb > 0 {
        if tr.applied_ram_hard {
            format!("{} GB Hard Locked", tr.applied_ram_gb)
        } else {
            format!("{} GB Floor Active", tr.applied_ram_gb)
        }
    } else {
        "Off".into()
    };

    // 6. Live thread scan & per-role priority management
    let get_desc = resolve_get_thread_description();
    let pid = unsafe { GetCurrentProcessId() };
    let h_snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0) };
    if h_snap == INVALID_HANDLE_VALUE || h_snap.is_null() {
        return snap;
    }

    let mut live_tids = HashSet::new();
    let mut entry = THREADENTRY32 {
        dwSize: std::mem::size_of::<THREADENTRY32>() as u32,
        ..unsafe { std::mem::zeroed() }
    };
    let mut ok = unsafe { Thread32First(h_snap, &mut entry) != 0 };
    while ok {
        if entry.th32OwnerProcessID == pid {
            let tid = entry.th32ThreadID;
            live_tids.insert(tid);
            snap.total_threads = snap.total_threads.saturating_add(1);
            let access = THREAD_QUERY_LIMITED_INFORMATION | THREAD_SET_INFORMATION;
            let th = unsafe { OpenThread(access, 0, tid) };
            if !th.is_null() {
                let name = if let Some(f) = get_desc {
                    let mut p_desc: *mut u16 = std::ptr::null_mut();
                    let hr = unsafe { f(th, &mut p_desc) };
                    if hr >= 0 && !p_desc.is_null() {
                        let mut len = 0usize;
                        unsafe {
                            while len < 128 && *p_desc.add(len) != 0 {
                                len += 1;
                            }
                            let slice = std::slice::from_raw_parts(p_desc, len);
                            let s = String::from_utf16_lossy(slice);
                            let _ = LocalFree(p_desc.cast());
                            s
                        }
                    } else {
                        String::new()
                    }
                } else {
                    String::new()
                };

                let role = classify_thread_name(&name);
                let mut cur_prio = unsafe { GetThreadPriority(th) };
                match role {
                    ThreadRole::Audio => snap.audio_threads = snap.audio_threads.saturating_add(1),
                    ThreadRole::HotRender => {
                        snap.render_threads = snap.render_threads.saturating_add(1)
                    }
                    ThreadRole::DirectStorage => {
                        snap.dstorage_threads = snap.dstorage_threads.saturating_add(1)
                    }
                    ThreadRole::Compiler => {
                        snap.compiler_threads = snap.compiler_threads.saturating_add(1)
                    }
                    ThreadRole::Other => {}
                }

                let desired: Option<i32> = if !cfg.governor_enabled {
                    None
                } else {
                    match role {
                        ThreadRole::Audio => cfg.audio_guard_xma.then_some(2),
                        ThreadRole::HotRender => Some(cfg.render_thread_priority),
                        ThreadRole::DirectStorage => {
                            (cfg.dstorage_thread_priority != 0).then_some(cfg.dstorage_thread_priority)
                        }
                        ThreadRole::Compiler => match cfg.compiler_throttle {
                            CompilerThrottle::Off => None,
                            CompilerThrottle::BelowNormal => Some(-1),
                            CompilerThrottle::Lowest => Some(-2),
                            CompilerThrottle::WarmupBoost => Some(1),
                        },
                        ThreadRole::Other => None,
                    }
                };

                if let Some(target) = desired {
                    // Never downgrade real-time THREAD_PRIORITY_TIME_CRITICAL (+15) audio/mixer threads
                    // (e.g. VODKA v0.5.1+ real-time WASAPI/APU mixer threads)!
                    if cur_prio >= 15 && target < cur_prio {
                        snap.tuned_threads = snap.tuned_threads.saturating_add(1);
                    } else {
                        tr.orig_thread_prios.entry(tid).or_insert(cur_prio);
                        if cur_prio != target && unsafe { SetThreadPriority(th, target) != 0 } {
                            cur_prio = target;
                        }
                        snap.tuned_threads = snap.tuned_threads.saturating_add(1);
                    }
                } else if let Some(orig) = tr.orig_thread_prios.remove(&tid) {
                    if cur_prio != orig && unsafe { SetThreadPriority(th, orig) != 0 } {
                        cur_prio = orig;
                    }
                }

                if !name.is_empty() && snap.named_threads.len() < 18 {
                    let role_str = match role {
                        ThreadRole::Audio => "AUDIO",
                        ThreadRole::HotRender => "RENDER",
                        ThreadRole::DirectStorage => "DSTOR",
                        ThreadRole::Compiler => "SHADER",
                        ThreadRole::Other => "OTHER",
                    };
                    if role != ThreadRole::Other || name.to_ascii_lowercase().contains("larp") {
                        snap.named_threads.push(ThreadInfo {
                            tid,
                            name,
                            role: role_str,
                            priority: cur_prio,
                        });
                    }
                }

                unsafe {
                    let _ = CloseHandle(th);
                }
            }
        }
        entry.dwSize = std::mem::size_of::<THREADENTRY32>() as u32;
        ok = unsafe { Thread32Next(h_snap, &mut entry) != 0 };
    }
    unsafe {
        let _ = CloseHandle(h_snap);
    }
    tr.orig_thread_prios.retain(|tid, _| live_tids.contains(tid));

    snap
}

#[cfg(not(windows))]
fn apply_governor_pass(cfg: &BoostConfig, _tr: &mut GovernorTracker) -> GovernorSnapshot {
    GovernorSnapshot {
        active: cfg.governor_enabled,
        process_prio_label: cfg.process_priority.name(),
        ram_guard_label: "Off".into(),
        ..Default::default()
    }
}

#[cfg(windows)]
type GetThreadDescriptionFn =
    unsafe extern "system" fn(*mut std::ffi::c_void, *mut *mut u16) -> i32;

#[cfg(windows)]
fn resolve_get_thread_description() -> Option<GetThreadDescriptionFn> {
    use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleA, GetProcAddress};
    static FN: OnceLock<Option<GetThreadDescriptionFn>> = OnceLock::new();
    *FN.get_or_init(|| unsafe {
        let k32 = GetModuleHandleA(b"kernel32.dll\0".as_ptr());
        if k32.is_null() {
            return None;
        }
        let p = GetProcAddress(k32, b"GetThreadDescription\0".as_ptr())?;
        Some(std::mem::transmute::<
            unsafe extern "system" fn() -> isize,
            GetThreadDescriptionFn,
        >(p))
    })
}

#[cfg(windows)]
fn set_timer_period_1ms(enable: bool) -> bool {
    use windows_sys::Win32::System::LibraryLoader::{
        GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
    };
    type TimePeriodFn = unsafe extern "system" fn(u32) -> u32;
    static WINMM: OnceLock<Option<(TimePeriodFn, TimePeriodFn)>> = OnceLock::new();
    let Some((begin_fn, end_fn)) = *WINMM.get_or_init(|| unsafe {
        let name: Vec<u16> = "winmm.dll\0".encode_utf16().collect();
        let h = LoadLibraryExW(
            name.as_ptr(),
            std::ptr::null_mut(),
            LOAD_LIBRARY_SEARCH_SYSTEM32,
        );
        if h.is_null() {
            return None;
        }
        let b = GetProcAddress(h, b"timeBeginPeriod\0".as_ptr())?;
        let e = GetProcAddress(h, b"timeEndPeriod\0".as_ptr())?;
        Some((
            std::mem::transmute::<unsafe extern "system" fn() -> isize, TimePeriodFn>(b),
            std::mem::transmute::<unsafe extern "system" fn() -> isize, TimePeriodFn>(e),
        ))
    }) else {
        return false;
    };
    unsafe {
        if enable {
            begin_fn(1) == 0
        } else {
            end_fn(1) == 0
        }
    }
}

#[cfg(not(windows))]
fn set_timer_period_1ms(_enable: bool) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thread_classifier_recognizes_real_larp_workers() {
        assert_eq!(classify_thread_name("larp XMA decoder"), ThreadRole::Audio);
        assert_eq!(classify_thread_name("larp-apu"), ThreadRole::Audio);
        assert_eq!(classify_thread_name("larp-dsp"), ThreadRole::Audio);
        assert_eq!(classify_thread_name("larp-frame-pacer"), ThreadRole::HotRender);
        assert_eq!(classify_thread_name("larp-late-wait"), ThreadRole::HotRender);
        assert_eq!(classify_thread_name("larp-land"), ThreadRole::HotRender);
        assert_eq!(classify_thread_name("larp-relay"), ThreadRole::HotRender);
        assert_eq!(classify_thread_name("larp-value-wait"), ThreadRole::HotRender);
        assert_eq!(classify_thread_name("larp-textures"), ThreadRole::HotRender);
        assert_eq!(classify_thread_name("larp-wide-0"), ThreadRole::HotRender);
        assert_eq!(classify_thread_name("title-main"), ThreadRole::HotRender);
        assert_eq!(classify_thread_name("dstorage 0"), ThreadRole::DirectStorage);
        assert_eq!(classify_thread_name("dstorage store"), ThreadRole::DirectStorage);
        assert_eq!(classify_thread_name("larp-pipelines-0"), ThreadRole::Compiler);
        assert_eq!(classify_thread_name("larp-pipeline-blobs"), ThreadRole::Compiler);
        assert_eq!(classify_thread_name("larp-pipelines-listed"), ThreadRole::Compiler);
        assert_eq!(classify_thread_name("larp-reaper"), ThreadRole::Other);
        assert_eq!(classify_thread_name("larp-boost-gov"), ThreadRole::Other);
        assert_eq!(classify_thread_name("RandomWorker"), ThreadRole::Other);
    }
}
