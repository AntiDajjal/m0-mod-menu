//! Restart-free GTA VI 1.0.2.1 `SettingsManager` live-apply bridge for VODKA (`skuza-oss/vodka`).
//!
//! Chains cleanly onto `frame_settings_mgr_apply` (`title + 0x1D7_0C40`) and
//! `frame_settings_mgr_needs_update` (`title + 0x4F_6C90`), whether VODKA has already installed
//! its `E9 rel32 -> FF 25 <vodka_fn>` relay stub or the function is still untouched.
//!
//! Verified upstream offsets (`skuza-oss/vodka/crates/larp-game/src/hooks.rs`):
//! - `BLOCK_SIZE`       = `0x6F8`
//! - `RVA_APPLY`        = `0x1D7_0C40` (`push r15..rbx`, 12 bytes)
//! - `RVA_NEEDS_UPDATE` = `0x4F_6C90` (`mov edx, [rcx+0x840]; mov al, 1`, 8 bytes)
//! - `CURRENT_AT`       = `+0x848`
//! - `PENDING_FLAG_AT`  = `+0x2488` (`u8`)
//! - `RESTART_FLAG_AT`  = `+0x248B` (`u8`)
//! - `SET_SLOT`         = vtable `+0x40` (`extern "system" fn(manager: usize, block: usize) -> u8`)
//!
//! Safety invariants:
//! - Validates prologue bytes (direct or inside VODKA's relay copy) before writing any hook.
//! - Overrides `SettingsManager` fields ONLY during an active live benchmark trial or final apply.
//! - Snapshots the exact `0x6F8`-byte baseline block and original density floats once so cancel,
//!   timeout, or pipe disconnect restores the exact prior runtime state atomically.

use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::Mutex;

use crate::trainer;

pub const BLOCK_SIZE: usize = 0x6F8;
pub const RVA_APPLY: usize = 0x1D7_0C40;
pub const RVA_NEEDS_UPDATE: usize = 0x4F_6C90;
pub const CURRENT_AT: usize = 0x848;
pub const PENDING_FLAG_AT: usize = 0x2488;
pub const RESTART_FLAG_AT: usize = 0x248B;
pub const SET_SLOT: usize = 0x40;

const APPLY_PROLOGUE: [u8; 12] = [
    0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53,
];
const NEEDS_UPDATE_PROLOGUE: [u8; 8] = [0x8B, 0x91, 0x40, 0x08, 0x00, 0x00, 0xB0, 0x01];

/// Storage type of a field inside GTA VI's `0x6F8`-byte settings block.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldKind {
    Bool,
    U32,
    I32,
    F32,
}

/// A single validated field patch inside the `0x6F8`-byte settings block.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FieldPatch {
    pub offset: usize,
    pub kind: FieldKind,
    pub value: f64,
}

impl FieldPatch {
    #[inline]
    pub const fn byte_len(self) -> usize {
        match self.kind {
            FieldKind::Bool => 1,
            FieldKind::U32 | FieldKind::I32 | FieldKind::F32 => 4,
        }
    }
}

/// Status snapshot exposed to the IPC server and diagnostics.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SettingsBridgeStatus {
    pub hooked: bool,
    pub chained_vodka: bool,
    pub manager_captured: bool,
    pub baseline_captured: bool,
    pub trial_override_active: bool,
    pub apply_calls: u64,
    pub commits_given: u64,
}

/// Applies validated `FieldPatch` entries into a `0x6F8`-byte settings block copy.
/// Rejects any out-of-bounds offset or non-finite value without partially modifying `block`.
pub fn apply_field_patches_to_block(
    block: &mut [u8; BLOCK_SIZE],
    patches: &[FieldPatch],
) -> Result<usize, &'static str> {
    for p in patches {
        if !p.value.is_finite() {
            return Err("Non-finite field patch value");
        }
        if p.offset.saturating_add(p.byte_len()) > BLOCK_SIZE {
            return Err("Field patch offset out of settings block bounds");
        }
    }
    for p in patches {
        let end = p.offset + p.byte_len();
        match p.kind {
            FieldKind::Bool => {
                block[p.offset] = u8::from(p.value != 0.0);
            }
            FieldKind::U32 => {
                let v = (p.value.round().max(0.0).min(f64::from(u32::MAX))) as u32;
                block[p.offset..end].copy_from_slice(&v.to_le_bytes());
            }
            FieldKind::I32 => {
                let v = (p.value.round().clamp(f64::from(i32::MIN), f64::from(i32::MAX))) as i32;
                block[p.offset..end].copy_from_slice(&v.to_le_bytes());
            }
            FieldKind::F32 => {
                let v = p.value as f32;
                block[p.offset..end].copy_from_slice(&v.to_le_bytes());
            }
        }
    }
    Ok(patches.len())
}

