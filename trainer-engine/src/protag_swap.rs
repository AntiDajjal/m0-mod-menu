//! Built-in Protagonist Swap Engine (adapted from Protagonist Swap Mod alpha 1.4, GPL-3.0-or-later)
//! integrated directly into `m0-trainer-engine` with a 3-layer rapid-swap crash shield:
//!   1. 450 ms UI edit debounce (scrolling past intermediate characters never blasts `LOAD_LOOK`).
//!   2. Session-wide `(model_number, look_12b)` streaming request dedup (eliminates `take()` +
//!      `put_on()` double-calls and cycling leaks that triggered RAGE9 `0x80000003` at `LOAD_LOOK+0xBD`).
//!   3. 650 ms cooldown between live `dress_player` / `LOAD_LOOK` applications.
//!
//! No separate DLL, no Win32 GDI popup window, no IAT key hooks, and zero `F5` conflict with Larp.

#![allow(non_snake_case, dead_code)]

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

pub const ENGINE_VERSION: &str = "alpha 1.4 (Built-In)";
pub const LEADS: usize = 2;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Wardrobe {
    Off,
    On,
    Auto,
}

#[derive(Clone, Copy, Debug)]
pub struct Character {
    pub id: &'static str,
    pub name: &'static str,
    pub key: u64,
}

pub const LUCIA_AS: &[Character] = &[
    Character { id: "lucia", name: "Lucia (herself)", key: 0 },
    Character { id: "vicki", name: "Vicki", key: 0x6307_3d1e_e4a0_783a },
    Character { id: "mandy", name: "Mandy", key: 0x9546_0bfd_b390_7738 },
    Character { id: "baelux", name: "Bae-Luxe", key: 0x83b2_f7d6_6155_d398 },
    Character { id: "roxy", name: "Roxy", key: 0x607d_06da_3e30_8a2c },
];

pub const JASON_AS: &[Character] = &[
    Character { id: "jason", name: "Jason (himself)", key: 0 },
    Character { id: "cal", name: "Cal", key: 0x78b2_6fde_4636_0cd8 },
    Character { id: "boobie", name: "Boobie Ike", key: 0x1ac3_3233_2a7e_7c3f },
    Character { id: "drequan", name: "Dre'Quan", key: 0x7bec_e054_2858_499b },
    Character { id: "raul", name: "Raul", key: 0x0520_920f_df95_1443 },
    Character { id: "brian", name: "Brian Heder", key: 0xb691_2a80_ed6c_91a8 },
];

pub fn roster(lead: usize) -> &'static [Character] {
    if lead == 0 { LUCIA_AS } else { JASON_AS }
}

/// Lead swap resolution state for UI feedback.
pub const NOT_YET: usize = 0;
pub const READY: usize = 1;
pub const NO_LOOKS: usize = 2;
pub const NOT_FOUND: usize = 3;

#[derive(Clone, Debug)]
pub struct SwapStatusSnapshot {
    pub installed: bool,
    pub external_dll_detected: bool,
    pub enabled: bool,
    pub swap_places: bool,
    pub lucia_char_idx: usize,
    pub lucia_look: usize,
    pub lucia_look_count: usize,
    pub lucia_wardrobe_on: bool,
    pub lucia_status: usize,
    pub jason_char_idx: usize,
    pub jason_look: usize,
    pub jason_look_count: usize,
    pub jason_wardrobe_on: bool,
    pub jason_status: usize,
    pub pending_debounce: bool,
    pub note: String,
}

// ---------------------------------------------------------------------------
// Settings & Persistence (`M0ModMenu\trainer\protagonist-swap.ini`)
// ---------------------------------------------------------------------------

static DATA_DIR: OnceLock<PathBuf> = OnceLock::new();
static CHARACTER: [AtomicUsize; LEADS] = [AtomicUsize::new(0), AtomicUsize::new(0)];
static LOOK: [AtomicUsize; LEADS] = [AtomicUsize::new(0), AtomicUsize::new(0)];
static WARDROBE: [AtomicU8; LEADS] = [AtomicU8::new(2), AtomicU8::new(1)];
static RESTORE: AtomicBool = AtomicBool::new(false);
static PLACES: AtomicBool = AtomicBool::new(false);
static SWAPPED: [AtomicBool; LEADS] = [AtomicBool::new(false), AtomicBool::new(false)];
static FILE_LOCK: Mutex<()> = Mutex::new(());
static LOG_LOCK: Mutex<()> = Mutex::new(());

/// Crash-shield timing state (monotonic ms since engine start).
static START_EPOCH: OnceLock<Instant> = OnceLock::new();
static LAST_UI_EDIT_MS: AtomicU64 = AtomicU64::new(0);
static LAST_LIVE_APPLY_MS: AtomicU64 = AtomicU64::new(0);
static PENDING_DEBOUNCE: AtomicBool = AtomicBool::new(false);
const UI_DEBOUNCE_MS: u64 = 500;
const LIVE_APPLY_COOLDOWN_MS: u64 = 800;
const DEFERRED_RETRY_MS: u64 = 650;

static HOOKS_INSTALLED: AtomicBool = AtomicBool::new(false);
static EXTERNAL_DLL_SEEN: AtomicBool = AtomicBool::new(false);
static STATUS_NOTE: Mutex<String> = Mutex::new(String::new());
/// Captured Win32 thread ID of RAGE9's main simulation thread (the ONLY thread with valid TLS
/// for `LOAD_LOOK` and outfit-state allocation). Worker threads (`BUILD_PED` etc.) have zero TLS!
static MAIN_TID: AtomicU32 = AtomicU32::new(0);
static PENDING_RETRY_COUNT: [AtomicU8; LEADS] = [AtomicU8::new(0), AtomicU8::new(0)];
static PENDING_RETRY_AT_MS: [AtomicU64; LEADS] = [AtomicU64::new(0), AtomicU64::new(0)];
static PENDING_FILES_SYNC: [AtomicBool; LEADS] = [AtomicBool::new(false), AtomicBool::new(false)];
static PENDING_STANDIN_SYNC: [AtomicBool; LEADS] = [AtomicBool::new(false), AtomicBool::new(false)];
/// Explicit reapply request set by UI toggles/resets so toggling Mod OFF or picking
/// "Lucia (herself)" / "Reset Both to Default" NEVER gets skipped by `seen` deduplication!
static FORCE_REAPPLY: [AtomicBool; LEADS] = [AtomicBool::new(false), AtomicBool::new(false)];
/// Worker-thread `BUILD_PED` deferred revert check: when a reverted lead spawns on a worker
/// thread with an uncached composed outfit, stores the 12B handle for main-thread inspection.
static PENDING_REVERT_CHECK: [Mutex<Option<[u8; 12]>>; LEADS] = [Mutex::new(None), Mutex::new(None)];

fn now_ms() -> u64 {
    let t0 = START_EPOCH.get_or_init(Instant::now);
    t0.elapsed().as_millis() as u64
}

fn mark_ui_edited() {
    LAST_UI_EDIT_MS.store(now_ms().max(1), Relaxed);
    PENDING_DEBOUNCE.store(true, Relaxed);
}

fn set_status_note(msg: impl Into<String>) {
    if let Ok(mut g) = STATUS_NOTE.lock() {
        *g = msg.into();
    }
}

pub fn ini_path() -> PathBuf {
    if let Some(d) = DATA_DIR.get() {
        return d.join("protagonist-swap.ini");
    }
    crate::config::resolve_stuff_dir().join("protagonist-swap.ini")
}

fn log_path() -> PathBuf {
    if let Some(d) = DATA_DIR.get() {
        return d.join("protagonist-swap.log");
    }
    crate::config::resolve_stuff_dir().join("protagonist-swap.log")
}

fn log_line(line: &str) {
    let _held = LOG_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let file = log_path();
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(file) {
        let _ = writeln!(f, "[+{:>9} ms] {line}", now_ms());
    }
}

pub fn character_index(lead: usize) -> usize {
    let l = lead.min(1);
    CHARACTER[l].load(Relaxed).min(roster(l).len() - 1)
}

pub fn character(lead: usize) -> &'static Character {
    let l = lead.min(1);
    &roster(l)[character_index(l)]
}

pub fn look(lead: usize) -> usize {
    LOOK[lead.min(1)].load(Relaxed)
}

pub fn wardrobe(lead: usize) -> Wardrobe {
    match WARDROBE[lead.min(1)].load(Relaxed) {
        1 => Wardrobe::On,
        2 => Wardrobe::Auto,
        _ => Wardrobe::Off,
    }
}

pub fn restore() -> bool {
    RESTORE.load(Relaxed)
}

pub fn swapped(lead: usize) -> bool {
    SWAPPED[lead.min(1)].load(Relaxed)
}

pub fn swap_places() -> bool {
    PLACES.load(Relaxed)
}

const INI_HEAD: &str = "\
; Built-in Protagonist Swap settings (Larp Boost DX12 Trainer [F4] -> Protagonist Swap).
; mod: on, or off (both leads as the game has them).
; lucia: lucia (herself), vicki, mandy, baelux, roxy.   lucia_look: outfit index from 0.
; wardrobe / jason_wardrobe: off (keep chosen outfit) or on (in-game wardrobe/shops).
; jason: jason (himself), cal, boobie, drequan, raul, brian.   jason_look: outfit index from 0.
; swap_places: on (no doubles in scenes) or off.
";

