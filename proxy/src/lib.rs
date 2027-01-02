//! Update-proof DirectX 12 `dxgi.dll` drop-in smart performance booster proxy for Larp (`v2.0.0`).
//!
//! Hardened production implementation:
//! - Pins its own `HMODULE` (`GET_MODULE_HANDLE_EX_FLAG_PIN`) once hooks/threads attach so
//!   `FreeLibrary` can never unmap live vtable trampolines or worker threads; `DllMain` holds
//!   ZERO mutexes and calls ZERO COM/D3D12 APIs.
//! - Naked x64 passthrough trampolines preserve `rcx/rdx/r8/r9` + `xmm0..xmm3` with atomic
//!   `Release` publication AFTER `on_dxgi_early_init()`.
//! - Larp Raw Input (`WM_INPUT`) suppression + UI-thread `ClipCursor(NULL)` / `ShowCursor(1)`
//!   so opening Larp Boost from KB+M gameplay immediately reveals the cursor with zero camera spin!
//! - Per-swapchain `OverlayUploadState`, SDR + HDR10 + scRGB Neural Clarity shader pass, verified
//!   `queue.Signal()` fence tracking with bounded timeout + device-removed guard, and `ResizeBuffers1`
//!   queue sync.

#![cfg(all(windows, target_arch = "x86_64"))]

use std::cell::Cell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, Once, OnceLock};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::HANDLE;
use windows::Win32::Graphics::Direct3D::{
    D3D_FEATURE_LEVEL, D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_12_0,
};
use windows::Win32::Graphics::Direct3D12::{
    D3D12_COMMAND_LIST_TYPE_DIRECT, D3D12_COMMAND_QUEUE_DESC, D3D12_COMMAND_QUEUE_FLAG_NONE,
    D3D12_FENCE_FLAG_NONE, D3D12_RESOURCE_BARRIER, D3D12_RESOURCE_BARRIER_0,
    D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES, D3D12_RESOURCE_BARRIER_FLAG_NONE,
    D3D12_RESOURCE_BARRIER_TYPE_TRANSITION, D3D12_RESOURCE_STATE_PRESENT,
    D3D12_RESOURCE_STATE_RENDER_TARGET, D3D12_RESOURCE_STATES, D3D12_RESOURCE_TRANSITION_BARRIER,
    ID3D12CommandAllocator, ID3D12CommandList, ID3D12CommandQueue, ID3D12Device, ID3D12Fence,
    ID3D12GraphicsCommandList, ID3D12Resource,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_ALPHA_MODE_UNSPECIFIED, DXGI_FORMAT, DXGI_FORMAT_R8G8B8A8_UNORM,
    DXGI_FORMAT_R10G10B10A2_UNORM, DXGI_FORMAT_R16G16B16A16_FLOAT, DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{
    DXGI_MEMORY_SEGMENT_GROUP_LOCAL, DXGI_MEMORY_SEGMENT_GROUP_NON_LOCAL, DXGI_PRESENT_PARAMETERS,
    DXGI_QUERY_VIDEO_MEMORY_INFO, DXGI_SCALING_STRETCH, DXGI_SWAP_CHAIN_DESC,
    DXGI_SWAP_CHAIN_DESC1, DXGI_SWAP_EFFECT_FLIP_DISCARD, DXGI_USAGE_RENDER_TARGET_OUTPUT,
    IDXGIAdapter, IDXGIAdapter3, IDXGIFactory1, IDXGIFactory2, IDXGIFactory4, IDXGIFactory5,
    IDXGIFactory6, IDXGIFactory7, IDXGISwapChain1, IDXGISwapChain3,
};
use windows::core::{GUID, HRESULT, IUnknown, Interface};
use windows_sys::Win32::Foundation::{
    CloseHandle, FreeLibrary, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM,
};
use windows_sys::Win32::Graphics::Gdi::{
    BLACK_BRUSH, BeginPaint, ClientToScreen, EndPaint, FillRect, GetDC, GetStockObject, HDC,
    InvalidateRect, PAINTSTRUCT, ReleaseDC,
};
use windows_sys::Win32::System::Diagnostics::Debug::{
    EXCEPTION_POINTERS, LPTOP_LEVEL_EXCEPTION_FILTER, SetUnhandledExceptionFilter,
};
use windows_sys::Win32::System::LibraryLoader::{
    DisableThreadLibraryCalls, GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS,
    GET_MODULE_HANDLE_EX_FLAG_PIN, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
    GetModuleFileNameW, GetModuleHandleA, GetModuleHandleExW, GetModuleHandleW, GetProcAddress,
    LoadLibraryW,
};
use windows_sys::Win32::System::Memory::{PAGE_READWRITE, VirtualProtect};
use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;
use windows_sys::Win32::System::Threading::{
    CreateEventW, CreateThread, GetCurrentProcessId, ResetEvent, WaitForSingleObject,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallWindowProcW, ClipCursor, CreateWindowExW, DefWindowProcW, DestroyWindow,
    GCLP_HBRBACKGROUND, GWLP_WNDPROC, GetClientRect, GetForegroundWindow,
    GetWindowThreadProcessId, IsIconic, IsWindow, IsWindowVisible, SetClassLongPtrW,
    SetWindowLongPtrW, ShowCursor, WM_ACTIVATE, WM_CHAR, WM_DESTROY, WM_ERASEBKGND, WM_KEYDOWN,
    WM_KEYUP, WM_KILLFOCUS, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN,
    WM_MBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCDESTROY, WM_PAINT, WM_RBUTTONDBLCLK,
    WM_RBUTTONDOWN, WM_RBUTTONUP, WM_SIZE, WM_SYSCHAR, WM_SYSKEYDOWN, WM_SYSKEYUP, WM_XBUTTONDOWN,
    WM_XBUTTONUP, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP,
};

const WM_INPUT: u32 = 0x00FF;
const NUM_ALLOCS: usize = 4;
const FENCE_WAIT_TIMEOUT_MS: u32 = 2000;
const MAX_LOG_BYTES: u64 = 512 * 1024;

static DLL_HMODULE: AtomicUsize = AtomicUsize::new(0);
static DLL_PINNED: AtomicBool = AtomicBool::new(false);
static DLL_DIR: OnceLock<PathBuf> = OnceLock::new();
static INIT_EXPORTS_ONCE: Once = Once::new();
static CHAINED_BACKEND: OnceLock<String> = OnceLock::new();

static FN_CREATE_FACTORY: AtomicUsize = AtomicUsize::new(0);
static FN_CREATE_FACTORY1: AtomicUsize = AtomicUsize::new(0);
static FN_CREATE_FACTORY2: AtomicUsize = AtomicUsize::new(0);
// Direct System32\dxgi.dll exports used for re-entrancy fallback when a chained proxy such as
// OptiScaler (`dxgi_chain.dll`) resolves `dxgi.dll!CreateDXGIFactory*` back into us (prevents
// infinite recursion / `exit -1073741571` `STATUS_STACK_OVERFLOW`!).
static SYS_CREATE_FACTORY: AtomicUsize = AtomicUsize::new(0);
static SYS_CREATE_FACTORY1: AtomicUsize = AtomicUsize::new(0);
static SYS_CREATE_FACTORY2: AtomicUsize = AtomicUsize::new(0);

static PASSTHRU_APPLY_COMPAT: AtomicUsize = AtomicUsize::new(0);
static PASSTHRU_COMPAT_STRING: AtomicUsize = AtomicUsize::new(0);
static PASSTHRU_COMPAT_VALUE: AtomicUsize = AtomicUsize::new(0);
static PASSTHRU_D3D10_CREATE_DEV: AtomicUsize = AtomicUsize::new(0);
static PASSTHRU_D3D10_CREATE_LAYERED: AtomicUsize = AtomicUsize::new(0);
static PASSTHRU_D3D10_GET_LAYERED_SZ: AtomicUsize = AtomicUsize::new(0);
static PASSTHRU_D3D10_REG_LAYERS: AtomicUsize = AtomicUsize::new(0);
static PASSTHRU_DECLARE_REMOVAL: AtomicUsize = AtomicUsize::new(0);
static PASSTHRU_DISABLE_VBLANK: AtomicUsize = AtomicUsize::new(0);
static PASSTHRU_DUMP_JOURNAL: AtomicUsize = AtomicUsize::new(0);
static PASSTHRU_GET_DEBUG_IF1: AtomicUsize = AtomicUsize::new(0);
static PASSTHRU_REPORT_ADAPTER: AtomicUsize = AtomicUsize::new(0);
static PASSTHRU_PIX_BEGIN: AtomicUsize = AtomicUsize::new(0);
static PASSTHRU_PIX_END: AtomicUsize = AtomicUsize::new(0);
static PASSTHRU_PIX_STATE: AtomicUsize = AtomicUsize::new(0);
static PASSTHRU_SET_APPCOMPAT: AtomicUsize = AtomicUsize::new(0);
static PASSTHRU_UPDATE_HMD: AtomicUsize = AtomicUsize::new(0);

static FIRST_PRESENT_LOGGED: AtomicBool = AtomicBool::new(false);
static SL_UNWRAP_LOGGED: AtomicBool = AtomicBool::new(false);
static NON_DX12_LOGGED: AtomicBool = AtomicBool::new(false);
static PHASE_B_LOGGED: AtomicBool = AtomicBool::new(false);
static STANDALONE_MODE: AtomicBool = AtomicBool::new(false);
static STANDALONE_HOOKS_ARMED: AtomicBool = AtomicBool::new(false);
static NEED_QUEUE_CAPTURE: AtomicBool = AtomicBool::new(false);
static STANDALONE_SWAPCHAIN_ATTACHED: AtomicBool = AtomicBool::new(false);
static CRASH_DIAG_ONCE: Once = Once::new();
static FATAL_EXC_LOGGED: AtomicBool = AtomicBool::new(false);
static PREV_UNHANDLED_FILTER: AtomicUsize = AtomicUsize::new(0);

/// Exported sentinel so we never accidentally chain-load another copy of our own `dxgi.dll`.
#[unsafe(no_mangle)]
pub extern "system" fn M0ModMenuProxyMarker() -> u32 {
    0x4D30_4D4D
}

fn pin_self_module() {
    if DLL_PINNED.swap(true, Ordering::AcqRel) {
        return;
    }
    let mut hmod = std::ptr::null_mut();
    unsafe {
        let _ = GetModuleHandleExW(
            GET_MODULE_HANDLE_EX_FLAG_PIN | GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS,
            (pin_self_module as *const ()).cast(),
            &mut hmod,
        );
    }
}

fn proxy_log_path() -> PathBuf {
    m0_mod_menu::config::resolve_stuff_dir().join("M0_mod_menu.log")
}

fn proxy_log(msg: &str) {
    use std::io::Write;
    let path = proxy_log_path();
    if let Some(p) = path.parent() {
        let _ = std::fs::create_dir_all(p);
    }
    if let Ok(meta) = std::fs::metadata(&path)
        && meta.len() > MAX_LOG_BYTES
    {
        let _ = std::fs::write(&path, "");
    }
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
    {
        let _ = writeln!(f, "[pid={}] {msg}", std::process::id());
    }
}

fn current_exe_name() -> String {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .unwrap_or_else(|| "<unknown>".into())
}

fn module_name_from_hmodule(hmod: *mut c_void) -> Option<String> {
    if hmod.is_null() {
        return None;
    }
    let mut buf = [0u16; 512];
    let len = unsafe { GetModuleFileNameW(hmod, buf.as_mut_ptr(), buf.len() as u32) as usize };
    if len == 0 || len >= buf.len() {
        return None;
    }
    let full = String::from_utf16_lossy(&buf[..len]);
    Some(
        full.rsplit(['\\', '/'])
            .next()
            .unwrap_or(&full)
            .to_owned(),
    )
}

fn module_name_and_offset(addr: usize) -> String {
    if addr == 0 {
        return "<null>".into();
    }
    let mut hmod: *mut c_void = std::ptr::null_mut();
    let ok = unsafe {
        GetModuleHandleExW(
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
            addr as *const u16,
            &mut hmod,
        ) != 0
    };
    if ok && !hmod.is_null() {
        let off = addr.saturating_sub(hmod as usize);
        if let Some(name) = module_name_from_hmodule(hmod) {
            return format!("{name}+0x{off:X}");
        }
    }
    format!("0x{addr:X}")
}

/// Read-only, non-swallowing top-level crash logger: runs ONLY when an unhandled fatal exception
/// (such as MSVC C++ `0xE06D7363` / `exit -529697949` or `0xC0000005`) is about to terminate
/// `larp.exe`, records the exact faulting & throwing DLL to `M0_mod_menu.log`, and chains cleanly
/// to any previously registered handler. Never intercepts handled VEH/SEH faults.
unsafe extern "system" fn unhandled_exception_logger(ep: *const EXCEPTION_POINTERS) -> i32 {
    if !ep.is_null() && !FATAL_EXC_LOGGED.swap(true, Ordering::AcqRel) {
        let rec_ptr = unsafe { (*ep).ExceptionRecord };
        if !rec_ptr.is_null() {
            let rec = unsafe { &*rec_ptr };
            let code = rec.ExceptionCode as u32;
            let is_fatal = code == 0xE06D_7363 || (code & 0xC000_0000) == 0xC000_0000;
            if is_fatal {
                let addr = rec.ExceptionAddress as usize;
                let where_s = module_name_and_offset(addr);
                let mut extra = String::new();
                // On x64 MSVC `_CxxThrowException`, `ExceptionInformation[3]` is the throwing HMODULE!
                if code == 0xE06D_7363 && rec.NumberParameters >= 4 {
                    let magic = rec.ExceptionInformation[0];
                    let throw_hmod = rec.ExceptionInformation[3] as *mut c_void;
                    if magic == 0x1993_0520
                        && let Some(m) = module_name_from_hmodule(throw_hmod)
                    {
                        extra = format!(" throw_module={m}");
                    }
                }
                let _ = catch_unwind(AssertUnwindSafe(|| {
                    proxy_log(&format!(
                        "[M0 Mod Menu] FATAL unhandled exception 0x{code:08X} (exit {}) at {where_s}{extra}",
                        code as i32
                    ));
                }));
            }
        }
    }
    let prev = PREV_UNHANDLED_FILTER.load(Ordering::Acquire);
    if prev != 0 {
        let f: unsafe extern "system" fn(*const EXCEPTION_POINTERS) -> i32 =
            unsafe { std::mem::transmute(prev) };
        unsafe { f(ep) }
    } else {
        0 // EXCEPTION_CONTINUE_SEARCH
    }
}

fn install_crash_diagnostics() {
    CRASH_DIAG_ONCE.call_once(|| {
        std::panic::set_hook(Box::new(|info| {
            let loc = info
                .location()
                .map(|l| format!("{}:{}", l.file(), l.line()))
                .unwrap_or_else(|| "<unknown>".into());
            let msg = if let Some(s) = info.payload().downcast_ref::<&str>() {
                (*s).to_owned()
            } else if let Some(s) = info.payload().downcast_ref::<String>() {
                s.clone()
            } else {
                "<non-string panic>".into()
            };
            proxy_log(&format!("[M0 Mod Menu] PANIC caught at {loc}: {msg}"));
        }));
        let prev: LPTOP_LEVEL_EXCEPTION_FILTER =
            unsafe { SetUnhandledExceptionFilter(Some(unhandled_exception_logger)) };
        if let Some(f) = prev {
            PREV_UNHANDLED_FILTER.store(f as *const () as usize, Ordering::Release);
        }
    });
}

fn contains_subslice(haystack: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty()
        && haystack.len() >= needle.len()
        && haystack.windows(needle.len()).any(|w| w == needle)
}

/// Detects whether a DLL file on disk is OptiScaler (renamed to `dxgi.dll`, `dxgi_chain.dll`, etc.).
/// OptiScaler checks its own DLL filename and Detours DXGI/D3D12 internally — chain-loading it as
/// `dxgi_chain.dll` breaks its proxy dispatch and causes `0xC00000FD` / `0xC0000005` crashes!
fn is_optiscaler_file(path: &std::path::Path) -> bool {
    let Ok(bytes) = std::fs::read(path) else {
        return false;
    };
    const UTF16_OPTISCALER: &[u8] = b"O\0p\0t\0i\0S\0c\0a\0l\0e\0r\0.\0d\0l\0l\0";
    contains_subslice(&bytes, b"OptiScaler.dll")
        || contains_subslice(&bytes, b"OptiScaler.ini")
        || contains_subslice(&bytes, UTF16_OPTISCALER)
}

/// Returns true if OptiScaler / AMDNR is currently loaded in the host process (via
/// `OptiScaler.dll`, `dxgi.dll`, `winmm.dll`, `version.dll`, `d3d12.dll`, `dbghelp.dll`,
/// or its runtime/FG sidecar DLLs). Never triggers on a bare `OptiScaler.ini` without a DLL.
fn is_optiscaler_loaded_in_process() -> bool {
    for dll in [
        "OptiScaler.dll\0",
        "dlssg_to_fsr3_amd_is_better.dll\0",
        "libxess_fg.dll\0",
        "MochizukiNrRuntime.dll\0",
        "LmxxfNrRuntime.dll\0",
    ] {
        let w: Vec<u16> = dll.encode_utf16().collect();
        if unsafe { !GetModuleHandleW(w.as_ptr()).is_null() } {
            return true;
        }
    }
    let dxgi_w: Vec<u16> = "dxgi.dll\0".encode_utf16().collect();
    let h = unsafe { GetModuleHandleW(dxgi_w.as_ptr()) };
    if !h.is_null() {
        let mut buf = [0u16; 1024];
        let len = unsafe { GetModuleFileNameW(h, buf.as_mut_ptr(), buf.len() as u32) as usize };
        if len > 0 && len < buf.len() {
            let p = PathBuf::from(String::from_utf16_lossy(&buf[..len]));
            let low = p.to_string_lossy().to_ascii_lowercase();
            if !low.contains("\\system32\\") && is_optiscaler_file(&p) {
                return true;
            }
        }
    }
    false
}

extern "system" fn init_real_dxgi_exports() {
    INIT_EXPORTS_ONCE.call_once(|| {
        let hmod = DLL_HMODULE.load(Ordering::Relaxed);
        if hmod != 0 {
            let mut buf = [0u16; 1024];
            let len = unsafe {
                GetModuleFileNameW(hmod as *mut c_void, buf.as_mut_ptr(), buf.len() as u32) as usize
            };
            if len > 0 && len < buf.len() {
                let path = PathBuf::from(String::from_utf16_lossy(&buf[..len]));
                if let Some(parent) = path.parent() {
                    let _ = DLL_DIR.set(parent.to_path_buf());
                }
            }
        }
        install_crash_diagnostics();

        let mut sys = [0u16; 512];
        let n = unsafe { GetSystemDirectoryW(sys.as_mut_ptr(), sys.len() as u32) as usize };
        if n == 0 || n >= sys.len() - 12 {
            return;
        }
        let mut sys_wide: Vec<u16> = sys[..n].to_vec();
        for ch in "\\dxgi.dll\0".encode_utf16() {
            sys_wide.push(ch);
        }
        let sys_h = unsafe { LoadLibraryW(sys_wide.as_ptr()) };
        if sys_h.is_null() {
            return;
        }

        let mut primary_h = sys_h;
        if let Some(dir) = DLL_DIR.get() {
            for cand_name in ["dxgi_chain.dll", "dxgi.dll.bak"] {
                let cand = dir.join(cand_name);
                if cand.is_file() {
                    if is_optiscaler_file(&cand) {
                        proxy_log(&format!(
                            "[M0 Mod Menu] WARNING: Refusing to chain-load OptiScaler as '{cand_name}' (OptiScaler crashes if renamed to dxgi_chain.dll). Run M0-Mod-Menu-Setup.exe → Install to auto-repair OptiScaler and switch M0 to OptiScaler-Safe Standalone mode (Larp\\mods\\M0ModMenu.dll)!"
                        ));
                        continue;
                    }
                    let wide: Vec<u16> = cand
                        .as_os_str()
                        .to_string_lossy()
                        .encode_utf16()
                        .chain(std::iter::once(0))
                        .collect();
                    let ch = unsafe { LoadLibraryW(wide.as_ptr()) };
                    if !ch.is_null() && (ch as usize) != hmod {
                        if unsafe {
                            GetProcAddress(ch, b"M0ModMenuProxyMarker\0".as_ptr()).is_some()
                                || GetProcAddress(ch, b"LarpBoostProxyMarker\0".as_ptr()).is_some()
                        } {
                            unsafe {
                                let _ = FreeLibrary(ch);
                            }
                            continue;
                        }
                        if unsafe {
                            GetProcAddress(ch, b"CreateDXGIFactory1\0".as_ptr()).is_some()
                        } {
                            primary_h = ch;
                            let _ = CHAINED_BACKEND.set(cand_name.to_owned());
                            break;
                        }
                        unsafe {
                            let _ = FreeLibrary(ch);
                        }
                    }
                }
            }
        }

        // Pure passthrough inside launcher GUIs (e.g. `vodka-launcher.exe`) so M0 NEVER hooks
        // launcher input IAT entries or leaks stale `LARP_*` env vars into child `vodka.exe`!
        let is_launcher = m0_mod_menu::injector::is_launcher_process();
        if !is_launcher {
            // Run Phase A BEFORE publishing atomic passthrough slots (never unwind across FFI).
            let _ = catch_unwind(AssertUnwindSafe(|| {
                m0_mod_menu::on_dxgi_early_init(DLL_DIR.get().cloned());
                install_input_iat_hooks();
            }));
        }

        let resolve_sys = |name: &[u8]| -> usize {
            unsafe { GetProcAddress(sys_h, name.as_ptr()).map_or(0, |f| f as usize) }
        };
        SYS_CREATE_FACTORY.store(resolve_sys(b"CreateDXGIFactory\0"), Ordering::Release);
        SYS_CREATE_FACTORY1.store(resolve_sys(b"CreateDXGIFactory1\0"), Ordering::Release);
        SYS_CREATE_FACTORY2.store(resolve_sys(b"CreateDXGIFactory2\0"), Ordering::Release);

        let resolve = |name: &[u8]| -> usize {
            unsafe {
                GetProcAddress(primary_h, name.as_ptr())
                    .or_else(|| GetProcAddress(sys_h, name.as_ptr()))
                    .map_or(0, |f| f as usize)
            }
        };
        FN_CREATE_FACTORY.store(resolve(b"CreateDXGIFactory\0"), Ordering::Release);
        FN_CREATE_FACTORY1.store(resolve(b"CreateDXGIFactory1\0"), Ordering::Release);
        FN_CREATE_FACTORY2.store(resolve(b"CreateDXGIFactory2\0"), Ordering::Release);

        PASSTHRU_APPLY_COMPAT.store(resolve(b"ApplyCompatResolutionQuirking\0"), Ordering::Release);
        PASSTHRU_COMPAT_STRING.store(resolve(b"CompatString\0"), Ordering::Release);
        PASSTHRU_COMPAT_VALUE.store(resolve(b"CompatValue\0"), Ordering::Release);
        PASSTHRU_D3D10_CREATE_DEV.store(resolve(b"DXGID3D10CreateDevice\0"), Ordering::Release);
        PASSTHRU_D3D10_CREATE_LAYERED.store(resolve(b"DXGID3D10CreateLayeredDevice\0"), Ordering::Release);
        PASSTHRU_D3D10_GET_LAYERED_SZ.store(resolve(b"DXGID3D10GetLayeredDeviceSize\0"), Ordering::Release);
        PASSTHRU_D3D10_REG_LAYERS.store(resolve(b"DXGID3D10RegisterLayers\0"), Ordering::Release);
        PASSTHRU_DECLARE_REMOVAL.store(resolve(b"DXGIDeclareAdapterRemovalSupport\0"), Ordering::Release);
        PASSTHRU_DISABLE_VBLANK.store(resolve(b"DXGIDisableVBlankVirtualization\0"), Ordering::Release);
        PASSTHRU_DUMP_JOURNAL.store(resolve(b"DXGIDumpJournal\0"), Ordering::Release);
        PASSTHRU_GET_DEBUG_IF1.store(resolve(b"DXGIGetDebugInterface1\0"), Ordering::Release);
        PASSTHRU_REPORT_ADAPTER.store(resolve(b"DXGIReportAdapterConfiguration\0"), Ordering::Release);
        PASSTHRU_PIX_BEGIN.store(resolve(b"PIXBeginCapture\0"), Ordering::Release);
        PASSTHRU_PIX_END.store(resolve(b"PIXEndCapture\0"), Ordering::Release);
        PASSTHRU_PIX_STATE.store(resolve(b"PIXGetCaptureState\0"), Ordering::Release);
        PASSTHRU_SET_APPCOMPAT.store(resolve(b"SetAppCompatStringPointer\0"), Ordering::Release);
        PASSTHRU_UPDATE_HMD.store(resolve(b"UpdateHMDEmulationStatus\0"), Ordering::Release);

        if is_launcher {
            proxy_log(&format!(
                "[M0 Mod Menu] Passthrough v{} exe={} (launcher excluded — zero hooks, zero env injection)",
                env!("CARGO_PKG_VERSION"),
                current_exe_name(),
            ));
        } else {
            proxy_log(&format!(
                "[M0 Mod Menu] Loaded v{} exe={} console={} chain={}",
                env!("CARGO_PKG_VERSION"),
                current_exe_name(),
                m0_mod_menu::injector::current_console_tier(),
                CHAINED_BACKEND
                    .get()
                    .map_or("System32\\dxgi.dll", String::as_str),
            ));
        }
    });
}

fn probe_primary_gpu_from_factory(
    factory_raw: *mut c_void,
) -> Option<m0_mod_menu::config::DxgiGpuInfo> {
    let unk = unsafe { IUnknown::from_raw_borrowed(&factory_raw) }?;
    let fac1 = unk.cast::<IDXGIFactory1>().ok()?;
    let mut best: Option<m0_mod_menu::config::DxgiGpuInfo> = None;
    for i in 0..8u32 {
        let Ok(ad) = (unsafe { fac1.EnumAdapters1(i) }) else {
            break;
        };
        let Ok(desc) = (unsafe { ad.GetDesc1() }) else {
            continue;
        };
        if (desc.Flags & 2) != 0 {
            continue;
        }
        let vram_mb = (desc.DedicatedVideoMemory / (1024 * 1024)) as u32;
        if best.as_ref().is_none_or(|b| vram_mb > b.vram_mb) {
            let end = desc
                .Description
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(desc.Description.len());
            let name = String::from_utf16_lossy(&desc.Description[..end]);
            best = Some(m0_mod_menu::config::DxgiGpuInfo {
                name,
                vendor_id: desc.VendorId,
                device_id: desc.DeviceId,
                vram_mb,
            });
        }
    }
    best
}

fn check_phase_b_injection(probed_gpu: Option<m0_mod_menu::config::DxgiGpuInfo>) {
    m0_mod_menu::on_dxgi_pre_device_check(probed_gpu);
    if !PHASE_B_LOGGED.load(Ordering::Relaxed) {
        let rep = m0_mod_menu::injector::latest_report();
        if rep.phase_b_ran && !PHASE_B_LOGGED.swap(true, Ordering::AcqRel) {
            let keys: Vec<String> = rep
                .injected
                .iter()
                .map(|(k, v)| format!("{k}={v}"))
                .collect();
            proxy_log(&format!(
                "[M0 Mod Menu] Phase B injected {} switches (preserved {}): {}",
                rep.injected.len(),
                rep.preserved_existing.len(),
                keys.join(" ")
            ));
            for w in &rep.warnings {
                proxy_log(&format!("[M0 Mod Menu] {w}"));
            }
        }
    }
}

macro_rules! dxgi_passthru {
    ($export:ident, $slot:ident) => {
        #[unsafe(no_mangle)]
        #[unsafe(naked)]
        pub unsafe extern "system" fn $export() {
            core::arch::naked_asm!(
                "mov rax, qword ptr [rip + {slot}]",
                "test rax, rax",
                "jnz 2f",
                "sub rsp, 0x88",
                "mov qword ptr [rsp + 0x20], rcx",
                "mov qword ptr [rsp + 0x28], rdx",
                "mov qword ptr [rsp + 0x30], r8",
                "mov qword ptr [rsp + 0x38], r9",
                "movdqu xmmword ptr [rsp + 0x40], xmm0",
                "movdqu xmmword ptr [rsp + 0x50], xmm1",
                "movdqu xmmword ptr [rsp + 0x60], xmm2",
                "movdqu xmmword ptr [rsp + 0x70], xmm3",
                "call {init}",
                "mov rcx, qword ptr [rsp + 0x20]",
                "mov rdx, qword ptr [rsp + 0x28]",
                "mov r8,  qword ptr [rsp + 0x30]",
                "mov r9,  qword ptr [rsp + 0x38]",
                "movdqu xmm0, xmmword ptr [rsp + 0x40]",
                "movdqu xmm1, xmmword ptr [rsp + 0x50]",
                "movdqu xmm2, xmmword ptr [rsp + 0x60]",
                "movdqu xmm3, xmmword ptr [rsp + 0x70]",
                "add rsp, 0x88",
                "mov rax, qword ptr [rip + {slot}]",
                "test rax, rax",
                "jz 3f",
                "2:",
                "jmp rax",
                "3:",
                "mov eax, 0x80004001",
                "ret",
                slot = sym $slot,
                init = sym init_real_dxgi_exports,
            );
        }
    };
}

dxgi_passthru!(ApplyCompatResolutionQuirking, PASSTHRU_APPLY_COMPAT);
dxgi_passthru!(CompatString, PASSTHRU_COMPAT_STRING);
dxgi_passthru!(CompatValue, PASSTHRU_COMPAT_VALUE);
dxgi_passthru!(DXGID3D10CreateDevice, PASSTHRU_D3D10_CREATE_DEV);
dxgi_passthru!(DXGID3D10CreateLayeredDevice, PASSTHRU_D3D10_CREATE_LAYERED);
dxgi_passthru!(DXGID3D10GetLayeredDeviceSize, PASSTHRU_D3D10_GET_LAYERED_SZ);
dxgi_passthru!(DXGID3D10RegisterLayers, PASSTHRU_D3D10_REG_LAYERS);
dxgi_passthru!(DXGIDeclareAdapterRemovalSupport, PASSTHRU_DECLARE_REMOVAL);
dxgi_passthru!(DXGIDisableVBlankVirtualization, PASSTHRU_DISABLE_VBLANK);
dxgi_passthru!(DXGIDumpJournal, PASSTHRU_DUMP_JOURNAL);
dxgi_passthru!(DXGIGetDebugInterface1, PASSTHRU_GET_DEBUG_IF1);
dxgi_passthru!(DXGIReportAdapterConfiguration, PASSTHRU_REPORT_ADAPTER);
dxgi_passthru!(PIXBeginCapture, PASSTHRU_PIX_BEGIN);
dxgi_passthru!(PIXEndCapture, PASSTHRU_PIX_END);
dxgi_passthru!(PIXGetCaptureState, PASSTHRU_PIX_STATE);
dxgi_passthru!(SetAppCompatStringPointer, PASSTHRU_SET_APPCOMPAT);
dxgi_passthru!(UpdateHMDEmulationStatus, PASSTHRU_UPDATE_HMD);

/// Stack-only ASCII case-insensitive check used inside `DllMain` to distinguish standalone
/// injection (`M0ModMenu.dll`, `*.asi`, etc.) from drop-in `dxgi.dll` proxy mode without any
/// heap allocations or lock acquisitions under the Windows loader lock.
fn is_standalone_dll_module(hinst: *mut c_void) -> bool {
    let mut buf = [0u16; 512];
    let len = unsafe { GetModuleFileNameW(hinst, buf.as_mut_ptr(), buf.len() as u32) as usize };
    if len == 0 || len >= buf.len() {
        return false;
    }
    let mut start = 0usize;
    for (i, &cu) in buf[..len].iter().enumerate() {
        if cu == b'\\' as u16 || cu == b'/' as u16 {
            start = i + 1;
        }
    }
    let name = &buf[start..len];
    let eq_ascii = |s: &[u8]| -> bool {
        name.len() == s.len()
            && name
                .iter()
                .zip(s.iter())
                .all(|(&cu, &b)| cu <= 0x7F && (cu as u8).eq_ignore_ascii_case(&b))
    };
    !(eq_ascii(b"dxgi.dll") || eq_ascii(b"dxgi_chain.dll") || eq_ascii(b"dxgi.dll.bak"))
}

/// Stack-only extraction of `hinst`'s parent directory for loader-lock-safe `DllMain` env setup.
fn module_parent_dir_in_attach(hinst: *mut c_void) -> Option<PathBuf> {
    let mut buf = [0u16; 512];
    let len = unsafe { GetModuleFileNameW(hinst, buf.as_mut_ptr(), buf.len() as u32) as usize };
    if len == 0 || len >= buf.len() {
        return None;
    }
    let last_sep = buf[..len]
        .iter()
        .rposition(|&cu| cu == b'\\' as u16 || cu == b'/' as u16)?;
    Some(PathBuf::from(String::from_utf16_lossy(&buf[..last_sep])))
}

#[unsafe(no_mangle)]
pub extern "system" fn DllMain(hinst: *mut c_void, reason: u32, _reserved: *mut c_void) -> i32 {
    if reason == 1 {
        DLL_HMODULE.store(hinst as usize, Ordering::Relaxed);
        unsafe {
            let _ = DisableThreadLibraryCalls(hinst);
        }
        // Apply loader-lock-safe Phase A display/boot switches (e.g. `LARP_DISPLAY_MODE=borderless`)
        // BEFORE the host creates the `Americas` HWND via `CreateWindowExW` on Launch #1.
        let _ = catch_unwind(AssertUnwindSafe(|| {
            let dll_dir = module_parent_dir_in_attach(hinst);
            m0_mod_menu::injector::apply_phase_a_loader_safe_in_dll_attach(dll_dir.as_deref());
        }));
        if is_standalone_dll_module(hinst) {
            STANDALONE_MODE.store(true, Ordering::Release);
            unsafe {
                let th = CreateThread(
                    std::ptr::null(),
                    0,
                    Some(standalone_attach_thread),
                    std::ptr::null(),
                    0,
                    std::ptr::null_mut(),
                );
                if !th.is_null() {
                    let _ = CloseHandle(th);
                }
            }
        }
    } else if reason == 0 {
        // DLL_PROCESS_DETACH: lock-free kernel32 TerminateJobObject so nvngx.dll --live exits
        // immediately before launch.ps1 accesses logs\play.log!
        m0_mod_menu::neural_engine::terminate_worker_job_on_process_exit();
    }
    1
}

type CreateDxgiFactoryFn = unsafe extern "system" fn(*const GUID, *mut *mut c_void) -> HRESULT;
type CreateDxgiFactory2Fn =
    unsafe extern "system" fn(u32, *const GUID, *mut *mut c_void) -> HRESULT;

fn on_factory_created(fac: *mut c_void) {
    if m0_mod_menu::injector::is_launcher_process() {
        return;
    }
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let probed = probe_primary_gpu_from_factory(fac);
        check_phase_b_injection(probed);
        hook_factory_vtable(fac);
    }));
}