/// Reads a single field out of a `0x6F8`-byte settings block copy.
pub fn read_field_from_block(block: &[u8; BLOCK_SIZE], offset: usize, kind: FieldKind) -> Option<f64> {
    let len = match kind {
        FieldKind::Bool => 1,
        FieldKind::U32 | FieldKind::I32 | FieldKind::F32 => 4,
    };
    if offset.saturating_add(len) > BLOCK_SIZE {
        return None;
    }
    let val = match kind {
        FieldKind::Bool => f64::from(block[offset]),
        FieldKind::U32 => f64::from(u32::from_le_bytes([
            block[offset],
            block[offset + 1],
            block[offset + 2],
            block[offset + 3],
        ])),
        FieldKind::I32 => f64::from(i32::from_le_bytes([
            block[offset],
            block[offset + 1],
            block[offset + 2],
            block[offset + 3],
        ])),
        FieldKind::F32 => f64::from(f32::from_le_bytes([
            block[offset],
            block[offset + 1],
            block[offset + 2],
            block[offset + 3],
        ])),
    };
    Some(val)
}

#[derive(Default)]
struct PendingCommit {
    patches: Vec<FieldPatch>,
    restore_touched_from_baseline: bool,
    commit_pending: bool,
}

struct BridgeState {
    installed: bool,
    chained_vodka: bool,
    title_base: u64,
    baseline_block: Option<Box<[u8; BLOCK_SIZE]>>,
    baseline_ped_densities: Option<Vec<(u64, f32)>>,
    baseline_veh_densities: Option<Vec<(u64, f32)>>,
    touched_offsets: Vec<(usize, FieldKind)>,
    pending: PendingCommit,
    // Restoration metadata for clean uninstall
    relay_apply_slot: Option<(usize, usize)>,
    relay_ask_slot: Option<(usize, usize)>,
}

impl Default for BridgeState {
    fn default() -> Self {
        Self {
            installed: false,
            chained_vodka: false,
            title_base: 0,
            baseline_block: None,
            baseline_ped_densities: None,
            baseline_veh_densities: None,
            touched_offsets: Vec::new(),
            pending: PendingCommit::default(),
            relay_apply_slot: None,
            relay_ask_slot: None,
        }
    }
}

static STATE: Mutex<BridgeState> = Mutex::new(BridgeState {
    installed: false,
    chained_vodka: false,
    title_base: 0,
    baseline_block: None,
    baseline_ped_densities: None,
    baseline_veh_densities: None,
    touched_offsets: Vec::new(),
    pending: PendingCommit {
        patches: Vec::new(),
        restore_touched_from_baseline: false,
        commit_pending: false,
    },
    relay_apply_slot: None,
    relay_ask_slot: None,
});

static ORIG_APPLY: AtomicUsize = AtomicUsize::new(0);
static ORIG_ASK: AtomicUsize = AtomicUsize::new(0);
static LIVE_MANAGER: AtomicUsize = AtomicUsize::new(0);
static HOOKED: AtomicBool = AtomicBool::new(false);
static COMMIT_QUEUED: AtomicBool = AtomicBool::new(false);
static SWEEP_ACTIVE: AtomicBool = AtomicBool::new(false);
static APPLY_CALLS: AtomicU64 = AtomicU64::new(0);
static COMMITS_GIVEN: AtomicU64 = AtomicU64::new(0);

