//! In-memory **RTX 40-series (Ada Lovelace) DLSS-G Temporal Midpoint Fix** for 3x / 4x / 6x MFG.
//!
//! ### Problem
//! Larp v1.2.4's built-in `LARP_MFG_UNLOCKER=1` opens the two `0x1B0 -> 0x190` Blackwell
//! architecture gate checks inside `nvngx_dlssg.dll` so RTX 40 (Ada) cards unlock 3x–6x Multi-Frame
//! Generation. However, the `sm_89` interpolation kernel inside `nvngx_dlssg.dll` (`310.7`–`310.9+`)
//! compiles a hardcoded `0.5` (`0f3F000000`) blend constant into 104 `mul.ftz.f32` instructions,
//! causing all generated frames in 3x/4x/6x mode to land at the temporal midpoint (`t = 0.5`)
//! instead of true `1/4`, `2/4`, `3/4` (or `1/6..5/6`) timestamps.
//!
//! ### Fix (Zero Disk Edits, Strictly RTX 40 Ada Only)
//! Registers `ntdll!LdrRegisterDllNotification` before NGX initializes (strictly only when an
//! RTX 40 Ada GPU is detected and `mfg_unlocker` is enabled). Right as `nvngx_dlssg.dll` (or an
//! NVIDIA OTA `models\dlssg\...` provider) is mapped into memory — before CUDA uploads its fatbins:
//! 1. Locates the validated `dlfg_kernel` (`310.7/310.8`) or `EstimateIntermMvecsScatter` (`310.9+`)
//!    fatbin descriptor slots in read-only data sections.
//! 2. LZ4-decompresses the `sm_89` PTX entry, injects per-frame temporal weight loading from
//!    `<entry>_param_0+32` at the unique `$L__BB0_3:` label, and replaces the 104 midpoint constants
//!    (first 52 with `1.0 - t` in `%f136`, last 52 with `t` in `%f134`).
//! 3. Emits an uncompressed fatbin truncated right after the `sm_89` PTX entry (dropping the stale
//!    precompiled `sm_89` CUBIN so the NVIDIA driver JIT-compiles the corrected PTX) into a
//!    `VirtualAlloc` buffer and redirects the descriptor pointers in-memory.
//!
//! ### Attribution
//! Pure-Rust port of the MIT-licensed `MfgUnlock_Midpoint.h` algorithm from
//! [`KleberMotta/OptiScaler-DLSS5-MFG-RTX40`](https://github.com/KleberMotta/OptiScaler-DLSS5-MFG-RTX40)
//! (ported from the RenoDX MIT `mfgunlock/midpoint.hpp` addon; original midpoint diagnosis and
//! PTX truncation technique credited to dashdogy's `RTX40MFG-Unlock`).

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};

const FATBIN_MAGIC: u32 = 0xBA55_ED50;
const OUTER_HEADER: usize = 16;
const PTX_KIND: u16 = 1;
const ADA_ARCH: u32 = 89;
const UNCOMPRESSED_FLAGS: u64 = 0x41;
const EXPECTED_MIDPOINTS: usize = 104;

const JOIN_LABEL: &[u8] = b"$L__BB0_3:";
const MIDPOINT_BITS: &[u8] = b"0f3F000000";
const MUL_PREFIX: &[u8] = b"mul.ftz.f32 ";
const CURR_TO_PREV: &[u8] = b"%f136";
const PREV_TO_CURR: &[u8] = b"%f134";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TemporalProfile {
    pub ptx_bytes: usize,
    pub entry_name: &'static str,
    pub descriptor_name: &'static str,
    pub entry_name_offset: isize,
    pub descriptor_name_offset: isize,
}

pub const TEMPORAL_PROFILES: [TemporalProfile; 2] = [
    TemporalProfile {
        ptx_bytes: 99_362,
        entry_name: "main_kernel",
        descriptor_name: "dlfg_kernel",
        entry_name_offset: 0x10,
        descriptor_name_offset: 0x28,
    },
    TemporalProfile {
        ptx_bytes: 99_626,
        entry_name: "Kernel_EstimateIntermMvecsScatter",
        descriptor_name: "EstimateIntermMvecsScatter",
        entry_name_offset: 0x10,
        descriptor_name_offset: -0x08,
    },
];

// Lock-free telemetry updated safely inside the Windows Loader Lock callback (zero I/O or Mutex!)
static ARMED: AtomicBool = AtomicBool::new(false);
static PATCH_APPLIED: AtomicBool = AtomicBool::new(false);
static PATCH_LOG_PENDING: AtomicBool = AtomicBool::new(false);
static PATCHED_SLOTS: AtomicU32 = AtomicU32::new(0);
static PATCHED_PROFILE_IDX: AtomicU32 = AtomicU32::new(0);
static PATCHED_OLD_SIZE: AtomicUsize = AtomicUsize::new(0);
static PATCHED_NEW_SIZE: AtomicUsize = AtomicUsize::new(0);
static REJECT_COUNT: AtomicU32 = AtomicU32::new(0);

