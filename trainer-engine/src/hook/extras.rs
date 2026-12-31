//! Nitrous, silencers and the Max Performance switches.
//!
//! Game functions used here are looked up by name in `rvas.json` first. When a name is missing they
//! fall back to the GTA VI 1.0.2.1 addresses below, but only when two known `rvas.json` addresses
//! confirm that build (`veh_add_mod_item_native` and `veh_set_grip_mult`); otherwise the feature
//! reports "not available for this game build" and does nothing.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Instant;

use crate::trainer::{self, RvaTable, ScriptHandle};

// ---------------------------------------------------------------------------------------------
// Build gate and named game functions
// ---------------------------------------------------------------------------------------------

const BUILD_1021_ADD_MOD_ITEM: u64 = 0x04AB_E000;
const BUILD_1021_SET_GRIP_MULT: u64 = 0x04A9_D6C0;

/// `rvas.json` key + GTA VI 1.0.2.1 fallback address.
struct NamedFn(&'static str, u64);

const VEH_HAS_NITROUS: NamedFn = NamedFn("veh_has_nitrous", 0x04AA_94D0);
/// Same address as `veh_set_fuel_rate` in the stock `rvas.json`; called with 100.0 it gives a car
/// with no Nitrous Boost part a working nitrous tank (verified in game on 1.0.2.1).
const VEH_OVERRIDE_NITROUS_CAPACITY: NamedFn = NamedFn("veh_override_nitrous_capacity", 0x04AA_5B50);
const VEH_SET_NITROUS_LEVEL: NamedFn = NamedFn("veh_set_nitrous_level", 0x04AA_0F10);
const WEP_ADD_OBJECT_COMPONENTS: NamedFn = NamedFn("wep_add_object_components", 0x04AB_DAB0);
const WEP_REMOVE_OBJECT_COMPONENT: NamedFn = NamedFn("wep_remove_object_component", 0x04AA_4F10);
const WEP_IS_MOD_ON_OBJECT: NamedFn = NamedFn("wep_is_mod_on_object", 0x04AA_68C0);

fn is_build_1021(rvas: &RvaTable) -> bool {
    rvas.fn_veh_add_mod_item_native == BUILD_1021_ADD_MOD_ITEM
        && rvas.fn_veh_set_grip_mult == BUILD_1021_SET_GRIP_MULT
}

fn resolve(rvas: &RvaTable, f: &NamedFn) -> u64 {
    if let Some(v) = rvas.lookup_by_name(f.0) {
        return v;
    }
    if is_build_1021(rvas) { f.1 } else { 0 }
}

fn script_handle(base: u64, rvas: &RvaTable, ent: u64) -> Option<ScriptHandle> {
    super::get_entity_script_handle(base, rvas, ent)
}

// ---------------------------------------------------------------------------------------------
// Nitrous
// ---------------------------------------------------------------------------------------------

/// The game's own mod-shop part `vehiclemod_nitrous_boost_basic`.
const NITROUS_BOOST_BASIC: u32 = 0x587B_20F4;

static INFINITE_NITROUS: AtomicBool = AtomicBool::new(false);

fn has_fuel_component(base: u64, rvas: &RvaTable, veh: u64) -> bool {
    if rvas.fn_get_veh_fuel_comp == 0 {
        return false;
    }
    let Some(ent) = trainer::safe_read::<u32>((veh + rvas.ped_entity_id) as usize) else {
        return false;
    };
    let get_comp: extern "system" fn(u32) -> u64 =
        unsafe { std::mem::transmute((base + rvas.fn_get_veh_fuel_comp) as usize) };
    get_comp(ent) > 0x10000
}

/// Gives `veh` nitrous if it has none (the Nitrous Boost part where the car takes it, else a
/// nitrous tank), then fills it. Returns the line written to `M0_mod_menu.log`.
pub(super) fn fill_nitrous_on(base: u64, rvas: &RvaTable, veh: u64) -> Result<String, String> {
    let has_rva = resolve(rvas, &VEH_HAS_NITROUS);
    let cap_rva = resolve(rvas, &VEH_OVERRIDE_NITROUS_CAPACITY);
    let lvl_rva = resolve(rvas, &VEH_SET_NITROUS_LEVEL);
    if has_rva == 0 || cap_rva == 0 || lvl_rva == 0 {
        return Err("Nitrous: not available for this game build".into());
    }
    if veh < 0x10000 || rvas.fn_get_script_handle_for_entity == 0 {
        return Err("Nitrous: no car".into());
    }
    // All three commands work on the vehicle's fuel component, so never call them on one without it
    // (a bicycle, for example).
    if !has_fuel_component(base, rvas, veh) {
        return Err("Nitrous: this vehicle can't take it".into());
    }
    let Some(h) = script_handle(base, rvas, veh) else {
        return Err("Nitrous: no car".into());
    };
    // SAFETY: 1.0.2.1 script commands taking a 16-byte vehicle ScriptHandle (from VISE's research),
    // gated by name in rvas.json or by the 1.0.2.1 build check above, on a vehicle with a fuel component.
    let has_nitrous: extern "system" fn(*const ScriptHandle) -> bool =
        unsafe { std::mem::transmute((base + has_rva) as usize) };
    let set_capacity: extern "system" fn(*const ScriptHandle, f32) =
        unsafe { std::mem::transmute((base + cap_rva) as usize) };
    let set_level: extern "system" fn(*const ScriptHandle, f32) =
        unsafe { std::mem::transmute((base + lvl_rva) as usize) };

    let mut what = "already had nitrous";
    if !has_nitrous(&h) {
        if rvas.fn_veh_add_mod_item_native != 0 {
            let add_mod: extern "system" fn(*const ScriptHandle, u32) -> u8 =
                unsafe { std::mem::transmute((base + rvas.fn_veh_add_mod_item_native) as usize) };
            let _ = add_mod(&h, NITROUS_BOOST_BASIC);
        }
        what = "fitted the Nitrous Boost part";
        if !has_nitrous(&h) {
            set_capacity(&h, 100.0);
            what = "added a nitrous tank (no shop part on this car)";
        }
    }
    if has_nitrous(&h) {
        set_level(&h, 1.0);
        Ok(format!("Nitrous: {what}, filled"))
    } else {
        Err("Nitrous: the game refused it on this vehicle".into())
    }
}

pub(super) fn fill_nitrous_current(base: u64, rvas: &RvaTable) {
    let msg = match super::read_current_vehicle(base, rvas) {
        Some(veh) => match fill_nitrous_on(base, rvas, veh) {
            Ok(m) | Err(m) => m,
        },
        None => "Nitrous: get in a car first".into(),
    };
    crate::log_trainer_once(&msg);
}

pub fn set_infinite_nitrous(on: bool) {
    INFINITE_NITROUS.store(on, Ordering::Relaxed);
}

pub fn infinite_nitrous_on() -> bool {
    INFINITE_NITROUS.load(Ordering::Relaxed)
}

// ---------------------------------------------------------------------------------------------
// Silencers
// ---------------------------------------------------------------------------------------------

/// `(gun name, weapon hash, silencer parts that fit it)`. Part names are `weaponmod_*_suppressor_*`
/// entries from the NotHGM gta6-hash-database (43 parts across 24 gun families).
const SILENCER_TABLE: &[(&str, u32, &[u32])] = &[
    ("Kozlov KZ-59", 0x5DD5_E66D, &[0xBF15_79AD, 0xAF9E_DAC0]),
    ("AdB FRA", 0xD20C_3144, &[0x45CB_688C, 0x37B0_CC57]),
    ("Duke 556", 0x298D_4E30, &[0xF70A_EB6B, 0xDCC9_B6E9]),
    ("Vom Feuer VF-G1", 0xB371_B958, &[0xE6F7_AF55, 0xD1B1_84C9]),
    ("AdB M350", 0xD188_2243, &[0x9633_BD93, 0x83F1_190E]),
    ("Goodwin LMG 6", 0xF2FB_85F4, &[0x00E3_51C7, 0x133C_F67A]),
    ("Scorpio Nipper .38", 0xA0F6_D6A7, &[0xFAC5_99CF, 0x510E_465F]),
    ("Girardi ES9", 0x362C_337E, &[0x42B2_465F, 0x50C0_E27C]),
    ("Klose K17", 0x5875_B5DC, &[0xA789_560F, 0x4CDD_20B8]),
    ("Duke 1922", 0x6370_1876, &[0x91F5_89DF, 0x6855_3697]),
    ("Schlamm DRX", 0x9FCA_D864, &[0x2CFF_E32A, 0xBD2C_032C]),
    ("Girardi Super400", 0xA4C5_1AAE, &[0x44FB_9C6F]),
    ("Mason & Keen Longshot", 0x6EE1_85AC, &[0xC7EA_A549]),
    ("Fortune & Son Moreland 850", 0xF238_661C, &[0xEAAF_F938]),
    ("Girardi AZ1200", 0x2E40_179C, &[0x153A_DEB3]),
    ("Schlamm DW-9", 0x42A2_194A, &[0x7149_C682]),
    ("Vom Feuer VF5", 0x9B87_7501, &[0xEE15_62E6, 0xE08C_C7D5, 0x935A_2D71]),
    ("Wortham W-10", 0x241C_85A2, &[0xC892_777A, 0xB6C0_D3D7, 0xABE5_BE21]),
    ("Deever Tech DSG", 0x3B20_9582, &[0xACC1_92B1]),
    ("Fortune & Son Laird 350", 0x13A8_DC79, &[0xEEAD_0309, 0x246E_6E8B]),
    ("Shrewsbury SM-69", 0x3DB0_3763, &[0x5CAB_5062]),
    ("Hawk & Little Mediator", 0xE685_E32F, &[0x4C2E_6A8A, 0x3E63_CEF5]),
    ("Wortham W-14", 0x7708_0F3E, &[0xD955_4CCD, 0xE781_E926]),
    ("Wortham W-22", 0x5694_B416, &[0x4038_C079, 0x2E80_9D09]),
];

/// The other parts that sit in each silencer gun's muzzle slot (`weaponmod_*_muzzle_*`, not
/// suppressors), from the NotHGM gta6-hash-database. A gun that comes with one of these fitted (the Duke 556
/// in the kits) refuses a silencer until it's taken off. `(weapon hash, parts)`.
const MUZZLE_TABLE: &[(u32, &[u32])] = &[
    (0x5DD5_E66D, &[0x68F9_5D4F, 0x1736_39CA, 0xFDA2_06A2, 0x2BDC_E317, 0x224D_CFF9, 0xC460_141B]), // Kozlov KZ-59
    (0xD20C_3144, &[0xFB5E_E0D6, 0xCA23_8D22, 0xE16A_3BAB, 0xD33F_9F56, 0xFCDC_F290]), // AdB FRA
    (0x298D_4E30, &[0x9BA8_A4F5, 0x89FA_0198, 0xC025_6DEE, 0xD87C_9E58]), // Duke 556
    (0xB371_B958, &[0xEA18_E520, 0xDC56_C99C, 0x8981_D67B, 0xB78C_B290, 0x6EB1_A0DB, 0x64FE_8D75]), // Vom Feuer VF-G1
    (0xD188_2243, &[0xC0BD_D838, 0xA109_B554, 0x8F44_11C9, 0xC469_7C13, 0x47ED_8325]), // AdB M350
    (0xF2FB_85F4, &[0x7F09_6F90, 0x68FE_437A, 0xD9E8_A024, 0x26E8_3A1E, 0xFD93_E77A, 0x4239_F0C1]), // Goodwin LMG 6
    (0xA0F6_D6A7, &[0x80D5_437C, 0xCBAA_D926, 0xBDE0_3D91]), // Scorpio Nipper .38
    (0x362C_337E, &[0xA959_14E4, 0xB7F4_B227, 0xAA86_174A, 0x9377_E92E]), // Girardi ES9
    (0x5875_B5DC, &[0xFA35_9386, 0x185F_CFDA, 0xDE1A_DB51, 0xE8E1_F0DF]), // Klose K17
    (0x6370_1876, &[0x4DC6_B051, 0xAC89_6DD5, 0x7245_794E, 0x40FA_16B8]), // Duke 1922
    (0x9FCA_D864, &[0x4A8B_0948, 0x732A_8F72, 0xBCE7_22EE, 0xCE7C_C619]), // Schlamm DRX
    (0xA4C5_1AAE, &[0x89A1_BECB]), // Girardi Super400
    (0x9B87_7501, &[0x91E5_CEC5, 0x745E_93B7, 0x2DA5_864A]), // Vom Feuer VF5
    (0x3DB0_3763, &[0xCE1A_61FF]), // Shrewsbury SM-69
    (0xE685_E32F, &[0xA563_F4ED, 0xB157_AA81, 0x9CA5_811D, 0xD0D6_E977, 0xBF98_C6FB]), // Hawk & Little Mediator
    (0x7708_0F3E, &[0xD083_DFC2, 0xF8E5_E5D8, 0xCA27_885C, 0xDB8B_2B23, 0xA2FC_40EA]), // Wortham W-14
];

/// Request block for the add-components command: `{ 0, 0, 1, 1, 8, 0.., part @ +0x28, 0.. }` (64 bytes).
#[repr(C, align(16))]
struct AddComponentReq([u32; 16]);

impl AddComponentReq {
    fn new(part: u32) -> Self {
        let mut r = [0u32; 16];
        r[2] = 1;
        r[3] = 1;
        r[4] = 8;
        r[10] = part;
        Self(r)
    }
}

const _: () = assert!(std::mem::size_of::<AddComponentReq>() == 0x40);

static KEEP_SILENCERS: AtomicBool = AtomicBool::new(false);
/// Parts that worked on a gun whose own table parts failed: `(weapon hash, part)`.
static LEARNED_PARTS: Mutex<Vec<(u32, u32)>> = Mutex::new(Vec::new());
/// Muzzle parts taken off to make room for a silencer, put back by Silencers Off: `(weapon hash, part)`.
static REMOVED_MUZZLE: Mutex<Vec<(u32, u32)>> = Mutex::new(Vec::new());

fn muzzle_parts(hash: u32) -> &'static [u32] {
    MUZZLE_TABLE.iter().find(|e| e.0 == hash).map(|e| e.1).unwrap_or(&[])
}