/// Applies only `touched_offsets` restored from `baseline` and then `patches` onto a LIVE
/// `CURRENT_AT` settings block copy — leaving every unrelated byte in `live_block` untouched.
fn apply_targeted_patches_to_live_block(
    live_block: &mut [u8; BLOCK_SIZE],
    baseline: Option<&[u8; BLOCK_SIZE]>,
    touched_offsets: &[(usize, FieldKind)],
    restore_touched: bool,
    patches: &[FieldPatch],
) -> Result<usize, &'static str> {
    let mut combined = Vec::with_capacity(
        if restore_touched { touched_offsets.len() } else { 0 } + patches.len(),
    );
    if restore_touched && let Some(base_blk) = baseline {
        for &(offset, kind) in touched_offsets {
            if let Some(value) = read_field_from_block(base_blk, offset, kind) {
                combined.push(FieldPatch { offset, kind, value });
            }
        }
    }
    combined.extend_from_slice(patches);
    apply_field_patches_to_block(live_block, &combined)
}

#[inline]
pub fn is_hooked() -> bool {
    HOOKED.load(Ordering::Acquire)
}

pub fn status() -> SettingsBridgeStatus {
    let (chained, has_baseline) = STATE
        .lock()
        .map(|g| (g.chained_vodka, g.baseline_block.is_some()))
        .unwrap_or((false, false));
    SettingsBridgeStatus {
        hooked: HOOKED.load(Ordering::Acquire),
        chained_vodka: chained,
        manager_captured: LIVE_MANAGER.load(Ordering::Acquire) != 0,
        baseline_captured: has_baseline,
        trial_override_active: SWEEP_ACTIVE.load(Ordering::Acquire),
        apply_calls: APPLY_CALLS.load(Ordering::Relaxed),
        commits_given: COMMITS_GIVEN.load(Ordering::Relaxed),
    }
}

/// Requests a snapshot of the live `0x6F8`-byte `SettingsManager` block (and original density
/// multiplier globals) as the rollback baseline.
pub fn snapshot_baseline() -> Result<(), String> {
    let (base, rvas) = {
        let st = crate::state_lock().lock().unwrap_or_else(|e| e.into_inner());
        (st.title_base, st.rvas.clone())
    };
    let mut g = STATE.lock().map_err(|_| "settings_bridge mutex poisoned")?;

    let mgr = LIVE_MANAGER.load(Ordering::Acquire);
    if mgr != 0 {
        let mut buf = Box::new([0u8; BLOCK_SIZE]);
        if !read_block_safe(mgr + CURRENT_AT, &mut *buf) {
            return Err("Failed to read live SettingsManager block".into());
        }
        g.baseline_block = Some(buf);
        g.touched_offsets.clear();
    }

    if base != 0 && rvas.loaded {
        let mut reader = trainer::FastSafeReader::new();
        if g.baseline_ped_densities.is_none() {
            let mut ped_vals = Vec::new();
            for rva in [
                rvas.ped_density_mult_1,
                rvas.ped_density_mult_2,
                rvas.ped_density_mult_3,
                rvas.ped_density_mult_4,
                rvas.ped_density_mult_5,
                rvas.ped_density_mult_6,
            ] {
                if rva != 0
                    && let Some(v) = reader.read::<f32>((base + rva) as usize)
                    && v.is_finite()
                {
                    ped_vals.push((rva, v));
                }
            }
            if !ped_vals.is_empty() {
                g.baseline_ped_densities = Some(ped_vals);
            }
        }
        if g.baseline_veh_densities.is_none() {
            let mut veh_vals = Vec::new();
            for rva in [rvas.veh_density_mult_1, rvas.veh_density_mult_2] {
                if rva != 0
                    && let Some(v) = reader.read::<f32>((base + rva) as usize)
                    && v.is_finite()
                {
                    veh_vals.push((rva, v));
                }
            }
            if !veh_vals.is_empty() {
                g.baseline_veh_densities = Some(veh_vals);
            }
        }
    }
    Ok(())
}