thread_local! {
    static IN_CREATE_FACTORY: Cell<bool> = const { Cell::new(false) };
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn CreateDXGIFactory(
    riid: *const GUID,
    pp_factory: *mut *mut c_void,
) -> HRESULT {
    init_real_dxgi_exports();
    let reentered = IN_CREATE_FACTORY.with(|c| c.replace(true));
    let ptr = if reentered {
        SYS_CREATE_FACTORY.load(Ordering::Acquire)
    } else {
        FN_CREATE_FACTORY.load(Ordering::Acquire)
    };
    if ptr == 0 {
        IN_CREATE_FACTORY.with(|c| c.set(reentered));
        return HRESULT(-2147467259i32);
    }
    let f: CreateDxgiFactoryFn = unsafe { std::mem::transmute(ptr) };
    let hr = unsafe { f(riid, pp_factory) };
    IN_CREATE_FACTORY.with(|c| c.set(reentered));
    if !reentered && hr.is_ok() && !pp_factory.is_null() {
        let fac = unsafe { *pp_factory };
        if !fac.is_null() {
            on_factory_created(fac);
        }
    }
    hr
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn CreateDXGIFactory1(
    riid: *const GUID,
    pp_factory: *mut *mut c_void,
) -> HRESULT {
    init_real_dxgi_exports();
    let reentered = IN_CREATE_FACTORY.with(|c| c.replace(true));
    let ptr = if reentered {
        SYS_CREATE_FACTORY1.load(Ordering::Acquire)
    } else {
        FN_CREATE_FACTORY1.load(Ordering::Acquire)
    };
    if ptr == 0 {
        IN_CREATE_FACTORY.with(|c| c.set(reentered));
        return HRESULT(-2147467259i32);
    }
    let f: CreateDxgiFactoryFn = unsafe { std::mem::transmute(ptr) };
    let hr = unsafe { f(riid, pp_factory) };
    IN_CREATE_FACTORY.with(|c| c.set(reentered));
    if !reentered && hr.is_ok() && !pp_factory.is_null() {
        let fac = unsafe { *pp_factory };
        if !fac.is_null() {
            on_factory_created(fac);
        }
    }
    hr
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn CreateDXGIFactory2(
    flags: u32,
    riid: *const GUID,
    pp_factory: *mut *mut c_void,
) -> HRESULT {
    init_real_dxgi_exports();
    let reentered = IN_CREATE_FACTORY.with(|c| c.replace(true));
    let ptr = if reentered {
        SYS_CREATE_FACTORY2.load(Ordering::Acquire)
    } else {
        FN_CREATE_FACTORY2.load(Ordering::Acquire)
    };
    if ptr == 0 {
        IN_CREATE_FACTORY.with(|c| c.set(reentered));
        return HRESULT(-2147467259i32);
    }
    let f: CreateDxgiFactory2Fn = unsafe { std::mem::transmute(ptr) };
    let hr = unsafe { f(flags, riid, pp_factory) };
    IN_CREATE_FACTORY.with(|c| c.set(reentered));
    if !reentered && hr.is_ok() && !pp_factory.is_null() {
        let fac = unsafe { *pp_factory };
        if !fac.is_null() {
            on_factory_created(fac);
        }
    }
    hr
}

// ---------------------------------------------------------------------------
// COM Vtable Hooking
// ---------------------------------------------------------------------------

type CreateSwapChainFn = unsafe extern "system" fn(
    *mut c_void,
    *mut c_void,
    *mut DXGI_SWAP_CHAIN_DESC,
    *mut *mut c_void,
) -> HRESULT;
type CreateSwapChainForHwndFn = unsafe extern "system" fn(
    *mut c_void,
    *mut c_void,
    HWND,
    *const DXGI_SWAP_CHAIN_DESC1,
    *const c_void,
    *mut c_void,
    *mut *mut c_void,
) -> HRESULT;
type CreateSwapChainForCoreWindowFn = unsafe extern "system" fn(
    *mut c_void,
    *mut c_void,
    *mut c_void,
    *const DXGI_SWAP_CHAIN_DESC1,
    *mut c_void,
    *mut *mut c_void,
) -> HRESULT;
type CreateSwapChainForCompositionFn = unsafe extern "system" fn(
    *mut c_void,
    *mut c_void,
    *const DXGI_SWAP_CHAIN_DESC1,
    *mut c_void,
    *mut *mut c_void,
) -> HRESULT;
type PresentFn = unsafe extern "system" fn(*mut c_void, u32, u32) -> HRESULT;
type Present1Fn =
    unsafe extern "system" fn(*mut c_void, u32, u32, *const DXGI_PRESENT_PARAMETERS) -> HRESULT;
type ResizeBuffersFn =
    unsafe extern "system" fn(*mut c_void, u32, u32, u32, DXGI_FORMAT, u32) -> HRESULT;
type ResizeBuffers1Fn = unsafe extern "system" fn(
    *mut c_void,
    u32,
    u32,
    u32,
    DXGI_FORMAT,
    u32,
    *const u32,
    *const *mut c_void,
) -> HRESULT;

#[derive(Default)]
struct VtableHooks {
    factory_create_sc: HashMap<usize, usize>,
    factory_create_sc_hwnd: HashMap<usize, usize>,
    factory_create_sc_core: HashMap<usize, usize>,
    factory_create_sc_comp: HashMap<usize, usize>,
    sc_present: HashMap<usize, usize>,
    sc_present1: HashMap<usize, usize>,
    sc_resize: HashMap<usize, usize>,
    sc_resize1: HashMap<usize, usize>,
    cmd_exec: HashMap<usize, usize>,
}

static VTABLE_HOOKS: OnceLock<Mutex<VtableHooks>> = OnceLock::new();
static FAST_PRESENT_VT: AtomicUsize = AtomicUsize::new(0);
static FAST_PRESENT_FN: AtomicUsize = AtomicUsize::new(0);
static FAST_PRESENT1_VT: AtomicUsize = AtomicUsize::new(0);
static FAST_PRESENT1_FN: AtomicUsize = AtomicUsize::new(0);
static FAST_EXEC_VT: AtomicUsize = AtomicUsize::new(0);
static FAST_EXEC_FN: AtomicUsize = AtomicUsize::new(0);

struct SendQueue(ID3D12CommandQueue);
unsafe impl Send for SendQueue {}

static CAPTURED_QUEUES: OnceLock<Mutex<HashMap<usize, SendQueue>>> = OnceLock::new();

fn captured_queues() -> &'static Mutex<HashMap<usize, SendQueue>> {
    CAPTURED_QUEUES.get_or_init(|| Mutex::new(HashMap::new()))
}

type ExecuteCommandListsFn = unsafe extern "system" fn(*mut c_void, u32, *const *mut c_void);
type D3D12CreateDeviceFn =
    unsafe extern "system" fn(*mut c_void, D3D_FEATURE_LEVEL, *const GUID, *mut *mut c_void) -> HRESULT;

fn capture_live_direct_queue(queue_raw: *mut c_void) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let Some(queue) = unwrap_queue(queue_raw) else {
            return;
        };
        if unsafe { queue.GetDesc().Type } != D3D12_COMMAND_LIST_TYPE_DIRECT {
            return;
        }
        let mut dev_opt: Option<ID3D12Device> = None;
        if unsafe { queue.GetDevice(&mut dev_opt) }.is_err() {
            return;
        }
        let Some(raw_dev) = dev_opt else {
            return;
        };
        let Ok(dev_unk) = raw_dev.cast::<IUnknown>() else {
            return;
        };
        let dev_id = canonical_native_id(&dev_unk);
        if let Ok(mut map) = captured_queues().lock() {
            if map.len() < 16 {
                map.insert(dev_id, SendQueue(queue));
            }
        }
    }));
}

unsafe extern "system" fn hooked_execute_command_lists(
    this: *mut c_void,
    num_command_lists: u32,
    pp_command_lists: *const *mut c_void,
) {
    let vt_key = unsafe { *(this as *const usize) };
    let orig_ptr = if FAST_EXEC_VT.load(Ordering::Acquire) == vt_key {
        FAST_EXEC_FN.load(Ordering::Relaxed)
    } else {
        vtable_hooks()
            .lock()
            .ok()
            .and_then(|h| {
                h.cmd_exec
                    .get(&vt_key)
                    .or_else(|| h.cmd_exec.values().next())
                    .copied()
            })
            .unwrap_or(0)
    };
    if STANDALONE_HOOKS_ARMED.load(Ordering::Acquire)
        && NEED_QUEUE_CAPTURE.load(Ordering::Acquire)
        && !IN_PRESENT.with(|c| c.get())
        && !this.is_null()
    {
        capture_live_direct_queue(this);
    }
    if orig_ptr != 0 {
        let orig: ExecuteCommandListsFn = unsafe { std::mem::transmute(orig_ptr) };
        unsafe { orig(this, num_command_lists, pp_command_lists) };
    }
}

fn try_lazy_attach_standalone_swapchain(sc_raw: *mut c_void) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        if sc_raw.is_null() {
            return;
        }
        // Fast check: already registered?
        if let Ok(mut reg) = swapchains().lock()
            && reg.resolve_key(sc_raw).is_some()
        {
            STANDALONE_SWAPCHAIN_ATTACHED.store(true, Ordering::Release);
            NEED_QUEUE_CAPTURE.store(false, Ordering::Release);
            return;
        }
        let Some(sc_unk) = (unsafe { IUnknown::from_raw_borrowed(&sc_raw) }) else {
            return;
        };
        let Ok(sc3) = sc_unk.cast::<IDXGISwapChain3>() else {
            return;
        };
        let Ok(sc_dev) = (unsafe { sc3.GetDevice::<ID3D12Device>() }) else {
            return;
        };
        let Ok(sc_dev_unk) = sc_dev.cast::<IUnknown>() else {
            return;
        };
        let dev_id = canonical_native_id(&sc_dev_unk);

        let matched_queue: Option<ID3D12CommandQueue> = captured_queues().lock().ok().and_then(|map| {
            map.get(&dev_id)
                .map(|q| q.0.clone())
                .or_else(|| (map.len() == 1).then(|| map.values().next().map(|q| q.0.clone())).flatten())
        });

        let Some(queue) = matched_queue else {
            NEED_QUEUE_CAPTURE.store(true, Ordering::Release);
            return;
        };

        let hwnd = sc_unk
            .cast::<IDXGISwapChain1>()
            .ok()
            .and_then(|s1| unsafe { s1.GetHwnd().ok() })
            .map_or(std::ptr::null_mut(), |h| h.0 as HWND);
        // Never attach Standalone overlay to hidden/tiny dummy or OptiScaler helper swapchains!
        if hwnd.is_null() || unsafe { IsWindowVisible(hwnd) == 0 } {
            return;
        }
        if let Ok(back0) = unsafe { sc3.GetBuffer::<ID3D12Resource>(0) } {
            let bdesc = unsafe { back0.GetDesc() };
            if bdesc.Width < 320 || bdesc.Height < 240 {
                return;
            }
        }

        try_register_dx12_swapchain_inner(sc_raw, queue.as_raw(), hwnd);

        let registered = swapchains()
            .lock()
            .ok()
            .is_some_and(|mut reg| reg.resolve_key(sc_raw).is_some());
        if registered {
            STANDALONE_SWAPCHAIN_ATTACHED.store(true, Ordering::Release);
            NEED_QUEUE_CAPTURE.store(false, Ordering::Release);
            if let Ok(mut map) = captured_queues().lock() {
                map.clear();
            }
            m0_mod_menu::push_standalone_attached_toast();
            proxy_log(&format!(
                "[M0 Standalone] Live DX12 swapchain attached in {} (hwnd=0x{:X}) — [F4] Mod Menu active!",
                current_exe_name(),
                hwnd as usize
            ));
        }
    }));
}