#[inline]
pub fn is_armed() -> bool {
    ARMED.load(Ordering::Acquire)
}

#[inline]
pub fn is_midpoint_patched() -> bool {
    PATCH_APPLIED.load(Ordering::Acquire)
}

#[inline]
pub fn patched_descriptor_count() -> u32 {
    PATCHED_SLOTS.load(Ordering::Acquire)
}

/// Returns a one-shot human-readable log line outside loader lock once `nvngx_dlssg.dll` is patched.
pub fn take_pending_log() -> Option<String> {
    if !PATCH_LOG_PENDING.swap(false, Ordering::AcqRel) {
        return None;
    }
    let slots = PATCHED_SLOTS.load(Ordering::Acquire);
    let idx = (PATCHED_PROFILE_IDX.load(Ordering::Acquire) as usize).min(TEMPORAL_PROFILES.len() - 1);
    let old_sz = PATCHED_OLD_SIZE.load(Ordering::Acquire);
    let new_sz = PATCHED_NEW_SIZE.load(Ordering::Acquire);
    let prof = &TEMPORAL_PROFILES[idx];
    Some(format!(
        "[M0 Ada MFG] Temporal midpoint fix applied: redirected {slots} {} descriptor(s) ({old_sz} -> {new_sz} bytes, sm_89 JIT PTX)",
        prof.descriptor_name
    ))
}

#[inline]
fn read_u16(b: &[u8], off: usize) -> Option<u16> {
    let s: [u8; 2] = b.get(off..off + 2)?.try_into().ok()?;
    Some(u16::from_le_bytes(s))
}

#[inline]
fn read_u32(b: &[u8], off: usize) -> Option<u32> {
    let s: [u8; 4] = b.get(off..off + 4)?.try_into().ok()?;
    Some(u32::from_le_bytes(s))
}

#[inline]
fn read_u64(b: &[u8], off: usize) -> Option<u64> {
    let s: [u8; 8] = b.get(off..off + 8)?.try_into().ok()?;
    Some(u64::from_le_bytes(s))
}

/// Plain LZ4 block decompressor (token high nibble = literal run, low nibble = match - 4,
/// 16-bit LE back offset, 0xFF continuation bytes).
pub fn lz4_block_decompress(src: &[u8], dst_len: usize) -> Option<Vec<u8>> {
    let mut dst = Vec::with_capacity(dst_len);
    let mut i = 0usize;
    let n = src.len();
    while i < n {
        let token = src[i];
        i += 1;
        let mut literals = (token >> 4) as usize;
        if literals == 15 {
            loop {
                if i >= n {
                    return None;
                }
                let ext = src[i];
                i += 1;
                literals = literals.checked_add(ext as usize)?;
                if ext != 0xFF {
                    break;
                }
            }
        }
        if literals > n - i || literals > dst_len.saturating_sub(dst.len()) {
            return None;
        }
        dst.extend_from_slice(&src[i..i + literals]);
        i += literals;
        if i == n {
            break;
        }
        if n - i < 2 {
            return None;
        }
        let back = (src[i] as usize) | ((src[i + 1] as usize) << 8);
        i += 2;
        if back == 0 || back > dst.len() {
            return None;
        }
        let mut match_len = 4usize + (token & 0x0F) as usize;
        if (token & 0x0F) == 15 {
            loop {
                if i >= n {
                    return None;
                }
                let ext = src[i];
                i += 1;
                match_len = match_len.checked_add(ext as usize)?;
                if ext != 0xFF {
                    break;
                }
            }
        }
        if match_len > dst_len.saturating_sub(dst.len()) {
            return None;
        }
        for _ in 0..match_len {
            let b = dst[dst.len() - back];
            dst.push(b);
        }
    }
    if i == n && dst.len() == dst_len {
        Some(dst)
    } else {
        None
    }
}

/// Walks an NVIDIA fatbin entry list and locates the `sm_89` PTX entry offset.
pub fn find_ada_ptx_entry(fat: &[u8]) -> Option<usize> {
    if fat.len() < OUTER_HEADER || read_u32(fat, 0)? != FATBIN_MAGIC {
        return None;
    }
    if read_u16(fat, 6)? as usize != OUTER_HEADER {
        return None;
    }
    let declared = read_u64(fat, 8)? as usize;
    if declared.checked_add(OUTER_HEADER)? != fat.len() {
        return None;
    }
    let mut p = OUTER_HEADER;
    while p + 64 <= fat.len() {
        let kind = read_u16(fat, p)?;
        let hdr = read_u32(fat, p + 4)? as usize;
        let payload = read_u64(fat, p + 8)? as usize;
        if hdr < 64 || payload == 0 {
            return None;
        }
        let next = p.checked_add(hdr)?.checked_add(payload)?;
        if next > fat.len() {
            return None;
        }
        if kind == PTX_KIND && read_u32(fat, p + 28)? == ADA_ARCH {
            return Some(p);
        }
        p = next;
    }
    None
}