/// Queues live `FieldPatch` entries onto the `SettingsManager` update hook and optionally writes
/// live crowd/traffic density globals immediately.
pub fn apply_live_patches(
    patches: &[FieldPatch],
    crowd_mult: Option<f32>,
    traffic_mult: Option<f32>,
) -> Result<bool, String> {
    // Validate patches up-front before touching any live state.
    let mut dummy = [0u8; BLOCK_SIZE];
    apply_field_patches_to_block(&mut dummy, patches).map_err(|e| e.to_owned())?;

    let mut applied_anything = false;
    let (base, rvas) = {
        let st = crate::state_lock().lock().unwrap_or_else(|e| e.into_inner());
        (st.title_base, st.rvas.clone())
    };
    if base != 0 && rvas.loaded {
        if let Some(cm) = crowd_mult {
            if trainer::direct_set_ped_density(base, &rvas, cm).is_ok() {
                applied_anything = true;
            }
        }
        if let Some(tm) = traffic_mult {
            if trainer::direct_set_veh_density(base, &rvas, tm).is_ok() {
                applied_anything = true;
            }
        }
    }

    if !patches.is_empty() {
        let mut g = STATE.lock().map_err(|_| "settings_bridge mutex poisoned")?;
        if g.baseline_block.is_none() {
            let mgr = LIVE_MANAGER.load(Ordering::Acquire);
            if mgr != 0 {
                let mut buf = Box::new([0u8; BLOCK_SIZE]);
                if read_block_safe(mgr + CURRENT_AT, &mut *buf) {
                    g.baseline_block = Some(buf);
                }
            }
        }
        for p in patches {
            let key = (p.offset, p.kind);
            if !g.touched_offsets.contains(&key) {
                g.touched_offsets.push(key);
            }
        }
        g.pending.patches = patches.to_vec();
        g.pending.restore_touched_from_baseline = true;
        g.pending.commit_pending = true;
        SWEEP_ACTIVE.store(true, Ordering::Release);
        COMMIT_QUEUED.store(true, Ordering::Release);
        applied_anything = true;
    }

    Ok(applied_anything)
}

/// Marks the active sweep complete so disconnect watchdogs won't roll back an `ApplyFinal` winner.
/// Leaves `COMMIT_QUEUED` / `commit_pending` untouched so the queued final commit runs next frame.
pub fn commit_override_release() {
    if let Ok(mut g) = STATE.lock() {
        g.touched_offsets.clear();
    }
    SWEEP_ACTIVE.store(false, Ordering::Release);
}

/// Atomically rolls ONLY the touched offsets in the live `SettingsManager` block and density
/// globals back to the baseline snapshot.
pub fn rollback_to_baseline() -> Result<(), String> {
    let (base, rvas) = {
        let st = crate::state_lock().lock().unwrap_or_else(|e| e.into_inner());
        (st.title_base, st.rvas.clone())
    };
    let mut g = STATE.lock().map_err(|_| "settings_bridge mutex poisoned")?;
    SWEEP_ACTIVE.store(false, Ordering::Release);

    let mut restore_patches = Vec::new();
    if let Some(ref base_blk) = g.baseline_block {
        for &(offset, kind) in &g.touched_offsets {
            if let Some(value) = read_field_from_block(base_blk, offset, kind) {
                restore_patches.push(FieldPatch { offset, kind, value });
            }
        }
    }
    g.touched_offsets.clear();
    g.pending.restore_touched_from_baseline = false;

    if !restore_patches.is_empty() && HOOKED.load(Ordering::Acquire) {
        g.pending.patches = restore_patches;
        g.pending.commit_pending = true;
        COMMIT_QUEUED.store(true, Ordering::Release);
    } else {
        g.pending.patches.clear();
        g.pending.commit_pending = false;
        COMMIT_QUEUED.store(false, Ordering::Release);
    }

    if base != 0 && rvas.loaded {
        if let Some(ref ped_vals) = g.baseline_ped_densities {
            for &(rva, v) in ped_vals {
                let _ = trainer::safe_write::<f32>((base + rva) as usize, v);
            }
        }
        if let Some(ref veh_vals) = g.baseline_veh_densities {
            for &(rva, v) in veh_vals {
                let _ = trainer::safe_write::<f32>((base + rva) as usize, v);
            }
        }
    }
    Ok(())
}

#[cfg(windows)]
fn read_block_safe(addr: usize, dst: &mut [u8]) -> bool {
    use windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory;
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    if addr < 0x10000 {
        return false;
    }
    let mut got = 0usize;
    let ok = unsafe {
        ReadProcessMemory(
            GetCurrentProcess(),
            addr as *const _,
            dst.as_mut_ptr().cast(),
            dst.len(),
            &mut got,
        ) != 0
    };
    ok && got == dst.len()
}

#[cfg(not(windows))]
fn read_block_safe(_addr: usize, _dst: &mut [u8]) -> bool {
    false
}