fn hook_dummy_dx12_vtables(
    dxgi_h: *mut c_void,
    d3d12_h: *mut c_void,
    prefer_warp_adapter: bool,
    hook_factory: bool,
) -> bool {
    if dxgi_h.is_null() || d3d12_h.is_null() {
        return false;
    }
    let Some(create_fac_proc) = (unsafe { GetProcAddress(dxgi_h, b"CreateDXGIFactory1\0".as_ptr()) }) else {
        return false;
    };
    let Some(d3d12_create_proc) = (unsafe { GetProcAddress(d3d12_h, b"D3D12CreateDevice\0".as_ptr()) }) else {
        return false;
    };
    let create_fac: CreateDxgiFactoryFn = unsafe { std::mem::transmute(create_fac_proc) };
    let d3d12_create: D3D12CreateDeviceFn = unsafe { std::mem::transmute(d3d12_create_proc) };

    let mut fac_raw: *mut c_void = std::ptr::null_mut();
    let hr_fac = unsafe { create_fac(&IDXGIFactory4::IID, &mut fac_raw) };
    if hr_fac.is_err() || fac_raw.is_null() {
        return false;
    }
    let fac4 = unsafe { IDXGIFactory4::from_raw(fac_raw) };

    // When OptiScaler / ReShade / third-party DXGI proxy is active, probe D3D12/DXGI vtables on
    // Windows' WARP software adapter first! OptiScaler explicitly skips software adapters so our
    // 2x2 dummy swapchain NEVER overwrites OptiScaler's live hardware GPU device or FrameGen state
    // (fixes `exit -1073741819` / `0xC0000005` UAF), while exposing the exact same System32 COM
    // vtables (`CDXGISwapChain` & `CCommandQueue`)!
    let warp_adapter: Option<IDXGIAdapter> = if prefer_warp_adapter {
        unsafe { fac4.EnumWarpAdapter::<IDXGIAdapter>().ok() }
    } else {
        None
    };
    let mut dev_raw: *mut c_void = std::ptr::null_mut();
    let mut hr_dev = if let Some(ref warp) = warp_adapter {
        unsafe {
            d3d12_create(
                warp.as_raw(),
                D3D_FEATURE_LEVEL_11_0,
                &ID3D12Device::IID,
                &mut dev_raw,
            )
        }
    } else {
        HRESULT(-1)
    };
    if hr_dev.is_err() || dev_raw.is_null() {
        dev_raw = std::ptr::null_mut();
        hr_dev = unsafe {
            d3d12_create(
                std::ptr::null_mut(),
                D3D_FEATURE_LEVEL_11_0,
                &ID3D12Device::IID,
                &mut dev_raw,
            )
        };
    }
    if hr_dev.is_err() || dev_raw.is_null() {
        dev_raw = std::ptr::null_mut();
        hr_dev = unsafe {
            d3d12_create(std::ptr::null_mut(), D3D_FEATURE_LEVEL_12_0, &ID3D12Device::IID, &mut dev_raw)
        };
    }
    drop(warp_adapter);
    if hr_dev.is_err() || dev_raw.is_null() {
        return false;
    }
    let device = unsafe { ID3D12Device::from_raw(dev_raw) };

    let q_desc = D3D12_COMMAND_QUEUE_DESC {
        Type: D3D12_COMMAND_LIST_TYPE_DIRECT,
        Priority: 0,
        Flags: D3D12_COMMAND_QUEUE_FLAG_NONE,
        NodeMask: 0,
    };
    let Ok(queue) = (unsafe { device.CreateCommandQueue::<ID3D12CommandQueue>(&q_desc) }) else {
        return false;
    };

    let class_w: [u16; 7] = [b'S' as u16, b'T' as u16, b'A' as u16, b'T' as u16, b'I' as u16, b'C' as u16, 0];
    let title_w: [u16; 3] = [b'M' as u16, b'0' as u16, 0];
    let dummy_hwnd = unsafe {
        CreateWindowExW(
            WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
            class_w.as_ptr(),
            title_w.as_ptr(),
            WS_POPUP,
            0,
            0,
            2,
            2,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null(),
        )
    };
    if dummy_hwnd.is_null() {
        return false;
    }

    let sc_desc = DXGI_SWAP_CHAIN_DESC1 {
        Width: 2,
        Height: 2,
        Format: DXGI_FORMAT_R8G8B8A8_UNORM,
        Stereo: false.into(),
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
        BufferCount: 2,
        Scaling: DXGI_SCALING_STRETCH,
        SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
        AlphaMode: DXGI_ALPHA_MODE_UNSPECIFIED,
        Flags: 0,
    };
    let sc1_res = unsafe {
        fac4.CreateSwapChainForHwnd(
            &queue,
            windows::Win32::Foundation::HWND(dummy_hwnd),
            &sc_desc,
            None,
            None,
        )
    };
    let Ok(sc1) = sc1_res else {
        unsafe {
            let _ = DestroyWindow(dummy_hwnd);
        }
        return false;
    };
    let sc3_opt = sc1.cast::<IDXGISwapChain3>().ok();

    let mut hooked_any = false;
    if let Ok(mut hooks) = vtable_hooks().lock() {
        let q_vt = unsafe { *(queue.as_raw() as *const *mut usize) };
        if !q_vt.is_null() {
            let q_key = q_vt as usize;
            if !hooks.cmd_exec.contains_key(&q_key)
                && let Some(orig) = unsafe {
                    patch_vtable_slot(q_vt, 10, hooked_execute_command_lists as *const () as usize)
                }
            {
                hooks.cmd_exec.insert(q_key, orig);
                if FAST_EXEC_VT.load(Ordering::Relaxed) == 0 {
                    FAST_EXEC_FN.store(orig, Ordering::Relaxed);
                    FAST_EXEC_VT.store(q_key, Ordering::Release);
                }
            }
        }

        let mut hook_sc = |vt: *mut usize, has_p1: bool, has_r1: bool| {
            if vt.is_null() {
                return;
            }
            let vt_key = vt as usize;
            if !hooks.sc_present.contains_key(&vt_key)
                && let Some(orig) =
                    unsafe { patch_vtable_slot(vt, 8, hooked_present as *const () as usize) }
            {
                hooks.sc_present.insert(vt_key, orig);
                if FAST_PRESENT_VT.load(Ordering::Relaxed) == 0 {
                    FAST_PRESENT_FN.store(orig, Ordering::Relaxed);
                    FAST_PRESENT_VT.store(vt_key, Ordering::Release);
                }
                hooked_any = true;
            }
            if !hooks.sc_resize.contains_key(&vt_key)
                && let Some(orig) =
                    unsafe { patch_vtable_slot(vt, 13, hooked_resize_buffers as *const () as usize) }
            {
                hooks.sc_resize.insert(vt_key, orig);
            }
            if has_p1
                && !hooks.sc_present1.contains_key(&vt_key)
                && let Some(orig) =
                    unsafe { patch_vtable_slot(vt, 22, hooked_present1 as *const () as usize) }
            {
                hooks.sc_present1.insert(vt_key, orig);
                if FAST_PRESENT1_VT.load(Ordering::Relaxed) == 0 {
                    FAST_PRESENT1_FN.store(orig, Ordering::Relaxed);
                    FAST_PRESENT1_VT.store(vt_key, Ordering::Release);
                }
                hooked_any = true;
            }
            if has_r1
                && !hooks.sc_resize1.contains_key(&vt_key)
                && let Some(orig) = unsafe {
                    patch_vtable_slot(vt, 39, hooked_resize_buffers1 as *const () as usize)
                }
            {
                hooks.sc_resize1.insert(vt_key, orig);
            }
        };

        hook_sc(unsafe { *(sc1.as_raw() as *const *mut usize) }, true, false);
        if let Some(ref sc3) = sc3_opt {
            hook_sc(unsafe { *(sc3.as_raw() as *const *mut usize) }, true, true);
        }
    }

    // Also hook factory CreateSwapChain* vtable AFTER dummy creation unless a third-party DXGI
    // proxy (OptiScaler / ReShade) is active (with OptiScaler, lazy-attach in Present/Present1
    // avoids touching OptiScaler's CreateSwapChain setup entirely!).
    if hook_factory {
        hook_factory_vtable(fac4.as_raw());
    }

    drop(sc3_opt);
    drop(sc1);
    drop(queue);
    drop(device);
    drop(fac4);
    unsafe {
        let _ = DestroyWindow(dummy_hwnd);
    }
    hooked_any
}

unsafe extern "system" fn standalone_attach_thread(_param: *mut c_void) -> u32 {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        pin_self_module();
        let hmod = DLL_HMODULE.load(Ordering::Relaxed);
        if hmod != 0 {
            let mut buf = [0u16; 1024];
            let len = unsafe {
                GetModuleFileNameW(hmod as *mut c_void, buf.as_mut_ptr(), buf.len() as u32) as usize
            };
            if len > 0 && len < buf.len() {
                let path = PathBuf::from(String::from_utf16_lossy(&buf[..len]));
                if let Some(parent) = path.parent() {
                    let _ = DLL_DIR.set(parent.to_path_buf());
                }
            }
        }
        install_crash_diagnostics();

        // Guard: if M0's own dxgi.dll proxy is ALREADY loaded in this process, do not double-hook!
        let dxgi_name_w: Vec<u16> = "dxgi.dll\0".encode_utf16().collect();
        let d3d12_name_w: Vec<u16> = "d3d12.dll\0".encode_utf16().collect();
        let loaded_dxgi = unsafe { GetModuleHandleW(dxgi_name_w.as_ptr()) };
        if !loaded_dxgi.is_null()
            && (loaded_dxgi as usize) != hmod
            && unsafe {
                GetProcAddress(loaded_dxgi, b"M0ModMenuProxyMarker\0".as_ptr()).is_some()
            }
        {
            proxy_log(
                "[M0 Standalone] M0 dxgi.dll proxy is already active in this process — skipping duplicate standalone attach.",
            );
            return;
        }

        // Resolve System32\dxgi.dll and System32\d3d12.dll explicitly so Standalone mode ALWAYS
        // probes Windows' real COM vtables directly — NEVER routing dummy swapchain creation
        // through OptiScaler / ReShade / SpecialK's third-party `dxgi.dll`!
        let mut sys = [0u16; 512];
        let n = unsafe { GetSystemDirectoryW(sys.as_mut_ptr(), sys.len() as u32) as usize };
        let mut sys_dxgi_h: *mut c_void = std::ptr::null_mut();
        let mut sys_d3d12_h: *mut c_void = std::ptr::null_mut();
        if n > 0 && n < sys.len() - 16 {
            let mut sys_dxgi_w: Vec<u16> = sys[..n].to_vec();
            for ch in "\\dxgi.dll\0".encode_utf16() {
                sys_dxgi_w.push(ch);
            }
            sys_dxgi_h = unsafe { LoadLibraryW(sys_dxgi_w.as_ptr()) };
            if !sys_dxgi_h.is_null() {
                let f1 = unsafe {
                    GetProcAddress(sys_dxgi_h, b"CreateDXGIFactory1\0".as_ptr())
                        .map_or(0, |f| f as usize)
                };
                SYS_CREATE_FACTORY1.store(f1, Ordering::Release);
            }
            let mut sys_d3d12_w: Vec<u16> = sys[..n].to_vec();
            for ch in "\\d3d12.dll\0".encode_utf16() {
                sys_d3d12_w.push(ch);
            }
            sys_d3d12_h = unsafe { LoadLibraryW(sys_d3d12_w.as_ptr()) };
        }

        m0_mod_menu::on_standalone_init(DLL_DIR.get().cloned());
        proxy_log(&format!(
            "[M0 Standalone] Loaded v{} into exe={} (pid={}) — waiting for DX12...",
            env!("CARGO_PKG_VERSION"),
            current_exe_name(),
            std::process::id(),
        ));

        // Wait up to 60s for the host port (Larp, Darner, Clancy, Victory, etc.) to load DX12.
        let mut dxgi_h: *mut c_void = std::ptr::null_mut();
        let mut d3d12_h: *mut c_void = std::ptr::null_mut();
        for _ in 0..600 {
            dxgi_h = unsafe { GetModuleHandleW(dxgi_name_w.as_ptr()) };
            d3d12_h = unsafe { GetModuleHandleW(d3d12_name_w.as_ptr()) };
            if !dxgi_h.is_null() && !d3d12_h.is_null() {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        if dxgi_h.is_null() || d3d12_h.is_null() {
            proxy_log("[M0 Standalone] Timed out waiting for dxgi.dll / d3d12.dll (trainer engine still active).");
            return;
        }

        let third_party_dxgi = !sys_dxgi_h.is_null() && dxgi_h != sys_dxgi_h;
        let optiscaler_active = is_optiscaler_loaded_in_process() || third_party_dxgi;
        if optiscaler_active {
            // Give OptiScaler / ReShade a brief settle window during early boot (`Larp\mods\`)
            // so its Detour hooks finish installing before our WARP-only vtable probe runs.
            std::thread::sleep(Duration::from_millis(1200));
        }

        let probe_dxgi = if !sys_dxgi_h.is_null() { sys_dxgi_h } else { dxgi_h };
        let probe_d3d12 = if !sys_d3d12_h.is_null() { sys_d3d12_h } else { d3d12_h };
        let ok = hook_dummy_dx12_vtables(probe_dxgi, probe_d3d12, optiscaler_active, !optiscaler_active);
        install_input_iat_hooks();
        NEED_QUEUE_CAPTURE.store(true, Ordering::Release);
        STANDALONE_HOOKS_ARMED.store(true, Ordering::Release);
        proxy_log(&format!(
            "[M0 Standalone] Universal DX12 live hooks armed (hooked={ok}, optiscaler_safe={optiscaler_active}) — awaiting next Present frame."
        ));
    }));
    0
}

fn vtable_hooks() -> &'static Mutex<VtableHooks> {
    VTABLE_HOOKS.get_or_init(|| Mutex::new(VtableHooks::default()))
}

unsafe fn patch_vtable_slot(vtable: *mut usize, slot: usize, hook_fn: usize) -> Option<usize> {
    let slot_ptr = unsafe { vtable.add(slot) };
    let orig = unsafe { *slot_ptr };
    if orig == hook_fn || orig == 0 {
        return None;
    }
    let mut old_prot = 0u32;
    let ok = unsafe {
        VirtualProtect(
            slot_ptr.cast(),
            std::mem::size_of::<usize>(),
            PAGE_READWRITE,
            &mut old_prot,
        ) != 0
    };
    if !ok {
        return None;
    }
    unsafe {
        std::ptr::write_volatile(slot_ptr, hook_fn);
        let mut tmp = 0u32;
        let _ = VirtualProtect(
            slot_ptr.cast(),
            std::mem::size_of::<usize>(),
            old_prot,
            &mut tmp,
        );
    }
    Some(orig)
}

fn hook_factory_vtable(factory_raw: *mut c_void) {
    pin_self_module();
    let Ok(mut hooks) = vtable_hooks().lock() else {
        return;
    };
    let vtable = unsafe { *(factory_raw as *const *mut usize) };
    if vtable.is_null() {
        return;
    }
    let mut patch = |vt: *mut usize, is_fac2: bool| {
        if vt.is_null() {
            return;
        }
        let key = vt as usize;
        if !hooks.factory_create_sc.contains_key(&key)
            && let Some(orig) =
                unsafe { patch_vtable_slot(vt, 10, hooked_create_swapchain as *const () as usize) }
        {
            hooks.factory_create_sc.insert(key, orig);
        }
        if !is_fac2 {
            return;
        }
        if !hooks.factory_create_sc_hwnd.contains_key(&key)
            && let Some(orig) = unsafe {
                patch_vtable_slot(
                    vt,
                    15,
                    hooked_create_swapchain_for_hwnd as *const () as usize,
                )
            }
        {
            hooks.factory_create_sc_hwnd.insert(key, orig);
        }
        if !hooks.factory_create_sc_core.contains_key(&key)
            && let Some(orig) = unsafe {
                patch_vtable_slot(
                    vt,
                    16,
                    hooked_create_swapchain_for_core_window as *const () as usize,
                )
            }
        {
            hooks.factory_create_sc_core.insert(key, orig);
        }
        if !hooks.factory_create_sc_comp.contains_key(&key)
            && let Some(orig) = unsafe {
                patch_vtable_slot(
                    vt,
                    24,
                    hooked_create_swapchain_for_composition as *const () as usize,
                )
            }
        {
            hooks.factory_create_sc_comp.insert(key, orig);
        }
    };

    patch(vtable, false);
    if let Some(unk) = unsafe { IUnknown::from_raw_borrowed(&factory_raw) } {
        if let Ok(f) = unk.cast::<IDXGIFactory2>() {
            patch(unsafe { *(f.as_raw() as *const *mut usize) }, true);
        }
        if let Ok(f) = unk.cast::<IDXGIFactory4>() {
            patch(unsafe { *(f.as_raw() as *const *mut usize) }, true);
        }
        if let Ok(f) = unk.cast::<IDXGIFactory5>() {
            patch(unsafe { *(f.as_raw() as *const *mut usize) }, true);
        }
        if let Ok(f) = unk.cast::<IDXGIFactory6>() {
            patch(unsafe { *(f.as_raw() as *const *mut usize) }, true);
        }
        if let Ok(f) = unk.cast::<IDXGIFactory7>() {
            patch(unsafe { *(f.as_raw() as *const *mut usize) }, true);
        }
    }
}

thread_local! {
    static IN_CREATE_SC: Cell<bool> = const { Cell::new(false) };
    static IN_PRESENT: Cell<bool> = const { Cell::new(false) };
}

static NEXT_DEADLINE_QPC_NS: AtomicU64 = AtomicU64::new(0);
static LAST_CAP_TARGET_NS: AtomicU64 = AtomicU64::new(0);
static QPC_FREQ_ONCE: AtomicU64 = AtomicU64::new(0);

const CREATE_WAITABLE_TIMER_MANUAL_RESET: u32 = 0x0000_0001;
const CREATE_WAITABLE_TIMER_HIGH_RESOLUTION: u32 = 0x0000_0002;
const TIMER_ALL_ACCESS: u32 = 0x001F_0003;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn QueryPerformanceCounter(lp_performance_count: *mut i64) -> i32;
    fn QueryPerformanceFrequency(lp_frequency: *mut i64) -> i32;
    fn CreateWaitableTimerExW(
        lp_timer_attributes: *const c_void,
        lp_timer_name: *const u16,
        dw_flags: u32,
        dw_desired_access: u32,
    ) -> *mut c_void;
    fn SetWaitableTimer(
        h_timer: *mut c_void,
        lp_due_time: *const i64,
        l_period: i32,
        pfn_completion_routine: *const c_void,
        lp_arg_to_completion_routine: *const c_void,
        f_resume: i32,
    ) -> i32;
}

#[inline]
fn qpc_now_ns() -> u64 {
    let mut freq = QPC_FREQ_ONCE.load(Ordering::Relaxed);
    if freq == 0 {
        let mut f = 0i64;
        if unsafe { QueryPerformanceFrequency(&mut f) } != 0 && f > 0 {
            freq = f as u64;
            QPC_FREQ_ONCE.store(freq, Ordering::Relaxed);
        } else {
            return 0;
        }
    }
    let mut cnt = 0i64;
    if unsafe { QueryPerformanceCounter(&mut cnt) } == 0 || cnt <= 0 {
        return 0;
    }
    (((cnt as u128) * 1_000_000_000u128) / (freq as u128)) as u64
}

struct PaceTimerGuard(*mut c_void);
impl PaceTimerGuard {
    fn new() -> Self {
        unsafe {
            let h = CreateWaitableTimerExW(
                std::ptr::null(),
                std::ptr::null(),
                CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
                TIMER_ALL_ACCESS,
            );
            if !h.is_null() {
                return Self(h);
            }
            Self(CreateWaitableTimerExW(
                std::ptr::null(),
                std::ptr::null(),
                CREATE_WAITABLE_TIMER_MANUAL_RESET,
                TIMER_ALL_ACCESS,
            ))
        }
    }
}
impl Drop for PaceTimerGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                let _ = CloseHandle(self.0);
            }
            self.0 = std::ptr::null_mut();
        }
    }
}

thread_local! {
    static PACE_TIMER: PaceTimerGuard = PaceTimerGuard::new();
}

unsafe extern "system" fn hooked_create_swapchain(
    this: *mut c_void,
    p_device: *mut c_void,
    p_desc: *mut DXGI_SWAP_CHAIN_DESC,
    pp_swapchain: *mut *mut c_void,
) -> HRESULT {
    let vt_key = unsafe { *(this as *const usize) };
    let orig_ptr = vtable_hooks()
        .lock()
        .ok()
        .and_then(|h| {
            h.factory_create_sc
                .get(&vt_key)
                .or_else(|| h.factory_create_sc.values().next())
                .copied()
        })
        .unwrap_or(0);
    if orig_ptr == 0 {
        return HRESULT(-2147467259i32);
    }
    let orig: CreateSwapChainFn = unsafe { std::mem::transmute(orig_ptr) };
    let was_in = IN_CREATE_SC.with(|c| c.replace(true));
    let hr = unsafe { orig(this, p_device, p_desc, pp_swapchain) };
    IN_CREATE_SC.with(|c| c.set(was_in));

    if !was_in && hr.is_ok() && !pp_swapchain.is_null() {
        let sc = unsafe { *pp_swapchain };
        let hwnd = if !p_desc.is_null() {
            unsafe { (*p_desc).OutputWindow.0 as HWND }
        } else {
            std::ptr::null_mut()
        };
        if !sc.is_null() && !p_device.is_null() {
            try_register_dx12_swapchain(sc, p_device, hwnd);
        }
    }
    hr
}

unsafe extern "system" fn hooked_create_swapchain_for_hwnd(
    this: *mut c_void,
    p_device: *mut c_void,
    hwnd: HWND,
    p_desc: *const DXGI_SWAP_CHAIN_DESC1,
    p_fs_desc: *const c_void,
    p_restrict: *mut c_void,
    pp_swapchain: *mut *mut c_void,
) -> HRESULT {
    let vt_key = unsafe { *(this as *const usize) };
    let orig_ptr = vtable_hooks()
        .lock()
        .ok()
        .and_then(|h| {
            h.factory_create_sc_hwnd
                .get(&vt_key)
                .or_else(|| h.factory_create_sc_hwnd.values().next())
                .copied()
        })
        .unwrap_or(0);
    if orig_ptr == 0 {
        return HRESULT(-2147467259i32);
    }
    let orig: CreateSwapChainForHwndFn = unsafe { std::mem::transmute(orig_ptr) };
    let desc_viable = p_desc.is_null() || {
        let d = unsafe { &*p_desc };
        (d.Width == 0 || d.Width >= 320) && (d.Height == 0 || d.Height >= 240)
    };
    if !hwnd.is_null() && desc_viable {
        let _ = catch_unwind(AssertUnwindSafe(|| paint_hwnd_black_background(hwnd)));
    }
    let was_in = IN_CREATE_SC.with(|c| c.replace(true));
    let hr = unsafe { orig(this, p_device, hwnd, p_desc, p_fs_desc, p_restrict, pp_swapchain) };
    IN_CREATE_SC.with(|c| c.set(was_in));

    if !was_in && hr.is_ok() && !pp_swapchain.is_null() {
        let sc = unsafe { *pp_swapchain };
        if !sc.is_null() && !p_device.is_null() {
            try_register_dx12_swapchain(sc, p_device, hwnd);
        }
    }
    hr
}