fn silencer_family(hash: u32) -> Option<&'static (&'static str, u32, &'static [u32])> {
    SILENCER_TABLE.iter().find(|e| e.1 == hash)
}

/// Weapon hash of a weapon `CObject*` (its `[comp + 0x28] -> item_info -> item_info_hash`).
fn weapon_object_hash(base: u64, rvas: &RvaTable, obj: u64) -> u32 {
    if rvas.fn_get_weapon_obj_comp == 0 || rvas.item_info_hash == 0 || obj < 0x10000 {
        return 0;
    }
    let Some(eid) = trainer::safe_read::<u32>((obj + rvas.ped_entity_id) as usize) else {
        return 0;
    };
    if eid == 0 {
        return 0;
    }
    let get_wobj: extern "system" fn(u32) -> u64 =
        unsafe { std::mem::transmute((base + rvas.fn_get_weapon_obj_comp) as usize) };
    let comp = get_wobj(eid);
    if comp <= 0x10000 {
        return 0;
    }
    trainer::safe_read::<u64>((comp + 0x28) as usize)
        .filter(|&ii| ii > 0x10000)
        .and_then(|ii| trainer::safe_read::<u32>((ii + rvas.item_info_hash) as usize))
        .unwrap_or(0)
}

/// Fits (`fit = true`) or removes silencers on every gun the player carries. `retry_refused` tries
/// guns again that refused every silencer before; Keep Silencers On leaves those alone, so it doesn't
/// swap their muzzle part off and on every 2 seconds. Returns the line for `M0_mod_menu.log`.
pub(super) fn apply_silencers(base: u64, rvas: &RvaTable, fit: bool, retry_refused: bool) -> String {
    if !fit {
        cancel_pending_silencer_fit();
    }
    let add_rva = resolve(rvas, &WEP_ADD_OBJECT_COMPONENTS);
    let rem_rva = resolve(rvas, &WEP_REMOVE_OBJECT_COMPONENT);
    let on_rva = resolve(rvas, &WEP_IS_MOD_ON_OBJECT);
    if add_rva == 0 || rem_rva == 0 || on_rva == 0 {
        return "Silencers: not available for this game build".into();
    }
    // SAFETY: 1.0.2.1 weapon-object script commands (from VISE's research), gated as above.
    let add_parts: extern "system" fn(*const ScriptHandle, *const AddComponentReq) =
        unsafe { std::mem::transmute((base + add_rva) as usize) };
    let remove_part: extern "system" fn(*const ScriptHandle, u32) =
        unsafe { std::mem::transmute((base + rem_rva) as usize) };
    let is_on: extern "system" fn(*const ScriptHandle, u32) -> bool =
        unsafe { std::mem::transmute((base + on_rva) as usize) };

    let active_hash = super::read_active_weapon_hash(base, rvas).unwrap_or(0);
    let objs = super::collect_equipped_weapon_objects(base, rvas);
    let mut fitted: Vec<&str> = Vec::new();
    let mut failed: Vec<&str> = Vec::new();
    let mut already_on = 0u32;
    let mut no_part = 0u32;
    let mut removed = 0u32;

    for (i, &obj) in objs.iter().enumerate() {
        let mut hash = weapon_object_hash(base, rvas, obj);
        if hash == 0 && i == 0 {
            // The first object is the gun in your hands.
            hash = active_hash;
        }
        let Some(&(name, _, parts)) = silencer_family(hash) else {
            no_part += 1;
            continue;
        };
        if rvas.fn_get_script_handle_for_entity == 0 || obj < 0x10000 {
            continue;
        }
        let Some(h) = script_handle(base, rvas, obj) else {
            continue;
        };
        if !fit {
            let mut took_off = false;
            if let Some(&p) = parts.iter().find(|&&p| is_on(&h, p)) {
                remove_part(&h, p);
                took_off = true;
            } else if let Some(p) = learned_part(hash).filter(|&p| p != 0 && is_on(&h, p)) {
                remove_part(&h, p);
                took_off = true;
            }
            if took_off {
                removed += 1;
                // Put back the muzzle part we took off for the silencer, if any.
                let back = REMOVED_MUZZLE.lock().ok().and_then(|mut g| {
                    let i = g.iter().position(|e| e.0 == hash)?;
                    Some(g.remove(i).1)
                });
                if let Some(m) = back {
                    add_parts(&h, &AddComponentReq::new(m));
                }
            }
            continue;
        }
        if parts.iter().any(|&p| is_on(&h, p)) || learned_part(hash).is_some_and(|p| p != 0 && is_on(&h, p)) {
            already_on += 1;
            continue;
        }
        if !retry_refused && learned_part(hash) == Some(0) {
            failed.push(name);
            continue;
        }
        let try_part = |p: u32| -> bool {
            add_parts(&h, &AddComponentReq::new(p));
            is_on(&h, p)
        };
        if parts.iter().any(|&p| try_part(p)) {
            fitted.push(name);
            continue;
        }
        // The muzzle slot may already hold a regular part (brake / flash hider), as on the kits'
        // Duke 556. Take it off, try the silencer again, and put it back if that still fails.
        if let Some(&m) = muzzle_parts(hash).iter().find(|&&m| is_on(&h, m)) {
            remove_part(&h, m);
            if parts.iter().any(|&p| try_part(p)) {
                if let Ok(mut g) = REMOVED_MUZZLE.lock() {
                    g.retain(|e| e.0 != hash);
                    g.push((hash, m));
                }
                crate::log_trainer_once(&format!(
                    "Silencers: {name}: took off muzzle part 0x{m:08X} to make room for the silencer"
                ));
                fitted.push(name);
                continue;
            }
            add_parts(&h, &AddComponentReq::new(m));
        }
        // The gun's own parts didn't take (seen on the Duke 556): try a part that worked before,
        // then every other silencer in the table once, and remember the result (0 = none fits).
        let learned = learned_part(hash);
        if !retry_refused && learned == Some(0) {
            failed.push(name);
            continue;
        }
        let found = learned.filter(|&p| try_part(p)).or_else(|| {
            SILENCER_TABLE
                .iter()
                .flat_map(|e| e.2.iter().copied())
                .filter(|p| !parts.contains(p) && Some(*p) != learned)
                .find(|&p| try_part(p))
        });
        match found {
            Some(p) => {
                remember_part(hash, p);
                crate::log_trainer_once(&format!(
                    "Silencers: {name} took part 0x{p:08X} (not in its own table entry)"
                ));
                fitted.push(name);
            }
            None => {
                remember_part(hash, 0);
                let on: Vec<String> = muzzle_parts(hash)
                    .iter()
                    .filter(|&&m| is_on(&h, m))
                    .map(|m| format!("0x{m:08X}"))
                    .collect();
                crate::log_trainer_once(&format!(
                    "Silencers: {name} refused every silencer; muzzle parts on it: [{}]",
                    on.join(", ")
                ));
                failed.push(name);
            }
        }
    }

    if fit {
        format!(
            "Silencers: fitted [{}], already on {already_on}, failed [{}], {no_part} gun(s) without a silencer part, {} weapon object(s) seen",
            fitted.join(", "),
            failed.join(", "),
            objs.len()
        )
    } else {
        format!("Silencers: removed {removed}")
    }
}