pub fn find_temporal_profile(fat: &[u8]) -> Option<(usize, &'static TemporalProfile)> {
    let entry = find_ada_ptx_entry(fat)?;
    let raw = read_u64(fat, entry + 56)? as usize;
    for (idx, prof) in TEMPORAL_PROFILES.iter().enumerate() {
        if raw == prof.ptx_bytes {
            return Some((idx, prof));
        }
    }
    None
}

/// Decompresses the `sm_89` PTX entry, injects per-frame temporal interpolation weights,
/// replaces all 104 hardcoded `0.5` midpoint constants, and re-emits a truncated uncompressed
/// fatbin that forces the NVIDIA driver to JIT-compile the patched PTX instead of the stale CUBIN.
pub fn build_temporal_fatbin(fat: &[u8], profile: &TemporalProfile) -> Result<Vec<u8>, &'static str> {
    let entry = find_ada_ptx_entry(fat).ok_or("no sm_89 PTX entry")?;
    let hdr = read_u32(fat, entry + 4).ok_or("short entry header")? as usize;
    let compressed = read_u32(fat, entry + 16).ok_or("short comp size")? as usize;
    let raw = read_u64(fat, entry + 56).ok_or("short raw size")? as usize;
    if compressed == 0 || raw == 0 || raw > (8 << 20) {
        return Err("PTX entry is not compressed as expected");
    }
    if raw != profile.ptx_bytes {
        return Err("unexpected PTX size");
    }
    let comp_slice = fat
        .get(entry + hdr..entry + hdr + compressed)
        .ok_or("compressed PTX out of bounds")?;
    let ptx = lz4_block_decompress(comp_slice, raw).ok_or("LZ4 decompression failed")?;

    let entry_sig = format!(".entry {}(", profile.entry_name);
    let param_name = format!("{}_param_0", profile.entry_name);
    let param_sig = format!(".param .align 8 .b8 {param_name}[144]");
    let ptx_str = std::str::from_utf8(&ptx).map_err(|_| "PTX is not valid UTF-8")?;
    if !ptx_str.contains(&entry_sig)
        || !ptx_str.contains(&param_sig)
        || !ptx_str.contains(".reg .f32 %f<1362>;")
    {
        return Err("temporal kernel signature changed");
    }

    // Locate the unique join label `$L__BB0_3:`
    let mut label_pos: Option<usize> = None;
    let mut scan = 0usize;
    while scan + JOIN_LABEL.len() <= ptx.len() {
        if &ptx[scan..scan + JOIN_LABEL.len()] == JOIN_LABEL {
            if label_pos.is_some() {
                return Err("join label is not unique");
            }
            label_pos = Some(scan);
        }
        scan += 1;
    }
    let label = label_pos.ok_or("join label not found")?;
    let mut insertion = label + JOIN_LABEL.len();
    while insertion < ptx.len() && ptx[insertion] != b'\n' {
        insertion += 1;
    }
    if insertion >= ptx.len() {
        return Err("join label has no line end");
    }
    insertion += 1;

    // Locate all 104 `mul.ftz.f32 ..., 0f3F000000;` midpoint blend constants
    let mut marks = Vec::with_capacity(EXPECTED_MIDPOINTS);
    let mid_len = MIDPOINT_BITS.len();
    let mul_len = MUL_PREFIX.len();
    for i in 0..ptx.len().saturating_sub(mid_len) {
        if &ptx[i..i + mid_len] != MIDPOINT_BITS || ptx[i + mid_len] != b';' {
            continue;
        }
        let mut line = i;
        while line > 0 && ptx[line - 1] != b'\n' {
            line -= 1;
        }
        if i - line < mul_len || &ptx[line..line + mul_len] != MUL_PREFIX {
            continue;
        }
        marks.push(i);
    }
    if marks.len() != EXPECTED_MIDPOINTS {
        return Err("midpoint multiply count mismatch");
    }
    if marks[0] <= insertion {
        return Err("first midpoint precedes injection point");
    }

    let temporal_input = format!(
        "ld.param.f32 %f134, [{param_name}+32];\r\n\
         mov.f32 %f135, 0f3F800000;\r\n\
         sub.ftz.f32 %f136, %f135, %f134;\r\n"
    );

    let mut patched = Vec::with_capacity(ptx.len() + temporal_input.len());
    patched.extend_from_slice(&ptx[..insertion]);
    patched.extend_from_slice(temporal_input.as_bytes());
    let mut src_off = insertion;
    let half = EXPECTED_MIDPOINTS / 2;
    for (idx, &mark) in marks.iter().enumerate() {
        patched.extend_from_slice(&ptx[src_off..mark]);
        patched.extend_from_slice(if idx < half { CURR_TO_PREV } else { PREV_TO_CURR });
        src_off = mark + mid_len;
    }
    patched.extend_from_slice(&ptx[src_off..]);

    let padded = (patched.len() + 7) & !7usize;
    let final_size = entry + hdr + padded;

    let mut out = vec![0u8; final_size];
    out[..entry + hdr].copy_from_slice(&fat[..entry + hdr]);
    out[entry + hdr..entry + hdr + patched.len()].copy_from_slice(&patched);

    out[entry + 8..entry + 16].copy_from_slice(&(padded as u64).to_le_bytes());
    out[entry + 16..entry + 20].copy_from_slice(&0u32.to_le_bytes());
    out[entry + 40..entry + 48].copy_from_slice(&UNCOMPRESSED_FLAGS.to_le_bytes());
    out[entry + 56..entry + 64].copy_from_slice(&0u64.to_le_bytes());
    let outer = (final_size - OUTER_HEADER) as u64;
    out[8..16].copy_from_slice(&outer.to_le_bytes());
    Ok(out)
}