unsafe extern "system" fn hooked_create_swapchain_for_core_window(
    this: *mut c_void,
    p_device: *mut c_void,
    p_window: *mut c_void,
    p_desc: *const DXGI_SWAP_CHAIN_DESC1,
    p_restrict: *mut c_void,
    pp_swapchain: *mut *mut c_void,
) -> HRESULT {
    let vt_key = unsafe { *(this as *const usize) };
    let orig_ptr = vtable_hooks()
        .lock()
        .ok()
        .and_then(|h| {
            h.factory_create_sc_core
                .get(&vt_key)
                .or_else(|| h.factory_create_sc_core.values().next())
                .copied()
        })
        .unwrap_or(0);
    if orig_ptr == 0 {
        return HRESULT(-2147467259i32);
    }
    let orig: CreateSwapChainForCoreWindowFn = unsafe { std::mem::transmute(orig_ptr) };
    let was_in = IN_CREATE_SC.with(|c| c.replace(true));
    let hr = unsafe { orig(this, p_device, p_window, p_desc, p_restrict, pp_swapchain) };
    IN_CREATE_SC.with(|c| c.set(was_in));

    if !was_in && hr.is_ok() && !pp_swapchain.is_null() {
        let sc = unsafe { *pp_swapchain };
        if !sc.is_null() && !p_device.is_null() {
            try_register_dx12_swapchain(sc, p_device, std::ptr::null_mut());
        }
    }
    hr
}

unsafe extern "system" fn hooked_create_swapchain_for_composition(
    this: *mut c_void,
    p_device: *mut c_void,
    p_desc: *const DXGI_SWAP_CHAIN_DESC1,
    p_restrict: *mut c_void,
    pp_swapchain: *mut *mut c_void,
) -> HRESULT {
    let vt_key = unsafe { *(this as *const usize) };
    let orig_ptr = vtable_hooks()
        .lock()
        .ok()
        .and_then(|h| {
            h.factory_create_sc_comp
                .get(&vt_key)
                .or_else(|| h.factory_create_sc_comp.values().next())
                .copied()
        })
        .unwrap_or(0);
    if orig_ptr == 0 {
        return HRESULT(-2147467259i32);
    }
    let orig: CreateSwapChainForCompositionFn = unsafe { std::mem::transmute(orig_ptr) };
    let was_in = IN_CREATE_SC.with(|c| c.replace(true));
    let hr = unsafe { orig(this, p_device, p_desc, p_restrict, pp_swapchain) };
    IN_CREATE_SC.with(|c| c.set(was_in));

    if !was_in && hr.is_ok() && !pp_swapchain.is_null() {
        let sc = unsafe { *pp_swapchain };
        if !sc.is_null() && !p_device.is_null() {
            try_register_dx12_swapchain(sc, p_device, std::ptr::null_mut());
        }
    }
    hr
}

// ---------------------------------------------------------------------------
// RAII-Safe Streamline Unwrapper + Adapter Query + SwapChain Registry
// ---------------------------------------------------------------------------

type SlGetNativeInterfaceFn = unsafe extern "C" fn(*mut c_void, *mut *mut c_void) -> i32;

fn try_unwrap_streamline_owned(proxy_ptr: *mut c_void) -> Option<IUnknown> {
    if proxy_ptr.is_null() {
        return None;
    }
    let h = unsafe { GetModuleHandleA(b"sl.interposer.dll\0".as_ptr()) };
    if h.is_null() {
        return None;
    }
    let proc = unsafe { GetProcAddress(h, b"slGetNativeInterface\0".as_ptr()) }?;
    let f: SlGetNativeInterfaceFn = unsafe {
        std::mem::transmute::<unsafe extern "system" fn() -> isize, SlGetNativeInterfaceFn>(proc)
    };
    let mut native: *mut c_void = std::ptr::null_mut();
    let res = unsafe { f(proxy_ptr, &mut native) };
    if res == 0 && !native.is_null() && native != proxy_ptr {
        // Borrow and QueryInterface(IUnknown) for a balanced COM reference so we never
        // prematurely Release() a non-AddRef'd or already-native Streamline interface!
        if let Some(borrowed) = unsafe { IUnknown::from_raw_borrowed(&native) }
            && let Ok(owned) = borrowed.cast::<IUnknown>()
        {
            return Some(owned);
        }
    }
    None
}

fn canonical_native_id(obj: &IUnknown) -> usize {
    if let Some(unwrapped) = try_unwrap_streamline_owned(obj.as_raw())
        && let Ok(canon) = unwrapped.cast::<IUnknown>()
    {
        return canon.as_raw() as usize;
    }
    obj.cast::<IUnknown>()
        .map_or(obj.as_raw() as usize, |u| u.as_raw() as usize)
}

fn query_adapter3_and_info(
    device: &ID3D12Device,
) -> (Option<IDXGIAdapter3>, Option<m0_mod_menu::config::DxgiGpuInfo>) {
    let luid = unsafe { device.GetAdapterLuid() };
    let ptr = SYS_CREATE_FACTORY1.load(Ordering::Acquire);
    if ptr == 0 {
        return (None, None);
    }
    let create_fac: CreateDxgiFactoryFn = unsafe { std::mem::transmute(ptr) };
    let mut fac_raw: *mut c_void = std::ptr::null_mut();
    let hr = unsafe { create_fac(&IDXGIFactory4::IID, &mut fac_raw) };
    if hr.is_err() || fac_raw.is_null() {
        return (None, None);
    }
    let fac4 = unsafe { IDXGIFactory4::from_raw(fac_raw) };
    let Ok(adapter3) = (unsafe { fac4.EnumAdapterByLuid::<IDXGIAdapter3>(luid) }) else {
        return (None, None);
    };
    let info = match unsafe { adapter3.GetDesc1() } {
        Ok(desc) => {
            let end = desc
                .Description
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(desc.Description.len());
            let name = String::from_utf16_lossy(&desc.Description[..end]);
            let vram_mb = (desc.DedicatedVideoMemory / (1024 * 1024)) as u32;
            Some(m0_mod_menu::config::DxgiGpuInfo {
                name,
                vendor_id: desc.VendorId,
                device_id: desc.DeviceId,
                vram_mb,
            })
        }
        Err(_) => None,
    };
    (Some(adapter3), info)
}

struct SwapChainOverlayCtx {
    hwnd: usize,
    device: ID3D12Device,
    queue: ID3D12CommandQueue,
    adapter3: Option<IDXGIAdapter3>,
    upload: m0_mod_menu::gpu::OverlayUploadState,
    allocs: [ID3D12CommandAllocator; NUM_ALLOCS],
    alloc_fence: [u64; NUM_ALLOCS],
    cmd_list: ID3D12GraphicsCommandList,
    fence: ID3D12Fence,
    fence_val: u64,
    fence_event: HANDLE,
    frame_idx: usize,
    mem_last_time: Instant,
}

unsafe impl Send for SwapChainOverlayCtx {}

impl Drop for SwapChainOverlayCtx {
    fn drop(&mut self) {
        self.wait_idle();
        if !self.fence_event.0.is_null() {
            unsafe {
                let _ = CloseHandle(self.fence_event.0);
            }
        }
    }
}

impl SwapChainOverlayCtx {
    fn wait_for(&self, target: u64) -> bool {
        if target == 0 {
            return true;
        }
        let deadline = Instant::now() + Duration::from_millis(u64::from(FENCE_WAIT_TIMEOUT_MS));
        unsafe {
            loop {
                let completed = self.fence.GetCompletedValue();
                if completed == u64::MAX {
                    return false;
                }
                if completed >= target {
                    return true;
                }
                let rem = deadline.saturating_duration_since(Instant::now());
                if rem.is_zero() {
                    return false;
                }
                let _ = ResetEvent(self.fence_event.0);
                let after_reset = self.fence.GetCompletedValue();
                if after_reset == u64::MAX {
                    return false;
                }
                if after_reset >= target {
                    return true;
                }
                if self
                    .fence
                    .SetEventOnCompletion(target, self.fence_event)
                    .is_err()
                {
                    return false;
                }
                let wait_ms = rem.as_millis().min(u128::from(FENCE_WAIT_TIMEOUT_MS)) as u32;
                let res = WaitForSingleObject(self.fence_event.0, wait_ms.max(1));
                if res != 0 {
                    let final_v = self.fence.GetCompletedValue();
                    return final_v != u64::MAX && final_v >= target;
                }
            }
        }
    }

    fn wait_idle(&self) -> bool {
        self.wait_for(self.fence_val)
    }

    fn recreate_cmd_list(&mut self, slot: usize) {
        if let Ok(cl) = unsafe {
            self.device
                .CreateCommandList::<_, _, ID3D12GraphicsCommandList>(
                    0,
                    D3D12_COMMAND_LIST_TYPE_DIRECT,
                    &self.allocs[slot],
                    None,
                )
        } {
            let _ = unsafe { cl.Close() };
            self.cmd_list = cl;
        }
    }
}

#[derive(Default)]
struct SwapChainRegistry {
    ctxs: HashMap<usize, Arc<Mutex<SwapChainOverlayCtx>>>,
    aliases: HashMap<usize, usize>,
}

impl SwapChainRegistry {
    fn resolve_key(&mut self, sc_raw: *mut c_void) -> Option<usize> {
        let ptr = sc_raw as usize;
        if self.ctxs.contains_key(&ptr) {
            return Some(ptr);
        }
        if let Some(&canon) = self.aliases.get(&ptr)
            && self.ctxs.contains_key(&canon)
        {
            return Some(canon);
        }
        let unk = unsafe { IUnknown::from_raw_borrowed(&sc_raw) }?;
        let canon = unk.cast::<IUnknown>().ok()?.as_raw() as usize;
        if self.ctxs.contains_key(&canon) {
            self.aliases.insert(ptr, canon);
            return Some(canon);
        }
        if self.ctxs.len() == 1
            && let Ok(sc3) = unk.cast::<IDXGISwapChain3>()
            && let Ok(sc_dev) = unsafe { sc3.GetDevice::<ID3D12Device>() }
            && let Ok(sc_dev_unk) = sc_dev.cast::<IUnknown>()
            && let Some((&sole_key, sole_ctx_arc)) = self.ctxs.iter().next()
            && let Ok(sole_ctx) = sole_ctx_arc.lock()
            && let Ok(ctx_dev_unk) = sole_ctx.device.cast::<IUnknown>()
        {
            if canonical_native_id(&sc_dev_unk) == canonical_native_id(&ctx_dev_unk) {
                drop(sole_ctx);
                self.aliases.insert(ptr, sole_key);
                return Some(sole_key);
            }
        }
        None
    }
}

fn resolve_swapchain_ctx(
    sc_raw: *mut c_void,
    allow_lazy_standalone: bool,
) -> Option<Arc<Mutex<SwapChainOverlayCtx>>> {
    let mut lazy_needed = false;
    let found = {
        let Ok(mut reg) = swapchains().lock() else {
            return None;
        };
        if let Some(key) = reg.resolve_key(sc_raw) {
            reg.ctxs.get(&key).cloned()
        } else {
            lazy_needed = allow_lazy_standalone && STANDALONE_HOOKS_ARMED.load(Ordering::Acquire);
            None
        }
    };
    if lazy_needed {
        STANDALONE_SWAPCHAIN_ATTACHED.store(false, Ordering::Release);
        NEED_QUEUE_CAPTURE.store(true, Ordering::Release);
        try_lazy_attach_standalone_swapchain(sc_raw);
    }
    found
}

static SWAPCHAINS: OnceLock<Mutex<SwapChainRegistry>> = OnceLock::new();

fn swapchains() -> &'static Mutex<SwapChainRegistry> {
    SWAPCHAINS.get_or_init(|| Mutex::new(SwapChainRegistry::default()))
}

fn unwrap_queue(device_or_queue: *mut c_void) -> Option<ID3D12CommandQueue> {
    if let Some(owned_nat) = try_unwrap_streamline_owned(device_or_queue) {
        if !SL_UNWRAP_LOGGED.swap(true, Ordering::Relaxed) {
            proxy_log("[M0 Mod Menu] Unwrapped Streamline ID3D12CommandQueue.");
        }
        if let Ok(q) = owned_nat.cast::<ID3D12CommandQueue>() {
            return Some(q);
        }
    }
    let dev_unk = unsafe { IUnknown::from_raw_borrowed(&device_or_queue) }?;
    dev_unk.cast::<ID3D12CommandQueue>().ok()
}

fn try_register_dx12_swapchain(sc_raw: *mut c_void, device_or_queue: *mut c_void, hwnd: HWND) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        try_register_dx12_swapchain_inner(sc_raw, device_or_queue, hwnd);
    }));
}

#[inline]
fn is_viable_game_swapchain_dims(width: u64, height: u32) -> bool {
    width >= 320 && height >= 240
}

fn try_register_dx12_swapchain_inner(sc_raw: *mut c_void, device_or_queue: *mut c_void, hwnd: HWND) {
    let Some(queue) = unwrap_queue(device_or_queue) else {
        if !NON_DX12_LOGGED.swap(true, Ordering::Relaxed) {
            proxy_log("[M0 Mod Menu] Skipped non-DX12 swapchain.");
        }
        return;
    };
    if unsafe { queue.GetDesc().Type } != D3D12_COMMAND_LIST_TYPE_DIRECT {
        return;
    }
    let mut device_opt: Option<ID3D12Device> = None;
    if unsafe { queue.GetDevice(&mut device_opt) }.is_err() {
        return;
    }
    let Some(raw_device) = device_opt else {
        return;
    };
    let device = if let Some(owned_dev) = try_unwrap_streamline_owned(raw_device.as_raw())
        && let Ok(unwrapped_dev) = owned_dev.cast::<ID3D12Device>()
    {
        unwrapped_dev
    } else {
        raw_device
    };

    let Some(sc_unk) = (unsafe { IUnknown::from_raw_borrowed(&sc_raw) }) else {
        return;
    };
    let Ok(swapchain3) = sc_unk.cast::<IDXGISwapChain3>() else {
        return;
    };
    let canon_key = sc_unk
        .cast::<IUnknown>()
        .map_or(sc_raw as usize, |u| u.as_raw() as usize);

    let (adapter3, gpu_info) = query_adapter3_and_info(&device);
    check_phase_b_injection(gpu_info.clone());
    // Never attach overlay or HWND subclass to tiny probe/helper swapchains (e.g. 2x2 dummy
    // swapchains created by mods, interposers, or overlays) — only real game swapchains!
    if let Ok(back) = unsafe { swapchain3.GetBuffer::<ID3D12Resource>(0) } {
        let bdesc = unsafe { back.GetDesc() };
        if !is_viable_game_swapchain_dims(bdesc.Width, bdesc.Height) {
            return;
        }
        let init_hdr = matches!(
            bdesc.Format,
            DXGI_FORMAT_R10G10B10A2_UNORM | DXGI_FORMAT_R16G16B16A16_FLOAT
        ) && m0_mod_menu::is_windows_hdr_enabled();
        m0_mod_menu::report_swapchain_hdr(init_hdr);
    }
    let hwnd = if !hwnd.is_null() {
        hwnd
    } else if let Ok(sc1) = sc_unk.cast::<IDXGISwapChain1>() {
        unsafe { sc1.GetHwnd().map_or(std::ptr::null_mut(), |h| h.0 as HWND) }
    } else {
        std::ptr::null_mut()
    };
    if !hwnd.is_null() && !window_belongs_to_current_process(hwnd) {
        return;
    }
    if !hwnd.is_null() {
        install_hwnd_subclass(hwnd);
    }
    m0_mod_menu::boot_overlay_runtime(gpu_info.clone());
    install_input_iat_hooks();
    try_patch_late_input_modules();
    proxy_log(&format!(
        "[M0 Mod Menu] Attached DX12 swapchain on GPU='{}' (vendor=0x{:04X}, {} MB VRAM).",
        gpu_info.as_ref().map_or("Unknown", |g| g.name.as_str()),
        gpu_info.as_ref().map_or(0, |g| g.vendor_id),
        gpu_info.as_ref().map_or(0, |g| g.vram_mb),
    ));

    let Some(upload) = m0_mod_menu::gpu::OverlayUploadState::new(&device) else {
        proxy_log("[M0 Mod Menu] Failed to create OverlayUploadState.");
        return;
    };

    let mut allocs_vec = Vec::with_capacity(NUM_ALLOCS);
    for _ in 0..NUM_ALLOCS {
        match unsafe {
            device.CreateCommandAllocator::<ID3D12CommandAllocator>(D3D12_COMMAND_LIST_TYPE_DIRECT)
        } {
            Ok(a) => allocs_vec.push(a),
            Err(_) => return,
        }
    }
    let Ok(allocs): Result<[ID3D12CommandAllocator; NUM_ALLOCS], _> = allocs_vec.try_into() else {
        return;
    };
    let Ok(cmd_list) = (unsafe {
        device.CreateCommandList::<_, _, ID3D12GraphicsCommandList>(
            0,
            D3D12_COMMAND_LIST_TYPE_DIRECT,
            &allocs[0],
            None,
        )
    }) else {
        return;
    };
    let _ = unsafe { cmd_list.Close() };
    let Ok(fence) = (unsafe { device.CreateFence::<ID3D12Fence>(0, D3D12_FENCE_FLAG_NONE) }) else {
        return;
    };
    let ev_raw = unsafe { CreateEventW(std::ptr::null(), 0, 0, std::ptr::null()) };
    if ev_raw.is_null() {
        return;
    }

    let sc1_opt = sc_unk.cast::<IDXGISwapChain1>().ok();
    let sc1_raw = sc1_opt.as_ref().map_or(0usize, |s| s.as_raw() as usize);
    if let Ok(mut hooks) = vtable_hooks().lock() {
        let mut hook_sc = |vt: *mut usize, has_p1: bool, has_r1: bool| {
            if vt.is_null() {
                return;
            }
            let vt_key = vt as usize;
            if !hooks.sc_present.contains_key(&vt_key)
                && let Some(orig) =
                    unsafe { patch_vtable_slot(vt, 8, hooked_present as *const () as usize) }
            {
                hooks.sc_present.insert(vt_key, orig);
                if FAST_PRESENT_VT.load(Ordering::Relaxed) == 0 {
                    FAST_PRESENT_FN.store(orig, Ordering::Relaxed);
                    FAST_PRESENT_VT.store(vt_key, Ordering::Release);
                }
            }
            if !hooks.sc_resize.contains_key(&vt_key)
                && let Some(orig) =
                    unsafe { patch_vtable_slot(vt, 13, hooked_resize_buffers as *const () as usize) }
            {
                hooks.sc_resize.insert(vt_key, orig);
            }
            if has_p1
                && !hooks.sc_present1.contains_key(&vt_key)
                && let Some(orig) =
                    unsafe { patch_vtable_slot(vt, 22, hooked_present1 as *const () as usize) }
            {
                hooks.sc_present1.insert(vt_key, orig);
                if FAST_PRESENT1_VT.load(Ordering::Relaxed) == 0 {
                    FAST_PRESENT1_FN.store(orig, Ordering::Relaxed);
                    FAST_PRESENT1_VT.store(vt_key, Ordering::Release);
                }
            }
            if has_r1
                && !hooks.sc_resize1.contains_key(&vt_key)
                && let Some(orig) = unsafe {
                    patch_vtable_slot(vt, 39, hooked_resize_buffers1 as *const () as usize)
                }
            {
                hooks.sc_resize1.insert(vt_key, orig);
            }
        };

        let vt = unsafe { *(sc_raw as *const *mut usize) };
        hook_sc(vt, false, false);
        if let Some(ref sc1) = sc1_opt {
            hook_sc(unsafe { *(sc1.as_raw() as *const *mut usize) }, true, false);
        }
        hook_sc(
            unsafe { *(swapchain3.as_raw() as *const *mut usize) },
            true,
            true,
        );
    }
    drop(sc1_opt);

    let sc3_raw = swapchain3.as_raw() as usize;
    drop(swapchain3);
    let hwnd_key = hwnd as usize;
    let now = Instant::now();
    if let Ok(mut reg) = swapchains().lock() {
        let stale: Vec<usize> = reg
            .ctxs
            .iter()
            .filter_map(|(&k, ctx_arc)| {
                let Ok(v) = ctx_arc.lock() else {
                    return None;
                };
                let same_hwnd = hwnd_key != 0 && v.hwnd == hwnd_key;
                let dead_hwnd = v.hwnd != 0 && unsafe { IsWindow(v.hwnd as HWND) == 0 };
                (k != canon_key && (same_hwnd || dead_hwnd)).then_some(k)
            })
            .collect();
        for k in stale {
            reg.ctxs.remove(&k);
            reg.aliases.retain(|_, v| *v != k);
        }
        reg.aliases.insert(sc_raw as usize, canon_key);
        if sc1_raw != 0 {
            reg.aliases.insert(sc1_raw, canon_key);
        }
        reg.aliases.insert(sc3_raw, canon_key);
        reg.ctxs.insert(
            canon_key,
            Arc::new(Mutex::new(SwapChainOverlayCtx {
                hwnd: hwnd_key,
                device,
                queue,
                adapter3,
                upload,
                allocs,
                alloc_fence: [0; NUM_ALLOCS],
                cmd_list,
                fence,
                fence_val: 0,
                fence_event: HANDLE(ev_raw),
                frame_idx: 0,
                mem_last_time: now - Duration::from_secs(1),
            })),
        );
    }
}

fn transition_barrier(
    res: &ID3D12Resource,
    before: D3D12_RESOURCE_STATES,
    after: D3D12_RESOURCE_STATES,
) -> D3D12_RESOURCE_BARRIER {
    D3D12_RESOURCE_BARRIER {
        Type: D3D12_RESOURCE_BARRIER_TYPE_TRANSITION,
        Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
        Anonymous: D3D12_RESOURCE_BARRIER_0 {
            Transition: std::mem::ManuallyDrop::new(D3D12_RESOURCE_TRANSITION_BARRIER {
                pResource: unsafe { std::mem::transmute_copy(res) },
                Subresource: D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES,
                StateBefore: before,
                StateAfter: after,
            }),
        },
    }
}

fn composite_on_swapchain(sc_raw: *mut c_void) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        composite_on_swapchain_inner(sc_raw);
    }));
}