fn learned_part(hash: u32) -> Option<u32> {
    LEARNED_PARTS
        .lock()
        .ok()
        .and_then(|g| g.iter().find(|(h, _)| *h == hash).map(|&(_, p)| p))
}

fn remember_part(hash: u32, part: u32) {
    if let Ok(mut g) = LEARNED_PARTS.lock() {
        g.retain(|(h, _)| *h != hash);
        g.push((hash, part));
    }
}

pub fn set_keep_silencers(on: bool) {
    KEEP_SILENCERS.store(on, Ordering::Relaxed);
}

pub fn keep_silencers_on() -> bool {
    KEEP_SILENCERS.load(Ordering::Relaxed)
}

/// `clock_ms` times at which to fit silencers again (0 = none pending). Used after
/// a silenced kit is handed out, because new guns take a moment to appear.
static PENDING_FIT_AT: [AtomicU64; 2] = [AtomicU64::new(0), AtomicU64::new(0)];

pub fn schedule_silencer_fit() {
    let now = clock_ms();
    PENDING_FIT_AT[0].store(now + 1_200, Ordering::Relaxed);
    PENDING_FIT_AT[1].store(now + 3_500, Ordering::Relaxed);
}

fn cancel_pending_silencer_fit() {
    PENDING_FIT_AT[0].store(0, Ordering::Relaxed);
    PENDING_FIT_AT[1].store(0, Ordering::Relaxed);
}