/// Zero-allocation case-insensitive UTF-16 check used inside the Windows Loader Lock notification.
pub fn is_dlssg_dll_path_u16(base_name: &[u16], full_name: &[u16]) -> bool {
    fn contains_ascii_ci(hay: &[u16], needle: &[u8]) -> bool {
        if needle.is_empty() || hay.len() < needle.len() {
            return false;
        }
        'outer: for i in 0..=hay.len() - needle.len() {
            for (j, &nb) in needle.iter().enumerate() {
                let c = hay[i + j];
                if c > 0x7F {
                    continue 'outer;
                }
                if (c as u8).to_ascii_lowercase() != nb {
                    continue 'outer;
                }
            }
            return true;
        }
        false
    }
    contains_ascii_ci(base_name, b"nvngx_dlssg")
        || contains_ascii_ci(full_name, b"\\models\\dlssg\\")
}

#[cfg(windows)]
mod win_impl {
    use super::*;
    use std::ffi::c_void;
    use std::sync::atomic::AtomicPtr;
    use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
    use windows_sys::Win32::System::Memory::{
        MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_READWRITE, VirtualAlloc, VirtualFree,
        VirtualProtect,
    };

    const LDR_DLL_NOTIFICATION_REASON_LOADED: u32 = 1;
    const IMAGE_DOS_SIGNATURE: u16 = 0x5A4D;
    const IMAGE_NT_SIGNATURE: u32 = 0x0000_4550;
    const IMAGE_SCN_MEM_READ: u32 = 0x4000_0000;
    const IMAGE_SCN_MEM_EXECUTE: u32 = 0x2000_0000;

    #[repr(C)]
    struct UnicodeString {
        length: u16,
        maximum_length: u16,
        buffer: *const u16,
    }

    #[repr(C)]
    struct LdrDllLoadedNotificationData {
        flags: u32,
        full_dll_name: *const UnicodeString,
        base_dll_name: *const UnicodeString,
        dll_base: *mut c_void,
        size_of_image: u32,
    }

    type LdrDllNotificationFn = unsafe extern "system" fn(
        notification_reason: u32,
        notification_data: *const LdrDllLoadedNotificationData,
        context: *mut c_void,
    );

    type LdrRegisterDllNotificationFn = unsafe extern "system" fn(
        flags: u32,
        notification_function: LdrDllNotificationFn,
        context: *mut c_void,
        cookie: *mut *mut c_void,
    ) -> i32;

    type LdrUnregisterDllNotificationFn = unsafe extern "system" fn(cookie: *mut c_void) -> i32;