/// Attempts to install (or chain onto VODKA's existing relay for) `frame_settings_mgr_apply`
/// and `frame_settings_mgr_needs_update`.
#[cfg(windows)]
pub fn try_install(title_base: usize) -> Result<bool, String> {
    if title_base < 0x10000 {
        return Err("Invalid title base".into());
    }
    if HOOKED.load(Ordering::Acquire) {
        return Ok(true);
    }
    let mut g = STATE.lock().map_err(|_| "settings_bridge mutex poisoned")?;
    if g.installed {
        return Ok(true);
    }
    g.title_base = title_base as u64;

    let apply_addr = title_base + RVA_APPLY;
    let ask_addr = title_base + RVA_NEEDS_UPDATE;

    // Only chain onto VODKA's verified E9 -> FF 25 relay stubs (zero conflict with VODKA F10,
    // and avoids unsafe 14-byte inline overwrites of shorter prologues).
    let apply_relay = detect_vodka_relay(apply_addr, Some(&APPLY_PROLOGUE));
    let ask_relay = detect_vodka_relay(ask_addr, Some(&NEEDS_UPDATE_PROLOGUE));

    if let (Some((apply_ptr_slot, orig_apply_fn)), Some((ask_ptr_slot, orig_ask_fn))) =
        (apply_relay, ask_relay)
    {
        ORIG_APPLY.store(orig_apply_fn, Ordering::Release);
        ORIG_ASK.store(orig_ask_fn, Ordering::Release);
        if write_ptr_slot(apply_ptr_slot, hook_apply as *const () as usize)
            && write_ptr_slot(ask_ptr_slot, hook_needs_update as *const () as usize)
        {
            g.relay_apply_slot = Some((apply_ptr_slot, orig_apply_fn));
            g.relay_ask_slot = Some((ask_ptr_slot, orig_ask_fn));
            g.chained_vodka = true;
            g.installed = true;
            HOOKED.store(true, Ordering::Release);
            crate::log_trainer_once(&format!(
                "SettingsBridge chained onto VODKA SettingsManager relays @ 0x{title_base:X}"
            ));
            return Ok(true);
        }
        // Roll back apply slot if ask slot write failed.
        let _ = write_ptr_slot(apply_ptr_slot, orig_apply_fn);
        return Err("Failed to patch VODKA relay pointer slot".into());
    }

    Ok(false)
}

#[cfg(not(windows))]
pub fn try_install(_title_base: usize) -> Result<bool, String> {
    Ok(false)
}

#[cfg(windows)]
pub fn uninstall() {
    let _ = rollback_to_baseline();
    let Ok(mut g) = STATE.lock() else {
        return;
    };
    if let Some((slot, orig)) = g.relay_apply_slot.take() {
        let _ = write_ptr_slot(slot, orig);
    }
    if let Some((slot, orig)) = g.relay_ask_slot.take() {
        let _ = write_ptr_slot(slot, orig);
    }
    g.installed = false;
    g.chained_vodka = false;
    HOOKED.store(false, Ordering::Release);
}

#[cfg(not(windows))]
pub fn uninstall() {
    HOOKED.store(false, Ordering::Release);
}

#[cfg(windows)]
fn detect_vodka_relay(func_addr: usize, expected_prefix: Option<&[u8]>) -> Option<(usize, usize)> {
    let mut head = [0u8; 5];
    if !read_block_safe(func_addr, &mut head) || head[0] != 0xE9 {
        return None;
    }
    let rel32 = i32::from_le_bytes([head[1], head[2], head[3], head[4]]);
    let relay = ((func_addr + 5) as isize).wrapping_add(rel32 as isize) as usize;
    if relay < 0x10000 {
        return None;
    }
    // VODKA relay layout: [FF 25 00 00 00 00] [imm64 target] [displaced original...]
    let mut stub = [0u8; 30];
    if !read_block_safe(relay, &mut stub) {
        return None;
    }
    if stub[0..6] != [0xFF, 0x25, 0x00, 0x00, 0x00, 0x00] {
        return None;
    }
    if let Some(prefix) = expected_prefix {
        let end = 14 + prefix.len();
        if end > stub.len() || &stub[14..end] != prefix {
            return None;
        }
    }
    let target_fn = u64::from_le_bytes([
        stub[6], stub[7], stub[8], stub[9], stub[10], stub[11], stub[12], stub[13],
    ]) as usize;
    if target_fn < 0x10000 {
        return None;
    }
    Some((relay + 6, target_fn))
}

