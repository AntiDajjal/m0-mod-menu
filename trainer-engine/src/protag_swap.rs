//! Built-in Protagonist Swap Engine (adapted from Protagonist Swap Mod alpha 2.0, GPL-3.0-or-later)
//! integrated directly into `m0-trainer-engine` with M0's 4-layer crash shield and rendering-glitch fixes:
//!   1. All 312 GTA VI story characters + Lucia-as-Jason / Jason-as-Lucia + Vicki's Base Skin (native
//!      MetaPed composer removing only `BASE_SKIN_OFF`, keeping `0x4ddc4266` for intact skin shading).
//!   2. Self-identity guard in `Lead::worn()` preventing mesh flicker / self-re-interception on copied
//!      and composed looks.
//!   3. Main-thread-only `ready_early_safe()` & cold-load `MAIN_TID` capture so save-load outfits stream
//!      before composition (zero floating clothes / missing torso), while worker threads (`BUILD_PED`)
//!      stay strictly read-only.
//!   4. Post-swap 2-pass MetaPed expression rebind (`hook::schedule_external_fit_rebind`), 500 ms UI
//!      edit debounce, session `(model_number, look_12b)` streaming dedup, and 800 ms cooldown.
//!
//! No separate DLL, no Win32 GDI popup window, no IAT key hooks, and zero `F5` conflict with Larp.

#![allow(non_snake_case, dead_code)]

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{
    AtomicBool, AtomicU8, AtomicU32, AtomicU64, AtomicUsize,
    Ordering::{Acquire, Relaxed, Release},
};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

pub const ENGINE_VERSION: &str = "alpha 2.0 (Built-In)";
pub const LEADS: usize = 2;

/// Protagonist model keys (`player_story000_00` = Lucia, `player_story000_01` = Jason).
pub const LEAD_KEYS: [u64; LEADS] = [0x6b13_b6b4_3f95_9856, 0xfbf1_dae4_1545_b75d];
/// Vicki's model key (`cs_vicki`), which gains an extra composed "Base Skin" look.
pub const VICKI_KEY: u64 = 0x6307_3d1e_e4a0_783a;
/// Furverts event ped key (`ie_polcc_m_00`, owns Chase Fox Fursuit #2, Apex Lioness Fursuit #3,
/// Furry Hoodie & Paws #1, Chase Alt Head #6, and Apex Unmasked #7).
pub const FURVERTS_KEY: u64 = 0xc10b_46c5_b409_c8e8;
/// Gorilla Fursuit ped key (`csc_eco_monk_m_00`, Look #5).
pub const GORILLA_SUIT_KEY: u64 = 0x2155_ede2_cf66_8998;
/// Swamp Monster Suit ped key (`ex_discohs_m_00`, Look #3).
pub const SWAMP_MONSTER_KEY: u64 = 0xa49b_6fa4_011a_1447;

const TESTED: [&[&str]; LEADS] = [
    &["vicki", "mandy", "baelux", "roxy", "chase", "apex"],
    &["cal", "boobie", "drequan", "raul", "brian", "chase", "apex"],
];
const OWN_KIND: [u8; LEADS] = [b'f', b'm'];

/// Shared GTA VI 1.0.2.1 `outfit_000` dev placeholder hash (`0x2f6863dd`, Jason's oversized white
/// T-shirt + camo shorts). On Lucia (`player_story000_00`), this male shirt does NOT conform to
/// her chest mesh and leaves her breasts clipping straight through the shirt — NEVER use it as
/// Lucia's fallback `own_look` or default cross-protagonist swap outfit!
pub const BROKEN_SHARED_DEFAULT_LOOK_ID: u32 = 0x2f68_63dd;

/// Verified native female-fitted Lucia clothed outfit hashes (`names.json`, gender `F`), in
/// preference order, used whenever Lucia reverts via `take_off()` / bodiless guard or when Jason
/// swaps to Lucia at default look index `0`.
pub const LUCIA_CLEAN_DEFAULT_LOOK_IDS: [u32; 4] = [
    0x2fc0_cbac, // T-Shirt, Pants & Shoes (Lucia) #1
    0x1f0a_3ff4, // T-Shirt, Shorts & Shoes (Lucia) #1
    0x2ecb_a5eb, // Hoodie, Pants & Shoes (Lucia) #1
    0x24ca_74e7, // Tank Top, Pants & Shoes (Lucia) #1
];

/// Verified native male-fitted Jason clothed outfit hashes (`names.json`, gender `M`), in
/// preference order, used when Lucia swaps to Jason at default look index `0` so Jason's male body
/// + clothing loads cleanly instead of shared `outfit_000` (`0x2f6863dd`) over Lucia's torso!
pub const JASON_CLEAN_DEFAULT_LOOK_IDS: [u32; 4] = [
    0x303d_6779, // Story Outfit (Jason) #1
    0xb955_3f0c, // Jacket, Pants & Boots (Jason)
    0x1538_bad7, // T-Shirt & Pants (Jason) #1
    0x135e_8f1e, // T-Shirt, Shorts & Shoes (Jason) #1
];

/// Pure look-index selector for Lucia/Jason default looks: picks the first entry matching a
/// verified clean gendered hash, else the first entry whose look ID is NOT broken `0x2f6863dd`
/// (`outfit_000`), falling back to `0` only if no other look exists.
pub fn pick_clean_lead_look_index(look_ids: &[u32], is_lucia: bool) -> usize {
    if look_ids.is_empty() {
        return 0;
    }
    let preferred = if is_lucia {
        &LUCIA_CLEAN_DEFAULT_LOOK_IDS
    } else {
        &JASON_CLEAN_DEFAULT_LOOK_IDS
    };
    for &want in preferred {
        if let Some(pos) = look_ids.iter().position(|&id| id == want) {
            return pos;
        }
    }
    if let Some(pos) = look_ids
        .iter()
        .position(|&id| id != 0 && id != BROKEN_SHARED_DEFAULT_LOOK_ID)
    {
        return pos;
    }
    0
}

/// Default outfit index to select automatically when picking a character whose signature look is
/// not at index `0` (verified linearly against `packs.rpf@0x11cfbf000` & `0x01d6fce0`).
pub fn default_look_for_id(id: &str) -> usize {
    match id {
        "chase" => 2,
        "apex" => 3,
        "furry_hoodie" => 1,
        "gorilla_suit" => 5,
        "swamp_monster" => 3,
        _ => 0,
    }
}

/// Verified `(v0_look_id, v1_filed_hash)` signature from `packs.rpf@0x11cfbf000` for pinned
/// fursuit / costume characters so even if look order ever changes, the exact fursuit is matched.
pub fn preferred_look_hashes_for_id(id: &str) -> Option<(u32, u32)> {
    match id {
        "chase" => Some((0xa4b6_b621, 0xb39a_ae8e)),
        "apex" => Some((0xcd3a_e3e5, 0x5ac3_7ccd)),
        "furry_hoodie" => Some((0x7cf5_b63f, 0xbe4f_c3f8)),
        "gorilla_suit" => Some((0xeef1_8744, 0x0331_af1c)),
        "swamp_monster" => Some((0xb102_e862, 0x89ea_8d9b)),
        _ => None,
    }
}

/// Human-readable outfit label for special fursuit / costume ped archetypes.
pub fn look_display_name(key: u64, look_idx: usize) -> Option<&'static str> {
    match (key, look_idx) {
        (FURVERTS_KEY, 0) => Some("Civilian Shorts"),
        (FURVERTS_KEY, 1) => Some("Furry Hoodie & Paws"),
        (FURVERTS_KEY, 2) => Some("Chase (Fox Fursuit)"),
        (FURVERTS_KEY, 3) => Some("Apex (Lioness Fursuit)"),
        (FURVERTS_KEY, 4) => Some("Civilian Casual"),
        (FURVERTS_KEY, 5) => Some("Civilian Cap"),
        (FURVERTS_KEY, 6) => Some("Chase (Alt Fox Head)"),
        (FURVERTS_KEY, 7) => Some("Apex (Unmasked)"),
        (GORILLA_SUIT_KEY, 5) => Some("Gorilla Fursuit"),
        (SWAMP_MONSTER_KEY, 3) => Some("Swamp Monster Suit"),
        _ => None,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Wardrobe {
    Off,
    On,
    Auto,
}

/// Segregated roster groups in a lead's character list (matching Alpha 2.0).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Group {
    Own,
    Main,
    Same,
    Unknown,
    Other,
}

#[derive(Clone, Copy, Debug)]
pub struct Character {
    pub id: &'static str,
    pub name: &'static str,
    pub key: u64,
    /// `b'f'` female, `b'm'` male, `b'?'` unspecified, `0` the lead themselves.
    pub kind: u8,
}

static ROSTERS: [OnceLock<Vec<Character>>; LEADS] = [OnceLock::new(), OnceLock::new()];

/// Dynamic Alpha 2.0 roster for each lead (314 entries: Own -> Main Cast + Other Lead -> Same-Kind
/// Story NPCs -> Unknown-Kind Story NPCs -> Cross-Gender Experimental Story NPCs).
pub fn roster(lead: usize) -> &'static [Character] {
    let l = lead.min(1);
    ROSTERS[l].get_or_init(|| {
        let all = crate::protag_roster::ALL;
        let make = |c: &(&'static str, &'static str, u64, u8)| Character {
            id: c.0,
            name: c.1,
            key: c.2,
            kind: c.3,
        };
        let mut list = Vec::with_capacity(all.len() + 2);
        list.push(Character {
            id: ["lucia", "jason"][l],
            name: ["Lucia (herself)", "Jason (himself)"][l],
            key: 0,
            kind: 0,
        });
        list.extend(
            TESTED[l]
                .iter()
                .filter_map(|id| all.iter().find(|c| c.0 == *id))
                .map(make),
        );
        // Each lead can also play as the other protagonist at the end of the Main Cast.
        list.push(Character {
            id: ["jason", "lucia"][l],
            name: ["Jason", "Lucia"][l],
            key: LEAD_KEYS[1 - l],
            kind: OWN_KIND[1 - l],
        });
        let rest = |kind: u8| {
            all.iter()
                .filter(move |c| c.3 == kind && !TESTED[l].contains(&c.0))
        };
        let other = if l == 0 { b'm' } else { b'f' };
        list.extend(rest(OWN_KIND[l]).map(make));
        list.extend(rest(b'?').map(make));
        list.extend(rest(other).map(make));
        list
    })
}

/// Group classification of the character at `index` in `roster(lead)`.
pub fn group(lead: usize, index: usize) -> Group {
    let l = lead.min(1);
    let list = roster(l);
    let kind = list[index.min(list.len() - 1)].kind;
    if index == 0 {
        Group::Own
    } else if index <= TESTED[l].len() + 1 {
        Group::Main
    } else if kind == OWN_KIND[l] {
        Group::Same
    } else if kind == b'?' {
        Group::Unknown
    } else {
        Group::Other
    }
}

/// Number of Main Cast fast-stepper entries (`Own` + tested cast + other lead).
pub fn quick(lead: usize) -> usize {
    2 + TESTED[lead.min(1)].len()
}

/// Returns `true` when the character at `index` uses the opposite gender's look on the lead's
/// skeleton (experimental — may show stretched hands/wrists on the lead's own rig).
pub fn other_kind(lead: usize, index: usize) -> bool {
    let l = lead.min(1);
    let list = roster(l);
    let kind = list[index.min(list.len() - 1)].kind;
    index != 0 && kind != b'?' && kind != OWN_KIND[l]
}

/// Indices into `roster(lead)` of the 5 most recently picked non-default characters (newest first).
pub fn recent(lead: usize) -> Vec<usize> {
    let l = lead.min(1);
    let ids = RECENT.lock().map(|r| r[l].clone()).unwrap_or_default();
    ids.iter()
        .filter_map(|id| roster(l).iter().position(|c| c.id == *id))
        .collect()
}

/// Extra mod-composed looks appended after a character's native story looks (1 for Vicki's Base Skin).
pub fn extra_looks(lead: usize) -> usize {
    usize::from(character(lead).key == VICKI_KEY)
}

/// True when `look_idx` selects Vicki's composed Base Skin look (`look_idx == known_count`).
pub fn is_base_skin_index(lead: usize, look_idx: usize, known_count: usize) -> bool {
    extra_looks(lead) > 0 && known_count > 0 && look_idx == known_count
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
    pub persist_swap: bool,
    pub keep_masks_in_cutscenes: bool,
    pub cutscene_mask_hooks_active: bool,
    pub lucia_char_idx: usize,
    pub lucia_look: usize,
    pub lucia_look_count: usize,
    pub lucia_extra_looks: usize,
    pub lucia_wardrobe_on: bool,
    pub lucia_status: usize,
    pub lucia_other_kind: bool,
    pub lucia_skin_worn: bool,
    pub jason_char_idx: usize,
    pub jason_look: usize,
    pub jason_look_count: usize,
    pub jason_extra_looks: usize,
    pub jason_wardrobe_on: bool,
    pub jason_status: usize,
    pub jason_other_kind: bool,
    pub jason_skin_worn: bool,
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
/// Opt-in flag (`persist_swap` in `protagonist-swap.ini`, default `false`):
/// When OFF, Character Swap is strictly session-only so trying a character once NEVER silently
/// auto-swaps Lucia/Jason on future game launches unless the user explicitly enables persistence.
static PERSIST_SWAP: AtomicBool = AtomicBool::new(false);
static PLACES: AtomicBool = AtomicBool::new(false);
static SWAPPED: [AtomicBool; LEADS] = [AtomicBool::new(false), AtomicBool::new(false)];
/// Preserved for full Alpha 2.0 INI roundtrip compatibility (body switch stays disabled in Alpha 2.0).
static BODY: [AtomicBool; LEADS] = [AtomicBool::new(false), AtomicBool::new(false)];
static RECENT: Mutex<[Vec<&'static str>; LEADS]> = Mutex::new([Vec::new(), Vec::new()]);
static FILE_LOCK: Mutex<()> = Mutex::new(());
static LOG_LOCK: Mutex<()> = Mutex::new(());

/// Crash-shield timing state (monotonic ms since engine start).
static START_EPOCH: OnceLock<Instant> = OnceLock::new();
static LAST_UI_EDIT_MS: AtomicU64 = AtomicU64::new(0);
static LAST_LIVE_APPLY_MS: AtomicU64 = AtomicU64::new(0);
static PENDING_DEBOUNCE: AtomicBool = AtomicBool::new(false);
const UI_DEBOUNCE_MS: u64 = 500;
const LIVE_APPLY_COOLDOWN_MS: u64 = 1200;
/// M0 v1.6.7: Window (ms) during which intentional M0 Wardrobe / Burka / Outfit commits bypass
/// `protag_swap` intercepts so custom clothing never fights Protagonist Swap or stale revert guards.
static M0_WARDROBE_BYPASS_UNTIL_MS: AtomicU64 = AtomicU64::new(0);
/// M0 v1.7.3: Sticky per-lead flag set whenever M0 Wardrobe / Outfits / Full Body Clothes dresses
/// a swapped character in-game, so custom clothes permanently survive car entry, mirrors, and
/// RAGE9 outfit refreshes instead of reverting when the 4-second bypass expires.
/// Automatically cleared on character switch, look cycle, Restore Default Outfit, Wardrobe OFF, or
/// cold session load (`create_entered`).
static CUSTOM_DRESSED: [AtomicBool; LEADS] = [AtomicBool::new(false), AtomicBool::new(false)];
/// Per-session cold save-load bodiless-outfit guard (re-armed on `CREATE_PLAYER`; disarmed once
/// `take_off()` cleanly dresses default or the user intentionally edits clothes in M0 Wardrobe).
static SAVE_LOAD_BODILESS_GUARD: [AtomicBool; LEADS] =
    [AtomicBool::new(true), AtomicBool::new(true)];
/// Deferred `StreamReq24` retirement delay (ms): keeps outgoing character assets pinned while
/// RAGE9's async `g_MetaPedQueueA` finishes building the incoming ped drawable, then releases
/// refcounts cleanly via `stream_req_dtor` so streaming pool usage stays strictly O(1).
const STREAM_REQ_RETIRE_DELAY_MS: u64 = 2500;
const MAX_RETIRING_STREAM_REQS: usize = 4;

/// Maps an underlying protagonist ped's base MetaPed type (`1` = Lucia, `0` = Jason) to lead index.
#[inline]
pub fn lead_for_base_mp_type(base_mp_type: u8) -> usize {
    if base_mp_type == 1 { 0 } else { 1 }
}

/// Notifies Protagonist Swap that M0 Wardrobe / Outfits / Burka Mode is intentionally styling the
/// local player ped, opening a 4-second bypass window and disarming the cold save-load revert guard.
pub fn note_m0_wardrobe_activity() {
    let until = now_ms().saturating_add(4000);
    M0_WARDROBE_BYPASS_UNTIL_MS.store(until, Release);
    SAVE_LOAD_BODILESS_GUARD[0].store(false, Release);
    SAVE_LOAD_BODILESS_GUARD[1].store(false, Release);
}

/// Marks the active swapped lead as custom-dressed by M0 Wardrobe / Presets / Full Body Clothes
/// so composed custom outfits stay permanently intact while preserving the swapped character's body.
pub fn mark_active_lead_custom_dressed(base_mp_type: u8) {
    note_m0_wardrobe_activity();
    let l = lead_for_base_mp_type(base_mp_type);
    if !restore() && character(l).key != 0 {
        CUSTOM_DRESSED[l].store(true, Release);
        reset_repeat_guard();
        #[cfg(windows)]
        win_impl::clear_healed_cache_for_lead(l);
    }
}

/// Returns `true` if `lead` currently has sticky custom M0 clothes layered over a swapped character.
pub fn is_lead_custom_dressed(lead: usize) -> bool {
    CUSTOM_DRESSED[lead.min(1)].load(Acquire)
}

/// If the local protagonist ped (with underlying `base_mp_type`: `1` = Lucia, `0` = Jason) is
/// actively swapped to another character, returns `Some(effective_mp_type)` matching the swapped
/// character's visual gender rig (`0` = Male, `1` = Female). Returns `None` when unswapped.
pub fn active_swap_effective_mp_type(base_mp_type: u8) -> Option<u8> {
    if restore() {
        return None;
    }
    let l = lead_for_base_mp_type(base_mp_type);
    let idx = character_index(l);
    if character(l).key == 0 {
        return None;
    }
    let native_mp = if l == 0 { 1u8 } else { 0u8 };
    let eff = if other_kind(l, idx) {
        1u8.saturating_sub(native_mp)
    } else {
        native_mp
    };
    Some(eff)
}

/// Returns the display name of the active swapped character for `base_mp_type`, or `None` if unswapped.
pub fn active_swap_character_name(base_mp_type: u8) -> Option<&'static str> {
    if restore() {
        return None;
    }
    let l = lead_for_base_mp_type(base_mp_type);
    let ch = character(l);
    if ch.key == 0 {
        None
    } else {
        Some(ch.name)
    }
}

/// Clears custom M0 clothes on the currently swapped protagonist and immediately re-applies that
/// swapped character's chosen look (returns `true` if a swap was active and re-applied).
pub fn restore_swapped_character_look(base_mp_type: u8) -> bool {
    if restore() {
        return false;
    }
    let l = lead_for_base_mp_type(base_mp_type);
    if character(l).key == 0 {
        return false;
    }
    CUSTOM_DRESSED[l].store(false, Release);
    #[cfg(windows)]
    win_impl::clear_healed_cache_for_lead(l);
    M0_WARDROBE_BYPASS_UNTIL_MS.store(0, Release);
    FORCE_REAPPLY[l].store(true, Relaxed);
    LAST_UI_EDIT_MS.store(0, Relaxed);
    LAST_LIVE_APPLY_MS.store(0, Relaxed);
    PENDING_DEBOUNCE.store(false, Relaxed);
    reset_repeat_guard();
    log_line(&format!(
        "ui: restored {}'s swapped look ({}) default outfit",
        ["Lucia", "Jason"][l],
        character(l).name
    ));
    true
}

/// Main-thread-only helper: decomposes any GTA VI `outfit_hash` into its raw MetaPed
/// `(item_hash, var_hash)` piece pairs via RAGE9's `LookupMetaPedOutfit` + `look_pieces` so M0 can
/// transfer ONLY the clothing/accessory garments from any of the 353+ full outfits onto a swapped
/// character while preserving their swapped face, head, and body!
pub fn decompose_outfit_handle_items(model_id: u32, outfit_hash: u32) -> Option<Vec<(u32, u32)>> {
    #[cfg(windows)]
    {
        win_impl::decompose_outfit_handle_items(model_id, outfit_hash)
    }
    #[cfg(not(windows))]
    {
        let _ = (model_id, outfit_hash);
        None
    }
}

#[inline]
pub(crate) fn is_m0_wardrobe_bypass_active() -> bool {
    let until = M0_WARDROBE_BYPASS_UNTIL_MS.load(Acquire);
    until != 0 && now_ms() < until
}

pub(crate) fn has_pending_revert_stream() -> bool {
    #[cfg(windows)]
    {
        win_impl::has_pending_revert_stream()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Invalidates tracked unswapped headgear categories (`cats.is_empty()` clears all categories)
/// and clears any cached composed heals so explicit M0 removals or toggle-OFF take effect cleanly.
pub fn invalidate_unswapped_headgear_cats(cats: &[u32]) {
    reset_repeat_guard();
    #[cfg(windows)]
    win_impl::invalidate_unswapped_headgear_cats(cats);
    #[cfg(not(windows))]
    let _ = cats;
}

/// Public wrapper checking whether `cat_hash` is a cutscene-protected headgear category.
#[inline]
pub fn is_protected_cutscene_mask_cat_pub(cat_hash: u32) -> bool {
    is_protected_cutscene_mask_cat(cat_hash)
}

#[inline]
fn known_furverts_headgear_cat(hash: u32) -> Option<u32> {
    match hash {
        0xf8d3_6144 | 0xfb1e_bace | 0x6df7_e091 => Some(crate::wardrobe::CAT_COSTUME),
        0xc698_79c5 | 0xf253_ef95 | 0x73a6_2cb1 | 0xb6f2_da7a | 0x4b7b_1777 => {
            Some(crate::wardrobe::CAT_MASKS)
        }
        _ => None,
    }
}

/// Resolves an incoming category OR item hash into its category hash when invalidating tracked
/// headgear from `apply_remove_metaped_category`.
pub fn resolve_cat_for_invalidate(hash: u32) -> u32 {
    if hash == 0 || is_protected_cutscene_mask_cat(hash) {
        return hash;
    }
    if let Some(c) = known_furverts_headgear_cat(hash) {
        return c;
    }
    if let Some(wi) = crate::names::lookup_wardrobe_item(hash)
        && wi.cat_hash != 0
    {
        return wi.cat_hash;
    }
    #[cfg(windows)]
    if let Some(cat) = win_impl::lookup_item_cat_any_mp(hash) {
        return cat;
    }
    hash
}

/// Records an equipped mask, hat, helmet, hood, or fursuit item into `LEAD_STATE[lead_idx].protected_headgear`
/// regardless of whether the Cutscene Mask Shield toggle is currently ON, so toggling it ON
/// right before a mission/cutscene (or equipping via single-item Wardrobe `kind == 1`) always keeps
/// the item protected!
pub fn note_equipped_headgear_item(base_mp_type: u8, item_hash: u32, var_hash: u32, cat_hash: u32) {
    if item_hash == 0 {
        return;
    }
    #[cfg(windows)]
    win_impl::note_equipped_headgear_item(base_mp_type, item_hash, var_hash, cat_hash);
    #[cfg(not(windows))]
    let _ = (base_mp_type, item_hash, var_hash, cat_hash);
}

/// Returns `true` when any lead has a deferred cutscene headgear merge restore ready at `now_ms_val`.
#[inline]
pub fn has_due_cutscene_headgear_restore(now_ms_val: u64) -> bool {
    #[cfg(windows)]
    {
        win_impl::has_due_cutscene_headgear_restore(now_ms_val)
    }
    #[cfg(not(windows))]
    {
        let _ = now_ms_val;
        false
    }
}

/// Consumes and returns tracked headgear `(cat_hash, item_hash, var_hash)` entries for
/// `base_mp_type` if a deferred cutscene restore is due at `now_ms_val`.
pub fn take_due_headgear_restore_for_ped(base_mp_type: u8, now_ms_val: u64) -> Vec<(u32, u32, u32)> {
    #[cfg(windows)]
    {
        win_impl::take_due_headgear_restore_for_ped(base_mp_type, now_ms_val)
    }
    #[cfg(not(windows))]
    {
        let _ = (base_mp_type, now_ms_val);
        Vec::new()
    }
}

/// Increments the telemetry counter for Cutscene Mask Shield restores performed on the main tick.
pub(crate) fn needs_main_tick_fallback() -> bool {
    #[cfg(windows)]
    {
        if !HOOKS_INSTALLED.load(Acquire) {
            return false;
        }
        let last = LAST_TICK_MS.load(Acquire);
        let stale = last != 0 && now_ms().saturating_sub(last) >= 250;
        let urgent = FORCE_REAPPLY[0].load(Relaxed)
            || FORCE_REAPPLY[1].load(Relaxed)
            || PENDING_DEBOUNCE.load(Relaxed);
        stale || (last == 0 && urgent)
    }
    #[cfg(not(windows))]
    {
        false
    }
}

pub(crate) fn tick_fallback_from_main_thread() {
    #[cfg(windows)]
    if needs_main_tick_fallback() {
        win_impl::run_tick_inner(true);
    }
}

pub fn record_cutscene_mask_saved_restore() {
    #[cfg(windows)]
    win_impl::record_cutscene_mask_saved_restore();
}

static HOOKS_INSTALLED: AtomicBool = AtomicBool::new(false);
static LAST_TICK_MS: AtomicU64 = AtomicU64::new(0);
static FALLBACK_TICK_LOGGED: AtomicBool = AtomicBool::new(false);
static EXTERNAL_DLL_SEEN: AtomicBool = AtomicBool::new(false);
static STATUS_NOTE: Mutex<String> = Mutex::new(String::new());
/// Captured Win32 thread ID of RAGE9's main simulation thread (the ONLY thread with valid TLS
/// for `LOAD_LOOK` and outfit-state allocation). Worker threads (`BUILD_PED` etc.) have zero TLS!
static MAIN_TID: AtomicU32 = AtomicU32::new(0);
static PENDING_FILES_SYNC: [AtomicBool; LEADS] = [AtomicBool::new(false), AtomicBool::new(false)];
static PENDING_STANDIN_SYNC: [AtomicBool; LEADS] = [AtomicBool::new(false), AtomicBool::new(false)];
/// Explicit reapply request set by UI toggles/resets so toggling Mod OFF or picking
/// "Lucia (herself)" / "Reset Both to Default" NEVER gets skipped by `seen` deduplication!
static FORCE_REAPPLY: [AtomicBool; LEADS] = [AtomicBool::new(false), AtomicBool::new(false)];
/// Worker-thread `BUILD_PED` deferred revert check: when a reverted lead spawns on a worker
/// thread with an uncached composed outfit, stores the 12B handle for main-thread inspection.
static PENDING_REVERT_CHECK: [Mutex<Option<[u8; 12]>>; LEADS] = [Mutex::new(None), Mutex::new(None)];
/// Deferred cutscene/mission headgear merge fallback armed when a non-composed (`kind != 3`)
/// or off-thread look could not be patched inline in `worn()`.
static PENDING_HEADGEAR_RESTORE: [AtomicBool; LEADS] =
    [AtomicBool::new(false), AtomicBool::new(false)];
static PENDING_HEADGEAR_RESTORE_AFTER_MS: [AtomicU64; LEADS] =
    [AtomicU64::new(0), AtomicU64::new(0)];
/// Deferred main-thread body check armed after an off-thread live Wardrobe/store outfit passes
/// on a swapped lead, so native lead body leaks are healed once the outfit lands on `local_player()`.
static PENDING_SWAPPED_BODY_CHECK_AT_MS: [AtomicU64; LEADS] =
    [AtomicU64::new(0), AtomicU64::new(0)];
static PENDING_SWAPPED_BODY_RECHECK_AT_MS: [AtomicU64; LEADS] =
    [AtomicU64::new(0), AtomicU64::new(0)];
static PENDING_OWN_BODY_CHECK_AT_MS: [AtomicU64; LEADS] =
    [AtomicU64::new(0), AtomicU64::new(0)];
static PENDING_OWN_BODY_RECHECK_AT_MS: [AtomicU64; LEADS] =
    [AtomicU64::new(0), AtomicU64::new(0)];
static LAST_LIVE_BODY_WATCH_MS: [AtomicU64; LEADS] =
    [AtomicU64::new(0), AtomicU64::new(0)];
static LAST_LIVE_BODY_HEAL_MS: [AtomicU64; LEADS] =
    [AtomicU64::new(0), AtomicU64::new(0)];
static LAST_HEALED_FP: [AtomicU32; LEADS] = [AtomicU32::new(0), AtomicU32::new(0)];
static HEAL_DIAG_COUNT: AtomicU32 = AtomicU32::new(0);
static OWN_SNAP_DIAG_COUNT: AtomicU32 = AtomicU32::new(0);
static OWN_BODY_DIAG_COUNT: AtomicU32 = AtomicU32::new(0);
static SWAPPED_BODY_DIAG_COUNT: AtomicU32 = AtomicU32::new(0);
static PENDING_HEAL_LOG_COUNT: AtomicU32 = AtomicU32::new(0);
static WARDROBE_REJECT_LOGS: AtomicU32 = AtomicU32::new(0);
static WARDROBE_LIVE_ALLOW_LOGS: AtomicU32 = AtomicU32::new(0);

fn format_pairs_hex(pairs: &[(u32, u32)]) -> String {
    let mut out = String::new();
    for (i, &(ih, vh)) in pairs.iter().take(64).enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        out.push_str(&format!("{ih:#010x}:{vh:#010x}"));
    }
    if pairs.len() > 64 {
        out.push_str(&format!(", ...(+{})", pairs.len() - 64));
    }
    out
}

/// Exact Win64 ABI 24-byte `strRequest` struct for GTA VI 1.0.2.1 `request_model_and_look_async`
/// (`0x007a0f90`), `is_stream_req_loaded` (`0x051e7ff0`), `resolve_stream_req_look` (`0x05bafb50`),
/// and `stream_req_dtor` (`0x05da07d0`). `look[10]` (`lod_mask`) sits at exact byte offset `+0x12`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct StreamReq24 {
    hdr_u16: u16,
    pad_02: u16,
    model_id: u32,
    look: [u8; 12],
    flags_14: [u8; 4],
}

/// Anti-flicker repeat-dress guard for `WRAPPER_DRESS_SITE`:
/// - `dress_called()` already returns early whenever `lead.worn()` returns `None` (meaning real
///   accepted in-game wardrobe/shop outfits NEVER even reach `RepeatGuard`!).
/// - For ANY rejected non-composed repeat (`kind != 3`), Call #2+ within 2 s is skipped.
/// - For ANY rejected composed repeat (`kind == 3`) — regardless of `wardrobe` mode (`Off`, `Auto`,
///   or `On`!) — Call #1 & #2 execute normally (zero risk of hanging save-loads, wardrobes, or
///   quick-menu callbacks), and Call #3+ of the exact same `(ped, look_id, filed, kind_nibble, r8,
///   r9, target_u64)` within 15 s is skipped! Ignoring volatile `look[10]` (LOD mask) and covering
///   up to 15 s gaps completely kills GTA VI's ambient `0x19e4ecd` re-dress flicker loop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct RepeatKey {
    ped: u64,
    look_id: u32,
    filed: u32,
    kind_nibble: u8,
    r8: u8,
    r9: u32,
    target_u64: u64,
}

impl RepeatKey {
    fn from_raw(ped: u64, look12: &[u8; 12], r8: u8, r9: u32, target_u64: u64) -> Self {
        Self {
            ped,
            look_id: u32::from_le_bytes([look12[0], look12[1], look12[2], look12[3]]),
            filed: u32::from_le_bytes([look12[4], look12[5], look12[6], look12[7]]),
            kind_nibble: look12[8] & 0x0f,
            r8,
            r9,
            target_u64,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct RepeatEntry {
    key: RepeatKey,
    last_seen: Instant,
    consecutive: u32,
}

#[derive(Clone, Debug)]
struct RepeatGuard {
    slots: [Option<RepeatEntry>; 4],
    next_evict: usize,
    /// Per-(ped, target_u64) debounce across distinct recomposed incoming `look_id/filed` pairs
    /// so RAGE9 MetaPed retries can never oscillate back to `self.look` at ~0.5 s intervals.
    target_debounce: [Option<(u64, u64, u32, u32, Instant)>; 4],
    next_target_evict: usize,
}

impl RepeatGuard {
    const TARGET_DEBOUNCE_MS: u64 = 1500;

    const fn new() -> Self {
        Self {
            slots: [None; 4],
            next_evict: 0,
            target_debounce: [None; 4],
            next_target_evict: 0,
        }
    }

    fn reset(&mut self) {
        self.slots = [None; 4];
        self.next_evict = 0;
        self.target_debounce = [None; 4];
        self.next_target_evict = 0;
    }

    fn should_skip(&mut self, key: RepeatKey, now: Instant) -> bool {
        let composed = key.kind_nibble == 3;
        let exact_match = self.slots.iter_mut().flatten().find(|e| e.key == key);
        if exact_match.is_none() && key.target_u64 != 0 {
            if let Some(prev_t) = self
                .target_debounce
                .iter_mut()
                .flatten()
                .find(|t| t.0 == key.ped && t.1 == key.target_u64)
            {
                let diff_incoming = prev_t.2 != key.look_id || prev_t.3 != key.filed;
                if diff_incoming
                    && now
                        .checked_duration_since(prev_t.4)
                        .is_some_and(|e| e < Duration::from_millis(Self::TARGET_DEBOUNCE_MS))
                {
                    return true;
                }
            }
        }
        if let Some(prev) = exact_match {
            let elapsed = now.duration_since(prev.last_seen);
            prev.last_seen = now;
            if !composed {
                if elapsed < Duration::from_millis(2000) {
                    prev.consecutive = prev.consecutive.saturating_add(1);
                    return true;
                }
                prev.consecutive = 1;
                self.record_target_forced(key, now);
                return false;
            }
            if elapsed < Duration::from_millis(15_000) {
                prev.consecutive = prev.consecutive.saturating_add(1);
                if prev.consecutive >= 3 {
                    return true;
                }
                self.record_target_forced(key, now);
                return false;
            }
            prev.consecutive = 1;
            self.record_target_forced(key, now);
            return false;
        }
        let slot = self.next_evict % self.slots.len();
        self.next_evict = (slot + 1) % self.slots.len();
        self.slots[slot] = Some(RepeatEntry {
            key,
            last_seen: now,
            consecutive: 1,
        });
        self.record_target_forced(key, now);
        false
    }

    fn record_target_forced(&mut self, key: RepeatKey, now: Instant) {
        if key.target_u64 == 0 {
            return;
        }
        if let Some(prev_t) = self
            .target_debounce
            .iter_mut()
            .flatten()
            .find(|t| t.0 == key.ped && t.1 == key.target_u64)
        {
            prev_t.2 = key.look_id;
            prev_t.3 = key.filed;
            prev_t.4 = now;
            return;
        }
        let slot = self.next_target_evict % self.target_debounce.len();
        self.next_target_evict = (slot + 1) % self.target_debounce.len();
        self.target_debounce[slot] = Some((key.ped, key.target_u64, key.look_id, key.filed, now));
    }
}

/// Pure fail-closed decision for whether a game-composed (`kind == 3`) outfit may pass through
/// onto a swapped lead:
/// - `pieces_available == false` (e.g. `BUILD_PED` running on a worker thread where `look_pieces`
///   cannot inspect uncached outfits) or `worn_total == 0`: **FAIL-CLOSED (`false`)** so a
///   bodiless floating-T-shirt save outfit can NEVER slip through on load!
/// - `custom_dressed == true` (sticky in-game flag set ONLY by intentional M0 Wardrobe / Outfits /
///   Full Body Clothes styling; cleared on every cold session load): allows custom multi-slot
///   outfits as long as at least 1 core swapped body/head piece remains (`swapped_core_held >= 1 || held >= 1`)
///   and `!has_native_body`!
/// - Otherwise (`!custom_dressed` — in-game wardrobe/shops & save-loads):
///   - `Wardrobe::Off`: NEVER allowed through (always wears the selected character look).
///   - Allows in-game shops/closets whenever either `swapped_core_held >= 1` (swapped character's
///     own core head/upper/lower body is intact, even if all stock garments & colorways changed!)
///     OR at least 50% of the swapped character's stock pieces remain (`held * 2 >= worn_total`),
///     which keeps cold bodiless save-loads (`swapped_core_held == 0`, `15/35 = 42.9%`) blocked.
///   - On `Wardrobe::Auto`, also rejects unhealed outfits containing the native lead's body parts.
fn should_allow_composed_outfit_ex(
    mode: Wardrobe,
    custom_dressed: bool,
    bodiless_guard: bool,
    pieces_available: bool,
    has_native_body: bool,
    held: usize,
    worn_total: usize,
    swapped_core_held: usize,
) -> bool {
    if custom_dressed {
        // Worker-thread `BUILD_PED` has no RAGE9 TLS to decode pieces: when this lead is actively
        // custom-dressed by M0 Menu, fail OPEN so `BUILD_PED` does not snap back to `self.look`!
        if !pieces_available {
            return true;
        }
        if worn_total == 0 && swapped_core_held == 0 {
            return false;
        }
        return !has_native_body && (swapped_core_held >= 1 || (worn_total > 0 && held >= 1));
    }
    if !pieces_available {
        return !bodiless_guard && mode != Wardrobe::Off;
    }
    if mode == Wardrobe::Off {
        return false;
    }
    let has_body = swapped_core_held >= 1 || (worn_total > 0 && held * 2 >= worn_total);
    let bodiless = !has_native_body && !has_body;
    if !has_body && !has_native_body {
        return false;
    }
    match mode {
        Wardrobe::On => !bodiless,
        Wardrobe::Auto => !has_native_body && !bodiless,
        Wardrobe::Off => false,
    }
}

fn has_native_lead_body(lead_idx: usize, pieces: &[(u32, u32)]) -> bool {
    let own_body = own_body_hashes_for_lead(lead_idx);
    pieces.iter().any(|&(item, _)| own_body.contains(&item))
}

#[inline]
fn is_strict_native_lead_core(lead_idx: usize, item: u32) -> bool {
    if lead_idx == 0 {
        // Lucia's exact core upper/lower body meshes (`0x0156_dbab` is shared `metaped_body_nipples_f_base`!).
        matches!(item, 0x6675_a3a8 | 0x07d2_7af3 | 0x06be_d6f8)
    } else {
        JASON_BODY.contains(&item)
    }
}

fn looks_like_same_core_body(a: &[(u32, (u32, u32))], b: &[(u32, (u32, u32))]) -> bool {
    if a.is_empty() || b.is_empty() {
        return false;
    }
    let matches = a
        .iter()
        .filter(|&&(_, (ih, _))| b.iter().any(|&(_, (bh, _))| bh == ih))
        .count();
    matches * 4 >= a.len() * 3
}

fn has_native_lead_head_in_core(lead_idx: usize, core: &[(u32, (u32, u32))]) -> bool {
    core.iter().any(|&(cat, (item, _))| {
        cat == CORE_BODYHEAD_CAT
            && ((lead_idx == 0 && item == LUCIA_BODY[0])
                || (lead_idx != 0 && JASON_BODY.contains(&item)))
    })
}

fn count_swapped_core_item_matches(
    swapped_core: &[(u32, (u32, u32))],
    pieces: &[(u32, u32)],
) -> usize {
    swapped_core
        .iter()
        .filter(|&&(_, (core_item, _))| pieces.iter().any(|&(item, _)| item == core_item))
        .count()
}

fn has_missing_core_cat(
    core: &[(u32, (u32, u32))],
    pieces: &[(u32, u32)],
    decoded: &[(Option<u32>, u32)],
    cat: u32,
) -> bool {
    let Some(&(_, (core_item, _))) = core.iter().find(|&&(c, _)| c == cat) else {
        return false;
    };
    let has_exact = pieces.iter().any(|&(ih, _)| ih == core_item);
    let has_cat = decoded.iter().any(|&(c, _)| c == Some(cat));
    !has_exact && !has_cat
}

/// Returns `(needs_heal, had_native_core)` for a composed outfit on a swapped lead:
/// detects BOTH native lead core-body leaks AND bodiless store `BUY & WEAR` outfits that
/// drop the swapped character's head/torso/legs without inserting `LUCIA_BODY`.
fn needs_swapped_body_heal(
    lead_idx: usize,
    swapped_core: &[(u32, (u32, u32))],
    pieces: &[(u32, u32)],
    decoded: &[(Option<u32>, u32)],
) -> (bool, bool) {
    if swapped_core.is_empty() || pieces.is_empty() {
        return (false, false);
    }
    if decoded.iter().any(|&(c, _)| {
        matches!(
            c,
            Some(COSTUME_FULL_CAT) | Some(crate::wardrobe::CAT_COSTUME)
        )
    }) {
        return (false, false);
    }
    let had_native_core = pieces.iter().any(|&(ih, _)| {
        is_strict_native_lead_core(lead_idx, ih)
            && !swapped_core.iter().any(|&(_, (ch, _))| ch == ih)
    });
    let swapped_head = swapped_core
        .iter()
        .find(|&&(c, _)| c == CORE_BODYHEAD_CAT)
        .map(|&(_, (ih, _))| ih);
    let missing_swapped_head =
        swapped_head.is_some_and(|h| !pieces.iter().any(|&(ih, _)| ih == h));
    let missing_swapped_upper =
        has_missing_core_cat(swapped_core, pieces, decoded, CORE_BODYUPPERS_CAT);
    let missing_swapped_lower =
        has_missing_core_cat(swapped_core, pieces, decoded, CORE_BODYLOWERS_CAT);
    let core_held = count_swapped_core_item_matches(swapped_core, pieces);
    let missing_swapped_body = swapped_core.len() >= 3 && core_held * 2 < swapped_core.len();
    (
        had_native_core
            || missing_swapped_head
            || missing_swapped_upper
            || missing_swapped_lower
            || missing_swapped_body,
        had_native_core,
    )
}

/// Detects bodiless store/closet outfits on unswapped Lucia/Jason where fewer than half of the
/// real live anatomical pieces (`own_live_core`, captured when intact with `>= 4` composer-native
/// entries) survived composition (e.g. Ferruccio Tucci Finery floating dress + stilettos + teeth + eyes),
/// or where any core head/upper/lower anatomical category disappeared entirely.
fn needs_own_live_body_heal(
    own_live_core: &[(u32, (u32, u32))],
    pieces: &[(u32, u32)],
    decoded: &[(Option<u32>, u32)],
) -> bool {
    if own_live_core.len() < 4 || pieces.is_empty() {
        return false;
    }
    if decoded.iter().any(|&(c, _)| {
        matches!(
            c,
            Some(COSTUME_FULL_CAT) | Some(crate::wardrobe::CAT_COSTUME)
        )
    }) {
        return false;
    }
    if has_missing_core_cat(own_live_core, pieces, decoded, CORE_BODYHEAD_CAT)
        || has_missing_core_cat(own_live_core, pieces, decoded, CORE_BODYUPPERS_CAT)
        || has_missing_core_cat(own_live_core, pieces, decoded, CORE_BODYLOWERS_CAT)
    {
        return true;
    }
    let core_held = count_swapped_core_item_matches(own_live_core, pieces);
    core_held * 2 < own_live_core.len()
}

/// Verified GTA VI 1.0.2.1 wearable clothing, hair, grooming, tattoo, and accessory category hashes
/// (from Modmee `people_slots.inc` `PLACES[55]` + `wardrobe.rs` + `protag_swap.rs` headgear cats).
/// Foreign non-wearable NPC anatomy / skin / shape / body-cut slots (`0x2b7f9bc8`, `0x6dd0c267`,
/// `0x767601ee`, `0xe740422f`, `0xe52a2d00`, `0x1e047664`, etc.) are intentionally excluded!
fn is_wearable_or_grooming_cat(cat: u32) -> bool {
    matches!(
        cat,
        // Clothing (Modmee PLACES[55] + wardrobe.rs)
        0x0242_a48f // Makeup
            | 0x0f32_7cc6 // Piercings & Earrings
            | 0x119f_1244 // Helmets
            | 0x129c_4311 // Facial Hair / Stubble
            | 0x192e_2c0b // Watches
            | 0x1a19_ee85 // Mustache
            | 0x1b2a_e76c // Piercings & Earrings
            | 0x1b3e_549c // Shirts
            | 0x1d4c_528a // Pants
            | 0x1fa3_2872 // Bodysuits & Swimsuits
            | 0x284f_1925 // Necklaces & Chains
            | 0x3459_6ce1 // T-Shirts & Tops
            | 0x3f50_f104 // Tank Tops / T-Shirts & Tops
            | 0x435c_1aa9 // Facial Hair & Brow Color
            | 0x44d2_709f // Facial Hair / Beard
            | 0x485e_e834 // Vests
            | 0x4e34_7dc1 // Shorts
            | 0x5438_003c // Hairstyles
            | 0x596d_bab8 // Outfits & Uniforms / Costumes
            | 0x637b_c818 // Makeup
            | 0x690f_fee0 // Sweatshirts
            | 0x70d4_be6a // Hoodies
            | 0x7505_ef42 // Masks
            | 0x768b_c00a // Bikini Bottoms & Leggings / Underwear Bottom
            | 0x7751_84b7 // Chest Hair
            | 0x777e_c6ef // Boots / Shoes
            | 0x7939_aa29 // Rings
            | 0x7a4c_dfc3 // Glasses
            | 0x7b42_0f92 // Socks
            | 0x7fe8_4e9e // Watches
            | 0x7fea_21f5 // Tattoos
            | 0x83bc_550a // Hair Color
            | 0x864b_03ae // Hairstyles
            | 0x9173_11a8 // Shorts
            | 0x96b7_9275 // T-Shirts & Tops
            | 0x9925_c067 // Hats & Caps
            | 0x9ee0_c21a // Duffel Bag
            | 0xa0d2_7180 // Backpack
            | 0xa0e3_ab7f // Skirts
            | 0xa997_270c // Bras & Bikini Tops
            | 0xaa76_2282 // Glasses
            | 0xac64_1c9a // Vests & Gilets
            | 0xac82_ad6b // Dresses & Jumpsuits
            | 0xb1b1_9590 // Grills
            | 0xb717_4333 // T-Shirts & Tops
            | 0xb7f3_eca1 // Nails
            | 0xb82d_0dba // Jackets & Coats
            | 0xb8f8_d0ae // Hats & Caps
            | 0xbcc9_a791 // Headphones & Earbuds
            | 0xbf71_8b3a // Masks
            | 0xc946_9a2b // Nails
            | 0xcc22_98f7 // Piercings & Earrings
            | 0xd45c_c3ce // Makeup
            | 0xd49a_5421 // Glasses / Shades
            | 0xd7c6_badd // Shoes
            | 0xe067_789f // Dresses & Jumpsuits
            | 0xe42f_a6f7 // Bracelets
            | 0xeabe_0032 // Gloves
            | 0xef5a_87f3 // Full Costume
            | 0xf693_cf81 // Facial Hair
            | 0xf8bb_65be // Body Armor
            | 0x05e4_7ca6 // Full Head Mask
    )
}

/// Returns `true` when an incoming store/wardrobe item from `base_pieces` is safe to keep on top
/// of a healed intact character core: drops `SRC_NOISE_LAYER` (`0xbdee_046e`) and unclassified
/// non-wearable NPC anatomy/appearance/body-cut pieces that would clip or hide arms/torso.
fn should_keep_store_base_piece(item: u32, cat_opt: Option<u32>) -> bool {
    if item == SRC_NOISE_LAYER {
        return false;
    }
    if cat_opt.is_some_and(is_wearable_or_grooming_cat) {
        return true;
    }
    crate::names::lookup_wardrobe_item(item).is_some()
}

/// Prepends all kept anatomical base pieces from `own_live_core` (returning `(merged, core_added_len)`)
/// while preserving 100% of verified equipped store garments, normalizing `0` variation hashes to
/// `METAPED_DEFAULT_VAR` (`0x44e2_1c90`), and dropping `SRC_NOISE_LAYER` (`0xbdee_046e`) and
/// foreign non-wearable NPC appearance/body-cut layers.
fn build_healed_own_live_body_pieces_with_core_len(
    own_live_core: &[(u32, (u32, u32))],
    base_pieces: &[(u32, u32)],
    base_decoded: &[(Option<u32>, u32)],
) -> (Vec<(u32, u32)>, usize) {
    let has_full_head_mask = base_decoded.iter().any(|&(c, _)| {
        matches!(
            c,
            Some(crate::wardrobe::CAT_MASKS | 0x05e4_7ca6 | 0x119f_1244 | 0xb8f8_d0ae)
        )
    });
    let has_hair = base_decoded
        .iter()
        .any(|&(c, _)| c == Some(crate::wardrobe::CAT_HAIR));
    let mut merged = Vec::with_capacity(own_live_core.len() + base_pieces.len());
    for &(core_cat, pair) in own_live_core {
        if core_cat == crate::wardrobe::CAT_HAIR && (has_hair || has_full_head_mask) {
            continue;
        }
        if pair.0 == SRC_NOISE_LAYER || merged.iter().any(|&(eh, _)| eh == pair.0) {
            continue;
        }
        let base_var = base_pieces
            .iter()
            .find(|&&(item, _)| item == pair.0)
            .map(|&(_, v)| v)
            .unwrap_or(0);
        let var = if base_var != 0 {
            base_var
        } else if pair.1 != 0 {
            pair.1
        } else {
            METAPED_DEFAULT_VAR
        };
        merged.push((pair.0, var));
    }
    let core_added_len = merged.len();
    for (idx, &(item, raw_var)) in base_pieces.iter().enumerate() {
        if item == SRC_NOISE_LAYER || merged.iter().any(|&(eh, _)| eh == item) {
            continue;
        }
        let cat_opt = base_decoded.get(idx).and_then(|d| d.0);
        if !should_keep_store_base_piece(item, cat_opt) {
            continue;
        }
        let var = if raw_var != 0 {
            raw_var
        } else {
            METAPED_DEFAULT_VAR
        };
        merged.push((item, var));
    }
    (merged, core_added_len)
}

/// Prepends every anatomical base piece from `own_live_core` while preserving 100% of
/// the equipped store garments, dresses, shoes, jewelry, and accessories.
fn build_healed_own_live_body_pieces(
    own_live_core: &[(u32, (u32, u32))],
    base_pieces: &[(u32, u32)],
    base_decoded: &[(Option<u32>, u32)],
) -> Vec<(u32, u32)> {
    build_healed_own_live_body_pieces_with_core_len(own_live_core, base_pieces, base_decoded).0
}

fn pieces_fingerprint(pieces: &[(u32, u32)]) -> u32 {
    let mut h: u32 = 0x811c_9dc5;
    for &(item, var) in pieces {
        for b in item.to_le_bytes().into_iter().chain(var.to_le_bytes()) {
            h ^= u32::from(b);
            h = h.wrapping_mul(0x0100_0193);
        }
    }
    h.max(1)
}

/// Replaces fallback/unvalidated `var_hash` entries in `core` with exact RAGE9-native variation
/// hashes from the character's stock `look_pieces()` whenever the item hash matches.
fn apply_stock_var_hashes(core: &mut [(u32, (u32, u32))], stock_pieces: &[(u32, u32)]) {
    for (_, (item, var)) in core.iter_mut() {
        if let Some(&(_, sv)) = stock_pieces.iter().find(|&&(ih, _)| ih == *item) {
            *var = sv;
        }
    }
}

/// Extracts composer-native core body pairs from stock `look_pieces()`, filtering out removable
/// store clothes and dropping raw `mp_data` internal drawable sub-assets that RAGE9's composer
/// `(c.add)` rejects. Falls back to `live_core` with stock `var_hash` sync when `stock_pieces` is empty.
fn extract_composer_native_core(
    stock_pieces: &[(u32, u32)],
    live_core: &[(u32, (u32, u32))],
    live_all: &[(u32, u32)],
) -> Vec<(u32, (u32, u32))> {
    if !stock_pieces.is_empty() {
        let live_clothes: Vec<u32> = live_all
            .iter()
            .filter(|&&(ih, _)| !live_core.iter().any(|&(_, (ch, _))| ch == ih))
            .map(|&(ih, _)| ih)
            .collect();
        let mut from_stock: Vec<(u32, (u32, u32))> = Vec::with_capacity(stock_pieces.len());
        for &(ih, vh) in stock_pieces {
            if from_stock.iter().any(|&(_, (eh, _))| eh == ih) {
                continue;
            }
            if let Some(&(cat, _)) = live_core.iter().find(|&&(_, (ch, _))| ch == ih) {
                from_stock.push((cat, (ih, vh)));
                continue;
            }
            if live_clothes.contains(&ih) {
                continue;
            }
            let wi_opt = crate::names::lookup_wardrobe_item(ih);
            if wi_opt.as_ref().is_some_and(|wi| !wi.grooming) {
                continue;
            }
            let cat = wi_opt.map(|wi| wi.cat_hash).unwrap_or(0);
            from_stock.push((cat, (ih, vh)));
        }
        if from_stock.len() >= 4 {
            return from_stock;
        }
    }
    let mut out = live_core.to_vec();
    apply_stock_var_hashes(&mut out, stock_pieces);
    out
}

/// Verified GTA VI 1.0.2.1 base MetaPed variation hash (`WD_BASE` in Modmee `wear.inc:91`).
const METAPED_DEFAULT_VAR: u32 = 0x44e2_1c90;
/// Corrupted noise layer item hash documented in Modmee `plugin.cpp:197` (`SRC_NOISE_LAYER`).
const SRC_NOISE_LAYER: u32 = 0xbdee_046e;

/// Anti-nude safety guard: when non-core clothing items were requested after `merged[..check_core]`,
/// guarantees at least one non-core clothing item actually survived inside `entry_pairs`.
fn composer_preserved_clothes(
    entry_pairs: &[(u32, u32)],
    merged: &[(u32, u32)],
    check_core: usize,
) -> bool {
    if check_core >= merged.len() {
        return true;
    }
    let core_slice = &merged[..check_core];
    let non_core: Vec<u32> = merged[check_core..]
        .iter()
        .map(|&(ih, _)| ih)
        .filter(|ih| !core_slice.iter().any(|&(cih, _)| cih == *ih))
        .collect();
    if non_core.is_empty() {
        return true;
    }
    non_core
        .iter()
        .any(|ih| entry_pairs.iter().any(|&(eh, _)| eh == *ih))
}

/// Hard safety gate before calling `(c.make)` and `dress_player()`: verifies that RAGE9's composer
/// actually accepted enough items (and enough prepended core body items when healing) so the
/// 0-piece handle `0xa9b35519:0xb138004a` can NEVER turn a protagonist invisible.
fn composer_accept_result_valid(
    entry_count: usize,
    requested: usize,
    prepend_core_count: usize,
    core_in_entry: usize,
) -> bool {
    if requested == 0 || entry_count < 3.min(requested) {
        return false;
    }
    if prepend_core_count > 0 {
        core_in_entry >= 3.min(prepend_core_count) && entry_count >= 6.min(requested)
    } else {
        entry_count * 2 >= requested
    }
}

/// Hard safety gate before calling `(c.make)` and `dress_player()`: rejects empty or mostly
/// rejected composed outfit states so RAGE9's 0-piece handle `0xa9b35519:0xb138004a` can NEVER
/// turn a protagonist invisible.
#[cfg_attr(not(test), allow(dead_code))]
fn composer_accept_count_valid(accepted: usize, requested: usize) -> bool {
    composer_accept_result_valid(accepted, requested, 0, 0)
}

/// Maximum live composer states retained in `Lead::healed_states` so back-to-back wardrobe
/// preview items never release the outfit handle currently worn by the showcase ped.
const MAX_HEALED_STATES: usize = 8;

/// Removes and returns the oldest composer state handle when `states` has reached `max_states`.
fn evict_oldest_state_if_full(states: &mut Vec<u32>, max_states: usize) -> Option<u32> {
    if max_states == 0 || states.is_empty() || states.len() < max_states {
        return None;
    }
    Some(states.remove(0))
}

/// Returns `true` when an async healed outfit is already streaming for the exact same live
/// bodiless piece fingerprint, so the tick does not spam duplicate composer requests.
fn should_skip_pending_recompose(pending_fp: Option<u32>, current_fp: u32) -> bool {
    current_fp != 0 && pending_fp == Some(current_fp)
}

/// Builds a healed composed piece list (returning `(merged, core_added_len)`) when in-game
/// clothing stores or outfits accidentally inject native lead body items (`LUCIA_BODY` on P0 /
/// `JASON_BODY` on P1) or drop core body meshes on a swapped character:
/// - prepends all kept swapped character core body pieces (normalizing `0` variation hashes to
///   `METAPED_DEFAULT_VAR` and inheriting non-zero `base_var` when the item is already present),
/// - strips `SRC_NOISE_LAYER` (`0xbdee_046e`), native lead body hashes, and foreign core-body slots,
/// - avoids false collisions on `core_cat == 0`,
/// - returns exact `core_added_len` so `composer_accept_result_valid` and
///   `composer_preserved_clothes` measure the real prepended core slice.
fn build_healed_swapped_custom_pieces_with_core_len(
    lead_idx: usize,
    swapped_core: &[(u32, (u32, u32))],
    base_pieces: &[(u32, u32)],
    base_decoded: &[(Option<u32>, u32)],
    incoming_had_native_body: bool,
) -> (Vec<(u32, u32)>, usize) {
    let own_body = own_body_hashes_for_lead(lead_idx);
    let has_full_head_mask = base_decoded.iter().any(|&(c, _)| {
        matches!(
            c,
            Some(crate::wardrobe::CAT_MASKS | 0x05e4_7ca6 | 0x119f_1244 | 0xb8f8_d0ae)
        )
    });
    let mut merged = Vec::with_capacity(swapped_core.len() + base_pieces.len());
    for &(core_cat, pair) in swapped_core {
        if pair.0 == SRC_NOISE_LAYER || merged.iter().any(|&(eh, _)| eh == pair.0) {
            continue;
        }
        if core_cat == crate::wardrobe::CAT_HAIR {
            if has_full_head_mask {
                continue;
            }
            let has_other_swapped_hair = !incoming_had_native_body
                && base_pieces
                    .iter()
                    .zip(base_decoded.iter())
                    .any(|(&(item, _), &(c, _))| {
                        item != pair.0
                            && c == Some(crate::wardrobe::CAT_HAIR)
                            && !own_body.contains(&item)
                    });
            if has_other_swapped_hair {
                continue;
            }
        } else if core_cat != 0
            && is_wearable_or_grooming_cat(core_cat)
            && base_pieces
                .iter()
                .zip(base_decoded.iter())
                .any(|(&(item, _), &(c, _))| {
                    item != pair.0 && c == Some(core_cat) && !own_body.contains(&item)
                })
        {
            continue;
        }
        let base_var = base_pieces
            .iter()
            .find(|&&(item, _)| item == pair.0)
            .map(|&(_, v)| v)
            .unwrap_or(0);
        let var = if base_var != 0 {
            base_var
        } else if pair.1 != 0 {
            pair.1
        } else {
            METAPED_DEFAULT_VAR
        };
        merged.push((pair.0, var));
    }
    let core_added_len = merged.len();
    let core_has_hair = swapped_core
        .iter()
        .any(|&(c, _)| c == crate::wardrobe::CAT_HAIR);
    for (idx, &(item, raw_var)) in base_pieces.iter().enumerate() {
        if item == SRC_NOISE_LAYER || merged.iter().any(|&(eh, _)| eh == item) {
            continue;
        }
        if own_body.contains(&item) && !swapped_core.iter().any(|&(_, pair)| pair.0 == item) {
            continue;
        }
        let cat_opt = base_decoded.get(idx).and_then(|d| d.0);
        if incoming_had_native_body
            && core_has_hair
            && cat_opt == Some(crate::wardrobe::CAT_HAIR)
            && !swapped_core.iter().any(|&(_, pair)| pair.0 == item)
        {
            continue;
        }
        if cat_opt.is_some_and(is_core_body_cat)
            && !swapped_core.is_empty()
            && !swapped_core.iter().any(|&(_, pair)| pair.0 == item)
        {
            continue;
        }
        if !should_keep_store_base_piece(item, cat_opt) {
            continue;
        }
        let var = if raw_var != 0 {
            raw_var
        } else {
            METAPED_DEFAULT_VAR
        };
        merged.push((item, var));
    }
    (merged, core_added_len)
}

/// Builds a healed composed piece list when in-game clothing stores or outfits accidentally inject
/// native lead body items (`LUCIA_BODY` on P0 / `JASON_BODY` on P1) onto a swapped character.
#[cfg_attr(not(test), allow(dead_code))]
fn build_healed_swapped_custom_pieces_for_lead(
    lead_idx: usize,
    swapped_core: &[(u32, (u32, u32))],
    base_pieces: &[(u32, u32)],
    base_decoded: &[(Option<u32>, u32)],
    incoming_had_native_body: bool,
) -> Vec<(u32, u32)> {
    build_healed_swapped_custom_pieces_with_core_len(
        lead_idx,
        swapped_core,
        base_pieces,
        base_decoded,
        incoming_had_native_body,
    )
    .0
}

#[cfg(test)]
fn build_healed_swapped_custom_pieces(
    swapped_core: &[(u32, (u32, u32))],
    base_pieces: &[(u32, u32)],
    base_decoded: &[(Option<u32>, u32)],
) -> Vec<(u32, u32)> {
    build_healed_swapped_custom_pieces_for_lead(0, swapped_core, base_pieces, base_decoded, true)
}

#[cfg(test)]
fn should_allow_composed_outfit(
    mode: Wardrobe,
    pieces_available: bool,
    is_lucias_body: bool,
    held: usize,
    worn_total: usize,
) -> bool {
    should_allow_composed_outfit_ex(
        mode,
        false,
        true,
        pieces_available,
        is_lucias_body,
        held,
        worn_total,
        0,
    )
}

/// Pure decision for whether a cold save-load composed (`kind == 3`) outfit on an unswapped
/// protagonist should be auto-repaired to the protagonist's clean native `own_look` (head + face +
/// skin + clean outfit).
///
/// Returns `(replace_now, queue_main_thread_check)`:
/// - On a worker thread (`!pieces_available`):
///   - If `was_swapped`: fail-closed immediately (`replace_now = true`) AND queue main-thread check.
///   - If `!was_swapped` on Lucia (`lead_idx == 0`): do NOT block healthy saves on the worker thread,
///     but DO queue `PENDING_REVERT_CHECK[0]` so the very next main-thread tick inspects the composed
///     pieces and heals faceless Lucia saves even after a reset or mod reinstall!
/// - On the main thread (`pieces_available`):
///   - On Lucia (`lead_idx == 0`): if `pieces_nonempty && !lucia_has_own_body` (ZERO of Lucia's 28
///     `LUCIA_BODY` head/face/skin pieces are present), ALWAYS repair immediately (`replace_now = true`,
///     `queue_main_thread_check = true`) regardless of `was_swapped`!
///   - On Jason (`lead_idx == 1`): if `was_swapped && jason_bodiless`, repair immediately.
fn should_auto_repair_cold_save_outfit(
    lead_idx: usize,
    was_swapped: bool,
    pieces_available: bool,
    pieces_nonempty: bool,
    lucia_has_own_body: bool,
    jason_bodiless: bool,
) -> (bool, bool) {
    if !pieces_available {
        // Worker-thread `BUILD_PED` has no RAGE9 TLS to decode pieces: always queue a
        // main-thread check for both Lucia and Jason, and immediately block un-reverted swaps.
        return (was_swapped, true);
    }
    if lead_idx == 0 {
        if pieces_nonempty && !lucia_has_own_body {
            return (true, true);
        }
        return (false, false);
    }
    if pieces_nonempty && jason_bodiless {
        return (true, true);
    }
    (false, false)
}

const CORE_BODYHEAD_CAT: u32 = 0x3b65_9f70;
const CORE_BODYUPPERS_CAT: u32 = 0x378a_d10c;
const CORE_BODYLOWERS_CAT: u32 = 0x610a_7b17;
const COSTUME_FULL_CAT: u32 = 0xef5a_87f3;

#[rustfmt::skip]
const LUCIA_BODY: [u32; 28] = [
    0x0156_dbab, 0x06be_d6f8, 0x07d2_7af3, 0x144e_6ee3, 0x1c2a_333b, 0x1da9_07af, 0x202c_c73f, 0x343c_3d48,
    0x4086_335a, 0x492e_ee75, 0x4940_0ca6, 0x5ba5_864b, 0x5ca5_6403, 0x5f68_91a8, 0x6675_a3a8, 0x998d_7603,
    0x9b09_8d4e, 0xa4ee_28a8, 0xabc6_37da, 0xb669_3d58, 0xc4a5_0ff5, 0xc692_bc3f, 0xcd0b_9b15, 0xdc18_0dce,
    0xdd50_0b66, 0xdde9_3772, 0xf058_5a87, 0xf4bb_0664,
];
const JASON_BODY: [u32; 5] = [
    0x2dfa_d671,
    0xb9ba_b173,
    0xe13a_2b84,
    0x6d06_9bf3,
    0x2578_9079,
];
const KNOWN_FURVERTS_ITEMS: [u32; 11] = [
    0xf8d3_6144,
    0xfb1e_bace,
    0x6df7_e091,
    0xc698_79c5,
    0xf253_ef95,
    0x73a6_2cb1,
    0xb6f2_da7a,
    0x4b7b_1777,
    0xb993_6c3b,
    0x37d1_4207,
    0x7c92_e429,
];

#[inline]
fn own_body_hashes_for_lead(lead_idx: usize) -> &'static [u32] {
    if lead_idx == 0 {
        &LUCIA_BODY
    } else {
        &JASON_BODY
    }
}

#[inline]
fn other_body_hashes_for_lead(lead_idx: usize) -> &'static [u32] {
    if lead_idx == 0 {
        &JASON_BODY
    } else {
        &LUCIA_BODY
    }
}

#[inline]
fn is_core_body_cat(cat: u32) -> bool {
    matches!(
        cat,
        CORE_BODYHEAD_CAT | CORE_BODYUPPERS_CAT | CORE_BODYLOWERS_CAT
    )
}

#[inline]
fn is_own_core_body_item(lead_idx: usize, own_core: &[(u32, (u32, u32))], item: u32) -> bool {
    own_core.iter().any(|&(_, pair)| pair.0 == item)
        || own_body_hashes_for_lead(lead_idx).contains(&item)
}

/// Checks which core body/hair categories are missing from `incoming`.
///
/// When `strict_own_body` is `true` (used after an un-reverted protagonist swap or when healing
/// swapped-character contamination), core body categories only count as present if their item hash
/// belongs to `own_core` or `own_body_hashes_for_lead`.
/// When `strict_own_body` is `false` (normal unswapped Lucia/Jason gameplay), ANY native core
/// variant matching `CORE_BODYHEAD_CAT` / `CORE_BODYUPPERS_CAT` / `CORE_BODYLOWERS_CAT` that does
/// not belong to the opposite protagonist counts as present — preventing false-positive stripping
/// of valid vanilla GTA VI outfits whose body hashes differ from Story Outfit #1 (`0x2fc0cbac` /
/// `0x303d6779`).
fn collect_missing_core_pieces_by_cat_ex(
    lead_idx: usize,
    strict_own_body: bool,
    own_core: &[(u32, (u32, u32))],
    incoming: &[(Option<u32>, u32)],
) -> Vec<(u32, u32)> {
    if own_core.is_empty() || incoming.is_empty() {
        return Vec::new();
    }
    if incoming.iter().any(|(c, _)| *c == Some(COSTUME_FULL_CAT)) {
        return Vec::new();
    }
    let has_full_head_cover = incoming.iter().any(|(c, _)| {
        matches!(
            *c,
            Some(crate::wardrobe::CAT_MASKS | 0x05e4_7ca6 | 0x119f_1244 | 0xb8f8_d0ae)
        )
    });
    let incoming_has_bodyhead = incoming.iter().any(|&(c, _)| c == Some(CORE_BODYHEAD_CAT));
    let own_body = own_body_hashes_for_lead(lead_idx);
    let other_body = other_body_hashes_for_lead(lead_idx);
    let has_native_bodyhead = incoming
        .iter()
        .any(|&(c, item)| c == Some(CORE_BODYHEAD_CAT) && !other_body.contains(&item));
    if !strict_own_body
        && !incoming.iter().any(|(c, _)| c.is_some())
        && incoming.iter().any(|&(_, item)| own_body.contains(&item))
        && !incoming.iter().any(|&(_, item)| other_body.contains(&item))
    {
        return Vec::new();
    }
    let mut missing = Vec::new();
    for &(core_cat, pair) in own_core {
        if core_cat == crate::wardrobe::CAT_HAIR {
            if has_full_head_cover || (!strict_own_body && incoming_has_bodyhead) {
                continue;
            }
            // Keep any hairstyle already present (`CAT_HAIR`) so custom hairstyles are preserved
            // while restoring native hair whenever a clothes swap leaves Lucia/Jason bald.
            let has_hair = incoming
                .iter()
                .any(|&(c, item)| c == Some(crate::wardrobe::CAT_HAIR) || item == pair.0);
            if !has_hair && !missing.contains(&pair) {
                missing.push(pair);
            }
            continue;
        }
        if !strict_own_body && !is_core_body_cat(core_cat) {
            continue;
        }
        if !strict_own_body
            && has_native_bodyhead
            && incoming.len() >= 2
            && matches!(core_cat, CORE_BODYUPPERS_CAT | CORE_BODYLOWERS_CAT)
        {
            continue;
        }
        let present = if is_core_body_cat(core_cat) {
            incoming.iter().any(|&(c, item)| {
                item == pair.0
                    || (c == Some(core_cat)
                        && !other_body.contains(&item)
                        && (!strict_own_body || own_body.contains(&item)))
            })
        } else {
            incoming.iter().any(|&(c, item)| {
                item == pair.0
                    || (core_cat != pair.0 && c == Some(core_cat) && own_body.contains(&item))
            })
        };
        if !present && !missing.contains(&pair) {
            missing.push(pair);
        }
    }
    missing
}

#[cfg(test)]
fn collect_missing_core_pieces_by_cat(
    lead_idx: usize,
    own_core: &[(u32, (u32, u32))],
    incoming: &[(Option<u32>, u32)],
) -> Vec<(u32, u32)> {
    collect_missing_core_pieces_by_cat_ex(lead_idx, true, own_core, incoming)
}

/// Returns `true` when `incoming` contains foreign core body pieces (`bodyhead`/`bodyuppers`/`bodylowers`).
/// When `strict_own_body` is `false` (normal unswapped gameplay), only flags explicit opposite-lead
/// body hashes so native GTA VI outfits using alternate Jason/Lucia body hashes are never stripped.
fn has_foreign_core_body_pieces_ex(
    lead_idx: usize,
    strict_own_body: bool,
    own_core: &[(u32, (u32, u32))],
    incoming: &[(Option<u32>, u32)],
) -> bool {
    if own_core.is_empty() || incoming.is_empty() {
        return false;
    }
    if incoming.iter().any(|(c, _)| *c == Some(COSTUME_FULL_CAT)) {
        return false;
    }
    let other_body = other_body_hashes_for_lead(lead_idx);
    incoming.iter().any(|&(c, item)| {
        c.is_some_and(is_core_body_cat)
            && (other_body.contains(&item)
                || (strict_own_body && !is_own_core_body_item(lead_idx, own_core, item)))
    })
}

#[cfg(test)]
fn has_foreign_core_body_pieces(
    lead_idx: usize,
    own_core: &[(u32, (u32, u32))],
    incoming: &[(Option<u32>, u32)],
) -> bool {
    has_foreign_core_body_pieces_ex(lead_idx, true, own_core, incoming)
}

/// Returns `true` when an unswapped protagonist repair MUST perform a full `StreamReq24` revert to
/// `own_look` instead of splicing `own_core` via `compose_patched_look`:
/// - When `own_look` has not been streamed resident yet (`!own_resident`) — splicing unstreamed
///   `own_core` leaves head/arms/torso invisible!
/// - When `stripped_fursuit` left a bare carcass (no core head/torso AND no clothes, or empty).
/// - When `>= 2` core body slots are missing (e.g., eyes + teeth carcass from Kids Edition save).
fn should_prefer_clean_own_look_revert(
    stripped_fursuit: bool,
    decoded: &[(Option<u32>, u32)],
    missing_core_len: usize,
    own_resident: bool,
) -> bool {
    if decoded.is_empty() {
        return true;
    }
    if !own_resident && (stripped_fursuit || missing_core_len > 0) {
        return true;
    }
    if missing_core_len >= 2 {
        return true;
    }
    if stripped_fursuit {
        let has_garment = decoded.iter().any(|&(c, _)| {
            matches!(
                c,
                Some(
                    crate::wardrobe::CAT_SHIRTS
                        | crate::wardrobe::CAT_TSHIRTS
                        | crate::wardrobe::CAT_TANKTOPS
                        | crate::wardrobe::CAT_SWEATSHIRTS
                        | crate::wardrobe::CAT_JACKETS
                        | crate::wardrobe::CAT_HOODIES
                        | crate::wardrobe::CAT_VESTS
                        | crate::wardrobe::CAT_DRESS
                        | crate::wardrobe::CAT_PANTS
                        | crate::wardrobe::CAT_SHORTS
                        | crate::wardrobe::CAT_SKIRTS
                        | crate::wardrobe::CAT_UNDERWEAR_BRA
                        | crate::wardrobe::CAT_UNDERWEAR_BOTTOM
                )
            )
        });
        let has_bodyhead = decoded.iter().any(|&(c, _)| c == Some(CORE_BODYHEAD_CAT));
        if !has_bodyhead && !has_garment {
            return true;
        }
    }
    false
}

/// Builds a merged piece list for `compose_patched_look`:
/// prepends missing `prepend_core`, filters out any foreign NPC core body items from `base_pieces`,
/// keeps all healthy body/clothing/accessory pieces, and appends stripped `append_headgear`.
fn build_healed_look_pieces(
    lead_idx: usize,
    own_core: &[(u32, (u32, u32))],
    base_pieces: &[(u32, u32)],
    base_decoded: &[(Option<u32>, u32)],
    prepend_core: &[(u32, u32)],
    append_headgear: &[(u32, u32)],
) -> Vec<(u32, u32)> {
    let mut merged =
        Vec::with_capacity(prepend_core.len() + base_pieces.len() + append_headgear.len());
    for &p in prepend_core {
        if !merged.contains(&p) {
            merged.push(p);
        }
    }
    for (idx, &p) in base_pieces.iter().enumerate() {
        let cat_opt = base_decoded.get(idx).and_then(|d| d.0);
        if !own_core.is_empty()
            && cat_opt.is_some_and(is_core_body_cat)
            && !is_own_core_body_item(lead_idx, own_core, p.0)
        {
            continue;
        }
        if !merged.contains(&p) {
            merged.push(p);
        }
    }
    for &p in append_headgear {
        if !merged.contains(&p) {
            merged.push(p);
        }
    }
    merged
}

#[inline]
fn is_residual_fursuit_piece(cat_opt: Option<u32>, item_hash: u32) -> bool {
    KNOWN_FURVERTS_ITEMS.contains(&item_hash)
        || matches!(
            cat_opt,
            Some(crate::wardrobe::CAT_COSTUME | COSTUME_FULL_CAT)
        )
}

/// Filters leftover Kids Edition / Furverts fursuit items (such as `Apex Lioness Fursuit Head`
/// `0xf253_ef95` or `costumeanimal_mr1_004`) out of a cold-loaded savegame outfit on an unswapped
/// protagonist so `auto-heal` never grafts Lucia/Jason's human face inside a stale Lioness mask.
fn filter_residual_fursuit_pieces(
    allow_fursuit: bool,
    tracked_headgear: &[(u32, u32, u32)],
    pieces: &[(u32, u32)],
    decoded: &[(Option<u32>, u32)],
) -> (Vec<(u32, u32)>, Vec<(Option<u32>, u32)>, bool) {
    if allow_fursuit || pieces.is_empty() {
        return (pieces.to_vec(), decoded.to_vec(), false);
    }
    let mut clean_pieces = Vec::with_capacity(pieces.len());
    let mut clean_decoded = Vec::with_capacity(decoded.len());
    let mut stripped = false;
    for (idx, &p) in pieces.iter().enumerate() {
        let dec = decoded.get(idx).copied().unwrap_or((None, p.0));
        let tracked = tracked_headgear.iter().any(|&(_, ih, _)| ih == p.0);
        if !tracked && is_residual_fursuit_piece(dec.0, p.0) {
            stripped = true;
            continue;
        }
        clean_pieces.push(p);
        clean_decoded.push(dec);
    }
    (clean_pieces, clean_decoded, stripped)
}

fn collect_stripped_headgear_to_restore(
    tracked_headgear: &[(u32, u32, u32)],
    incoming_cats: &[Option<u32>],
) -> Vec<(u32, u32)> {
    if tracked_headgear.is_empty() || incoming_cats.is_empty() {
        return Vec::new();
    }
    if incoming_cats.iter().any(|c| *c == Some(COSTUME_FULL_CAT)) {
        return Vec::new();
    }
    let mut restore = Vec::new();
    for &(cat, item, var) in tracked_headgear {
        if item != 0 && !incoming_cats.iter().any(|c| *c == Some(cat)) {
            let pair = (item, var);
            if !restore.contains(&pair) {
                restore.push(pair);
            }
        }
    }
    restore
}

static WEARS_REPEAT_GUARD: Mutex<RepeatGuard> = Mutex::new(RepeatGuard::new());

fn reset_repeat_guard() {
    if let Ok(mut g) = WEARS_REPEAT_GUARD.lock() {
        g.reset();
    }
}

/// Called by `hook.rs` on RAGE9's main simulation thread so `MAIN_TID` is already known before the
/// very first session load (`CREATE_PLAYER` / `APPLY_OUTFIT`).
pub fn note_main_thread_id(tid: u32) {
    if tid != 0 && MAIN_TID.load(Relaxed) != tid {
        MAIN_TID.store(tid, Relaxed);
    }
}

fn now_ms() -> u64 {
    let t0 = START_EPOCH.get_or_init(Instant::now);
    t0.elapsed().as_millis() as u64
}

fn mark_ui_edited() {
    LAST_UI_EDIT_MS.store(now_ms().max(1), Relaxed);
    PENDING_DEBOUNCE.store(true, Relaxed);
    reset_repeat_guard();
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

/// Verified GTA VI 1.0.2.1 MetaPed category hashes stripped by RAGE9's cutscene/vehicle headgear
/// hider (`0x006e_8df0`) and script `metaped_remove_categories` (`0x027a_b720`).
const PROTECTED_CUTSCENE_MASK_CATS: [u32; 9] = [
    crate::wardrobe::CAT_MASKS,   // 0x7505_ef42 — Standard Masks
    0xb8f8_d0ae,                  // Large / Animal / Full-Face Masks (verified at 0x6e92b4)
    0xbf71_8b3a,                  // Bandanas / Balaclavas / Neckwear (verified at 0x6e92c6)
    crate::wardrobe::CAT_HATS,    // 0x9925_c067 — Hats (verified at 0x93b365)
    0x05e4_7ca6,                  // Helmets (verified at 0x93b377)
    0xcb93_90d3,                  // Headsets / Earwear (verified at 0x6e92e2)
    0x119f_1244,                  // Hoods / Headwear (verified at 0x93b3a6 & 0x6e92fe)
    0x7b42_0f92,                  // Cutscene Headgear (verified at 0x6e936b)
    crate::wardrobe::CAT_COSTUME, // 0x596d_bab8 — Animal Fursuits & Full Costumes
];

/// Returns `true` if `cat_hash` is a mask, fursuit head, hat, helmet, bandana, hood, or costume
/// category that cutscenes/scripts normally strip off the player.
#[inline]
pub(crate) fn is_protected_cutscene_mask_cat(cat_hash: u32) -> bool {
    PROTECTED_CUTSCENE_MASK_CATS.contains(&cat_hash)
}

/// Returns `true` if `hash` is either a protected headgear category hash or a known
/// mask/fursuit/headgear item hash from the offline Wardrobe / Furverts catalog.
#[inline]
pub(crate) fn is_protected_cat_or_wardrobe_item_fast(hash: u32) -> bool {
    if hash == 0 {
        return false;
    }
    if is_protected_cutscene_mask_cat(hash) || known_furverts_headgear_cat(hash).is_some() {
        return true;
    }
    crate::names::lookup_wardrobe_item(hash)
        .is_some_and(|wi| is_protected_cutscene_mask_cat(wi.cat_hash))
}

/// Filters protected mask/hat/headgear/fursuit category/item hashes out of `input` into `out`,
/// returning `(kept_count, stripped_any)` while preserving any non-headgear removals.
pub(crate) fn filter_protected_cutscene_cats(input: &[u32], out: &mut [u32; 64]) -> (usize, bool) {
    let mut kept = 0usize;
    let mut stripped_any = false;
    for &cat in input.iter().take(64) {
        if is_protected_cat_or_wardrobe_item_fast(cat) {
            stripped_any = true;
        } else {
            out[kept] = cat;
            kept += 1;
        }
    }
    (kept, stripped_any)
}

/// Returns `true` for masked fursuit / costume character IDs whose signature mask/head should
/// NEVER be stripped by cutscenes while worn.
#[inline]
pub(crate) fn is_fursuit_costume_id(id: &str) -> bool {
    matches!(
        id,
        "chase" | "chase_alt" | "apex" | "gorilla_suit" | "swamp_monster"
    )
}

/// Returns `true` when either Lucia or Jason is currently swapped into a masked fursuit/costume.
pub fn has_active_fursuit_swap() -> bool {
    !restore()
        && (0..LEADS).any(|l| {
            let c = character(l);
            c.key != 0 && is_fursuit_costume_id(c.id)
        })
}

/// Returns `true` when the user has enabled `Keep Masks & Headgear in Cutscenes` in F4.
#[inline]
pub fn keep_masks_in_cutscenes() -> bool {
    (crate::hook::active_loop_mask_ex() & crate::hook::LOOP_EX_KEEP_CUTSCENE_MASKS) != 0
}

/// Pure decision for whether the cutscene mask/headgear shield should block stripping on the
/// player/protagonist leads. Active whenever the explicit toggle is ON, OR whenever a fursuit/
/// masked costume swap (Chase/Apex/Gorilla/Swamp Monster) or Crowd Fursuit player cover is active.
#[inline]
pub fn should_protect_cutscene_masks(
    toggle_on: bool,
    fursuit_swap: bool,
    crowd_fursuit_player: bool,
) -> bool {
    toggle_on || fursuit_swap || crowd_fursuit_player
}

static CUTSCENE_MASK_HOOKS_ACTIVE: AtomicBool = AtomicBool::new(false);
static CUTSCENE_MASK_HOOK_BITS: AtomicU8 = AtomicU8::new(0);

/// Bitmask of installed Cutscene Mask Shield hooks (`bit 0` = 0x6e8df0, `bit 1` = 0x27ab720, `bit 2` = 0x27ab790).
pub fn cutscene_mask_hooks_detail() -> u8 {
    CUTSCENE_MASK_HOOK_BITS.load(Relaxed)
}

pub fn persist_swap() -> bool {
    PERSIST_SWAP.load(Relaxed)
}

fn body_text(lead: usize) -> &'static str {
    if BODY[lead.min(1)].load(Relaxed) {
        "theirs"
    } else {
        "own"
    }
}

fn recent_text(lead: usize) -> String {
    RECENT
        .lock()
        .map(|r| r[lead.min(1)].join(", "))
        .unwrap_or_default()
}

fn record_recent(lead: usize, id: &'static str) {
    let l = lead.min(1);
    if let Ok(mut r) = RECENT.lock() {
        r[l].retain(|x| *x != id);
        r[l].insert(0, id);
        r[l].truncate(5);
    }
}

const INI_HEAD: &str = "\
; Built-in Protagonist Swap settings (M0 Mod Menu [F4] -> Protagonist Swap • Alpha 2.0).
; mod: on, or off (both leads as the game has them).
; persist_swap: off (session-only, recommended) or on (re-apply swaps automatically on next launch).
; lucia: lucia (herself), or any of 312+ story character ids (vicki, mandy, baelux, roxy, jason, mia, ...).   lucia_look: outfit index from 0.
; wardrobe / jason_wardrobe: off (keep chosen outfit) or on (in-game wardrobe/shops).
; jason: jason (himself), or any of 312+ story character ids (cal, boobie, drequan, raul, brian, lucia, ...).   jason_look: outfit index from 0.
; swap_places: on (no doubles in scenes) or off.
; lucia_body, jason_body: preserved for Alpha 2.0 compatibility.
; lucia_recent, jason_recent: last 5 characters picked in the Story Roster picker.
";

fn format_ini() -> String {
    let head: String = INI_HEAD.lines().map(|l| format!("{l}\r\n")).collect();
    let persist = persist_swap();
    let (l_id, l_look, l_ward, j_id, j_look, j_ward, places) = if persist {
        (
            character(0).id,
            look(0),
            if wardrobe(0) == Wardrobe::Off { "off" } else { "on" },
            character(1).id,
            look(1),
            if wardrobe(1) == Wardrobe::Off { "off" } else { "on" },
            if swap_places() { "on" } else { "off" },
        )
    } else {
        ("lucia", 0, "on", "jason", 0, "on", "off")
    };
    format!(
        "{head}mod = {}\r\npersist_swap = {}\r\nlucia = {}\r\nlucia_look = {}\r\nwardrobe = {}\r\njason = {}\r\njason_look = {}\r\njason_wardrobe = {}\r\nswap_places = {}\r\nlucia_was_swapped = {}\r\njason_was_swapped = {}\r\nlucia_body = {}\r\njason_body = {}\r\nlucia_recent = {}\r\njason_recent = {}\r\n",
        if restore() { "off" } else { "on" },
        if persist { "on" } else { "off" },
        l_id,
        l_look,
        l_ward,
        j_id,
        j_look,
        j_ward,
        places,
        if swapped(0) { "yes" } else { "no" },
        if swapped(1) { "yes" } else { "no" },
        body_text(0),
        body_text(1),
        recent_text(0),
        recent_text(1),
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
    let mut persist = false;
    for line in text.lines() {
        let line = line.split(';').next().unwrap_or("").trim();
        let Some((k, v)) = line.split_once('=') else { continue };
        if k.trim().eq_ignore_ascii_case("persist_swap") {
            persist = matches!(v.trim().to_ascii_lowercase().as_str(), "on" | "1" | "yes" | "true");
        }
    }
    PERSIST_SWAP.store(persist, Relaxed);

    let mut saw_look = [false; LEADS];
    for line in text.lines() {
        let line = line.split(';').next().unwrap_or("").trim();
        let Some((k, v)) = line.split_once('=') else { continue };
        let (k, v) = (k.trim().to_ascii_lowercase(), v.trim().to_ascii_lowercase());
        let number = v.parse::<usize>().ok().filter(|n| *n < 64);
        let named = |lead: usize| roster(lead).iter().position(|c| c.id == v);
        match k.as_str() {
            "mod" => RESTORE.store(matches!(v.as_str(), "off" | "0"), Relaxed),
            "persist_swap" => {}
            "wardrobe" | "lucia_wardrobe" if persist => WARDROBE[0].store(
                match v.as_str() {
                    "on" | "1" | "auto" => 2,
                    _ => 0,
                },
                Relaxed,
            ),
            "jason_wardrobe" if persist => {
                WARDROBE[1].store(if matches!(v.as_str(), "off" | "0") { 0 } else { 1 }, Relaxed);
            }
            "swap_places" if persist => PLACES.store(matches!(v.as_str(), "on" | "1"), Relaxed),
            "lucia_body" => BODY[0].store(v == "theirs", Relaxed),
            "jason_body" => BODY[1].store(v == "theirs", Relaxed),
            "lucia_recent" | "jason_recent" => {
                let lead = usize::from(k == "jason_recent");
                let ids: Vec<&'static str> = v
                    .split(',')
                    .filter_map(|id| {
                        let trimmed = id.trim();
                        roster(lead)
                            .iter()
                            .find(|c| c.key != 0 && c.id == trimmed)
                            .map(|c| c.id)
                    })
                    .take(5)
                    .collect();
                if let Ok(mut r) = RECENT.lock() {
                    r[lead] = ids;
                }
            }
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
            "look" | "lucia_look" if persist => {
                if let Some(n) = number {
                    LOOK[0].store(n, Relaxed);
                    saw_look[0] = true;
                }
            }
            "jason_look" if persist => {
                if let Some(n) = number {
                    LOOK[1].store(n, Relaxed);
                    saw_look[1] = true;
                }
            }
            "lucia" if persist => {
                if let Some(i) = named(0) {
                    CHARACTER[0].store(i, Relaxed);
                }
            }
            "jason" if persist => {
                if let Some(i) = named(1) {
                    CHARACTER[1].store(i, Relaxed);
                }
            }
            _ => {}
        }
    }
    if !persist {
        CHARACTER[0].store(0, Relaxed);
        CHARACTER[1].store(0, Relaxed);
        LOOK[0].store(0, Relaxed);
        LOOK[1].store(0, Relaxed);
        WARDROBE[0].store(2, Relaxed);
        WARDROBE[1].store(1, Relaxed);
        PLACES.store(false, Relaxed);
    }
    for lead in 0..LEADS {
        let ch = character(lead);
        if ch.key != 0 {
            SWAPPED[lead].store(true, Relaxed);
            if !saw_look[lead] {
                let def = default_look_for_id(ch.id);
                if def > 0 {
                    LOOK[lead].store(def, Relaxed);
                }
            }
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
    set_status_note("Alpha 2.0 Ready — waiting for GTA VI 1.0.2.1");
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

/// Selects any character by exact index in `roster(lead)` (used by the 312+ Story Roster picker).
pub fn set_character(lead: usize, index: usize) -> &'static str {
    let l = lead.min(1);
    let _held = FILE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let r = roster(l);
    let clamped = index.min(r.len() - 1);
    let prev_def_look = default_look_for_id(r[character_index(l)].id);
    let def_look = default_look_for_id(r[clamped].id);
    CHARACTER[l].store(clamped, Relaxed);
    LOOK[l].store(def_look, Relaxed);
    CUSTOM_DRESSED[l].store(false, Release);
    SAVE_LOAD_BODILESS_GUARD[l].store(false, Release);
    if def_look > 0 {
        // Keep pinned fursuit / costume looks locked so in-game save outfits never override them.
        WARDROBE[l].store(0, Relaxed);
    } else if prev_def_look > 0 && WARDROBE[l].load(Relaxed) == 0 {
        WARDROBE[l].store(if l == 0 { 2 } else { 1 }, Relaxed);
    }
    if r[clamped].key != 0 {
        SWAPPED[l].store(true, Relaxed);
        record_recent(l, r[clamped].id);
    } else {
        SWAPPED[l].store(false, Relaxed);
    }
    FORCE_REAPPLY[l].store(true, Relaxed);
    mark_ui_edited();
    save_locked();
    log_line(&format!(
        "ui: {} picked {} ({}, look={def_look})",
        ["Lucia", "Jason"][l], r[clamped].name, r[clamped].id
    ));
    r[clamped].name
}

/// Steps cleanly through the lead's Main Cast fast-stepper (`0..quick(lead)`). If the lead is
/// currently set to a deep story NPC (`>= quick(lead)`), `+` returns to Own (`0`) and `-` jumps
/// to the end of Main Cast (`quick(lead) - 1`).
pub fn cycle_character(lead: usize, delta: i32) -> &'static str {
    let l = lead.min(1);
    let _held = FILE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let r = roster(l);
    let q = quick(l).min(r.len());
    let cur = character_index(l);
    let step = if delta == 0 { 1 } else { delta };
    let next = if cur >= q {
        if step > 0 { 0 } else { q.saturating_sub(1) }
    } else {
        (cur as i32 + step).rem_euclid(q as i32) as usize
    };
    let prev_def_look = default_look_for_id(r[cur].id);
    let def_look = default_look_for_id(r[next].id);
    CHARACTER[l].store(next, Relaxed);
    LOOK[l].store(def_look, Relaxed);
    CUSTOM_DRESSED[l].store(false, Release);
    SAVE_LOAD_BODILESS_GUARD[l].store(false, Release);
    if def_look > 0 {
        WARDROBE[l].store(0, Relaxed);
    } else if prev_def_look > 0 && WARDROBE[l].load(Relaxed) == 0 {
        WARDROBE[l].store(if l == 0 { 2 } else { 1 }, Relaxed);
    }
    if r[next].key != 0 {
        SWAPPED[l].store(true, Relaxed);
        record_recent(l, r[next].id);
    } else {
        SWAPPED[l].store(false, Relaxed);
    }
    FORCE_REAPPLY[l].store(true, Relaxed);
    mark_ui_edited();
    save_locked();
    log_line(&format!(
        "ui: {} plays as {} (look={def_look})",
        ["Lucia", "Jason"][l], r[next].name
    ));
    r[next].name
}

pub fn cycle_look(lead: usize, delta: i32) -> Option<(usize, usize)> {
    let l = lead.min(1);
    if character(l).key == 0 {
        return None;
    }
    let _held = FILE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let known_count = looks_count(l);
    let extra = extra_looks(l);
    let total = if known_count > 0 {
        known_count + extra
    } else {
        32
    };
    let step = if delta == 0 { 1 } else { delta };
    let next = (look(l) as i32 + step).rem_euclid(total as i32) as usize;
    LOOK[l].store(next, Relaxed);
    CUSTOM_DRESSED[l].store(false, Release);
    SAVE_LOAD_BODILESS_GUARD[l].store(false, Release);
    FORCE_REAPPLY[l].store(true, Relaxed);
    mark_ui_edited();
    save_locked();
    log_line(&format!(
        "ui: {}'s outfit -> {next}{}",
        ["Lucia", "Jason"][l],
        if is_base_skin_index(l, next, known_count) {
            " (Base Skin)"
        } else {
            ""
        }
    ));
    Some((next, known_count))
}

pub fn toggle_wardrobe(lead: usize) -> bool {
    let l = lead.min(1);
    let _held = FILE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let now_on = if wardrobe(l) == Wardrobe::Off {
        WARDROBE[l].store(if l == 0 { 2 } else { 1 }, Relaxed);
        SAVE_LOAD_BODILESS_GUARD[l].store(false, Release);
        true
    } else {
        WARDROBE[l].store(0, Relaxed);
        CUSTOM_DRESSED[l].store(false, Release);
        M0_WARDROBE_BYPASS_UNTIL_MS.store(0, Release);
        // Immediately restore the swapped character's chosen stock look when turning Wardrobe OFF.
        if !restore() && character(l).key != 0 {
            FORCE_REAPPLY[l].store(true, Relaxed);
            LAST_UI_EDIT_MS.store(0, Relaxed);
            LAST_LIVE_APPLY_MS.store(0, Relaxed);
            PENDING_DEBOUNCE.store(false, Relaxed);
        }
        false
    };
    save_locked();
    reset_repeat_guard();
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

pub fn toggle_persist_swap() -> bool {
    let _held = FILE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let next = !persist_swap();
    PERSIST_SWAP.store(next, Relaxed);
    save_locked();
    log_line(&format!("ui: persist swap across launches {}", if next { "ON" } else { "OFF" }));
    next
}

/// Returns `true` if either protagonist is currently swapped to another character.
pub fn has_active_swap() -> bool {
    !restore() && (character(0).key != 0 || character(1).key != 0)
}

pub fn reset_both_to_default() {
    let _held = FILE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    CHARACTER[0].store(0, Relaxed);
    CHARACTER[1].store(0, Relaxed);
    LOOK[0].store(0, Relaxed);
    LOOK[1].store(0, Relaxed);
    // If hooks aren't active (offline/unit test), clear `was_swapped` immediately; while live in-game,
    // `take_off()` clears `SWAPPED` once `dress_player(own, "default", true)` actually commits so
    // quitting mid-revert can never leave a corrupted save unguarded!
    if !HOOKS_INSTALLED.load(Acquire) {
        SWAPPED[0].store(false, Relaxed);
        SWAPPED[1].store(false, Relaxed);
    }
    // Restore stock wardrobe modes (`Auto` for Lucia, `On` for Jason) cleared by pinned outfits/looks.
    WARDROBE[0].store(2, Relaxed);
    WARDROBE[1].store(1, Relaxed);
    CUSTOM_DRESSED[0].store(false, Release);
    CUSTOM_DRESSED[1].store(false, Release);
    PENDING_SWAPPED_BODY_CHECK_AT_MS[0].store(0, Release);
    PENDING_SWAPPED_BODY_CHECK_AT_MS[1].store(0, Release);
    PENDING_SWAPPED_BODY_RECHECK_AT_MS[0].store(0, Release);
    PENDING_SWAPPED_BODY_RECHECK_AT_MS[1].store(0, Release);
    PENDING_OWN_BODY_CHECK_AT_MS[0].store(0, Release);
    PENDING_OWN_BODY_CHECK_AT_MS[1].store(0, Release);
    PENDING_OWN_BODY_RECHECK_AT_MS[0].store(0, Release);
    PENDING_OWN_BODY_RECHECK_AT_MS[1].store(0, Release);
    LAST_LIVE_BODY_HEAL_MS[0].store(0, Release);
    LAST_LIVE_BODY_HEAL_MS[1].store(0, Release);
    LAST_HEALED_FP[0].store(0, Release);
    LAST_HEALED_FP[1].store(0, Release);
    M0_WARDROBE_BYPASS_UNTIL_MS.store(0, Release);
    PLACES.store(false, Relaxed);
    PERSIST_SWAP.store(false, Relaxed);
    RESTORE.store(false, Relaxed);
    FORCE_REAPPLY[0].store(true, Relaxed);
    FORCE_REAPPLY[1].store(true, Relaxed);
    // Clear debounce/cooldown so reverting both leads runs immediately on the very next game tick!
    LAST_UI_EDIT_MS.store(0, Relaxed);
    LAST_LIVE_APPLY_MS.store(0, Relaxed);
    PENDING_DEBOUNCE.store(false, Relaxed);
    reset_repeat_guard();
    invalidate_unswapped_headgear_cats(&[]);
    save_locked();
    log_line("ui: reset both protagonists to default");
}

/// Unconditionally rebuilds Lucia & Jason's native `player_story000_00` / `player_story000_01`
/// head, face, skin, eyes, hair, and clean clothed outfit via RAGE9's `DRESS(own_look)` — even if
/// Character Swap is currently OFF (e.g. healing a previously corrupted faceless Lucia save).
pub fn force_repair_protagonist_bodies() {
    let _held = FILE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    CHARACTER[0].store(0, Relaxed);
    CHARACTER[1].store(0, Relaxed);
    LOOK[0].store(0, Relaxed);
    LOOK[1].store(0, Relaxed);
    WARDROBE[0].store(2, Relaxed);
    WARDROBE[1].store(1, Relaxed);
    CUSTOM_DRESSED[0].store(false, Release);
    CUSTOM_DRESSED[1].store(false, Release);
    PENDING_SWAPPED_BODY_CHECK_AT_MS[0].store(0, Release);
    PENDING_SWAPPED_BODY_CHECK_AT_MS[1].store(0, Release);
    PENDING_SWAPPED_BODY_RECHECK_AT_MS[0].store(0, Release);
    PENDING_SWAPPED_BODY_RECHECK_AT_MS[1].store(0, Release);
    PENDING_OWN_BODY_CHECK_AT_MS[0].store(0, Release);
    PENDING_OWN_BODY_CHECK_AT_MS[1].store(0, Release);
    PENDING_OWN_BODY_RECHECK_AT_MS[0].store(0, Release);
    PENDING_OWN_BODY_RECHECK_AT_MS[1].store(0, Release);
    LAST_LIVE_BODY_HEAL_MS[0].store(0, Release);
    LAST_LIVE_BODY_HEAL_MS[1].store(0, Release);
    LAST_HEALED_FP[0].store(0, Release);
    LAST_HEALED_FP[1].store(0, Release);
    M0_WARDROBE_BYPASS_UNTIL_MS.store(0, Release);
    PLACES.store(false, Relaxed);
    PERSIST_SWAP.store(false, Relaxed);
    RESTORE.store(false, Relaxed);
    FORCE_REAPPLY[0].store(true, Relaxed);
    FORCE_REAPPLY[1].store(true, Relaxed);
    LAST_UI_EDIT_MS.store(0, Relaxed);
    LAST_LIVE_APPLY_MS.store(0, Relaxed);
    PENDING_DEBOUNCE.store(false, Relaxed);
    invalidate_unswapped_headgear_cats(&[]);
    save_locked();
    log_line("ui: force-repair protagonist face & body (full native DRESS own_look)");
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

pub fn skin_worn(lead: usize) -> bool {
    #[cfg(windows)]
    {
        win_impl::skin_worn(lead.min(1))
    }
    #[cfg(not(windows))]
    {
        let _ = lead;
        false
    }
}

pub fn status_snapshot() -> SwapStatusSnapshot {
    let note = STATUS_NOTE
        .lock()
        .map(|s| s.clone())
        .unwrap_or_else(|_| "Standby".into());
    let l_idx = character_index(0);
    let j_idx = character_index(1);
    SwapStatusSnapshot {
        installed: HOOKS_INSTALLED.load(Relaxed),
        external_dll_detected: EXTERNAL_DLL_SEEN.load(Relaxed),
        enabled: !restore(),
        swap_places: swap_places(),
        persist_swap: persist_swap(),
        keep_masks_in_cutscenes: keep_masks_in_cutscenes(),
        cutscene_mask_hooks_active: CUTSCENE_MASK_HOOKS_ACTIVE.load(Relaxed),
        lucia_char_idx: l_idx,
        lucia_look: look(0),
        lucia_look_count: looks_count(0),
        lucia_extra_looks: extra_looks(0),
        lucia_wardrobe_on: wardrobe(0) != Wardrobe::Off,
        lucia_status: lead_status(0),
        lucia_other_kind: other_kind(0, l_idx),
        lucia_skin_worn: skin_worn(0),
        jason_char_idx: j_idx,
        jason_look: look(1),
        jason_look_count: looks_count(1),
        jason_extra_looks: extra_looks(1),
        jason_wardrobe_on: wardrobe(1) != Wardrobe::Off,
        jason_status: lead_status(1),
        jason_other_kind: other_kind(1, j_idx),
        jason_skin_worn: skin_worn(1),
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

/// Ensures both `FURVERTS_KEY` fursuit archetypes (`Chase` Look #2 & `Apex Lioness` Look #3) are
/// pinned and asynchronously streamed via RAGE9's `StreamReq24`. Main-thread only; returns
/// `(chase_ready, lioness_ready)`.
pub fn prepare_crowd_fursuits() -> (bool, bool) {
    #[cfg(windows)]
    {
        win_impl::prepare_crowd_fursuits_impl()
    }
    #[cfg(not(windows))]
    {
        (false, false)
    }
}

/// Dresses any live human MetaPed (`ped`) into `Chase (Fox Fursuit)` or `Apex (Lioness Fursuit)`
/// atomically via native RAGE9 `DRESS` (`0x019e_4e60`). Main-thread only; returns `false` while
/// the fursuit asset is still streaming or if `DRESS` defers.
pub fn dress_ped_as_fursuit(ped: u64, is_lioness: bool, is_player: bool) -> bool {
    #[cfg(windows)]
    {
        win_impl::dress_ped_as_fursuit_impl(ped, is_lioness, is_player)
    }
    #[cfg(not(windows))]
    {
        let _ = (ped, is_lioness, is_player);
        false
    }
}

/// Clears tracked protected world-NPC fursuit entries when resetting/toggling Crowd Fursuit Mode.
pub fn clear_crowd_fursuit_npcs() {
    #[cfg(windows)]
    {
        win_impl::clear_crowd_fursuit_npcs_impl();
    }
}

/// Releases pinned Chase & Lioness crowd `StreamReq24` handles when the mod turns OFF or resets,
/// and optionally restores Lucia's clean outfit if no manual Protagonist Swap is active.
pub fn release_crowd_fursuits(restore_player: bool) {
    #[cfg(windows)]
    {
        win_impl::release_crowd_fursuits_impl(restore_player);
    }
    #[cfg(not(windows))]
    {
        let _ = restore_player;
    }
}

// ---------------------------------------------------------------------------
// Windows Implementation (Game 1.0.2.1 Memory, Hooks, Composer & Wears Engine)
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

    /// Installs a skippable function-entry detour: `before` must initialize `regs.rax = 0` to
    /// execute normally, or set `regs.rax != 0` to skip the hooked function cleanly (`ret`).
    fn hook_entry_skippable(
        entry: usize,
        prologue: &[u8],
        before: Before,
        what: &'static str,
    ) -> Result<Patch, String> {
        let mut found = vec![0u8; prologue.len()];
        if !mem_bytes(entry, &mut found) || found != prologue {
            return Err(format!(
                "{what}: unexpected bytes at {entry:#x} (found {found:02x?})"
            ));
        }
        let mut code = before_thunk(before as usize, &[], entry + prologue.len());
        let at = code.len() - 14;
        let mut skip_and_prologue = Vec::with_capacity(6 + prologue.len());
        skip_and_prologue.extend_from_slice(&[0x48, 0x85, 0xC0, 0x74, 0x01, 0xC3]);
        skip_and_prologue.extend_from_slice(prologue);
        code.splice(at..at, skip_and_prologue);
        let thunk = place(entry, &code)?;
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

    // --- GTA VI 1.0.2.1 RVAs (verified Alpha 2.0) ---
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
    /// Contextual cutscene / vehicle / interior hidden-category collector entry:
    /// `0x006e_8df0(CPed* rcx, Look12* rdx, HiddenCats* r8)`.
    const CUTSCENE_HIDE_CATS_TARGET: usize = 0x006e_8df0;
    const CUTSCENE_HIDE_CATS_TARGET_PROLOGUE: [u8; 19] = [
        0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x81, 0xEC,
        0xA8, 0x03, 0x00, 0x00,
    ];
    /// Script / engine `MetaPedRemoveCategories(CPed* rcx, *const MetaPedCatSlice rdx, out, reason)`.
    const REMOVE_CATEGORIES: usize = 0x027a_b720;
    const REMOVE_CATEGORIES_PROLOGUE: [u8; 10] = [
        0x41, 0x56, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x30,
    ];
    /// Single-category removal entry (`remove_shop_item_by_cat` tail-call):
    /// `(entity_tag: u32 ecx, cat_hash: u32 edx)`.
    const REMOVE_SINGLE_CAT: usize = 0x027a_b790;
    const REMOVE_SINGLE_CAT_PROLOGUE: [u8; 11] = [
        0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x20, 0x89, 0xD6, 0x89, 0xCB,
    ];
    const LOOKUP_ITEM: usize = 0x0006_5fb0;
    const ITEM_DEF_CAT_OFF: usize = 0x18;
    const DEFAULT_LOOK: usize = 0x05b5_6080;
    const LOOKUP_METAPED_OUTFIT: usize = 0x0075_e940;
    const LOAD_LOOK: usize = 0x05ba_fa20;
    const REQUEST_MODEL_AND_LOOK_ASYNC: usize = 0x007a_0f90;
    const IS_STREAM_REQ_LOADED: usize = 0x051e_7ff0;
    const RESOLVE_STREAM_REQ_LOOK: usize = 0x05ba_fb50;
    const STREAM_REQ_DTOR: usize = 0x05da_07d0;
    const OUTFIT_RECORD_OF: usize = 0x0277_8940;
    const OUTFIT_RECORD_LOD_OFF: usize = 0x39;
    const DRESS: usize = 0x019e_4e60;
    const RECORD_WARDROBE: usize = 0x21c;
    const MOST_LOOKS: usize = 128;

    /// Vicki's Base Skin exclusions: removes only the 4 outerwear pieces (`5981b546`, `54451fcd`,
    /// `11a1bdcf`, `b9871841`) and intentionally KEEPS `0x4ddc4266` to prevent pale skin-shader
    /// glitches on her base body (Alpha 2.0 `wears.rs`).
    const BASE_SKIN_OFF: [u32; 4] = [0x5981_b546, 0x5445_1fcd, 0x11a1_bdcf, 0xb987_1841];

    const LUCIA_KEY: u64 = LEAD_KEYS[0];
    const JASON_KEY: u64 = LEAD_KEYS[1];
    use super::{JASON_BODY, KNOWN_FURVERTS_ITEMS, LUCIA_BODY};

    static BASE: AtomicUsize = AtomicUsize::new(0);
    static WEARS_SKIPPED: AtomicU64 = AtomicU64::new(0);
    static OUTFIT_INTERCEPTS: AtomicU64 = AtomicU64::new(0);
    static CUTSCENE_MASKS_SAVED: AtomicU64 = AtomicU64::new(0);
    static FILTERED_CAT_RING_IDX: AtomicUsize = AtomicUsize::new(0);
    #[repr(C, align(16))]
    struct FilteredCatSlot {
        ptr: u64,
        count: u32,
        pad: u32,
        items: [u32; 64],
    }
    static mut FILTERED_CAT_RING: [FilteredCatSlot; 8] = [
        FilteredCatSlot { ptr: 0, count: 0, pad: 0, items: [0; 64] },
        FilteredCatSlot { ptr: 0, count: 0, pad: 0, items: [0; 64] },
        FilteredCatSlot { ptr: 0, count: 0, pad: 0, items: [0; 64] },
        FilteredCatSlot { ptr: 0, count: 0, pad: 0, items: [0; 64] },
        FilteredCatSlot { ptr: 0, count: 0, pad: 0, items: [0; 64] },
        FilteredCatSlot { ptr: 0, count: 0, pad: 0, items: [0; 64] },
        FilteredCatSlot { ptr: 0, count: 0, pad: 0, items: [0; 64] },
        FilteredCatSlot { ptr: 0, count: 0, pad: 0, items: [0; 64] },
    ];
    type Pieces = Vec<(u32, u32)>;
    static PIECES_SEEN: Mutex<Vec<((u32, u32), Option<Pieces>)>> = Mutex::new(Vec::new());
    static GUARDED: Mutex<Vec<(u32, u32)>> = Mutex::new(Vec::new());
    /// Short-window cooldown dedup ONLY for session-boot `LOAD_LOOK` calls (prevents `CREATE_PLAYER`
    /// + `ready_early_safe` + `files_this_session` from triple-calling `LOAD_LOOK` within 2 s,
    /// WITHOUT permanently blocking re-picks later in the session!).
    static LAST_LOAD_LOOK: Mutex<Option<(u32, u32, u32, Instant)>> = Mutex::new(None);
    /// 32-slot static ring of 16-byte look buffers so every swap writes into an INACTIVE buffer
    /// BEFORE publishing its address via `Release` store — worker threads (`BUILD_PED`) and async
    /// RAGE9 dress callbacks NEVER observe a torn/overwritten look handle!
    static LOOK_RING: Mutex<([usize; 32], usize)> = Mutex::new(([0; 32], 0));
    static IN_TICK: AtomicBool = AtomicBool::new(false);
    static TICKS: AtomicU64 = AtomicU64::new(0);
    static PROTECTED_LEAD_RECORDS: [AtomicUsize; LEADS] = [AtomicUsize::new(0), AtomicUsize::new(0)];
    static PROTECTED_ENTITY_TAGS: [AtomicU32; 8] = [
        AtomicU32::new(0),
        AtomicU32::new(0),
        AtomicU32::new(0),
        AtomicU32::new(0),
        AtomicU32::new(0),
        AtomicU32::new(0),
        AtomicU32::new(0),
        AtomicU32::new(0),
    ];
    static PROTECTED_TAG_RING_IDX: AtomicUsize = AtomicUsize::new(0);
    static FURVERTS_LOOK_DUMPED: AtomicBool = AtomicBool::new(false);

    // Crowd Chase & Lioness Fursuit Swap state: max 2 pinned `StreamReq24`s for the entire city!
    static FURSUIT_CHASE_SLOT: AtomicUsize = AtomicUsize::new(0);
    static FURSUIT_LIONESS_SLOT: AtomicUsize = AtomicUsize::new(0);
    static FURSUIT_PLAYER_PROTECT: AtomicBool = AtomicBool::new(false);
    static FURSUIT_PLAYER_IS_LIONESS: AtomicBool = AtomicBool::new(false);
    static FURSUIT_PLAYER_LEAD_IDX: AtomicU8 = AtomicU8::new(0);
    static FURSUIT_CROWD_ACTIVE: AtomicBool = AtomicBool::new(false);
    static FURSUIT_CROWD_NPCS: Mutex<Vec<(u64, u64, bool)>> = Mutex::new(Vec::new());
    static FURSUIT_DIAG_COUNT: AtomicU32 = AtomicU32::new(0);

    fn register_crowd_fursuit_npc(ped: u64, model_h64: u64, is_lioness: bool) {
        if ped < 0x1_0000 || model_h64 == 0 {
            return;
        }
        if let Ok(mut list) = FURSUIT_CROWD_NPCS.try_lock() {
            if let Some(entry) = list.iter_mut().find(|e| e.0 == ped) {
                entry.1 = model_h64;
                entry.2 = is_lioness;
            } else {
                if list.len() >= 384 {
                    let drop_n = list.len() - 255;
                    list.drain(..drop_n);
                }
                list.push((ped, model_h64, is_lioness));
            }
            FURSUIT_CROWD_ACTIVE.store(!list.is_empty(), Release);
        }
    }

    pub fn clear_crowd_fursuit_npcs_impl() {
        FURSUIT_CROWD_ACTIVE.store(false, Release);
        if let Ok(mut list) = FURSUIT_CROWD_NPCS.try_lock() {
            list.clear();
        }
    }

    struct FursuitStreamEntry {
        req: Option<Box<StreamReq24>>,
        slot: usize,
        ready: bool,
    }

    struct FursuitCrowdState {
        chase: FursuitStreamEntry,
        lioness: FursuitStreamEntry,
        need_session_release: bool,
    }

    static FURSUIT_CROWD_STATE: Mutex<FursuitCrowdState> = Mutex::new(FursuitCrowdState {
        chase: FursuitStreamEntry {
            req: None,
            slot: 0,
            ready: false,
        },
        lioness: FursuitStreamEntry {
            req: None,
            slot: 0,
            ready: false,
        },
        need_session_release: false,
    });

    #[repr(C, align(16))]
    struct Sixteen([u8; 16]);

    /// Writes `bytes12` into the next inactive 16-byte static slot in `LOOK_RING` and returns its
    /// stable address (never mutated while active across the next 31 swaps!).
    fn alloc_immutable_look_slot(bytes12: &[u8; 12]) -> usize {
        let Ok(mut ring) = LOOK_RING.lock() else {
            let fresh: &'static mut [u8; 16] = Box::leak(Box::new([0u8; 16]));
            fresh[..12].copy_from_slice(bytes12);
            return fresh.as_ptr() as usize;
        };
        let idx = ring.1 % ring.0.len();
        ring.1 = ring.1.wrapping_add(1);
        if ring.0[idx] == 0 {
            let fresh: &'static mut [u8; 16] = Box::leak(Box::new([0u8; 16]));
            ring.0[idx] = fresh.as_ptr() as usize;
        }
        let ptr = ring.0[idx] as *mut u8;
        unsafe {
            std::ptr::write_bytes(ptr, 0, 16);
            std::ptr::copy_nonoverlapping(bytes12.as_ptr(), ptr, 12);
        }
        ptr as usize
    }

    struct PendingSwapStream {
        req: Box<StreamReq24>,
        key: u64,
        char_name: &'static str,
        other_number: u32,
        other_record: usize,
        filed: u32,
        looks_count: usize,
        look_index: usize,
        want_base_skin: bool,
        is_revert: bool,
        ticks_elapsed: u32,
        ticks_left: u32,
        /// Stable `LOOK_RING` slot allocated AT MOST ONCE when `is_stream_req_loaded` succeeds
        /// (prevents `deferred` retries from hammering `alloc_immutable_look_slot` every frame!).
        resolved_slot: usize,
        resolved_is_skin: bool,
        /// Frame countdown between `DRESS` retries after a `deferred` (`0`) response (~4 Hz max).
        dress_retry_wait: u32,
    }

    struct LeadStreamState {
        active_req: Option<Box<StreamReq24>>,
        pending: Option<PendingSwapStream>,
        /// Outgoing `StreamReq24` handles waiting `STREAM_REQ_RETIRE_DELAY_MS` before calling
        /// `stream_req_dtor` so RAGE9 never evicts textures/meshes mid-drawable rebuild!
        retiring: Vec<(Box<StreamReq24>, u64)>,
        need_session_release: bool,
    }

    impl LeadStreamState {
        const fn new() -> Self {
            Self {
                active_req: None,
                pending: None,
                retiring: Vec::new(),
                need_session_release: false,
            }
        }
    }

    /// Native GTA VI MetaPed Outfit Composer (verified Alpha 2.0 RVAs) used for Vicki's Base Skin.
    struct Composer {
        alloc: unsafe extern "C" fn(*mut u32, *mut u8, u8),
        release: unsafe extern "C" fn(u32),
        clear: unsafe extern "C" fn(u32),
        add: unsafe extern "C" fn(*const u32, u32, u8, u8) -> u8,
        entry_of: unsafe extern "C" fn(u32) -> u64,
        recompute: unsafe extern "C" fn(u64),
        make: unsafe extern "C" fn(*mut u8, u64, u8, *const u8, *const u8, *const u8),
        request: unsafe extern "C" fn(u32, i32, *const u8, *const u8) -> u8,
        lock: unsafe extern "C" fn(usize),
        unlock: unsafe extern "C" fn(usize),
        the_lock: usize,
    }

    fn composer() -> Composer {
        unsafe {
            Composer {
                alloc: std::mem::transmute(at(0x01ad_8d40)),
                release: std::mem::transmute(at(0x01ad_8a70)),
                clear: std::mem::transmute(at(0x0277_50b0)),
                add: std::mem::transmute(at(0x01d8_e120)),
                entry_of: std::mem::transmute(at(0x0277_2490)),
                recompute: std::mem::transmute(at(0x0277_43b0)),
                make: std::mem::transmute(at(0x007a_0e80)),
                request: std::mem::transmute(at(0x0279_93d0)),
                lock: std::mem::transmute(at(0x0000_4b40)),
                unlock: std::mem::transmute(at(0x04d9_dab0)),
                the_lock: at(0x0789_5ab8),
            }
        }
    }

    #[derive(Clone, Copy)]
    struct HealedLookCache {
        in_id: u32,
        in_filed: u32,
        out_id: u32,
        out_filed: u32,
        out_slot: usize,
    }

    #[derive(Clone, Copy)]
    struct PendingHealedDress {
        slot: usize,
        in_id: u32,
        in_filed: u32,
        raw_fp: u32,
        ped_hint: u64,
        what: &'static str,
        was_swapped: bool,
        created_at_ms: u64,
        ticks_elapsed: u32,
        ticks_left: u32,
        retry_wait: u8,
        files_asked: bool,
    }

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
        /// Managed async `StreamReq24` lifecycle (main-thread ONLY): keeps ONLY the currently active
        /// swapped character refcounted in RAGE9's streaming pool and releases the previous character
        /// via `stream_req_dtor` (`0x05da07d0`) on every swap or revert — zero pool exhaustion!
        stream: Mutex<LeadStreamState>,
        /// Vicki's Base Skin composer state (Alpha 2.0):
        /// `skin_state` = allocated composer handle; `skin_files` = 16B handle of Vicki's last
        /// regular look (used for RPF streaming); `skin_worn` = active flag; `skin_made` = built
        /// in current session; `skin_stale` = old session handle must be released; `skin_retry` =
        /// frame countdown when newly composed base skin needs retry on live ped.
        skin_state: AtomicUsize,
        skin_files: AtomicUsize,
        skin_worn: AtomicBool,
        skin_made: AtomicBool,
        skin_stale: AtomicBool,
        skin_retry: AtomicUsize,
        /// Ring buffer of live composer states for in-place head/body & cutscene-headgear healing
        /// so back-to-back wardrobe previews never free the outfit currently on the showcase ped.
        healed_states: Mutex<Vec<u32>>,
        healed_stale: AtomicBool,
        healed_cache: Mutex<Vec<HealedLookCache>>,
        pending_heal: Mutex<Option<PendingHealedDress>>,
        own_stream_loaded: AtomicBool,
        own_core_cache: Mutex<Option<(usize, Vec<(u32, (u32, u32))>)>>,
        own_live_core: Mutex<Vec<(u32, (u32, u32))>>,
        own_dressed_at_ms: AtomicU64,
        swapped_core_cache: Mutex<Option<(usize, Vec<(u32, (u32, u32))>)>>,
        swapped_live_snapshot_look: AtomicUsize,
        swapped_dressed_at_ms: AtomicU64,
        protected_headgear: Mutex<Vec<(u32, u32, u32)>>,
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
                stream: Mutex::new(LeadStreamState::new()),
                skin_state: AtomicUsize::new(0),
                skin_files: AtomicUsize::new(0),
                skin_worn: AtomicBool::new(false),
                skin_made: AtomicBool::new(false),
                skin_stale: AtomicBool::new(false),
                skin_retry: AtomicUsize::new(0),
                healed_states: Mutex::new(Vec::new()),
                healed_stale: AtomicBool::new(false),
                healed_cache: Mutex::new(Vec::new()),
                pending_heal: Mutex::new(None),
                own_stream_loaded: AtomicBool::new(false),
                own_core_cache: Mutex::new(None),
                own_live_core: Mutex::new(Vec::new()),
                own_dressed_at_ms: AtomicU64::new(0),
                swapped_core_cache: Mutex::new(None),
                swapped_live_snapshot_look: AtomicUsize::new(0),
                swapped_dressed_at_ms: AtomicU64::new(0),
                protected_headgear: Mutex::new(Vec::new()),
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

    pub fn skin_worn(lead: usize) -> bool {
        let l = &LEAD_STATE[lead];
        l.other.load(Relaxed) == character(lead).key && l.skin_worn.load(Relaxed)
    }

    pub(crate) fn has_pending_revert_stream() -> bool {
        LEAD_STATE.iter().any(|l| {
            l.stream
                .try_lock()
                .is_ok_and(|s| s.pending.as_ref().is_some_and(|p| p.is_revert))
        })
    }

    pub fn clear_healed_cache_for_lead(lead_idx: usize) {
        let lead = &LEAD_STATE[lead_idx.min(LEADS - 1)];
        if let Ok(mut hc) = lead.healed_cache.lock() {
            hc.clear();
        }
    }

    pub fn invalidate_unswapped_headgear_cats(cats: &[u32]) {
        for lead in &LEAD_STATE {
            if let Ok(mut hc) = lead.healed_cache.lock() {
                hc.clear();
            }
            if let Ok(mut ph) = lead.pending_heal.lock() {
                *ph = None;
            }
            if let Ok(mut hg) = lead.protected_headgear.lock() {
                if cats.is_empty() {
                    hg.clear();
                } else {
                    hg.retain(|(cat, _, _)| !cats.contains(cat));
                }
            }
        }
    }

    pub fn note_equipped_headgear_item(
        base_mp_type: u8,
        item_hash: u32,
        var_hash: u32,
        cat_hash: u32,
    ) {
        let resolved_cat = if cat_hash != 0 {
            Some(cat_hash)
        } else {
            super::known_furverts_headgear_cat(item_hash)
                .or_else(|| item_cat_hash(base_mp_type, item_hash))
        };
        let Some(cat) = resolved_cat else {
            return;
        };
        if !is_protected_cutscene_mask_cat(cat) {
            return;
        }
        let idx = lead_for_base_mp_type(base_mp_type);
        let lead = &LEAD_STATE[idx];
        if let Ok(mut hg) = lead.protected_headgear.lock() {
            if let Some(slot) = hg.iter_mut().find(|e| e.0 == cat) {
                *slot = (cat, item_hash, var_hash);
            } else {
                hg.push((cat, item_hash, var_hash));
            }
        }
        if let Ok(mut hc) = lead.healed_cache.lock() {
            hc.clear();
        }
        PENDING_HEADGEAR_RESTORE[idx].store(false, Release);
    }

    #[inline]
    pub fn has_due_cutscene_headgear_restore(now_ms_val: u64) -> bool {
        if !cutscene_mask_shield_on() || is_m0_wardrobe_bypass_active() {
            return false;
        }
        for i in 0..LEADS {
            if PENDING_HEADGEAR_RESTORE[i].load(Acquire)
                && now_ms_val >= PENDING_HEADGEAR_RESTORE_AFTER_MS[i].load(Relaxed)
            {
                return true;
            }
        }
        false
    }

    pub fn take_due_headgear_restore_for_ped(
        base_mp_type: u8,
        now_ms_val: u64,
    ) -> Vec<(u32, u32, u32)> {
        if !cutscene_mask_shield_on() || is_m0_wardrobe_bypass_active() {
            return Vec::new();
        }
        let idx = lead_for_base_mp_type(base_mp_type);
        if !PENDING_HEADGEAR_RESTORE[idx].load(Acquire)
            || now_ms_val < PENDING_HEADGEAR_RESTORE_AFTER_MS[idx].load(Relaxed)
        {
            return Vec::new();
        }
        if !PENDING_HEADGEAR_RESTORE[idx].swap(false, std::sync::atomic::Ordering::AcqRel) {
            return Vec::new();
        }
        LEAD_STATE[idx]
            .protected_headgear
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

pub fn record_cutscene_mask_saved_restore() {
        let n = CUTSCENE_MASKS_SAVED.fetch_add(1, Relaxed) + 1;
        if n <= 8 || n % 100 == 0 {
            log_line(&format!(
                "cutscene mask shield #{n}: restored stripped headgear via main-thread merge fallback"
            ));
        }
    }

    fn schedule_headgear_restore(lead_idx: usize) {
        let after = now_ms().saturating_add(220);
        PENDING_HEADGEAR_RESTORE_AFTER_MS[lead_idx].store(after, Relaxed);
        PENDING_HEADGEAR_RESTORE[lead_idx].store(true, Release);
    }

    pub fn lookup_item_cat_any_mp(item_hash: u32) -> Option<u32> {
        item_cat_hash(0, item_hash)
    }

    fn is_protected_cat_or_item(hash: u32) -> bool {
        if is_protected_cat_or_wardrobe_item_fast(hash) {
            return true;
        }
        item_cat_hash(0, hash).is_some_and(is_protected_cutscene_mask_cat)
            || item_cat_hash(1, hash).is_some_and(is_protected_cutscene_mask_cat)
    }

    fn item_cat_hash(mp_type: u8, item_hash: u32) -> Option<u32> {
        if item_hash == 0 {
            return None;
        }
        if let Some(wi) = crate::names::lookup_wardrobe_item(item_hash)
            && wi.cat_hash != 0
        {
            return Some(wi.cat_hash);
        }
        if !is_main_thread() || BASE.load(Relaxed) == 0 {
            return None;
        }
        type LookupItem = unsafe extern "system" fn(u8, u32) -> u64;
        let f: LookupItem = unsafe { std::mem::transmute(at(LOOKUP_ITEM)) };
        let probes = if mp_type == 0 { [0u8, 1u8] } else { [0u8, mp_type] };
        for probe_mp in probes {
            let def = unsafe { f(probe_mp, item_hash) } as usize;
            if def >= 0x1_0000
                && let Some(cat) = mem_u32(def + ITEM_DEF_CAT_OFF)
                && cat != 0
            {
                return Some(cat);
            }
        }
        None
    }

    fn record_protected_ped_tag(ped: u64, lead_idx: Option<usize>) {
        if ped < 0x1_0000 {
            return;
        }
        let Some(tag) = mem_u32(ped as usize + 0x9c).filter(|&t| t != 0) else {
            return;
        };
        if let Some(idx) = lead_idx.filter(|&i| i < LEADS) {
            PROTECTED_ENTITY_TAGS[1 + idx].store(tag, Relaxed);
            return;
        }
        if ped == local_player() {
            PROTECTED_ENTITY_TAGS[0].store(tag, Relaxed);
            return;
        }
        if PROTECTED_ENTITY_TAGS.iter().any(|s| s.load(Relaxed) == tag) {
            return;
        }
        let slot = PROTECTED_TAG_RING_IDX.fetch_add(1, Relaxed) % 5;
        PROTECTED_ENTITY_TAGS[3 + slot].store(tag, Relaxed);
    }

    fn is_protected_entity_tag(tag: u32) -> bool {
        if tag == 0 {
            return false;
        }
        let player = local_player();
        if player >= 0x1_0000 && mem_u32(player as usize + 0x9c) == Some(tag) {
            PROTECTED_ENTITY_TAGS[0].store(tag, Relaxed);
            return true;
        }
        PROTECTED_ENTITY_TAGS.iter().any(|s| s.load(Relaxed) == tag)
    }

    fn dump_furverts_looks_once() {
        if FURVERTS_LOOK_DUMPED.load(Relaxed)
            || !is_main_thread()
            || BASE.load(Relaxed) == 0
            || !HOOKS_INSTALLED.load(Acquire)
        {
            return;
        }
        let Some(furverts) = lookup(FURVERTS_KEY) else {
            return;
        };
        let (_, count) = Lead::count_looks_for(furverts);
        if count == 0 {
            return;
        }
        if FURVERTS_LOOK_DUMPED.swap(true, std::sync::atomic::Ordering::AcqRel) {
            return;
        }
        log_line(&format!(
            "[furverts-dump] ie_polcc_m_00 (model={}, looks={count}) — inspecting MetaPed pieces vs builtin_furverts_pack:",
            furverts.number
        ));
        for idx in 0..count.min(16) {
            let (raw16, _) = look_of(furverts.number, idx);
            let id = u32::from_le_bytes([raw16[0], raw16[1], raw16[2], raw16[3]]);
            let filed = u32::from_le_bytes([raw16[4], raw16[5], raw16[6], raw16[7]]);
            let Some(pieces) = look_pieces(raw16.as_ptr() as u64) else {
                log_line(&format!(
                    "[furverts-dump]   look #{idx}: id={id:#010x} filed={filed:#010x} (look_pieces unavailable)"
                ));
                continue;
            };
            let mut summary = Vec::with_capacity(pieces.len());
            for &(item, var) in &pieces {
                let cat = item_cat_hash(0, item).unwrap_or(0);
                let tag = if KNOWN_FURVERTS_ITEMS.contains(&item) {
                    "known"
                } else {
                    "NEW"
                };
                let label = crate::names::lookup_wardrobe_item(item)
                    .map(|w| w.name)
                    .unwrap_or_default();
                if label.is_empty() {
                    summary.push(format!(
                        "{item:#010x}:{var:#010x}(cat={cat:#010x},{tag})"
                    ));
                } else {
                    summary.push(format!(
                        "{item:#010x}:{var:#010x}(cat={cat:#010x},{tag},\"{label}\")"
                    ));
                }
            }
            log_line(&format!(
                "[furverts-dump]   look #{idx}: id={id:#010x} filed={filed:#010x} pieces[{}]=[{}]",
                pieces.len(),
                summary.join(", ")
            ));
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
    type LookupMetaPedOutfit = unsafe extern "system" fn(*mut u8, u32, u32) -> *mut u8;
    type LoadLook = unsafe extern "C" fn(*mut u8, u32, *const u8, u8);
    type RequestModelAndLookAsync = unsafe extern "system" fn(
        *mut StreamReq24,
        *const u32,
        *const [u8; 12],
        *const u32,
        u8,
        u8,
        u8,
        *mut [u8; 16],
    );
    type IsStreamReqLoaded = unsafe extern "system" fn(*const StreamReq24) -> u8;
    type ResolveStreamReqLook = unsafe extern "system" fn(*const StreamReq24, *mut [u8; 12]);
    type StreamReqDtor = unsafe extern "system" fn(*mut StreamReq24);
    type OutfitRecordOf = unsafe extern "C" fn(*const u8) -> u64;
    type Dress = unsafe extern "C" fn(u64, *const u8, u8, u64, *const u8, *const u8) -> u8;

    fn default_look() -> DefaultLook {
        unsafe { std::mem::transmute(at(DEFAULT_LOOK)) }
    }
    fn load_look() -> LoadLook {
        unsafe { std::mem::transmute(at(LOAD_LOOK)) }
    }
    fn request_model_and_look_async_fn() -> RequestModelAndLookAsync {
        unsafe { std::mem::transmute(at(REQUEST_MODEL_AND_LOOK_ASYNC)) }
    }
    fn is_stream_req_loaded_fn() -> IsStreamReqLoaded {
        unsafe { std::mem::transmute(at(IS_STREAM_REQ_LOADED)) }
    }
    fn resolve_stream_req_look_fn() -> ResolveStreamReqLook {
        unsafe { std::mem::transmute(at(RESOLVE_STREAM_REQ_LOOK)) }
    }
    fn stream_req_dtor_fn() -> StreamReqDtor {
        unsafe { std::mem::transmute(at(STREAM_REQ_DTOR)) }
    }

    fn look_of(number: u32, index: usize) -> ([u8; 16], u32) {
        let mut look = [0u8; 16];
        unsafe { default_look()(look.as_mut_ptr(), number, index as u32) };
        (look, u32::from_le_bytes([look[4], look[5], look[6], look[7]]))
    }

    /// Resolves a verified clean gendered clothed look handle (`0x2fc0cbac` for Lucia,
    /// `0x303d6779` for Jason) directly via RAGE9's `LookupMetaPedOutfit` (`0x0075e940`) so we
    /// NEVER rely on broken index `0` (`0x2f6863dd` `outfit_000`) or arbitrary index `1` even when
    /// the clean outfit sits beyond `MOST_LOOKS` (`128`).
    fn lookup_clean_lead_look(record: usize, is_lucia: bool) -> Option<[u8; 16]> {
        if !is_main_thread() || record < 0x1_0000 {
            return None;
        }
        let model_id = mem_u32(record + 0x5c)?;
        let lookup_fn: LookupMetaPedOutfit = unsafe { std::mem::transmute(at(LOOKUP_METAPED_OUTFIT)) };
        let preferred = if is_lucia {
            &LUCIA_CLEAN_DEFAULT_LOOK_IDS
        } else {
            &JASON_CLEAN_DEFAULT_LOOK_IDS
        };
        for &want in preferred {
            let mut out = Sixteen([0u8; 16]);
            unsafe { lookup_fn(out.0.as_mut_ptr(), model_id, want) };
            let got_id = u32::from_le_bytes([out.0[0], out.0[1], out.0[2], out.0[3]]);
            let got_filed = u32::from_le_bytes([out.0[4], out.0[5], out.0[6], out.0[7]]);
            if got_id != 0 && got_id != BROKEN_SHARED_DEFAULT_LOOK_ID && got_filed != 0 {
                return Some(out.0);
            }
        }
        None
    }

    pub(super) fn decompose_outfit_handle_items(
        model_id: u32,
        outfit_hash: u32,
    ) -> Option<Vec<(u32, u32)>> {
        if outfit_hash == 0
            || !HOOKS_INSTALLED.load(Acquire)
            || BASE.load(Relaxed) == 0
            || !is_main_thread()
        {
            return None;
        }
        let lookup_fn: LookupMetaPedOutfit = unsafe { std::mem::transmute(at(LOOKUP_METAPED_OUTFIT)) };
        let mut candidate_models = Vec::<u32>::with_capacity(4);
        if model_id != 0 {
            candidate_models.push(model_id);
        }
        for lead in &LEAD_STATE {
            let num = lead.number.load(Acquire) as u32;
            if num != 0 && num != NO_MODEL && !candidate_models.contains(&num) {
                candidate_models.push(num);
            }
            let other_num = lead.other_number.load(Acquire) as u32;
            if other_num != 0 && other_num != NO_MODEL && !candidate_models.contains(&other_num) {
                candidate_models.push(other_num);
            }
        }
        for mid in candidate_models {
            let mut out = Sixteen([0u8; 16]);
            unsafe { lookup_fn(out.0.as_mut_ptr(), mid, outfit_hash) };
            let got_id = u32::from_le_bytes([out.0[0], out.0[1], out.0[2], out.0[3]]);
            let got_filed = u32::from_le_bytes([out.0[4], out.0[5], out.0[6], out.0[7]]);
            if got_id != 0 && got_filed != 0 {
                if let Some(pieces) = look_pieces(out.0.as_ptr() as u64)
                    && !pieces.is_empty()
                {
                    return Some(pieces);
                }
            }
        }
        None
    }

    #[inline]
    fn is_main_thread() -> bool {
        let main = MAIN_TID.load(Relaxed);
        main != 0 && unsafe { GetCurrentThreadId() } == main
    }

    fn is_look_record_alive(look_ptr: usize) -> bool {
        if look_ptr < 0x1_0000 || BASE.load(Relaxed) == 0 || !is_main_thread() {
            return false;
        }
        let mut call_look = Sixteen([0u8; 16]);
        if !mem_bytes(look_ptr, &mut call_look.0[..12]) {
            return false;
        }
        let record_of_fn: OutfitRecordOf = unsafe { std::mem::transmute(at(OUTFIT_RECORD_OF)) };
        let record = unsafe { record_of_fn(call_look.0.as_ptr()) } as usize;
        record >= 0x1_0000 && mem_u64(record + 0x3d8).is_some()
    }

    fn look_ready_lod(look_ptr: usize) -> Option<(u8, u8)> {
        if look_ptr < 0x1_0000 || BASE.load(Relaxed) == 0 || !is_main_thread() {
            return None;
        }
        let mut call_look = Sixteen([0u8; 16]);
        if !mem_bytes(look_ptr, &mut call_look.0[..12]) {
            return None;
        }
        let record_of_fn: OutfitRecordOf = unsafe { std::mem::transmute(at(OUTFIT_RECORD_OF)) };
        let record = unsafe { record_of_fn(call_look.0.as_ptr()) } as usize;
        if record < 0x1_0000 || mem_u64(record + 0x3d8).is_none() {
            return None;
        }
        let lod_flags = mem_u8(record + OUTFIT_RECORD_LOD_OFF).unwrap_or(0);
        let valid_lod = crate::hook::adjust_appearance_lod_mask(call_look.0[10], lod_flags)?;
        Some((valid_lod, lod_flags))
    }

    /// Cleanly destroys a `Box<StreamReq24>` via RAGE9's `stream_req_dtor` (`0x05da07d0`),
    /// releasing its streaming refcounts so swapping 50+ characters never saturates RAGE9's pool!
    fn release_stream_req(req_opt: &mut Option<Box<StreamReq24>>) {
        if let Some(mut boxed) = req_opt.take()
            && is_main_thread()
            && BASE.load(Relaxed) != 0
        {
            unsafe { stream_req_dtor_fn()(boxed.as_mut() as *mut StreamReq24) };
        }
    }

    /// Schedules an outgoing `StreamReq24` for deferred `stream_req_dtor` release after
    /// `STREAM_REQ_RETIRE_DELAY_MS` so RAGE9 finishes transitioning off the outgoing drawable first.
    fn retire_stream_req_later(st: &mut LeadStreamState, req_opt: &mut Option<Box<StreamReq24>>) {
        if let Some(boxed) = req_opt.take() {
            let retire_at = now_ms().saturating_add(STREAM_REQ_RETIRE_DELAY_MS);
            st.retiring.push((boxed, retire_at));
            while st.retiring.len() > MAX_RETIRING_STREAM_REQS {
                let (oldest, _) = st.retiring.remove(0);
                let mut opt = Some(oldest);
                release_stream_req(&mut opt);
            }
        }
    }

    /// Drains any retired `StreamReq24` entries whose grace period has elapsed (main thread only).
    fn drain_retired_stream_reqs(st: &mut LeadStreamState, force_all: bool) {
        if !is_main_thread() || st.retiring.is_empty() {
            return;
        }
        let now = now_ms();
        let mut i = 0;
        while i < st.retiring.len() {
            if force_all || now >= st.retiring[i].1 {
                let (req, _) = st.retiring.remove(i);
                let mut opt = Some(req);
                release_stream_req(&mut opt);
            } else {
                i += 1;
            }
        }
    }

    /// Enqueues a managed, non-blocking `StreamReq24` for `(model_id, raw_look)` preserving the
    /// outfit's real valid resident LOD bitmask (masked against `OUTFIT_RECORD_LOD_OFF`, at least
    /// LOD0 `0x01`) so distant/vehicle LOD transitions on multi-LOD story NPCs (e.g. Raul `0x0f`)
    /// never trip RAGE9's MetaPed variation streaming assert (`0x80000003`)!
    fn enqueue_stream_req(model_id: u32, raw_look: [u8; 12]) -> Box<StreamReq24> {
        let mut req = Box::new(StreamReq24 {
            hdr_u16: 0,
            pad_02: 0,
            model_id,
            look: raw_look,
            flags_14: [0, 1, 0, 0],
        });
        let record_of_fn: OutfitRecordOf = unsafe { std::mem::transmute(at(OUTFIT_RECORD_OF)) };
        let rec = unsafe { record_of_fn(raw_look.as_ptr()) } as usize;
        let rec_lod = (rec >= 0x1_0000)
            .then(|| mem_u8(rec + OUTFIT_RECORD_LOD_OFF))
            .flatten()
            .unwrap_or(1);
        let safe_lod = crate::hook::adjust_appearance_lod_mask(raw_look[10], rec_lod).unwrap_or(1);
        req.look[10] = safe_lod;
        let look_arg = req.look;
        let zero_u32: u32 = 0;
        let mut out_16 = Sixteen([0u8; 16]);
        unsafe {
            request_model_and_look_async_fn()(
                req.as_mut() as *mut StreamReq24,
                &model_id as *const u32,
                &look_arg as *const [u8; 12],
                &zero_u32 as *const u32,
                1,
                1,
                1,
                &mut out_16.0 as *mut [u8; 16],
            );
        }
        req
    }

    /// Main-thread-only `LOAD_LOOK` wrapper used ONLY for session-boot (`CREATE_PLAYER` /
    /// `ready_early_safe` / `stand_in_files`). Uses a short 2 s cooldown on identical back-to-back
    /// `(number, id, filed)` calls instead of a permanent session blocker so re-picks NEVER starve!
    fn ask_files_boot(number: u32, look: usize) -> bool {
        if !is_main_thread() || look < 0x1_0000 || number == NO_MODEL {
            return false;
        }
        let mut key12 = [0u8; 12];
        if !mem_bytes(look, &mut key12) {
            return false;
        }
        // Never invoke stock RPF loader `LOAD_LOOK` (`0x05ba_fa20`) on dynamically composed
        // `c.request` handles (`kind == 3`): `c.request` already streams them, and `LOAD_LOOK`
        // asserts (`0x80000003` at `larp-image+0x9d9c1f`) when given a composed handle!
        if (key12[8] & 0x0f) == 3 {
            return false;
        }
        let id = u32::from_le_bytes([key12[0], key12[1], key12[2], key12[3]]);
        let filed = u32::from_le_bytes([key12[4], key12[5], key12[6], key12[7]]);
        let now = Instant::now();
        if let Ok(mut last) = LAST_LOAD_LOOK.lock() {
            if let Some((ln, li, lf, when)) = *last
                && ln == number
                && li == id
                && lf == filed
                && now.duration_since(when) < Duration::from_millis(2000)
            {
                return true;
            }
            *last = Some((number, id, filed, now));
        }
        let out: &'static mut [u8; 0x40] = Box::leak(Box::new([0u8; 0x40]));
        unsafe { load_look()(out.as_mut_ptr(), number, look as *const u8, 1) };
        true
    }

    impl Lead {
        fn known(&self) -> bool {
            if self.record.load(Acquire) != 0 {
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
            if self.record.load(Acquire) == 0 {
                // Pick a verified clean, properly gendered clothed outfit for `own_look` via direct
                // `LookupMetaPedOutfit` FIRST (guaranteed `0x2fc0cbac` for Lucia, `0x303d6779` for
                // Jason) instead of blind index `0` (`0x2f6863dd` outfit_000, which dresses Lucia
                // in Jason's male white T-shirt + camo shorts with breasts clipping through!).
                let raw_own = lookup_clean_lead_look(own.record, self.index == 0).unwrap_or_else(|| {
                    let (_, own_count) = Self::count_looks_for(own);
                    let clean_idx = if own_count > 1 {
                        let mut ids = Vec::with_capacity(own_count);
                        for idx in 0..own_count {
                            let (raw, _) = look_of(own.number, idx);
                            ids.push(u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]));
                        }
                        pick_clean_lead_look_index(&ids, self.index == 0)
                    } else {
                        0
                    };
                    look_of(own.number, clean_idx).0
                });
                let own_id = u32::from_le_bytes([raw_own[0], raw_own[1], raw_own[2], raw_own[3]]);
                log_line(&format!(
                    "{} own_look initialized cleanly: outfit={own_id:#010x} (model {})",
                    self.name, own.number
                ));
                let look: &'static mut [u8; 16] = Box::leak(Box::new(raw_own));
                self.own_look.store(look.as_ptr() as usize, Release);
                self.number.store(own.number as usize, Release);
                self.record.store(own.record, Release);
            }
            self.busy.store(false, Relaxed);
            true
        }

        /// Pure read-only check safe to call from ANY hook (`APPLY_OUTFIT`, `BUILD_PED`, worker
        /// threads). Keeps protecting the ped with the currently-published `self.look` even while
        /// the user is switching to a different character during debounce / async `StreamReq24`
        /// streaming, so the ped NEVER flashes back to Lucia or hits the revert guard mid-swap!
        fn is_ready_to_wear(&self) -> bool {
            let key = character(self.index).key;
            key != 0
                && !restore()
                && self.record.load(Acquire) != 0
                && self.other.load(Acquire) != 0
                && self.status.load(Acquire) == READY
                && self.look.load(Acquire) != 0
        }

        /// Returns the 16B handle whose RPF files the active look requires (`skin_files` for
        /// Vicki's composed Base Skin, or `look` for regular character outfits).
        fn files_look(&self) -> usize {
            if self.skin_worn.load(Acquire) {
                let sf = self.skin_files.load(Acquire);
                if sf != 0 {
                    return sf;
                }
            }
            self.look.load(Acquire)
        }

        /// Counts native story looks for `other` (`0..MOST_LOOKS`).
        fn count_looks_for(other: Model) -> (u32, usize) {
            let filed = mem_u32(other.record + RECORD_WARDROBE).unwrap_or(0);
            let mut count = 0;
            let mut first = 0u32;
            while filed != 0 && count < MOST_LOOKS {
                let (look_bytes, under) = look_of(other.number, count);
                let id = u32::from_le_bytes([
                    look_bytes[0],
                    look_bytes[1],
                    look_bytes[2],
                    look_bytes[3],
                ]);
                if under != filed || (count > 0 && id == first) {
                    break;
                }
                if count == 0 {
                    first = id;
                }
                count += 1;
            }
            (filed, count)
        }

        /// Composes Vicki's Base Skin (Alpha 2.0): removes only `BASE_SKIN_OFF` from her last look
        /// via RAGE9's native MetaPed composer under `the_lock`, keeping `0x4ddc4266` intact so skin
        /// shading renders cleanly with zero pale-patch glitches.
        fn base_skin(&self, number: u32, count: usize, filed: u32, preloaded_files: Option<[u8; 12]>) -> Option<[u8; 16]> {
            if !is_main_thread() || count == 0 {
                return None;
            }
            let who = character(self.index).name;
            let files_12 = match preloaded_files {
                Some(b) => b,
                None => {
                    let (last, _) = look_of(number, count - 1);
                    let mut b = [0u8; 12];
                    b.copy_from_slice(&last[..12]);
                    b
                }
            };
            let files = alloc_immutable_look_slot(&files_12);
            self.skin_files.store(files, Release);
            if preloaded_files.is_none() {
                let _ = ask_files_boot(self.number.load(Acquire) as u32, files);
            }
            let Some(whole) = look_pieces(files as u64).filter(|p| !p.is_empty()) else {
                log_line(&format!(
                    "{} wears: {who}'s base skin: look {} pieces unavailable",
                    self.name,
                    count - 1
                ));
                return None;
            };
            let pieces: Pieces = whole
                .iter()
                .filter(|p| !BASE_SKIN_OFF.contains(&p.0))
                .copied()
                .collect();
            let c = composer();
            let mut out = Sixteen([0; 16]);
            let (place, blocks) = (Sixteen([0; 16]), [[0u8; 32]; 2]);
            let stale = self.skin_stale.swap(false, Relaxed);
            let mut made = false;
            unsafe {
                (c.lock)(c.the_lock);
                let mut state = self.skin_state.load(Relaxed) as u32;
                if state != 0 && stale {
                    (c.clear)(state);
                    (c.release)(state);
                    state = 0;
                }
                if state == 0 {
                    let (mut fresh, mut reused) = (0u32, 0u8);
                    (c.alloc)(&mut fresh, &mut reused, 1);
                    if fresh != 0 && fresh != u32::MAX {
                        state = fresh;
                    }
                    self.skin_state.store(state as usize, Relaxed);
                }
                if state != 0 {
                    (c.clear)(state);
                    for piece in &pieces {
                        let pair = [piece.0, piece.1];
                        (c.add)(pair.as_ptr(), state, 0, 0);
                    }
                    let entry = (c.entry_of)(state) as usize;
                    if entry >= 0x1_0000 && mem_u32(entry + 4).is_some() {
                        if mem_u32(entry + 4) == Some(0) {
                            ((entry + 4) as *mut u32).write_unaligned(filed ^ 0x5a5a_0015);
                        }
                        (c.recompute)(entry as u64);
                        (c.make)(
                            out.0.as_mut_ptr(),
                            entry as u64,
                            1,
                            place.0.as_ptr(),
                            blocks[0].as_ptr(),
                            blocks[1].as_ptr(),
                        );
                        made = out.0[..8] != [0u8; 8];
                    }
                }
                (c.unlock)(c.the_lock);
            }
            log_line(&format!(
                "{} wears: {who}'s base skin ({} -> {} pieces): {}",
                self.name,
                whole.len(),
                pieces.len(),
                if made { "composed" } else { "failed" }
            ));
            if !made {
                return None;
            }
            if let Ok(mut held) = self.wearing_pieces.lock() {
                *held = pieces;
            }
            self.skin_made.store(true, Relaxed);
            Some(out.0)
        }

        /// Rebuilds Vicki's Base Skin cleanly once per new session (old composer states expire on
        /// session reload; rebuilding prevents dangling/invisible outfit handles).
        fn skin_again(&self) {
            if !is_main_thread() || !self.skin_worn.load(Acquire) || self.skin_made.load(Relaxed) {
                return;
            }
            let key = character(self.index).key;
            if key == 0
                || restore()
                || self.other.load(Acquire) != key
                || self.status.load(Acquire) != READY
            {
                return;
            }
            let Some(other) = lookup(key) else {
                return;
            };
            self.skin_made.store(true, Relaxed);
            if let Some(made) = self.base_skin(
                other.number,
                self.looks.load(Acquire).max(1),
                self.filed.load(Acquire) as u32,
                None,
            ) {
                let mut b12 = [0u8; 12];
                b12.copy_from_slice(&made[..12]);
                let new_slot = alloc_immutable_look_slot(&b12);
                self.look.store(new_slot, Release);
            }
        }

        /// Cold session-boot preparation (`ready_early_safe` / `create_entered`): synchronously
        /// prepares the saved character's look BEFORE frame-0 `BUILD_PED` so save-load outfits
        /// never spawn as a floating T-shirt. Live in-game swaps use `start_swap_stream` instead!
        fn prepare_for_boot(&self) -> bool {
            if !is_main_thread() {
                return false;
            }
            let key = character(self.index).key;
            if key == 0 || restore() || !self.known() {
                return false;
            }
            if self.other.load(Acquire) == key && self.status.load(Acquire) == READY {
                return true;
            }
            if self.busy.swap(true, Relaxed) {
                return false;
            }
            let ok = self.take_boot_sync(key);
            self.busy.store(false, Relaxed);
            ok
        }

        /// Resolves the exact native outfit index for `char_id`, verifying pinned fursuit/costume
        /// default looks against their binary-verified `(v0, v1)` hashes from `packs.rpf@0x11cfbf000`
        /// AND skipping GTA VI's broken shared `outfit_000` (`0x2f6863dd`, male white T-shirt + camo
        /// shorts that exposes Lucia's breasts!) whenever picking `lucia` or `jason` at `asked == 0`.
        fn resolve_look_index(
            other_number: u32,
            count: usize,
            asked: usize,
            char_id: &str,
        ) -> usize {
            let clamped = asked.min(count - 1);
            if asked == 0 && matches!(char_id, "lucia" | "jason") && count > 1 {
                let mut ids = Vec::with_capacity(count);
                for i in 0..count {
                    let (cand, _) = look_of(other_number, i);
                    ids.push(u32::from_le_bytes([cand[0], cand[1], cand[2], cand[3]]));
                }
                return pick_clean_lead_look_index(&ids, char_id == "lucia");
            }
            if asked == default_look_for_id(char_id)
                && let Some((want_v0, want_v1)) = preferred_look_hashes_for_id(char_id)
            {
                let (cur, _) = look_of(other_number, clamped);
                let cur_id = u32::from_le_bytes([cur[0], cur[1], cur[2], cur[3]]);
                if cur_id == want_v0 || cur_id == want_v1 {
                    return clamped;
                }
                for i in 0..count {
                    let (cand, _) = look_of(other_number, i);
                    let cid = u32::from_le_bytes([cand[0], cand[1], cand[2], cand[3]]);
                    if cid == want_v0 || cid == want_v1 {
                        return i;
                    }
                }
            }
            clamped
        }

        fn take_boot_sync(&self, key: u64) -> bool {
            let ch = character(self.index);
            let who = ch.name;
            let Some(other) = lookup(key) else {
                self.looks.store(0, Release);
                self.status.store(NOT_FOUND, Release);
                self.other.store(key, Release);
                log_line(&format!("{} wears: {who} not found in model map", self.name));
                return false;
            };
            let (filed, count) = Self::count_looks_for(other);
            if count == 0 {
                self.looks.store(0, Release);
                self.status.store(NO_LOOKS, Release);
                self.other.store(key, Release);
                log_line(&format!("{} wears: {who} has no looks (cannot be worn)", self.name));
                return false;
            }
            let asked = look(self.index).min(count - 1 + extra_looks(self.index));
            let skin = if asked == count {
                self.base_skin(other.number, count, filed, None)
            } else {
                None
            };
            let index = if skin.is_some() {
                count
            } else {
                Self::resolve_look_index(other.number, count, asked, ch.id)
            };
            let new = skin.unwrap_or_else(|| {
                if asked == 0 && matches!(ch.id, "lucia" | "jason")
                    && let Some(clean16) = lookup_clean_lead_look(other.record, ch.id == "lucia")
                {
                    clean16
                } else {
                    look_of(other.number, index).0
                }
            });
            let mut b12 = [0u8; 12];
            b12.copy_from_slice(&new[..12]);
            let look_ptr = alloc_immutable_look_slot(&b12);
            if skin.is_none() {
                let _ = ask_files_boot(self.number.load(Acquire) as u32, look_ptr);
            }
            self.note_pieces(look_ptr);
            self.skin_worn.store(skin.is_some(), Release);
            self.skin_retry.store(0, Relaxed);
            self.filed.store(filed as usize, Release);
            self.looks.store(count, Release);
            self.other_number.store(other.number as usize, Release);
            self.other_record.store(other.record, Release);
            self.stand_in_asked.store(false, Relaxed);
            self.look.store(look_ptr, Release);
            self.status.store(READY, Release);
            self.other.store(key, Release);
            let _ = self.swapped_core_pieces();
            log_line(&format!(
                "{} wears (boot): {who} (model {}, look {index}/{count}{})",
                self.name,
                other.number,
                if skin.is_some() { " base skin" } else { "" }
            ));
            true
        }

        /// Starts a managed async `StreamReq24` swap for `key` on RAGE9's main thread.
        /// Keeps the currently visible character 100% solid while the new character streams from
        /// disk, and NEVER calls `DRESS` until `is_stream_req_loaded != 0` — eliminating mid-swap
        /// invisibility, low-poly SLOD flash, and streaming pool exhaustion across 50+ swaps!
        fn start_swap_stream(&self, key: u64) -> bool {
            if !is_main_thread() || !self.known() {
                return false;
            }
            let ch = character(self.index);
            let who = ch.name;
            let Some(other) = lookup(key) else {
                self.looks.store(0, Release);
                self.status.store(NOT_FOUND, Release);
                self.other.store(key, Release);
                log_line(&format!("{} wears: {who} not found in model map", self.name));
                return false;
            };
            let (filed, count) = Self::count_looks_for(other);
            if count == 0 {
                self.looks.store(0, Release);
                self.status.store(NO_LOOKS, Release);
                self.other.store(key, Release);
                log_line(&format!("{} wears: {who} has no looks (cannot be worn)", self.name));
                return false;
            }
            let asked = look(self.index).min(count - 1 + extra_looks(self.index));
            let want_base_skin = asked == count && extra_looks(self.index) > 0;
            let stream_index = if want_base_skin {
                count - 1
            } else {
                Self::resolve_look_index(other.number, count, asked, ch.id)
            };
            let raw16 = if !want_base_skin && asked == 0 && matches!(ch.id, "lucia" | "jason") {
                lookup_clean_lead_look(other.record, ch.id == "lucia")
                    .unwrap_or_else(|| look_of(other.number, stream_index).0)
            } else {
                look_of(other.number, stream_index).0
            };
            let mut raw12 = [0u8; 12];
            raw12.copy_from_slice(&raw16[..12]);

            // Retire any superseded pending stream cleanly (deferred 2.5 s so mid-rebuild refs never rip).
            if let Ok(mut st) = self.stream.lock() {
                if let Some(mut old_pend) = st.pending.take() {
                    let mut opt = Some(old_pend.req);
                    retire_stream_req_later(&mut st, &mut opt);
                    old_pend.ticks_left = 0;
                }
            }

            let req = enqueue_stream_req(other.number, raw12);
            if let Ok(mut st) = self.stream.lock() {
                st.pending = Some(PendingSwapStream {
                    req,
                    key,
                    char_name: who,
                    other_number: other.number,
                    other_record: other.record,
                    filed,
                    looks_count: count,
                    look_index: if want_base_skin { count } else { stream_index },
                    want_base_skin,
                    is_revert: false,
                    ticks_elapsed: 0,
                    ticks_left: 240,
                    resolved_slot: 0,
                    resolved_is_skin: false,
                    dress_retry_wait: 0,
                });
            }
            true
        }

        /// Polls any in-flight `PendingSwapStream` on the main thread and drains deferred retired
        /// `StreamReq24` entries. Allocates `LOOK_RING` AT MOST ONCE per swap, throttles `deferred`
        /// `DRESS` retries to ~4 Hz (`dress_retry_wait = 15`), and retires outgoing `active_req`
        /// after `STREAM_REQ_RETIRE_DELAY_MS` (2.5 s) so RAGE9 never tears down an active drawable!
        fn step_stream(&self) -> bool {
            if !is_main_thread() {
                return false;
            }
            let mut pend = {
                let Ok(mut st) = self.stream.try_lock() else {
                    return false;
                };
                if st.need_session_release {
                    st.need_session_release = false;
                    if let Some(old_pend) = st.pending.take() {
                        let mut opt = Some(old_pend.req);
                        release_stream_req(&mut opt);
                    }
                    release_stream_req(&mut st.active_req);
                    drain_retired_stream_reqs(&mut st, true);
                } else {
                    drain_retired_stream_reqs(&mut st, false);
                }
                let Some(p) = st.pending.take() else {
                    return false;
                };
                p
            };

            pend.ticks_elapsed = pend.ticks_elapsed.saturating_add(1);
            let loaded = pend.resolved_slot != 0
                || unsafe { is_stream_req_loaded_fn()(pend.req.as_ref() as *const StreamReq24) != 0 };
            if loaded {
                if pend.dress_retry_wait > 0 {
                    pend.dress_retry_wait -= 1;
                    pend.ticks_left = pend.ticks_left.saturating_sub(1);
                    if pend.ticks_left > 0 {
                        if let Ok(mut st) = self.stream.lock()
                            && st.pending.is_none()
                        {
                            st.pending = Some(pend);
                            return false;
                        }
                    }
                    let mut opt = Some(pend.req);
                    if let Ok(mut st) = self.stream.lock() {
                        retire_stream_req_later(&mut st, &mut opt);
                    } else {
                        release_stream_req(&mut opt);
                    }
                    return false;
                }

                if pend.is_revert {
                    let own = self.own_look.load(Acquire);
                    if own >= 0x1_0000 {
                        let _ = ask_files_boot(self.number.load(Acquire) as u32, own);
                    }
                    reset_repeat_guard();
                    let taken = own >= 0x1_0000 && self.dress_player(own, "default", true);
                    if taken || pend.ticks_left <= 1 {
                        if taken {
                            self.own_stream_loaded.store(true, Release);
                            SAVE_LOAD_BODILESS_GUARD[self.index].store(false, Release);
                            SWAPPED[self.index].store(false, Relaxed);
                            LAST_LIVE_APPLY_MS.store(now_ms().max(1), Relaxed);
                            if let Ok(mut hc) = self.healed_cache.lock() {
                                hc.clear();
                            }
                            if let Ok(mut ph) = self.pending_heal.lock() {
                                *ph = None;
                            }
                            if let Ok(mut sc) = self.swapped_core_cache.lock() {
                                *sc = None;
                            }
                            if let Ok(mut oc_live) = self.own_live_core.lock() {
                                oc_live.clear();
                            }
                            self.own_dressed_at_ms.store(now_ms().max(1), Release);
                            LAST_HEALED_FP[self.index].store(0, Release);
                            self.swapped_live_snapshot_look.store(0, Release);
                            crate::invalidate_live_outfits_cache();
                        }
                        if let Ok(mut st) = self.stream.lock() {
                            let mut opt = Some(pend.req);
                            retire_stream_req_later(&mut st, &mut opt);
                            let mut prev = st.active_req.take();
                            retire_stream_req_later(&mut st, &mut prev);
                        } else {
                            let mut opt = Some(pend.req);
                            release_stream_req(&mut opt);
                        }
                        return true;
                    }
                    pend.dress_retry_wait = 15;
                } else {
                    // Abort stale in-flight swap streams if the user already picked another
                    // character or reset back to default while this stream was loading!
                    let current_key = character(self.index).key;
                    if restore() || current_key != pend.key {
                        let mut opt = Some(pend.req);
                        if let Ok(mut st) = self.stream.lock() {
                            retire_stream_req_later(&mut st, &mut opt);
                        } else {
                            release_stream_req(&mut opt);
                        }
                        return false;
                    }
                    // Resolve look & allocate immutable `LOOK_RING` slot AT MOST ONCE per swap!
                    if pend.resolved_slot == 0 {
                        let mut resolved12 = [0u8; 12];
                        unsafe {
                            resolve_stream_req_look_fn()(
                                pend.req.as_ref() as *const StreamReq24,
                                &mut resolved12 as *mut [u8; 12],
                            );
                        }
                        if resolved12[0..4] == [0u8; 4] {
                            resolved12 = pend.req.look;
                        }
                        let mut final12 = resolved12;
                        let mut is_skin = false;
                        if pend.want_base_skin
                            && let Some(made) = self.base_skin(
                                pend.other_number,
                                pend.looks_count,
                                pend.filed,
                                Some(resolved12),
                            )
                        {
                            final12.copy_from_slice(&made[..12]);
                            is_skin = true;
                        }
                        let new_slot = alloc_immutable_look_slot(&final12);
                        self.note_pieces(new_slot);
                        pend.resolved_slot = new_slot;
                        pend.resolved_is_skin = is_skin;

                        // Publish complete metadata + immutable look pointer atomically (`Release`)
                        // BEFORE calling `dress_player` so `worn()` recognizes `new_slot` as ours!
                        self.skin_worn.store(is_skin, Release);
                        self.filed.store(pend.filed as usize, Release);
                        self.looks.store(pend.looks_count, Release);
                        self.other_number.store(pend.other_number as usize, Release);
                        self.other_record.store(pend.other_record, Release);
                        self.stand_in_asked.store(false, Relaxed);
                        self.loaded.store(true, Relaxed);
                        self.swapped_live_snapshot_look.store(0, Release);
                        self.swapped_dressed_at_ms.store(0, Release);
                        if let Ok(mut hc) = self.healed_cache.lock() {
                            hc.clear();
                        }
                        if let Ok(mut ph) = self.pending_heal.lock() {
                            *ph = None;
                        }
                        if let Ok(mut sc) = self.swapped_core_cache.lock() {
                            *sc = None;
                        }
                        self.look.store(new_slot, Release);
                        self.status.store(READY, Release);
                        self.other.store(pend.key, Release);
                        let _ = self.swapped_core_pieces();
                    }

                    reset_repeat_guard();
                    let who = pend.char_name;
                    let is_skin = pend.resolved_is_skin;
                    let what = if is_skin { "base skin" } else { who };
                    // Dress only `local_player()` directly during live character swaps so we never
                    // force-dress mid-stream mission/AnimScene world peds (their looks are routed
                    // safely through RAGE9's own `outfit_entered`/`build_entered` hooks!).
                    let taken = self.dress_player(pend.resolved_slot, what, false);
                    if taken {
                        self.swapped_dressed_at_ms.store(now_ms().max(1), Release);
                        LAST_HEALED_FP[self.index].store(0, Release);
                        SAVE_LOAD_BODILESS_GUARD[self.index].store(false, Release);
                    }
                    if taken || is_skin || pend.ticks_left <= 1 {
                        self.skin_retry.store(if is_skin && !taken { 60 } else { 0 }, Relaxed);
                        LAST_LIVE_APPLY_MS.store(now_ms().max(1), Relaxed);
                        log_line(&format!(
                            "{} wears: {who} (model {}, look {}/{}{}, streamed in {}f)",
                            self.name,
                            pend.other_number,
                            pend.look_index,
                            pend.looks_count,
                            if is_skin { " base skin" } else { "" },
                            pend.ticks_elapsed
                        ));
                        // Move PREVIOUS `active_req` into the 2.5 s deferred retirement queue so
                        // RAGE9 finishes transitioning off the outgoing drawable before freeing it!
                        if let Ok(mut st) = self.stream.lock() {
                            let mut prev = st.active_req.take();
                            retire_stream_req_later(&mut st, &mut prev);
                            st.active_req = Some(pend.req);
                        } else {
                            let mut opt = Some(pend.req);
                            release_stream_req(&mut opt);
                        }
                        crate::invalidate_live_outfits_cache();
                        return true;
                    }
                    pend.dress_retry_wait = 15;
                }
            }

            if pend.ticks_left <= 1 {
                let who = if pend.is_revert {
                    "default"
                } else {
                    character(self.index).name
                };
                log_line(&format!(
                    "{} wears: stream timeout for {who} (model {}, {}f) — kept previous look safely",
                    self.name, pend.other_number, pend.ticks_elapsed
                ));
                let mut opt = Some(pend.req);
                if let Ok(mut st) = self.stream.lock() {
                    retire_stream_req_later(&mut st, &mut opt);
                } else {
                    release_stream_req(&mut opt);
                }
                return false;
            }
            pend.ticks_left -= 1;
            if let Ok(mut st) = self.stream.lock() {
                if st.pending.is_none() {
                    st.pending = Some(pend);
                } else {
                    let mut opt = Some(pend.req);
                    retire_stream_req_later(&mut st, &mut opt);
                }
            } else {
                let mut opt = Some(pend.req);
                release_stream_req(&mut opt);
            }
            false
        }

        fn dress_ped_list(&self, targets: &[u64], look_ptr: usize, what: &str) -> bool {
            if !is_main_thread() || look_ptr < 0x1_0000 || targets.is_empty() {
                return false;
            }
            let mut call_look = Sixteen([0u8; 16]);
            if !mem_bytes(look_ptr, &mut call_look.0[..12]) {
                return false;
            }
            let (record_of_fn, dress_fn): (OutfitRecordOf, Dress) = unsafe {
                (
                    std::mem::transmute(at(OUTFIT_RECORD_OF)),
                    std::mem::transmute(at(DRESS)),
                )
            };
            let record = unsafe { record_of_fn(call_look.0.as_ptr()) } as usize;
            let Some(token) = mem_u64(record + 0x3d8).filter(|_| record >= 0x1_0000) else {
                return false;
            };
            let lod_flags = mem_u8(record + OUTFIT_RECORD_LOD_OFF).unwrap_or(0);
            let orig_lod = call_look.0[10];
            // Never tear down a visible ped to dress an outfit whose LOD0 isn't resident yet!
            let Some(valid_lod) = crate::hook::adjust_appearance_lod_mask(orig_lod, lod_flags)
            else {
                return false;
            };
            call_look.0[10] = valid_lod;
            #[repr(C, align(32))]
            struct Zero32([u8; 32]);
            let block0 = Zero32([0u8; 32]);
            let block1 = Zero32([0u8; 32]);
            let player = local_player();
            let mut all_taken = true;
            let mut world_hits = 0usize;
            for &ped in targets {
                if ped < 0x1_0000 {
                    continue;
                }
                if ped != player {
                    world_hits += 1;
                }
                let done = unsafe {
                    dress_fn(
                        ped,
                        call_look.0.as_ptr(),
                        2,
                        token,
                        block0.0.as_ptr(),
                        block1.0.as_ptr(),
                    )
                };
                if done == 0 {
                    all_taken = false;
                } else if ped == player {
                    crate::hook::schedule_external_fit_rebind(ped);
                }
            }
            let scope = if world_hits > 0 { " (incl. world ped)" } else { "" };
            log_line(&format!(
                "dress {} ({what}){scope}: {} (look_lod={valid_lod:#04x}, rec_lod={lod_flags:#04x})",
                self.name,
                if all_taken { "taken" } else { "deferred" }
            ));
            all_taken
        }

        fn dress_player(&self, look_ptr: usize, what: &str, include_world_peds: bool) -> bool {
            if !is_main_thread() || look_ptr < 0x1_0000 {
                return false;
            }
            let record_u64 = self.record.load(Acquire) as u64;
            let targets = if include_world_peds {
                find_live_lead_peds(record_u64)
            } else {
                let player = local_player();
                if player >= 0x1_0000 && mem_u64(player as usize + 0x20) == Some(record_u64) {
                    vec![player]
                } else {
                    Vec::new()
                }
            };
            if targets.is_empty() {
                return true;
            }
            self.dress_ped_list(&targets, look_ptr, what)
        }

        fn is_own_look_resident(&self, own: usize) -> bool {
            if own < 0x1_0000 || BASE.load(Relaxed) == 0 {
                return false;
            }
            if !self.own_stream_loaded.load(Acquire) {
                return false;
            }
            let record_of_fn: OutfitRecordOf = unsafe { std::mem::transmute(at(OUTFIT_RECORD_OF)) };
            let record = unsafe { record_of_fn(own as *const u8) } as usize;
            record >= 0x1_0000
                && mem_u8(record + OUTFIT_RECORD_LOD_OFF).is_some_and(|lod| (lod & 0x03) == 0x03 || lod >= 0x03)
        }

        fn request_clean_own_revert(&self) {
            LAST_UI_EDIT_MS.store(0, Relaxed);
            LAST_LIVE_APPLY_MS.store(0, Relaxed);
            PENDING_DEBOUNCE.store(false, Relaxed);
            FORCE_REAPPLY[self.index].store(true, Relaxed);
        }

        fn take_off(&self) {
            self.skin_retry.store(0, Relaxed);
            self.skin_worn.store(false, Release);
            self.loaded.store(false, Relaxed);
            self.other.store(0, Release);
            self.other_number.store(NO_MODEL as usize, Release);
            self.other_record.store(0, Release);
            self.looks.store(0, Release);
            self.filed.store(0, Release);
            self.look.store(0, Release);
            self.status.store(NOT_YET, Release);
            self.swapped_dressed_at_ms.store(0, Release);
            PENDING_SWAPPED_BODY_CHECK_AT_MS[self.index].store(0, Release);
            PENDING_SWAPPED_BODY_RECHECK_AT_MS[self.index].store(0, Release);
            PENDING_OWN_BODY_CHECK_AT_MS[self.index].store(0, Release);
            PENDING_OWN_BODY_RECHECK_AT_MS[self.index].store(0, Release);
            LAST_LIVE_BODY_HEAL_MS[self.index].store(0, Release);
            LAST_HEALED_FP[self.index].store(0, Release);
            reset_repeat_guard();
            // Keep an already-running `StreamReq24` revert alive so rapid repeated Reset All Mods
            // clicks don't abort in-flight `own_look` asset streaming mid-load!
            if let Ok(mut st) = self.stream.lock() {
                if st.pending.as_ref().is_some_and(|p| p.is_revert) {
                    return;
                }
                if let Some(old_pend) = st.pending.take() {
                    let mut opt = Some(old_pend.req);
                    retire_stream_req_later(&mut st, &mut opt);
                }
            }
            let own = self.own_look.load(Acquire);
            if !self.known() || own == 0 {
                return;
            }
            let protag_num = self.number.load(Acquire) as u32;
            let _ = ask_files_boot(protag_num, own);
            let resident = self.is_own_look_resident(own);
            if resident && self.dress_player(own, "default", true) {
                SAVE_LOAD_BODILESS_GUARD[self.index].store(false, Release);
                SWAPPED[self.index].store(false, Relaxed);
                LAST_LIVE_APPLY_MS.store(now_ms().max(1), Relaxed);
                if let Ok(mut hc) = self.healed_cache.lock() {
                    hc.clear();
                }
                if let Ok(mut ph) = self.pending_heal.lock() {
                    *ph = None;
                }
                if let Ok(mut sc) = self.swapped_core_cache.lock() {
                    *sc = None;
                }
                if let Ok(mut oc_live) = self.own_live_core.lock() {
                    oc_live.clear();
                }
                self.own_dressed_at_ms.store(now_ms().max(1), Release);
                self.swapped_live_snapshot_look.store(0, Release);
                if let Ok(mut hg) = self.protected_headgear.lock() {
                    hg.clear();
                }
                if let Ok(mut st) = self.stream.lock() {
                    let mut prev = st.active_req.take();
                    retire_stream_req_later(&mut st, &mut prev);
                }
                crate::invalidate_live_outfits_cache();
                return;
            }
            // Own default look is not yet streamed resident (`rec_lod <= 0x01` or evicted): stream it
            // asynchronously via `StreamReq24` BEFORE calling `DRESS`, keeping `active_req` alive
            // until `is_stream_req_loaded` succeeds so meshes/faces NEVER vanish!
            let mut own12 = [0u8; 12];
            if mem_bytes(own, &mut own12) {
                let req = enqueue_stream_req(protag_num, own12);
                if let Ok(mut st) = self.stream.lock() {
                    st.pending = Some(PendingSwapStream {
                        req,
                        key: 0,
                        char_name: "default",
                        other_number: protag_num,
                        other_record: self.record.load(Acquire),
                        filed: 0,
                        looks_count: 0,
                        look_index: 0,
                        want_base_skin: false,
                        is_revert: true,
                        ticks_elapsed: 0,
                        ticks_left: 240,
                        resolved_slot: 0,
                        resolved_is_skin: false,
                        dress_retry_wait: 0,
                    });
                }
            }
        }

        fn files_this_session(&self, look_ptr: u64) {
            if look_ptr == 0 || mem_u8(look_ptr as usize + 8).is_some_and(|k| (k & 0x0f) == 3) {
                return;
            }
            if self.loaded.swap(true, Relaxed) {
                return;
            }
            let files = if look_ptr as usize == self.look.load(Acquire) {
                self.files_look()
            } else {
                look_ptr as usize
            };
            if is_main_thread() {
                let _ = ask_files_boot(self.number.load(Acquire) as u32, files);
            } else {
                // Defer `LOAD_LOOK` to main thread `tick()` — never invoke on worker threads!
                self.loaded.store(false, Relaxed);
                PENDING_FILES_SYNC[self.index].store(true, Relaxed);
            }
        }

        fn swapped_effective_mp_type(&self) -> u8 {
            let native_mp = if self.index == 0 { 1u8 } else { 0u8 };
            if other_kind(self.index, character_index(self.index)) {
                1u8.saturating_sub(native_mp)
            } else {
                native_mp
            }
        }

        fn extract_core_pieces_from_look(
            &self,
            look_ptr: u64,
            mp_type: u8,
            lead_own_body: &[u32],
            cache: &Mutex<Option<(usize, Vec<(u32, (u32, u32))>)>>,
        ) -> Vec<(u32, (u32, u32))> {
            let look_key = look_ptr as usize;
            if look_key < 0x1_0000 {
                return Vec::new();
            }
            if let Ok(g) = cache.lock()
                && let Some((cached_key, ref items)) = *g
                && cached_key == look_key
            {
                return items.clone();
            }
            if !is_main_thread() {
                return Vec::new();
            }
            let Some(whole) = look_pieces(look_ptr) else {
                return Vec::new();
            };
            let mut core: Vec<(u32, (u32, u32))> = Vec::new();
            for &piece in &whole {
                let cat_opt = item_cat_hash(mp_type, piece.0);
                if let Some(cat) = cat_opt
                    && (is_core_body_cat(cat)
                        || (!lead_own_body.is_empty() && cat == crate::wardrobe::CAT_HAIR))
                {
                    if !core.iter().any(|&(_, p)| p.0 == piece.0) {
                        core.push((cat, piece));
                    }
                }
            }
            if !core.is_empty()
                && let Ok(mut g) = cache.lock()
            {
                *g = Some((look_key, core.clone()));
            }
            core
        }

        fn own_core_pieces(&self, own: u64) -> Vec<(u32, (u32, u32))> {
            let mp_type = if self.index == 0 { 1u8 } else { 0u8 };
            self.extract_core_pieces_from_look(
                own,
                mp_type,
                own_body_hashes_for_lead(self.index),
                &self.own_core_cache,
            )
        }

        fn refresh_own_snapshot_from_live_ped(&self) {
            if !is_main_thread() || self.is_ready_to_wear() {
                return;
            }
            if SAVE_LOAD_BODILESS_GUARD[self.index].load(Acquire) || swapped(self.index) {
                return;
            }
            let dressed_at = self.own_dressed_at_ms.load(Acquire);
            if dressed_at != 0 && now_ms().saturating_sub(dressed_at) < 300 {
                return;
            }
            if self
                .own_live_core
                .lock()
                .is_ok_and(|g| g.len() >= 4)
            {
                return;
            }
            let ped = local_player();
            if ped < 0x1_0000
                || mem_u64(ped as usize + 0x20) != Some(self.record.load(Acquire) as u64)
            {
                return;
            }
            let Some((core, all_pieces)) =
                crate::hook::read_live_ped_metaped_core_and_pieces(ped)
            else {
                return;
            };
            if core.len() < 12 {
                return;
            }
            let own = self.own_look.load(Acquire) as u64;
            let stock = if own >= 0x1_0000 {
                look_pieces(own).unwrap_or_default()
            } else {
                Vec::new()
            };
            let live_core_len = core.len();
            let stock_len = stock.len();
            let composer_core = extract_composer_native_core(&stock, &core, &all_pieces);
            if composer_core.len() < 4 {
                return;
            }
            let core_len = composer_core.len();
            let total_len = all_pieces.len();
            let diag_pairs: Vec<(u32, u32)> = composer_core.iter().map(|&(_, p)| p).collect();
            if let Ok(mut g) = self.own_live_core.lock() {
                *g = composer_core;
            }
            log_line(&format!(
                "own-core snapshot ({}): {core_len} composer-native core (live_core={live_core_len}, stock={stock_len}) / {total_len} total pieces",
                self.name
            ));
            if OWN_SNAP_DIAG_COUNT.fetch_add(1, Relaxed) < 3 {
                log_line(&format!(
                    "own-core items ({}): [{}]",
                    self.name,
                    format_pairs_hex(&diag_pairs)
                ));
                log_line(&format!(
                    "own-live all ({}): [{}]",
                    self.name,
                    format_pairs_hex(&all_pieces)
                ));
            }
        }

        fn refresh_swapped_snapshot_from_live_ped(&self) {
            if !is_main_thread() || !self.is_ready_to_wear() {
                return;
            }
            let look_key = self.look.load(Acquire);
            if look_key < 0x1_0000 {
                return;
            }
            if self.swapped_live_snapshot_look.load(Acquire) == look_key {
                return;
            }
            let dressed_at = self.swapped_dressed_at_ms.load(Acquire);
            if dressed_at != 0 && now_ms().saturating_sub(dressed_at) < 250 {
                return;
            }
            let ped = local_player();
            if ped < 0x1_0000
                || mem_u64(ped as usize + 0x20) != Some(self.record.load(Acquire) as u64)
            {
                return;
            }
            let Some((mut core, mut all_pieces)) =
                crate::hook::read_live_ped_metaped_core_and_pieces(ped)
            else {
                return;
            };
            if core.len() < 12 {
                return;
            }
            let files = self.files_look() as u64;
            let stock = if files >= 0x1_0000 {
                look_pieces(files).unwrap_or_default()
            } else {
                Vec::new()
            };
            if !stock.is_empty() {
                apply_stock_var_hashes(&mut core, &stock);
                for (ih, vh) in &mut all_pieces {
                    if let Some(&(_, sv)) = stock.iter().find(|&&(sih, _)| sih == *ih) {
                        *vh = sv;
                    }
                }
            }
            if character(self.index).key != self.key {
                let own_snap = self
                    .own_live_core
                    .lock()
                    .map(|g| g.clone())
                    .unwrap_or_default();
                if own_snap.len() >= 4 {
                    if looks_like_same_core_body(&own_snap, &core) {
                        return;
                    }
                } else if core
                    .iter()
                    .any(|&(_, (ih, _))| is_strict_native_lead_core(self.index, ih))
                {
                    return;
                }
            }
            let live_core_len = core.len();
            let stock_len = stock.len();
            let composer_core = extract_composer_native_core(&stock, &core, &all_pieces);
            if composer_core.len() < 4 {
                return;
            }
            let core_len = composer_core.len();
            let total_len = all_pieces.len();
            if let Ok(mut g) = self.swapped_core_cache.lock() {
                *g = Some((look_key, composer_core));
            }
            if let Ok(mut wp) = self.wearing_pieces.lock() {
                *wp = all_pieces;
            }
            self.swapped_live_snapshot_look.store(look_key, Release);
            log_line(&format!(
                "swapped-core snapshot ({}): {core_len} composer-native core (live_core={live_core_len}, stock={stock_len}) / {total_len} total pieces",
                self.name
            ));
        }

        fn swapped_core_pieces(&self) -> Vec<(u32, (u32, u32))> {
            let eff_mp = self.swapped_effective_mp_type();
            let look_now = self.look.load(Acquire) as u64;
            let from_look = self.extract_core_pieces_from_look(
                look_now,
                eff_mp,
                &[],
                &self.swapped_core_cache,
            );
            if !from_look.is_empty() {
                return from_look;
            }
            let files = self.files_look() as u64;
            if files != 0 && files != look_now {
                return self.extract_core_pieces_from_look(
                    files,
                    eff_mp,
                    &[],
                    &self.swapped_core_cache,
                );
            }
            Vec::new()
        }

        fn sync_protected_headgear_from_decoded(
            &self,
            pieces: &[(u32, u32)],
            decoded: &[(Option<u32>, u32)],
        ) {
            if let Ok(mut hg) = self.protected_headgear.lock() {
                for (&(item, var), &(cat_opt, _)) in pieces.iter().zip(decoded.iter()) {
                    if let Some(cat) = cat_opt
                        && is_protected_cutscene_mask_cat(cat)
                    {
                        if let Some(slot) = hg.iter_mut().find(|e| e.0 == cat) {
                            *slot = (cat, item, var);
                        } else {
                            hg.push((cat, item, var));
                        }
                    }
                }
            }
        }

        fn sync_protected_headgear_from_pieces(&self, pieces: &[(u32, u32)]) {
            let mp_type = if self.is_ready_to_wear() {
                self.swapped_effective_mp_type()
            } else if self.index == 0 {
                1u8
            } else {
                0u8
            };
            let decoded: Vec<(Option<u32>, u32)> = pieces
                .iter()
                .map(|&(item, _)| (item_cat_hash(mp_type, item), item))
                .collect();
            self.sync_protected_headgear_from_decoded(pieces, &decoded);
        }

        fn try_heal_swapped_native_body(
            &self,
            id: u32,
            filed: u32,
            pieces: &[(u32, u32)],
            incoming_had_native_body: bool,
            tag: &str,
        ) -> Option<u64> {
            if !is_main_thread() {
                return None;
            }
            let swapped_core = self.swapped_core_pieces();
            if swapped_core.is_empty() {
                return None;
            }
            let eff_mp = self.swapped_effective_mp_type();
            let decoded: Vec<(Option<u32>, u32)> = pieces
                .iter()
                .map(|&(item, _)| (item_cat_hash(eff_mp, item), item))
                .collect();
            let (merged, core_added_len) = build_healed_swapped_custom_pieces_with_core_len(
                self.index,
                &swapped_core,
                pieces,
                &decoded,
                incoming_had_native_body,
            );
            let slot = self.compose_merged_look_with_cache(
                id,
                filed,
                &merged,
                tag,
                core_added_len,
                0,
            )? as u64;
            Some(slot)
        }

        fn pending_heal_raw_fp(&self) -> Option<u32> {
            self.pending_heal
                .try_lock()
                .ok()
                .and_then(|g| g.map(|p| p.raw_fp))
        }

        fn queue_or_dress_healed_look(
            &self,
            slot: usize,
            in_id: u32,
            in_filed: u32,
            raw_fp: u32,
            ped_hint: u64,
            what: &'static str,
            was_swapped: bool,
        ) -> bool {
            if !is_main_thread() || slot < 0x1_0000 {
                return false;
            }
            let record_u64 = self.record.load(Acquire) as u64;
            let live_peds = find_live_lead_peds(record_u64);
            let mut targets = Vec::new();
            if ped_hint >= 0x1_0000 && live_peds.contains(&ped_hint) {
                targets.push(ped_hint);
            }
            if !live_peds.is_empty() {
                let swapped_core = if was_swapped {
                    self.swapped_core_pieces()
                } else {
                    Vec::new()
                };
                let own_live = if !was_swapped {
                    self.own_live_core
                        .lock()
                        .map(|g| g.clone())
                        .unwrap_or_default()
                } else {
                    Vec::new()
                };
                let mp_type = if was_swapped {
                    self.swapped_effective_mp_type()
                } else if self.index == 0 {
                    1u8
                } else {
                    0u8
                };
                for ped in live_peds {
                    if targets.contains(&ped) {
                        continue;
                    }
                    if ped_hint == 0 {
                        targets.push(ped);
                        continue;
                    }
                    if let Some((_, all_pieces)) =
                        crate::hook::read_live_ped_metaped_core_and_pieces(ped)
                    {
                        let decoded: Vec<(Option<u32>, u32)> = all_pieces
                            .iter()
                            .map(|&(item, _)| (item_cat_hash(mp_type, item), item))
                            .collect();
                        let need = if was_swapped {
                            needs_swapped_body_heal(self.index, &swapped_core, &all_pieces, &decoded)
                                .0
                        } else {
                            needs_own_live_body_heal(&own_live, &all_pieces, &decoded)
                        };
                        if need {
                            targets.push(ped);
                        }
                    }
                }
            }
            if let Some((valid_lod, rec_lod)) = look_ready_lod(slot) {
                if targets.is_empty() {
                    if let Ok(mut ph) = self.pending_heal.lock() {
                        *ph = None;
                    }
                    return true;
                }
                if self.dress_ped_list(&targets, slot, what) {
                    let cur = now_ms().max(1);
                    LAST_LIVE_BODY_HEAL_MS[self.index].store(cur, Release);
                    if raw_fp != 0 {
                        LAST_HEALED_FP[self.index].store(raw_fp, Release);
                    }
                    if was_swapped {
                        PENDING_SWAPPED_BODY_RECHECK_AT_MS[self.index].store(0, Release);
                    } else {
                        PENDING_OWN_BODY_RECHECK_AT_MS[self.index].store(0, Release);
                    }
                    if let Ok(mut ph) = self.pending_heal.lock() {
                        *ph = None;
                    }
                    let _ = (valid_lod, rec_lod);
                    return true;
                }
            }
            // Composed `c.request` handles are already queued for streaming by RAGE9's composer;
            // never pass them to `LOAD_LOOK` (`ask_files_boot`).
            let files_asked = true;
            let now = now_ms().max(1);
            if let Ok(mut ph) = self.pending_heal.lock() {
                *ph = Some(PendingHealedDress {
                    slot,
                    in_id,
                    in_filed,
                    raw_fp,
                    ped_hint,
                    what,
                    was_swapped,
                    created_at_ms: now,
                    ticks_elapsed: 0,
                    ticks_left: 240,
                    retry_wait: 0,
                    files_asked,
                });
            }
            let n = PENDING_HEAL_LOG_COUNT.fetch_add(1, Relaxed) + 1;
            if n <= 8 || n % 50 == 0 {
                let rec_lod_str = if let Some((_, rl)) = look_ready_lod(slot) {
                    format!("{rl:#04x}")
                } else {
                    "not-ready".to_string()
                };
                log_line(&format!(
                    "auto-heal streaming ({what}): {} {in_id:#010x}:{in_filed:#010x} ped={ped_hint:#x} targets={} rec_lod={rec_lod_str}",
                    self.name,
                    targets.len()
                ));
            }
            false
        }

        fn step_pending_heal(&self) -> bool {
            if !is_main_thread() {
                return false;
            }
            let mut pend = {
                let Ok(mut g) = self.pending_heal.try_lock() else {
                    return false;
                };
                let Some(p) = g.take() else {
                    return false;
                };
                p
            };
            if pend.was_swapped != self.is_ready_to_wear() || (pend.was_swapped && restore()) {
                return false;
            }
            pend.ticks_elapsed = pend.ticks_elapsed.saturating_add(1);
            if pend.retry_wait > 0 {
                pend.retry_wait -= 1;
                pend.ticks_left = pend.ticks_left.saturating_sub(1);
                if pend.ticks_left > 0
                    && let Ok(mut g) = self.pending_heal.lock()
                    && g.is_none()
                {
                    *g = Some(pend);
                }
                return false;
            }
            if let Some((valid_lod, rec_lod)) = look_ready_lod(pend.slot) {
                let record_u64 = self.record.load(Acquire) as u64;
                let live_peds = find_live_lead_peds(record_u64);
                let swapped_core = if pend.was_swapped {
                    self.swapped_core_pieces()
                } else {
                    Vec::new()
                };
                let own_live = if !pend.was_swapped {
                    self.own_live_core
                        .lock()
                        .map(|g| g.clone())
                        .unwrap_or_default()
                } else {
                    Vec::new()
                };
                let mp_type = if pend.was_swapped {
                    self.swapped_effective_mp_type()
                } else if self.index == 0 {
                    1u8
                } else {
                    0u8
                };
                let mut targets = Vec::new();
                for ped in &live_peds {
                    let Some((_, all_pieces)) =
                        crate::hook::read_live_ped_metaped_core_and_pieces(*ped)
                    else {
                        continue;
                    };
                    let decoded: Vec<(Option<u32>, u32)> = all_pieces
                        .iter()
                        .map(|&(item, _)| (item_cat_hash(mp_type, item), item))
                        .collect();
                    let need = if pend.was_swapped {
                        needs_swapped_body_heal(self.index, &swapped_core, &all_pieces, &decoded).0
                    } else {
                        needs_own_live_body_heal(&own_live, &all_pieces, &decoded)
                    };
                    if need {
                        if pend.raw_fp != 0
                            && *ped == pend.ped_hint
                            && pieces_fingerprint(&all_pieces) != pend.raw_fp
                        {
                            // Player switched to a newer garment while streaming: drop stale heal!
                            return false;
                        }
                        targets.push(*ped);
                    }
                }
                if targets.is_empty()
                    && pend.raw_fp == 0
                    && pend.ped_hint != 0
                    && live_peds.contains(&pend.ped_hint)
                    && pend.ticks_elapsed <= 30
                {
                    targets.push(pend.ped_hint);
                }
                if targets.is_empty() {
                    return false;
                }
                if self.dress_ped_list(&targets, pend.slot, pend.what) {
                    let cur = now_ms().max(1);
                    LAST_LIVE_BODY_HEAL_MS[self.index].store(cur, Release);
                    if pend.raw_fp != 0 {
                        LAST_HEALED_FP[self.index].store(pend.raw_fp, Release);
                    }
                    if pend.was_swapped {
                        PENDING_SWAPPED_BODY_RECHECK_AT_MS[self.index].store(0, Release);
                    } else {
                        PENDING_OWN_BODY_RECHECK_AT_MS[self.index].store(0, Release);
                    }
                    log_line(&format!(
                        "auto-heal applied ({}) after {}f ({}ms): {} ped(s), look_lod={valid_lod:#04x}, rec_lod={rec_lod:#04x}",
                        pend.what,
                        pend.ticks_elapsed,
                        cur.saturating_sub(pend.created_at_ms),
                        targets.len()
                    ));
                    return true;
                }
                if pend.ticks_left > 1 {
                    pend.retry_wait = 4;
                    pend.ticks_left -= 1;
                    if let Ok(mut g) = self.pending_heal.lock()
                        && g.is_none()
                    {
                        *g = Some(pend);
                    }
                }
                return false;
            }
            if !pend.files_asked {
                pend.files_asked = true;
            }
            if pend.ticks_left <= 1 {
                let mut call_look = Sixteen([0u8; 16]);
                let orig_lod = if mem_bytes(pend.slot, &mut call_look.0[..12]) {
                    call_look.0[10]
                } else {
                    0
                };
                let record_of_fn: OutfitRecordOf =
                    unsafe { std::mem::transmute(at(OUTFIT_RECORD_OF)) };
                let rec = unsafe { record_of_fn(call_look.0.as_ptr()) } as usize;
                let rec_lod = if rec >= 0x1_0000 {
                    mem_u8(rec + OUTFIT_RECORD_LOD_OFF).unwrap_or(0)
                } else {
                    0
                };
                log_line(&format!(
                    "auto-heal stream timeout ({}): {} {}f rec={rec:#x} rec_lod={rec_lod:#04x} orig_lod={orig_lod:#04x}",
                    pend.what, self.name, pend.ticks_elapsed
                ));
                return false;
            }
            pend.ticks_left -= 1;
            if let Ok(mut g) = self.pending_heal.lock()
                && g.is_none()
            {
                *g = Some(pend);
            }
            false
        }

        fn compose_merged_look_with_cache(
            &self,
            in_id: u32,
            in_filed: u32,
            merged: &[(u32, u32)],
            tag: &str,
            prepend_len: usize,
            headgear_len: usize,
        ) -> Option<usize> {
            if !is_main_thread() || BASE.load(Relaxed) == 0 || merged.is_empty() {
                return None;
            }
            let stale = self.healed_stale.swap(false, Relaxed);
            if !stale
                && let Ok(hc) = self.healed_cache.lock()
                && let Some(hit) = hc.iter().find(|e| e.in_id == in_id && e.in_filed == in_filed)
                && is_look_record_alive(hit.out_slot)
            {
                return Some(hit.out_slot);
            }
            let c = composer();
            let mut out = Sixteen([0; 16]);
            let (place, blocks) = (Sixteen([0; 16]), [[0u8; 32]; 2]);
            let mut made = false;
            let mut req_ok = false;
            let mut clothes_ok = false;
            let mut add_ok = 0usize;
            let mut entry_count = 0usize;
            let mut core_in_entry = 0usize;
            let pre_clear: Option<u32> = None;
            let mut post_clear: Option<u32> = None;
            let mut reused = 0u8;
            let used_state;
            let mut rejected: Vec<(u32, u32)> = Vec::new();
            let mut entry_pairs: Vec<(u32, u32)> = Vec::new();
            let check_core = prepend_len.min(merged.len());
            if stale {
                if let Ok(mut hc) = self.healed_cache.lock() {
                    hc.clear();
                }
                if let Ok(mut ph) = self.pending_heal.lock() {
                    *ph = None;
                }
            }
            unsafe {
                (c.lock)(c.the_lock);
                if stale
                    && let Ok(mut states) = self.healed_states.lock()
                {
                    for old in states.drain(..) {
                        if old != 0 {
                            (c.clear)(old);
                            (c.release)(old);
                        }
                    }
                }
                let mut state = 0u32;
                let mut fresh = 0u32;
                (c.alloc)(&mut fresh, &mut reused, 1);
                if fresh != 0 && fresh != u32::MAX && (fresh & 0xffff) != 0xffff {
                    state = fresh;
                    (c.clear)(state);
                    let entry_fresh = (c.entry_of)(state) as usize;
                    post_clear = if entry_fresh >= 0x1_0000 {
                        mem_u32(entry_fresh + 0x4c)
                    } else {
                        None
                    };
                    if post_clear != Some(0) {
                        let mut dirty_pairs = Vec::new();
                        if entry_fresh >= 0x1_0000
                            && let (Some(dc), Some(dp)) =
                                (post_clear, mem_u64(entry_fresh + 0x50))
                            && dp >= 0x1_0000
                        {
                            for k in 0..(dc as usize).min(128) {
                                if let (Some(ih), Some(vh)) = (
                                    mem_u32(dp as usize + k * 8),
                                    mem_u32(dp as usize + k * 8 + 4),
                                ) {
                                    dirty_pairs.push((ih, vh));
                                }
                            }
                        }
                        log_line(&format!(
                            "composer-state DIRTY ({tag}): fresh state={state} reused={reused} post_clear={post_clear:?} dirty[{}]=[{}] — releasing & aborting",
                            dirty_pairs.len(),
                            format_pairs_hex(&dirty_pairs)
                        ));
                        (c.release)(state);
                        state = 0;
                    }
                }
                used_state = state;
                let mut valid = false;
                if state != 0 {
                    for piece in merged {
                        let v0 = if piece.1 != 0 {
                            piece.1
                        } else {
                            METAPED_DEFAULT_VAR
                        };
                        let pair = [piece.0, v0];
                        if (c.add)(pair.as_ptr(), state, 0, 0) != 0 {
                            add_ok += 1;
                        } else if v0 != METAPED_DEFAULT_VAR {
                            let fallback = [piece.0, METAPED_DEFAULT_VAR];
                            if (c.add)(fallback.as_ptr(), state, 0, 0) != 0 {
                                add_ok += 1;
                            } else {
                                rejected.push((piece.0, v0));
                            }
                        } else {
                            rejected.push((piece.0, v0));
                        }
                    }
                    let entry = (c.entry_of)(state) as usize;
                    if entry >= 0x1_0000 && mem_u32(entry + 4).is_some() {
                        entry_count = mem_u32(entry + 0x4c).unwrap_or(0) as usize;
                        let pairs_ptr = mem_u64(entry + 0x50).unwrap_or(0) as usize;
                        if pairs_ptr >= 0x1_0000 {
                            let core_slice = &merged[..check_core];
                            for k in 0..entry_count.min(128) {
                                if let Some(eh) = mem_u32(pairs_ptr + k * 8) {
                                    let ev = mem_u32(pairs_ptr + k * 8 + 4).unwrap_or(0);
                                    entry_pairs.push((eh, ev));
                                    if check_core > 0
                                        && core_slice.iter().any(|&(cih, _)| cih == eh)
                                    {
                                        core_in_entry += 1;
                                    }
                                }
                            }
                        }
                        clothes_ok = composer_preserved_clothes(&entry_pairs, merged, check_core);
                        valid = add_ok > 0
                            && composer_accept_result_valid(
                                entry_count,
                                merged.len(),
                                check_core,
                                core_in_entry,
                            )
                            && clothes_ok;
                    }
                }
                if valid {
                    (c.unlock)(c.the_lock);
                    req_ok = (c.request)(state, 6, blocks[0].as_ptr(), blocks[1].as_ptr()) != 0;
                    (c.lock)(c.the_lock);
                    let entry = (c.entry_of)(state) as usize;
                    if req_ok && entry >= 0x1_0000 {
                        let _ = mem_bytes(entry, &mut out.0[..12]);
                    }
                    if (!req_ok || out.0[..8] == [0u8; 8])
                        && entry >= 0x1_0000
                        && mem_u32(entry + 4).is_some()
                    {
                        ((entry + 4) as *mut u32)
                            .write_unaligned((in_filed ^ 0x5a5a_0027).max(1));
                        (c.recompute)(entry as u64);
                        (c.make)(
                            out.0.as_mut_ptr(),
                            entry as u64,
                            1,
                            place.0.as_ptr(),
                            blocks[0].as_ptr(),
                            blocks[1].as_ptr(),
                        );
                    }
                    let out_id = u32::from_le_bytes([out.0[0], out.0[1], out.0[2], out.0[3]]);
                    let out_filed = u32::from_le_bytes([out.0[4], out.0[5], out.0[6], out.0[7]]);
                    made = out.0[..8] != [0u8; 8]
                        && !(out_id == 0xa9b3_5519 && out_filed == 0xb138_004a);
                }
                if state != 0 {
                    if made {
                        if let Ok(mut states) = self.healed_states.lock() {
                            if let Some(old) = evict_oldest_state_if_full(&mut states, MAX_HEALED_STATES)
                                && old != 0
                            {
                                (c.clear)(old);
                                (c.release)(old);
                            }
                            states.push(state);
                        } else {
                            (c.clear)(state);
                            (c.release)(state);
                        }
                    } else {
                        (c.clear)(state);
                        (c.release)(state);
                    }
                }
                (c.unlock)(c.the_lock);
            }
            if HEAL_DIAG_COUNT.fetch_add(1, Relaxed) < 6 {
                log_line(&format!(
                    "heal-diag ({tag}): state={used_state} reused={reused} pre_clear={pre_clear:?} post_clear={post_clear:?} entry={entry_count}/{} core_in={core_in_entry}/{check_core} add_ok={add_ok} clothes_ok={clothes_ok} req_ok={req_ok}",
                    merged.len()
                ));
                log_line(&format!(
                    "heal-diag merged[{}]: [{}]",
                    merged.len(),
                    format_pairs_hex(merged)
                ));
                log_line(&format!(
                    "heal-diag rejected[{}]: [{}]",
                    rejected.len(),
                    format_pairs_hex(&rejected)
                ));
                log_line(&format!(
                    "heal-diag entry[{}]: [{}]",
                    entry_pairs.len(),
                    format_pairs_hex(&entry_pairs)
                ));
            }
            if !made {
                log_line(&format!(
                    "auto-heal ({tag}) ABORTED: {} state={used_state} post_clear={post_clear:?} accepted={entry_count}/{} (core_in={core_in_entry}/{check_core}, add_ok={add_ok}, clothes_ok={clothes_ok}, req_ok={req_ok}) — refusing invisible/nude dress",
                    self.name,
                    merged.len()
                ));
                return None;
            }
            let out_id = u32::from_le_bytes([out.0[0], out.0[1], out.0[2], out.0[3]]);
            let out_filed = u32::from_le_bytes([out.0[4], out.0[5], out.0[6], out.0[7]]);
            let mut b12 = [0u8; 12];
            b12.copy_from_slice(&out.0[..12]);
            let slot = alloc_immutable_look_slot(&b12);
            if let Ok(mut hc) = self.healed_cache.lock() {
                hc.retain(|e| !(e.in_id == in_id && e.in_filed == in_filed));
                if hc.len() >= 16 {
                    hc.remove(0);
                }
                hc.push(HealedLookCache {
                    in_id,
                    in_filed,
                    out_id,
                    out_filed,
                    out_slot: slot,
                });
            }
            log_line(&format!(
                "auto-heal ({tag}): {} {in_id:#010x}:{in_filed:#010x} (+core={prepend_len}, +head={headgear_len}, accepted={entry_count}/{} (core_in={core_in_entry}/{check_core}, add_ok={add_ok})) -> {out_id:#010x}:{out_filed:#010x}",
                self.name,
                merged.len(),
            ));
            Some(slot)
        }

        fn compose_patched_look(
            &self,
            in_id: u32,
            in_filed: u32,
            own_core: &[(u32, (u32, u32))],
            base_pieces: &[(u32, u32)],
            base_decoded: &[(Option<u32>, u32)],
            prepend_core: &[(u32, u32)],
            append_headgear: &[(u32, u32)],
            tag: &str,
        ) -> Option<usize> {
            let merged = build_healed_look_pieces(
                self.index,
                own_core,
                base_pieces,
                base_decoded,
                prepend_core,
                append_headgear,
            );
            self.compose_merged_look_with_cache(
                in_id,
                in_filed,
                &merged,
                tag,
                prepend_core.len(),
                append_headgear.len(),
            )
        }

        fn allow_fursuit_on_unswapped(&self) -> bool {
            let crowd_player = FURSUIT_PLAYER_PROTECT.load(Acquire)
                && (crate::hook::active_loop_mask_ex() & crate::hook::LOOP_EX_BURKA_MODE) != 0;
            is_m0_wardrobe_bypass_active()
                || has_active_fursuit_swap()
                || crowd_player
                || CUSTOM_DRESSED[self.index].load(Acquire)
        }

        fn worn(&self, appearance: u64) -> Option<u64> {
            self.worn_for_ped(0, appearance)
        }

        fn worn_for_ped(&self, ped_hint: u64, appearance: u64) -> Option<u64> {
            if appearance < 0x1_0000 {
                return None;
            }
            let id = mem_u32(appearance as usize)?;
            let filed = mem_u32(appearance as usize + 4)?;
            let composed = mem_u8(appearance as usize + 8).is_some_and(|k| k & 0xf == 3);
            if !self.is_ready_to_wear() {
                if let Ok(hc) = self.healed_cache.lock() {
                    if hc.iter().any(|e| e.out_id == id && e.out_filed == filed) {
                        return None;
                    }
                    if let Some(hit) = hc.iter().find(|e| e.in_id == id && e.in_filed == filed) {
                        let out_slot = hit.out_slot;
                        drop(hc);
                        if look_ready_lod(out_slot).is_some() {
                            return Some(out_slot as u64);
                        }
                        if is_main_thread() && is_look_record_alive(out_slot) {
                            let _ = self.queue_or_dress_healed_look(
                                out_slot,
                                id,
                                filed,
                                0,
                                ped_hint,
                                "cached-own-heal",
                                false,
                            );
                        }
                        return None;
                    }
                }
                let shield_on = cutscene_mask_shield_on();
                let m0_bypass = is_m0_wardrobe_bypass_active();
                let own = self.own_look.load(Acquire) as u64;
                if !composed {
                    let bodiless_guard = SAVE_LOAD_BODILESS_GUARD[self.index].load(Acquire);
                    if !m0_bypass && !bodiless_guard {
                        let t = now_ms();
                        PENDING_OWN_BODY_CHECK_AT_MS[self.index]
                            .store(t.saturating_add(40), Release);
                        PENDING_OWN_BODY_RECHECK_AT_MS[self.index]
                            .store(t.saturating_add(350), Release);
                    }
                    if m0_bypass || !shield_on {
                        return None;
                    }
                    let tracked_head = self
                        .protected_headgear
                        .lock()
                        .map(|g| g.clone())
                        .unwrap_or_default();
                    if tracked_head.is_empty() {
                        return None;
                    }
                    if own != 0
                        && mem_u32(own as usize) == Some(id)
                        && mem_u32(own as usize + 4) == Some(filed)
                    {
                        return None;
                    }
                    if let Some(pieces) = look_pieces(appearance)
                        && !pieces.is_empty()
                    {
                        let mp_type = if self.index == 0 { 1u8 } else { 0u8 };
                        let decoded: Vec<(Option<u32>, u32)> = pieces
                            .iter()
                            .map(|&(item, _)| (item_cat_hash(mp_type, item), item))
                            .collect();
                        let incoming_cats: Vec<Option<u32>> =
                            decoded.iter().map(|&(c, _)| c).collect();
                        let restored_head =
                            collect_stripped_headgear_to_restore(&tracked_head, &incoming_cats);
                        if !restored_head.is_empty() {
                            if let Some(slot) = self.compose_patched_look(
                                id,
                                filed,
                                &[],
                                &pieces,
                                &decoded,
                                &[],
                                &restored_head,
                                "cutscene-mission-headgear",
                            ) {
                                let n = CUTSCENE_MASKS_SAVED.fetch_add(1, Relaxed) + 1;
                                if n <= 8 || n % 100 == 0 {
                                    log_line(&format!(
                                        "cutscene mask shield #{n}: preserved {} headgear piece(s) across mission look {id:#010x}:{filed:#010x}",
                                        restored_head.len()
                                    ));
                                }
                                return Some(slot as u64);
                            }
                            schedule_headgear_restore(self.index);
                        }
                    } else {
                        schedule_headgear_restore(self.index);
                    }
                    return None;
                }
                if own == 0 {
                    return None;
                }
                if mem_u32(own as usize) == Some(id) && mem_u32(own as usize + 4) == Some(filed) {
                    return None;
                }
                let was_swapped = swapped(self.index);
                let bodiless_guard = SAVE_LOAD_BODILESS_GUARD[self.index].load(Acquire);
                let Some(pieces) = look_pieces(appearance) else {
                    if !is_main_thread() {
                        let t = now_ms();
                        PENDING_OWN_BODY_CHECK_AT_MS[self.index]
                            .store(t.saturating_add(40), Release);
                        PENDING_OWN_BODY_RECHECK_AT_MS[self.index]
                            .store(t.saturating_add(350), Release);
                    }
                    if shield_on
                        && self
                            .protected_headgear
                            .lock()
                            .is_ok_and(|g| !g.is_empty())
                    {
                        schedule_headgear_restore(self.index);
                    }
                    let (replace_now, queue_check) = should_auto_repair_cold_save_outfit(
                        self.index,
                        was_swapped,
                        false,
                        false,
                        false,
                        false,
                    );
                    if queue_check && (bodiless_guard || was_swapped) && !is_main_thread() {
                        let mut h12 = [0u8; 12];
                        if mem_bytes(appearance as usize, &mut h12)
                            && let Ok(mut slot) = PENDING_REVERT_CHECK[self.index].try_lock()
                        {
                            *slot = Some(h12);
                        }
                    }
                    return (bodiless_guard && replace_now).then_some(own);
                };

                let mp_type = if self.index == 0 { 1u8 } else { 0u8 };
                let raw_decoded: Vec<(Option<u32>, u32)> = pieces
                    .iter()
                    .map(|&(item, _)| (item_cat_hash(mp_type, item), item))
                    .collect();
                let current_hg = self
                    .protected_headgear
                    .lock()
                    .map(|g| g.clone())
                    .unwrap_or_default();
                let (work_pieces, decoded, stripped_fursuit) = filter_residual_fursuit_pieces(
                    self.allow_fursuit_on_unswapped(),
                    &current_hg,
                    &pieces,
                    &raw_decoded,
                );
                if stripped_fursuit && work_pieces.is_empty() {
                    if self.is_own_look_resident(own as usize) {
                        return Some(own);
                    }
                    self.request_clean_own_revert();
                    return None;
                }
                let has_resolved_cats = decoded.iter().any(|(c, _)| c.is_some());
                let own_core = self.own_core_pieces(own);
                let missing_core = if !work_pieces.is_empty() && !own_core.is_empty() {
                    collect_missing_core_pieces_by_cat_ex(
                        self.index,
                        was_swapped,
                        &own_core,
                        &decoded,
                    )
                } else {
                    Vec::new()
                };
                let has_foreign_core = !work_pieces.is_empty()
                    && has_resolved_cats
                    && has_foreign_core_body_pieces_ex(
                        self.index,
                        was_swapped,
                        &own_core,
                        &decoded,
                    );
                let own_resident = self.is_own_look_resident(own as usize);
                if should_prefer_clean_own_look_revert(
                    stripped_fursuit,
                    &decoded,
                    missing_core.len(),
                    own_resident,
                ) {
                    if own_resident {
                        return Some(own);
                    }
                    self.request_clean_own_revert();
                    return None;
                }

                let incoming_cats: Vec<Option<u32>> = decoded.iter().map(|&(c, _)| c).collect();
                let tracked_head = if shield_on && !m0_bypass {
                    current_hg
                } else {
                    Vec::new()
                };
                let restored_head = if shield_on && !m0_bypass {
                    collect_stripped_headgear_to_restore(&tracked_head, &incoming_cats)
                } else {
                    Vec::new()
                };
                self.sync_protected_headgear_from_decoded(&work_pieces, &decoded);

                if !missing_core.is_empty()
                    || has_foreign_core
                    || !restored_head.is_empty()
                    || stripped_fursuit
                {
                    let tag = if stripped_fursuit {
                        "strip-residual-fursuit"
                    } else if !missing_core.is_empty() || has_foreign_core {
                        "head-body"
                    } else {
                        "cutscene-headgear"
                    };
                    if let Some(slot) = self.compose_patched_look(
                        id,
                        filed,
                        &own_core,
                        &work_pieces,
                        &decoded,
                        &missing_core,
                        &restored_head,
                        tag,
                    ) {
                        if !restored_head.is_empty() {
                            let n = CUTSCENE_MASKS_SAVED.fetch_add(1, Relaxed) + 1;
                            if n <= 8 || n % 100 == 0 {
                                log_line(&format!(
                                    "cutscene mask shield #{n}: preserved {} headgear piece(s) across APPLY_OUTFIT",
                                    restored_head.len()
                                ));
                            }
                        }
                        return Some(slot as u64);
                    }
                    if stripped_fursuit {
                        if own_resident {
                            return Some(own);
                        }
                        self.request_clean_own_revert();
                        return None;
                    }
                    if !restored_head.is_empty() {
                        schedule_headgear_restore(self.index);
                    }
                }

                if m0_bypass {
                    return None;
                }
                if !bodiless_guard && !was_swapped {
                    let own_live = self
                        .own_live_core
                        .lock()
                        .map(|g| g.clone())
                        .unwrap_or_default();
                    if own_live.len() >= 4
                        && needs_own_live_body_heal(&own_live, &work_pieces, &decoded)
                    {
                        let (merged, core_added_len) =
                            build_healed_own_live_body_pieces_with_core_len(
                                &own_live,
                                &work_pieces,
                                &decoded,
                            );
                        if let Some(slot) = self.compose_merged_look_with_cache(
                            id,
                            filed,
                            &merged,
                            "own-bodiless-store-heal",
                            core_added_len,
                            0,
                        ) {
                            if look_ready_lod(slot).is_some() {
                                return Some(slot as u64);
                            }
                            let _ = self.queue_or_dress_healed_look(
                                slot,
                                id,
                                filed,
                                0,
                                ped_hint,
                                "own-bodiless-store-heal",
                                false,
                            );
                            let t = now_ms();
                            PENDING_OWN_BODY_CHECK_AT_MS[self.index]
                                .store(t.saturating_add(40), Release);
                            PENDING_OWN_BODY_RECHECK_AT_MS[self.index]
                                .store(t.saturating_add(350), Release);
                            return None;
                        }
                    }
                }
                let lucia_has_full_costume =
                    self.index == 0 && decoded.iter().any(|(c, _)| *c == Some(COSTUME_FULL_CAT));
                let lucia_ok = self.index == 0
                    && (lucias_body(&work_pieces)
                        || part_of_hers(&work_pieces)
                        || lucia_has_full_costume);
                if !bodiless_guard && !(self.index == 0 && !work_pieces.is_empty() && !lucia_ok) {
                    return None;
                }
                let jason_bodiless = self.index == 1
                    && (!missing_core.is_empty()
                        || (!jasons_body(&work_pieces)
                            && look_pieces(own).is_some_and(|whole| {
                                let held = whole.iter().filter(|p| work_pieces.contains(p)).count();
                                !whole.is_empty() && held * 3 < whole.len() * 2
                            })));
                let (replace_now, queue_reapply) = should_auto_repair_cold_save_outfit(
                    self.index,
                    was_swapped,
                    true,
                    !work_pieces.is_empty(),
                    lucia_ok,
                    jason_bodiless,
                );
                if replace_now && queue_reapply {
                    FORCE_REAPPLY[self.index].store(true, Relaxed);
                }
                return replace_now.then_some(own);
            }
            // RENDERING GLITCH FIX #1 (Alpha 2.0 `wears.rs:660-665`):
            // The worn look itself asked for again (game copies ped look to cutscene/mirror/another
            // ped, OR composed Vicki Base Skin) must NEVER be re-replaced or treated as bodiless!
            let ours = self.look.load(Acquire);
            if ours != 0
                && mem_u64(appearance as usize).is_some()
                && mem_u64(appearance as usize) == mem_u64(ours)
            {
                return None;
            }
            if let Ok(hc) = self.healed_cache.lock() {
                if hc.iter().any(|e| e.out_id == id && e.out_filed == filed) {
                    return None;
                }
                if let Some(hit) = hc.iter().find(|e| e.in_id == id && e.in_filed == filed) {
                    let out_slot = hit.out_slot;
                    drop(hc);
                    if look_ready_lod(out_slot).is_some() {
                        return Some(out_slot as u64);
                    }
                    if is_main_thread() && is_look_record_alive(out_slot) {
                        let _ = self.queue_or_dress_healed_look(
                            out_slot,
                            id,
                            filed,
                            0,
                            ped_hint,
                            "cached-swapped-heal",
                            true,
                        );
                    }
                    return None;
                }
            }
            // M0 v2.0.1: Always let intentional M0 Wardrobe / Outfits / Story Outfits / Burka /
            // Tattoo composes pass cleanly across ALL handle kinds (`kind == 1`, `kind == 3`,
            // `kind == 4/0` Story Outfits) before checking `if composed`!
            if is_m0_wardrobe_bypass_active() {
                if composed {
                    if is_main_thread()
                        && let Some(pieces) = look_pieces(appearance)
                    {
                        self.refresh_swapped_snapshot_from_live_ped();
                        self.sync_protected_headgear_from_pieces(&pieces);
                        let swapped_core = self.swapped_core_pieces();
                        let eff_mp = self.swapped_effective_mp_type();
                        let decoded: Vec<(Option<u32>, u32)> = pieces
                            .iter()
                            .map(|&(item, _)| (item_cat_hash(eff_mp, item), item))
                            .collect();
                        let (needs_heal, had_native_core) =
                            needs_swapped_body_heal(self.index, &swapped_core, &pieces, &decoded);
                        if needs_heal
                            && let Some(healed) = self.try_heal_swapped_native_body(
                                id,
                                filed,
                                &pieces,
                                had_native_core,
                                if had_native_core {
                                    "m0-bypass-body-heal"
                                } else {
                                    "m0-bypass-bodiless-heal"
                                },
                            )
                        {
                            let slot = healed as usize;
                            if look_ready_lod(slot).is_some() {
                                return Some(healed);
                            }
                            let _ = self.queue_or_dress_healed_look(
                                slot,
                                id,
                                filed,
                                0,
                                ped_hint,
                                if had_native_core {
                                    "m0-bypass-body-heal"
                                } else {
                                    "m0-bypass-bodiless-heal"
                                },
                                true,
                            );
                            let t = now_ms();
                            PENDING_SWAPPED_BODY_CHECK_AT_MS[self.index]
                                .store(t.saturating_add(40), Release);
                            PENDING_SWAPPED_BODY_RECHECK_AT_MS[self.index]
                                .store(t.saturating_add(350), Release);
                            return None;
                        }
                    } else if !is_main_thread() {
                        let t = now_ms();
                        PENDING_SWAPPED_BODY_CHECK_AT_MS[self.index]
                            .store(t.saturating_add(40), Release);
                        PENDING_SWAPPED_BODY_RECHECK_AT_MS[self.index]
                            .store(t.saturating_add(350), Release);
                    }
                }
                return None;
            }
            if composed {
                let mode = wardrobe(self.index);
                let custom_dressed = CUSTOM_DRESSED[self.index].load(Acquire);
                if mode != Wardrobe::Off || custom_dressed {
                    let pieces = look_pieces(appearance);
                    if pieces.is_some() && is_main_thread() {
                        self.refresh_swapped_snapshot_from_live_ped();
                    }
                    let has_native_body = pieces
                        .as_ref()
                        .is_some_and(|p| has_native_lead_body(self.index, p));
                    let swapped_core = if pieces.is_some() {
                        self.swapped_core_pieces()
                    } else {
                        Vec::new()
                    };
                    let swapped_core_held = pieces
                        .as_ref()
                        .map_or(0, |p| count_swapped_core_item_matches(&swapped_core, p));
                    let bodiless_guard = SAVE_LOAD_BODILESS_GUARD[self.index].load(Acquire);
                    if is_main_thread()
                        && (custom_dressed || !bodiless_guard)
                        && !swapped_core.is_empty()
                        && let Some(ref p) = pieces
                    {
                        let eff_mp = self.swapped_effective_mp_type();
                        let decoded: Vec<(Option<u32>, u32)> = p
                            .iter()
                            .map(|&(item, _)| (item_cat_hash(eff_mp, item), item))
                            .collect();
                        let (needs_heal, had_native_core) =
                            needs_swapped_body_heal(self.index, &swapped_core, p, &decoded);
                        if needs_heal {
                            let tag = if !had_native_core && !has_native_body {
                                "swapped-bodiless-heal"
                            } else if custom_dressed {
                                "swapped-custom-body-heal"
                            } else {
                                "swapped-store-body-heal"
                            };
                            if let Some(healed) = self.try_heal_swapped_native_body(
                                id,
                                filed,
                                p,
                                had_native_core || has_native_body,
                                tag,
                            ) {
                                let slot = healed as usize;
                                if look_ready_lod(slot).is_some() {
                                    return Some(healed);
                                }
                                let _ = self.queue_or_dress_healed_look(
                                    slot,
                                    id,
                                    filed,
                                    0,
                                    ped_hint,
                                    tag,
                                    true,
                                );
                                let t = now_ms();
                                PENDING_SWAPPED_BODY_CHECK_AT_MS[self.index]
                                    .store(t.saturating_add(40), Release);
                                PENDING_SWAPPED_BODY_RECHECK_AT_MS[self.index]
                                    .store(t.saturating_add(350), Release);
                                return None;
                            }
                        }
                    }
                    let (mut held, mut of) = pieces.as_ref().map_or((0, 0), |p| self.of_worn(p));
                    // If `wearing_pieces` was empty (e.g. session cache cleared during load),
                    // repopulate on the main thread right now before judging the composed outfit.
                    if pieces.is_some() && of == 0 && is_main_thread() {
                        let files = self.files_look();
                        if files >= 0x1_0000 {
                            self.note_pieces(files);
                            if let Some(ref p) = pieces {
                                (held, of) = self.of_worn(p);
                            }
                        }
                    }
                    let allow_uncached_live_store = !bodiless_guard
                        && !has_native_body
                        && swapped_core.is_empty()
                        && of == 0
                        && pieces.as_ref().is_some_and(|p| !p.is_empty());
                    if allow_uncached_live_store
                        || should_allow_composed_outfit_ex(
                            mode,
                            custom_dressed,
                            bodiless_guard,
                            pieces.is_some(),
                            has_native_body,
                            held,
                            of,
                            swapped_core_held,
                        )
                    {
                        if is_main_thread()
                            && let Some(ref p) = pieces
                        {
                            self.sync_protected_headgear_from_pieces(p);
                        } else if pieces.is_none() {
                            let t = now_ms();
                            PENDING_SWAPPED_BODY_CHECK_AT_MS[self.index]
                                .store(t.saturating_add(40), Release);
                            PENDING_SWAPPED_BODY_RECHECK_AT_MS[self.index]
                                .store(t.saturating_add(350), Release);
                            let n = WARDROBE_LIVE_ALLOW_LOGS.fetch_add(1, Relaxed) + 1;
                            if n <= 8 || n % 100 == 0 {
                                let tid = unsafe { GetCurrentThreadId() };
                                let main_tid = MAIN_TID.load(Relaxed);
                                log_line(&format!(
                                    "wardrobe-allow-live ({}): {id:#010x}:{filed:#010x} mode={mode:?} custom={custom_dressed} tid={tid}/main={main_tid}",
                                    self.name
                                ));
                            }
                        }
                        return None;
                    }
                    let n = WARDROBE_REJECT_LOGS.fetch_add(1, Relaxed) + 1;
                    if n <= 12 || n % 100 == 0 {
                        let plen = pieces.as_ref().map_or(0, Vec::len);
                        let main = is_main_thread();
                        let tid = unsafe { GetCurrentThreadId() };
                        let main_tid = MAIN_TID.load(Relaxed);
                        log_line(&format!(
                            "wardrobe-reject ({}): {id:#010x}:{filed:#010x} mode={mode:?} custom={custom_dressed} guard={bodiless_guard} main={main} tid={tid}/main_tid={main_tid} pieces={plen} native={has_native_body} core={swapped_core_held}/{} worn={held}/{of}",
                            self.name,
                            swapped_core.len()
                        ));
                    }
                }
            }
            // Kind 1 = single additive gear (stash bag, parachute, body armor) -> leave to game.
            if mem_u8(appearance as usize + 8).is_some_and(|k| k & 0xf == 1) {
                return None;
            }
            (filed as usize != self.filed.load(Acquire)).then(|| self.look.load(Acquire) as u64)
        }

        fn played(&self) -> bool {
            let key = character(self.index).key;
            swap_places()
                && key != 0
                && !restore()
                && self.other.load(Acquire) == key
                && self.status.load(Acquire) == READY
        }

        fn stand_in(&self, appearance: u64) -> Option<u64> {
            let own = self.own_look.load(Acquire) as u64;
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
            let (number, own) = (self.other_number.load(Acquire), self.own_look.load(Acquire));
            if number == NO_MODEL as usize || own == 0 || self.stand_in_asked.swap(true, Relaxed) {
                return;
            }
            if is_main_thread() {
                let _ = ask_files_boot(number as u32, own);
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

    /// RENDERING GLITCH FIX #2 (Alpha 2.0 `ready_early`, crash-shielded for M0):
    /// - Always resolves `lead.known()` (`own_look` + model record) on main thread even if `mod=off`,
    ///   so the bodiless return-to-self guard is armed BEFORE the first save outfit composes!
    /// - Pre-loads the target character's look & rebuilds Vicki's Base Skin on the FIRST main-thread
    ///   ped dress/build of a session (retrying transient `NOT_FOUND` once the model map finishes
    ///   loading), eliminating floating-T-shirt / invisible-body spawns on every load!
    fn ready_early_safe() {
        if !is_main_thread() {
            return;
        }
        for (idx, &k) in LEAD_KEYS.iter().enumerate() {
            if PROTECTED_LEAD_RECORDS[idx].load(Relaxed) == 0
                && let Some(m) = lookup(k)
            {
                PROTECTED_LEAD_RECORDS[idx].store(m.record, Release);
            }
        }
        let debouncing = PENDING_DEBOUNCE.load(Relaxed);
        let is_off = restore();
        for lead in &LEAD_STATE {
            let known = lead.known();
            if is_off || debouncing || !known {
                continue;
            }
            // Only synchronously prepare during cold boot (when `other == 0` or retrying `NOT_FOUND`);
            // live in-game character swaps run asynchronously via `StreamReq24` inside `tick()`!
            let key = character(lead.index).key;
            let cur_other = lead.other.load(Acquire);
            let cur_status = lead.status.load(Acquire);
            if key != 0
                && (cur_other == 0 || cur_status == NOT_FOUND)
                && lookup(key).is_some()
            {
                if cur_status == NOT_FOUND {
                    lead.other.store(0, Release);
                }
                let _ = lead.prepare_for_boot();
            }
            if lead.is_ready_to_wear() && !lead.loaded.load(Relaxed) {
                let files = lead.files_look();
                if ask_files_boot(lead.number.load(Acquire) as u32, files) {
                    lead.loaded.store(true, Relaxed);
                }
            }
            lead.skin_again();
        }
    }

    fn lead_of_record(record: u64) -> Option<&'static Lead> {
        LEAD_STATE
            .iter()
            .find(|l| l.known() && l.record.load(Acquire) as u64 == record)
    }

    /// Returns `true` if `ped` is `local_player()` OR either protagonist lead (`Lucia`/`Jason`,
    /// swapped `other_record`, or cutscene clone matching `LEAD_KEYS`) so dual-protagonist cutscenes
    /// keep masks/fursuit heads on BOTH leads while leaving random NPCs vanilla.
    fn is_protected_player_or_lead(ped: u64) -> bool {
        if ped < 0x1_0000 {
            return false;
        }
        if ped == local_player() {
            record_protected_ped_tag(ped, None);
            return true;
        }
        let Some(rec) = mem_u64(ped as usize + 0x20).filter(|&r| r >= 0x1_0000) else {
            return false;
        };
        if let Some(lead) = LEAD_STATE.iter().find(|l| {
            l.record.load(Acquire) as u64 == rec
                || (l.other.load(Acquire) != 0 && l.other_record.load(Acquire) as u64 == rec)
        }) {
            record_protected_ped_tag(ped, Some(lead.index));
            return true;
        }
        if PROTECTED_LEAD_RECORDS
            .iter()
            .any(|r| r.load(Acquire) as u64 == rec)
        {
            record_protected_ped_tag(ped, None);
            return true;
        }
        false
    }

    #[inline]
    fn cutscene_mask_shield_on() -> bool {
        let crowd_player = FURSUIT_PLAYER_PROTECT.load(Acquire)
            && (crate::hook::active_loop_mask_ex() & crate::hook::LOOP_EX_BURKA_MODE) != 0;
        should_protect_cutscene_masks(
            keep_masks_in_cutscenes(),
            has_active_fursuit_swap(),
            crowd_player,
        )
    }

    /// Hook #6 (`0x006e_8df0` entry): skips RAGE9's contextual cutscene/vehicle/interior
    /// hidden-category collector for protected leads so `[r8].len` stays `0` and masks/fursuit
    /// heads/hats/helmets stay visible across EVERY caller.
    unsafe extern "C" fn cutscene_hide_cats_called(regs: *mut Regs) {
        let regs = unsafe { &mut *regs };
        regs.rax = 0;
        if !cutscene_mask_shield_on() || !is_protected_player_or_lead(regs.rcx) {
            return;
        }
        regs.rax = 1;
        let n = CUTSCENE_MASKS_SAVED.fetch_add(1, Relaxed) + 1;
        if n <= 8 || n % 100 == 0 {
            log_line(&format!(
                "cutscene mask shield #{n}: blocked contextual headgear hide (0x6e8df0) on ped={:#x}",
                regs.rcx
            ));
        }
    }

    /// Hook #7 (`0x027a_b720`, `MetaPedRemoveCategories`): filters protected mask/hat/headgear/
    /// fursuit category hashes out of script-driven removals on protected leads while letting
    /// M0's own Wardrobe actions (`is_m0_wardrobe_bypass_active`) and non-headgear categories pass!
    unsafe extern "C" fn remove_categories_entered(regs: *mut Regs) {
        let regs = unsafe { &mut *regs };
        regs.rax = 0;
        if !cutscene_mask_shield_on()
            || is_m0_wardrobe_bypass_active()
            || !is_protected_player_or_lead(regs.rcx)
            || regs.rdx < 0x1_0000
        {
            return;
        }
        let Some(ptr) = mem_u64(regs.rdx as usize).filter(|&p| p >= 0x1_0000) else {
            return;
        };
        let Some(count) = mem_u32(regs.rdx as usize + 8).filter(|&c| c > 0 && c <= 64) else {
            return;
        };
        let mut raw = [0u32; 64];
        for i in 0..count as usize {
            let Some(h) = mem_u32(ptr as usize + i * 4) else {
                return;
            };
            raw[i] = h;
        }
        let mut kept = [0u32; 64];
        let (kept_len, stripped_any) = filter_protected_cutscene_cats(&raw[..count as usize], &mut kept);
        if !stripped_any {
            return;
        }
        let n = CUTSCENE_MASKS_SAVED.fetch_add(1, Relaxed) + 1;
        if kept_len == 0 {
            regs.rax = 1;
            if n <= 8 || n % 100 == 0 {
                log_line(&format!(
                    "cutscene mask shield #{n}: skipped script remove_categories ({count} -> 0) on ped={:#x}",
                    regs.rcx
                ));
            }
            return;
        }
        let idx = FILTERED_CAT_RING_IDX.fetch_add(1, Relaxed) & 7;
        let slot_ptr = unsafe {
            let slot = &mut *std::ptr::addr_of_mut!(FILTERED_CAT_RING[idx]);
            slot.items[..kept_len].copy_from_slice(&kept[..kept_len]);
            slot.ptr = slot.items.as_ptr() as u64;
            slot.count = kept_len as u32;
            slot.pad = 0;
            slot as *const FilteredCatSlot as u64
        };
        regs.rdx = slot_ptr;
        if n <= 8 || n % 100 == 0 {
            log_line(&format!(
                "cutscene mask shield #{n}: filtered script remove_categories ({count} -> {kept_len}) on ped={:#x}",
                regs.rcx
            ));
        }
    }

    /// Hook #8 (`0x027a_b790`, single-category removal / `remove_shop_item_by_cat` target):
    /// blocks single-category removals of protected masks/hats/helmets/fursuits on protected leads!
    unsafe extern "C" fn remove_single_cat_entered(regs: *mut Regs) {
        let regs = unsafe { &mut *regs };
        regs.rax = 0;
        let entity_tag = regs.rcx as u32;
        let cat_hash = regs.rdx as u32;
        if !cutscene_mask_shield_on()
            || is_m0_wardrobe_bypass_active()
            || !is_protected_cat_or_item(cat_hash)
            || !is_protected_entity_tag(entity_tag)
        {
            return;
        }
        regs.rax = 1;
        let n = CUTSCENE_MASKS_SAVED.fetch_add(1, Relaxed) + 1;
        if n <= 8 || n % 100 == 0 {
            log_line(&format!(
                "cutscene mask shield #{n}: blocked single remove_cat {cat_hash:#010x} on entity_tag={entity_tag:#x}"
            ));
        }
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

    fn jasons_body(pieces: &[(u32, u32)]) -> bool {
        pieces.iter().any(|(c, _)| JASON_BODY.contains(c))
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
        if pieces.as_ref().is_some_and(|p| !p.is_empty())
            && let Ok(mut seen) = PIECES_SEEN.lock()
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
        // Main-thread-only early streaming & base-skin rebuild (never runs off main thread or
        // while user is actively scrolling the menu!).
        ready_early_safe();
        let record = mem_u64(regs.rcx as usize + 0x20);
        let Some(lead) = record.and_then(lead_of_record) else {
            if let Some(lead) = record.and_then(|r| {
                LEAD_STATE
                    .iter()
                    .find(|l| l.played() && r != 0 && l.other_record.load(Acquire) as u64 == r)
            }) {
                record_protected_ped_tag(regs.rcx, Some(lead.index));
                swap_in(lead, regs);
                return;
            }
            // Protect swapped Chase & Lioness world NPCs against ambient re-dress overwrites
            // while Crowd Fursuit Mode stays active (matching `model_h64` prevents stale pool-slot hits).
            if FURSUIT_CROWD_ACTIVE.load(Acquire)
                && (crate::hook::active_loop_mask_ex() & crate::hook::LOOP_EX_BURKA_MODE) != 0
                && let Some(rec) = record.filter(|&r| r >= 0x1_0000)
                && let Some(model_h64) = mem_u64(rec as usize + 0x60).filter(|&h| h != 0)
                && mem_u32(regs.rdx as usize + 8).is_some_and(|k| (k & 0x0f) != 1)
                && let Ok(list) = FURSUIT_CROWD_NPCS.try_lock()
                && let Some(&(_, _, is_lioness)) =
                    list.iter().find(|&&(p, h, _)| p == regs.rcx && h == model_h64)
            {
                let slot = if is_lioness {
                    FURSUIT_LIONESS_SLOT.load(Acquire)
                } else {
                    FURSUIT_CHASE_SLOT.load(Acquire)
                };
                if slot >= 0x1_0000
                    && let (Some(in_id), Some(sl_id)) =
                        (mem_u32(regs.rdx as usize), mem_u32(slot))
                    && in_id != sl_id
                {
                    regs.rdx = slot as u64;
                }
            }
            return;
        };
        record_protected_ped_tag(regs.rcx, Some(lead.index));
        if let Some(look_ptr) = lead.worn_for_ped(regs.rcx, regs.rdx) {
            if look_ptr == lead.look.load(Acquire) as u64 {
                let n = OUTFIT_INTERCEPTS.fetch_add(1, Relaxed) + 1;
                if n <= 15 || n % 200 == 0 {
                    let id = mem_u32(regs.rdx as usize).unwrap_or(0);
                    let filed = mem_u32(regs.rdx as usize + 4).unwrap_or(0);
                    let kind = mem_u32(regs.rdx as usize + 8).unwrap_or(0);
                    let caller_rva = regs.ret.wrapping_sub(BASE.load(Relaxed) as u64);
                    log_line(&format!(
                        "{} intercept #{n}: replaced {id:#010x}:{filed:#010x} kind={kind:#010x} from game+{caller_rva:#x} (wardrobe={:?})",
                        lead.name,
                        wardrobe(lead.index)
                    ));
                }
            }
            lead.files_this_session(look_ptr);
            regs.rdx = look_ptr;
        } else if lead.index == usize::from(FURSUIT_PLAYER_LEAD_IDX.load(Acquire))
            && FURSUIT_PLAYER_PROTECT.load(Acquire)
            && (crate::hook::active_loop_mask_ex() & crate::hook::LOOP_EX_BURKA_MODE) != 0
        {
            // Lock-free atomic redirect so whichever lead wears Chase/Lioness keeps it through vehicles & interiors.
            let slot = if FURSUIT_PLAYER_IS_LIONESS.load(Acquire) {
                FURSUIT_LIONESS_SLOT.load(Acquire)
            } else {
                FURSUIT_CHASE_SLOT.load(Acquire)
            };
            if slot >= 0x1_0000 {
                regs.rdx = slot as u64;
            }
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
        // Accepted wardrobe/shop outfits return `None` here and NEVER touch `RepeatGuard`!
        let Some(target_look) = lead.worn_for_ped(regs.rcx, regs.rdx) else {
            return;
        };
        let mut look_bytes = [0u8; 12];
        if !mem_bytes(regs.rdx as usize, &mut look_bytes) {
            return;
        }
        let target_u64 = mem_u64(target_look as usize).unwrap_or(0);
        let rkey = RepeatKey::from_raw(
            regs.rcx,
            &look_bytes,
            regs.r8 as u8,
            regs.r9 as u32,
            target_u64,
        );
        let now = Instant::now();
        let Ok(mut guard) = WEARS_REPEAT_GUARD.lock() else {
            return;
        };
        if guard.should_skip(rkey, now) {
            regs.rax = 1;
            let n = WEARS_SKIPPED.fetch_add(1, Relaxed) + 1;
            if n == 1 || n % 50 == 0 {
                let kind = u32::from_le_bytes([
                    look_bytes[8],
                    look_bytes[9],
                    look_bytes[10],
                    look_bytes[11],
                ]);
                log_line(&format!(
                    "{} anti-flicker: skipped repeat re-dress ({:#010x}:{:#010x} kind={kind:#010x}, {n} skipped, wardrobe={:?})",
                    lead.name,
                    rkey.look_id,
                    rkey.filed,
                    wardrobe(lead.index)
                ));
            }
        }
    }

    unsafe extern "C" fn build_entered(regs: *mut Regs) {
        let regs = unsafe { &mut *regs };
        // `BUILD_PED` often runs on RAGE9 ped-factory worker threads with zeroed TLS:
        // `ready_early_safe()` is strictly a no-op off main thread, keeping worker calls 100% read-only!
        ready_early_safe();
        let number = (regs.rcx as u32 & NO_MODEL) as usize;
        let Some(lead) = LEAD_STATE
            .iter()
            .find(|l| l.record.load(Acquire) != 0 && l.number.load(Acquire) == number)
        else {
            if let Some(lead) = LEAD_STATE.iter().find(|l| {
                l.played()
                    && number != NO_MODEL as usize
                    && l.other_number.load(Acquire) == number
            }) {
                swap_in(lead, regs);
            }
            return;
        };
        if let Some(look_ptr) = lead.worn_for_ped(regs.rcx, regs.rdx) {
            lead.files_this_session(look_ptr);
            regs.rdx = look_ptr;
        }
    }

    unsafe extern "C" fn create_entered(_regs: *mut Regs) {
        if IN_TICK.load(Relaxed) {
            return;
        }
        // `CREATE_PLAYER` executes on RAGE9's main simulation thread; capture `MAIN_TID` on cold
        // session boot if `tick()` hasn't fired yet so early look streaming succeeds on frame 0!
        let tid = unsafe { GetCurrentThreadId() };
        let _ = MAIN_TID.compare_exchange(0, tid, Relaxed, Relaxed);

        // New session: clear short-window boot dedup, repeat guard & piece caches cleanly.
        if let Ok(mut last) = LAST_LOAD_LOOK.lock() {
            *last = None;
        }
        reset_repeat_guard();
        FALLBACK_TICK_LOGGED.store(false, Relaxed);
        FURSUIT_PLAYER_PROTECT.store(false, Release);
        FURSUIT_CHASE_SLOT.store(0, Release);
        FURSUIT_LIONESS_SLOT.store(0, Release);
        if let Ok(mut fc) = FURSUIT_CROWD_STATE.try_lock() {
            fc.need_session_release = true;
            fc.chase.ready = false;
            fc.chase.slot = 0;
            fc.lioness.ready = false;
            fc.lioness.slot = 0;
        }
        if let Ok(mut seen) = PIECES_SEEN.lock() {
            seen.clear();
        }
        if let Ok(mut said) = GUARDED.lock() {
            said.clear();
        }
        for slot in &PROTECTED_ENTITY_TAGS {
            slot.store(0, Relaxed);
        }
        for lead in &LEAD_STATE {
            SAVE_LOAD_BODILESS_GUARD[lead.index].store(true, Release);
            CUSTOM_DRESSED[lead.index].store(false, Release);
            PENDING_SWAPPED_BODY_CHECK_AT_MS[lead.index].store(0, Release);
            PENDING_SWAPPED_BODY_RECHECK_AT_MS[lead.index].store(0, Release);
            PENDING_OWN_BODY_CHECK_AT_MS[lead.index].store(0, Release);
            PENDING_OWN_BODY_RECHECK_AT_MS[lead.index].store(0, Release);
            LAST_LIVE_BODY_HEAL_MS[lead.index].store(0, Release);
            LAST_HEALED_FP[lead.index].store(0, Release);
            lead.own_dressed_at_ms.store(0, Release);
            lead.swapped_live_snapshot_look.store(0, Release);
            lead.swapped_dressed_at_ms.store(0, Release);
            if let Ok(mut oc_live) = lead.own_live_core.lock() {
                oc_live.clear();
            }
            if let Ok(mut sc) = lead.swapped_core_cache.lock() {
                *sc = None;
            }
            lead.skin_retry.store(0, Relaxed);
            lead.loaded.store(false, Relaxed);
            if let Ok(mut hc) = lead.healed_cache.lock() {
                hc.clear();
            }
            if let Ok(mut ph) = lead.pending_heal.lock() {
                *ph = None;
            }
            if let Ok(mut oc) = lead.own_core_cache.lock() {
                *oc = None;
            }
            if let Ok(mut hg) = lead.protected_headgear.lock() {
                hg.clear();
            }
            // Defer releasing prior session's `StreamReq24` safely to main-thread `tick()`.
            if let Ok(mut st) = lead.stream.try_lock() {
                st.need_session_release = true;
            }
            // Composed base skin & heal composer states expire across sessions — mark stale so
            // handles are released cleanly and re-allocated for this session.
            lead.own_stream_loaded.store(false, Release);
            lead.skin_made.store(false, Relaxed);
            lead.skin_stale.store(true, Relaxed);
            lead.healed_stale.store(true, Relaxed);
            lead.stand_in_asked.store(false, Relaxed);
            if is_main_thread() {
                let known = lead.known();
                let key = character(lead.index).key;
                // Only call `prepare_for_boot()` when the model is ALREADY in the model map;
                // otherwise `take_boot_sync()` would prematurely mark it `NOT_FOUND` before the
                // session map finishes populating (deferred cleanly to `ready_early_safe()`!).
                if known && !restore() && key != 0 && lookup(key).is_some() {
                    if lead.status.load(Acquire) == NOT_FOUND {
                        lead.other.store(0, Release);
                    }
                    if lead.prepare_for_boot() {
                        let _ = ask_files_boot(
                            lead.number.load(Acquire) as u32,
                            lead.files_look(),
                        );
                    }
                } else if swapped(lead.index) && known && lead.own_look.load(Acquire) != 0 {
                    let _ = ask_files_boot(
                        lead.number.load(Acquire) as u32,
                        lead.own_look.load(Acquire),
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
    }

    /// Game main-thread tick with managed `StreamReq24` async streaming + anti-flicker shield:
    /// 1. Captures `MAIN_TID` so RAGE9 streaming/composer APIs NEVER run on worker threads.
    /// 2. Steps any active `PendingSwapStream` every frame (`is_stream_req_loaded` -> `DRESS` ->
    ///    `stream_req_dtor(prev_active_req)`) so swaps finish instantaneously with zero pool leaks!
    /// 3. Enforces 500 ms UI debounce & 800 ms live-apply cooldown for new UI selections.
    /// 4. Retries freshly composed Base Skin gently on the main thread.
    struct InTickGuard;
    impl Drop for InTickGuard {
        fn drop(&mut self) {
            IN_TICK.store(false, Release);
        }
    }

    pub(super) fn run_tick_inner(from_fallback: bool) {
        let tid = unsafe { GetCurrentThreadId() };
        if MAIN_TID.load(Relaxed) != tid {
            MAIN_TID.store(tid, Relaxed);
        }
        if TICKS.fetch_add(1, Relaxed) == 0 {
            log_line(&format!(
                "built-in protagonist swap alpha 2.0 tick active (main_tid={tid}, managed StreamReq24)"
            ));
        }
        if IN_TICK.swap(true, Acquire) {
            return;
        }
        let _in_tick = InTickGuard;
        if from_fallback && !FALLBACK_TICK_LOGGED.swap(true, Relaxed) {
            log_line("protag_swap: main-tick fallback active (EVERY_FRAME_SITE quiet >250ms)");
        }
        LAST_TICK_MS.store(now_ms().max(1), Release);
        // Never dress or swap protagonist outfits while the player is morphed into an animal!
        if crate::hook::is_animal_player() {
            return;
        }

        let cur_ms = now_ms();

        // Step active `StreamReq24` streams, async healed outfits, Base Skin retries, and deferred worker checks EVERY tick!
        for lead in &LEAD_STATE {
            let i = lead.index;
            let _ = lead.step_stream();
            let _ = lead.step_pending_heal();
            if !restore() && lead.is_ready_to_wear() {
                lead.refresh_swapped_snapshot_from_live_ped();
                let due1 = PENDING_SWAPPED_BODY_CHECK_AT_MS[i].load(Acquire);
                let due2 = PENDING_SWAPPED_BODY_RECHECK_AT_MS[i].load(Acquire);
                let fire1 = due1 != 0 && cur_ms >= due1;
                let fire2 = due2 != 0 && cur_ms >= due2;
                let last_watch = LAST_LIVE_BODY_WATCH_MS[i].load(Acquire);
                let last_heal = LAST_LIVE_BODY_HEAL_MS[i].load(Acquire);
                let watch_due = lead.swapped_live_snapshot_look.load(Acquire)
                    == lead.look.load(Acquire)
                    && cur_ms.saturating_sub(last_watch) >= 250
                    && cur_ms.saturating_sub(last_heal) >= 400;
                if fire1 || fire2 || watch_due {
                    if fire1 {
                        PENDING_SWAPPED_BODY_CHECK_AT_MS[i].store(0, Release);
                    }
                    if fire2 {
                        PENDING_SWAPPED_BODY_RECHECK_AT_MS[i].store(0, Release);
                    }
                    if watch_due {
                        LAST_LIVE_BODY_WATCH_MS[i].store(cur_ms.max(1), Release);
                    }
                    let record_u64 = lead.record.load(Acquire) as u64;
                    let live_peds = find_live_lead_peds(record_u64);
                    let swapped_core = lead.swapped_core_pieces();
                    let eff_mp = lead.swapped_effective_mp_type();
                    let pending_fp = lead.pending_heal_raw_fp();
                    let mut any_needed = false;
                    for ped in live_peds {
                        let Some((_, all_pieces)) =
                            crate::hook::read_live_ped_metaped_core_and_pieces(ped)
                        else {
                            continue;
                        };
                        let decoded: Vec<(Option<u32>, u32)> = all_pieces
                            .iter()
                            .map(|&(item, _)| (item_cat_hash(eff_mp, item), item))
                            .collect();
                        let (needs_heal, had_native_core) =
                            needs_swapped_body_heal(i, &swapped_core, &all_pieces, &decoded);
                        if !needs_heal {
                            continue;
                        }
                        any_needed = true;
                        let raw_fp = pieces_fingerprint(&all_pieces);
                        if should_skip_pending_recompose(pending_fp, raw_fp) {
                            break;
                        }
                        if LAST_HEALED_FP[i].load(Acquire) == raw_fp
                            && cur_ms.saturating_sub(last_heal) < 1500
                        {
                            break;
                        }
                        if SWAPPED_BODY_DIAG_COUNT.fetch_add(1, Relaxed) < 6 {
                            let core_held =
                                count_swapped_core_item_matches(&swapped_core, &all_pieces);
                            let sw_pairs: Vec<(u32, u32)> =
                                swapped_core.iter().map(|&(_, p)| p).collect();
                            log_line(&format!(
                                "swapped-heal-trigger ({}): ped={ped:#x} native={had_native_core} core_held={core_held}/{} swapped_core=[{}] all_pieces=[{}]",
                                lead.name,
                                swapped_core.len(),
                                format_pairs_hex(&sw_pairs),
                                format_pairs_hex(&all_pieces)
                            ));
                        }
                        let (merged, core_added_len) =
                            build_healed_swapped_custom_pieces_with_core_len(
                                i,
                                &swapped_core,
                                &all_pieces,
                                &decoded,
                                had_native_core,
                            );
                        let fp = pieces_fingerprint(&merged);
                        let tag = if had_native_core {
                            "tick-swapped-native-heal"
                        } else {
                            "tick-swapped-bodiless-heal"
                        };
                        if let Some(slot) = lead.compose_merged_look_with_cache(
                            fp,
                            fp ^ 0x9e37_79b9,
                            &merged,
                            tag,
                            core_added_len,
                            0,
                        ) {
                            let _ = lead.queue_or_dress_healed_look(
                                slot,
                                fp,
                                fp ^ 0x9e37_79b9,
                                raw_fp,
                                ped,
                                "auto-heal swapped store",
                                true,
                            );
                        }
                        break;
                    }
                    if !any_needed && pending_fp.is_none() {
                        LAST_HEALED_FP[i].store(0, Release);
                    }
                }
            } else if !lead.is_ready_to_wear() {
                lead.refresh_own_snapshot_from_live_ped();
                let due1 = PENDING_OWN_BODY_CHECK_AT_MS[i].load(Acquire);
                let due2 = PENDING_OWN_BODY_RECHECK_AT_MS[i].load(Acquire);
                let fire1 = due1 != 0 && cur_ms >= due1;
                let fire2 = due2 != 0 && cur_ms >= due2;
                let bodiless_guard = SAVE_LOAD_BODILESS_GUARD[i].load(Acquire);
                let last_watch = LAST_LIVE_BODY_WATCH_MS[i].load(Acquire);
                let last_heal = LAST_LIVE_BODY_HEAL_MS[i].load(Acquire);
                let own_live = lead
                    .own_live_core
                    .lock()
                    .map(|g| g.clone())
                    .unwrap_or_default();
                let watch_due = own_live.len() >= 4
                    && !bodiless_guard
                    && cur_ms.saturating_sub(last_watch) >= 250
                    && cur_ms.saturating_sub(last_heal) >= 400;
                if own_live.len() >= 4 && (fire1 || fire2 || watch_due) {
                    if fire1 {
                        PENDING_OWN_BODY_CHECK_AT_MS[i].store(0, Release);
                    }
                    if fire2 {
                        PENDING_OWN_BODY_RECHECK_AT_MS[i].store(0, Release);
                    }
                    if watch_due {
                        LAST_LIVE_BODY_WATCH_MS[i].store(cur_ms.max(1), Release);
                    }
                    let record_u64 = lead.record.load(Acquire) as u64;
                    let live_peds = find_live_lead_peds(record_u64);
                    let mp_type = if i == 0 { 1u8 } else { 0u8 };
                    let pending_fp = lead.pending_heal_raw_fp();
                    let mut any_needed = false;
                    for ped in live_peds {
                        let Some((_, all_pieces)) =
                            crate::hook::read_live_ped_metaped_core_and_pieces(ped)
                        else {
                            continue;
                        };
                        let decoded: Vec<(Option<u32>, u32)> = all_pieces
                            .iter()
                            .map(|&(item, _)| (item_cat_hash(mp_type, item), item))
                            .collect();
                        if !needs_own_live_body_heal(&own_live, &all_pieces, &decoded) {
                            continue;
                        }
                        any_needed = true;
                        let raw_fp = pieces_fingerprint(&all_pieces);
                        if should_skip_pending_recompose(pending_fp, raw_fp) {
                            break;
                        }
                        if LAST_HEALED_FP[i].load(Acquire) == raw_fp
                            && cur_ms.saturating_sub(last_heal) < 1500
                        {
                            break;
                        }
                        if OWN_BODY_DIAG_COUNT.fetch_add(1, Relaxed) < 6 {
                            let core_held =
                                count_swapped_core_item_matches(&own_live, &all_pieces);
                            let own_pairs: Vec<(u32, u32)> =
                                own_live.iter().map(|&(_, p)| p).collect();
                            log_line(&format!(
                                "own-heal-trigger ({}): ped={ped:#x} core_held={core_held}/{} own_live=[{}] all_pieces=[{}]",
                                lead.name,
                                own_live.len(),
                                format_pairs_hex(&own_pairs),
                                format_pairs_hex(&all_pieces)
                            ));
                        }
                        let (merged, core_added_len) =
                            build_healed_own_live_body_pieces_with_core_len(
                                &own_live,
                                &all_pieces,
                                &decoded,
                            );
                        let fp = pieces_fingerprint(&merged);
                        if let Some(slot) = lead.compose_merged_look_with_cache(
                            fp,
                            fp ^ 0x9e37_79b9,
                            &merged,
                            "tick-own-bodiless-heal",
                            core_added_len,
                            0,
                        ) {
                            let _ = lead.queue_or_dress_healed_look(
                                slot,
                                fp,
                                fp ^ 0x9e37_79b9,
                                raw_fp,
                                ped,
                                "auto-heal own store",
                                false,
                            );
                        }
                        break;
                    }
                    if !any_needed && pending_fp.is_none() {
                        LAST_HEALED_FP[i].store(0, Release);
                    }
                }
            }

            // Base Skin rapid retry (every 10th frame up to 60 frames, Alpha 2.0 `wears.rs:1202`).
            let left = lead.skin_retry.load(Relaxed);
            if left > 0 {
                lead.skin_retry.store(left - 1, Relaxed);
                if left % 10 == 0
                    && lead.skin_worn.load(Acquire)
                    && lead.dress_player(lead.look.load(Acquire), "base skin retry", true)
                {
                    lead.skin_retry.store(0, Relaxed);
                }
            }

            if PENDING_FILES_SYNC[i].swap(false, Relaxed) {
                if lead.is_ready_to_wear() {
                    let files = lead.files_look();
                    if ask_files_boot(lead.number.load(Acquire) as u32, files) {
                        lead.loaded.store(true, Relaxed);
                    }
                } else if swapped(i)
                    && !restore()
                    && lead.known()
                    && lead.own_look.load(Acquire) != 0
                {
                    let _ = ask_files_boot(
                        lead.number.load(Acquire) as u32,
                        lead.own_look.load(Acquire),
                    );
                }
            }
            if PENDING_STANDIN_SYNC[i].swap(false, Relaxed) && lead.played() {
                lead.stand_in_files();
            }
            let deferred_h12 = PENDING_REVERT_CHECK[i]
                .try_lock()
                .ok()
                .and_then(|mut slot| slot.take());
            if let Some(h12) = deferred_h12
                && !lead.is_ready_to_wear()
                && lead.known()
            {
                let own = lead.own_look.load(Acquire) as u64;
                if own != 0
                    && let Some(pieces) = look_pieces(h12.as_ptr() as u64)
                    && !pieces.is_empty()
                {
                    let mp_type = if i == 0 { 1u8 } else { 0u8 };
                    let raw_decoded: Vec<(Option<u32>, u32)> = pieces
                        .iter()
                        .map(|&(item, _)| (item_cat_hash(mp_type, item), item))
                        .collect();
                    let tracked_hg = lead
                        .protected_headgear
                        .lock()
                        .map(|g| g.clone())
                        .unwrap_or_default();
                    let (work_pieces, decoded, stripped_fursuit) = filter_residual_fursuit_pieces(
                        lead.allow_fursuit_on_unswapped(),
                        &tracked_hg,
                        &pieces,
                        &raw_decoded,
                    );
                    let own_core = lead.own_core_pieces(own);
                    let was_swapped = swapped(i);
                    let bodiless_guard = SAVE_LOAD_BODILESS_GUARD[i].load(Acquire);
                    let has_native_head = decoded.iter().any(|&(c, item)| {
                        c == Some(CORE_BODYHEAD_CAT) && !other_body_hashes_for_lead(i).contains(&item)
                    });
                    if !bodiless_guard && !was_swapped && !stripped_fursuit && has_native_head {
                        continue;
                    }
                    let has_cats = decoded.iter().any(|(c, _)| c.is_some());
                    let missing_core = if !own_core.is_empty() {
                        collect_missing_core_pieces_by_cat_ex(i, was_swapped, &own_core, &decoded)
                    } else {
                        Vec::new()
                    };
                    let has_foreign_core = has_cats
                        && has_foreign_core_body_pieces_ex(i, was_swapped, &own_core, &decoded);
                    let own_resident = lead.is_own_look_resident(own as usize);
                    let mut healed_in_place = false;
                    if should_prefer_clean_own_look_revert(
                        stripped_fursuit,
                        &decoded,
                        missing_core.len(),
                        own_resident,
                    ) {
                        log_line(&format!(
                            "auto-repair: restoring {} native outfit cleanly via StreamReq24 (stripped={}, missing={})",
                            lead.name,
                            stripped_fursuit,
                            missing_core.len(),
                        ));
                        lead.request_clean_own_revert();
                        healed_in_place = true;
                    } else if (!missing_core.is_empty() || has_foreign_core || stripped_fursuit)
                        && !work_pieces.is_empty()
                    {
                        let in_id = u32::from_le_bytes([h12[0], h12[1], h12[2], h12[3]]);
                        let in_filed = u32::from_le_bytes([h12[4], h12[5], h12[6], h12[7]]);
                        if let Some(slot) = lead.compose_patched_look(
                            in_id,
                            in_filed,
                            &own_core,
                            &work_pieces,
                            &decoded,
                            &missing_core,
                            &[],
                            if stripped_fursuit {
                                "worker-strip-fursuit"
                            } else {
                                "worker-head-body"
                            },
                        ) {
                            let _ = lead.dress_player(slot, "auto-heal head/body", false);
                            healed_in_place = true;
                        }
                    } else if stripped_fursuit {
                        lead.request_clean_own_revert();
                        healed_in_place = true;
                    }
                    if !healed_in_place {
                        let lucia_ok =
                            i == 0 && (lucias_body(&work_pieces) || part_of_hers(&work_pieces));
                        let jason_bodiless = i == 1
                            && (!missing_core.is_empty()
                                || (was_swapped
                                    && !jasons_body(&work_pieces)
                                    && look_pieces(own).is_some_and(|whole| {
                                        let held = whole
                                            .iter()
                                            .filter(|p| work_pieces.contains(p))
                                            .count();
                                        !whole.is_empty() && held * 3 < whole.len() * 2
                                    })));
                        let (needs_revert, _) = should_auto_repair_cold_save_outfit(
                            i,
                            was_swapped,
                            true,
                            true,
                            lucia_ok,
                            jason_bodiless,
                        );
                        if needs_revert {
                            log_line(&format!(
                                "auto-repair: detected corrupted/faceless {} save outfit — restoring full native body",
                                lead.name
                            ));
                            lead.request_clean_own_revert();
                        }
                    }
                }
            }
        }
        dump_furverts_looks_once();

        let last_edit = LAST_UI_EDIT_MS.load(Relaxed);
        let last_apply = LAST_LIVE_APPLY_MS.load(Relaxed);
        let edit_settled = last_edit == 0 || cur_ms.saturating_sub(last_edit) >= UI_DEBOUNCE_MS;
        let cooldown_ok =
            last_apply == 0 || cur_ms.saturating_sub(last_apply) >= LIVE_APPLY_COOLDOWN_MS;

        if !edit_settled || !cooldown_ok {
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
                    *seen = Some(now_tuple);
                    drop(seen);
                    let known = lead.known();
                    if !now_tuple.2
                        && known
                        && (lead.other.load(Acquire) != key || lead.status.load(Acquire) != READY)
                    {
                        if !lead.start_swap_stream(key) {
                            lead.take_off();
                        }
                        applied_any = true;
                        break;
                    }
                    // When `now_tuple.2` is true (lead is set to themselves or mod=off) on cold
                    // game opening, DO NOT unconditionally call `lead.take_off()` — leave the
                    // user's real GTA VI story save outfit 100% untouched! If the save file was
                    // genuinely corrupted/bodiless from a previous swap, `worn()` /
                    // `PENDING_REVERT_CHECK` already inspects it and queues `FORCE_REAPPLY[i]`
                    // automatically using the clean gendered `own_look`!
                    continue;
                }
                if *seen == Some(now_tuple) && !forced {
                    continue;
                }
                seen.replace(now_tuple)
            };
            let Some(before) = before else { continue };
            FORCE_REAPPLY[i].store(false, Relaxed);
            if now_tuple.2 {
                if !before.2 || forced {
                    lead.take_off();
                    applied_any = true;
                }
                // Reverting one lead never blocks reverting the other lead on the same tick!
                continue;
            }
            applied_any = true;
            if !lead.start_swap_stream(key) {
                // Character cannot be worn (NO_LOOKS / NOT_FOUND): never leave previous glitch!
                lead.take_off();
            }
            // Apply at most ONE active swap per cooldown window so simultaneous streams never overlap.
            break;
        }

        if applied_any {
            LAST_LIVE_APPLY_MS.store(cur_ms.max(1), Relaxed);
        } else {
            PENDING_DEBOUNCE.store(false, Relaxed);
        }
    }

    unsafe extern "C" fn tick(_regs: *mut Regs) {
        run_tick_inner(false);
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
        let mut patches: Vec<Patch> = vec![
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
        // Optional additive Hook #6, #7 & #8: Cutscene & script mask/headgear shield (never blocks core 5 hooks!).
        let mut mask_hooks = 0usize;
        let mut mask_bits = 0u8;
        match hook_entry_skippable(
            base + CUTSCENE_HIDE_CATS_TARGET,
            &CUTSCENE_HIDE_CATS_TARGET_PROLOGUE,
            cutscene_hide_cats_called,
            "pswap cutscene mask shield",
        ) {
            Ok(p) => {
                patches.push(p);
                mask_hooks += 1;
                mask_bits |= 1 << 0;
            }
            Err(e) => log_line(&format!("cutscene mask shield #6 unavailable: {e}")),
        }
        match hook_entry_skippable(
            base + REMOVE_CATEGORIES,
            &REMOVE_CATEGORIES_PROLOGUE,
            remove_categories_entered,
            "pswap remove_cats mask shield",
        ) {
            Ok(p) => {
                patches.push(p);
                mask_hooks += 1;
                mask_bits |= 1 << 1;
            }
            Err(e) => log_line(&format!("cutscene mask shield #7 unavailable: {e}")),
        }
        match hook_entry_skippable(
            base + REMOVE_SINGLE_CAT,
            &REMOVE_SINGLE_CAT_PROLOGUE,
            remove_single_cat_entered,
            "pswap single_cat mask shield",
        ) {
            Ok(p) => {
                patches.push(p);
                mask_hooks += 1;
                mask_bits |= 1 << 2;
            }
            Err(e) => log_line(&format!("cutscene mask shield #8 unavailable: {e}")),
        }
        write_live(&patches, false)?;
        if let Ok(mut g) = ACTIVE_PATCHES.lock() {
            *g = patches;
        }
        CUTSCENE_MASK_HOOK_BITS.store(mask_bits, Release);
        CUTSCENE_MASK_HOOKS_ACTIVE.store(mask_hooks > 0, Release);
        HOOKS_INSTALLED.store(true, Relaxed);
        set_status_note(if mask_hooks > 0 {
            "Alpha 2.0 • 8 hooks + StreamReq24 + anti-flicker + Cutscene Mask Shield"
        } else {
            "Alpha 2.0 • 5 hooks + managed StreamReq24 + anti-flicker + Base Skin"
        });
        log_line(&format!(
            "installed {} built-in protagonist swap alpha 2.0 hooks (StreamReq24 + anti-flicker + cutscene_mask_hooks={mask_hooks}/3 bits={mask_bits:#x})",
            5 + mask_hooks
        ));
        Ok(())
    }

    fn step_fursuit_entry(
        entry: &mut FursuitStreamEntry,
        furverts: Model,
        count: usize,
        id: &str,
        fallback_idx: usize,
        slot_atomic: &AtomicUsize,
    ) -> bool {
        if entry.ready && entry.slot >= 0x1_0000 {
            return true;
        }
        if entry.req.is_none() {
            let idx = Lead::resolve_look_index(furverts.number, count, fallback_idx.min(count - 1), id);
            let (raw16, _) = look_of(furverts.number, idx);
            let mut raw12 = [0u8; 12];
            raw12.copy_from_slice(&raw16[..12]);
            entry.req = Some(enqueue_stream_req(furverts.number, raw12));
        }
        let Some(ref req) = entry.req else {
            return false;
        };
        if unsafe { is_stream_req_loaded_fn()(req.as_ref() as *const StreamReq24) == 0 } {
            return false;
        }
        if entry.slot < 0x1_0000 {
            let mut resolved12 = [0u8; 12];
            unsafe {
                resolve_stream_req_look_fn()(
                    req.as_ref() as *const StreamReq24,
                    &mut resolved12 as *mut [u8; 12],
                );
            }
            if resolved12[0..4] == [0u8; 4] {
                resolved12 = req.look;
            }
            entry.slot = alloc_immutable_look_slot(&resolved12);
            slot_atomic.store(entry.slot, Release);
        }
        let mut call_look = [0u8; 12];
        if !mem_bytes(entry.slot, &mut call_look) {
            return false;
        }
        let record_of_fn: OutfitRecordOf = unsafe { std::mem::transmute(at(OUTFIT_RECORD_OF)) };
        let record = unsafe { record_of_fn(call_look.as_ptr()) } as usize;
        if record < 0x1_0000 || mem_u64(record + 0x3d8).is_none() {
            return false;
        }
        let lod_flags = mem_u8(record + OUTFIT_RECORD_LOD_OFF).unwrap_or(0);
        if crate::hook::adjust_appearance_lod_mask(call_look[10], lod_flags).is_none() {
            return false;
        }
        entry.ready = true;
        true
    }

    pub fn prepare_crowd_fursuits_impl() -> (bool, bool) {
        if !HOOKS_INSTALLED.load(Acquire) || BASE.load(Relaxed) == 0 || !is_main_thread() {
            return (false, false);
        }
        let Ok(mut fc) = FURSUIT_CROWD_STATE.try_lock() else {
            return (false, false);
        };
        if fc.need_session_release {
            fc.need_session_release = false;
            release_stream_req(&mut fc.chase.req);
            release_stream_req(&mut fc.lioness.req);
            fc.chase.slot = 0;
            fc.chase.ready = false;
            fc.lioness.slot = 0;
            fc.lioness.ready = false;
            FURSUIT_CHASE_SLOT.store(0, Release);
            FURSUIT_LIONESS_SLOT.store(0, Release);
        }
        if fc.chase.ready && fc.lioness.ready {
            return (true, true);
        }
        let Some(furverts) = lookup(FURVERTS_KEY) else {
            return (false, false);
        };
        let (_, count) = Lead::count_looks_for(furverts);
        if count == 0 {
            return (false, false);
        }
        let chase_ok = step_fursuit_entry(
            &mut fc.chase,
            furverts,
            count,
            "chase",
            2,
            &FURSUIT_CHASE_SLOT,
        );
        let lioness_ok = step_fursuit_entry(
            &mut fc.lioness,
            furverts,
            count,
            "apex",
            3,
            &FURSUIT_LIONESS_SLOT,
        );
        (chase_ok, lioness_ok)
    }

    pub fn dress_ped_as_fursuit_impl(ped: u64, is_lioness: bool, is_player: bool) -> bool {
        if ped < 0x1_0000 || !HOOKS_INSTALLED.load(Acquire) || BASE.load(Relaxed) == 0 || !is_main_thread() {
            return false;
        }
        let (chase_ready, lioness_ready) = prepare_crowd_fursuits_impl();
        let ready = if is_lioness { lioness_ready } else { chase_ready };
        if !ready {
            return false;
        }
        let look_ptr = if is_lioness {
            FURSUIT_LIONESS_SLOT.load(Acquire)
        } else {
            FURSUIT_CHASE_SLOT.load(Acquire)
        };
        if look_ptr < 0x1_0000 {
            return false;
        }
        let mut call_look = Sixteen([0u8; 16]);
        if !mem_bytes(look_ptr, &mut call_look.0[..12]) {
            return false;
        }
        let (record_of_fn, dress_fn): (OutfitRecordOf, Dress) = unsafe {
            (
                std::mem::transmute(at(OUTFIT_RECORD_OF)),
                std::mem::transmute(at(DRESS)),
            )
        };
        let record = unsafe { record_of_fn(call_look.0.as_ptr()) } as usize;
        let Some(token) = mem_u64(record + 0x3d8).filter(|_| record >= 0x1_0000) else {
            return false;
        };
        let lod_flags = mem_u8(record + OUTFIT_RECORD_LOD_OFF).unwrap_or(0);
        let Some(valid_lod) = crate::hook::adjust_appearance_lod_mask(call_look.0[10], lod_flags)
        else {
            return false;
        };
        call_look.0[10] = valid_lod;
        #[repr(C, align(32))]
        struct Zero32([u8; 32]);
        let block0 = Zero32([0u8; 32]);
        let block1 = Zero32([0u8; 32]);
        let done = unsafe {
            dress_fn(
                ped,
                call_look.0.as_ptr(),
                2,
                token,
                block0.0.as_ptr(),
                block1.0.as_ptr(),
            )
        };
        if done != 0 {
            if is_player {
                let ped_rec = mem_u64(ped as usize + 0x20).unwrap_or(0) as usize;
                let jason_rec = LEAD_STATE[1].record.load(Acquire);
                let lead_idx = u8::from(jason_rec != 0 && ped_rec == jason_rec);
                FURSUIT_PLAYER_LEAD_IDX.store(lead_idx, Release);
                FURSUIT_PLAYER_PROTECT.store(true, Release);
                FURSUIT_PLAYER_IS_LIONESS.store(is_lioness, Release);
                crate::hook::schedule_external_fit_rebind(ped);
            } else if let Some(ped_rec) = mem_u64(ped as usize + 0x20).filter(|&r| r >= 0x1_0000)
                && let Some(model_h64) = mem_u64(ped_rec as usize + 0x60).filter(|&h| h != 0)
            {
                register_crowd_fursuit_npc(ped, model_h64, is_lioness);
            }
            true
        } else {
            let n = FURSUIT_DIAG_COUNT.fetch_add(1, Relaxed) + 1;
            if !is_player && (n <= 8 || n % 100 == 0) {
                let model_h64 = mem_u64(ped as usize + 0x20)
                    .filter(|&r| r >= 0x1_0000)
                    .and_then(|r| mem_u64(r as usize + 0x60))
                    .unwrap_or(0);
                log_line(&format!(
                    "fursuit crowd dress #{n} returned 0 (ped={ped:#x}, model={model_h64:#018x}, lioness={is_lioness})"
                ));
            }
            false
        }
    }

    pub fn release_crowd_fursuits_impl(restore_player: bool) {
        clear_crowd_fursuit_npcs_impl();
        FURSUIT_PLAYER_PROTECT.store(false, Release);
        FURSUIT_PLAYER_IS_LIONESS.store(false, Release);
        FURSUIT_PLAYER_LEAD_IDX.store(0, Release);
        FURSUIT_CHASE_SLOT.store(0, Release);
        FURSUIT_LIONESS_SLOT.store(0, Release);
        if let Ok(mut fc) = FURSUIT_CROWD_STATE.lock() {
            if is_main_thread() && BASE.load(Relaxed) != 0 {
                release_stream_req(&mut fc.chase.req);
                release_stream_req(&mut fc.lioness.req);
                fc.need_session_release = false;
            } else if fc.chase.req.is_some() || fc.lioness.req.is_some() {
                fc.need_session_release = true;
            }
            fc.chase.slot = 0;
            fc.chase.ready = false;
            fc.lioness.slot = 0;
            fc.lioness.ready = false;
        }
        if restore_player && is_main_thread() && HOOKS_INSTALLED.load(Acquire) && BASE.load(Relaxed) != 0 {
            let player = local_player();
            if player >= 0x1_0000 {
                let player_rec = mem_u64(player as usize + 0x20).unwrap_or(0);
                for lead in &LEAD_STATE {
                    let lead_rec = lead.record.load(Acquire) as u64;
                    if !lead.is_ready_to_wear()
                        && lead_rec >= 0x1_0000
                        && player_rec == lead_rec
                    {
                        let mut look_ptr = lead.own_look.load(Acquire);
                        if look_ptr < 0x1_0000
                            && let Some(clean) = lookup_clean_lead_look(lead_rec as usize, lead.index == 0)
                        {
                            let mut b12 = [0u8; 12];
                            b12.copy_from_slice(&clean[..12]);
                            look_ptr = alloc_immutable_look_slot(&b12);
                        }
                        if look_ptr >= 0x1_0000 {
                            let _ = ask_files_boot(lead.number.load(Acquire) as u32, look_ptr);
                            if lead.is_own_look_resident(look_ptr) {
                                let _ = lead.dress_player(look_ptr, "fursuit revert", false);
                            } else {
                                lead.request_clean_own_revert();
                            }
                        }
                        break;
                    }
                }
            }
        }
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
        CUTSCENE_MASK_HOOK_BITS.store(0, Release);
        CUTSCENE_MASK_HOOKS_ACTIVE.store(false, Release);
        set_status_note("Uninstalled");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    static STATEFUL_TEST_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn stream_req_24_win64_abi_layout_is_exact() {
        assert_eq!(std::mem::size_of::<StreamReq24>(), 24);
        assert_eq!(std::mem::offset_of!(StreamReq24, model_id), 0x04);
        assert_eq!(std::mem::offset_of!(StreamReq24, look), 0x08);
        assert_eq!(std::mem::offset_of!(StreamReq24, look) + 10, 0x12);
        assert_eq!(std::mem::offset_of!(StreamReq24, flags_14), 0x14);
    }

    #[test]
    fn alpha20_roster_groups_recent_and_ini_roundtrip_work() {
        let _guard = STATEFUL_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join("larp_pswap_a20_unit_test");
        let _ = std::fs::remove_dir_all(&dir);
        init(&dir);

        // Alpha 2.0 + Furverts/Animal-Suit cast: all story characters + Own + Other Lead!
        assert_eq!(roster(0).len(), crate::protag_roster::ALL.len() + 2);
        assert_eq!(roster(1).len(), crate::protag_roster::ALL.len() + 2);
        assert_eq!(quick(0), 8); // Lucia, Vicki, Mandy, Bae-Luxe, Roxy, Chase, Apex, Jason
        assert_eq!(quick(1), 9); // Jason, Cal, Boobie, Dre'Quan, Raul, Brian, Chase, Apex, Lucia

        // Verify group segregation & cross-gender experimental flag.
        assert_eq!(group(0, 0), Group::Own);
        assert_eq!(group(0, 1), Group::Main); // Vicki
        assert!(!other_kind(0, 1));
        assert_eq!(group(0, 5), Group::Main); // Chase (Fox Fursuit)
        assert_eq!(roster(0)[5].id, "chase");
        assert!(other_kind(0, 5));
        assert_eq!(group(0, 7), Group::Main); // Lucia as Jason
        assert_eq!(roster(0)[7].id, "jason");
        assert!(other_kind(0, 7));
        assert_eq!(roster(1)[6].id, "chase");
        assert!(!other_kind(1, 6));
        assert_eq!(roster(1)[7].id, "apex");
        assert!(!other_kind(1, 7));
        assert_eq!(roster(1)[8].id, "lucia");
        assert!(other_kind(1, 8));

        // Vicki gets 1 extra look (Base Skin).
        assert_eq!(set_character(0, 1), "Vicki");
        assert_eq!(extra_looks(0), 1);
        assert!(is_base_skin_index(0, 15, 15));
        assert!(!is_base_skin_index(0, 14, 15));

        // Picking a deep story character (Mia) from the 312+ roster works & records Recent.
        let mia_idx = roster(0)
            .iter()
            .position(|c| c.id == "mia")
            .expect("Mia present in Alpha 2.0 roster");
        assert_eq!(group(0, mia_idx), Group::Same);
        assert!(!other_kind(0, mia_idx));
        assert_eq!(set_character(0, mia_idx), "Mia");
        assert_eq!(extra_looks(0), 0);
        assert_eq!(recent(0).first().copied(), Some(mia_idx));

        // Main Cast fast-stepper wraps cleanly back to Own from deep roster pick.
        assert_eq!(cycle_character(0, 1), "Lucia (herself)");
        let name_l = cycle_character(0, 2); // Lucia -> Mandy
        assert_eq!(name_l, "Mandy");
        assert!(swapped(0));
        assert!(PENDING_DEBOUNCE.load(Relaxed));

        let name_j = cycle_character(1, 1); // Jason -> Cal
        assert_eq!(name_j, "Cal");
        assert!(swapped(1));

        let look_res = cycle_look(0, 3);
        assert_eq!(look_res, Some((3, 0)));
        assert_eq!(wardrobe(0), Wardrobe::Auto);

        assert!(!toggle_wardrobe(0));
        assert_eq!(wardrobe(0), Wardrobe::Off);
        assert!(toggle_wardrobe(0));
        assert_ne!(wardrobe(0), Wardrobe::Off);

        assert!(toggle_swap_places());
        assert!(swap_places());

        assert_eq!(summary_badge().as_deref(), Some("Mandy/Cal"));

        // By default (`persist_swap = off`), swaps are session-only so trying a character once
        // NEVER silently auto-saves/auto-applies swaps on future game launches!
        let written_default = std::fs::read_to_string(ini_path()).expect("ini written");
        assert!(written_default.contains("persist_swap = off"));
        assert!(written_default.contains("lucia = lucia"));
        assert!(written_default.contains("jason = jason"));
        assert!(written_default.contains("swap_places = off"));
        assert!(written_default.contains("lucia_recent = "));
        assert!(written_default.contains("mia"));

        // Legacy INIs without `persist_swap = on` also boot clean (only preserving was_swapped guard).
        parse_ini_text("mod = on\nlucia = mandy\njason = cal\nswap_places = on\nlucia_was_swapped = yes\n");
        assert_eq!(character(0).id, "lucia");
        assert_eq!(character(1).id, "jason");
        assert!(!swap_places());
        assert!(swapped(0));

        // Explicitly opting into `Save Swap Across Launches` persists swaps & round-trips cleanly!
        assert_eq!(cycle_character(0, 2), "Mandy");
        assert_eq!(cycle_character(1, 1), "Cal");
        assert!(toggle_swap_places());
        assert!(toggle_persist_swap());
        let written = std::fs::read_to_string(ini_path()).expect("ini written");
        assert!(written.contains("persist_swap = on"));
        assert!(written.contains("lucia = mandy"));
        assert!(written.contains("jason = cal"));
        assert!(written.contains("swap_places = on"));

        reset_both_to_default();
        assert!(!persist_swap());
        assert_eq!(character(0).id, "lucia");
        assert_eq!(character(1).id, "jason");
        assert!(!swap_places());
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

    #[test]
    fn anti_flicker_repeat_guard_stops_all_rejected_composed_spam_across_gaps_and_lod_changes() {
        let mut guard = RepeatGuard::new();
        let t0 = Instant::now();
        let ped = 0x2626_88ec0u64;
        // Real composed outfit spam observed 1,003x/session in GTA VI (`kind = 0xff0f0403`).
        let composed_a: [u8; 12] = [0x61, 0x5f, 0xca, 0x2e, 0xdf, 0xb0, 0x10, 0x58, 0x03, 0x04, 0x0f, 0xff];
        // Same outfit with a different volatile LOD byte (`0x07` instead of `0x0f`)!
        let composed_a_lod7: [u8; 12] = [0x61, 0x5f, 0xca, 0x2e, 0xdf, 0xb0, 0x10, 0x58, 0x03, 0x04, 0x07, 0xff];
        let composed_b: [u8; 12] = [0xce, 0xfb, 0x00, 0x3d, 0xdf, 0xb0, 0x10, 0x58, 0x03, 0x04, 0x0f, 0xff];
        let mandy_u64 = 0xd7c0_cdff_efe7_506bu64;
        let roxy_u64 = 0x1122_3344_5566_7788u64;

        let ka = RepeatKey::from_raw(ped, &composed_a, 2, 0, mandy_u64);
        let ka_lod7 = RepeatKey::from_raw(ped, &composed_a_lod7, 2, 0, mandy_u64);
        let kb = RepeatKey::from_raw(ped, &composed_b, 2, 0, mandy_u64);
        let ka_roxy = RepeatKey::from_raw(ped, &composed_a, 2, 0, roxy_u64);
        assert_eq!(ka, ka_lod7);

        // 1. Any rejected composed spam (in Wardrobe Off, Auto, or On!): Call #1 & #2 execute
        //    (zero hang risk), Call #3+ within 15s (including 7s natural gaps & LOD shifts!) are skipped!
        assert!(!guard.should_skip(ka, t0));
        assert!(!guard.should_skip(ka, t0 + Duration::from_millis(950)));
        assert!(guard.should_skip(ka, t0 + Duration::from_millis(1900)));
        assert!(guard.should_skip(ka_lod7, t0 + Duration::from_millis(9200))); // 7.3s gap + LOD change!

        // 2. Alternating second composed ID settles cleanly without evicting composed_a.
        assert!(!guard.should_skip(kb, t0 + Duration::from_millis(9500)));
        assert!(!guard.should_skip(kb, t0 + Duration::from_millis(10_400)));
        assert!(guard.should_skip(kb, t0 + Duration::from_millis(11_300)));
        assert!(guard.should_skip(ka, t0 + Duration::from_millis(11_500)));

        // 3. Switching target character (Mandy -> Roxy) immediately allows re-dressing!
        assert!(!guard.should_skip(ka_roxy, t0 + Duration::from_millis(11_600)));

        // 4. Non-composed (`kind != 3`) repeats within 2s are skipped immediately on Call #2.
        let non_composed: [u8; 12] = [0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x04, 0x04, 0x03, 0xff];
        let knc = RepeatKey::from_raw(ped, &non_composed, 2, 0, mandy_u64);
        assert!(!guard.should_skip(knc, t0));
        assert!(guard.should_skip(knc, t0 + Duration::from_millis(1200)));

        // 5. Distinct recomposed `look_id/filed` retries forcing the SAME `target_u64` on the SAME
        //    ped within 1500 ms are debounced cleanly (`v2.0.1` ~0.5 s flicker fix).
        let mut deb_guard = RepeatGuard::new();
        let fresh_1: [u8; 12] = [0x01, 0x00, 0x00, 0x00, 0xaa, 0x00, 0x00, 0x00, 0x03, 0x04, 0x0f, 0xff];
        let fresh_2: [u8; 12] = [0x02, 0x00, 0x00, 0x00, 0xbb, 0x00, 0x00, 0x00, 0x03, 0x04, 0x0f, 0xff];
        let fresh_3: [u8; 12] = [0x03, 0x00, 0x00, 0x00, 0xcc, 0x00, 0x00, 0x00, 0x03, 0x04, 0x0f, 0xff];
        let f1 = RepeatKey::from_raw(ped, &fresh_1, 2, 0, mandy_u64);
        let f2 = RepeatKey::from_raw(ped, &fresh_2, 2, 0, mandy_u64);
        let f3 = RepeatKey::from_raw(ped, &fresh_3, 2, 0, mandy_u64);
        assert!(!deb_guard.should_skip(f1, t0));
        assert!(deb_guard.should_skip(f2, t0 + Duration::from_millis(500)));
        assert!(deb_guard.should_skip(f3, t0 + Duration::from_millis(1000)));
        assert!(!deb_guard.should_skip(f3, t0 + Duration::from_millis(1600)));
    }

    #[test]
    fn composed_guard_fails_closed_on_worker_threads_and_blocks_bodiless_floating_shirt() {
        // Worker-thread `BUILD_PED` where `look_pieces` returns None -> MUST fail closed (false)
        // so bodiless floating T-shirt + teeth save outfits can NEVER slip through on load!
        assert!(!should_allow_composed_outfit(Wardrobe::Auto, false, false, 0, 35));
        assert!(!should_allow_composed_outfit(Wardrobe::On, false, false, 0, 35));

        // Empty `wearing_pieces` (`worn_total == 0`) -> MUST fail closed!
        assert!(!should_allow_composed_outfit(Wardrobe::Auto, true, false, 0, 0));
        assert!(!should_allow_composed_outfit(Wardrobe::On, true, false, 0, 0));

        // Bodiless save outfit (e.g. 13-20 pieces: floating shirt + teeth, only 15/35 of worn body) -> BLOCKED!
        assert!(!should_allow_composed_outfit(Wardrobe::Auto, true, false, 15, 35));
        assert!(!should_allow_composed_outfit(Wardrobe::On, true, false, 15, 35));

        // Valid full-body wardrobe outfit (28/35 pieces, >= 2/3) -> ALLOWED on On/Auto, BLOCKED on Off!
        assert!(should_allow_composed_outfit(Wardrobe::Auto, true, false, 28, 35));
        assert!(should_allow_composed_outfit(Wardrobe::On, true, false, 28, 35));
        assert!(!should_allow_composed_outfit(Wardrobe::Off, true, false, 28, 35));

        // Lucia's own body on `Wardrobe::Auto` -> BLOCKED (replaced by swapped character).
        assert!(!should_allow_composed_outfit(Wardrobe::Auto, true, true, 0, 35));
    }

    #[test]
    fn m0_wardrobe_bypass_disarms_stale_save_load_guard() {
        SAVE_LOAD_BODILESS_GUARD[0].store(true, Release);
        SAVE_LOAD_BODILESS_GUARD[1].store(true, Release);
        M0_WARDROBE_BYPASS_UNTIL_MS.store(0, Release);
        assert!(!is_m0_wardrobe_bypass_active());

        note_m0_wardrobe_activity();
        assert!(is_m0_wardrobe_bypass_active());
        assert!(!SAVE_LOAD_BODILESS_GUARD[0].load(Acquire));
        assert!(!SAVE_LOAD_BODILESS_GUARD[1].load(Acquire));

        // Clean up static test state.
        M0_WARDROBE_BYPASS_UNTIL_MS.store(0, Release);
        SAVE_LOAD_BODILESS_GUARD[0].store(true, Release);
        SAVE_LOAD_BODILESS_GUARD[1].store(true, Release);
    }

    #[test]
    fn chase_apex_and_fursuit_characters_pin_default_looks_and_hashes() {
        let _guard = STATEFUL_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join("larp_pswap_chase_fursuit_unit_test");
        let _ = std::fs::remove_dir_all(&dir);
        init(&dir);

        // Chase & Apex sit directly in Main Cast for both leads and pin their exact fursuit looks!
        let chase_j = roster(1).iter().position(|c| c.id == "chase").expect("chase in Jason roster");
        let apex_j = roster(1).iter().position(|c| c.id == "apex").expect("apex in Jason roster");
        let hoodie_j = roster(1)
            .iter()
            .position(|c| c.id == "furry_hoodie")
            .expect("furry_hoodie in Jason roster");
        let gorilla_j = roster(1)
            .iter()
            .position(|c| c.id == "gorilla_suit")
            .expect("gorilla_suit in Jason roster");
        let monster_j = roster(1)
            .iter()
            .position(|c| c.id == "swamp_monster")
            .expect("swamp_monster in Jason roster");

        assert_eq!(roster(1)[chase_j].key, FURVERTS_KEY);
        assert_eq!(roster(1)[apex_j].key, FURVERTS_KEY);
        assert_eq!(group(1, chase_j), Group::Main);
        assert_eq!(group(1, apex_j), Group::Main);

        assert_eq!(set_character(1, chase_j), "Chase (Fox Fursuit)");
        assert_eq!(look(1), 2);
        assert_eq!(wardrobe(1), Wardrobe::Off);
        assert_eq!(
            preferred_look_hashes_for_id("chase"),
            Some((0xa4b6_b621, 0xb39a_ae8e))
        );
        assert_eq!(look_display_name(FURVERTS_KEY, 2), Some("Chase (Fox Fursuit)"));

        // Direct switch from Chase -> Apex (same model key, different pinned look #3) updates cleanly!
        assert_eq!(set_character(1, apex_j), "Apex (Lioness Fursuit)");
        assert_eq!(look(1), 3);
        assert_eq!(wardrobe(1), Wardrobe::Off);
        assert_eq!(
            preferred_look_hashes_for_id("apex"),
            Some((0xcd3a_e3e5, 0x5ac3_7ccd))
        );
        assert_eq!(look_display_name(FURVERTS_KEY, 3), Some("Apex (Lioness Fursuit)"));

        assert_eq!(set_character(1, hoodie_j), "Furvert (Hoodie & Paws)");
        assert_eq!(look(1), 1);

        assert_eq!(set_character(1, gorilla_j), "Gorilla Fursuit");
        assert_eq!(look(1), 5);
        assert_eq!(roster(1)[gorilla_j].key, GORILLA_SUIT_KEY);

        assert_eq!(set_character(1, monster_j), "Swamp Monster Suit");
        assert_eq!(look(1), 3);
        assert_eq!(roster(1)[monster_j].key, SWAMP_MONSTER_KEY);

        // Opt-in persisted INI without explicit `jason_look` still restores Chase's pinned fursuit Look #2!
        parse_ini_text("mod = on\npersist_swap = on\njason = chase\n");
        assert_eq!(character(1).id, "chase");
        assert_eq!(look(1), 2);
        assert!(has_active_swap());

        // Resetting restores BOTH leads, stock Auto/On wardrobes, and clears debounce immediately!
        reset_both_to_default();
        assert!(!has_active_swap());
        assert_eq!(character(0).id, "lucia");
        assert_eq!(character(1).id, "jason");
        assert_eq!(look(0), 0);
        assert_eq!(look(1), 0);
        assert_eq!(wardrobe(0), Wardrobe::Auto);
        assert_eq!(wardrobe(1), Wardrobe::On);
        assert!(!PENDING_DEBOUNCE.load(Relaxed));
        assert!(!swapped(0));
        assert!(!swapped(1));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn clean_lead_look_skips_broken_outfit_000_and_reset_clears_was_swapped() {
        let _guard = STATEFUL_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join("larp_pswap_clean_lucia_unit_test");
        let _ = std::fs::remove_dir_all(&dir);
        init(&dir);

        // 1. Lucia look list starting with broken shared outfit_000 (`0x2f6863dd`) MUST skip it
        //    and choose a clean female-fitted Lucia outfit (never exposing boobs in Jason's shirt!).
        let lucia_ids = [
            BROKEN_SHARED_DEFAULT_LOOK_ID,
            0x1111_2222,
            0x2ecb_a5eb, // Hoodie, Pants & Shoes (Lucia) #1
            0x2fc0_cbac, // T-Shirt, Pants & Shoes (Lucia) #1 (preferred #1)
        ];
        assert_eq!(pick_clean_lead_look_index(&lucia_ids, true), 3);

        // Fallback when none of the named hashes are present still skips `0x2f6863dd`!
        let fallback_ids = [BROKEN_SHARED_DEFAULT_LOOK_ID, 0x9999_8888];
        assert_eq!(pick_clean_lead_look_index(&fallback_ids, true), 1);

        // 2. Jason look list starting with `0x2f6863dd` also skips to clean male Story Outfit!
        let jason_ids = [
            BROKEN_SHARED_DEFAULT_LOOK_ID,
            0xb955_3f0c, // Jacket, Pants & Boots (Jason)
            0x303d_6779, // Story Outfit (Jason) #1 (preferred #1)
        ];
        assert_eq!(pick_clean_lead_look_index(&jason_ids, false), 2);

        // 3. Reverting to Lucia (herself) or calling `reset_both_to_default()` clears `was_swapped`
        //    in INI so future game openings leave the user's story save outfit untouched!
        let jason_idx = roster(0).iter().position(|c| c.id == "jason").unwrap();
        set_character(0, jason_idx);
        assert!(swapped(0));
        set_character(0, 0);
        assert!(!swapped(0));
        let ini_txt = std::fs::read_to_string(ini_path()).unwrap();
        assert!(ini_txt.contains("lucia_was_swapped = no"), "ini:\n{ini_txt}");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn swapped_character_custom_wardrobe_and_effective_rig_work_cleanly() {
        let _guard = STATEFUL_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join("larp_pswap_swapped_wardrobe_test");
        let _ = std::fs::remove_dir_all(&dir);
        init(&dir);
        reset_both_to_default();

        // 1. Multi-slot clothing changes (shirt + pants + shoes + hat on a 16-piece NPC = 10/16 >= 50%)
        //    AND full store/closet outfit changes that keep swapped core pieces (`swapped_core_held >= 1`,
        //    even when stock `held == 2 / 16 < 50%`) are ALLOWED under Wardrobe::On and Wardrobe::Auto,
        //    while cold bodiless 15/35 save-loads (`swapped_core_held == 0`) stay BLOCKED.
        assert!(should_allow_composed_outfit(Wardrobe::On, true, false, 10, 16));
        assert!(should_allow_composed_outfit(Wardrobe::Auto, true, false, 10, 16));
        assert!(should_allow_composed_outfit_ex(
            Wardrobe::Auto,
            false,
            true,
            true,
            false,
            2,
            16,
            2
        ));
        assert!(should_allow_composed_outfit_ex(
            Wardrobe::On,
            false,
            true,
            true,
            false,
            2,
            16,
            1
        ));
        assert!(!should_allow_composed_outfit(Wardrobe::Auto, true, false, 15, 35));
        assert!(!should_allow_composed_outfit(Wardrobe::On, true, false, 15, 35));

        // 2. Sticky M0 Wardrobe custom-dressed swapped character keeps custom clothes even with Wardrobe::Off,
        //    even when worker-thread `BUILD_PED` cannot decode pieces (`pieces_available == false`),
        //    and strips native lead body hashes in-place for both P0 (`LUCIA_BODY`) and P1 (`JASON_BODY`).
        assert!(should_allow_composed_outfit_ex(
            Wardrobe::Off,
            true,
            true,
            true,
            false,
            6,
            35,
            0
        ));
        assert!(should_allow_composed_outfit_ex(
            Wardrobe::Off,
            true,
            true,
            true,
            false,
            0,
            0,
            2
        ));
        assert!(!should_allow_composed_outfit_ex(
            Wardrobe::Off,
            true,
            true,
            true,
            true,
            6,
            35,
            2
        ));
        assert!(!should_allow_composed_outfit_ex(
            Wardrobe::Off,
            true,
            true,
            true,
            false,
            0,
            35,
            0
        ));
        assert!(should_allow_composed_outfit_ex(
            Wardrobe::Off,
            true,
            true,
            false,
            false,
            6,
            35,
            0
        ));
        // Live gameplay off-thread store/closet pass (`bodiless_guard == false`, `pieces_available == false`):
        // ALLOWED for Wardrobe::Auto & On, BLOCKED for Wardrobe::Off; cold save-loads stay fail-CLOSED.
        assert!(should_allow_composed_outfit_ex(
            Wardrobe::Auto,
            false,
            false,
            false,
            false,
            0,
            0,
            0
        ));
        assert!(should_allow_composed_outfit_ex(
            Wardrobe::On,
            false,
            false,
            false,
            false,
            0,
            0,
            0
        ));
        assert!(!should_allow_composed_outfit_ex(
            Wardrobe::Off,
            false,
            false,
            false,
            false,
            0,
            0,
            0
        ));
        assert!(!should_allow_composed_outfit_ex(
            Wardrobe::Auto,
            false,
            true,
            false,
            false,
            0,
            0,
            0
        ));
        assert!(!should_allow_composed_outfit_ex(
            Wardrobe::On,
            false,
            true,
            false,
            false,
            0,
            0,
            0
        ));

        let vicki_core = [
            (CORE_BODYHEAD_CAT, (0xaaaa_1001, 0x0000_0001)),
            (CORE_BODYUPPERS_CAT, (0xaaaa_1002, 0x0000_0001)),
            (CORE_BODYLOWERS_CAT, (0xaaaa_1003, 0x0000_0001)),
        ];
        // Verify swapped core matching ignores colorway `var_hash`.
        assert_eq!(
            count_swapped_core_item_matches(
                &vicki_core,
                &[(0xaaaa_1001, 0xDEAD_BEEF), (0xbbbb_2002, 5)]
            ),
            1
        );
        let contaminated_custom = [
            (LUCIA_BODY[0], 1),             // accidentally pulled from female outfit/wardrobe
            (0xaaaa_1002, 1),               // Vicki upper
            (0xbbbb_2001, 3),               // New custom M0 skirt
            (0xbbbb_2002, 5),               // New custom M0 top
        ];
        let contaminated_decoded = [
            (Some(CORE_BODYHEAD_CAT), LUCIA_BODY[0]),
            (Some(CORE_BODYUPPERS_CAT), 0xaaaa_1002),
            (Some(crate::wardrobe::CAT_PANTS), 0xbbbb_2001),
            (Some(crate::wardrobe::CAT_SHIRTS), 0xbbbb_2002),
        ];
        let healed_custom =
            build_healed_swapped_custom_pieces(&vicki_core, &contaminated_custom, &contaminated_decoded);
        assert!(!healed_custom.iter().any(|&(item, _)| LUCIA_BODY.contains(&item)));
        assert!(healed_custom.contains(&(0xaaaa_1001, 1)));
        assert!(healed_custom.contains(&(0xaaaa_1003, 1)));
        assert!(healed_custom.contains(&(0xbbbb_2001, 3)));
        assert!(healed_custom.contains(&(0xbbbb_2002, 5)));

        // P1 (`Jason -> Boobie`) strips `JASON_BODY` and restores Boobie's core body alongside store garments.
        let boobie_core = [
            (CORE_BODYHEAD_CAT, (0xcccc_1001, 0x0000_0001)),
            (CORE_BODYUPPERS_CAT, (0xcccc_1002, 0x0000_0001)),
        ];
        let jason_store_pieces = [
            (JASON_BODY[0], 1),
            (0xdddd_3001, 2),
        ];
        let jason_store_decoded = [
            (Some(CORE_BODYHEAD_CAT), JASON_BODY[0]),
            (Some(crate::wardrobe::CAT_SHIRTS), 0xdddd_3001),
        ];
        let healed_jason = build_healed_swapped_custom_pieces_for_lead(
            1,
            &boobie_core,
            &jason_store_pieces,
            &jason_store_decoded,
            true,
        );
        assert!(!healed_jason.iter().any(|&(item, _)| JASON_BODY.contains(&item)));
        assert!(healed_jason.contains(&(0xcccc_1001, 1)));
        assert!(healed_jason.contains(&(0xcccc_1002, 1)));
        assert!(healed_jason.contains(&(0xdddd_3001, 2)));

        // Mandy in Bargain World (`LUCIA_BODY` + Lucia hair + Hawaiian shirt + denim shorts):
        // strips `LUCIA_BODY` AND Lucia's hair, injects Mandy's head/body/hair, keeps store clothes.
        let mandy_core = [
            (CORE_BODYHEAD_CAT, (0xeeee_1001, 0x0000_0001)),
            (CORE_BODYUPPERS_CAT, (0xeeee_1002, 0x0000_0001)),
            (CORE_BODYLOWERS_CAT, (0xeeee_1003, 0x0000_0001)),
            (crate::wardrobe::CAT_HAIR, (0xeeee_1004, 0x0000_0001)),
        ];
        let mandy_store_pieces = [
            (LUCIA_BODY[0], 1),
            (0x9999_00aa, 1), // Lucia hair injected by store preview
            (0x8888_0001, 7), // Hawaiian shirt (Red Octopus & Corals)
            (0x8888_0002, 3), // Denim shorts
        ];
        let mandy_store_decoded = [
            (Some(CORE_BODYHEAD_CAT), LUCIA_BODY[0]),
            (Some(crate::wardrobe::CAT_HAIR), 0x9999_00aa),
            (Some(crate::wardrobe::CAT_SHIRTS), 0x8888_0001),
            (Some(crate::wardrobe::CAT_SHORTS), 0x8888_0002),
        ];
        let healed_mandy = build_healed_swapped_custom_pieces_for_lead(
            0,
            &mandy_core,
            &mandy_store_pieces,
            &mandy_store_decoded,
            true,
        );
        assert!(!healed_mandy.iter().any(|&(item, _)| LUCIA_BODY.contains(&item)));
        assert!(!healed_mandy.iter().any(|&(item, _)| item == 0x9999_00aa));
        assert!(healed_mandy.contains(&(0xeeee_1001, 1)));
        assert!(healed_mandy.contains(&(0xeeee_1002, 1)));
        assert!(healed_mandy.contains(&(0xeeee_1003, 1)));
        assert!(healed_mandy.contains(&(0xeeee_1004, 1)));
        assert!(healed_mandy.contains(&(0x8888_0001, 7)));
        assert!(healed_mandy.contains(&(0x8888_0002, 3)));

        // 3. Effective MetaPed rig flips cleanly for cross-gender swaps and stays native for same-rig swaps.
        assert_eq!(active_swap_effective_mp_type(1), None);
        assert_eq!(active_swap_effective_mp_type(0), None);

        let vicki_idx = roster(0).iter().position(|c| c.id == "vicki").unwrap();
        set_character(0, vicki_idx);
        assert_eq!(active_swap_effective_mp_type(1), Some(1)); // Lucia -> Vicki (Female rig)
        assert_eq!(active_swap_character_name(1), Some("Vicki"));

        let jason_idx = roster(0).iter().position(|c| c.id == "jason").unwrap();
        set_character(0, jason_idx);
        assert_eq!(active_swap_effective_mp_type(1), Some(0)); // Lucia -> Jason (Male rig!)

        // Marking custom-dressed sets sticky flag; Restore Swapped Look & Toggle Wardrobe OFF clear it!
        mark_active_lead_custom_dressed(1);
        assert!(is_lead_custom_dressed(0));
        assert!(restore_swapped_character_look(1));
        assert!(!is_lead_custom_dressed(0));

        mark_active_lead_custom_dressed(1);
        assert!(is_lead_custom_dressed(0));
        // Lucia wardrobe starts Auto (ON) -> toggling turns it OFF, clearing custom_dressed and triggering reapply.
        assert!(!toggle_wardrobe(0));
        assert!(!is_lead_custom_dressed(0));
        assert!(FORCE_REAPPLY[0].load(Relaxed));

        reset_both_to_default();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn faceless_lucia_and_jason_save_and_wardrobe_repair_are_symmetric() {
        let _guard = STATEFUL_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        // 1. Corrupted faceless Lucia OR Jason save (non-empty composed outfit missing own body)
        //    MUST auto-repair symmetrically even after a reset or mod reinstall (`was_swapped == false`)!
        assert_eq!(
            should_auto_repair_cold_save_outfit(0, false, true, true, false, false),
            (true, true)
        );
        assert_eq!(
            should_auto_repair_cold_save_outfit(1, false, true, true, false, true),
            (true, true)
        );
        // 2. Healthy vanilla Lucia and Jason saves are NEVER touched.
        assert_eq!(
            should_auto_repair_cold_save_outfit(0, false, true, true, true, false),
            (false, false)
        );
        assert_eq!(
            should_auto_repair_cold_save_outfit(1, false, true, true, false, false),
            (false, false)
        );
        // 3. Empty/unresolved pieces handle on main thread does NOT falsely overwrite healthy save.
        assert_eq!(
            should_auto_repair_cold_save_outfit(0, false, true, false, false, false),
            (false, false)
        );
        assert_eq!(
            should_auto_repair_cold_save_outfit(1, false, true, false, false, true),
            (false, false)
        );
        // 4. Worker thread (`!pieces_available`):
        //    Both unswapped Lucia and Jason queue main-thread inspection; swapped leads fail closed.
        assert_eq!(
            should_auto_repair_cold_save_outfit(0, false, false, false, false, false),
            (false, true)
        );
        assert_eq!(
            should_auto_repair_cold_save_outfit(1, false, false, false, false, false),
            (false, true)
        );
        assert_eq!(
            should_auto_repair_cold_save_outfit(0, true, false, false, false, false),
            (true, true)
        );
        assert_eq!(
            should_auto_repair_cold_save_outfit(1, true, false, false, false, false),
            (true, true)
        );

        // 5. In-place core head/body healing preserves new wardrobe shirts/pants while restoring missing face/body!
        let own_core = [
            (CORE_BODYHEAD_CAT, (0x1111_0001, 0x0000_0001)),
            (CORE_BODYUPPERS_CAT, (0x1111_0002, 0x0000_0001)),
            (CORE_BODYLOWERS_CAT, (0x1111_0003, 0x0000_0001)),
        ];
        // Outfit has new shirt, pants, and torso/legs, but is missing `bodyhead` (faceless Jason!).
        let faceless_wardrobe = [
            (Some(crate::wardrobe::CAT_SHIRTS), 0xaaaa_0001),
            (Some(crate::wardrobe::CAT_PANTS), 0xaaaa_0002),
            (Some(CORE_BODYUPPERS_CAT), 0x1111_0002),
            (Some(CORE_BODYLOWERS_CAT), 0x1111_0003),
        ];
        assert_eq!(
            collect_missing_core_pieces_by_cat(1, &own_core, &faceless_wardrobe),
            vec![(0x1111_0001, 0x0000_0001)]
        );
        // Foreign NPC body pieces (e.g. Vicki's bodyhead/uppers/lowers sharing core category hashes
        // with Lucia!) must NOT fool `collect_missing_core_pieces_by_cat` and MUST be stripped.
        let lucia_own_core = [
            (CORE_BODYHEAD_CAT, (0x0156_dbab, 0x0000_0001)),
            (CORE_BODYUPPERS_CAT, (0x06be_d6f8, 0x0000_0001)),
            (CORE_BODYLOWERS_CAT, (0x07d2_7af3, 0x0000_0001)),
        ];
        let vicki_tainted_wardrobe = [
            (Some(CORE_BODYHEAD_CAT), 0xdead_0001),
            (Some(CORE_BODYUPPERS_CAT), 0xdead_0002),
            (Some(CORE_BODYLOWERS_CAT), 0xdead_0003),
            (Some(crate::wardrobe::CAT_SHIRTS), 0xaaaa_0001),
        ];
        let vicki_tainted_pairs = [
            (0xdead_0001, 1),
            (0xdead_0002, 1),
            (0xdead_0003, 1),
            (0xaaaa_0001, 7),
        ];
        let missing_lucia =
            collect_missing_core_pieces_by_cat(0, &lucia_own_core, &vicki_tainted_wardrobe);
        assert_eq!(
            missing_lucia,
            vec![
                (0x0156_dbab, 0x0000_0001),
                (0x06be_d6f8, 0x0000_0001),
                (0x07d2_7af3, 0x0000_0001),
            ]
        );
        assert!(has_foreign_core_body_pieces(
            0,
            &lucia_own_core,
            &vicki_tainted_wardrobe
        ));
        let healed_lucia = build_healed_look_pieces(
            0,
            &lucia_own_core,
            &vicki_tainted_pairs,
            &vicki_tainted_wardrobe,
            &missing_lucia,
            &[],
        );
        assert_eq!(
            healed_lucia,
            vec![
                (0x0156_dbab, 0x0000_0001),
                (0x06be_d6f8, 0x0000_0001),
                (0x07d2_7af3, 0x0000_0001),
                (0xaaaa_0001, 7),
            ]
        );
        assert!(!healed_lucia.iter().any(|&(item, _)| item == 0xdead_0001));
        assert!(!healed_lucia.iter().any(|&(item, _)| item == 0xdead_0002));
        assert!(!healed_lucia.iter().any(|&(item, _)| item == 0xdead_0003));
        // Issue #15 regression: Lucia losing body + hair after Mandy -> Lucia swap & clothes change
        // must inject missing native body hashes + `CAT_HAIR`, preserve custom hairstyles, and skip
        // injecting hair when full headgear/mask covers the head.
        let lucia_core_with_hair_and_limb = [
            (CORE_BODYHEAD_CAT, (0x0156_dbab, 0x0000_0001)),
            (CORE_BODYUPPERS_CAT, (0x06be_d6f8, 0x0000_0001)),
            (CORE_BODYLOWERS_CAT, (0x07d2_7af3, 0x0000_0001)),
            (crate::wardrobe::CAT_HAIR, (0xfeed_1111, 0x0000_0001)),
            (0x144e_6ee3, (0x144e_6ee3, 0x0000_0001)), // extra native LUCIA_BODY piece (even if cat=None)
        ];
        let mandy_aftermath_bald_cloth = [
            (Some(crate::wardrobe::CAT_SHIRTS), 0xaaaa_0001),
            (None, 0xbbbb_0002),
        ];
        assert_eq!(
            collect_missing_core_pieces_by_cat(
                0,
                &lucia_core_with_hair_and_limb,
                &mandy_aftermath_bald_cloth
            ),
            vec![
                (0x0156_dbab, 0x0000_0001),
                (0x06be_d6f8, 0x0000_0001),
                (0x07d2_7af3, 0x0000_0001),
                (0xfeed_1111, 0x0000_0001),
                (0x144e_6ee3, 0x0000_0001),
            ]
        );
        // Custom Lucia hairstyle (`CAT_HAIR`) + Lucia body: preserved untouched, NOT flagged foreign.
        let lucia_custom_hair_outfit = [
            (Some(CORE_BODYHEAD_CAT), 0x0156_dbab),
            (Some(CORE_BODYUPPERS_CAT), 0x06be_d6f8),
            (Some(CORE_BODYLOWERS_CAT), 0x07d2_7af3),
            (Some(crate::wardrobe::CAT_HAIR), 0x9999_8888),
            (None, 0x144e_6ee3),
        ];
        assert!(
            collect_missing_core_pieces_by_cat(
                0,
                &lucia_core_with_hair_and_limb,
                &lucia_custom_hair_outfit
            )
            .is_empty()
        );
        assert!(!has_foreign_core_body_pieces(
            0,
            &lucia_core_with_hair_and_limb,
            &lucia_custom_hair_outfit
        ));
        // Mask/helmet on head: do not inject native hair underneath headgear.
        let lucia_with_mask_no_hair = [
            (Some(CORE_BODYHEAD_CAT), 0x0156_dbab),
            (Some(CORE_BODYUPPERS_CAT), 0x06be_d6f8),
            (Some(CORE_BODYLOWERS_CAT), 0x07d2_7af3),
            (Some(crate::wardrobe::CAT_MASKS), 0x73a6_2cb1),
            (None, 0x144e_6ee3),
        ];
        assert!(
            collect_missing_core_pieces_by_cat(
                0,
                &lucia_core_with_hair_and_limb,
                &lucia_with_mask_no_hair
            )
            .is_empty()
        );
        // Full costume intentionally replaces native body pieces -> no injection!
        let full_costume = [
            (Some(COSTUME_FULL_CAT), 0xf8d3_6144),
            (Some(crate::wardrobe::CAT_MASKS), 0xc698_79c5),
        ];
        assert!(collect_missing_core_pieces_by_cat(1, &own_core, &full_costume).is_empty());

        // 6. `force_repair_protagonist_bodies` resets both leads and arms `FORCE_REAPPLY`.
        force_repair_protagonist_bodies();
        assert_eq!(character_index(0), 0);
        assert_eq!(character_index(1), 0);
        assert!(FORCE_REAPPLY[0].load(Relaxed));
        assert!(FORCE_REAPPLY[1].load(Relaxed));
    }

    #[test]
    fn cutscene_mask_shield_filters_headgear_and_auto_protects_fursuits() {
        let _guard = STATEFUL_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join("larp_pswap_cutscene_mask_unit_test");
        let _ = std::fs::remove_dir_all(&dir);
        init(&dir);
        reset_both_to_default();

        // 1. Filter removes masks, large/animal masks, hats, helmets, hoods, and fursuits while
        //    leaving unrelated categories (e.g. bags/watches) untouched.
        let input = [
            crate::wardrobe::CAT_MASKS,
            0xb8f8_d0ae,
            crate::wardrobe::CAT_BACKPACK,
            crate::wardrobe::CAT_HATS,
            crate::wardrobe::CAT_COSTUME,
            crate::wardrobe::CAT_WATCHES,
        ];
        let mut out = [0u32; 64];
        let (kept, stripped) = filter_protected_cutscene_cats(&input, &mut out);
        assert!(stripped);
        assert_eq!(kept, 2);
        assert_eq!(
            &out[..kept],
            &[crate::wardrobe::CAT_BACKPACK, crate::wardrobe::CAT_WATCHES]
        );

        // Mask-only slice collapses cleanly to count == 0 (`0x27ab720` fast no-op!).
        let mask_only = [crate::wardrobe::CAT_MASKS, 0xbf71_8b3a, 0x119f_1244];
        let (kept2, stripped2) = filter_protected_cutscene_cats(&mask_only, &mut out);
        assert!(stripped2);
        assert_eq!(kept2, 0);

        // Non-headgear slice passes through untouched (`stripped == false`).
        let non_mask = [crate::wardrobe::CAT_SHIRTS, crate::wardrobe::CAT_PANTS];
        let (kept3, stripped3) = filter_protected_cutscene_cats(&non_mask, &mut out);
        assert!(!stripped3);
        assert_eq!(kept3, 2);

        // 2. Vanilla leads default to OFF; swapping to Chase/Apex/Gorilla/Swamp auto-protects!
        assert!(!has_active_fursuit_swap());
        assert!(!should_protect_cutscene_masks(false, false, false));
        assert!(should_protect_cutscene_masks(true, false, false));
        assert!(should_protect_cutscene_masks(false, true, false));
        assert!(should_protect_cutscene_masks(false, false, true));

        let chase_idx = roster(1).iter().position(|c| c.id == "chase").expect("chase");
        set_character(1, chase_idx);
        assert!(has_active_fursuit_swap());
        reset_both_to_default();
        assert!(!has_active_fursuit_swap());

        // 3. Cutscene APPLY_OUTFIT headgear restoration re-injects stripped mask while allowing swapped hats.
        let tracked = [
            (crate::wardrobe::CAT_MASKS, 0xc698_79c5, 0x0000_0001),
            (crate::wardrobe::CAT_HATS, 0xbbbb_0001, 0x0000_0002),
        ];
        let incoming_no_mask_new_hat = [
            Some(crate::wardrobe::CAT_SHIRTS),
            Some(crate::wardrobe::CAT_HATS),
        ];
        assert_eq!(
            collect_stripped_headgear_to_restore(&tracked, &incoming_no_mask_new_hat),
            vec![(0xc698_79c5, 0x0000_0001)]
        );
        // Explicit invalidation forgets the removed headgear category cleanly.
        invalidate_unswapped_headgear_cats(&[crate::wardrobe::CAT_MASKS]);

        // 4. Item-hash protection catches raw `Dog Fursuit Head` (`0x73a6_2cb1`) on Hook #7/#8.
        assert!(is_protected_cat_or_wardrobe_item_fast(0x73a6_2cb1));
        assert_eq!(
            resolve_cat_for_invalidate(0x73a6_2cb1),
            crate::wardrobe::CAT_MASKS
        );
        let mut item_out = [0u32; 64];
        let (kept_items, stripped_item) =
            filter_protected_cutscene_cats(&[0x73a6_2cb1, crate::wardrobe::CAT_SHIRTS], &mut item_out);
        assert!(stripped_item);
        assert_eq!(kept_items, 1);
        assert_eq!(item_out[0], crate::wardrobe::CAT_SHIRTS);

        // 5. `note_equipped_headgear_item` records Dog Fursuit Head even while Cutscene Shield is OFF!
        crate::set_loop_ex(crate::hook::LOOP_EX_KEEP_CUTSCENE_MASKS, false);
        note_equipped_headgear_item(0, 0x73a6_2cb1, 0x0000_0001, 0);
        // Enable shield now and arm a deferred restore for Jason (`base_mp_type == 0`); verifying
        // the previously equipped mask is preserved and yielded cleanly once due!
        crate::set_loop_ex(crate::hook::LOOP_EX_KEEP_CUTSCENE_MASKS, true);
        PENDING_HEADGEAR_RESTORE_AFTER_MS[1].store(0, Relaxed);
        PENDING_HEADGEAR_RESTORE[1].store(true, Release);
        let due = take_due_headgear_restore_for_ped(0, now_ms().saturating_add(1000));
        assert_eq!(due, vec![(crate::wardrobe::CAT_MASKS, 0x73a6_2cb1, 0x0000_0001)]);
        crate::set_loop_ex(crate::hook::LOOP_EX_KEEP_CUTSCENE_MASKS, false);
        invalidate_unswapped_headgear_cats(&[]);

        // 6. Cold save-loads containing leftover Kids Edition / Apex Lioness (`0xf253_ef95`) or
        //    fursuit items on an unswapped protagonist are stripped BEFORE auto-heal merges core
        //    head/body parts (preventing glitched half-human/half-lioness faces!), while
        //    deliberately worn Wardrobe fursuit masks remain untouched.
        let lioness_save_pieces = [
            (0xf253_ef95u32, 0u32), // Apex Lioness Fursuit Head left in savegame
            (0xfb1e_baceu32, 0u32), // Fursuit body left in savegame
            (0x9999_0001u32, 1u32), // Normal shirt
        ];
        let lioness_save_decoded = [
            (Some(crate::wardrobe::CAT_MASKS), 0xf253_ef95u32),
            (Some(crate::wardrobe::CAT_COSTUME), 0xfb1e_baceu32),
            (Some(crate::wardrobe::CAT_SHIRTS), 0x9999_0001u32),
        ];
        let (clean_p, clean_d, stripped_flag) =
            filter_residual_fursuit_pieces(false, &[], &lioness_save_pieces, &lioness_save_decoded);
        assert!(stripped_flag);
        assert_eq!(clean_p, vec![(0x9999_0001, 1)]);
        assert_eq!(
            clean_d,
            vec![(Some(crate::wardrobe::CAT_SHIRTS), 0x9999_0001)]
        );

        // When intentionally equipped from M0 Wardrobe (`allow_fursuit=true`), keep it.
        let (kept_p, _, stripped_allow) =
            filter_residual_fursuit_pieces(true, &[], &lioness_save_pieces, &lioness_save_decoded);
        assert!(!stripped_allow);
        assert_eq!(kept_p.len(), 3);

        // 7. Healthy unswapped Jason/Lucia outfits with alternate native body hashes must NEVER
        //    be falsely stripped/replaced (`strict_own_body=false`), AND bare eyes+teeth carcasses
        //    or unstreamed `own_look` repairs must revert cleanly via `StreamReq24` instead of
        //    splicing unstreamed `own_core` onto an invisible ped!
        let jason_own_core = [
            (CORE_BODYHEAD_CAT, (0x1111_0001, 0x0000_0001)),
            (CORE_BODYUPPERS_CAT, (0x1111_0002, 0x0000_0001)),
            (CORE_BODYLOWERS_CAT, (0x1111_0003, 0x0000_0001)),
        ];
        let jason_shirt_outfit = [
            (Some(CORE_BODYHEAD_CAT), 0x8888_0001u32),
            (Some(CORE_BODYUPPERS_CAT), 0x8888_0002u32),
            (Some(CORE_BODYLOWERS_CAT), 0x8888_0003u32),
            (Some(crate::wardrobe::CAT_TSHIRTS), 0x9999_0010u32),
            (Some(crate::wardrobe::CAT_PANTS), 0x9999_0011u32),
        ];
        assert!(
            collect_missing_core_pieces_by_cat_ex(1, false, &jason_own_core, &jason_shirt_outfit)
                .is_empty()
        );
        assert!(!has_foreign_core_body_pieces_ex(
            1,
            false,
            &jason_own_core,
            &jason_shirt_outfit
        ));
        // Opposite-lead contamination (`LUCIA_BODY` item on Jason) is STILL caught even when unswapped!
        let jason_with_lucia_head = [
            (Some(CORE_BODYHEAD_CAT), LUCIA_BODY[0]),
            (Some(CORE_BODYUPPERS_CAT), 0x8888_0002u32),
            (Some(CORE_BODYLOWERS_CAT), 0x8888_0003u32),
        ];
        assert!(has_foreign_core_body_pieces_ex(
            1,
            false,
            &jason_own_core,
            &jason_with_lucia_head
        ));
        assert!(!collect_missing_core_pieces_by_cat_ex(
            1,
            false,
            &jason_own_core,
            &jason_with_lucia_head
        )
        .is_empty());

        let eyes_teeth_carcass = [(None, 0xaaaa_1111u32), (None, 0xaaaa_2222u32)];
        assert!(should_prefer_clean_own_look_revert(
            true,
            &eyes_teeth_carcass,
            3,
            true
        ));
        assert!(should_prefer_clean_own_look_revert(
            false,
            &jason_shirt_outfit,
            1,
            false
        ));
        assert!(!should_prefer_clean_own_look_revert(
            true,
            &jason_shirt_outfit,
            0,
            true
        ));

        // 8. Mid-cutscene / covered story outfit on unswapped Lucia/Jason (`CORE_BODYHEAD_CAT`
        //    present + garments, omitting `bodyuppers`/`bodylowers` under dresses/jackets/cutscene
        //    meshes) must NEVER trigger false `missing=2` auto-repair; faceless saves & post-swap
        //    (`strict_own_body=true`) still catch missing slots!
        let lucia_own_core = [
            (CORE_BODYHEAD_CAT, (0x0156_dbab, 0x0000_0001)),
            (CORE_BODYUPPERS_CAT, (0x06be_d6f8, 0x0000_0001)),
            (CORE_BODYLOWERS_CAT, (0x07d2_7af3, 0x0000_0001)),
        ];
        let lucia_covered_cutscene = [
            (Some(CORE_BODYHEAD_CAT), LUCIA_BODY[0]),
            (Some(crate::wardrobe::CAT_DRESS), 0xaaaa_2001u32),
        ];
        assert!(
            collect_missing_core_pieces_by_cat_ex(
                0,
                false,
                &lucia_own_core,
                &lucia_covered_cutscene
            )
            .is_empty()
        );
        let lucia_faceless_save = [
            (Some(crate::wardrobe::CAT_SHIRTS), 0xaaaa_0001u32),
            (Some(crate::wardrobe::CAT_PANTS), 0xaaaa_0002u32),
        ];
        assert!(
            collect_missing_core_pieces_by_cat_ex(0, false, &lucia_own_core, &lucia_faceless_save)
                .contains(&(0x0156_dbab, 0x0000_0001))
        );
        assert!(
            collect_missing_core_pieces_by_cat_ex(
                0,
                true,
                &lucia_own_core,
                &lucia_covered_cutscene
            )
            .contains(&(0x06be_d6f8, 0x0000_0001))
        );

        // 9. Cycling a swapped character's outfit index (`cycle_look`) must NOT silently turn
        //    Wardrobe OFF (`Wardrobe::Auto` / `Wardrobe::On` stay intact).
        WARDROBE[0].store(2, Relaxed);
        let _ = set_character(0, 1);
        assert_eq!(wardrobe(0), Wardrobe::Auto);
        assert!(cycle_look(0, 1).is_some());
        assert_eq!(wardrobe(0), Wardrobe::Auto);
        WARDROBE[0].store(1, Relaxed);
        assert!(cycle_look(0, 1).is_some());
        assert_eq!(wardrobe(0), Wardrobe::On);
        reset_both_to_default();

        // 10. Swapped-core snapshot ignores shared female anatomy hashes from LUCIA_BODY[3..],
        //     detects bodiless Bargain World BUY & WEAR outfits (native=false, core=0/3), skips
        //     full-body costumes, and heals Vicki's head/upper/lower/hair while keeping garments.
        let shared_female_teeth = LUCIA_BODY[3];
        let vicki_full_core = [
            (CORE_BODYHEAD_CAT, (0xaaaa_1001, 0x0000_0001)),
            (CORE_BODYUPPERS_CAT, (0xaaaa_1002, 0x0000_0001)),
            (CORE_BODYLOWERS_CAT, (0xaaaa_1003, 0x0000_0001)),
            (crate::wardrobe::CAT_HAIR, (0xaaaa_1004, 0x0000_0001)),
            (0x2222_3333, (shared_female_teeth, 0x0000_0001)),
        ];
        assert!(!has_native_lead_head_in_core(0, &vicki_full_core));
        assert!(has_native_lead_head_in_core(
            0,
            &[(CORE_BODYHEAD_CAT, (LUCIA_BODY[0], 1))]
        ));
        let vicki_preview_ok = [
            (0xaaaa_1001, 1),
            (0xaaaa_1002, 1),
            (0xaaaa_1003, 1),
            (0xaaaa_1004, 1),
            (0xbbbb_5001, 2),
        ];
        let vicki_preview_decoded = [
            (Some(CORE_BODYHEAD_CAT), 0xaaaa_1001),
            (Some(CORE_BODYUPPERS_CAT), 0xaaaa_1002),
            (Some(CORE_BODYLOWERS_CAT), 0xaaaa_1003),
            (Some(crate::wardrobe::CAT_HAIR), 0xaaaa_1004),
            (Some(crate::wardrobe::CAT_SHIRTS), 0xbbbb_5001),
        ];
        assert_eq!(
            needs_swapped_body_heal(0, &vicki_full_core, &vicki_preview_ok, &vicki_preview_decoded),
            (false, false)
        );
        let bodiless_buy_wear = [
            (shared_female_teeth, 1),
            (0xbbbb_5001, 2), // yellow crop top
            (0xbbbb_5002, 3), // jeans
        ];
        let bodiless_buy_decoded = [
            (Some(0x2222_3333), shared_female_teeth),
            (Some(crate::wardrobe::CAT_SHIRTS), 0xbbbb_5001),
            (Some(crate::wardrobe::CAT_PANTS), 0xbbbb_5002),
        ];
        assert_eq!(
            needs_swapped_body_heal(0, &vicki_full_core, &bodiless_buy_wear, &bodiless_buy_decoded),
            (true, false)
        );
        let full_costume = [(0xcccc_9001, 1)];
        let full_costume_decoded = [(Some(crate::wardrobe::CAT_COSTUME), 0xcccc_9001)];
        assert_eq!(
            needs_swapped_body_heal(0, &vicki_full_core, &full_costume, &full_costume_decoded),
            (false, false)
        );
        let healed_vicki = build_healed_swapped_custom_pieces_for_lead(
            0,
            &vicki_full_core,
            &bodiless_buy_wear,
            &bodiless_buy_decoded,
            false,
        );
        assert!(healed_vicki.contains(&(0xaaaa_1001, 1)));
        assert!(healed_vicki.contains(&(0xaaaa_1002, 1)));
        assert!(healed_vicki.contains(&(0xaaaa_1003, 1)));
        assert!(healed_vicki.contains(&(0xaaaa_1004, 1)));
        assert!(healed_vicki.contains(&(shared_female_teeth, 1)));
        assert!(healed_vicki.contains(&(0xbbbb_5001, 2)));
        assert!(healed_vicki.contains(&(0xbbbb_5002, 3)));
        assert_ne!(pieces_fingerprint(&healed_vicki), 0);

        // Updated strict native lead core excludes shared nipples hash `0x0156_dbab` and matches
        // Lucia's real upper/lower protag meshes (`0x6675_a3a8`, `0x07d2_7af3`).
        assert!(!is_strict_native_lead_core(0, 0x0156_dbab));
        assert!(is_strict_native_lead_core(0, 0x6675_a3a8));
        assert!(is_strict_native_lead_core(0, 0x07d2_7af3));
        assert!(looks_like_same_core_body(&vicki_full_core, &vicki_full_core));

        // 11. Unswapped Lucia/Jason bodiless store outfit heal (Ferruccio Tucci Finery):
        //     intact body (15/16) is untouched; floating dress + stilettos + teeth (2/16) triggers
        //     heal restoring all 16 anatomical pieces while preserving dress & stilettos;
        //     full-body costume (CAT_COSTUME) is exempt.
        let lucia_live_core: Vec<(u32, (u32, u32))> = (0..16u32)
            .map(|k| (0x3817_131d, (0x7000_0000 + k, 1)))
            .collect();
        let lucia_tucci_intact: Vec<(u32, u32)> = (0..15u32)
            .map(|k| (0x7000_0000 + k, 1))
            .chain([(0xd000_0001, 2), (0xd000_0002, 3)])
            .collect();
        let lucia_tucci_intact_dec: Vec<(Option<u32>, u32)> = lucia_tucci_intact
            .iter()
            .map(|&(ih, _)| (Some(0x3817_131d), ih))
            .collect();
        assert!(!needs_own_live_body_heal(
            &lucia_live_core,
            &lucia_tucci_intact,
            &lucia_tucci_intact_dec
        ));
        let lucia_tucci_invisible = [
            (0x7000_0000, 1), // teeth
            (0x7000_0001, 1), // eyes
            (0xd000_0001, 2), // strapless dress
            (0xd000_0002, 3), // stilettos
        ];
        let lucia_tucci_invisible_dec = [
            (Some(0x3817_131d), 0x7000_0000),
            (Some(0x3817_131d), 0x7000_0001),
            (Some(crate::wardrobe::CAT_DRESS), 0xd000_0001),
            (Some(crate::wardrobe::CAT_SHOES), 0xd000_0002),
        ];
        assert!(needs_own_live_body_heal(
            &lucia_live_core,
            &lucia_tucci_invisible,
            &lucia_tucci_invisible_dec
        ));
        let healed_lucia = build_healed_own_live_body_pieces(
            &lucia_live_core,
            &lucia_tucci_invisible,
            &lucia_tucci_invisible_dec,
        );
        for k in 0..16u32 {
            assert!(healed_lucia.contains(&(0x7000_0000 + k, 1)));
        }
        assert!(healed_lucia.contains(&(0xd000_0001, 2)));
        assert!(healed_lucia.contains(&(0xd000_0002, 3)));
        assert!(!needs_own_live_body_heal(
            &lucia_live_core,
            &full_costume,
            &full_costume_decoded
        ));

        // 12. Composer variation sync & empty-handle hard guard (`0xa9b35519:0xb138004a`).
        let mut core_to_sync = vec![
            (0x3817_131d, (0x7000_0001u32, 0u32)),
            (0x3817_131d, (0x7000_0002u32, 0xDEAD_BEEFu32)),
            (0x3817_131d, (0x7000_9999u32, 0x0000_0007u32)),
        ];
        apply_stock_var_hashes(
            &mut core_to_sync,
            &[(0x7000_0001, 0x1111_2222), (0x7000_0002, 0x3333_4444)],
        );
        assert_eq!(core_to_sync[0].1.1, 0x1111_2222);
        assert_eq!(core_to_sync[1].1.1, 0x3333_4444);
        assert_eq!(core_to_sync[2].1.1, 0x0000_0007);

        assert!(!composer_accept_count_valid(0, 25));
        assert!(!composer_accept_count_valid(2, 25));
        assert!(!composer_accept_count_valid(10, 25));
        assert!(composer_accept_count_valid(13, 25));
        assert!(composer_accept_count_valid(25, 25));
        assert!(composer_accept_count_valid(2, 2));

        // 13. Composer-native core extraction & core-presence accept validation:
        //     keeps anatomical core items (with stock var_hashes), drops removable clothes and
        //     uncomposable mp_data sub-assets, falls back when stock_pieces is empty, and
        //     allows valid partial accepts (20/44) when core body items landed in the entry.
        let stock_pieces = [
            (0x7000_0001u32, 0x1111_0001u32), // head (in live_core)
            (0x7000_0002u32, 0x1111_0002u32), // torso (in live_core)
            (0x7000_0003u32, 0x1111_0003u32), // legs (in live_core)
            (0x7000_0004u32, 0x1111_0004u32), // arms (in live_core)
            (0x8000_0001u32, 0x2222_0001u32), // shirt worn in live_all only (dropped)
            (0x8000_0002u32, 0x2222_0002u32), // non-core item not in live_all (kept)
        ];
        let live_core_with_sub = [
            (0x3817_131d, (0x7000_0001, 0)),
            (0x3817_131d, (0x7000_0002, 0)),
            (0x4492_5bfd, (0x7000_0003, 0)),
            (0x3817_131d, (0x7000_0004, 0)),
            (0x3817_131d, (0x9999_0001, 0)), // mp_data internal sub-asset (dropped)
        ];
        let live_all_with_clothes = [
            (0x7000_0001, 0),
            (0x7000_0002, 0),
            (0x7000_0003, 0),
            (0x7000_0004, 0),
            (0x9999_0001, 0),
            (0x8000_0001, 5), // removable shirt
        ];
        let native_core = extract_composer_native_core(
            &stock_pieces,
            &live_core_with_sub,
            &live_all_with_clothes,
        );
        assert!(native_core.contains(&(0x3817_131d, (0x7000_0001, 0x1111_0001))));
        assert!(native_core.contains(&(0x3817_131d, (0x7000_0002, 0x1111_0002))));
        assert!(native_core.contains(&(0x4492_5bfd, (0x7000_0003, 0x1111_0003))));
        assert!(native_core.contains(&(0x3817_131d, (0x7000_0004, 0x1111_0004))));
        assert!(native_core.iter().any(|&(_, (ih, _))| ih == 0x8000_0002));
        assert!(!native_core.iter().any(|&(_, (ih, _))| ih == 0x8000_0001));
        assert!(!native_core.iter().any(|&(_, (ih, _))| ih == 0x9999_0001));

        let fallback_core =
            extract_composer_native_core(&[], &live_core_with_sub, &live_all_with_clothes);
        assert_eq!(fallback_core.len(), live_core_with_sub.len());

        assert!(composer_accept_result_valid(20, 44, 24, 12));
        assert!(!composer_accept_result_valid(20, 44, 24, 0));
        assert!(!composer_accept_result_valid(0, 44, 24, 0));
        assert!(!composer_accept_result_valid(5, 44, 24, 5));

        // 14. Modmee default variation normalization, noise-layer strip, and anti-nude guard:
        //     `var_hash = 0` becomes `METAPED_DEFAULT_VAR` (`0x44e2_1c90`), `SRC_NOISE_LAYER`
        //     (`0xbdee_046e`) is stripped, exact `core_added_len` is returned, and
        //     `composer_preserved_clothes` blocks dressing bare body when clothes were requested.
        let core_for_nude = [
            (0x3817_131d, (0x7000_0001u32, METAPED_DEFAULT_VAR)),
            (0x3817_131d, (0x7000_0002u32, METAPED_DEFAULT_VAR)),
            (0x4492_5bfd, (0x7000_0003u32, METAPED_DEFAULT_VAR)),
            (0x3817_131d, (0x7000_0004u32, 0u32)),
        ];
        let store_with_zero_var = [
            (SRC_NOISE_LAYER, 0u32),
            (0x2b5a_b8c1u32, 0u32), // pants with var=0
            (0xd205_d43au32, 0x1234_5678u32), // shoes with explicit var
        ];
        let store_dec = [
            (None, SRC_NOISE_LAYER),
            (Some(crate::wardrobe::CAT_PANTS), 0x2b5a_b8c1u32),
            (Some(crate::wardrobe::CAT_SHOES), 0xd205_d43au32),
        ];
        let (healed_norm, core_added) = build_healed_own_live_body_pieces_with_core_len(
            &core_for_nude,
            &store_with_zero_var,
            &store_dec,
        );
        assert_eq!(core_added, 4);
        assert!(healed_norm.contains(&(0x7000_0004, METAPED_DEFAULT_VAR)));
        assert!(healed_norm.contains(&(0x2b5a_b8c1, METAPED_DEFAULT_VAR)));
        assert!(healed_norm.contains(&(0xd205_d43a, 0x1234_5678)));
        assert!(!healed_norm.iter().any(|&(ih, _)| ih == SRC_NOISE_LAYER));

        let bare_only_entry = [
            (0x7000_0001u32, METAPED_DEFAULT_VAR),
            (0x7000_0002u32, METAPED_DEFAULT_VAR),
            (0x7000_0003u32, METAPED_DEFAULT_VAR),
            (0x7000_0004u32, METAPED_DEFAULT_VAR),
        ];
        let dressed_entry = [
            (0x7000_0001u32, METAPED_DEFAULT_VAR),
            (0x2b5a_b8c1u32, METAPED_DEFAULT_VAR),
        ];
        assert!(!composer_preserved_clothes(&bare_only_entry, &healed_norm, core_added));
        assert!(composer_preserved_clothes(&dressed_entry, &healed_norm, core_added));
        assert!(composer_preserved_clothes(&bare_only_entry, &bare_only_entry, 4));

        // 15. Swapped piece builder normalization, non-clothing core retention, foreign-layer
        //     stripping (`SRC_NOISE_LAYER` + unclassified NPC anatomy/body-cut items), missing
        //     core-category detection (head/upper/lower even when >=50% non-torso pieces remain),
        //     state ring eviction, and pending-heal fingerprint deduplication.
        let sw_core_cat0 = [
            (CORE_BODYHEAD_CAT, (0x5555_0001u32, 0u32)),
            (CORE_BODYUPPERS_CAT, (0x5555_0002u32, METAPED_DEFAULT_VAR)),
            (CORE_BODYLOWERS_CAT, (0x5555_0003u32, 0x1111_0003u32)),
            (0x2b7f_9bc8u32, (0x3f39_c350u32, 0u32)), // Vicki non-clothing slot (never evicted!)
            (0u32, (0x5555_0005u32, METAPED_DEFAULT_VAR)),
            (0u32, (0x5555_0006u32, METAPED_DEFAULT_VAR)),
        ];
        let sw_store_pieces = [
            (SRC_NOISE_LAYER, 0u32),
            (0x5555_0003u32, 0x2222_0003u32), // inherits non-zero base_var
            (0x14e0_819eu32, METAPED_DEFAULT_VAR), // foreign Lucia NPC slot 0x2b7f_9bc8 (dropped!)
            (0x9d40_f390u32, METAPED_DEFAULT_VAR), // foreign Lucia shape slot 0x1e04_7664 (dropped!)
            (0x6666_0001u32, 0u32),          // unknown non-wearable item with cat == None (dropped!)
            (0x6666_0002u32, 0x3333_0002u32), // shirt
            (0xa28d_f068u32, METAPED_DEFAULT_VAR), // tattoo (0x7fea_21f5, kept!)
        ];
        let sw_store_dec = [
            (None, SRC_NOISE_LAYER),
            (Some(CORE_BODYLOWERS_CAT), 0x5555_0003u32),
            (Some(0x2b7f_9bc8u32), 0x14e0_819eu32),
            (Some(0x1e04_7664u32), 0x9d40_f390u32),
            (None, 0x6666_0001u32),
            (Some(crate::wardrobe::CAT_SHIRTS), 0x6666_0002u32),
            (Some(0x7fea_21f5u32), 0xa28d_f068u32),
        ];
        let (sw_merged, sw_core_len) = build_healed_swapped_custom_pieces_with_core_len(
            0,
            &sw_core_cat0,
            &sw_store_pieces,
            &sw_store_dec,
            false,
        );
        assert_eq!(sw_core_len, 6);
        assert!(sw_merged.contains(&(0x5555_0001, METAPED_DEFAULT_VAR)));
        assert!(sw_merged.contains(&(0x5555_0003, 0x2222_0003)));
        assert!(sw_merged.contains(&(0x3f39_c350, METAPED_DEFAULT_VAR)));
        assert!(!sw_merged.iter().any(|&(ih, _)| ih == 0x14e0_819e));
        assert!(!sw_merged.iter().any(|&(ih, _)| ih == 0x9d40_f390));
        assert!(!sw_merged.iter().any(|&(ih, _)| ih == 0x6666_0001));
        assert!(sw_merged.contains(&(0x6666_0002, 0x3333_0002)));
        assert!(sw_merged.contains(&(0xa28d_f068, METAPED_DEFAULT_VAR)));
        assert!(!sw_merged.iter().any(|&(ih, _)| ih == SRC_NOISE_LAYER));

        // Own-live heal also drops foreign non-wearable items while keeping store clothes + tattoos.
        let (own_merged, own_core_len) = build_healed_own_live_body_pieces_with_core_len(
            &sw_core_cat0,
            &sw_store_pieces,
            &sw_store_dec,
        );
        assert_eq!(own_core_len, 6);
        assert!(!own_merged.iter().any(|&(ih, _)| ih == 0x14e0_819e));
        assert!(!own_merged.iter().any(|&(ih, _)| ih == 0x9d40_f390));
        assert!(!own_merged.iter().any(|&(ih, _)| ih == 0x6666_0001));
        assert!(own_merged.contains(&(0x6666_0002, 0x3333_0002)));
        assert!(own_merged.contains(&(0xa28d_f068, METAPED_DEFAULT_VAR)));

        assert!(should_keep_store_base_piece(0x9c36_858f, Some(crate::wardrobe::CAT_SHIRTS)));
        assert!(should_keep_store_base_piece(0x5d85_91e7, Some(crate::wardrobe::CAT_PANTS)));
        assert!(should_keep_store_base_piece(0xb22b_5d81, Some(crate::wardrobe::CAT_SHOES)));
        assert!(should_keep_store_base_piece(0xa28d_f068, Some(0x7fea_21f5)));
        assert!(!should_keep_store_base_piece(SRC_NOISE_LAYER, None));
        assert!(!should_keep_store_base_piece(0x14e0_819e, Some(0x2b7f_9bc8)));
        assert!(!should_keep_store_base_piece(0xe50b_1137, Some(0x6dd0_c267)));
        assert!(!should_keep_store_base_piece(0x1959_e557, Some(0x7676_01ee)));
        assert!(!should_keep_store_base_piece(0x03ff_7512, Some(0xe740_422f)));
        assert!(!should_keep_store_base_piece(0xa58d_2940, Some(0xe52a_2d00)));
        assert!(composer_preserved_clothes(
            &[
                (0x5555_0001, METAPED_DEFAULT_VAR),
                (0x6666_0002, 0x3333_0002),
            ],
            &sw_merged,
            sw_core_len,
        ));
        assert!(!composer_preserved_clothes(
            &[(0x5555_0001, METAPED_DEFAULT_VAR)],
            &sw_merged,
            sw_core_len,
        ));

        // Missing upper torso triggers swapped & own heal even when 5/6 (>=50%) core items survive.
        let missing_upper_pieces = [
            (0x5555_0001u32, METAPED_DEFAULT_VAR),
            (0x5555_0003u32, METAPED_DEFAULT_VAR),
            (0x5555_0004u32, METAPED_DEFAULT_VAR),
            (0x5555_0005u32, METAPED_DEFAULT_VAR),
            (0x5555_0006u32, METAPED_DEFAULT_VAR),
        ];
        let missing_upper_dec = [
            (Some(CORE_BODYHEAD_CAT), 0x5555_0001u32),
            (Some(CORE_BODYLOWERS_CAT), 0x5555_0003u32),
            (None, 0x5555_0004u32),
            (None, 0x5555_0005u32),
            (None, 0x5555_0006u32),
        ];
        assert!(
            needs_swapped_body_heal(0, &sw_core_cat0, &missing_upper_pieces, &missing_upper_dec).0
        );
        assert!(needs_own_live_body_heal(
            &sw_core_cat0,
            &missing_upper_pieces,
            &missing_upper_dec
        ));

        // Full costume suppresses both swapped & own missing-upper triggers.
        let costume_dec = [
            (Some(CORE_BODYHEAD_CAT), 0x5555_0001u32),
            (Some(crate::wardrobe::CAT_COSTUME), 0x9999_0001u32),
        ];
        assert!(!needs_swapped_body_heal(0, &sw_core_cat0, &missing_upper_pieces, &costume_dec).0);
        assert!(!needs_own_live_body_heal(&sw_core_cat0, &missing_upper_pieces, &costume_dec));

        // Missing lower legs triggers swapped & own heal even when 5/6 (>=50%) core items survive.
        let missing_lower_pieces = [
            (0x5555_0001u32, METAPED_DEFAULT_VAR),
            (0x5555_0002u32, METAPED_DEFAULT_VAR),
            (0x5555_0004u32, METAPED_DEFAULT_VAR),
            (0x5555_0005u32, METAPED_DEFAULT_VAR),
            (0x5555_0006u32, METAPED_DEFAULT_VAR),
        ];
        let missing_lower_dec = [
            (Some(CORE_BODYHEAD_CAT), 0x5555_0001u32),
            (Some(CORE_BODYUPPERS_CAT), 0x5555_0002u32),
            (None, 0x5555_0004u32),
            (None, 0x5555_0005u32),
            (None, 0x5555_0006u32),
        ];
        assert!(
            needs_swapped_body_heal(0, &sw_core_cat0, &missing_lower_pieces, &missing_lower_dec).0
        );
        assert!(needs_own_live_body_heal(
            &sw_core_cat0,
            &missing_lower_pieces,
            &missing_lower_dec
        ));

        // Ring eviction & pending fingerprint deduplication.
        let mut ring = vec![10u32, 20, 30];
        assert_eq!(evict_oldest_state_if_full(&mut ring, 4), None);
        ring.push(40);
        assert_eq!(evict_oldest_state_if_full(&mut ring, 4), Some(10));
        assert_eq!(ring, vec![20, 30, 40]);
        assert!(should_skip_pending_recompose(Some(0x1234), 0x1234));
        assert!(!should_skip_pending_recompose(Some(0x1234), 0x5678));
        assert!(!should_skip_pending_recompose(None, 0x1234));
        assert!(!should_skip_pending_recompose(Some(0), 0));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