    static LDR_COOKIE: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());
    static PATCHED_ALLOC: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());
    static PATCHED_MODULE: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());

    pub struct MidpointPatchRecord {
        pub slots: Vec<(*mut u64, u64)>,
        pub alloc: *mut c_void,
        pub profile_idx: usize,
        pub old_fat_size: usize,
        pub new_fat_size: usize,
    }

    impl MidpointPatchRecord {
        pub unsafe fn restore_and_free(self) {
            for (slot, orig) in self.slots {
                let mut old_prot = 0u32;
                if unsafe {
                    VirtualProtect(
                        slot.cast(),
                        std::mem::size_of::<u64>(),
                        PAGE_READWRITE,
                        &mut old_prot,
                    )
                } != 0
                {
                    unsafe {
                        std::ptr::write(slot, orig);
                        let mut ignored = 0u32;
                        let _ = VirtualProtect(
                            slot.cast(),
                            std::mem::size_of::<u64>(),
                            old_prot,
                            &mut ignored,
                        );
                    }
                }
            }
            if !self.alloc.is_null() {
                unsafe {
                    let _ = VirtualFree(self.alloc, 0, MEM_RELEASE);
                }
            }
        }
    }

    fn points_to_cstr(base: usize, image_size: usize, addr: u64, expected: &str) -> bool {
        let addr_u = addr as usize;
        let end = base.saturating_add(image_size);
        let len = expected.len();
        if addr_u < base || addr_u.saturating_add(len + 1) > end {
            return false;
        }
        let slice = unsafe { std::slice::from_raw_parts(addr_u as *const u8, len + 1) };
        &slice[..len] == expected.as_bytes() && slice[len] == 0
    }

    fn read_rel_ptr(base: usize, image_size: usize, slot_addr: usize, disp: isize) -> Option<u64> {
        let field = if disp >= 0 {
            slot_addr.checked_add(disp as usize)?
        } else {
            slot_addr.checked_sub(disp.unsigned_abs())?
        };
        let end = base.checked_add(image_size)?;
        if field < base || field.checked_add(8)? > end {
            return None;
        }
        Some(unsafe { std::ptr::read_unaligned(field as *const u64) })
    }

    /// Scans a mapped `nvngx_dlssg.dll` image in memory, validates its temporal kernel fatbin
    /// against `TEMPORAL_PROFILES`, builds the corrected uncompressed `sm_89` PTX fatbin, and
    /// redirects every matching descriptor slot to the new `VirtualAlloc` buffer.
    pub unsafe fn apply_to_mapped_module(
        dll_base: *mut c_void,
    ) -> Result<MidpointPatchRecord, &'static str> {
        if dll_base.is_null() {
            return Err("null module");
        }
        let base = dll_base as usize;
        let dos_magic = unsafe { std::ptr::read_unaligned(base as *const u16) };
        if dos_magic != IMAGE_DOS_SIGNATURE {
            return Err("invalid DOS signature");
        }
        let e_lfanew = unsafe { std::ptr::read_unaligned((base + 0x3C) as *const i32) };
        if e_lfanew <= 0 || e_lfanew > 0x4000 {
            return Err("invalid e_lfanew");
        }
        let nt = base + e_lfanew as usize;
        let nt_sig = unsafe { std::ptr::read_unaligned(nt as *const u32) };
        if nt_sig != IMAGE_NT_SIGNATURE {
            return Err("invalid NT signature");
        }
        let num_sections = unsafe { std::ptr::read_unaligned((nt + 6) as *const u16) } as usize;
        let opt_hdr_sz = unsafe { std::ptr::read_unaligned((nt + 20) as *const u16) } as usize;
        let image_size = unsafe { std::ptr::read_unaligned((nt + 24 + 56) as *const u32) } as usize;
        if image_size < 0x1000 || num_sections == 0 || num_sections > 128 {
            return Err("invalid PE image header");
        }

        let sec_table = nt + 24 + opt_hdr_sz;
        let end = base.checked_add(image_size).ok_or("image overflow")?;

        let mut slots: Vec<*mut u64> = Vec::new();
        let mut chosen_fat: Option<(usize, usize, usize, &'static TemporalProfile)> = None;

        for i in 0..num_sections {
            let sh = sec_table + i * 40;
            let virt_size = unsafe { std::ptr::read_unaligned((sh + 8) as *const u32) } as usize;
            let virt_addr = unsafe { std::ptr::read_unaligned((sh + 12) as *const u32) } as usize;
            let chars = unsafe { std::ptr::read_unaligned((sh + 36) as *const u32) };
            if (chars & IMAGE_SCN_MEM_READ) == 0 || (chars & IMAGE_SCN_MEM_EXECUTE) != 0 {
                continue;
            }
            let Some(sec_start) = base.checked_add(virt_addr) else {
                continue;
            };
            let sec_len = virt_size.min(end.saturating_sub(sec_start));
            let mut off = 0usize;
            while off + 8 <= sec_len {
                let slot_addr = sec_start + off;
                let val = unsafe { std::ptr::read_unaligned(slot_addr as *const u64) };
                off += 8;
                let val_u = val as usize;
                if val_u < base || val_u >= end || end - val_u < OUTER_HEADER {
                    continue;
                }
                let magic = unsafe { std::ptr::read_unaligned(val_u as *const u32) };
                if magic != FATBIN_MAGIC {
                    continue;
                }

                // Match exact kernel entry & descriptor name pointers at profile offsets
                let mut name_prof: Option<(usize, &'static TemporalProfile)> = None;
                for (pidx, prof) in TEMPORAL_PROFILES.iter().enumerate() {
                    let Some(en_ptr) =
                        read_rel_ptr(base, image_size, slot_addr, prof.entry_name_offset)
                    else {
                        continue;
                    };
                    let Some(dn_ptr) =
                        read_rel_ptr(base, image_size, slot_addr, prof.descriptor_name_offset)
                    else {
                        continue;
                    };
                    if points_to_cstr(base, image_size, en_ptr, prof.entry_name)
                        && points_to_cstr(base, image_size, dn_ptr, prof.descriptor_name)
                    {
                        name_prof = Some((pidx, prof));
                        break;
                    }
                }
                let Some((np_idx, np)) = name_prof else {
                    continue;
                };

                let declared = unsafe { std::ptr::read_unaligned((val_u + 8) as *const u64) } as usize;
                let Some(total) = declared.checked_add(OUTER_HEADER) else {
                    continue;
                };
                if !(1024..=(16 << 20)).contains(&total) || val_u.saturating_add(total) > end {
                    continue;
                }
                let fat_slice = unsafe { std::slice::from_raw_parts(val_u as *const u8, total) };
                let Some((fp_idx, fp)) = find_temporal_profile(fat_slice) else {
                    continue;
                };
                if fp_idx != np_idx {
                    continue;
                }
                match chosen_fat {
                    None => {
                        chosen_fat = Some((val_u, total, fp_idx, fp));
                        slots.push(slot_addr as *mut u64);
                    }
                    Some((prev_addr, _, _, _)) if prev_addr == val_u => {
                        slots.push(slot_addr as *mut u64);
                    }
                    _ => {}
                }
            }
        }

        let Some((fat_addr, fat_size, profile_idx, profile)) = chosen_fat else {
            return Err("no supported temporal-kernel descriptor found");
        };
        if slots.is_empty() {
            return Err("no descriptor slots found");
        }

        let fat_slice = unsafe { std::slice::from_raw_parts(fat_addr as *const u8, fat_size) };
        let rebuilt = build_temporal_fatbin(fat_slice, profile)?;

        let mem = unsafe {
            VirtualAlloc(
                std::ptr::null(),
                rebuilt.len(),
                MEM_COMMIT | MEM_RESERVE,
                PAGE_READWRITE,
            )
        };
        if mem.is_null() {
            return Err("VirtualAlloc failed");
        }
        unsafe {
            std::ptr::copy_nonoverlapping(rebuilt.as_ptr(), mem.cast::<u8>(), rebuilt.len());
        }

        let mut patched_slots = Vec::with_capacity(slots.len());
        for slot in slots {
            let mut old_prot = 0u32;
            if unsafe {
                VirtualProtect(
                    slot.cast(),
                    std::mem::size_of::<u64>(),
                    PAGE_READWRITE,
                    &mut old_prot,
                )
            } == 0
            {
                continue;
            }
            let orig = unsafe { std::ptr::read(slot) };
            unsafe {
                std::ptr::write(slot, mem as u64);
                let mut ignored = 0u32;
                let _ = VirtualProtect(
                    slot.cast(),
                    std::mem::size_of::<u64>(),
                    old_prot,
                    &mut ignored,
                );
            }
            patched_slots.push((slot, orig));
        }

        if patched_slots.is_empty() {
            unsafe {
                let _ = VirtualFree(mem, 0, MEM_RELEASE);
            }
            return Err("no descriptor slot writable");
        }

        Ok(MidpointPatchRecord {
            slots: patched_slots,
            alloc: mem,
            profile_idx,
            old_fat_size: fat_size,
            new_fat_size: rebuilt.len(),
        })
    }

    unsafe extern "system" fn ldr_dll_cb(
        reason: u32,
        data: *const LdrDllLoadedNotificationData,
        _ctx: *mut c_void,
    ) {
        if reason != LDR_DLL_NOTIFICATION_REASON_LOADED || data.is_null() {
            return;
        }
        if !ARMED.load(Ordering::Acquire) {
            return;
        }
        let d = unsafe { &*data };
        if d.dll_base.is_null() {
            return;
        }
        // Avoid double-patching the exact same module base.
        if PATCHED_MODULE.load(Ordering::Acquire) == d.dll_base {
            return;
        }
        let base_slice: &[u16] = if !d.base_dll_name.is_null() {
            let u = unsafe { &*d.base_dll_name };
            if !u.buffer.is_null() && u.length >= 2 {
                unsafe { std::slice::from_raw_parts(u.buffer, (u.length / 2) as usize) }
            } else {
                &[]
            }
        } else {
            &[]
        };
        let full_slice: &[u16] = if !d.full_dll_name.is_null() {
            let u = unsafe { &*d.full_dll_name };
            if !u.buffer.is_null() && u.length >= 2 {
                unsafe { std::slice::from_raw_parts(u.buffer, (u.length / 2) as usize) }
            } else {
                &[]
            }
        } else {
            &[]
        };

        if !is_dlssg_dll_path_u16(base_slice, full_slice) {
            return;
        }

        match unsafe { apply_to_mapped_module(d.dll_base) } {
            Ok(rec) => {
                PATCHED_MODULE.store(d.dll_base, Ordering::Release);
                let prev = PATCHED_ALLOC.swap(rec.alloc, Ordering::AcqRel);
                let _ = prev; // keep previous allocation alive if reloaded in-process
                PATCHED_SLOTS.store(rec.slots.len() as u32, Ordering::Release);
                PATCHED_PROFILE_IDX.store(rec.profile_idx as u32, Ordering::Release);
                PATCHED_OLD_SIZE.store(rec.old_fat_size, Ordering::Release);
                PATCHED_NEW_SIZE.store(rec.new_fat_size, Ordering::Release);
                PATCH_APPLIED.store(true, Ordering::Release);
                PATCH_LOG_PENDING.store(true, Ordering::Release);
            }
            Err(_) => {
                REJECT_COUNT.fetch_add(1, Ordering::Relaxed);
            }
        }
    }

    pub fn arm() {
        if ARMED.swap(true, Ordering::AcqRel) {
            return;
        }
        unsafe {
            let ntdll_w: Vec<u16> = "ntdll.dll\0".encode_utf16().collect();
            let ntdll = GetModuleHandleW(ntdll_w.as_ptr());
            if !ntdll.is_null() {
                let proc = GetProcAddress(ntdll, b"LdrRegisterDllNotification\0".as_ptr());
                if let Some(f) = proc {
                    let register: LdrRegisterDllNotificationFn = std::mem::transmute(f);
                    let mut cookie: *mut c_void = std::ptr::null_mut();
                    if register(0, ldr_dll_cb, std::ptr::null_mut(), &mut cookie) == 0
                        && !cookie.is_null()
                    {
                        LDR_COOKIE.store(cookie, Ordering::Release);
                    }
                }
            }
            // If nvngx_dlssg.dll was somehow already loaded before arming, patch it now.
            let dlssg_w: Vec<u16> = "nvngx_dlssg.dll\0".encode_utf16().collect();
            let existing = GetModuleHandleW(dlssg_w.as_ptr());
            if !existing.is_null()
                && PATCHED_MODULE.load(Ordering::Acquire) != existing
                && let Ok(rec) = apply_to_mapped_module(existing)
            {
                PATCHED_MODULE.store(existing, Ordering::Release);
                PATCHED_ALLOC.store(rec.alloc, Ordering::Release);
                PATCHED_SLOTS.store(rec.slots.len() as u32, Ordering::Release);
                PATCHED_PROFILE_IDX.store(rec.profile_idx as u32, Ordering::Release);
                PATCHED_OLD_SIZE.store(rec.old_fat_size, Ordering::Release);
                PATCHED_NEW_SIZE.store(rec.new_fat_size, Ordering::Release);
                PATCH_APPLIED.store(true, Ordering::Release);
                PATCH_LOG_PENDING.store(true, Ordering::Release);
            }
        }
    }

    pub fn disarm() {
        ARMED.store(false, Ordering::Release);
        let cookie = LDR_COOKIE.swap(std::ptr::null_mut(), Ordering::AcqRel);
        if !cookie.is_null() {
            unsafe {
                let ntdll_w: Vec<u16> = "ntdll.dll\0".encode_utf16().collect();
                let ntdll = GetModuleHandleW(ntdll_w.as_ptr());
                if !ntdll.is_null()
                    && let Some(f) = GetProcAddress(ntdll, b"LdrUnregisterDllNotification\0".as_ptr())
                {
                    let unregister: LdrUnregisterDllNotificationFn = std::mem::transmute(f);
                    let _ = unregister(cookie);
                }
            }
        }
    }
}