// ---------------------------------------------------------------------------------------------
// Max Performance switches
// ---------------------------------------------------------------------------------------------

static MAXPERF_GRIP: AtomicBool = AtomicBool::new(true);
static MAXPERF_NEON: AtomicBool = AtomicBool::new(true);

pub fn set_max_perf_grip(on: bool) {
    MAXPERF_GRIP.store(on, Ordering::Relaxed);
}
pub fn max_perf_grip() -> bool {
    MAXPERF_GRIP.load(Ordering::Relaxed)
}
pub fn set_max_perf_neon(on: bool) {
    MAXPERF_NEON.store(on, Ordering::Relaxed);
}
pub fn max_perf_neon() -> bool {
    MAXPERF_NEON.load(Ordering::Relaxed)
}

/// Ranks a performance part by its name: the highest level / stage number first, then
/// race > performance/pro > sport > street/tuned. `None` for "remove"/"stock"/"none" entries.
pub(super) fn perf_part_score(name: &str) -> Option<i32> {
    let lo = name.trim().to_ascii_lowercase();
    if lo.is_empty() {
        return Some(0);
    }
    if lo.contains("remove") || lo == "none" || lo.contains("stock") {
        return None;
    }
    let mut level = 0i32;
    let mut digits = String::new();
    for ch in lo.chars().chain(std::iter::once(' ')) {
        if ch.is_ascii_digit() {
            digits.push(ch);
        } else if !digits.is_empty() {
            if let Ok(v) = digits.parse::<i32>()
                && v <= 20
            {
                level = level.max(v);
            }
            digits.clear();
        }
    }
    let has = |w: &str| lo.split(|c: char| !c.is_ascii_alphanumeric()).any(|t| t == w);
    let tier = if has("race") || has("racing") || has("ultimate") {
        4
    } else if has("performance") || has("pro") {
        3
    } else if has("sport") {
        2
    } else if has("street") || has("tuned") {
        1
    } else {
        0
    };
    Some(level * 10 + tier)
}