fn format_ini() -> String {
    let head: String = INI_HEAD.lines().map(|l| format!("{l}\r\n")).collect();
    format!(
        "{head}mod = {}\r\nlucia = {}\r\nlucia_look = {}\r\nwardrobe = {}\r\njason = {}\r\njason_look = {}\r\njason_wardrobe = {}\r\nswap_places = {}\r\nlucia_was_swapped = {}\r\njason_was_swapped = {}\r\n",
        if restore() { "off" } else { "on" },
        character(0).id,
        look(0),
        if wardrobe(0) == Wardrobe::Off { "off" } else { "on" },
        character(1).id,
        look(1),
        if wardrobe(1) == Wardrobe::Off { "off" } else { "on" },
        if swap_places() { "on" } else { "off" },
        if swapped(0) { "yes" } else { "no" },
        if swapped(1) { "yes" } else { "no" },
    )
}

fn save_locked() {
    let path = ini_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let tmp = path.with_extension("ini.new");
    if std::fs::write(&tmp, format_ini()).is_ok() {
        let _ = std::fs::rename(&tmp, &path);
    }
}

fn parse_ini_text(text: &str) {
    for line in text.lines() {
        let line = line.split(';').next().unwrap_or("").trim();
        let Some((k, v)) = line.split_once('=') else { continue };
        let (k, v) = (k.trim().to_ascii_lowercase(), v.trim().to_ascii_lowercase());
        let number = v.parse::<usize>().ok().filter(|n| *n < 64);
        let named = |lead: usize| roster(lead).iter().position(|c| c.id == v);
        match k.as_str() {
            "mod" => RESTORE.store(matches!(v.as_str(), "off" | "0"), Relaxed),
            "wardrobe" | "lucia_wardrobe" => WARDROBE[0].store(
                match v.as_str() {
                    "on" | "1" | "auto" => 2,
                    _ => 0,
                },
                Relaxed,
            ),
            "jason_wardrobe" => {
                WARDROBE[1].store(if matches!(v.as_str(), "off" | "0") { 0 } else { 1 }, Relaxed);
            }
            "swap_places" => PLACES.store(matches!(v.as_str(), "on" | "1"), Relaxed),
            "lucia_was_swapped" => {
                if matches!(v.as_str(), "yes" | "on" | "1") {
                    SWAPPED[0].store(true, Relaxed);
                }
            }
            "jason_was_swapped" => {
                if matches!(v.as_str(), "yes" | "on" | "1") {
                    SWAPPED[1].store(true, Relaxed);
                }
            }
            "look" | "lucia_look" => {
                if let Some(n) = number {
                    LOOK[0].store(n, Relaxed);
                }
            }
            "jason_look" => {
                if let Some(n) = number {
                    LOOK[1].store(n, Relaxed);
                }
            }
            "lucia" => {
                if let Some(i) = named(0) {
                    CHARACTER[0].store(i, Relaxed);
                }
            }
            "jason" => {
                if let Some(i) = named(1) {
                    CHARACTER[1].store(i, Relaxed);
                }
            }
            _ => {}
        }
    }
    for lead in 0..LEADS {
        if character(lead).key != 0 {
            SWAPPED[lead].store(true, Relaxed);
        }
    }
}

/// Initializes Protagonist Swap storage, auto-migrating any legacy `Larp\mods\protagonist-swap.ini`.
pub fn init(trainer_dir: &Path) {
    let _ = START_EPOCH.get_or_init(Instant::now);
    let _ = DATA_DIR.set(trainer_dir.to_path_buf());
    let _ = std::fs::create_dir_all(trainer_dir);

    let log_f = log_path();
    if std::fs::metadata(&log_f).is_ok_and(|m| m.len() > 4 * 1024 * 1024) {
        let _ = std::fs::remove_file(&log_f);
    }

    let _held = FILE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let target = ini_path();
    if !target.exists() {
        // Auto-migrate legacy `Larp\mods\protagonist-swap.ini` if present.
        if let Some(larp_root) = trainer_dir.parent().and_then(|p| p.parent()) {
            let legacy = larp_root.join("mods").join("protagonist-swap.ini");
            if legacy.is_file()
                && let Ok(text) = std::fs::read_to_string(&legacy)
            {
                parse_ini_text(&text);
                save_locked();
                log_line("Migrated legacy Larp\\mods\\protagonist-swap.ini into built-in trainer");
            } else {
                save_locked();
            }
        } else {
            save_locked();
        }
    } else if let Ok(text) = std::fs::read_to_string(&target) {
        parse_ini_text(&text);
    }
    set_status_note("Ready — waiting for GTA VI 1.0.2.1");
}

pub fn set_enabled(on: bool) {
    let _held = FILE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    RESTORE.store(!on, Relaxed);
    FORCE_REAPPLY[0].store(true, Relaxed);
    FORCE_REAPPLY[1].store(true, Relaxed);
    mark_ui_edited();
    save_locked();
    log_line(&format!("ui: mod {}", if on { "ON" } else { "OFF" }));
}

pub fn cycle_character(lead: usize, delta: i32) -> &'static str {
    let l = lead.min(1);
    let _held = FILE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let r = roster(l);
    let step = if delta == 0 { 1 } else { delta };
    let next = (character_index(l) as i32 + step).rem_euclid(r.len() as i32) as usize;
    CHARACTER[l].store(next, Relaxed);
    LOOK[l].store(0, Relaxed);
    if r[next].key != 0 {
        SWAPPED[l].store(true, Relaxed);
    }
    FORCE_REAPPLY[l].store(true, Relaxed);
    mark_ui_edited();
    save_locked();
    log_line(&format!("ui: {} plays as {}", ["Lucia", "Jason"][l], r[next].name));
    r[next].name
}

pub fn cycle_look(lead: usize, delta: i32) -> Option<(usize, usize)> {
    let l = lead.min(1);
    if character(l).key == 0 {
        return None;
    }
    let _held = FILE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let known_count = looks_count(l);
    let count = if known_count > 0 { known_count } else { 32 };
    let step = if delta == 0 { 1 } else { delta };
    let next = (look(l) as i32 + step).rem_euclid(count as i32) as usize;
    LOOK[l].store(next, Relaxed);
    // Keeping a picked outfit switches that lead's wardrobe OFF so the game doesn't overwrite it.
    WARDROBE[l].store(0, Relaxed);
    FORCE_REAPPLY[l].store(true, Relaxed);
    mark_ui_edited();
    save_locked();
    log_line(&format!("ui: {}'s outfit -> {next}", ["Lucia", "Jason"][l]));
    Some((next, known_count))
}

pub fn toggle_wardrobe(lead: usize) -> bool {
    let l = lead.min(1);
    let _held = FILE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let now_on = if wardrobe(l) == Wardrobe::Off {
        WARDROBE[l].store(if l == 0 { 2 } else { 1 }, Relaxed);
        true
    } else {
        WARDROBE[l].store(0, Relaxed);
        false
    };
    save_locked();
    log_line(&format!(
        "ui: {}'s wardrobe {}",
        ["Lucia", "Jason"][l],
        if now_on { "ON" } else { "OFF" }
    ));
    now_on
}

pub fn toggle_swap_places() -> bool {
    let _held = FILE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let next = !swap_places();
    PLACES.store(next, Relaxed);
    save_locked();
    log_line(&format!("ui: swap places {}", if next { "ON" } else { "OFF" }));
    next
}

pub fn reset_both_to_default() {
    let _held = FILE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    CHARACTER[0].store(0, Relaxed);
    CHARACTER[1].store(0, Relaxed);
    LOOK[0].store(0, Relaxed);
    LOOK[1].store(0, Relaxed);
    PLACES.store(false, Relaxed);
    RESTORE.store(false, Relaxed);
    FORCE_REAPPLY[0].store(true, Relaxed);
    FORCE_REAPPLY[1].store(true, Relaxed);
    mark_ui_edited();
    save_locked();
    log_line("ui: reset both protagonists to default");
}

pub fn looks_count(lead: usize) -> usize {
    #[cfg(windows)]
    {
        win_impl::looks(lead.min(1))
    }
    #[cfg(not(windows))]
    {
        let _ = lead;
        0
    }
}

pub fn lead_status(lead: usize) -> usize {
    #[cfg(windows)]
    {
        win_impl::status(lead.min(1))
    }
    #[cfg(not(windows))]
    {
        let _ = lead;
        NOT_YET
    }
}

pub fn status_snapshot() -> SwapStatusSnapshot {
    let note = STATUS_NOTE
        .lock()
        .map(|s| s.clone())
        .unwrap_or_else(|_| "Standby".into());
    SwapStatusSnapshot {
        installed: HOOKS_INSTALLED.load(Relaxed),
        external_dll_detected: EXTERNAL_DLL_SEEN.load(Relaxed),
        enabled: !restore(),
        swap_places: swap_places(),
        lucia_char_idx: character_index(0),
        lucia_look: look(0),
        lucia_look_count: looks_count(0),
        lucia_wardrobe_on: wardrobe(0) != Wardrobe::Off,
        lucia_status: lead_status(0),
        jason_char_idx: character_index(1),
        jason_look: look(1),
        jason_look_count: looks_count(1),
        jason_wardrobe_on: wardrobe(1) != Wardrobe::Off,
        jason_status: lead_status(1),
        pending_debounce: PENDING_DEBOUNCE.load(Relaxed),
        note,
    }
}

pub fn summary_badge() -> Option<String> {
    if restore() {
        return Some("OFF".into());
    }
    let l = character(0);
    let j = character(1);
    match (l.key != 0, j.key != 0) {
        (true, true) => Some(format!("{}/{}", short_name(l.name), short_name(j.name))),
        (true, false) => Some(short_name(l.name).into()),
        (false, true) => Some(short_name(j.name).into()),
        (false, false) => None,
    }
}

fn short_name(name: &str) -> &str {
    name.split_whitespace().next().unwrap_or(name)
}