/// Arms the load-time `LdrRegisterDllNotification` hook so `nvngx_dlssg.dll` receives the
/// in-memory `sm_89` temporal midpoint fix before CUDA uploads its fatbins.
/// Safe to call only on RTX 40-series (Ada) when `mfg_unlocker` is enabled.
pub fn arm_temporal_midpoint_fix() {
    #[cfg(windows)]
    win_impl::arm();
}

/// Unregisters the DLL load notification cleanly on shutdown.
pub fn disarm_temporal_midpoint_fix() {
    #[cfg(windows)]
    win_impl::disarm();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dll_name_matcher_recognizes_local_and_ota_dlssg_paths() {
        let base_ok: Vec<u16> = "nvngx_dlssg.dll".encode_utf16().collect();
        let empty: Vec<u16> = Vec::new();
        assert!(is_dlssg_dll_path_u16(&base_ok, &empty));

        let ota_base: Vec<u16> = "f891a2c3.bin".encode_utf16().collect();
        let ota_full: Vec<u16> =
            r"C:\ProgramData\NVIDIA\NGX\models\dlssg\versions\31090\files\f891a2c3.bin"
                .encode_utf16()
                .collect();
        assert!(is_dlssg_dll_path_u16(&ota_base, &ota_full));

        let unrelated: Vec<u16> = "nvngx_dlss.dll".encode_utf16().collect();
        assert!(!is_dlssg_dll_path_u16(&unrelated, &unrelated));
    }

    #[test]
    fn lz4_block_decompress_handles_literals_and_overlapping_matches() {
        // Token 0x40: 4 literals ("ABCD"), then offset 4, match 4+0 ("ABCD") -> "ABCDABCD"
        let compressed = [0x40u8, b'A', b'B', b'C', b'D', 0x04, 0x00];
        let out = lz4_block_decompress(&compressed, 8).expect("decompress");
        assert_eq!(out, b"ABCDABCD");
    }

    #[cfg(windows)]
    #[test]
    fn real_larp_nvngx_dlssg_310_9_temporal_midpoint_patch_and_restore_work() {
        // When LARP_GAME_DIR is set (local dev PC), map the real Larp\bin\dlss\nvngx_dlssg.dll
        // using DONT_RESOLVE_DLL_REFERENCES (zero DllMain execution!) and verify our Rust port
        // locates every EstimateIntermMvecsScatter descriptor, decompresses the exact 99,626-byte
        // sm_89 PTX, replaces all 104 midpoint constants, redirects every slot, and restores cleanly!
        let Ok(game_dir) = std::env::var("LARP_GAME_DIR") else {
            return;
        };
        let dlssg_path = std::path::PathBuf::from(game_dir)
            .join("Larp")
            .join("bin")
            .join("dlss")
            .join("nvngx_dlssg.dll");
        if !dlssg_path.is_file() {
            return;
        }
        use windows_sys::Win32::Foundation::FreeLibrary;
        use windows_sys::Win32::System::LibraryLoader::{
            DONT_RESOLVE_DLL_REFERENCES, LoadLibraryExW,
        };
        let wide: Vec<u16> = dlssg_path
            .to_string_lossy()
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let hmod = unsafe { LoadLibraryExW(wide.as_ptr(), std::ptr::null_mut(), DONT_RESOLVE_DLL_REFERENCES) };
        assert!(!hmod.is_null(), "LoadLibraryExW(DONT_RESOLVE_DLL_REFERENCES) failed");

        let rec = unsafe { win_impl::apply_to_mapped_module(hmod) }
            .expect("apply_to_mapped_module must succeed on Larp nvngx_dlssg.dll 310.9+");
        assert!(!rec.slots.is_empty(), "must redirect >= 1 descriptor slot");
        assert_eq!(
            TEMPORAL_PROFILES[rec.profile_idx].descriptor_name,
            "EstimateIntermMvecsScatter"
        );
        assert!(rec.new_fat_size > 99_626, "uncompressed sm_89 PTX fatbin must exceed 99,626 bytes");

        // Verify the rebuilt fatbin contains our temporal parameter load & zero remaining mul 0.5 constants!
        let rebuilt = unsafe { std::slice::from_raw_parts(rec.alloc as *const u8, rec.new_fat_size) };
        assert_eq!(read_u32(rebuilt, 0), Some(FATBIN_MAGIC));
        let ptx_off = find_ada_ptx_entry(rebuilt).expect("rebuilt sm_89 PTX entry");
        let hdr = read_u32(rebuilt, ptx_off + 4).unwrap() as usize;
        let payload = read_u64(rebuilt, ptx_off + 8).unwrap() as usize;
        assert_eq!(read_u64(rebuilt, ptx_off + 40), Some(UNCOMPRESSED_FLAGS));
        assert_eq!(ptx_off + hdr + payload, rebuilt.len(), "fatbin must be truncated after sm_89 PTX");
        let ptx_str = std::str::from_utf8(&rebuilt[ptx_off + hdr..]).expect("valid utf8 PTX");
        assert!(ptx_str.contains("ld.param.f32 %f134, [Kernel_EstimateIntermMvecsScatter_param_0+32];"));
        assert!(ptx_str.contains("sub.ftz.f32 %f136, %f135, %f134;"));
        assert_eq!(ptx_str.matches("mul.ftz.f32 ").filter(|_| true).count() >= 104, true);
        let remaining_midpoints = ptx_str
            .lines()
            .filter(|l| l.starts_with("mul.ftz.f32 ") && l.contains("0f3F000000;"))
            .count();
        assert_eq!(remaining_midpoints, 0, "all 104 midpoint multiplies must be replaced");

        // Verify every descriptor slot now points to rec.alloc, then restore cleanly.
        for &(slot, orig) in &rec.slots {
            assert_eq!(unsafe { std::ptr::read(slot) }, rec.alloc as u64);
            assert_ne!(orig, rec.alloc as u64);
        }
        let saved_slots: Vec<(*mut u64, u64)> = rec.slots.clone();
        unsafe {
            rec.restore_and_free();
            for (slot, orig) in saved_slots {
                assert_eq!(std::ptr::read(slot), orig);
            }
            let _ = FreeLibrary(hmod);
        }
    }
}