/// Picks the best item of one shop list. Falls back to the last item when no item has a usable name.
pub(super) fn pick_best_part(items: &[u32], names: &[String]) -> Option<(u32, usize)> {
    let named = names.iter().any(|n| !n.trim().is_empty());
    if !named {
        return items.last().map(|&h| (h, items.len() - 1));
    }
    let mut best: Option<(i32, usize)> = None;
    for (i, _) in items.iter().enumerate() {
        let name = names.get(i).map(String::as_str).unwrap_or("");
        if let Some(s) = perf_part_score(name)
            && best.is_none_or(|(bs, _)| s >= bs)
        {
            best = Some((s, i));
        }
    }
    best.map(|(_, i)| (items[i], i))
}

/// Part name for the log: the shop's name, else the hash.
pub(super) fn part_label(names: &[String], idx: usize, hash: u32) -> String {
    match names.get(idx).map(|s| s.trim()) {
        Some(n) if !n.is_empty() => n.to_owned(),
        _ => format!("0x{hash:08X}"),
    }
}

// ---------------------------------------------------------------------------------------------
// In-car flag for the menu, and the periodic work
// ---------------------------------------------------------------------------------------------

static PLAYER_IN_VEHICLE: AtomicBool = AtomicBool::new(false);
static CLOCK_START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
static LAST_NITROUS_MS: AtomicU64 = AtomicU64::new(0);
static LAST_KEEP_MS: AtomicU64 = AtomicU64::new(0);
static LAST_INCAR_MS: AtomicU64 = AtomicU64::new(0);
/// Last lines logged by Infinite Nitrous and Keep Silencers On, so they only log when something changes.
static LAST_NITROUS_LOG: Mutex<String> = Mutex::new(String::new());
static LAST_KEEP_LOG: Mutex<String> = Mutex::new(String::new());