#[cfg(windows)]
fn write_ptr_slot(slot_addr: usize, new_ptr: usize) -> bool {
    restore_bytes(slot_addr, &new_ptr.to_le_bytes())
}

#[cfg(windows)]
fn restore_bytes(target: usize, bytes: &[u8]) -> bool {
    use windows_sys::Win32::System::Diagnostics::Debug::FlushInstructionCache;
    use windows_sys::Win32::System::Memory::{PAGE_EXECUTE_READWRITE, VirtualProtect};
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    let mut old_prot = 0u32;
    let ok = unsafe {
        VirtualProtect(
            target as *const _,
            bytes.len(),
            PAGE_EXECUTE_READWRITE,
            &mut old_prot,
        ) != 0
    };
    if !ok {
        return false;
    }
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), target as *mut u8, bytes.len());
        let mut tmp = 0u32;
        let _ = VirtualProtect(target as *const _, bytes.len(), old_prot, &mut tmp);
        let _ = FlushInstructionCache(GetCurrentProcess(), target as *const _, bytes.len());
    }
    true
}

/// Pure read-only observer on `frame_settings_mgr_apply` — captures `LIVE_MANAGER` without
/// ever replacing `settings` with a stack pointer or racing VODKA's own `applying()` hook.
#[cfg(windows)]
extern "system" fn hook_apply(manager: usize, settings: usize, flag: u32) -> u64 {
    if manager > 0x10000 {
        LIVE_MANAGER.store(manager, Ordering::Release);
    }
    APPLY_CALLS.fetch_add(1, Ordering::Relaxed);
    let orig_ptr = ORIG_APPLY.load(Ordering::Acquire);
    let orig: extern "system" fn(usize, usize, u32) -> u64 =
        unsafe { std::mem::transmute(orig_ptr) };
    orig(manager, settings, flag)
}