fn composite_on_swapchain_inner(sc_raw: *mut c_void) {
    if STANDALONE_HOOKS_ARMED.load(Ordering::Acquire)
        && !STANDALONE_SWAPCHAIN_ATTACHED.load(Ordering::Acquire)
    {
        try_lazy_attach_standalone_swapchain(sc_raw);
    }

    if !FIRST_PRESENT_LOGGED.load(Ordering::Relaxed)
        && !FIRST_PRESENT_LOGGED.swap(true, Ordering::Relaxed)
    {
        proxy_log(if m0_mod_menu::is_mod_menu_only() {
            "[M0 Mod Menu] SwapChain Present active (F4-Only) — Press [F4] or [LB + D-Pad Right]."
        } else {
            "[M0 Mod Menu] SwapChain Present active — Press [Insert], [F4], or [LB + D-Pad Right]."
        });
    }

    if !DELAY_IAT_ALL_DONE.load(Ordering::Relaxed) || !SDL3_IAT_PATCHED.load(Ordering::Relaxed) {
        let count = LATE_IAT_POLL_FRAMES.fetch_add(1, Ordering::Relaxed);
        if count % 60 == 0 {
            try_patch_late_input_modules();
        }
    }

    if !m0_mod_menu::has_overlay_to_draw() {
        return;
    }

    m0_mod_menu::telemetry::record_present_frame();

    let Some(ctx_arc) = resolve_swapchain_ctx(sc_raw, true) else {
        return;
    };
    let Ok(mut ctx_guard) = ctx_arc.lock() else {
        return;
    };
    let ctx = &mut *ctx_guard;
    if unsafe { ctx.device.GetDeviceRemovedReason() }.is_err() {
        return;
    }

    if ctx.mem_last_time.elapsed() >= Duration::from_millis(500) {
        ctx.mem_last_time = Instant::now();
        let (mut vram_used, mut vram_budget, mut shared_vram) = (0u32, 0u32, 0u32);
        if let Some(ref adapter) = ctx.adapter3 {
            let mut local = DXGI_QUERY_VIDEO_MEMORY_INFO::default();
            if unsafe {
                adapter.QueryVideoMemoryInfo(0, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, &mut local)
            }
            .is_ok()
            {
                vram_used = (local.CurrentUsage / (1024 * 1024)) as u32;
                vram_budget = (local.Budget / (1024 * 1024)) as u32;
            }
            let mut nonlocal = DXGI_QUERY_VIDEO_MEMORY_INFO::default();
            if unsafe {
                adapter.QueryVideoMemoryInfo(0, DXGI_MEMORY_SEGMENT_GROUP_NON_LOCAL, &mut nonlocal)
            }
            .is_ok()
            {
                shared_vram = (nonlocal.CurrentUsage / (1024 * 1024)) as u32;
            }
        }
        let (ws, commit, free_ram, total_ram) =
            m0_mod_menu::telemetry::query_process_and_system_ram();
        m0_mod_menu::telemetry::update_memory(
            vram_used,
            vram_budget,
            shared_vram,
            ws,
            commit,
            free_ram,
            total_ram,
        );
    }

    let slot = ctx.frame_idx % NUM_ALLOCS;
    if !ctx.wait_for(ctx.alloc_fence[slot]) {
        return;
    }

    let Some(sc_unk) = (unsafe { IUnknown::from_raw_borrowed(&sc_raw) }) else {
        return;
    };
    let Ok(swapchain3) = sc_unk.cast::<IDXGISwapChain3>() else {
        return;
    };
    let back_idx = unsafe { swapchain3.GetCurrentBackBufferIndex() };
    let Ok(back) = (unsafe { swapchain3.GetBuffer::<ID3D12Resource>(back_idx) }) else {
        return;
    };
    let desc = unsafe { back.GetDesc() };
    if desc.Width == 0 || desc.Height == 0 {
        return;
    }
    let is_hdr = matches!(
        desc.Format,
        DXGI_FORMAT_R10G10B10A2_UNORM | DXGI_FORMAT_R16G16B16A16_FLOAT
    ) && m0_mod_menu::is_windows_hdr_enabled();
    m0_mod_menu::report_swapchain_hdr(is_hdr);

    let clarity_params = m0_mod_menu::neural_clarity_params();
    if clarity_params.is_some() && ctx.upload.needs_clarity_realloc(&back) {
        let _ = ctx.wait_idle();
    }

    if unsafe { ctx.allocs[slot].Reset() }.is_err() {
        return;
    }
    if unsafe { ctx.cmd_list.Reset(&ctx.allocs[slot], None) }.is_err() {
        ctx.recreate_cmd_list(slot);
        return;
    }

    let mut drew = false;
    let mut back_in_rt = false;
    if let Some(params) = clarity_params {
        let (transitioned, ok) =
            ctx.upload
                .record_clarity_pass(&ctx.device, &ctx.cmd_list, &back, params);
        back_in_rt = transitioned;
        drew |= ok;
    }
    if !back_in_rt {
        let b_in = transition_barrier(
            &back,
            D3D12_RESOURCE_STATE_PRESENT,
            D3D12_RESOURCE_STATE_RENDER_TARGET,
        );
        unsafe { ctx.cmd_list.ResourceBarrier(&[b_in]) };
    }

    drew |= m0_mod_menu::record_present_overlay(
        &ctx.device,
        &ctx.cmd_list,
        &back,
        &mut ctx.upload,
        slot,
    );

    let b_out = transition_barrier(
        &back,
        D3D12_RESOURCE_STATE_RENDER_TARGET,
        D3D12_RESOURCE_STATE_PRESENT,
    );
    unsafe { ctx.cmd_list.ResourceBarrier(&[b_out]) };

    if unsafe { ctx.cmd_list.Close() }.is_err() {
        ctx.recreate_cmd_list(slot);
        return;
    }
    if drew {
        let lists: [Option<ID3D12CommandList>; 1] = [Some(ctx.cmd_list.clone().into())];
        unsafe { ctx.queue.ExecuteCommandLists(&lists) };
        ctx.upload.mark_submitted();
        let next_val = ctx.fence_val.wrapping_add(1);
        if unsafe { ctx.queue.Signal(&ctx.fence, next_val) }.is_ok() {
            ctx.fence_val = next_val;
            ctx.alloc_fence[slot] = next_val;
            ctx.frame_idx = ctx.frame_idx.wrapping_add(1);
        }
    }
}

/// Computes `(sleep_until_ns, next_deadline_ns)` for a monotonic, drift-free frame pacer.
/// Clamps the deadline back to `now_ns` only when a hitch causes `now_ns > prev_deadline + target_ns`.
fn compute_monotonic_deadline_ns(
    prev_deadline_ns: u64,
    prev_target_ns: u64,
    now_ns: u64,
    target_ns: u64,
) -> (u64, u64) {
    let dl = if prev_deadline_ns > 0 && prev_target_ns == target_ns {
        if now_ns > prev_deadline_ns.saturating_add(target_ns) {
            now_ns
        } else {
            prev_deadline_ns
        }
    } else {
        now_ns
    };
    (dl, dl.saturating_add(target_ns))
}

fn pace_fps_cap() {
    let cap = m0_mod_menu::fps_cap();
    if cap == 0 {
        NEXT_DEADLINE_QPC_NS.store(0, Ordering::Relaxed);
        LAST_CAP_TARGET_NS.store(0, Ordering::Relaxed);
        return;
    }
    let fg_mult = m0_mod_menu::injector::active_framegen_multiplier().unwrap_or(1);
    let display_cap = u64::from(cap.max(1)).saturating_mul(u64::from(fg_mult.max(1)));
    let target_ns = 1_000_000_000u64 / display_cap.max(1);
    const SPIN_TAIL_NS: u64 = 1_500_000;

    let now_ns = qpc_now_ns();
    if now_ns == 0 {
        return;
    }
    let prev_deadline = NEXT_DEADLINE_QPC_NS.load(Ordering::Relaxed);
    let prev_target = LAST_CAP_TARGET_NS.load(Ordering::Relaxed);
    let (deadline_ns, next_deadline_ns) =
        compute_monotonic_deadline_ns(prev_deadline, prev_target, now_ns, target_ns);
    if deadline_ns > now_ns {
        PACE_TIMER.with(|timer| {
            let mut cur = now_ns;
            while cur < deadline_ns {
                let rem_ns = deadline_ns - cur;
                if rem_ns <= SPIN_TAIL_NS || timer.0.is_null() {
                    if rem_ns > 2_000_000 && timer.0.is_null() {
                        std::thread::sleep(Duration::from_nanos(rem_ns - 2_000_000));
                    }
                    while qpc_now_ns() < deadline_ns {
                        std::hint::spin_loop();
                    }
                    break;
                }
                let wait_100ns = -(((rem_ns - SPIN_TAIL_NS) / 100).max(1) as i64);
                let ok = unsafe {
                    SetWaitableTimer(
                        timer.0,
                        &wait_100ns,
                        0,
                        std::ptr::null(),
                        std::ptr::null(),
                        0,
                    ) != 0
                };
                if ok {
                    let ms = ((rem_ns - SPIN_TAIL_NS) / 1_000_000) as u32;
                    unsafe {
                        let _ = WaitForSingleObject(timer.0, ms.saturating_add(4));
                    }
                } else {
                    std::thread::sleep(Duration::from_millis(1));
                }
                cur = qpc_now_ns();
            }
        });
    }
    NEXT_DEADLINE_QPC_NS.store(next_deadline_ns, Ordering::Relaxed);
    LAST_CAP_TARGET_NS.store(target_ns, Ordering::Relaxed);
}

const DXGI_PRESENT_TEST_FLAG: u32 = 0x1;

unsafe extern "system" fn hooked_present(
    this: *mut c_void,
    sync_interval: u32,
    flags: u32,
) -> HRESULT {
    let vt_key = unsafe { *(this as *const usize) };
    let orig_ptr = if FAST_PRESENT_VT.load(Ordering::Acquire) == vt_key {
        FAST_PRESENT_FN.load(Ordering::Relaxed)
    } else {
        vtable_hooks()
            .lock()
            .ok()
            .and_then(|h| {
                h.sc_present
                    .get(&vt_key)
                    .or_else(|| h.sc_present.values().next())
                    .copied()
            })
            .unwrap_or(0)
    };
    if orig_ptr == 0 {
        return HRESULT(-2147467259i32);
    }
    let orig: PresentFn = unsafe { std::mem::transmute(orig_ptr) };

    let is_test = (flags & DXGI_PRESENT_TEST_FLAG) != 0;
    let was_in = IN_PRESENT.with(|c| c.replace(true));
    if !was_in && !is_test {
        composite_on_swapchain(this);
    }
    let hr = unsafe { orig(this, sync_interval, flags) };
    IN_PRESENT.with(|c| c.set(was_in));
    if !was_in && !is_test && hr.is_ok() {
        m0_mod_menu::on_host_present_completed();
        pace_fps_cap();
    }
    hr
}

unsafe extern "system" fn hooked_present1(
    this: *mut c_void,
    sync_interval: u32,
    flags: u32,
    present_params: *const DXGI_PRESENT_PARAMETERS,
) -> HRESULT {
    let vt_key = unsafe { *(this as *const usize) };
    let orig_ptr = if FAST_PRESENT1_VT.load(Ordering::Acquire) == vt_key {
        FAST_PRESENT1_FN.load(Ordering::Relaxed)
    } else {
        vtable_hooks()
            .lock()
            .ok()
            .and_then(|h| {
                h.sc_present1
                    .get(&vt_key)
                    .or_else(|| h.sc_present1.values().next())
                    .copied()
            })
            .unwrap_or(0)
    };
    if orig_ptr == 0 {
        return HRESULT(-2147467259i32);
    }
    let orig: Present1Fn = unsafe { std::mem::transmute(orig_ptr) };

    let is_test = (flags & DXGI_PRESENT_TEST_FLAG) != 0;
    let was_in = IN_PRESENT.with(|c| c.replace(true));
    if !was_in && !is_test {
        composite_on_swapchain(this);
    }
    let hr = unsafe { orig(this, sync_interval, flags, present_params) };
    IN_PRESENT.with(|c| c.set(was_in));
    if !was_in && !is_test && hr.is_ok() {
        m0_mod_menu::on_host_present_completed();
        pace_fps_cap();
    }
    hr
}

fn drain_swapchain_before_resize(sc_raw: *mut c_void) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        if let Some(ctx_arc) = resolve_swapchain_ctx(sc_raw, false)
            && let Ok(ctx) = ctx_arc.lock()
        {
            ctx.wait_idle();
        }
    }));
}

unsafe extern "system" fn hooked_resize_buffers(
    this: *mut c_void,
    buffer_count: u32,
    width: u32,
    height: u32,
    new_format: DXGI_FORMAT,
    flags: u32,
) -> HRESULT {
    drain_swapchain_before_resize(this);
    let vt_key = unsafe { *(this as *const usize) };
    let orig_ptr = vtable_hooks()
        .lock()
        .ok()
        .and_then(|h| {
            h.sc_resize
                .get(&vt_key)
                .or_else(|| h.sc_resize.values().next())
                .copied()
        })
        .unwrap_or(0);
    if orig_ptr == 0 {
        return HRESULT(-2147467259i32);
    }
    let orig: ResizeBuffersFn = unsafe { std::mem::transmute(orig_ptr) };
    unsafe { orig(this, buffer_count, width, height, new_format, flags) }
}

unsafe extern "system" fn hooked_resize_buffers1(
    this: *mut c_void,
    buffer_count: u32,
    width: u32,
    height: u32,
    new_format: DXGI_FORMAT,
    swapchain_flags: u32,
    p_creation_node_mask: *const u32,
    pp_present_queue: *const *mut c_void,
) -> HRESULT {
    drain_swapchain_before_resize(this);
    let vt_key = unsafe { *(this as *const usize) };
    let orig_ptr = vtable_hooks()
        .lock()
        .ok()
        .and_then(|h| {
            h.sc_resize1
                .get(&vt_key)
                .or_else(|| h.sc_resize1.values().next())
                .copied()
        })
        .unwrap_or(0);
    if orig_ptr == 0 {
        return HRESULT(-2147467259i32);
    }
    let orig: ResizeBuffers1Fn = unsafe { std::mem::transmute(orig_ptr) };
    let hr = unsafe {
        orig(
            this,
            buffer_count,
            width,
            height,
            new_format,
            swapchain_flags,
            p_creation_node_mask,
            pp_present_queue,
        )
    };
    if hr.is_ok() && !pp_present_queue.is_null() {
        let first_q = unsafe { *pp_present_queue };
        if !first_q.is_null()
            && let Some(new_q) = unwrap_queue(first_q)
            && unsafe { new_q.GetDesc().Type } == D3D12_COMMAND_LIST_TYPE_DIRECT
            && let Some(ctx_arc) = resolve_swapchain_ctx(this, false)
            && let Ok(mut ctx) = ctx_arc.lock()
        {
            ctx.queue = new_q;
        }
    }
    hr
}

// ---------------------------------------------------------------------------
// HWND Subclass: Larp Raw Input (`WM_INPUT`) Guard + Cursor Release + Mouse Nav
// ---------------------------------------------------------------------------

static ORIG_WNDPROCS: OnceLock<Mutex<HashMap<usize, isize>>> = OnceLock::new();
static FAST_WNDPROC_HWND: AtomicUsize = AtomicUsize::new(0);
static FAST_WNDPROC_FN: AtomicUsize = AtomicUsize::new(0);

fn orig_wndprocs() -> &'static Mutex<HashMap<usize, isize>> {
    ORIG_WNDPROCS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn window_belongs_to_current_process(hwnd: HWND) -> bool {
    if hwnd.is_null() {
        return false;
    }
    let mut pid: u32 = 0;
    unsafe {
        GetWindowThreadProcessId(hwnd, &mut pid);
        pid != 0 && pid == GetCurrentProcessId()
    }
}

fn apply_immersive_dark_titlebar(hwnd: HWND) {
    static DWM_SET_ATTR: OnceLock<usize> = OnceLock::new();
    let fn_ptr = *DWM_SET_ATTR.get_or_init(|| unsafe {
        let dwm_w: Vec<u16> = "dwmapi.dll\0".encode_utf16().collect();
        let h = LoadLibraryW(dwm_w.as_ptr());
        if h.is_null() {
            return 0;
        }
        GetProcAddress(h, b"DwmSetWindowAttribute\0".as_ptr()).map_or(0, |f| f as usize)
    });
    if fn_ptr == 0 {
        return;
    }
    type DwmSetWindowAttributeFn =
        unsafe extern "system" fn(HWND, u32, *const u32, u32) -> i32;
    let f: DwmSetWindowAttributeFn = unsafe { std::mem::transmute(fn_ptr) };
    let val: u32 = 1;
    // Try Win11/20H1+ DWMWA_USE_IMMERSIVE_DARK_MODE (20), falling back to legacy attribute 19.
    let hr = unsafe { f(hwnd, 20, &val, std::mem::size_of::<u32>() as u32) };
    if hr < 0 {
        let _ = unsafe { f(hwnd, 19, &val, std::mem::size_of::<u32>() as u32) };
    }
}

/// Switches the `Americas` window class background brush to `BLACK_BRUSH`, enables immersive dark
/// title bar chrome, and paints/invalidates its client rect black so DWM/GDI never shows a solid
/// `#FFFFFF` window while cold-building startup PSOs or resizing to borderless.
fn paint_hwnd_black_background(hwnd: HWND) {
    if !window_belongs_to_current_process(hwnd) {
        return;
    }
    unsafe {
        let black = GetStockObject(BLACK_BRUSH);
        if black.is_null() {
            return;
        }
        let _ = SetClassLongPtrW(hwnd, GCLP_HBRBACKGROUND, black as isize);
        apply_immersive_dark_titlebar(hwnd);
        let mut rc = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        if GetClientRect(hwnd, &mut rc) != 0 {
            let hdc = GetDC(hwnd);
            if !hdc.is_null() {
                let _ = FillRect(hdc, &rc, black as _);
                let _ = ReleaseDC(hwnd, hdc);
            }
        }
        let _ = InvalidateRect(hwnd, std::ptr::null(), 1);
    }
}

fn install_hwnd_subclass(hwnd: HWND) {
    if !window_belongs_to_current_process(hwnd) {
        return;
    }
    paint_hwnd_black_background(hwnd);
    let key = hwnd as usize;
    m0_mod_menu::register_window_hwnd(key);
    let newly_subclassed = {
        let Ok(mut map) = orig_wndprocs().lock() else {
            return;
        };
        // Prune destroyed windows (Larp v1.2.0 #1329 swapchain/window rebuild).
        map.retain(|&h, _| h == key || unsafe { IsWindow(h as HWND) != 0 });
        if let Some(&prev) = map.get(&key) {
            FAST_WNDPROC_HWND.store(0, Ordering::Release);
            FAST_WNDPROC_FN.store(prev as usize, Ordering::Relaxed);
            FAST_WNDPROC_HWND.store(key, Ordering::Release);
            return;
        }
        let prev = unsafe {
            SetWindowLongPtrW(
                hwnd,
                GWLP_WNDPROC,
                subclassed_wndproc as *const () as isize,
            )
        };
        if prev != 0 {
            map.insert(key, prev);
            FAST_WNDPROC_HWND.store(0, Ordering::Release);
            FAST_WNDPROC_FN.store(prev as usize, Ordering::Relaxed);
            FAST_WNDPROC_HWND.store(key, Ordering::Release);
            true
        } else {
            false
        }
    };
    // Drop `orig_wndprocs` mutex BEFORE logging, and NEVER call synchronous cross-thread USER32
    // APIs like `GetWindowTextW` / `SendMessageW` here: `CreateSwapChainForHwnd` runs on a GPU /
    // Streamline render thread while the UI thread owning `hwnd` may be blocked waiting on init!
    if newly_subclassed {
        let (vis, cw, ch) = unsafe {
            let vis = IsWindowVisible(hwnd) != 0;
            let mut rc = RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            let _ = GetClientRect(hwnd, &mut rc);
            (vis, rc.right - rc.left, rc.bottom - rc.top)
        };
        proxy_log(&format!(
            "[M0 Mod Menu] Subclassed game HWND=0x{:X} client={}x{} visible={}",
            key, cw, ch, vis
        ));
    }
}

fn is_menu_nav_vk(vk: u32) -> bool {
    let wp = m0_mod_menu::waypoint_key_vk();
    (!m0_mod_menu::is_mod_menu_only() && vk == m0_mod_menu::open_key_vk())
        || vk == m0_mod_menu::trainer_key_vk()
        || (wp != 0 && vk == wp)
        || matches!(
            vk,
            0x09 | 0x21
                | 0x22
                | 0x23
                | 0x24
                | 0x25
                | 0x26
                | 0x27
                | 0x28
                | 0x0D
                | 0x08
                | 0x1B
                | 0x45
                | 0x51
                | 0x60
                | 0x62
                | 0x64
                | 0x65
                | 0x66
                | 0x68
                | 0xDB
                | 0xDD
        )
}

static MOUSE_CONSUMED_L: AtomicBool = AtomicBool::new(false);
static MOUSE_CONSUMED_R: AtomicBool = AtomicBool::new(false);
static SWALLOWED_VK_MASK: [AtomicU64; 4] = [
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
];

fn mark_vk_swallowed(vk: u32) {
    if vk < 256 {
        let word = (vk >> 6) as usize;
        let bit = 1u64 << (vk & 63);
        SWALLOWED_VK_MASK[word].fetch_or(bit, Ordering::Relaxed);
    }
}

fn is_vk_swallowed(vk: u32) -> bool {
    if vk < 256 {
        let word = (vk >> 6) as usize;
        let bit = 1u64 << (vk & 63);
        (SWALLOWED_VK_MASK[word].load(Ordering::Relaxed) & bit) != 0
    } else {
        false
    }
}

fn take_vk_swallowed(vk: u32) -> bool {
    if vk < 256 {
        let word = (vk >> 6) as usize;
        let bit = 1u64 << (vk & 63);
        (SWALLOWED_VK_MASK[word].fetch_and(!bit, Ordering::Relaxed) & bit) != 0
    } else {
        false
    }
}

fn client_to_canvas(hwnd: HWND, lparam: LPARAM) -> Option<(i32, i32)> {
    let mx = (lparam & 0xFFFF) as i16 as i32;
    let my = ((lparam >> 16) & 0xFFFF) as i16 as i32;
    let mut rc = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    if unsafe { GetClientRect(hwnd, &mut rc) } == 0 {
        return None;
    }
    let cw = (rc.right - rc.left).max(1) as f32;
    let ch = (rc.bottom - rc.top).max(1) as f32;
    let (map_w, map_h) = m0_mod_menu::overlay_canvas_map_size();
    Some((
        ((mx as f32 * map_w) / cw).round() as i32,
        ((my as f32 * map_h) / ch).round() as i32,
    ))
}

static CURSOR_RELEASED_BY_BOOST: AtomicBool = AtomicBool::new(false);
static CURSOR_WAS_HIDDEN: AtomicBool = AtomicBool::new(false);

#[inline]
fn should_restore_game_cursor_clip(
    is_visible: bool,
    is_iconic: bool,
    is_foreground: bool,
    width: i32,
    height: i32,
) -> bool {
    is_visible && !is_iconic && is_foreground && width >= 320 && height >= 240
}

fn release_cursor_state_on_focus_loss() {
    let was_released = CURSOR_RELEASED_BY_BOOST.swap(false, Ordering::AcqRel);
    CURSOR_WAS_HIDDEN.store(false, Ordering::Relaxed);
    if was_released {
        unsafe {
            let _ = ClipCursor(std::ptr::null());
        }
    }
}

fn sync_larp_cursor_for_menu(hwnd: HWND, menu_open: bool) {
    if menu_open {
        if !CURSOR_RELEASED_BY_BOOST.swap(true, Ordering::AcqRel) {
            unsafe {
                let mut cnt = ShowCursor(1);
                if cnt <= 0 {
                    let mut steps = 0u32;
                    while cnt < 0 && steps < 16 {
                        cnt = ShowCursor(1);
                        steps += 1;
                    }
                    CURSOR_WAS_HIDDEN.store(true, Ordering::Relaxed);
                } else {
                    // Cursor was already visible — balance refcount cleanly.
                    let _ = ShowCursor(0);
                    CURSOR_WAS_HIDDEN.store(false, Ordering::Relaxed);
                }
                // Always unclip cursor while M0 menu is open so mouse navigation works even
                // when the host clips the cursor without decrementing ShowCursor below 0.
                let _ = ClipCursor(std::ptr::null());
            }
        }
    } else if CURSOR_RELEASED_BY_BOOST.swap(false, Ordering::AcqRel) {
        let was_hidden = CURSOR_WAS_HIDDEN.swap(false, Ordering::Relaxed);
        unsafe {
            let mut rc = RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            let got_rc = GetClientRect(hwnd, &mut rc) != 0;
            let cw = rc.right - rc.left;
            let ch = rc.bottom - rc.top;
            let can_restore = got_rc
                && should_restore_game_cursor_clip(
                    IsWindowVisible(hwnd) != 0,
                    IsIconic(hwnd) != 0,
                    GetForegroundWindow() == hwnd,
                    cw,
                    ch,
                );
            if can_restore {
                if was_hidden {
                    let mut steps = 0u32;
                    while ShowCursor(0) >= 0 && steps < 16 {
                        steps += 1;
                    }
                }
                let mut tl = POINT {
                    x: rc.left,
                    y: rc.top,
                };
                let mut br = POINT {
                    x: rc.right,
                    y: rc.bottom,
                };
                let _ = ClientToScreen(hwnd, &mut tl);
                let _ = ClientToScreen(hwnd, &mut br);
                if br.x > tl.x && br.y > tl.y {
                    let clip = RECT {
                        left: tl.x,
                        top: tl.y,
                        right: br.x,
                        bottom: br.y,
                    };
                    let _ = ClipCursor(&clip);
                }
            }
        }
    }
}