fn log_on_change(last: &Mutex<String>, msg: String) {
    if let Ok(mut l) = last.lock()
        && *l != msg
    {
        crate::log_trainer_once(&msg);
        *l = msg;
    }
}

/// Max Performance parts to look at again a moment later: the game fits parts a frame or more after
/// the command, so an instant check can't tell whether they went on.
struct MaxPerfCheck {
    /// Entity id of the car.
    ent: u32,
    /// `(slot label, category, part, part name)`.
    parts: Vec<(&'static str, u32, u32, String)>,
}
static MAXPERF_CHECK: Mutex<Option<MaxPerfCheck>> = Mutex::new(None);
/// When to run `MAXPERF_CHECK`, in `clock_ms` time (0 = none pending).
static MAXPERF_DUE: AtomicU64 = AtomicU64::new(0);

pub(super) fn queue_maxperf_check(ent: u32, parts: Vec<(&'static str, u32, u32, String)>) {
    if parts.is_empty() {
        return;
    }
    let due = clock_ms() + 1_500;
    if let Ok(mut g) = MAXPERF_CHECK.lock() {
        *g = Some(MaxPerfCheck { ent, parts });
    }
    MAXPERF_DUE.store(due, Ordering::Relaxed);
}

fn clock_ms() -> u64 {
    CLOCK_START.get_or_init(Instant::now).elapsed().as_millis() as u64
}

/// `true` when the player was in a vehicle at the last check (updated about every 150 ms).
pub fn player_in_vehicle() -> bool {
    PLAYER_IN_VEHICLE.load(Ordering::Relaxed)
}

/// `true` once the main tick has sampled `player_in_vehicle()` at least once.
pub fn player_in_vehicle_sampled() -> bool {
    LAST_INCAR_MS.load(Ordering::Relaxed) != 0
}

/// Cheap check for the main tick's idle path: `true` when something below is due.
pub(super) fn needs_tick() -> bool {
    let now = clock_ms();
    let last_incar = LAST_INCAR_MS.load(Ordering::Relaxed);
    last_incar == 0
        || now.saturating_sub(last_incar) >= 150
        || (INFINITE_NITROUS.load(Ordering::Relaxed)
            && now.saturating_sub(LAST_NITROUS_MS.load(Ordering::Relaxed)) >= 1_000)
        || (KEEP_SILENCERS.load(Ordering::Relaxed)
            && now.saturating_sub(LAST_KEEP_MS.load(Ordering::Relaxed)) >= 2_000)
        || {
            let d = MAXPERF_DUE.load(Ordering::Relaxed);
            d != 0 && now >= d
        }
        || PENDING_FIT_AT.iter().any(|t| {
            let at = t.load(Ordering::Relaxed);
            at != 0 && now >= at
        })
}

/// Runs on the game's main thread every tick.
pub(super) fn tick(base: u64, rvas: &RvaTable) {
    let now = clock_ms();
    if LAST_INCAR_MS.load(Ordering::Relaxed) == 0
        || now.saturating_sub(LAST_INCAR_MS.load(Ordering::Relaxed)) >= 150
    {
        LAST_INCAR_MS.store(now.max(1), Ordering::Relaxed);
        PLAYER_IN_VEHICLE.store(super::read_current_vehicle(base, rvas).is_some(), Ordering::Relaxed);
    }
    if INFINITE_NITROUS.load(Ordering::Relaxed)
        && now.saturating_sub(LAST_NITROUS_MS.load(Ordering::Relaxed)) >= 1_000
    {
        LAST_NITROUS_MS.store(now, Ordering::Relaxed);
        if let Some(veh) = super::read_current_vehicle(base, rvas) {
            match fill_nitrous_on(base, rvas, veh) {
                Ok(m) | Err(m) => log_on_change(&LAST_NITROUS_LOG, m),
            }
        }
    }
    let due = MAXPERF_DUE.load(Ordering::Relaxed);
    if due != 0 && now >= due {
        MAXPERF_DUE.store(0, Ordering::Relaxed);
        if let Some(c) = MAXPERF_CHECK.lock().ok().and_then(|mut g| g.take()) {
            let res: Vec<String> = c
                .parts
                .iter()
                .map(|(label, cat, item, name)| {
                    let on = super::read_veh_mod_in_category(base, rvas, c.ent, *cat) == *item;
                    format!("{label}: {name} {}", if on { "on" } else { "NOT on" })
                })
                .collect();
            crate::log_trainer_once(&format!("Max Performance check 1.5 s later: [{}]", res.join(", ")));
        }
    }
    if KEEP_SILENCERS.load(Ordering::Relaxed)
        && now.saturating_sub(LAST_KEEP_MS.load(Ordering::Relaxed)) >= 2_000
    {
        LAST_KEEP_MS.store(now, Ordering::Relaxed);
        log_on_change(&LAST_KEEP_LOG, apply_silencers(base, rvas, true, false));
    }
    let mut fit_now = false;
    for t in &PENDING_FIT_AT {
        let at = t.load(Ordering::Relaxed);
        if at != 0 && now >= at {
            t.store(0, Ordering::Relaxed);
            fit_now = true;
        }
    }
    if fit_now {
        crate::log_trainer_once(&apply_silencers(base, rvas, true, true));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silencer_table_has_24_guns_and_43_parts() {
        assert_eq!(SILENCER_TABLE.len(), 24);
        assert_eq!(SILENCER_TABLE.iter().map(|e| e.2.len()).sum::<usize>(), 43);
        let mut hashes: Vec<u32> = SILENCER_TABLE.iter().map(|e| e.1).collect();
        hashes.sort_unstable();
        hashes.dedup();
        assert_eq!(hashes.len(), 24, "one entry per gun");
    }

    #[test]
    fn add_request_layout() {
        let r = AddComponentReq::new(0xDEAD_BEEF);
        assert_eq!(r.0[0..5], [0, 0, 1, 1, 8]);
        assert_eq!(r.0[10], 0xDEAD_BEEF);
        assert!(r.0[11..].iter().all(|&v| v == 0));
    }

    #[test]
    fn best_part_prefers_level_then_race() {
        let n = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let items = [1, 2, 3, 4];
        assert_eq!(pick_best_part(&items, &n(&["Street", "Race", "Sport", "Remove"])), Some((2, 1)));
        assert_eq!(pick_best_part(&items, &n(&["Level 1", "Level 3", "Level 2", "Race"])), Some((2, 1)));
        assert_eq!(pick_best_part(&items, &n(&["", "", "", ""])), Some((4, 3)));
        assert_eq!(pick_best_part(&items, &n(&["Stage 2 Turbo", "Stage 1 Turbo", "", "Remove Turbo"])), Some((1, 0)));
        assert_eq!(perf_part_score("Remove Turbo"), None);
    }

    #[test]
    fn part_label_falls_back_to_hash() {
        let names = vec![String::new(), "Race Brakes".to_string()];
        assert_eq!(part_label(&names, 0, 0xAB), "0x000000AB");
        assert_eq!(part_label(&names, 1, 0xAB), "Race Brakes");
        assert_eq!(part_label(&names, 5, 0x1), "0x00000001");
    }
}