#[cfg(windows)]
extern "system" fn hook_needs_update(manager: usize) -> u64 {
    if manager > 0x10000 {
        LIVE_MANAGER.store(manager, Ordering::Release);
    }
    if COMMIT_QUEUED.load(Ordering::Acquire) && manager > 0x10000 {
        let busy = unsafe {
            let p = *((manager + PENDING_FLAG_AT) as *const u8);
            let r = *((manager + RESTART_FLAG_AT) as *const u8);
            p != 0 || r != 0
        };
        if !busy
            && let Ok(mut g) = STATE.try_lock()
            && g.pending.commit_pending
        {
            // ALWAYS start from the LIVE `CURRENT_AT` block so unrelated runtime fields are never
            // reverted to a stale snapshot (which could trigger unintended `When::Reset` diffs!).
            let mut copy = [0u128; BLOCK_SIZE.div_ceil(16)];
            let dst = unsafe {
                std::slice::from_raw_parts_mut(copy.as_mut_ptr().cast::<u8>(), BLOCK_SIZE)
            };
            unsafe {
                std::ptr::copy_nonoverlapping(
                    (manager + CURRENT_AT) as *const u8,
                    dst.as_mut_ptr(),
                    BLOCK_SIZE,
                );
            }
            let patches = std::mem::take(&mut g.pending.patches);
            let restore_touched = g.pending.restore_touched_from_baseline;
            g.pending.restore_touched_from_baseline = false;
            g.pending.commit_pending = false;
            let touched = if restore_touched {
                g.touched_offsets.clone()
            } else {
                Vec::new()
            };
            let base_opt = if restore_touched {
                g.baseline_block.as_deref().copied()
            } else {
                None
            };
            COMMIT_QUEUED.store(false, Ordering::Release);
            drop(g);

            if let Ok(block_mut) = <&mut [u8; BLOCK_SIZE]>::try_from(dst)
                && (!patches.is_empty() || !touched.is_empty())
            {
                let _ = apply_targeted_patches_to_live_block(
                    block_mut,
                    base_opt.as_ref(),
                    &touched,
                    restore_touched,
                    &patches,
                );
            }
            unsafe {
                let vtable = *(manager as *const usize);
                if vtable > 0x10000 {
                    let set_fn: extern "system" fn(usize, usize) -> u8 =
                        std::mem::transmute(*((vtable + SET_SLOT) as *const usize));
                    let _ = set_fn(manager, copy.as_ptr() as usize);
                    COMMITS_GIVEN.fetch_add(1, Ordering::Relaxed);
                }
            }
        }
    }
    let orig_ptr = ORIG_ASK.load(Ordering::Acquire);
    let orig: extern "system" fn(usize) -> u64 = unsafe { std::mem::transmute(orig_ptr) };
    orig(manager)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn field_patch_bounds_and_roundtrip_encoding() {
        let mut blk = [0u8; BLOCK_SIZE];
        let patches = [
            FieldPatch { offset: 0x4a8, kind: FieldKind::I32, value: 3.0 }, // GI ultra
            FieldPatch { offset: 0x619, kind: FieldKind::Bool, value: 1.0 }, // VRS on
            FieldPatch { offset: 0x524, kind: FieldKind::F32, value: 0.75 }, // lod_scale
            FieldPatch { offset: 0x660, kind: FieldKind::U32, value: 60.0 }, // frame_rate
        ];
        assert_eq!(apply_field_patches_to_block(&mut blk, &patches), Ok(4));
        assert_eq!(read_field_from_block(&blk, 0x4a8, FieldKind::I32), Some(3.0));
        assert_eq!(read_field_from_block(&blk, 0x619, FieldKind::Bool), Some(1.0));
        assert!((read_field_from_block(&blk, 0x524, FieldKind::F32).unwrap() - 0.75).abs() < 1e-5);
        assert_eq!(read_field_from_block(&blk, 0x660, FieldKind::U32), Some(60.0));

        // Out-of-bounds patch fails atomically without mutating prior bytes
        let before = blk;
        let bad = [
            FieldPatch { offset: 0x4a8, kind: FieldKind::I32, value: 0.0 },
            FieldPatch { offset: BLOCK_SIZE - 2, kind: FieldKind::U32, value: 1.0 },
        ];
        assert!(apply_field_patches_to_block(&mut blk, &bad).is_err());
        assert_eq!(blk, before);

        // Non-finite value rejected atomically
        let bad_nan = [FieldPatch { offset: 0x524, kind: FieldKind::F32, value: f64::NAN }];
        assert!(apply_field_patches_to_block(&mut blk, &bad_nan).is_err());
        assert_eq!(blk, before);
    }

    #[test]
    fn targeted_patch_preserves_unrelated_live_block_bytes() {
        let mut baseline = [0u8; BLOCK_SIZE];
        // Baseline has bvh_quality (0x4f8) = 2, vrs (0x619) = 0, GI (0x4a8) = 3
        let _ = apply_field_patches_to_block(
            &mut baseline,
            &[
                FieldPatch { offset: 0x4f8, kind: FieldKind::I32, value: 2.0 },
                FieldPatch { offset: 0x619, kind: FieldKind::Bool, value: 0.0 },
                FieldPatch { offset: 0x4a8, kind: FieldKind::I32, value: 3.0 },
            ],
        );

        // Live block drifted: unrelated field GI (0x4a8) changed to 1, and bvh (0x4f8) set to 0
        let mut live = baseline;
        let _ = apply_field_patches_to_block(
            &mut live,
            &[
                FieldPatch { offset: 0x4f8, kind: FieldKind::I32, value: 0.0 },
                FieldPatch { offset: 0x4a8, kind: FieldKind::I32, value: 1.0 },
            ],
        );

        // Restore ONLY touched offsets [0x4f8, 0x619] and apply new patch on 0x619 = 1
        let touched = [(0x4f8, FieldKind::I32), (0x619, FieldKind::Bool)];
        let new_patches = [FieldPatch { offset: 0x619, kind: FieldKind::Bool, value: 1.0 }];
        assert_eq!(
            apply_targeted_patches_to_live_block(&mut live, Some(&baseline), &touched, true, &new_patches),
            Ok(3)
        );
        assert_eq!(read_field_from_block(&live, 0x4f8, FieldKind::I32), Some(2.0));
        assert_eq!(read_field_from_block(&live, 0x619, FieldKind::Bool), Some(1.0));
        // Unrelated live field GI (0x4a8) must stay 1 (NOT reverted to baseline's 3!)
        assert_eq!(read_field_from_block(&live, 0x4a8, FieldKind::I32), Some(1.0));
    }
}