unsafe extern "system" fn subclassed_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if let Ok(Some(handled)) = catch_unwind(AssertUnwindSafe(|| {
        subclassed_wndproc_intercept(hwnd, msg, wparam, lparam)
    })) {
        return handled;
    }

    let key = hwnd as usize;
    let orig = if FAST_WNDPROC_HWND.load(Ordering::Acquire) == key {
        FAST_WNDPROC_FN.load(Ordering::Relaxed) as isize
    } else {
        orig_wndprocs()
            .lock()
            .ok()
            .and_then(|m| m.get(&key).copied())
            .unwrap_or(0)
    };
    if orig != 0 {
        let f: unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT =
            unsafe { std::mem::transmute(orig) };
        let res = unsafe { CallWindowProcW(Some(f), hwnd, msg, wparam, lparam) };
        if msg == WM_NCDESTROY {
            if FAST_WNDPROC_HWND.load(Ordering::Acquire) == key {
                FAST_WNDPROC_HWND.store(0, Ordering::Release);
            }
            if let Ok(mut map) = orig_wndprocs().lock() {
                map.remove(&key);
            }
        }
        res
    } else {
        0
    }
}

fn subclassed_wndproc_intercept(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> Option<LRESULT> {
    if msg == WM_ERASEBKGND {
        let hdc = wparam as HDC;
        if !hdc.is_null() {
            let mut rc = RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            if unsafe { GetClientRect(hwnd, &mut rc) } != 0 {
                let black = unsafe { GetStockObject(BLACK_BRUSH) };
                if !black.is_null() {
                    unsafe {
                        let _ = FillRect(hdc, &rc, black as _);
                    }
                }
            }
        }
        return Some(1);
    }
    if !FIRST_PRESENT_LOGGED.load(Ordering::Relaxed) {
        if msg == WM_PAINT {
            let mut ps: PAINTSTRUCT = unsafe { std::mem::zeroed() };
            let hdc = unsafe { BeginPaint(hwnd, &mut ps) };
            if !hdc.is_null() {
                let black = unsafe { GetStockObject(BLACK_BRUSH) };
                if !black.is_null() {
                    unsafe {
                        let _ = FillRect(hdc, &ps.rcPaint, black as _);
                    }
                    let mut rc = RECT {
                        left: 0,
                        top: 0,
                        right: 0,
                        bottom: 0,
                    };
                    if unsafe { GetClientRect(hwnd, &mut rc) } != 0
                        && rc.right > rc.left
                        && rc.bottom > rc.top
                    {
                        unsafe {
                            let _ = FillRect(hdc, &rc, black as _);
                        }
                    }
                }
                unsafe {
                    let _ = EndPaint(hwnd, &ps);
                }
            }
            return Some(0);
        }
        if msg == WM_SIZE {
            unsafe {
                let _ = InvalidateRect(hwnd, std::ptr::null(), 1);
            }
        }
    }
    if msg == WM_DESTROY {
        release_cursor_state_on_focus_loss();
        m0_mod_menu::on_game_window_destroyed(hwnd as usize);
        return None;
    }
    if msg == WM_KILLFOCUS || (msg == WM_ACTIVATE && (wparam & 0xFFFF) == 0) {
        release_cursor_state_on_focus_loss();
        return None;
    }
    let menu_open = m0_mod_menu::is_menu_open();
    sync_larp_cursor_for_menu(hwnd, menu_open);

    if msg == WM_LBUTTONUP {
        m0_mod_menu::on_canvas_mouse_up();
        if MOUSE_CONSUMED_L.swap(false, Ordering::Relaxed) {
            return Some(0);
        }
    }
    if msg == WM_RBUTTONUP && MOUSE_CONSUMED_R.swap(false, Ordering::Relaxed) {
        return Some(0);
    }
    if matches!(msg, WM_KEYUP | WM_SYSKEYUP) {
        let vk = wparam as u32;
        if take_vk_swallowed(vk) {
            return Some(0);
        }
    }

    let open_vk = m0_mod_menu::open_key_vk();
    let mod_only = m0_mod_menu::is_mod_menu_only();
    let wvk = wparam as u32;
    if !mod_only && matches!(msg, WM_KEYDOWN | WM_SYSKEYDOWN) && wvk == open_vk {
        let is_repeat = (lparam & (1 << 30)) != 0;
        if !is_repeat || is_vk_swallowed(open_vk) {
            mark_vk_swallowed(open_vk);
        }
        return Some(0);
    }
    // Swallow configured Trainer and Waypoint hotkeys on plain WM_KEYDOWN (never WM_SYSKEYDOWN so Alt+F4 still works!).
    let trainer_vk = m0_mod_menu::trainer_key_vk();
    let wp_vk = m0_mod_menu::waypoint_key_vk();
    if msg == WM_KEYDOWN && (wvk == trainer_vk || (wp_vk != 0 && wvk == wp_vk)) {
        let is_repeat = (lparam & (1 << 30)) != 0;
        if !is_repeat || is_vk_swallowed(wvk) {
            mark_vk_swallowed(wvk);
        }
        return Some(0);
    }
    if !mod_only && msg == WM_SYSCHAR && is_vk_swallowed(open_vk) {
        return Some(0);
    }
    // Swallow nav/gameplay keys even during the 300ms post-close release latch while preserving Alt+F4 and Alt+Tab.
    if matches!(msg, WM_KEYDOWN | WM_SYSKEYDOWN)
        && !(msg == WM_SYSKEYDOWN
            && (wvk == trainer_vk || (wp_vk != 0 && wvk == wp_vk) || wvk == 0x73 || wvk == 0x09))
        && m0_mod_menu::should_block_game_vk(wvk)
    {
        let is_repeat = (lparam & (1 << 30)) != 0;
        if !is_repeat || is_vk_swallowed(wvk) {
            mark_vk_swallowed(wvk);
        }
        return Some(0);
    }

    if !menu_open
        && msg == WM_INPUT
        && !m0_mod_menu::is_mod_menu_only()
        && m0_mod_menu::is_rs_anti_blur_enabled()
    {
        // Sample raw mouse delta (non-destructively) for Motion-Adaptive Luma RCAS camera anti-blur.
        use windows_sys::Win32::UI::Input::{
            GetRawInputData, HRAWINPUT, RAWINPUT, RAWINPUTHEADER, RID_INPUT, RIM_TYPEMOUSE,
        };
        let mut raw: RAWINPUT = unsafe { std::mem::zeroed() };
        let mut sz = std::mem::size_of::<RAWINPUT>() as u32;
        let hdr_sz = std::mem::size_of::<RAWINPUTHEADER>() as u32;
        let got = unsafe {
            GetRawInputData(
                lparam as HRAWINPUT,
                RID_INPUT,
                (&mut raw as *mut RAWINPUT).cast(),
                &mut sz,
                hdr_sz,
            )
        };
        if got != u32::MAX && got >= hdr_sz && raw.header.dwType == RIM_TYPEMOUSE {
            let mouse = unsafe { raw.data.mouse };
            if mouse.lLastX != 0 || mouse.lLastY != 0 {
                m0_mod_menu::report_mouse_camera_delta(mouse.lLastX, mouse.lLastY);
            }
        }
    }

    if !menu_open && msg == WM_MOUSEWHEEL {
        let delta = ((wparam >> 16) as u16) as i16 as i32;
        if m0_mod_menu::try_consume_telekinesis_wheel(delta) {
            return Some(0);
        }
    }

    if m0_mod_menu::is_menu_open() {
        // Block Larp's Raw Input mouse camera look while Boost menu is open, calling
        // DefWindowProcW per MSDN so Windows always frees the HRAWINPUT kernel buffer cleanly!
        if msg == WM_INPUT {
            return Some(unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) });
        }
        if msg == WM_MOUSEWHEEL {
            let delta = ((wparam >> 16) as u16) as i16 as i32;
            m0_mod_menu::push_mouse_wheel(delta);
            return Some(0);
        }
        if msg == WM_MOUSEMOVE {
            if let Some((cx, cy)) = client_to_canvas(hwnd, lparam) {
                m0_mod_menu::on_canvas_mouse_move(cx, cy);
            }
            return Some(0);
        }
        if matches!(msg, WM_LBUTTONDOWN | WM_LBUTTONDBLCLK)
            && let Some((cx, cy)) = client_to_canvas(hwnd, lparam)
            && m0_mod_menu::on_canvas_mouse_click(cx, cy, false)
        {
            MOUSE_CONSUMED_L.store(true, Ordering::Relaxed);
            return Some(0);
        }
        if matches!(msg, WM_RBUTTONDOWN | WM_RBUTTONDBLCLK)
            && let Some((cx, cy)) = client_to_canvas(hwnd, lparam)
            && m0_mod_menu::on_canvas_mouse_click(cx, cy, true)
        {
            MOUSE_CONSUMED_R.store(true, Ordering::Relaxed);
            return Some(0);
        }
        if matches!(msg, WM_MBUTTONDOWN | WM_MBUTTONUP | WM_XBUTTONDOWN | WM_XBUTTONUP) {
            return Some(0);
        }
        if matches!(msg, WM_KEYDOWN | WM_SYSKEYDOWN) {
            let vk = wparam as u32;
            if is_menu_nav_vk(vk) {
                let is_repeat = (lparam & (1 << 30)) != 0;
                if !is_repeat || is_vk_swallowed(vk) {
                    mark_vk_swallowed(vk);
                }
                return Some(0);
            }
        }
        if matches!(msg, WM_CHAR | WM_SYSCHAR) {
            return Some(0);
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Input Isolation IAT Hooks (`user32`, `xinput`, `kernel32` -> SDL3 & Sony HID)
// Stops Arrow Up / D-Pad Up from opening the GTA VI phone when the menu is open
// across Keyboard, Xbox/SDL3, Native DualShock 4/DualSense HID, and XInput!
// ---------------------------------------------------------------------------

static IAT_INPUT_HOOKED: Once = Once::new();
static ORIG_GET_ASYNC_KEY_STATE: AtomicUsize = AtomicUsize::new(0);
static ORIG_GET_KEY_STATE: AtomicUsize = AtomicUsize::new(0);
static ORIG_GET_KEYBOARD_STATE: AtomicUsize = AtomicUsize::new(0);
static ORIG_GET_RAW_INPUT_DATA: AtomicUsize = AtomicUsize::new(0);
static ORIG_SET_WINDOW_LONG_PTR_W: AtomicUsize = AtomicUsize::new(0);
static ORIG_GET_WINDOW_LONG_PTR_W: AtomicUsize = AtomicUsize::new(0);
static ORIG_XINPUT_GET_STATE: AtomicUsize = AtomicUsize::new(0);
static ORIG_XINPUT_GET_STATE_EX: AtomicUsize = AtomicUsize::new(0);
static ORIG_GET_PROC_ADDRESS: AtomicUsize = AtomicUsize::new(0);
static ORIG_SDL_GET_GAMEPAD_BUTTON: AtomicUsize = AtomicUsize::new(0);
static ORIG_SDL_GET_GAMEPAD_AXIS: AtomicUsize = AtomicUsize::new(0);
static ORIG_SDL_GET_KEYBOARD_STATE: AtomicUsize = AtomicUsize::new(0);
static SDL3_IAT_PATCHED: AtomicBool = AtomicBool::new(false);
static DELAY_IAT_ALL_DONE: AtomicBool = AtomicBool::new(false);
static LATE_IAT_POLL_FRAMES: AtomicU64 = AtomicU64::new(0);
static ZERO_SDL_KEYS: [u8; 1024] = [0u8; 1024];
static ORIG_CREATE_FILE_W: AtomicUsize = AtomicUsize::new(0);
static ORIG_READ_FILE: AtomicUsize = AtomicUsize::new(0);
static ORIG_GET_OVERLAPPED_RESULT: AtomicUsize = AtomicUsize::new(0);
static ORIG_GET_OVERLAPPED_RESULT_EX: AtomicUsize = AtomicUsize::new(0);
static ORIG_CLOSE_HANDLE: AtomicUsize = AtomicUsize::new(0);
static SDL_HOOK_LOGGED: AtomicBool = AtomicBool::new(false);
static SONY_HID_LOGGED: AtomicBool = AtomicBool::new(false);

struct SonyHidSlot {
    handle: AtomicUsize,
    kind: AtomicU8, // 0 = empty, 1 = DS4, 2 = DualSense
    pending_ov: AtomicUsize,
    pending_buf: AtomicUsize,
    pending_len: AtomicUsize,
}

impl SonyHidSlot {
    const fn empty() -> Self {
        Self {
            handle: AtomicUsize::new(0),
            kind: AtomicU8::new(0),
            pending_ov: AtomicUsize::new(0),
            pending_buf: AtomicUsize::new(0),
            pending_len: AtomicUsize::new(0),
        }
    }
}

static SONY_HID_SLOTS: [SonyHidSlot; 8] = [
    SonyHidSlot::empty(),
    SonyHidSlot::empty(),
    SonyHidSlot::empty(),
    SonyHidSlot::empty(),
    SonyHidSlot::empty(),
    SonyHidSlot::empty(),
    SonyHidSlot::empty(),
    SonyHidSlot::empty(),
];

#[inline]
fn find_sony_hid_slot(h: usize) -> Option<&'static SonyHidSlot> {
    if h == 0 {
        return None;
    }
    SONY_HID_SLOTS
        .iter()
        .find(|slot| slot.handle.load(Ordering::Acquire) == h && slot.kind.load(Ordering::Relaxed) != 0)
}

fn register_sony_hid_handle(h: usize, is_dualsense: bool) {
    if h == 0 {
        return;
    }
    let kind_val = if is_dualsense { 2u8 } else { 1u8 };
    for slot in &SONY_HID_SLOTS {
        if slot.handle.load(Ordering::Acquire) == h {
            slot.pending_ov.store(0, Ordering::Relaxed);
            slot.pending_buf.store(0, Ordering::Relaxed);
            slot.pending_len.store(0, Ordering::Relaxed);
            slot.kind.store(kind_val, Ordering::Release);
            return;
        }
    }
    for slot in &SONY_HID_SLOTS {
        if slot
            .handle
            .compare_exchange(0, h, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
        {
            slot.pending_ov.store(0, Ordering::Relaxed);
            slot.pending_buf.store(0, Ordering::Relaxed);
            slot.pending_len.store(0, Ordering::Relaxed);
            slot.kind.store(kind_val, Ordering::Release);
            if !SONY_HID_LOGGED.swap(true, Ordering::AcqRel) {
                proxy_log(&format!(
                    "[M0 Mod Menu] Tracking native Sony {} HID handle — controller D-Pad/Phone isolation active.",
                    if is_dualsense { "DualSense" } else { "DualShock 4" }
                ));
            }
            return;
        }
    }
}

fn unregister_sony_hid_handle(h: usize) {
    if h == 0 {
        return;
    }
    for slot in &SONY_HID_SLOTS {
        if slot.handle.load(Ordering::Acquire) == h {
            slot.kind.store(0, Ordering::Release);
            slot.pending_ov.store(0, Ordering::Relaxed);
            slot.pending_buf.store(0, Ordering::Relaxed);
            slot.pending_len.store(0, Ordering::Relaxed);
            slot.handle.store(0, Ordering::Release);
        }
    }
}

type GetAsyncKeyStateFn = unsafe extern "system" fn(i32) -> i16;
type GetKeyStateFn = unsafe extern "system" fn(i32) -> i16;
type GetKeyboardStateFn = unsafe extern "system" fn(*mut u8) -> i32;
type GetRawInputDataFn = unsafe extern "system" fn(
    windows_sys::Win32::UI::Input::HRAWINPUT,
    u32,
    *mut c_void,
    *mut u32,
    u32,
) -> u32;
type SetWindowLongPtrWFn = unsafe extern "system" fn(HWND, i32, isize) -> isize;
type GetWindowLongPtrWFn = unsafe extern "system" fn(HWND, i32) -> isize;
type GetProcAddressFn = unsafe extern "system" fn(*mut c_void, *const u8) -> *const c_void;
type SdlGetGamepadButtonFn = unsafe extern "system" fn(*mut c_void, i32) -> u8;
type SdlGetGamepadAxisFn = unsafe extern "system" fn(*mut c_void, i32) -> i16;
type SdlGetKeyboardStateFn = unsafe extern "system" fn(*mut i32) -> *const u8;
type CreateFileWFn = unsafe extern "system" fn(
    *const u16,
    u32,
    u32,
    *const c_void,
    u32,
    u32,
    *mut c_void,
) -> *mut c_void;
type ReadFileFn =
    unsafe extern "system" fn(*mut c_void, *mut c_void, u32, *mut u32, *mut c_void) -> i32;
type GetOverlappedResultFn =
    unsafe extern "system" fn(*mut c_void, *mut c_void, *mut u32, i32) -> i32;
type GetOverlappedResultExFn =
    unsafe extern "system" fn(*mut c_void, *mut c_void, *mut u32, u32, i32) -> i32;
type CloseHandleFn = unsafe extern "system" fn(*mut c_void) -> i32;

#[repr(C)]
#[derive(Clone, Copy)]
struct XInputGamepadRaw {
    w_buttons: u16,
    b_left_trigger: u8,
    b_right_trigger: u8,
    s_thumb_lx: i16,
    s_thumb_ly: i16,
    s_thumb_rx: i16,
    s_thumb_ry: i16,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct XInputStateRaw {
    dw_packet_number: u32,
    gamepad: XInputGamepadRaw,
}

type XInputGetStateFn = unsafe extern "system" fn(u32, *mut XInputStateRaw) -> u32;

unsafe extern "system" fn hook_get_async_key_state(vk: i32) -> i16 {
    if vk >= 0 && m0_mod_menu::should_block_game_vk(vk as u32) {
        return 0;
    }
    let orig_ptr = ORIG_GET_ASYNC_KEY_STATE.load(Ordering::Acquire);
    if orig_ptr == 0 {
        return 0;
    }
    let orig: GetAsyncKeyStateFn = unsafe { std::mem::transmute(orig_ptr) };
    unsafe { orig(vk) }
}

unsafe extern "system" fn hook_get_key_state(vk: i32) -> i16 {
    if vk >= 0 && m0_mod_menu::should_block_game_vk(vk as u32) {
        return 0;
    }
    let orig_ptr = ORIG_GET_KEY_STATE.load(Ordering::Acquire);
    if orig_ptr == 0 {
        return 0;
    }
    let orig: GetKeyStateFn = unsafe { std::mem::transmute(orig_ptr) };
    unsafe { orig(vk) }
}

unsafe extern "system" fn hook_get_keyboard_state(lp_key_state: *mut u8) -> i32 {
    let orig_ptr = ORIG_GET_KEYBOARD_STATE.load(Ordering::Acquire);
    if orig_ptr == 0 {
        return 0;
    }
    let orig: GetKeyboardStateFn = unsafe { std::mem::transmute(orig_ptr) };
    let ok = unsafe { orig(lp_key_state) };
    if ok != 0 && !lp_key_state.is_null() {
        for vk in 0u32..256u32 {
            if m0_mod_menu::should_block_game_vk(vk) {
                unsafe {
                    let slot = lp_key_state.add(vk as usize);
                    if matches!(vk, 0x14 | 0x90 | 0x91) {
                        // Preserve toggle-state bit (0x01) for CapsLock / NumLock / ScrollLock.
                        *slot &= !0x80;
                    } else {
                        *slot = 0;
                    }
                }
            }
        }
    }
    ok
}

unsafe extern "system" fn hook_get_raw_input_data(
    h_raw_input: windows_sys::Win32::UI::Input::HRAWINPUT,
    ui_command: u32,
    p_data: *mut c_void,
    pcb_size: *mut u32,
    cb_size_header: u32,
) -> u32 {
    let orig_ptr = ORIG_GET_RAW_INPUT_DATA.load(Ordering::Acquire);
    if orig_ptr == 0 {
        return u32::MAX;
    }
    let orig: GetRawInputDataFn = unsafe { std::mem::transmute(orig_ptr) };
    let res = unsafe { orig(h_raw_input, ui_command, p_data, pcb_size, cb_size_header) };
    use windows_sys::Win32::UI::Input::{
        RAWINPUT, RAWINPUTHEADER, RAWKEYBOARD, RAWMOUSE, RID_INPUT, RIM_TYPEKEYBOARD,
        RIM_TYPEMOUSE,
    };
    if res != u32::MAX
        && res >= cb_size_header
        && !p_data.is_null()
        && ui_command == RID_INPUT
        && (res as usize) >= std::mem::size_of::<RAWINPUTHEADER>()
    {
        let raw = unsafe { &mut *(p_data as *mut RAWINPUT) };
        if raw.header.dwType == RIM_TYPEMOUSE
            && m0_mod_menu::is_menu_open()
            && (res as usize)
                >= std::mem::size_of::<RAWINPUTHEADER>() + std::mem::size_of::<RAWMOUSE>()
        {
            raw.data.mouse.lLastX = 0;
            raw.data.mouse.lLastY = 0;
            raw.data.mouse.Anonymous.Anonymous.usButtonFlags = 0;
            raw.data.mouse.Anonymous.Anonymous.usButtonData = 0;
            raw.data.mouse.ulRawButtons = 0;
        } else if raw.header.dwType == RIM_TYPEKEYBOARD
            && (res as usize)
                >= std::mem::size_of::<RAWINPUTHEADER>() + std::mem::size_of::<RAWKEYBOARD>()
        {
            let vk = unsafe { raw.data.keyboard.VKey } as u32;
            if m0_mod_menu::should_block_game_vk(vk) {
                raw.data.keyboard.VKey = 0;
                raw.data.keyboard.MakeCode = 0;
                raw.data.keyboard.Message = 0;
                raw.data.keyboard.Flags = 0;
            }
        }
    }
    res
}

unsafe extern "system" fn hook_set_window_long_ptr_w(
    hwnd: HWND,
    index: i32,
    new_val: isize,
) -> isize {
    let self_proc = subclassed_wndproc as *const () as isize;
    if index == GWLP_WNDPROC && new_val != 0 && new_val != self_proc {
        let key = hwnd as usize;
        if let Ok(mut map) = orig_wndprocs().lock()
            && let Some(slot) = map.get_mut(&key)
        {
            let prev = *slot;
            if new_val != prev {
                *slot = new_val;
                if FAST_WNDPROC_HWND.load(Ordering::Acquire) == key {
                    FAST_WNDPROC_FN.store(new_val as usize, Ordering::Release);
                }
            }
            return prev;
        }
    }
    let orig_ptr = ORIG_SET_WINDOW_LONG_PTR_W.load(Ordering::Acquire);
    if orig_ptr == 0 {
        return 0;
    }
    let orig: SetWindowLongPtrWFn = unsafe { std::mem::transmute(orig_ptr) };
    unsafe { orig(hwnd, index, new_val) }
}

unsafe extern "system" fn hook_get_window_long_ptr_w(hwnd: HWND, index: i32) -> isize {
    if index == GWLP_WNDPROC {
        let key = hwnd as usize;
        if FAST_WNDPROC_HWND.load(Ordering::Acquire) == key {
            let cached = FAST_WNDPROC_FN.load(Ordering::Relaxed);
            if cached != 0 {
                return cached as isize;
            }
        }
        if let Ok(map) = orig_wndprocs().lock()
            && let Some(&prev) = map.get(&key)
        {
            return prev;
        }
    }
    let orig_ptr = ORIG_GET_WINDOW_LONG_PTR_W.load(Ordering::Acquire);
    if orig_ptr == 0 {
        return 0;
    }
    let orig: GetWindowLongPtrWFn = unsafe { std::mem::transmute(orig_ptr) };
    unsafe { orig(hwnd, index) }
}

unsafe extern "system" fn hook_xinput_get_state(
    dw_user_index: u32,
    p_state: *mut XInputStateRaw,
) -> u32 {
    let orig_ptr = ORIG_XINPUT_GET_STATE.load(Ordering::Acquire);
    if orig_ptr == 0 {
        return 1167; // ERROR_DEVICE_NOT_CONNECTED
    }
    let orig: XInputGetStateFn = unsafe { std::mem::transmute(orig_ptr) };
    let res = unsafe { orig(dw_user_index, p_state) };
    if res == 0 && !p_state.is_null() {
        let mask = m0_mod_menu::xinput_suppress_mask();
        // Full pad isolation while the menu is open or full mask is active: zero buttons,
        // triggers and sticks so gameplay input cannot leak through.
        if m0_mod_menu::is_menu_open() || mask == 0xFFFF {
            unsafe {
                (*p_state).gamepad.w_buttons = 0;
                (*p_state).gamepad.b_left_trigger = 0;
                (*p_state).gamepad.b_right_trigger = 0;
                (*p_state).gamepad.s_thumb_lx = 0;
                (*p_state).gamepad.s_thumb_ly = 0;
                (*p_state).gamepad.s_thumb_rx = 0;
                (*p_state).gamepad.s_thumb_ry = 0;
            }
            return res;
        }
        if mask != 0 {
            unsafe {
                (*p_state).gamepad.w_buttons &= !mask;
            }
        }
    }
    res
}

unsafe extern "system" fn hook_xinput_get_state_ex(
    dw_user_index: u32,
    p_state: *mut XInputStateRaw,
) -> u32 {
    let orig_ptr = ORIG_XINPUT_GET_STATE_EX.load(Ordering::Acquire);
    if orig_ptr == 0 {
        return 1167; // ERROR_DEVICE_NOT_CONNECTED
    }
    let orig: XInputGetStateFn = unsafe { std::mem::transmute(orig_ptr) };
    let res = unsafe { orig(dw_user_index, p_state) };
    if res == 0 && !p_state.is_null() {
        let mask = m0_mod_menu::xinput_suppress_mask();
        // Full pad isolation while the menu is open or full mask is active: zero buttons,
        // triggers and sticks so gameplay input cannot leak through.
        if m0_mod_menu::is_menu_open() || mask == 0xFFFF {
            unsafe {
                (*p_state).gamepad.w_buttons = 0;
                (*p_state).gamepad.b_left_trigger = 0;
                (*p_state).gamepad.b_right_trigger = 0;
                (*p_state).gamepad.s_thumb_lx = 0;
                (*p_state).gamepad.s_thumb_ly = 0;
                (*p_state).gamepad.s_thumb_rx = 0;
                (*p_state).gamepad.s_thumb_ry = 0;
            }
            return res;
        }
        if mask != 0 {
            unsafe {
                (*p_state).gamepad.w_buttons &= !mask;
            }
        }
    }
    res
}

unsafe extern "system" fn hook_sdl_get_gamepad_button(gamepad: *mut c_void, button: i32) -> u8 {
    if m0_mod_menu::should_block_sdl_gamepad_button(button) {
        return 0;
    }
    let orig_ptr = ORIG_SDL_GET_GAMEPAD_BUTTON.load(Ordering::Acquire);
    if orig_ptr == 0 {
        return 0;
    }
    let orig: SdlGetGamepadButtonFn = unsafe { std::mem::transmute(orig_ptr) };
    unsafe { orig(gamepad, button) }
}

unsafe extern "system" fn hook_sdl_get_gamepad_axis(gamepad: *mut c_void, axis: i32) -> i16 {
    if m0_mod_menu::is_menu_open() || m0_mod_menu::xinput_suppress_mask() == 0xFFFF {
        return 0;
    }
    let orig_ptr = ORIG_SDL_GET_GAMEPAD_AXIS.load(Ordering::Acquire);
    if orig_ptr == 0 {
        return 0;
    }
    let orig: SdlGetGamepadAxisFn = unsafe { std::mem::transmute(orig_ptr) };
    unsafe { orig(gamepad, axis) }
}

unsafe extern "system" fn hook_sdl_get_keyboard_state(numkeys: *mut i32) -> *const u8 {
    let orig_ptr = ORIG_SDL_GET_KEYBOARD_STATE.load(Ordering::Acquire);
    if orig_ptr == 0 {
        if !numkeys.is_null() {
            unsafe {
                *numkeys = 512;
            }
        }
        return ZERO_SDL_KEYS.as_ptr();
    }
    let orig: SdlGetKeyboardStateFn = unsafe { std::mem::transmute(orig_ptr) };
    let res = unsafe { orig(numkeys) };
    if m0_mod_menu::should_block_sdl_keyboard() {
        let len_ok = numkeys.is_null() || unsafe { *numkeys >= 0 && (*numkeys as usize) <= ZERO_SDL_KEYS.len() };
        if len_ok {
            return ZERO_SDL_KEYS.as_ptr();
        }
    }
    res
}

#[inline]
unsafe fn cstr_eq_bounded(ptr: *const u8, expected: &[u8]) -> bool {
    for (i, &b) in expected.iter().enumerate() {
        let ch = unsafe { *ptr.add(i) };
        if ch != b {
            return false;
        }
    }
    unsafe { *ptr.add(expected.len()) == 0 }
}

unsafe extern "system" fn hook_get_proc_address(
    h_module: *mut c_void,
    lp_proc_name: *const u8,
) -> *const c_void {
    let orig_ptr = ORIG_GET_PROC_ADDRESS.load(Ordering::Acquire);
    if orig_ptr == 0 {
        return std::ptr::null();
    }
    let orig: GetProcAddressFn = unsafe { std::mem::transmute(orig_ptr) };
    let res = unsafe { orig(h_module, lp_proc_name) };
    if res.is_null() {
        return res;
    }
    if (lp_proc_name as usize) <= 0xFFFF {
        let ord = lp_proc_name as u16;
        if let Some(kind) = classify_xinput_import(None, Some(ord))
            && !h_module.is_null()
        {
            const XINPUT14_W: &[u16] = &[
                b'x' as u16, b'i' as u16, b'n' as u16, b'p' as u16, b'u' as u16, b't' as u16,
                b'1' as u16, b'_' as u16, b'4' as u16, b'.' as u16, b'd' as u16, b'l' as u16,
                b'l' as u16, 0,
            ];
            const XINPUT13_W: &[u16] = &[
                b'x' as u16, b'i' as u16, b'n' as u16, b'p' as u16, b'u' as u16, b't' as u16,
                b'1' as u16, b'_' as u16, b'3' as u16, b'.' as u16, b'd' as u16, b'l' as u16,
                b'l' as u16, 0,
            ];
            const XINPUT910_W: &[u16] = &[
                b'x' as u16, b'i' as u16, b'n' as u16, b'p' as u16, b'u' as u16, b't' as u16,
                b'9' as u16, b'_' as u16, b'1' as u16, b'_' as u16, b'0' as u16, b'.' as u16,
                b'd' as u16, b'l' as u16, b'l' as u16, 0,
            ];
            let h14 = unsafe { GetModuleHandleW(XINPUT14_W.as_ptr()) };
            let h13 = unsafe { GetModuleHandleW(XINPUT13_W.as_ptr()) };
            let h910 = unsafe { GetModuleHandleW(XINPUT910_W.as_ptr()) };
            let is_14_or_13 = (!h14.is_null() && h14 == h_module) || (!h13.is_null() && h13 == h_module);
            let is_any_xinput = is_14_or_13 || (!h910.is_null() && h910 == h_module);
            match kind {
                XInputImportKind::GetState if is_any_xinput => {
                    let hook_addr = hook_xinput_get_state as *const () as usize;
                    if (res as usize) != hook_addr {
                        let _ = ORIG_XINPUT_GET_STATE.compare_exchange(
                            0,
                            res as usize,
                            Ordering::AcqRel,
                            Ordering::Acquire,
                        );
                        return hook_addr as *const c_void;
                    }
                }
                XInputImportKind::GetStateEx if is_14_or_13 => {
                    let hook_addr = hook_xinput_get_state_ex as *const () as usize;
                    if (res as usize) != hook_addr {
                        let _ = ORIG_XINPUT_GET_STATE_EX.compare_exchange(
                            0,
                            res as usize,
                            Ordering::AcqRel,
                            Ordering::Acquire,
                        );
                        return hook_addr as *const c_void;
                    }
                }
                _ => {}
            }
        }
        return res;
    }
    let first = unsafe { *lp_proc_name };
    if first == b'S' {
        if unsafe { cstr_eq_bounded(lp_proc_name, b"SDL_GetGamepadButton") } {
            let hook_addr = hook_sdl_get_gamepad_button as *const () as usize;
            if (res as usize) != hook_addr {
                let _ = ORIG_SDL_GET_GAMEPAD_BUTTON.compare_exchange(
                    0,
                    res as usize,
                    Ordering::AcqRel,
                    Ordering::Acquire,
                );
                if !SDL_HOOK_LOGGED.swap(true, Ordering::AcqRel) {
                    proxy_log("[M0 Mod Menu] Hooked SDL3!SDL_GetGamepadButton via GetProcAddress — controller D-Pad/Phone isolation active.");
                }
                return hook_addr as *const c_void;
            }
        } else if unsafe { cstr_eq_bounded(lp_proc_name, b"SDL_GetGamepadAxis") } {
            let hook_addr = hook_sdl_get_gamepad_axis as *const () as usize;
            if (res as usize) != hook_addr {
                let _ = ORIG_SDL_GET_GAMEPAD_AXIS.compare_exchange(
                    0,
                    res as usize,
                    Ordering::AcqRel,
                    Ordering::Acquire,
                );
                return hook_addr as *const c_void;
            }
        } else if unsafe { cstr_eq_bounded(lp_proc_name, b"SDL_GetKeyboardState") } {
            let hook_addr = hook_sdl_get_keyboard_state as *const () as usize;
            if (res as usize) != hook_addr {
                let _ = ORIG_SDL_GET_KEYBOARD_STATE.compare_exchange(
                    0,
                    res as usize,
                    Ordering::AcqRel,
                    Ordering::Acquire,
                );
                return hook_addr as *const c_void;
            }
        }
    } else if first == b'X' && unsafe { cstr_eq_bounded(lp_proc_name, b"XInputGetState") } {
        let hook_addr = hook_xinput_get_state as *const () as usize;
        if (res as usize) != hook_addr {
            let _ = ORIG_XINPUT_GET_STATE.compare_exchange(
                0,
                res as usize,
                Ordering::AcqRel,
                Ordering::Acquire,
            );
            return hook_addr as *const c_void;
        }
    }
    res
}

unsafe extern "system" fn hook_create_file_w(
    lp_file_name: *const u16,
    dw_desired_access: u32,
    dw_share_mode: u32,
    lp_security_attributes: *const c_void,
    dw_creation_disposition: u32,
    dw_flags_and_attributes: u32,
    h_template_file: *mut c_void,
) -> *mut c_void {
    let orig_ptr = ORIG_CREATE_FILE_W.load(Ordering::Acquire);
    if orig_ptr == 0 {
        return (-1isize) as *mut c_void;
    }
    let orig: CreateFileWFn = unsafe { std::mem::transmute(orig_ptr) };
    let h = unsafe {
        orig(
            lp_file_name,
            dw_desired_access,
            dw_share_mode,
            lp_security_attributes,
            dw_creation_disposition,
            dw_flags_and_attributes,
            h_template_file,
        )
    };
    let invalid = (-1isize) as *mut c_void;
    if !h.is_null() && h != invalid && !lp_file_name.is_null() {
        // Fast prefix check for `\\?\hid#` (case-insensitive) before scanning full path.
        let prefix = b"\\\\?\\hid#";
        let mut maybe_hid = true;
        for (i, &b) in prefix.iter().enumerate() {
            let cu = unsafe { *lp_file_name.add(i) };
            if cu == 0 || cu > 0x7F || !(cu as u8).eq_ignore_ascii_case(&b) {
                maybe_hid = false;
                break;
            }
        }
        if maybe_hid {
            let mut len = 8usize;
            while len < 260 && unsafe { *lp_file_name.add(len) } != 0 {
                len += 1;
            }
            let slice = unsafe { std::slice::from_raw_parts(lp_file_name, len) };
            if let Some(is_dualsense) =
                m0_mod_menu::gamepad::classify_sony_hid_device_path_w(slice)
            {
                register_sony_hid_handle(h as usize, is_dualsense);
            }
        }
    }
    h
}

unsafe extern "system" fn hook_read_file(
    h_file: *mut c_void,
    lp_buffer: *mut c_void,
    n_bytes_to_read: u32,
    lp_bytes_read: *mut u32,
    lp_overlapped: *mut c_void,
) -> i32 {
    let orig_ptr = ORIG_READ_FILE.load(Ordering::Acquire);
    if orig_ptr == 0 {
        return 0;
    }
    let orig: ReadFileFn = unsafe { std::mem::transmute(orig_ptr) };
    let Some(slot) = find_sony_hid_slot(h_file as usize) else {
        return unsafe { orig(h_file, lp_buffer, n_bytes_to_read, lp_bytes_read, lp_overlapped) };
    };
    let is_dualsense = slot.kind.load(Ordering::Relaxed) == 2;
    if !lp_overlapped.is_null() && !lp_buffer.is_null() {
        slot.pending_buf.store(lp_buffer as usize, Ordering::Relaxed);
        slot.pending_len.store(n_bytes_to_read as usize, Ordering::Relaxed);
        slot.pending_ov.store(lp_overlapped as usize, Ordering::Release);
    }
    let ok = unsafe { orig(h_file, lp_buffer, n_bytes_to_read, lp_bytes_read, lp_overlapped) };
    if ok != 0 && !lp_buffer.is_null() {
        if !lp_overlapped.is_null() {
            slot.pending_ov.store(0, Ordering::Release);
        }
        let actual = if !lp_bytes_read.is_null() {
            unsafe { *lp_bytes_read as usize }
        } else {
            0
        }
        .min(n_bytes_to_read as usize);
        let mask = m0_mod_menu::xinput_suppress_mask();
        if actual >= 10 && mask != 0 {
            let slice = unsafe { std::slice::from_raw_parts_mut(lp_buffer as *mut u8, actual) };
            let _ = m0_mod_menu::gamepad::mask_sony_hid_report_in_place(slice, is_dualsense, mask);
        }
    }
    ok
}

#[inline]
unsafe fn maybe_mask_completed_sony_overlapped(
    h_file: *mut c_void,
    lp_overlapped: *mut c_void,
    lp_bytes_transferred: *mut u32,
) {
    if lp_overlapped.is_null() || lp_bytes_transferred.is_null() {
        return;
    }
    let Some(slot) = find_sony_hid_slot(h_file as usize) else {
        return;
    };
    if slot.pending_ov.load(Ordering::Acquire) != (lp_overlapped as usize) {
        return;
    }
    let buf_ptr = slot.pending_buf.load(Ordering::Relaxed) as *mut u8;
    let buf_cap = slot.pending_len.load(Ordering::Relaxed);
    let is_dualsense = slot.kind.load(Ordering::Relaxed) == 2;
    slot.pending_ov.store(0, Ordering::Release);
    let mask = m0_mod_menu::xinput_suppress_mask();
    if buf_ptr.is_null() || mask == 0 {
        return;
    }
    let actual = unsafe { *lp_bytes_transferred as usize }.min(buf_cap);
    if actual >= 10 {
        let slice = unsafe { std::slice::from_raw_parts_mut(buf_ptr, actual) };
        let _ = m0_mod_menu::gamepad::mask_sony_hid_report_in_place(slice, is_dualsense, mask);
    }
}

unsafe extern "system" fn hook_get_overlapped_result(
    h_file: *mut c_void,
    lp_overlapped: *mut c_void,
    lp_bytes_transferred: *mut u32,
    b_wait: i32,
) -> i32 {
    let orig_ptr = ORIG_GET_OVERLAPPED_RESULT.load(Ordering::Acquire);
    if orig_ptr == 0 {
        return 0;
    }
    let orig: GetOverlappedResultFn = unsafe { std::mem::transmute(orig_ptr) };
    let ok = unsafe { orig(h_file, lp_overlapped, lp_bytes_transferred, b_wait) };
    if ok != 0 {
        unsafe { maybe_mask_completed_sony_overlapped(h_file, lp_overlapped, lp_bytes_transferred) };
    }
    ok
}

unsafe extern "system" fn hook_get_overlapped_result_ex(
    h_file: *mut c_void,
    lp_overlapped: *mut c_void,
    lp_bytes_transferred: *mut u32,
    dw_milliseconds: u32,
    b_alertable: i32,
) -> i32 {
    let orig_ptr = ORIG_GET_OVERLAPPED_RESULT_EX.load(Ordering::Acquire);
    if orig_ptr == 0 {
        return 0;
    }
    let orig: GetOverlappedResultExFn = unsafe { std::mem::transmute(orig_ptr) };
    let ok = unsafe {
        orig(
            h_file,
            lp_overlapped,
            lp_bytes_transferred,
            dw_milliseconds,
            b_alertable,
        )
    };
    if ok != 0 {
        unsafe { maybe_mask_completed_sony_overlapped(h_file, lp_overlapped, lp_bytes_transferred) };
    }
    ok
}

unsafe extern "system" fn hook_close_handle(h_object: *mut c_void) -> i32 {
    unregister_sony_hid_handle(h_object as usize);
    let orig_ptr = ORIG_CLOSE_HANDLE.load(Ordering::Acquire);
    if orig_ptr == 0 {
        return 0;
    }
    let orig: CloseHandleFn = unsafe { std::mem::transmute(orig_ptr) };
    unsafe { orig(h_object) }
}

#[repr(C)]
#[derive(Clone, Copy)]
struct ImageImportDescriptor {
    original_first_thunk: u32,
    time_date_stamp: u32,
    forwarder_chain: u32,
    name: u32,
    first_thunk: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct ImageDelayloadDescriptor {
    attributes: u32,
    dll_name_rva: u32,
    module_handle_rva: u32,
    import_address_table_rva: u32,
    import_name_table_rva: u32,
    bound_import_address_table_rva: u32,
    unload_information_table_rva: u32,
    time_date_stamp: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum XInputImportKind {
    GetState,
    GetStateEx,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SdlInputImportKind {
    GetGamepadButton,
    GetGamepadAxis,
    GetKeyboardState,
}

#[inline]
fn is_xinput_dll_name(lower_dll: &str) -> bool {
    matches!(
        lower_dll,
        "xinput1_4.dll" | "xinput1_3.dll" | "xinput9_1_0.dll"
    )
}

#[inline]
fn classify_xinput_import(name: Option<&str>, ordinal: Option<u16>) -> Option<XInputImportKind> {
    match (name, ordinal) {
        (Some("XInputGetState"), _) | (_, Some(2)) => Some(XInputImportKind::GetState),
        (Some("XInputGetStateEx"), _) | (_, Some(100)) => Some(XInputImportKind::GetStateEx),
        _ => None,
    }
}

#[inline]
fn classify_sdl_input_import(name: &str) -> Option<SdlInputImportKind> {
    match name {
        "SDL_GetGamepadButton" => Some(SdlInputImportKind::GetGamepadButton),
        "SDL_GetGamepadAxis" => Some(SdlInputImportKind::GetGamepadAxis),
        "SDL_GetKeyboardState" => Some(SdlInputImportKind::GetKeyboardState),
        _ => None,
    }
}

unsafe fn patch_iat_slot_with_orig(
    slot: *mut usize,
    orig_store: &AtomicUsize,
    real_orig: usize,
    replacement: usize,
) -> bool {
    if real_orig == 0 || real_orig == replacement {
        return false;
    }
    let _ = orig_store.compare_exchange(0, real_orig, Ordering::AcqRel, Ordering::Acquire);
    let cur = unsafe { *slot };
    if cur == replacement {
        return true;
    }
    let mut old_prot = 0u32;
    if unsafe {
        VirtualProtect(
            slot.cast(),
            std::mem::size_of::<usize>(),
            PAGE_READWRITE,
            &mut old_prot,
        )
    } == 0
    {
        return false;
    }
    unsafe {
        std::ptr::write_volatile(slot, replacement);
        let mut tmp = 0u32;
        let _ = VirtualProtect(slot.cast(), std::mem::size_of::<usize>(), old_prot, &mut tmp);
    }
    true
}

unsafe fn read_cstr_ascii(ptr: *const u8) -> String {
    if ptr.is_null() {
        return String::new();
    }
    let mut len = 0usize;
    while len < 260 && unsafe { *ptr.add(len) } != 0 {
        len += 1;
    }
    let bytes = unsafe { std::slice::from_raw_parts(ptr, len) };
    String::from_utf8_lossy(bytes).into_owned()
}

unsafe fn patch_iat_slot(slot: *mut usize, orig_store: &AtomicUsize, replacement: usize) -> bool {
    let cur = unsafe { *slot };
    if cur == 0 || cur == replacement {
        return cur == replacement;
    }
    let _ = orig_store.compare_exchange(0, cur, Ordering::AcqRel, Ordering::Acquire);
    let mut old_prot = 0u32;
    if unsafe {
        VirtualProtect(
            slot.cast(),
            std::mem::size_of::<usize>(),
            PAGE_READWRITE,
            &mut old_prot,
        )
    } == 0
    {
        return false;
    }
    unsafe {
        std::ptr::write_volatile(slot, replacement);
        let mut tmp = 0u32;
        let _ = VirtualProtect(slot.cast(), std::mem::size_of::<usize>(), old_prot, &mut tmp);
    }
    true
}

/// Only patch `user32.dll` input APIs (`GetAsyncKeyState`, `GetKeyState`, `GetKeyboardState`,
/// `GetRawInputData`, `SetWindowLongPtrW`, `GetWindowLongPtrW`) inside the main host executable,
/// NEVER inside `SDL3.dll` (where hooking `user32!GetRawInputData`/`GetKeyboardState` breaks SDL3's
/// internal input pump; `SDL3.dll` only needs Sony HID + XInput hooks for DS4/DualSense isolation).
#[inline]
fn should_patch_user32_iat_for_module(is_main_exe: bool) -> bool {
    is_main_exe
}

fn patch_module_input_iat(hmod: usize, is_main_exe: bool) {
    if hmod == 0 {
        return;
    }
    unsafe {
        // Validate DOS ("MZ") and PE32+ ("PE\0\0", 0x20B) headers before walking imports.
        if *(hmod as *const u16) != 0x5A4D {
            return;
        }
        let e_lfanew = *((hmod + 0x3C) as *const i32);
        if e_lfanew <= 0 || e_lfanew > 0x10_0000 {
            return;
        }
        let nt = hmod + e_lfanew as usize;
        if *(nt as *const u32) != 0x0000_4550 {
            return;
        }
        let opt = nt + 24;
        if *(opt as *const u16) != 0x020B {
            return;
        }
        let import_rva = *((opt + 120) as *const u32) as usize;
        let import_size = *((opt + 124) as *const u32) as usize;
        if import_rva == 0 || import_size < std::mem::size_of::<ImageImportDescriptor>() {
            return;
        }

        let mut hooked_gaks = false;
        let mut hooked_gks = false;
        let mut hooked_gkbs = false;
        let mut hooked_raw = false;
        let mut hooked_swlp = false;
        let mut hooked_gwlp = false;
        let mut hooked_xinput = false;
        let mut hooked_xinput_ex = false;
        let mut hooked_sdl_btn = false;
        let mut hooked_sdl_axis = false;
        let mut hooked_sdl_keys = false;
        let mut hooked_gpa = false;
        let mut hooked_cfw = false;
        let mut hooked_rf = false;
        let mut hooked_gor = false;
        let mut hooked_gorex = false;
        let mut hooked_ch = false;

        let mut desc = (hmod + import_rva) as *const ImageImportDescriptor;
        let mut desc_off = 0usize;
        while desc_off + std::mem::size_of::<ImageImportDescriptor>() <= import_size
            && (*desc).name != 0
            && (*desc).first_thunk != 0
        {
            let dll = read_cstr_ascii((hmod + (*desc).name as usize) as *const u8)
                .to_ascii_lowercase();
            let is_user32 = dll == "user32.dll" && should_patch_user32_iat_for_module(is_main_exe);
            let is_xinput = is_xinput_dll_name(&dll);
            let is_sdl3 = dll == "sdl3.dll";
            let is_kernel32 = dll == "kernel32.dll"
                || dll.starts_with("api-ms-win-core-libraryloader-")
                || dll.starts_with("api-ms-win-core-file-")
                || dll.starts_with("api-ms-win-core-io-")
                || dll.starts_with("api-ms-win-core-handle-");
            if is_user32 || is_xinput || is_sdl3 || is_kernel32 {
                // Never fall back to `first_thunk` at runtime — its entries are already resolved
                // function addresses, not name RVAs!
                if (*desc).original_first_thunk == 0 {
                    desc = desc.add(1);
                    desc_off += std::mem::size_of::<ImageImportDescriptor>();
                    continue;
                }
                let oft_rva = (*desc).original_first_thunk as usize;
                let mut orig_thunk = (hmod + oft_rva) as *const u64;
                let mut iat_thunk = (hmod + (*desc).first_thunk as usize) as *mut usize;
                while *orig_thunk != 0 && *iat_thunk != 0 {
                    if (*orig_thunk & (1u64 << 63)) == 0 {
                        let name_rva = (*orig_thunk as usize) + 2;
                        let fn_name = read_cstr_ascii((hmod + name_rva) as *const u8);
                        if is_user32 {
                            match fn_name.as_str() {
                                "GetAsyncKeyState" => {
                                    hooked_gaks |= patch_iat_slot(
                                        iat_thunk,
                                        &ORIG_GET_ASYNC_KEY_STATE,
                                        hook_get_async_key_state as *const () as usize,
                                    );
                                }
                                "GetKeyState" => {
                                    hooked_gks |= patch_iat_slot(
                                        iat_thunk,
                                        &ORIG_GET_KEY_STATE,
                                        hook_get_key_state as *const () as usize,
                                    );
                                }
                                "GetKeyboardState" => {
                                    hooked_gkbs |= patch_iat_slot(
                                        iat_thunk,
                                        &ORIG_GET_KEYBOARD_STATE,
                                        hook_get_keyboard_state as *const () as usize,
                                    );
                                }
                                "GetRawInputData" => {
                                    hooked_raw |= patch_iat_slot(
                                        iat_thunk,
                                        &ORIG_GET_RAW_INPUT_DATA,
                                        hook_get_raw_input_data as *const () as usize,
                                    );
                                }
                                "SetWindowLongPtrW" if is_main_exe => {
                                    hooked_swlp |= patch_iat_slot(
                                        iat_thunk,
                                        &ORIG_SET_WINDOW_LONG_PTR_W,
                                        hook_set_window_long_ptr_w as *const () as usize,
                                    );
                                }
                                "GetWindowLongPtrW" if is_main_exe => {
                                    hooked_gwlp |= patch_iat_slot(
                                        iat_thunk,
                                        &ORIG_GET_WINDOW_LONG_PTR_W,
                                        hook_get_window_long_ptr_w as *const () as usize,
                                    );
                                }
                                _ => {}
                            }
                        } else if is_xinput {
                            match classify_xinput_import(Some(fn_name.as_str()), None) {
                                Some(XInputImportKind::GetState) => {
                                    hooked_xinput |= patch_iat_slot(
                                        iat_thunk,
                                        &ORIG_XINPUT_GET_STATE,
                                        hook_xinput_get_state as *const () as usize,
                                    );
                                }
                                Some(XInputImportKind::GetStateEx) => {
                                    hooked_xinput_ex |= patch_iat_slot(
                                        iat_thunk,
                                        &ORIG_XINPUT_GET_STATE_EX,
                                        hook_xinput_get_state_ex as *const () as usize,
                                    );
                                }
                                None => {}
                            }
                        } else if is_sdl3 {
                            match classify_sdl_input_import(fn_name.as_str()) {
                                Some(SdlInputImportKind::GetGamepadButton) => {
                                    hooked_sdl_btn |= patch_iat_slot(
                                        iat_thunk,
                                        &ORIG_SDL_GET_GAMEPAD_BUTTON,
                                        hook_sdl_get_gamepad_button as *const () as usize,
                                    );
                                }
                                Some(SdlInputImportKind::GetGamepadAxis) => {
                                    hooked_sdl_axis |= patch_iat_slot(
                                        iat_thunk,
                                        &ORIG_SDL_GET_GAMEPAD_AXIS,
                                        hook_sdl_get_gamepad_axis as *const () as usize,
                                    );
                                }
                                Some(SdlInputImportKind::GetKeyboardState) => {
                                    hooked_sdl_keys |= patch_iat_slot(
                                        iat_thunk,
                                        &ORIG_SDL_GET_KEYBOARD_STATE,
                                        hook_sdl_get_keyboard_state as *const () as usize,
                                    );
                                }
                                None => {}
                            }
                        } else if is_kernel32 {
                            match fn_name.as_str() {
                                "GetProcAddress" => {
                                    hooked_gpa |= patch_iat_slot(
                                        iat_thunk,
                                        &ORIG_GET_PROC_ADDRESS,
                                        hook_get_proc_address as *const () as usize,
                                    );
                                }
                                "CreateFileW" => {
                                    hooked_cfw |= patch_iat_slot(
                                        iat_thunk,
                                        &ORIG_CREATE_FILE_W,
                                        hook_create_file_w as *const () as usize,
                                    );
                                }
                                "ReadFile" => {
                                    hooked_rf |= patch_iat_slot(
                                        iat_thunk,
                                        &ORIG_READ_FILE,
                                        hook_read_file as *const () as usize,
                                    );
                                }
                                "GetOverlappedResult" => {
                                    hooked_gor |= patch_iat_slot(
                                        iat_thunk,
                                        &ORIG_GET_OVERLAPPED_RESULT,
                                        hook_get_overlapped_result as *const () as usize,
                                    );
                                }
                                "GetOverlappedResultEx" => {
                                    hooked_gorex |= patch_iat_slot(
                                        iat_thunk,
                                        &ORIG_GET_OVERLAPPED_RESULT_EX,
                                        hook_get_overlapped_result_ex as *const () as usize,
                                    );
                                }
                                "CloseHandle" => {
                                    hooked_ch |= patch_iat_slot(
                                        iat_thunk,
                                        &ORIG_CLOSE_HANDLE,
                                        hook_close_handle as *const () as usize,
                                    );
                                }
                                _ => {}
                            }
                        }
                    } else if is_xinput {
                        let ord = (*orig_thunk & 0xFFFF) as u16;
                        match classify_xinput_import(None, Some(ord)) {
                            Some(XInputImportKind::GetState) => {
                                hooked_xinput |= patch_iat_slot(
                                    iat_thunk,
                                    &ORIG_XINPUT_GET_STATE,
                                    hook_xinput_get_state as *const () as usize,
                                );
                            }
                            Some(XInputImportKind::GetStateEx) => {
                                hooked_xinput_ex |= patch_iat_slot(
                                    iat_thunk,
                                    &ORIG_XINPUT_GET_STATE_EX,
                                    hook_xinput_get_state_ex as *const () as usize,
                                );
                            }
                            None => {}
                        }
                    }
                    orig_thunk = orig_thunk.add(1);
                    iat_thunk = iat_thunk.add(1);
                }
            }
            desc = desc.add(1);
            desc_off += std::mem::size_of::<ImageImportDescriptor>();
        }
        let target = if is_main_exe { "exe" } else { "SDL3.dll" };
        proxy_log(&format!(
            "[M0 Mod Menu] Input isolation IAT hooks ({target}): GetAsyncKeyState={} GetKeyState={} GetKeyboardState={} GetRawInputData={} SetWindowLongPtrW={} GetWindowLongPtrW={} XInputGetState={} XInputGetStateEx={} SDL_Btn={} SDL_Axis={} SDL_Keys={} GetProcAddress={} CreateFileW={} ReadFile={} GetOverlappedResult={} GetOverlappedResultEx={} CloseHandle={}",
            hooked_gaks,
            hooked_gks,
            hooked_gkbs,
            hooked_raw,
            hooked_swlp,
            hooked_gwlp,
            hooked_xinput,
            hooked_xinput_ex,
            hooked_sdl_btn,
            hooked_sdl_axis,
            hooked_sdl_keys,
            hooked_gpa,
            hooked_cfw,
            hooked_rf,
            hooked_gor,
            hooked_gorex,
            hooked_ch
        ));
    }
}

/// Walks PE32+ Delay-Load Import Table (`DataDirectory[13]`, `opt + 216`) for `SDL3.dll` and
/// `xinput*.dll`. Never saves the unresolved delay-load IAT thunk into `ORIG_*` (calling
/// `__delayLoadHelper2` would overwrite our hook back to the real DLL export!); instead resolves
/// the real export directly via our own unhooked `GetProcAddress` once the DLL is loaded.
///
/// Returns `true` if any matching delay-load DLL is not yet loaded and should be retried later.
fn patch_module_delay_load_iat(hmod: usize) -> bool {
    if hmod == 0 {
        return false;
    }
    unsafe {
        if *(hmod as *const u16) != 0x5A4D {
            return false;
        }
        let e_lfanew = *((hmod + 0x3C) as *const i32);
        if e_lfanew <= 0 || e_lfanew > 0x10_0000 {
            return false;
        }
        let nt = hmod + e_lfanew as usize;
        if *(nt as *const u32) != 0x0000_4550 {
            return false;
        }
        let opt = nt + 24;
        if *(opt as *const u16) != 0x020B {
            return false;
        }
        let num_rva = *((opt + 108) as *const u32);
        if num_rva <= 13 {
            return false;
        }
        let delay_rva = *((opt + 216) as *const u32) as usize;
        let delay_size = *((opt + 220) as *const u32) as usize;
        let desc_size = std::mem::size_of::<ImageDelayloadDescriptor>();
        if delay_rva == 0 || delay_size < desc_size {
            return false;
        }

        let mut pending_unloaded = false;
        let mut newly_patched = false;
        let mut hooked_xinput = false;
        let mut hooked_xinput_ex = false;
        let mut hooked_sdl_btn = false;
        let mut hooked_sdl_axis = false;
        let mut hooked_sdl_keys = false;

        let mut desc = (hmod + delay_rva) as *const ImageDelayloadDescriptor;
        let mut off = 0usize;
        while off + desc_size <= delay_size && (*desc).dll_name_rva != 0 {
            let d = *desc;
            desc = desc.add(1);
            off += desc_size;

            // Standard MSVC x64 delay-load descriptors set `dlattrRva` (bit 0).
            if (d.attributes & 1) == 0
                || d.import_address_table_rva == 0
                || d.import_name_table_rva == 0
            {
                continue;
            }
            let dll_name_ptr = (hmod + d.dll_name_rva as usize) as *const u8;
            let dll = read_cstr_ascii(dll_name_ptr).to_ascii_lowercase();
            let is_sdl3 = dll == "sdl3.dll";
            let is_xinput = is_xinput_dll_name(&dll);
            if !is_sdl3 && !is_xinput {
                continue;
            }
            let target_hmod = GetModuleHandleA(dll_name_ptr);
            if target_hmod.is_null() {
                pending_unloaded = true;
                continue;
            }

            let mut int_thunk = (hmod + d.import_name_table_rva as usize) as *const u64;
            let mut iat_thunk = (hmod + d.import_address_table_rva as usize) as *mut usize;
            while *int_thunk != 0 && *iat_thunk != 0 {
                if (*int_thunk & (1u64 << 63)) == 0 {
                    let name_ptr = (hmod + (*int_thunk as usize) + 2) as *const u8;
                    let fn_name = read_cstr_ascii(name_ptr);
                    if is_sdl3 {
                        let target = match classify_sdl_input_import(fn_name.as_str()) {
                            Some(SdlInputImportKind::GetGamepadButton) => Some((
                                &ORIG_SDL_GET_GAMEPAD_BUTTON,
                                hook_sdl_get_gamepad_button as *const () as usize,
                                &mut hooked_sdl_btn,
                            )),
                            Some(SdlInputImportKind::GetGamepadAxis) => Some((
                                &ORIG_SDL_GET_GAMEPAD_AXIS,
                                hook_sdl_get_gamepad_axis as *const () as usize,
                                &mut hooked_sdl_axis,
                            )),
                            Some(SdlInputImportKind::GetKeyboardState) => Some((
                                &ORIG_SDL_GET_KEYBOARD_STATE,
                                hook_sdl_get_keyboard_state as *const () as usize,
                                &mut hooked_sdl_keys,
                            )),
                            None => None,
                        };
                        if let Some((orig_store, replacement, flag)) = target {
                            let real_orig = GetProcAddress(target_hmod, name_ptr)
                                .map_or(0, |f| f as usize);
                            if *iat_thunk != replacement
                                && patch_iat_slot_with_orig(
                                    iat_thunk,
                                    orig_store,
                                    real_orig,
                                    replacement,
                                )
                            {
                                *flag = true;
                                newly_patched = true;
                            }
                        }
                    } else if is_xinput {
                        let target = match classify_xinput_import(Some(fn_name.as_str()), None) {
                            Some(XInputImportKind::GetState) => Some((
                                &ORIG_XINPUT_GET_STATE,
                                hook_xinput_get_state as *const () as usize,
                                &mut hooked_xinput,
                            )),
                            Some(XInputImportKind::GetStateEx) => Some((
                                &ORIG_XINPUT_GET_STATE_EX,
                                hook_xinput_get_state_ex as *const () as usize,
                                &mut hooked_xinput_ex,
                            )),
                            None => None,
                        };
                        if let Some((orig_store, replacement, flag)) = target {
                            let real_orig = GetProcAddress(target_hmod, name_ptr)
                                .map_or(0, |f| f as usize);
                            if *iat_thunk != replacement
                                && patch_iat_slot_with_orig(
                                    iat_thunk,
                                    orig_store,
                                    real_orig,
                                    replacement,
                                )
                            {
                                *flag = true;
                                newly_patched = true;
                            }
                        }
                    }
                } else if is_xinput {
                    let ord = (*int_thunk & 0xFFFF) as u16;
                    let target = match classify_xinput_import(None, Some(ord)) {
                        Some(XInputImportKind::GetState) => Some((
                            &ORIG_XINPUT_GET_STATE,
                            hook_xinput_get_state as *const () as usize,
                            &mut hooked_xinput,
                        )),
                        Some(XInputImportKind::GetStateEx) => Some((
                            &ORIG_XINPUT_GET_STATE_EX,
                            hook_xinput_get_state_ex as *const () as usize,
                            &mut hooked_xinput_ex,
                        )),
                        None => None,
                    };
                    if let Some((orig_store, replacement, flag)) = target {
                        let real_orig =
                            GetProcAddress(target_hmod, (ord as usize) as *const u8)
                                .map_or(0, |f| f as usize);
                        if *iat_thunk != replacement
                            && patch_iat_slot_with_orig(
                                iat_thunk,
                                orig_store,
                                real_orig,
                                replacement,
                            )
                        {
                            *flag = true;
                            newly_patched = true;
                        }
                    }
                }
                int_thunk = int_thunk.add(1);
                iat_thunk = iat_thunk.add(1);
            }
        }

        if newly_patched {
            proxy_log(&format!(
                "[M0 Mod Menu] Input isolation Delay-Load IAT hooks (exe): XInputGetState={} XInputGetStateEx={} SDL_Btn={} SDL_Axis={} SDL_Keys={}",
                hooked_xinput, hooked_xinput_ex, hooked_sdl_btn, hooked_sdl_axis, hooked_sdl_keys
            ));
        }
        pending_unloaded
    }
}

fn try_patch_late_input_modules() {
    if !m0_mod_menu::input_hooks_enabled() {
        return;
    }
    if !SDL3_IAT_PATCHED.load(Ordering::Acquire) {
        const SDL3_W: &[u16] = &[
            b'S' as u16, b'D' as u16, b'L' as u16, b'3' as u16, b'.' as u16, b'd' as u16,
            b'l' as u16, b'l' as u16, 0,
        ];
        let sdl3 = unsafe { GetModuleHandleW(SDL3_W.as_ptr()) } as usize;
        if sdl3 != 0 && !SDL3_IAT_PATCHED.swap(true, Ordering::AcqRel) {
            patch_module_input_iat(sdl3, false);
        }
    }
    if !DELAY_IAT_ALL_DONE.load(Ordering::Acquire) {
        let main_hmod = unsafe { GetModuleHandleW(std::ptr::null()) } as usize;
        if !patch_module_delay_load_iat(main_hmod) {
            DELAY_IAT_ALL_DONE.store(true, Ordering::Release);
        }
    }
}

fn install_input_iat_hooks() {
    IAT_INPUT_HOOKED.call_once(|| {
        pin_self_module();
        if !m0_mod_menu::input_hooks_enabled() {
            proxy_log("[M0 Mod Menu] Input isolation IAT hooks disabled via M0Config.ini (input_hooks=0) — using polled input fallback.");
            return;
        }
        let hmod = unsafe { GetModuleHandleW(std::ptr::null()) } as usize;
        patch_module_input_iat(hmod, true);
    });
    try_patch_late_input_modules();
}

#[cfg(test)]
mod tests {
    use super::{
        SdlInputImportKind, XInputImportKind, classify_sdl_input_import, classify_xinput_import,
        compute_monotonic_deadline_ns, is_viable_game_swapchain_dims, is_xinput_dll_name,
        should_patch_user32_iat_for_module, should_restore_game_cursor_clip,
    };

    #[test]
    fn monotonic_fps_cap_deadline_avoids_drift_and_clamps_on_hitch() {
        let target = 16_666_667u64;
        // Cold first frame sets deadline = now + target without sleeping.
        let (dl0, next0) = compute_monotonic_deadline_ns(0, 0, 1_000_000_000, target);
        assert_eq!(dl0, 1_000_000_000);
        assert_eq!(next0, 1_000_000_000 + target);

        // Simulated WaitForSingleObject overshoot (+400us late on Frame 1): next deadline still
        // stays locked to previous exact deadline + target (zero cumulative drift!).
        let (dl1, next1) =
            compute_monotonic_deadline_ns(next0, target, next0 - 1_000_000, target);
        assert_eq!(dl1, next0);
        assert_eq!(next1, next0 + target);

        // Long hitch (> 1 full interval past deadline): clamps back to `now` so no burst catch-up.
        let hitch_now = next1 + target + 5_000_000;
        let (dl2, next2) = compute_monotonic_deadline_ns(next1, target, hitch_now, target);
        assert_eq!(dl2, hitch_now);
        assert_eq!(next2, hitch_now + target);
    }

    #[test]
    fn round12_swapchain_cursor_and_sdl3_user32_guards() {
        // Tiny/dummy probe swapchains (<320x240) must NEVER be subclassed or overwrite ACTIVE_HWND.
        assert!(!is_viable_game_swapchain_dims(2, 2));
        assert!(!is_viable_game_swapchain_dims(16, 16));
        assert!(!is_viable_game_swapchain_dims(319, 240));
        assert!(!is_viable_game_swapchain_dims(320, 239));
        assert!(is_viable_game_swapchain_dims(1039, 952));
        assert!(is_viable_game_swapchain_dims(1920, 1080));
        assert!(is_viable_game_swapchain_dims(2560, 1440));

        // Cursor clip restore requires visible, non-minimized, foreground, non-tiny game window.
        assert!(should_restore_game_cursor_clip(true, false, true, 1920, 1080));
        assert!(!should_restore_game_cursor_clip(false, false, true, 1920, 1080));
        assert!(!should_restore_game_cursor_clip(true, true, true, 1920, 1080));
        assert!(!should_restore_game_cursor_clip(true, false, false, 1920, 1080));
        assert!(!should_restore_game_cursor_clip(true, false, true, 0, 0));
        assert!(!should_restore_game_cursor_clip(true, false, true, 100, 100));

        // Only the main host exe gets user32 IAT hooks — never SDL3.dll!
        assert!(should_patch_user32_iat_for_module(true));
        assert!(!should_patch_user32_iat_for_module(false));
    }

    #[test]
    fn round14_proxy_never_calls_synchronous_cross_thread_get_window_text_or_send_message() {
        // `CreateSwapChainForHwnd` / `Present` run on GPU/Streamline threads while the HWND's UI
        // thread may be blocked waiting on init. Calling `GetWindowTextW` (sends synchronous
        // `WM_GETTEXT`) or `SendMessageW` causes an instant AB/BA deadlock -> 20s stall -> crash!
        let src = include_str!("lib.rs");
        let code_before_tests = src.split("#[cfg(test)]").next().unwrap_or(src);
        assert!(
            !code_before_tests.contains("GetWindowTextW(")
                && !code_before_tests.contains("GetWindowTextA(")
                && !code_before_tests.contains("SendMessageW(")
                && !code_before_tests.contains("SendMessageA("),
            "proxy/src/lib.rs must never call synchronous cross-thread GetWindowText/SendMessage APIs!"
        );
    }

    #[test]
    fn xinput_and_sdl_import_classification_matches_ordinals_and_names() {
        assert_eq!(
            classify_xinput_import(Some("XInputGetState"), None),
            Some(XInputImportKind::GetState)
        );
        assert_eq!(
            classify_xinput_import(None, Some(2)),
            Some(XInputImportKind::GetState)
        );
        assert_eq!(
            classify_xinput_import(Some("XInputGetStateEx"), None),
            Some(XInputImportKind::GetStateEx)
        );
        assert_eq!(
            classify_xinput_import(None, Some(100)),
            Some(XInputImportKind::GetStateEx)
        );
        assert_eq!(classify_xinput_import(None, Some(3)), None);
        assert_eq!(classify_xinput_import(None, Some(4)), None);

        assert_eq!(
            classify_sdl_input_import("SDL_GetGamepadButton"),
            Some(SdlInputImportKind::GetGamepadButton)
        );
        assert_eq!(
            classify_sdl_input_import("SDL_GetGamepadAxis"),
            Some(SdlInputImportKind::GetGamepadAxis)
        );
        assert_eq!(
            classify_sdl_input_import("SDL_GetKeyboardState"),
            Some(SdlInputImportKind::GetKeyboardState)
        );
        assert_eq!(classify_sdl_input_import("SDL_UpdateGamepads"), None);

        assert!(is_xinput_dll_name("xinput1_4.dll"));
        assert!(is_xinput_dll_name("xinput1_3.dll"));
        assert!(is_xinput_dll_name("xinput9_1_0.dll"));
        assert!(!is_xinput_dll_name("user32.dll"));
    }
}