pub fn is_installed() -> bool {
    HOOKS_INSTALLED.load(Relaxed)
}

/// Attempts to install the 5 native Protagonist Swap hooks once the title image code is ready.
pub fn try_install(base: usize) -> Result<(), String> {
    if HOOKS_INSTALLED.load(Relaxed) {
        return Ok(());
    }
    #[cfg(windows)]
    {
        win_impl::try_install_impl(base)
    }
    #[cfg(not(windows))]
    {
        let _ = base;
        Err("Protagonist Swap requires Windows".into())
    }
}

/// Cleanly restores all patched bytes on trainer shutdown.
pub fn uninstall() {
    #[cfg(windows)]
    {
        win_impl::uninstall_impl();
    }
}

// ---------------------------------------------------------------------------
// Windows Implementation (Game 1.0.2.1 Memory, Hooks & Wears State Machine)
// ---------------------------------------------------------------------------

#[cfg(windows)]
mod win_impl {
    use super::*;
    use std::ffi::c_void;
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::Debug::{
        CONTEXT, CONTEXT_CONTROL_AMD64, FlushInstructionCache, GetThreadContext, ReadProcessMemory,
    };
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next,
    };
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::System::Memory::{
        MEM_COMMIT, MEM_FREE, MEM_RESERVE, MEMORY_BASIC_INFORMATION, PAGE_EXECUTE_READ,
        PAGE_EXECUTE_READWRITE, PAGE_READWRITE, VirtualAlloc, VirtualProtect, VirtualQuery,
    };
    use windows_sys::Win32::System::Threading::{
        GetCurrentProcess, GetCurrentProcessId, GetCurrentThreadId, OpenThread, ResumeThread,
        SuspendThread, THREAD_GET_CONTEXT, THREAD_QUERY_INFORMATION, THREAD_SUSPEND_RESUME,
    };

    // --- Safe memory readers ---
    fn mem_bytes(address: usize, out: &mut [u8]) -> bool {
        if address < 0x1_0000 {
            return false;
        }
        let mut read = 0;
        let ok = unsafe {
            ReadProcessMemory(
                GetCurrentProcess(),
                address as *const c_void,
                out.as_mut_ptr().cast(),
                out.len(),
                &mut read,
            )
        };
        ok != 0 && read == out.len()
    }

    fn mem_u8(address: usize) -> Option<u8> {
        let mut b = [0u8; 1];
        mem_bytes(address, &mut b).then_some(b[0])
    }

    fn mem_u32(address: usize) -> Option<u32> {
        let mut b = [0u8; 4];
        mem_bytes(address, &mut b).then(|| u32::from_le_bytes(b))
    }

    fn mem_u64(address: usize) -> Option<u64> {
        let mut b = [0u8; 8];
        mem_bytes(address, &mut b).then(|| u64::from_le_bytes(b))
    }

    // --- Inline & Callsite Thunk Patcher ---
    #[repr(C)]
    #[derive(Debug, Clone, Copy)]
    struct Regs {
        r11: u64,
        r10: u64,
        r9: u64,
        r8: u64,
        rdx: u64,
        rcx: u64,
        rax: u64,
        flags: u64,
        ret: u64,
    }

    type Before = unsafe extern "C" fn(*mut Regs);

    #[derive(Clone)]
    struct Patch {
        at: usize,
        expected: Vec<u8>,
        new: Vec<u8>,
        what: &'static str,
    }

    static ACTIVE_PATCHES: Mutex<Vec<Patch>> = Mutex::new(Vec::new());

    fn is_call_to(code: &[u8], site: usize, target: usize) -> bool {
        code.len() >= 5
            && code[0] == 0xE8
            && (site as i64
                + 5
                + i64::from(i32::from_le_bytes([code[1], code[2], code[3], code[4]])))
                as usize
                == target
    }

    fn before_thunk(before: usize, replaced: &[u8], resume: usize) -> Vec<u8> {
        let mut c = vec![
            0x9C, 0x50, 0x51, 0x52, 0x41, 0x50, 0x41, 0x51, 0x41, 0x52, 0x41, 0x53,
        ];
        c.extend([0x48, 0x81, 0xEC, 0x88, 0, 0, 0]);
        for x in 0..6u8 {
            c.extend([0xF3, 0x0F, 0x7F, 0x44 | (x << 3), 0x24, 0x20 + 0x10 * x]);
        }
        c.extend([0x48, 0x8D, 0x8C, 0x24, 0x88, 0, 0, 0]);
        c.extend([0x48, 0xB8]);
        c.extend((before as u64).to_le_bytes());
        c.extend([0xFF, 0xD0]);
        for x in 0..6u8 {
            c.extend([0xF3, 0x0F, 0x6F, 0x44 | (x << 3), 0x24, 0x20 + 0x10 * x]);
        }
        c.extend([0x48, 0x81, 0xC4, 0x88, 0, 0, 0]);
        c.extend([
            0x41, 0x5B, 0x41, 0x5A, 0x41, 0x59, 0x41, 0x58, 0x5A, 0x59, 0x58, 0x9D,
        ]);
        c.extend(replaced);
        c.extend([0xFF, 0x25, 0, 0, 0, 0]);
        c.extend((resume as u64).to_le_bytes());
        c
    }

    fn alloc_near(near_to: usize) -> Result<*mut u8, String> {
        const GRANULE: usize = 0x1_0000;
        const REACH: usize = 0x7000_0000;
        let low = near_to.saturating_sub(REACH).max(0x1_0000);
        let high = near_to.saturating_add(REACH);
        for upward in [false, true] {
            let mut at = (near_to & !(GRANULE - 1)).wrapping_sub(if upward { 0 } else { GRANULE });
            loop {
                if (!upward && at < low) || (upward && at > high) {
                    break;
                }
                let mut info: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
                if unsafe {
                    VirtualQuery(
                        at as *const c_void,
                        &mut info,
                        std::mem::size_of::<MEMORY_BASIC_INFORMATION>(),
                    )
                } == 0
                {
                    break;
                }
                if info.State == MEM_FREE {
                    let start = (info.BaseAddress as usize + GRANULE - 1) & !(GRANULE - 1);
                    let end = info.BaseAddress as usize + info.RegionSize;
                    let try_at = if upward {
                        start
                    } else {
                        (end.saturating_sub(GRANULE)) & !(GRANULE - 1)
                    };
                    if try_at >= start && try_at + GRANULE <= end {
                        let p = unsafe {
                            VirtualAlloc(
                                try_at as *const c_void,
                                GRANULE,
                                MEM_RESERVE | MEM_COMMIT,
                                PAGE_READWRITE,
                            )
                        };
                        if !p.is_null() {
                            return Ok(p.cast());
                        }
                    }
                }
                at = if upward {
                    info.BaseAddress as usize + info.RegionSize
                } else {
                    let start = if info.State == MEM_FREE || info.AllocationBase.is_null() {
                        info.BaseAddress as usize
                    } else {
                        info.AllocationBase as usize
                    };
                    if start < low + GRANULE {
                        break;
                    }
                    (start - GRANULE) & !(GRANULE - 1)
                };
            }
        }
        Err(format!("no free memory within reach of {near_to:#x}"))
    }

    fn place(near_to: usize, code: &[u8]) -> Result<usize, String> {
        let page = alloc_near(near_to)?;
        unsafe { std::ptr::copy_nonoverlapping(code.as_ptr(), page, code.len()) };
        let mut old = 0;
        if unsafe { VirtualProtect(page as _, 4096, PAGE_EXECUTE_READ, &mut old) } == 0 {
            return Err("VirtualProtect(thunk) failed".into());
        }
        Ok(page as usize)
    }

    fn rel32(from_end: usize, to: usize) -> Result<[u8; 4], String> {
        i32::try_from(to as i64 - from_end as i64)
            .map(i32::to_le_bytes)
            .map_err(|_| "thunk out of rel32 reach".to_string())
    }

    fn redirect_call(
        site: usize,
        target: usize,
        before: Before,
        skippable: bool,
        what: &'static str,
    ) -> Result<Patch, String> {
        let mut found = [0u8; 5];
        if !mem_bytes(site, &mut found) || !is_call_to(&found, site, target) {
            return Err(format!(
                "{what}: bytes at {site:#x} are {found:02x?}, not call {target:#x}"
            ));
        }
        let mut code = before_thunk(before as usize, &[], target);
        if skippable {
            let at = code.len() - 14;
            code.splice(at..at, [0x48, 0x85, 0xC0, 0x74, 0x01, 0xC3]);
        }
        let thunk = place(site, &code)?;
        let mut call = vec![0xE8];
        call.extend(rel32(site + 5, thunk)?);
        Ok(Patch {
            at: site,
            expected: found.to_vec(),
            new: call,
            what,
        })
    }

    fn hook_entry(
        entry: usize,
        prologue: &[u8],
        before: Before,
        what: &'static str,
    ) -> Result<Patch, String> {
        let mut found = vec![0u8; prologue.len()];
        if !mem_bytes(entry, &mut found) || found != prologue {
            return Err(format!("{what}: unexpected bytes at {entry:#x}"));
        }
        let thunk = place(
            entry,
            &before_thunk(before as usize, prologue, entry + prologue.len()),
        )?;
        let mut jump = vec![0xE9];
        jump.extend(rel32(entry + 5, thunk)?);
        jump.resize(prologue.len(), 0x90);
        Ok(Patch {
            at: entry,
            expected: prologue.to_vec(),
            new: jump,
            what,
        })
    }

    #[repr(C, align(16))]
    struct AlignedContext(CONTEXT);

    fn other_threads() -> Vec<HANDLE> {
        let mut out = Vec::with_capacity(512);
        unsafe {
            let snap = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0);
            if snap == INVALID_HANDLE_VALUE {
                return out;
            }
            let (pid, me) = (GetCurrentProcessId(), GetCurrentThreadId());
            let mut e: THREADENTRY32 = std::mem::zeroed();
            e.dwSize = std::mem::size_of::<THREADENTRY32>() as u32;
            if Thread32First(snap, &mut e) != 0 {
                loop {
                    if e.th32OwnerProcessID == pid && e.th32ThreadID != me {
                        let h = OpenThread(
                            THREAD_SUSPEND_RESUME | THREAD_GET_CONTEXT | THREAD_QUERY_INFORMATION,
                            0,
                            e.th32ThreadID,
                        );
                        if !h.is_null() {
                            out.push(h);
                        }
                    }
                    if Thread32Next(snap, &mut e) == 0 {
                        break;
                    }
                }
            }
            CloseHandle(snap);
        }
        out
    }

    unsafe fn write_code_bytes(at: usize, expected: &[u8], new: &[u8], what: &str) -> Result<(), String> {
        let here = unsafe { std::slice::from_raw_parts(at as *const u8, expected.len()) };
        if here != expected {
            return Err(format!("{what}: bytes at {at:#x} changed before write"));
        }
        let mut old = 0;
        if unsafe { VirtualProtect(at as _, new.len(), PAGE_EXECUTE_READWRITE, &mut old) } == 0 {
            return Err(format!("{what}: VirtualProtect failed"));
        }
        unsafe {
            std::ptr::copy_nonoverlapping(new.as_ptr(), at as *mut u8, new.len());
            VirtualProtect(at as _, new.len(), old, &mut old);
            FlushInstructionCache(GetCurrentProcess(), at as _, new.len());
        }
        Ok(())
    }

    fn write_live(patches: &[Patch], revert: bool) -> Result<(), String> {
        for attempt in 0..50 {
            let threads = other_threads();
            let mut suspended: Vec<HANDLE> = Vec::with_capacity(threads.len());
            let mut inside = false;
            for &h in &threads {
                if unsafe { SuspendThread(h) } != u32::MAX {
                    suspended.push(h);
                }
            }
            for &h in &suspended {
                let mut ctx: AlignedContext = unsafe { std::mem::zeroed() };
                ctx.0.ContextFlags = CONTEXT_CONTROL_AMD64;
                if unsafe { GetThreadContext(h, &mut ctx.0) } != 0 {
                    let rip = ctx.0.Rip as usize;
                    if patches.iter().any(|p| rip > p.at && rip < p.at + p.new.len()) {
                        inside = true;
                        break;
                    }
                }
            }
            let mut result = Ok(());
            if !inside {
                for p in patches {
                    let (exp, dst) = if revert {
                        (&p.new, &p.expected)
                    } else {
                        (&p.expected, &p.new)
                    };
                    if let Err(e) = unsafe { write_code_bytes(p.at, exp, dst, p.what) } {
                        result = Err(e);
                        break;
                    }
                }
            }
            for &h in &suspended {
                unsafe { ResumeThread(h) };
            }
            for h in threads {
                unsafe { CloseHandle(h) };
            }
            if !inside {
                return result;
            }
            std::thread::sleep(Duration::from_millis(5 + attempt));
        }
        Err("game thread stayed inside target prologue".into())
    }

    // --- GTA VI 1.0.2.1 RVAs (verified alpha 1.4) ---
    const MAP_COUNT: usize = 0x076d_5cd4;
    const MAP_BUCKETS: usize = 0x076d_5cd8;
    const IN_USE: usize = 0x076d_5cc0;
    const RECORDS: usize = 0x076d_5c98;
    const STRIDE: usize = 0x076d_5ca0;
    const BUCKET: usize = 0x58;
    const NO_MODEL: u32 = 0x3f_ffff;

    const LOCAL_PLAYER: usize = 0x0ab5_6e38;
    const PED_POOL: usize = 0x0abb_6918;
    const CREATE_PLAYER: usize = 0x0267_38d0;
    const CREATE_PLAYER_PROLOGUE: [u8; 10] = [0x56, 0x57, 0x53, 0x48, 0x81, 0xEC, 0xC0, 0x01, 0x00, 0x00];
    const APPLY_OUTFIT: usize = 0x0277_8520;
    const APPLY_OUTFIT_PROLOGUE: [u8; 19] = [
        0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x81, 0xEC,
        0x08, 0x01, 0x00, 0x00,
    ];
    const BUILD_PED: usize = 0x00dc_3fb0;
    const BUILD_PED_PROLOGUE: [u8; 14] = [
        0x41, 0x57, 0x41, 0x56, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x60,
    ];
    const WRAPPER_DRESS_SITE: usize = 0x019e_4ec8;
    const EVERY_FRAME_SITE: usize = 0x021f_1fe4;
    const EVERY_FRAME_TARGET: usize = 0x00c4_ce10;
    const DEFAULT_LOOK: usize = 0x05b5_6080;
    const LOAD_LOOK: usize = 0x05ba_fa20;
    const OUTFIT_RECORD_OF: usize = 0x0277_8940;
    const DRESS: usize = 0x019e_4e60;
    const RECORD_WARDROBE: usize = 0x21c;
    const MOST_LOOKS: usize = 128;

    const LUCIA_KEY: u64 = 0x6b13_b6b4_3f95_9856;
    const JASON_KEY: u64 = 0xfbf1_dae4_1545_b75d;

    #[rustfmt::skip]
    const LUCIA_BODY: [u32; 28] = [
        0x0156_dbab, 0x06be_d6f8, 0x07d2_7af3, 0x144e_6ee3, 0x1c2a_333b, 0x1da9_07af, 0x202c_c73f, 0x343c_3d48,
        0x4086_335a, 0x492e_ee75, 0x4940_0ca6, 0x5ba5_864b, 0x5ca5_6403, 0x5f68_91a8, 0x6675_a3a8, 0x998d_7603,
        0x9b09_8d4e, 0xa4ee_28a8, 0xabc6_37da, 0xb669_3d58, 0xc4a5_0ff5, 0xc692_bc3f, 0xcd0b_9b15, 0xdc18_0dce,
        0xdd50_0b66, 0xdde9_3772, 0xf058_5a87, 0xf4bb_0664,
    ];

    static BASE: AtomicUsize = AtomicUsize::new(0);
    static WEARS_LAST: Mutex<Option<((u64, [u8; 12], u8, u32), Instant)>> = Mutex::new(None);
    const WEARS_RUN: Duration = Duration::from_millis(1000);
    type Pieces = Vec<(u32, u32)>;
    static PIECES_SEEN: Mutex<Vec<((u32, u32), Option<Pieces>)>> = Mutex::new(Vec::new());
    static GUARDED: Mutex<Vec<(u32, u32)>> = Mutex::new(Vec::new());
    /// Session-wide dedup of `(model_number, look_12bytes)` passed to `LOAD_LOOK` so we NEVER
    /// spam/leak duplicate `strRequest` slots (root-cause fix for `0x80000003` at `LOAD_LOOK+0xBD`).
    static ASKED_FILES: Mutex<Vec<(u32, [u8; 12])>> = Mutex::new(Vec::new());
    static IN_TICK: AtomicBool = AtomicBool::new(false);
    static TICKS: AtomicU64 = AtomicU64::new(0);

    struct Lead {
        index: usize,
        name: &'static str,
        key: u64,
        record: AtomicUsize,
        number: AtomicUsize,
        own_look: AtomicUsize,
        look: AtomicUsize,
        other: AtomicU64,
        other_number: AtomicUsize,
        other_record: AtomicUsize,
        stand_in_asked: AtomicBool,
        filed: AtomicUsize,
        looks: AtomicUsize,
        status: AtomicUsize,
        busy: AtomicBool,
        loaded: AtomicBool,
        wearing_pieces: Mutex<Pieces>,
        seen: Mutex<Option<(u64, usize, bool)>>,
    }

    impl Lead {
        const fn new(index: usize, name: &'static str, key: u64) -> Lead {
            Lead {
                index,
                name,
                key,
                record: AtomicUsize::new(0),
                number: AtomicUsize::new(NO_MODEL as usize),
                own_look: AtomicUsize::new(0),
                look: AtomicUsize::new(0),
                other: AtomicU64::new(0),
                other_number: AtomicUsize::new(NO_MODEL as usize),
                other_record: AtomicUsize::new(0),
                stand_in_asked: AtomicBool::new(false),
                filed: AtomicUsize::new(0),
                looks: AtomicUsize::new(0),
                status: AtomicUsize::new(NOT_YET),
                busy: AtomicBool::new(false),
                loaded: AtomicBool::new(true),
                wearing_pieces: Mutex::new(Vec::new()),
                seen: Mutex::new(None),
            }
        }
    }

    static LEAD_STATE: [Lead; LEADS] = [
        Lead::new(0, "Lucia", LUCIA_KEY),
        Lead::new(1, "Jason", JASON_KEY),
    ];

    pub fn looks(lead: usize) -> usize {
        let l = &LEAD_STATE[lead];
        if l.other.load(Relaxed) == character(lead).key {
            l.looks.load(Relaxed)
        } else {
            0
        }
    }

    pub fn status(lead: usize) -> usize {
        let l = &LEAD_STATE[lead];
        if l.other.load(Relaxed) == character(lead).key {
            l.status.load(Relaxed)
        } else {
            NOT_YET
        }
    }

    #[inline]
    fn at(rva: usize) -> usize {
        BASE.load(Relaxed) + rva
    }

    #[derive(Clone, Copy)]
    struct Model {
        number: u32,
        record: usize,
    }

    fn record_of(number: u32) -> Option<usize> {
        if number == NO_MODEL {
            return None;
        }
        let in_use = mem_u64(at(IN_USE))? as usize;
        if mem_u8(in_use + (number >> 3) as usize)? >> (number & 7) & 1 == 0 {
            return None;
        }
        let records = mem_u64(at(RECORDS))? as usize;
        let stride = mem_u32(at(STRIDE))? as usize;
        if records == 0 {
            return None;
        }
        let record = mem_u64(records + number as usize * stride)? as usize;
        (record != 0).then_some(record)
    }

    fn lookup(key: u64) -> Option<Model> {
        let buckets = u64::from(mem_u32(at(MAP_COUNT))?);
        if key == 0 || buckets == 0 {
            return None;
        }
        let bucket = at(MAP_BUCKETS) + (key % buckets) as usize * BUCKET;
        let entries = (mem_u32(bucket + 4)? as usize).min(1 << 20);
        let (keys, numbers) = (mem_u64(bucket + 8)? as usize, mem_u64(bucket + 0x18)? as usize);
        let i = (0..entries).find(|&i| mem_u64(keys + i * 8) == Some(key))?;
        let number = mem_u32(numbers + i * 4)? & NO_MODEL;
        Some(Model {
            number,
            record: record_of(number)?,
        })
    }

    fn local_player() -> u64 {
        mem_u64(at(LOCAL_PLAYER)).unwrap_or(0)
    }

    /// Scans both `local_player()` AND `ped_pool` (`0x0abb_6918`) for EVERY live `CPed*` whose
    /// `CModelInfo*` (`[ped + 0x20]`) equals `record` — so reverting or restyling companion Lucia
    /// while playing as Jason (or companion Jason while playing as Lucia) takes effect LIVE!
    fn find_live_lead_peds(record: u64) -> Vec<u64> {
        let mut out = Vec::new();
        if record < 0x1_0000 {
            return out;
        }
        let player = local_player();
        if player >= 0x1_0000 && mem_u64(player as usize + 0x20) == Some(record) {
            out.push(player);
        }
        let Some(pool) = mem_u64(at(PED_POOL)).filter(|&p| p >= 0x1_0000) else {
            return out;
        };
        let (Some(storage), Some(elem_size), Some(max_count), Some(flags_ptr)) = (
            mem_u64(pool as usize),
            mem_u32(pool as usize + 0x08),
            mem_u32(pool as usize + 0x0c),
            mem_u64(pool as usize + 0x28),
        ) else {
            return out;
        };
        if storage < 0x1_0000
            || flags_ptr < 0x1_0000
            || !(64..=32_768).contains(&elem_size)
            || max_count == 0
            || max_count > 4096
        {
            return out;
        }
        let valid_mask = mem_u32(pool as usize + 0x30).unwrap_or(0);
        let elem = u64::from(elem_size);
        for idx in 0..u64::from(max_count) {
            let Some(fl) = mem_u32((flags_ptr + idx * 4) as usize) else {
                continue;
            };
            let live = if valid_mask != 0 {
                (fl & valid_mask) == valid_mask
            } else {
                fl != 0
            };
            if !live {
                continue;
            }
            let ped = storage + idx * elem;
            if ped == player || out.contains(&ped) {
                continue;
            }
            if mem_u64(ped as usize + 0x20) == Some(record) {
                out.push(ped);
                if out.len() >= 8 {
                    break;
                }
            }
        }
        out
    }

    type DefaultLook = unsafe extern "C" fn(*mut u8, u32, u32);
    type LoadLook = unsafe extern "C" fn(*mut u8, u32, *const u8, u8);
    type OutfitRecordOf = unsafe extern "C" fn(*const u8) -> u64;
    type Dress = unsafe extern "C" fn(u64, *const u8, u8, u64, *const u8, *const u8) -> u8;

    fn default_look() -> DefaultLook {
        unsafe { std::mem::transmute(at(DEFAULT_LOOK)) }
    }
    fn load_look() -> LoadLook {
        unsafe { std::mem::transmute(at(LOAD_LOOK)) }
    }

    fn look_of(number: u32, index: usize) -> ([u8; 16], u32) {
        let mut look = [0u8; 16];
        unsafe { default_look()(look.as_mut_ptr(), number, index as u32) };
        (look, u32::from_le_bytes([look[4], look[5], look[6], look[7]]))
    }

    #[inline]
    fn is_main_thread() -> bool {
        let main = MAIN_TID.load(Relaxed);
        main != 0 && unsafe { GetCurrentThreadId() } == main
    }

    /// Deduplicated, MAIN-THREAD-ONLY `LOAD_LOOK` wrapper:
    /// - Strictly refuses to invoke `LOAD_LOOK` off RAGE9's main simulation thread (worker threads
    ///   entering `BUILD_PED` have zeroed title TLS `+0x180..+0x1c8`, which triggers RAGE9's
    ///   `0x80000003` assertion at `larp-image+0x9d9c1f` inside `LOAD_LOOK+0xBD`!).
    /// - Never asks RAGE9 twice for the same `(model_number, look_12b)` in one session.
    fn ask_files_dedup(number: u32, look: usize) -> bool {
        if !is_main_thread() || look < 0x1_0000 || number == NO_MODEL {
            return false;
        }
        let mut key12 = [0u8; 12];
        if !mem_bytes(look, &mut key12) {
            return false;
        }
        if let Ok(mut asked) = ASKED_FILES.lock() {
            if asked.contains(&(number, key12)) {
                return true;
            }
            if asked.len() < 128 {
                asked.push((number, key12));
            }
        }
        let out: &'static mut [u8; 0x40] = Box::leak(Box::new([0u8; 0x40]));
        unsafe { load_look()(out.as_mut_ptr(), number, look as *const u8, 1) };
        true
    }

    impl Lead {
        fn known(&self) -> bool {
            if self.record.load(Relaxed) != 0 {
                return true;
            }
            // Only initialize `own_look` via `default_look()` on the main thread.
            if !is_main_thread() {
                return false;
            }
            let Some(own) = lookup(self.key) else {
                return false;
            };
            if self.busy.swap(true, Relaxed) {
                return false;
            }
            if self.record.load(Relaxed) == 0 {
                let look: &'static mut [u8; 16] = Box::leak(Box::new(look_of(own.number, 0).0));
                self.own_look.store(look.as_ptr() as usize, Relaxed);
                self.number.store(own.number as usize, Relaxed);
                self.record.store(own.record, Relaxed);
            }
            self.busy.store(false, Relaxed);
            true
        }

        /// Pure read-only check safe to call from ANY hook (`APPLY_OUTFIT`, `BUILD_PED`, worker
        /// threads). NEVER invokes `take()` or `LOAD_LOOK` and NEVER bypasses the UI debounce!
        fn is_ready_to_wear(&self) -> bool {
            let key = character(self.index).key;
            key != 0
                && !restore()
                && self.record.load(Relaxed) != 0
                && self.other.load(Relaxed) == key
                && self.status.load(Relaxed) == READY
                && self.look.load(Relaxed) != 0
        }

        /// Main-thread-only preparation: resolves character model/looks and calls `LOAD_LOOK`.
        fn prepare_on_main_thread(&self) -> bool {
            if !is_main_thread() {
                return self.is_ready_to_wear();
            }
            let key = character(self.index).key;
            if key == 0 || restore() || !self.known() {
                return false;
            }
            if self.other.load(Relaxed) == key {
                return self.status.load(Relaxed) == READY;
            }
            if self.busy.swap(true, Relaxed) {
                return false;
            }
            let taken = self.take(key);
            self.busy.store(false, Relaxed);
            taken
        }

        fn take(&self, key: u64) -> bool {
            if !is_main_thread() {
                return false;
            }
            let who = character(self.index).name;
            self.other_number.store(NO_MODEL as usize, Relaxed);
            self.other_record.store(0, Relaxed);
            let Some(other) = lookup(key) else {
                self.looks.store(0, Relaxed);
                self.status.store(NOT_FOUND, Relaxed);
                self.other.store(key, Relaxed);
                log_line(&format!("{} wears: {who} not found in model map", self.name));
                return false;
            };
            let filed = mem_u32(other.record + RECORD_WARDROBE).unwrap_or(0);
            let mut count = 0;
            let mut first = 0u32;
            while filed != 0 && count < MOST_LOOKS {
                let (look, under) = look_of(other.number, count);
                let id = u32::from_le_bytes([look[0], look[1], look[2], look[3]]);
                if under != filed || (count > 0 && id == first) {
                    break;
                }
                if count == 0 {
                    first = id;
                }
                count += 1;
            }
            if count == 0 {
                self.looks.store(0, Relaxed);
                self.status.store(NO_LOOKS, Relaxed);
                self.other.store(key, Relaxed);
                log_line(&format!("{} wears: {who} has no looks", self.name));
                return false;
            }
            let index = look(self.index).min(count - 1);
            let (new, _) = look_of(other.number, index);
            let look_ptr = match self.look.load(Relaxed) {
                0 => {
                    let fresh: &'static mut [u8; 16] = Box::leak(Box::new([0u8; 16]));
                    self.look.store(fresh.as_ptr() as usize, Relaxed);
                    fresh.as_ptr() as usize
                }
                there => there,
            };
            unsafe { std::ptr::copy_nonoverlapping(new.as_ptr(), look_ptr as *mut u8, 12) };
            let _ = ask_files_dedup(self.number.load(Relaxed) as u32, look_ptr);
            self.note_pieces(look_ptr);
            self.filed.store(filed as usize, Relaxed);
            self.looks.store(count, Relaxed);
            self.other_number.store(other.number as usize, Relaxed);
            self.other_record.store(other.record, Relaxed);
            self.stand_in_asked.store(false, Relaxed);
            self.status.store(READY, Relaxed);
            self.other.store(key, Relaxed);
            log_line(&format!(
                "{} wears: {who} (model {}, look {index}/{count})",
                self.name, other.number
            ));
            true
        }

        fn dress_player(&self, look_ptr: usize, what: &str) -> bool {
            if !is_main_thread() {
                return false;
            }
            let targets = find_live_lead_peds(self.record.load(Relaxed) as u64);
            if targets.is_empty() {
                return true;
            }
            let (record_of_fn, dress_fn): (OutfitRecordOf, Dress) = unsafe {
                (
                    std::mem::transmute(at(OUTFIT_RECORD_OF)),
                    std::mem::transmute(at(DRESS)),
                )
            };
            let record = unsafe { record_of_fn(look_ptr as *const u8) } as usize;
            let Some(token) = mem_u64(record + 0x3d8).filter(|_| record >= 0x1_0000) else {
                return false;
            };
            #[repr(C, align(32))]
            struct Zero32([u8; 32]);
            let block0 = Zero32([0u8; 32]);
            let block1 = Zero32([0u8; 32]);
            let player = local_player();
            let mut all_taken = true;
            let mut world_hits = 0usize;
            for ped in targets {
                if ped != player {
                    world_hits += 1;
                }
                let done = unsafe {
                    dress_fn(
                        ped,
                        look_ptr as *const u8,
                        2,
                        token,
                        block0.0.as_ptr(),
                        block1.0.as_ptr(),
                    )
                };
                if done == 0 {
                    all_taken = false;
                }
            }
            let scope = if world_hits > 0 { " (incl. world ped)" } else { "" };
            log_line(&format!(
                "dress {} ({what}){scope}: {}",
                self.name,
                if all_taken { "taken" } else { "deferred" }
            ));
            all_taken
        }

        fn put_on(&self) {
            if !self.prepare_on_main_thread() {
                return;
            }
            let Some(other) = lookup(self.other.load(Relaxed)) else {
                return;
            };
            let count = self.looks.load(Relaxed).max(1);
            let index = look(self.index).min(count - 1);
            let (new, under) = look_of(other.number, index);
            if under as usize != self.filed.load(Relaxed) {
                return;
            }
            let look_ptr = self.look.load(Relaxed);
            unsafe { std::ptr::copy_nonoverlapping(new.as_ptr(), look_ptr as *mut u8, 12) };
            // Deduplicated: if `take()` just requested this exact look, this is a zero-cost no-op.
            let _ = ask_files_dedup(self.number.load(Relaxed) as u32, look_ptr);
            self.note_pieces(look_ptr);
            let taken = self.dress_player(look_ptr, character(self.index).name);
            if !taken {
                // Assets are still streaming from RPF; retry cleanly on the main thread without re-calling LOAD_LOOK.
                PENDING_RETRY_COUNT[self.index].store(5, Relaxed);
                PENDING_RETRY_AT_MS[self.index].store(now_ms().saturating_add(DEFERRED_RETRY_MS), Relaxed);
            } else {
                PENDING_RETRY_COUNT[self.index].store(0, Relaxed);
            }
        }

        fn take_off(&self) {
            let own = self.own_look.load(Relaxed);
            if !self.known() || own == 0 {
                return;
            }
            let _ = ask_files_dedup(self.number.load(Relaxed) as u32, own);
            let taken = self.dress_player(own, "default");
            if !taken {
                PENDING_RETRY_COUNT[self.index].store(4, Relaxed);
                PENDING_RETRY_AT_MS[self.index].store(now_ms().saturating_add(DEFERRED_RETRY_MS), Relaxed);
            } else {
                PENDING_RETRY_COUNT[self.index].store(0, Relaxed);
            }
        }

        fn files_this_session(&self, look_ptr: u64) {
            if self.loaded.swap(true, Relaxed) || look_ptr == 0 {
                return;
            }
            if is_main_thread() {
                let _ = ask_files_dedup(self.number.load(Relaxed) as u32, look_ptr as usize);
            } else {
                // Defer `LOAD_LOOK` to main thread `tick()` — never invoke on worker threads!
                self.loaded.store(false, Relaxed);
                PENDING_FILES_SYNC[self.index].store(true, Relaxed);
            }
        }

        fn worn(&self, appearance: u64) -> Option<u64> {
            if appearance < 0x1_0000 {
                return None;
            }
            let filed = mem_u32(appearance as usize + 4)?;
            let composed = mem_u8(appearance as usize + 8).is_some_and(|k| k & 0xf == 3);
            if !self.is_ready_to_wear() {
                let own = self.own_look.load(Relaxed) as u64;
                if !composed || own == 0 || !swapped(self.index) {
                    return None;
                }
                let Some(pieces) = look_pieces(appearance) else {
                    // Worker thread (`BUILD_PED`) cannot allocate RAGE9 outfit state to inspect an
                    // uncached composed look — hand the 12B handle to main-thread `tick()` so a
                    // saved swapped NPC outfit (e.g. Mandy on Lucia) is still cleanly reverted!
                    if !is_main_thread() {
                        let mut h12 = [0u8; 12];
                        if mem_bytes(appearance as usize, &mut h12)
                            && let Ok(mut slot) = PENDING_REVERT_CHECK[self.index].try_lock()
                        {
                            *slot = Some(h12);
                        }
                    }
                    return None;
                };
                if self.index == 0 {
                    if lucias_body(&pieces) || part_of_hers(&pieces) {
                        return None;
                    }
                    return Some(own);
                }
                let whole = look_pieces(own)?;
                let held = whole.iter().filter(|p| pieces.contains(p)).count();
                let bodiless = !whole.is_empty() && held * 3 < whole.len() * 2;
                return bodiless.then_some(own);
            }
            if composed {
                let mode = wardrobe(self.index);
                if mode != Wardrobe::Off {
                    let pieces = look_pieces(appearance);
                    let hers = self.index == 0 && pieces.as_ref().is_some_and(|p| lucias_body(p));
                    let (held, of) = pieces.as_ref().map_or((0, 0), |p| self.of_worn(p));
                    let bodiless = pieces.is_some() && of > 0 && !hers && held * 3 < of * 2;
                    let through = match mode {
                        Wardrobe::On => !bodiless,
                        _ => !hers && !bodiless,
                    };
                    if through {
                        return None;
                    }
                }
            }
            // Kind 1 = single additive gear (stash bag, parachute, body armor) -> leave to game.
            if mem_u8(appearance as usize + 8).is_some_and(|k| k & 0xf == 1) {
                return None;
            }
            (filed as usize != self.filed.load(Relaxed)).then(|| self.look.load(Relaxed) as u64)
        }

        fn played(&self) -> bool {
            let key = character(self.index).key;
            swap_places()
                && key != 0
                && !restore()
                && self.other.load(Relaxed) == key
                && self.status.load(Relaxed) == READY
        }

        fn stand_in(&self, appearance: u64) -> Option<u64> {
            let own = self.own_look.load(Relaxed) as u64;
            if own == 0 || appearance < 0x1_0000 {
                return None;
            }
            if mem_u8(appearance as usize + 8)? & 0xf != 4
                || mem_u32(appearance as usize + 4)? == mem_u32(own as usize + 4)?
            {
                return None;
            }
            Some(own)
        }

        fn stand_in_files(&self) {
            let (number, own) = (self.other_number.load(Relaxed), self.own_look.load(Relaxed));
            if number == NO_MODEL as usize || own == 0 || self.stand_in_asked.swap(true, Relaxed) {
                return;
            }
            if is_main_thread() {
                let _ = ask_files_dedup(number as u32, own);
            } else {
                self.stand_in_asked.store(false, Relaxed);
                PENDING_STANDIN_SYNC[self.index].store(true, Relaxed);
            }
        }

        fn of_worn(&self, pieces: &[(u32, u32)]) -> (usize, usize) {
            match self.wearing_pieces.lock() {
                Ok(worn) => (worn.iter().filter(|p| pieces.contains(p)).count(), worn.len()),
                Err(_) => (0, 0),
            }
        }

        fn note_pieces(&self, look_ptr: usize) {
            let pieces = look_pieces(look_ptr as u64).unwrap_or_default();
            if let Ok(mut held) = self.wearing_pieces.lock() {
                *held = pieces;
            }
        }
    }

    fn lead_of_record(record: u64) -> Option<&'static Lead> {
        LEAD_STATE
            .iter()
            .find(|l| l.known() && l.record.load(Relaxed) as u64 == record)
    }

    fn swap_in(lead: &Lead, regs: &mut Regs) {
        if let Some(own) = lead.stand_in(regs.rdx) {
            lead.stand_in_files();
            regs.rdx = own;
        }
    }

    fn lucias_body(pieces: &[(u32, u32)]) -> bool {
        pieces.iter().any(|(c, _)| LUCIA_BODY.contains(c))
    }

    fn part_of_hers(pieces: &[(u32, u32)]) -> bool {
        let Ok(seen) = PIECES_SEEN.lock() else {
            return false;
        };
        seen.iter().any(|(_, whole)| {
            whole
                .as_ref()
                .is_some_and(|w| lucias_body(w) && pieces.iter().all(|p| w.contains(p)))
        })
    }

    fn look_pieces(asked: u64) -> Option<Pieces> {
        let (Some(id), Some(filed)) = (mem_u32(asked as usize), mem_u32(asked as usize + 4)) else {
            return None;
        };
        if let Ok(seen) = PIECES_SEEN.lock()
            && let Some((_, pieces)) = seen.iter().find(|s| s.0 == (id, filed))
        {
            return pieces.clone();
        }
        // Never invoke RAGE9's internal outfit-state allocator from worker threads (zero TLS).
        if !is_main_thread() {
            return None;
        }
        type Alloc = unsafe extern "C" fn(*mut u32, *mut u8, u8);
        type OnState = unsafe extern "C" fn(u32);
        type AddLook = unsafe extern "C" fn(u32, *const u8, u8, u32) -> u8;
        type Get = unsafe extern "C" fn(u32) -> u64;
        type Lock = unsafe extern "C" fn(usize);
        let (alloc, release, clear, add_look, get, lock, unlock): (
            Alloc,
            OnState,
            OnState,
            AddLook,
            Get,
            Lock,
            Lock,
        ) = unsafe {
            (
                std::mem::transmute(at(0x01ad_8d40)),
                std::mem::transmute(at(0x01ad_8a70)),
                std::mem::transmute(at(0x0277_50b0)),
                std::mem::transmute(at(0x0277_5560)),
                std::mem::transmute(at(0x0277_2490)),
                std::mem::transmute(at(0x0000_4b40)),
                std::mem::transmute(at(0x04d9_dab0)),
            )
        };
        let the_lock = at(0x0789_5ab8);
        let (mut state, mut reused) = (0u32, 0u8);
        let mut pieces: Option<Pieces> = None;
        unsafe {
            lock(the_lock);
            alloc(&mut state, &mut reused, 1);
            if state != 0 && state != u32::MAX {
                clear(state);
                add_look(state, asked as *const u8, 0, 0);
                let entry = get(state) as usize;
                if entry >= 0x1_0000
                    && let (Some(count), Some(pairs)) = (
                        mem_u32(entry + 0x4c).filter(|n| *n <= 128),
                        mem_u64(entry + 0x50),
                    )
                {
                    pieces = (0..count as usize)
                        .map(|i| {
                            Some((
                                mem_u32(pairs as usize + i * 8)?,
                                mem_u32(pairs as usize + i * 8 + 4)?,
                            ))
                        })
                        .collect();
                }
                clear(state);
                release(state);
            }
            unlock(the_lock);
        }
        if let Ok(mut seen) = PIECES_SEEN.lock()
            && seen.len() < 4096
        {
            seen.push(((id, filed), pieces.clone()));
        }
        pieces
    }

    unsafe extern "C" fn outfit_entered(regs: *mut Regs) {
        let regs = unsafe { &mut *regs };
        if regs.rcx < 0x1_0000 {
            return;
        }
        // Read-only inside hook: NEVER call `take()`/`LOAD_LOOK` here (would bypass UI debounce
        // and crash if called off the main simulation thread!).
        let record = mem_u64(regs.rcx as usize + 0x20);
        let Some(lead) = record.and_then(lead_of_record) else {
            if let Some(lead) = record.and_then(|r| {
                LEAD_STATE
                    .iter()
                    .find(|l| l.played() && r != 0 && l.other_record.load(Relaxed) as u64 == r)
            }) {
                swap_in(lead, regs);
            }
            return;
        };
        if let Some(look_ptr) = lead.worn(regs.rdx) {
            lead.files_this_session(look_ptr);
            regs.rdx = look_ptr;
        }
    }

    unsafe extern "C" fn dress_called(regs: *mut Regs) {
        let regs = unsafe { &mut *regs };
        regs.rax = 0;
        if regs.rcx < 0x1_0000 {
            return;
        }
        let Some(lead) = mem_u64(regs.rcx as usize + 0x20).and_then(lead_of_record) else {
            return;
        };
        if lead.worn(regs.rdx).is_none() {
            return;
        }
        let mut look_bytes = [0u8; 12];
        if !mem_bytes(regs.rdx as usize, &mut look_bytes) {
            return;
        }
        let asked = (regs.rcx, look_bytes, regs.r8 as u8, regs.r9 as u32);
        let now = Instant::now();
        let Ok(mut last) = WEARS_LAST.lock() else {
            return;
        };
        let composed = look_bytes[8] & 0xf == 3;
        if let Some((before, when)) = last.as_ref()
            && !composed
            && *before == asked
            && now.duration_since(*when) < WEARS_RUN
        {
            regs.rax = 1;
        }
        *last = Some((asked, now));
    }

    unsafe extern "C" fn build_entered(regs: *mut Regs) {
        let regs = unsafe { &mut *regs };
        // `BUILD_PED` frequently runs on RAGE9 ped-factory worker threads with zeroed TLS!
        // Keep this hook 100% read-only (zero `LOAD_LOOK` / zero `take()`).
        let number = (regs.rcx as u32 & NO_MODEL) as usize;
        let Some(lead) = LEAD_STATE
            .iter()
            .find(|l| l.record.load(Relaxed) != 0 && l.number.load(Relaxed) == number)
        else {
            if let Some(lead) = LEAD_STATE.iter().find(|l| {
                l.played()
                    && number != NO_MODEL as usize
                    && l.other_number.load(Relaxed) == number
            }) {
                swap_in(lead, regs);
            }
            return;
        };
        if let Some(look_ptr) = lead.worn(regs.rdx) {
            lead.files_this_session(look_ptr);
            regs.rdx = look_ptr;
        }
    }

    unsafe extern "C" fn create_entered(_regs: *mut Regs) {
        if IN_TICK.load(Relaxed) {
            return;
        }
        // New session: clear session-scoped streaming dedup & piece caches cleanly.
        if let Ok(mut asked) = ASKED_FILES.lock() {
            asked.clear();
        }
        for lead in &LEAD_STATE {
            PENDING_RETRY_COUNT[lead.index].store(0, Relaxed);
            lead.loaded.store(false, Relaxed);
            lead.stand_in_asked.store(false, Relaxed);
            if is_main_thread() {
                if lead.prepare_on_main_thread() {
                    let _ = ask_files_dedup(
                        lead.number.load(Relaxed) as u32,
                        lead.look.load(Relaxed),
                    );
                } else if swapped(lead.index)
                    && !restore()
                    && lead.known()
                    && lead.own_look.load(Relaxed) != 0
                {
                    let _ = ask_files_dedup(
                        lead.number.load(Relaxed) as u32,
                        lead.own_look.load(Relaxed),
                    );
                }
                if lead.played() {
                    lead.stand_in_files();
                }
            } else {
                PENDING_FILES_SYNC[lead.index].store(true, Relaxed);
                if lead.played() {
                    PENDING_STANDIN_SYNC[lead.index].store(true, Relaxed);
                }
            }
        }
        if let Ok(mut last) = WEARS_LAST.lock() {
            *last = None;
        }
        if let Ok(mut seen) = PIECES_SEEN.lock() {
            seen.clear();
        }
        if let Ok(mut said) = GUARDED.lock() {
            said.clear();
        }
    }

    /// Game main-thread tick with 4-layer crash shield:
    /// 1. Captures `MAIN_TID` so `LOAD_LOOK` NEVER runs on worker threads (`BUILD_PED` etc.).
    /// 2. Enforces 500 ms UI debounce & 800 ms live-apply cooldown.
    /// 3. Deduplicates `(model_number, look_12b)` requests per session.
    /// 4. Retries `deferred` dress calls gently on the main thread while assets stream in.
    unsafe extern "C" fn tick(_regs: *mut Regs) {
        let tid = unsafe { GetCurrentThreadId() };
        if MAIN_TID.load(Relaxed) != tid {
            MAIN_TID.store(tid, Relaxed);
        }
        if TICKS.fetch_add(1, Relaxed) == 0 {
            log_line(&format!(
                "built-in protagonist swap tick active (main_tid={tid})"
            ));
        }
        if IN_TICK.swap(true, Relaxed) {
            return;
        }
        // Never dress or swap protagonist outfits while the player is morphed into an animal!
        if crate::hook::is_animal_player() {
            IN_TICK.store(false, Relaxed);
            return;
        }

        let cur_ms = now_ms();

        // Drain deferred main-thread file syncs queued by worker threads.
        for lead in &LEAD_STATE {
            let i = lead.index;
            if PENDING_FILES_SYNC[i].swap(false, Relaxed) {
                if lead.is_ready_to_wear() {
                    let look_ptr = lead.look.load(Relaxed);
                    if ask_files_dedup(lead.number.load(Relaxed) as u32, look_ptr) {
                        lead.loaded.store(true, Relaxed);
                    }
                } else if swapped(i)
                    && !restore()
                    && lead.known()
                    && lead.own_look.load(Relaxed) != 0
                {
                    let _ = ask_files_dedup(
                        lead.number.load(Relaxed) as u32,
                        lead.own_look.load(Relaxed),
                    );
                }
            }
            if PENDING_STANDIN_SYNC[i].swap(false, Relaxed) && lead.played() {
                lead.stand_in_files();
            }
            // Inspect any uncached composed appearance seen by `BUILD_PED` on a worker thread
            // while this lead is reverted to default; if it's an old swapped NPC outfit (e.g. Mandy),
            // force a clean main-thread `take_off()` revert!
            let deferred_h12 = PENDING_REVERT_CHECK[i]
                .try_lock()
                .ok()
                .and_then(|mut slot| slot.take());
            if let Some(h12) = deferred_h12
                && !lead.is_ready_to_wear()
                && swapped(i)
                && lead.known()
            {
                let own = lead.own_look.load(Relaxed) as u64;
                if own != 0
                    && let Some(pieces) = look_pieces(h12.as_ptr() as u64)
                {
                    let needs_revert = if i == 0 {
                        !lucias_body(&pieces) && !part_of_hers(&pieces)
                    } else {
                        look_pieces(own).is_some_and(|whole| {
                            let held = whole.iter().filter(|p| pieces.contains(p)).count();
                            !whole.is_empty() && held * 3 < whole.len() * 2
                        })
                    };
                    if needs_revert {
                        FORCE_REAPPLY[i].store(true, Relaxed);
                    }
                }
            }
        }

        let last_edit = LAST_UI_EDIT_MS.load(Relaxed);
        let last_apply = LAST_LIVE_APPLY_MS.load(Relaxed);
        let edit_settled = last_edit == 0 || cur_ms.saturating_sub(last_edit) >= UI_DEBOUNCE_MS;
        let cooldown_ok =
            last_apply == 0 || cur_ms.saturating_sub(last_apply) >= LIVE_APPLY_COOLDOWN_MS;

        if !edit_settled || !cooldown_ok {
            IN_TICK.store(false, Relaxed);
            return;
        }

        let mut applied_any = false;
        for lead in &LEAD_STATE {
            let i = lead.index;
            let key = character(i).key;
            let now_tuple = (key, look(i), restore() || key == 0);
            let forced = FORCE_REAPPLY[i].load(Relaxed);
            let before = {
                let Ok(mut seen) = lead.seen.lock() else {
                    continue;
                };
                if seen.is_none() {
                    // Initial session startup: ALWAYS resolve `own_look`/`record` for BOTH leads
                    // so `worn()` and live reverts work immediately even when booting with `mod=off`
                    // or `lucia=lucia` on a savegame that saved a swapped NPC outfit!
                    *seen = Some(now_tuple);
                    drop(seen);
                    let known = lead.known();
                    if !now_tuple.2 && lead.other.load(Relaxed) != key && known {
                        let _ = lead.prepare_on_main_thread();
                        applied_any = true;
                        break;
                    } else if now_tuple.2 && swapped(i) && known {
                        lead.take_off();
                        applied_any = true;
                        break;
                    }
                    continue;
                }
                if *seen == Some(now_tuple) && !forced {
                    continue;
                }
                seen.replace(now_tuple)
            };
            let Some(before) = before else { continue };
            FORCE_REAPPLY[i].store(false, Relaxed);
            applied_any = true;
            PENDING_RETRY_COUNT[i].store(0, Relaxed);
            if now_tuple.2 {
                if !before.2 || forced {
                    lead.take_off();
                }
            } else if lead.prepare_on_main_thread() {
                lead.put_on();
            } else {
                lead.take_off();
            }
            // Apply at most ONE lead per cooldown window so simultaneous swaps never overlap.
            break;
        }

        // Gentle retry when `dress_player` previously returned `deferred` while streaming in.
        if !applied_any {
            for lead in &LEAD_STATE {
                let i = lead.index;
                let rem = PENDING_RETRY_COUNT[i].load(Relaxed);
                if rem == 0 {
                    continue;
                }
                let due = PENDING_RETRY_AT_MS[i].load(Relaxed);
                if cur_ms < due {
                    continue;
                }
                let want_off = restore() || character(i).key == 0;
                let look_ptr = if want_off {
                    lead.own_look.load(Relaxed)
                } else if lead.is_ready_to_wear() {
                    lead.look.load(Relaxed)
                } else {
                    0
                };
                if look_ptr != 0 {
                    let what = if want_off { "default" } else { character(i).name };
                    let taken = lead.dress_player(look_ptr, what);
                    if taken || rem <= 1 {
                        PENDING_RETRY_COUNT[i].store(0, Relaxed);
                    } else {
                        PENDING_RETRY_COUNT[i].store(rem - 1, Relaxed);
                        PENDING_RETRY_AT_MS[i].store(cur_ms.saturating_add(DEFERRED_RETRY_MS), Relaxed);
                    }
                    applied_any = true;
                    break;
                } else {
                    PENDING_RETRY_COUNT[i].store(0, Relaxed);
                }
            }
        }

        if applied_any {
            LAST_LIVE_APPLY_MS.store(cur_ms.max(1), Relaxed);
        } else {
            PENDING_DEBOUNCE.store(false, Relaxed);
        }
        IN_TICK.store(false, Relaxed);
    }

    fn code_ready(base: usize) -> bool {
        let check = |rva: usize, bytes: &[u8]| {
            let mut b = vec![0u8; bytes.len()];
            mem_bytes(base + rva, &mut b) && b == bytes
        };
        let call = |site: usize, target: usize| {
            let mut b = [0u8; 5];
            mem_bytes(base + site, &mut b) && is_call_to(&b, base + site, base + target)
        };
        check(APPLY_OUTFIT, &APPLY_OUTFIT_PROLOGUE)
            && check(BUILD_PED, &BUILD_PED_PROLOGUE)
            && check(CREATE_PLAYER, &CREATE_PLAYER_PROLOGUE)
            && call(WRAPPER_DRESS_SITE, APPLY_OUTFIT)
            && call(EVERY_FRAME_SITE, EVERY_FRAME_TARGET)
    }

    fn external_protag_dll_loaded() -> bool {
        let name: Vec<u16> = "protagonist-swap.dll\0".encode_utf16().collect();
        unsafe { !GetModuleHandleW(name.as_ptr()).is_null() }
    }

    pub fn try_install_impl(base: usize) -> Result<(), String> {
        if external_protag_dll_loaded() {
            EXTERNAL_DLL_SEEN.store(true, Relaxed);
            set_status_note("Standalone protagonist-swap.dll loaded — remove from Larp\\mods\\");
            return Err("external protagonist-swap.dll already loaded".into());
        }
        if !code_ready(base) {
            set_status_note("Waiting for 1.0.2.1 outfit routines");
            return Err("title code not ready for protagonist swap hooks".into());
        }
        BASE.store(base, Relaxed);
        let patches: Vec<Patch> = vec![
            hook_entry(
                base + APPLY_OUTFIT,
                &APPLY_OUTFIT_PROLOGUE,
                outfit_entered,
                "pswap dress",
            )?,
            hook_entry(
                base + BUILD_PED,
                &BUILD_PED_PROLOGUE,
                build_entered,
                "pswap build",
            )?,
            redirect_call(
                base + WRAPPER_DRESS_SITE,
                base + APPLY_OUTFIT,
                dress_called,
                true,
                "pswap repeat filter",
            )?,
            hook_entry(
                base + CREATE_PLAYER,
                &CREATE_PLAYER_PROLOGUE,
                create_entered,
                "pswap session",
            )?,
            redirect_call(
                base + EVERY_FRAME_SITE,
                base + EVERY_FRAME_TARGET,
                tick,
                false,
                "pswap tick",
            )?,
        ];
        write_live(&patches, false)?;
        if let Ok(mut g) = ACTIVE_PATCHES.lock() {
            *g = patches;
        }
        HOOKS_INSTALLED.store(true, Relaxed);
        set_status_note("5 hooks ACTIVE • 450ms crash-guard • 0 F5 conflict");
        log_line("installed 5 built-in protagonist swap hooks cleanly");
        Ok(())
    }

    pub fn uninstall_impl() {
        if !HOOKS_INSTALLED.swap(false, Relaxed) {
            return;
        }
        let patches = ACTIVE_PATCHES
            .lock()
            .map(|mut g| std::mem::take(&mut *g))
            .unwrap_or_default();
        if !patches.is_empty() {
            let _ = write_live(&patches, true);
        }
        set_status_note("Uninstalled");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ini_roundtrip_and_roster_cycling_work() {
        let dir = std::env::temp_dir().join("larp_pswap_unit_test");
        let _ = std::fs::remove_dir_all(&dir);
        init(&dir);

        assert_eq!(roster(0).len(), 5);
        assert_eq!(roster(1).len(), 6);

        let name_l = cycle_character(0, 2); // Lucia -> Mandy
        assert_eq!(name_l, "Mandy");
        assert!(swapped(0));
        assert!(PENDING_DEBOUNCE.load(Relaxed));

        let name_j = cycle_character(1, 1); // Jason -> Cal
        assert_eq!(name_j, "Cal");
        assert!(swapped(1));

        let look_res = cycle_look(0, 3);
        assert_eq!(look_res, Some((3, 0)));
        assert_eq!(wardrobe(0), Wardrobe::Off);

        assert!(toggle_wardrobe(0));
        assert_ne!(wardrobe(0), Wardrobe::Off);

        assert!(toggle_swap_places());
        assert!(swap_places());

        assert_eq!(summary_badge().as_deref(), Some("Mandy/Cal"));

        let written = std::fs::read_to_string(ini_path()).expect("ini written");
        assert!(written.contains("lucia = mandy"));
        assert!(written.contains("jason = cal"));
        assert!(written.contains("swap_places = on"));

        reset_both_to_default();
        assert_eq!(character(0).id, "lucia");
        assert_eq!(character(1).id, "jason");
        assert!(!swap_places());
        // Explicit revert/toggle actions must arm `FORCE_REAPPLY` so live world companion peds
        // (e.g. Lucia standing next to Jason) are ALWAYS redressed even if `seen` already matched!
        assert!(FORCE_REAPPLY[0].swap(false, Relaxed));
        assert!(FORCE_REAPPLY[1].swap(false, Relaxed));
        set_enabled(false);
        assert!(FORCE_REAPPLY[0].swap(false, Relaxed));
        assert!(FORCE_REAPPLY[1].swap(false, Relaxed));
        set_enabled(true);
        assert!(FORCE_REAPPLY[0].swap(false, Relaxed));
        assert!(FORCE_REAPPLY[1].swap(false, Relaxed));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
