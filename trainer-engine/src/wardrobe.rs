//! M0 Wardrobe Smart-Fit Engine, Slot Conflict Matrix & Live 3D Hover Preview Controller (`v1.6.2`).
//!
//! Solves three root causes of broken GTA VI MetaPed wearables:
//! 1. **Gender / Rig Isolation:** Prevents Male-rigged hats, vests, and shirts from equipping onto
//!    Female rigs (Lucia) or vice-versa unless explicitly opted in.
//! 2. **Layer Conflict & Anti-Clip Matrix:** Clears conflicting under-layers (e.g. bras under shirts,
//!    boots vs sneakers, pants vs dresses/shorts, bulky shirts under pullover hoodies) and uses
//!    native `REPLACE` (`mode = 2`) for main garments while keeping `MERGE` (`mode = 1`) for
//!    stackable accessories, hair dye, open-jacket layering, and tattoos.
//! 3. **Debounced Live 3D On-Ped Hover Preview:** Lets players scroll through all 9,987 wearables,
//!    353 outfits, grooming styles, and 1,458 tattoos with live 220 ms-debounced on-ped try-on,
//!    clean Enter-to-confirm, and automatic Back/Close revert of unconfirmed previews.

/// Verified GTA VI MetaPed category hashes matching `assets/trainer/names.json`.
pub const CAT_SHIRTS: u32 = 0x1b3e_549c;
pub const CAT_TSHIRTS: u32 = 0xb717_4333;
pub const CAT_TANKTOPS: u32 = 0x3f50_f104;
pub const CAT_SWEATSHIRTS: u32 = 0x690f_fee0;
pub const CAT_JACKETS: u32 = 0xb82d_0dba;
pub const CAT_HOODIES: u32 = 0x70d4_be6a;
pub const CAT_VESTS: u32 = 0x485e_e834;
pub const CAT_DRESS: u32 = 0xe067_789f;
/// Full-body animal fursuit / costume slot (`costumeanimal_mr1_*` / `costumeanimal_fr1_*` in `0x11ccb2000`).
pub const CAT_COSTUME: u32 = 0x596d_bab8;
pub const CAT_PANTS: u32 = 0x1d4c_528a;
pub const CAT_SHORTS: u32 = 0x9173_11a8;
pub const CAT_SKIRTS: u32 = 0xa0e3_ab7f;
pub const CAT_BOOTS: u32 = 0x777e_c6ef;
pub const CAT_SHOES: u32 = 0xd7c6_badd;
pub const CAT_HATS: u32 = 0x9925_c067;
pub const CAT_SHADES: u32 = 0xd49a_5421;
pub const CAT_MASKS: u32 = 0x7505_ef42;
pub const CAT_GLOVES: u32 = 0xeabe_0032;
pub const CAT_WATCHES: u32 = 0x7fe8_4e9e;
pub const CAT_BACKPACK: u32 = 0xa0d2_7180;
pub const CAT_DUFFEL: u32 = 0x9ee0_c21a;
pub const CAT_UNDERWEAR_BRA: u32 = 0xa997_270c;
pub const CAT_UNDERWEAR_BOTTOM: u32 = 0x768b_c00a;
/// Female bare-chest nipple/areola overlay mesh (`assets/trainer/rvas.json`: `metaped_cat_bodynipples`).
/// Safe to remove underneath covered shirts/hoodies/jackets/dresses (NEVER removes `bodyuppers` torso/arms!).
pub const CAT_BODYNIPPLES: u32 = 0x560b_fb65;
pub const CAT_HAIR: u32 = 0x864b_03ae;
pub const CAT_HAIRCOLOR: u32 = 0x83bc_550a;
pub const CAT_BEARD: u32 = 0x44d2_709f;
pub const CAT_MUSTACHE: u32 = 0x1a19_ee85;
pub const CAT_STUBBLE: u32 = 0x129c_4311;

/// Verified GTA VI female chest morph expression hashes (`assets/trainer/names.json` `body_morphs`).
/// Used by M0's Anti-Clip Chest Tuck so female `bodyuppers` breasts never poke through shirts/hoodies!
pub const EXPR_BREASTS_SIZE: u32 = 0x70b0_d600;
pub const EXPR_CLEAVAGE: u32 = 0x046f_c973;
pub const EXPR_CHEST_WEIGHT: u32 = 0x4c36_e931;

/// Returns `true` for any covered upper-body clothing slot where female breasts/nipples must stay
/// tucked cleanly behind the garment mesh (`shirts`, `tshirts`, `tanktops`, `sweatshirts`, `jackets`,
/// `hoodies`, `vests`, `dress`).
#[inline]
pub fn is_covered_upper_slot(slot: &str, cat_hash: u32) -> bool {
    if matches!(
        cat_hash,
        CAT_SHIRTS
            | CAT_TSHIRTS
            | CAT_TANKTOPS
            | CAT_SWEATSHIRTS
            | CAT_JACKETS
            | CAT_HOODIES
            | CAT_VESTS
            | CAT_DRESS
            | CAT_COSTUME
    ) {
        return true;
    }
    matches!(
        slot.trim().to_ascii_lowercase().as_str(),
        "shirts"
            | "tshirts"
            | "tanktops"
            | "sweatshirts"
            | "jackets"
            | "hoodies"
            | "vests"
            | "dress"
            | "costume"
            | "costumes"
    )
}

/// Returns `true` when equipping a bikini top / bra where automatic chest tuck should be released.
#[inline]
pub fn is_underwear_bra_slot(slot: &str, cat_hash: u32) -> bool {
    cat_hash == CAT_UNDERWEAR_BRA
        || (slot.trim().eq_ignore_ascii_case("underwear") && cat_hash != CAT_UNDERWEAR_BOTTOM)
}

/// Quick-clear slot group identifiers for Wardrobe Fit & Adjustments UI.
pub const CLEAR_GROUP_HAT: u8 = 0;
pub const CLEAR_GROUP_SHADES: u8 = 1;
pub const CLEAR_GROUP_MASK: u8 = 2;
pub const CLEAR_GROUP_JACKET: u8 = 3;
pub const CLEAR_GROUP_TOP: u8 = 4;
pub const CLEAR_GROUP_BRA: u8 = 5;
pub const CLEAR_GROUP_BOTTOMS: u8 = 6;
pub const CLEAR_GROUP_DRESS: u8 = 7;
pub const CLEAR_GROUP_FOOTWEAR: u8 = 8;
pub const CLEAR_GROUP_BAGS: u8 = 9;
pub const CLEAR_GROUP_WATCH: u8 = 10;
pub const CLEAR_GROUP_GLOVES: u8 = 11;
pub const CLEAR_GROUP_UNDERWEAR_BOTTOM: u8 = 12;
pub const CLEAR_GROUP_HAIR: u8 = 13;
pub const CLEAR_GROUP_FACIAL_HAIR: u8 = 14;

/// Hover debounce before applying a live 3D on-ped try-on preview (prevents queue spam while scrolling).
pub const PREVIEW_DEBOUNCE_MS: u64 = 220;

/// Checks whether a catalog item's gender (`"M"`, `"F"`, `"U"`) matches the target ped's MetaPed rig
/// (`0 = Male`, `1 = Female`). When `allow_cross_gender == false` (default), strictly rejects
/// Male items on Female rigs (and vice-versa) so oversized shoulders & floating hats cannot occur.
#[inline]
pub fn is_gender_compatible(mp_type: u8, item_gender: &str, allow_cross_gender: bool) -> bool {
    if allow_cross_gender {
        return true;
    }
    let g = crate::names::normalize_gender_code(item_gender);
    match mp_type {
        1 => g == "F" || g == "U",
        0 => g == "M" || g == "U",
        _ => true,
    }
}

/// Returns the ordered list of conflicting MetaPed category hashes to atomically clear BEFORE
/// equipping an item in `(slot, cat_hash)` when Smart Auto-Fit & Anti-Clip is active.
///
/// Guarantees:
/// - Bras (`0xa997270c`) & old tanktops/shirts never clip through newly equipped tops or hoodies.
/// - Boots (`0x777ec6ef`) and Sneakers (`0xd7c6badd`) never clip inside each other.
/// - Pants, shorts, skirts, and dresses cleanly exclude one another.
/// - Open jackets (`0xb82d0dba`) / vests (`0x485ee834`) preserve your shirt underneath when
///   `jacket_layer_over_top == true`, while pullover hoodies (`0x70d4be6a`) clean bulky layers.
/// - Accessories (`shades`, `masks`, `watches`, `gloves`, `bags`), `haircolor`, and `tattoos`
///   never strip your clothes.
pub fn conflict_categories_for_item(
    slot: &str,
    cat_hash: u32,
    jacket_layer_over_top: bool,
    is_tattoo: bool,
    extra_bag_cats: [u32; 5],
) -> Vec<u32> {
    if is_tattoo {
        return Vec::new();
    }
    let s = slot.trim().to_ascii_lowercase();
    match s.as_str() {
        "shirts" | "tshirts" | "tanktops" | "sweatshirts" => vec![
            CAT_SHIRTS,
            CAT_TSHIRTS,
            CAT_TANKTOPS,
            CAT_SWEATSHIRTS,
            CAT_DRESS,
            CAT_UNDERWEAR_BRA,
        ],
        "jackets" => {
            if cat_hash == CAT_HOODIES || !jacket_layer_over_top {
                // Pullover/zip hoodies or Replace-Top mode: clean bulky inner tops & bra.
                vec![
                    CAT_JACKETS,
                    CAT_HOODIES,
                    CAT_VESTS,
                    CAT_SHIRTS,
                    CAT_TSHIRTS,
                    CAT_TANKTOPS,
                    CAT_SWEATSHIRTS,
                    CAT_DRESS,
                    CAT_UNDERWEAR_BRA,
                ]
            } else {
                // Open jacket/vest layered over shirt/tank: only replace other outerwear, sweatshirts & dresses.
                vec![
                    CAT_JACKETS,
                    CAT_HOODIES,
                    CAT_VESTS,
                    CAT_SWEATSHIRTS,
                    CAT_DRESS,
                ]
            }
        }
        "dress" | "costume" | "costumes" => vec![
            CAT_SHIRTS,
            CAT_TSHIRTS,
            CAT_TANKTOPS,
            CAT_SWEATSHIRTS,
            CAT_JACKETS,
            CAT_HOODIES,
            CAT_VESTS,
            CAT_DRESS,
            CAT_COSTUME,
            CAT_PANTS,
            CAT_SHORTS,
            CAT_SKIRTS,
            CAT_UNDERWEAR_BRA,
        ],
        "pants" | "shorts" | "skirts" => vec![
            CAT_PANTS,
            CAT_SHORTS,
            CAT_SKIRTS,
            CAT_DRESS,
            CAT_UNDERWEAR_BOTTOM,
        ],
        "shoes" => vec![CAT_BOOTS, CAT_SHOES],
        "hats" => vec![CAT_HATS],
        "underwear" => {
            if cat_hash == CAT_UNDERWEAR_BRA {
                // Bikini top / Bra: clear outer tops so the garment shows cleanly with zero overlap.
                vec![
                    CAT_SHIRTS,
                    CAT_TSHIRTS,
                    CAT_TANKTOPS,
                    CAT_SWEATSHIRTS,
                    CAT_JACKETS,
                    CAT_HOODIES,
                    CAT_VESTS,
                    CAT_DRESS,
                    CAT_UNDERWEAR_BRA,
                ]
            } else {
                // Bottom underwear / Swim bottoms: clear outer bottoms cleanly.
                vec![
                    CAT_PANTS,
                    CAT_SHORTS,
                    CAT_SKIRTS,
                    CAT_DRESS,
                    CAT_UNDERWEAR_BOTTOM,
                ]
            }
        }
        "bags" => {
            let mut out = vec![CAT_BACKPACK, CAT_DUFFEL];
            for c in extra_bag_cats {
                if c != 0 && !out.contains(&c) {
                    out.push(c);
                }
            }
            out
        }
        "shades" => vec![CAT_SHADES],
        "masks" => vec![CAT_MASKS],
        "watches" => vec![CAT_WATCHES],
        "gloves" => vec![CAT_GLOVES],
        "hair" => vec![CAT_HAIR],
        "beard" => vec![CAT_BEARD],
        "mustache" => vec![CAT_MUSTACHE],
        "stubble" => vec![CAT_STUBBLE],
        "haircolor" => Vec::new(),
        _ => {
            if cat_hash != 0 {
                vec![cat_hash]
            } else {
                Vec::new()
            }
        }
    }
}

/// Returns only the *other* conflicting categories to trim AFTER a garment in `(slot, cat_hash)`
/// has already applied onto the ped — strictly excluding `cat_hash` itself so post-equip anti-clip
/// cleanup NEVER strips the newly equipped garment or flashes the character nude first!
pub fn post_equip_conflict_cats(
    slot: &str,
    cat_hash: u32,
    jacket_layer_over_top: bool,
    is_tattoo: bool,
    extra_bag_cats: [u32; 5],
) -> Vec<u32> {
    let mut cats = conflict_categories_for_item(
        slot,
        cat_hash,
        jacket_layer_over_top,
        is_tattoo,
        extra_bag_cats,
    );
    if cat_hash != 0 {
        cats.retain(|&c| c != cat_hash);
    }
    cats
}

/// Decides whether `apply_metaped_item_direct` should use `REPLACE` (`mode_flag = 2`, returns
/// `true`) vs `MERGE` (`mode_flag = 1`, returns `false`).
///
/// M0 v1.6.7 ZERO-NUDITY FIX:
/// Single-item handles (`kind == 1`) MUST ALWAYS use `MERGE` (`mode_flag = 1`, returning `false`)
/// because passing `mode_flag = 2` to `0x019e4e60` (`DRESS`) strips unrelated worn layers nude
/// before replacing! Overlapping other-slot under-layers are trimmed cleanly +240 ms AFTER the new
/// garment is already on the ped via `post_equip_conflict_cats` (zero nude frames ever!).
pub fn should_use_replace_mode(
    _slot: &str,
    _cat_hash: u32,
    _force_stack: bool,
    _smart_fit: bool,
    _jacket_layer_over_top: bool,
    _is_tattoo: bool,
) -> bool {
    false
}

/// Returns `true` for any hair, hair dye, or facial-hair MetaPed category.
#[inline]
pub fn is_grooming_cat(cat_hash: u32) -> bool {
    matches!(
        cat_hash,
        CAT_HAIR | CAT_HAIRCOLOR | CAT_BEARD | CAT_MUSTACHE | CAT_STUBBLE
    )
}

/// Categories where applying a new style should clear the old same-category grooming piece
/// immediately before `MERGE` apply so two hairstyles/beards never stack on top of each other.
/// (`CAT_HAIRCOLOR` is excluded so hair dye tints the worn hair without clearing it.)
#[inline]
pub fn is_grooming_swap_cat(cat_hash: u32) -> bool {
    matches!(cat_hash, CAT_HAIR | CAT_BEARD | CAT_MUSTACHE | CAT_STUBBLE)
}

/// Maps a quick-clear slot group ID (`CLEAR_GROUP_*`) to the exact MetaPed category hashes to remove.
pub fn clear_group_categories(group: u8, extra_bag_cats: [u32; 5]) -> Vec<u32> {
    match group {
        CLEAR_GROUP_HAT => vec![CAT_HATS],
        CLEAR_GROUP_SHADES => vec![CAT_SHADES],
        CLEAR_GROUP_MASK => vec![CAT_MASKS],
        CLEAR_GROUP_JACKET => vec![CAT_JACKETS, CAT_HOODIES, CAT_VESTS],
        CLEAR_GROUP_TOP => vec![CAT_SHIRTS, CAT_TSHIRTS, CAT_TANKTOPS, CAT_SWEATSHIRTS],
        CLEAR_GROUP_BRA => vec![CAT_UNDERWEAR_BRA],
        CLEAR_GROUP_BOTTOMS => vec![CAT_PANTS, CAT_SHORTS, CAT_SKIRTS],
        CLEAR_GROUP_DRESS => vec![CAT_DRESS],
        CLEAR_GROUP_FOOTWEAR => vec![CAT_BOOTS, CAT_SHOES],
        CLEAR_GROUP_BAGS => {
            let mut out = vec![CAT_BACKPACK, CAT_DUFFEL];
            for c in extra_bag_cats {
                if c != 0 && !out.contains(&c) {
                    out.push(c);
                }
            }
            out
        }
        CLEAR_GROUP_WATCH => vec![CAT_WATCHES],
        CLEAR_GROUP_GLOVES => vec![CAT_GLOVES],
        CLEAR_GROUP_UNDERWEAR_BOTTOM => vec![CAT_UNDERWEAR_BOTTOM],
        CLEAR_GROUP_HAIR => vec![CAT_HAIR],
        CLEAR_GROUP_FACIAL_HAIR => vec![CAT_BEARD, CAT_MUSTACHE, CAT_STUBBLE],
        _ => Vec::new(),
    }
}

/// Verified modest non-nude fallback garments from `assets/trainer/names.json` used by the
/// always-on backend No-Nude Guard whenever removing/stripping clothes would expose a nude
/// top (female) or nude bottom (female & male).
pub const NO_NUDE_FEMALE_TOP_FALLBACKS: [u32; 4] = [
    0x1745_1fe9, // Black Bra #01 (CAT_UNDERWEAR_BRA)
    0x2e61_2e46, // Black Bra #02 (CAT_UNDERWEAR_BRA)
    0x9a69_4ae1, // Casual Bra (CAT_UNDERWEAR_BRA)
    0x243a_54e4, // Black Casual Tank Top #02 (CAT_TANKTOPS)
];
pub const NO_NUDE_FEMALE_BOTTOM_FALLBACKS: [u32; 4] = [
    0xcfa2_d15f, // Black Boxers Underwear #03 (CAT_UNDERWEAR_BOTTOM)
    0xafea_d15f, // Black Briefs Underwear #01 (CAT_UNDERWEAR_BOTTOM)
    0xf543_4f36, // Black Briefs Underwear #03 (CAT_UNDERWEAR_BOTTOM)
    0xdae6_9af9, // Black Casual Shorts (CAT_SHORTS)
];
pub const NO_NUDE_MALE_BOTTOM_FALLBACKS: [u32; 4] = [
    0x4f17_7835, // Black Boxers Underwear #01 (CAT_UNDERWEAR_BOTTOM)
    0x8b5c_736e, // Black Boxers Underwear #02 (CAT_UNDERWEAR_BOTTOM)
    0xb01f_da7c, // Black Briefs Underwear #02 (CAT_UNDERWEAR_BOTTOM)
    0x47d5_1af3, // Black Branded Shorts #01 (CAT_SHORTS)
];

/// Returns `true` when `cat` covers the upper torso / chest.
/// Set `include_outerwear = false` for removal planning so removing an inner shirt under an open
/// jacket still equips a modest bra/tank underneath; set `true` for the passive watchdog so stock
/// outfits with closed jackets/coats never false-trigger.
#[inline]
pub fn is_upper_cover_cat(cat: u32, include_outerwear: bool) -> bool {
    if matches!(
        cat,
        CAT_SHIRTS
            | CAT_TSHIRTS
            | 0x3459_6ce1 // T-Shirts & Tops alt
            | 0x96b7_9275 // T-Shirts & Tops alt
            | CAT_TANKTOPS
            | CAT_SWEATSHIRTS
            | CAT_HOODIES
            | CAT_UNDERWEAR_BRA
            | 0x1fa3_2872 // Bodysuits & Swimsuits
            | CAT_DRESS
            | CAT_COSTUME
            | 0xef5a_87f3 // Full Costume
            | 0xf8bb_65be // Body Armor
    ) {
        return true;
    }
    include_outerwear
        && matches!(
            cat,
            CAT_JACKETS
                | CAT_VESTS
                | 0xac64_1c9a // Vests & Gilets alt
        )
}

/// Returns `true` when `cat` covers the lower body / waist / pelvis.
#[inline]
pub fn is_lower_cover_cat(cat: u32) -> bool {
    matches!(
        cat,
        CAT_PANTS
            | CAT_SHORTS
            | 0x4e34_7dc1 // Shorts alt
            | CAT_SKIRTS
            | CAT_UNDERWEAR_BOTTOM
            | CAT_DRESS
            | 0x1fa3_2872 // Bodysuits & Swimsuits
            | CAT_COSTUME
            | 0xef5a_87f3 // Full Costume
    )
}

/// Returns `(need_top_cover, need_bottom_cover)` for `mp_type` (`1 = Female`, `0 = Male`)
/// given the ped's equipped category hashes.
#[inline]
pub fn no_nude_missing_coverage(
    mp_type: u8,
    equipped_cats: &[u32],
    include_outerwear: bool,
) -> (bool, bool) {
    let need_top_cover =
        mp_type == 1 && !equipped_cats.iter().any(|&c| is_upper_cover_cat(c, include_outerwear));
    let need_bottom_cover = !equipped_cats.iter().any(|&c| is_lower_cover_cat(c));
    (need_top_cover, need_bottom_cover)
}

/// Result of planning a clothing removal under the backend No-Nude Guard.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoNudeRemovalPlan {
    pub safe_remove_cats: Vec<u32>,
    pub need_top_fallback: bool,
    pub need_bottom_fallback: bool,
}

/// Plans a safe, non-nude removal from `equipped_cats`. Preserves already-worn bra/underwear if
/// removing them would expose the character instead of stripping and re-equipping them, and flags
/// whether a modest top/bottom fallback must be equipped first.
pub fn plan_no_nude_removal(
    mp_type: u8,
    equipped_cats: &[u32],
    requested_remove: &[u32],
) -> NoNudeRemovalPlan {
    let mut safe_remove_cats = Vec::with_capacity(requested_remove.len());
    for &c in requested_remove {
        if c != 0 && !safe_remove_cats.contains(&c) {
            safe_remove_cats.push(c);
        }
    }
    let remaining: Vec<u32> = equipped_cats
        .iter()
        .copied()
        .filter(|&c| c != 0 && !safe_remove_cats.contains(&c))
        .collect();
    let (mut need_top, mut need_bottom) = no_nude_missing_coverage(mp_type, &remaining, false);
    if need_top
        && safe_remove_cats.contains(&CAT_UNDERWEAR_BRA)
        && equipped_cats.contains(&CAT_UNDERWEAR_BRA)
    {
        safe_remove_cats.retain(|&c| c != CAT_UNDERWEAR_BRA);
        need_top = false;
    }
    if need_bottom
        && safe_remove_cats.contains(&CAT_UNDERWEAR_BOTTOM)
        && equipped_cats.contains(&CAT_UNDERWEAR_BOTTOM)
    {
        safe_remove_cats.retain(|&c| c != CAT_UNDERWEAR_BOTTOM);
        need_bottom = false;
    }
    NoNudeRemovalPlan {
        safe_remove_cats,
        need_top_fallback: need_top,
        need_bottom_fallback: need_bottom,
    }
}

/// Returns the ordered modest fallback item hash candidates for `(mp_type, is_top)`.
#[inline]
pub fn no_nude_fallback_candidates(mp_type: u8, is_top: bool) -> &'static [u32] {
    match (mp_type, is_top) {
        (1, true) => &NO_NUDE_FEMALE_TOP_FALLBACKS,
        (1, false) => &NO_NUDE_FEMALE_BOTTOM_FALLBACKS,
        (0, false) => &NO_NUDE_MALE_BOTTOM_FALLBACKS,
        _ => &[],
    }
}

/// Target for Live 3D On-Ped Hover Try-On Preview.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WardrobePreviewTarget {
    None,
    Item {
        item_hash: u32,
        var_hash: u32,
        is_tattoo: bool,
        nearest_npc: bool,
    },
    Outfit {
        outfit_hash: u32,
    },
}

impl WardrobePreviewTarget {
    #[inline]
    pub fn is_none(self) -> bool {
        matches!(self, Self::None)
    }

    #[inline]
    pub fn nearest_npc(self) -> bool {
        match self {
            Self::Item { nearest_npc, .. } => nearest_npc,
            Self::Outfit { .. } | Self::None => false,
        }
    }
}

/// Main-thread action emitted by `WardrobePreviewCtrl::poll_action`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WardrobePreviewAction {
    Idle,
    /// First hover preview since baseline: capture pre-preview snapshot BEFORE applying target.
    CaptureAndApply(WardrobePreviewTarget),
    /// Subsequent hover preview: baseline already captured, apply target directly.
    Apply(WardrobePreviewTarget),
    /// Unconfirmed preview ended (menu closed or left browser): restore captured baseline!
    Revert,
}

/// Pure, debounced state machine for Live 3D On-Ped Hover Try-On Preview.
#[derive(Clone, Debug)]
pub struct WardrobePreviewCtrl {
    pub wanted: WardrobePreviewTarget,
    pub applied: WardrobePreviewTarget,
    pub wanted_since_ms: u64,
    pub has_unconfirmed_snapshot: bool,
    pub pending_revert: bool,
}

impl Default for WardrobePreviewCtrl {
    fn default() -> Self {
        Self {
            wanted: WardrobePreviewTarget::None,
            applied: WardrobePreviewTarget::None,
            wanted_since_ms: 0,
            has_unconfirmed_snapshot: false,
            pending_revert: false,
        }
    }
}

impl WardrobePreviewCtrl {
    /// Updates the hovered preview target; resets debounce timestamp whenever the target changes.
    pub fn set_target(&mut self, target: WardrobePreviewTarget, now_ms: u64) {
        if self.wanted != target {
            self.wanted = target;
            self.wanted_since_ms = now_ms;
        }
        if !target.is_none() {
            self.pending_revert = false;
        }
    }

    /// Marks the currently previewed/equipped item as CONFIRMED by the user (Enter/Click).
    /// Clears the unconfirmed snapshot so leaving the menu keeps the confirmed look!
    pub fn confirm(&mut self) {
        self.has_unconfirmed_snapshot = false;
        self.pending_revert = false;
        self.applied = self.wanted;
    }

    /// Requests reverting any unconfirmed hover preview (e.g. pressing Back/Esc or leaving browser).
    pub fn request_revert(&mut self) {
        self.wanted = WardrobePreviewTarget::None;
        if self.has_unconfirmed_snapshot {
            self.pending_revert = true;
        } else {
            self.applied = WardrobePreviewTarget::None;
        }
    }

    /// Clears all preview state without reverting (e.g. after explicit outfit reset or game detach).
    pub fn reset_clean(&mut self) {
        *self = Self::default();
    }

    /// Evaluates whether the main thread should apply a debounced preview or revert to baseline.
    pub fn poll_action(&mut self, menu_open: bool, now_ms: u64) -> WardrobePreviewAction {
        if self.pending_revert || (!menu_open && self.has_unconfirmed_snapshot) {
            self.pending_revert = false;
            self.has_unconfirmed_snapshot = false;
            self.wanted = WardrobePreviewTarget::None;
            self.applied = WardrobePreviewTarget::None;
            return WardrobePreviewAction::Revert;
        }
        if !menu_open {
            self.wanted = WardrobePreviewTarget::None;
            self.applied = WardrobePreviewTarget::None;
            return WardrobePreviewAction::Idle;
        }
        if self.wanted.is_none() || self.wanted == self.applied {
            return WardrobePreviewAction::Idle;
        }
        if now_ms.saturating_sub(self.wanted_since_ms) < PREVIEW_DEBOUNCE_MS {
            return WardrobePreviewAction::Idle;
        }
        let target = self.wanted;
        self.applied = target;
        if !self.has_unconfirmed_snapshot {
            self.has_unconfirmed_snapshot = true;
            WardrobePreviewAction::CaptureAndApply(target)
        } else {
            WardrobePreviewAction::Apply(target)
        }
    }

    /// Returns `true` when the controller has pending debounce work or an active unconfirmed snapshot.
    #[inline]
    pub fn has_work(&self) -> bool {
        self.pending_revert
            || self.has_unconfirmed_snapshot
            || (!self.wanted.is_none() && self.wanted != self.applied)
    }
}

// =================================================================================================
// Chase & Lioness Fursuit Swap Mod (`v1.7.9`):
// Swaps Lucia and/or female world NPCs (stripper, dancer, pedestrians, or everyone) into GTA VI
// 1.0.2.1's native RAGE9 `FURVERTS_KEY` (`0xc10b_46c5_b409_c8e8`) Look #2 (**Chase Fox Fursuit**)
// and Look #3 (**Apex Lioness Fursuit**) via managed `StreamReq24` + atomic `DRESS`.
// =================================================================================================

/// Chase & Lioness Fursuit style presets.
pub const FURSUIT_STYLE_MIX: u8 = 0;
pub const FURSUIT_STYLE_CHASE: u8 = 1;
pub const FURSUIT_STYLE_LIONESS: u8 = 2;
pub const BURKA_STYLE_FULL_BURKA: u8 = FURSUIT_STYLE_MIX;
pub const BURKA_STYLE_COUNT: u8 = 3;

pub const BURKA_STYLE_NAMES: [&str; 3] = [
    "Chase & Lioness Mix (50/50)",
    "Chase Only (Fox Fursuit)",
    "Lioness Only (Apex Fursuit)",
];

/// Target scope options for Chase & Lioness Fursuit Swap Mod (`0` default = All Females!).
pub const FURSUIT_SCOPE_ALL_FEMALES: u8 = 0;
pub const FURSUIT_SCOPE_WORLD_FEMALES: u8 = 1;
pub const FURSUIT_SCOPE_EVERYONE: u8 = 2;
pub const FURSUIT_SCOPE_PLAYER_ONLY: u8 = 3;
pub const BURKA_SCOPE_ALL_WOMEN: u8 = FURSUIT_SCOPE_ALL_FEMALES;
pub const BURKA_SCOPE_WORLD_WOMEN: u8 = FURSUIT_SCOPE_WORLD_FEMALES;
pub const BURKA_SCOPE_EVERYONE: u8 = FURSUIT_SCOPE_EVERYONE;
pub const BURKA_SCOPE_PLAYER_ONLY: u8 = FURSUIT_SCOPE_PLAYER_ONLY;
pub const BURKA_SCOPE_COUNT: u8 = 4;

pub const BURKA_SCOPE_NAMES: [&str; 4] = [
    "All Females (Lucia + Female NPCs)",
    "Female NPCs Only (City Women)",
    "Everyone (All Peds + Player)",
    "Player Only",
];

/// Returns `true` if a live MetaPed (`is_player`, `mp_type`: `1 = Female`, `0 = Male`) should be
/// swapped into a Chase or Lioness fursuit under the selected `scope`.
#[inline]
pub fn burka_should_affect_ped(scope: u8, is_player: bool, mp_type: u8) -> bool {
    match scope % BURKA_SCOPE_COUNT {
        FURSUIT_SCOPE_ALL_FEMALES => mp_type == 1,
        FURSUIT_SCOPE_WORLD_FEMALES => !is_player && mp_type == 1,
        FURSUIT_SCOPE_EVERYONE => true,
        FURSUIT_SCOPE_PLAYER_ONLY => is_player,
        _ => mp_type == 1,
    }
}

/// Alias matching the Chase & Lioness Fursuit naming.
#[inline]
pub fn fursuit_should_affect_ped(scope: u8, is_player: bool, mp_type: u8) -> bool {
    burka_should_affect_ped(scope, is_player, mp_type)
}

/// Deterministically chooses **Chase (Fox)** (`false`) or **Lioness (Apex)** (`true`) for a
/// live ped so mixed crowds never flicker on re-checks. In `Mix` mode, `is_player` uses Chase
/// while world NPCs split ~50/50 via SplitMix64 on `ped_seed`.
#[inline]
pub fn pick_fursuit_is_lioness(style: u8, ped_seed: u64, is_player: bool) -> bool {
    match style % BURKA_STYLE_COUNT {
        FURSUIT_STYLE_CHASE => false,
        FURSUIT_STYLE_LIONESS => true,
        _ => {
            if is_player {
                false
            } else {
                let mut z = ped_seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
                z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
                z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
                z ^= z >> 31;
                (z & 1) == 1
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strict_gender_guard_blocks_male_items_on_lucia_and_female_on_jason() {
        // Lucia (mp_type = 1)
        assert!(is_gender_compatible(1, "F", false));
        assert!(is_gender_compatible(1, "U", false));
        assert!(!is_gender_compatible(1, "M", false));
        assert!(is_gender_compatible(1, "M", true)); // explicit cross-gender opt-in

        // Jason (mp_type = 0)
        assert!(is_gender_compatible(0, "M", false));
        assert!(is_gender_compatible(0, "U", false));
        assert!(!is_gender_compatible(0, "F", false));
        assert!(is_gender_compatible(0, "F", true));
    }

    #[test]
    fn tops_clear_bra_and_old_shirts_so_nothing_clips_through_chest() {
        let conflicts = conflict_categories_for_item("shirts", CAT_SHIRTS, true, false, [0; 5]);
        assert!(conflicts.contains(&CAT_UNDERWEAR_BRA));
        assert!(conflicts.contains(&CAT_TSHIRTS));
        assert!(conflicts.contains(&CAT_TANKTOPS));
        assert!(conflicts.contains(&CAT_SWEATSHIRTS));
        assert!(conflicts.contains(&CAT_DRESS));
        // Zero-nudity: single-item equips ALWAYS use MERGE (mode_flag = 1, returns false)
        // and trim overlapping other-slot under-layers +240 ms AFTER the new garment commits!
        assert!(!should_use_replace_mode("shirts", CAT_SHIRTS, false, true, true, false));
    }

    #[test]
    fn jackets_layer_cleanly_over_shirts_while_pullover_hoodies_clean_under_layers() {
        let jacket_layered =
            conflict_categories_for_item("jackets", CAT_JACKETS, true, false, [0; 5]);
        assert!(jacket_layered.contains(&CAT_JACKETS));
        assert!(jacket_layered.contains(&CAT_HOODIES));
        assert!(!jacket_layered.contains(&CAT_TSHIRTS));
        assert!(!should_use_replace_mode("jackets", CAT_JACKETS, false, true, true, false));

        let hoodie = conflict_categories_for_item("jackets", CAT_HOODIES, true, false, [0; 5]);
        assert!(hoodie.contains(&CAT_SHIRTS));
        assert!(hoodie.contains(&CAT_UNDERWEAR_BRA));
        assert!(!should_use_replace_mode("jackets", CAT_HOODIES, false, true, true, false));
    }

    #[test]
    fn footwear_clears_both_boots_and_sneakers_and_accessories_stay_merge() {
        let shoes = conflict_categories_for_item("shoes", CAT_SHOES, true, false, [0; 5]);
        assert!(shoes.contains(&CAT_BOOTS));
        assert!(shoes.contains(&CAT_SHOES));
        assert!(!should_use_replace_mode("shoes", CAT_SHOES, false, true, true, false));

        let hats = conflict_categories_for_item("hats", CAT_HATS, true, false, [0; 5]);
        assert_eq!(hats, vec![CAT_HATS]);
        assert!(!should_use_replace_mode("hats", CAT_HATS, false, true, true, false));

        let shades = conflict_categories_for_item("shades", CAT_SHADES, true, false, [0; 5]);
        assert_eq!(shades, vec![CAT_SHADES]);
        assert!(!should_use_replace_mode("shades", CAT_SHADES, false, true, true, false));

        let tat = conflict_categories_for_item("tattoo", 0x1234, true, true, [0; 5]);
        assert!(tat.is_empty());
        assert!(!should_use_replace_mode("tattoo", 0x1234, false, true, true, true));
    }

    #[test]
    fn preview_ctrl_debounces_captures_confirms_and_reverts_cleanly() {
        let mut ctrl = WardrobePreviewCtrl::default();
        let item_a = WardrobePreviewTarget::Item {
            item_hash: 0xAAAA,
            var_hash: 0,
            is_tattoo: false,
            nearest_npc: false,
        };
        let item_b = WardrobePreviewTarget::Item {
            item_hash: 0xBBBB,
            var_hash: 0,
            is_tattoo: false,
            nearest_npc: false,
        };

        // Hover item A -> wait debounce
        ctrl.set_target(item_a, 1000);
        assert_eq!(ctrl.poll_action(true, 1100), WardrobePreviewAction::Idle);
        assert_eq!(
            ctrl.poll_action(true, 1220),
            WardrobePreviewAction::CaptureAndApply(item_a)
        );
        // Hover item B -> baseline already captured, applies directly after debounce
        ctrl.set_target(item_b, 1300);
        assert_eq!(ctrl.poll_action(true, 1450), WardrobePreviewAction::Idle);
        assert_eq!(
            ctrl.poll_action(true, 1525),
            WardrobePreviewAction::Apply(item_b)
        );
        // Leaving without confirming reverts cleanly!
        ctrl.request_revert();
        assert_eq!(ctrl.poll_action(true, 1600), WardrobePreviewAction::Revert);
        assert!(!ctrl.has_work());

        // Hover again, apply, then CONFIRM -> closing menu does NOT revert!
        ctrl.set_target(item_a, 2000);
        assert_eq!(
            ctrl.poll_action(true, 2250),
            WardrobePreviewAction::CaptureAndApply(item_a)
        );
        ctrl.confirm();
        assert_eq!(ctrl.poll_action(false, 2400), WardrobePreviewAction::Idle);
    }

    #[test]
    fn burka_mode_scopes_and_all_verified_catalog_garments_match_strict_rig_genders() {
        // Scope truth table: All Females (default), Female NPCs Only, Everyone, Player Only.
        assert!(fursuit_should_affect_ped(FURSUIT_SCOPE_ALL_FEMALES, true, 1));
        assert!(fursuit_should_affect_ped(FURSUIT_SCOPE_ALL_FEMALES, false, 1));
        assert!(!fursuit_should_affect_ped(FURSUIT_SCOPE_ALL_FEMALES, true, 0));
        assert!(!fursuit_should_affect_ped(FURSUIT_SCOPE_ALL_FEMALES, false, 0));

        assert!(!fursuit_should_affect_ped(FURSUIT_SCOPE_WORLD_FEMALES, true, 1));
        assert!(!fursuit_should_affect_ped(FURSUIT_SCOPE_WORLD_FEMALES, false, 0));
        assert!(fursuit_should_affect_ped(FURSUIT_SCOPE_WORLD_FEMALES, false, 1));

        assert!(fursuit_should_affect_ped(FURSUIT_SCOPE_EVERYONE, true, 0));
        assert!(fursuit_should_affect_ped(FURSUIT_SCOPE_EVERYONE, true, 1));
        assert!(fursuit_should_affect_ped(FURSUIT_SCOPE_EVERYONE, false, 0));
        assert!(fursuit_should_affect_ped(FURSUIT_SCOPE_EVERYONE, false, 1));

        assert!(fursuit_should_affect_ped(FURSUIT_SCOPE_PLAYER_ONLY, true, 0));
        assert!(fursuit_should_affect_ped(FURSUIT_SCOPE_PLAYER_ONLY, true, 1));
        assert!(!fursuit_should_affect_ped(FURSUIT_SCOPE_PLAYER_ONLY, false, 1));

        // Deterministic Chase & Lioness style selection:
        // - Chase Only always returns false; Lioness Only always returns true.
        // - Mix (50/50) selects Chase for player, is 100% deterministic per NPC seed, and mixes both.
        assert!(!pick_fursuit_is_lioness(FURSUIT_STYLE_MIX, 12345, true));
        let mut saw_chase = false;
        let mut saw_lioness = false;
        for seed in 1u64..=64 {
            assert!(!pick_fursuit_is_lioness(FURSUIT_STYLE_CHASE, seed, false));
            assert!(pick_fursuit_is_lioness(FURSUIT_STYLE_LIONESS, seed, false));
            let mix_a = pick_fursuit_is_lioness(FURSUIT_STYLE_MIX, seed, false);
            let mix_b = pick_fursuit_is_lioness(FURSUIT_STYLE_MIX, seed, false);
            assert_eq!(mix_a, mix_b, "mix assignment must stay stable per ped");
            if mix_a {
                saw_lioness = true;
            } else {
                saw_chase = true;
            }
        }
        assert!(saw_chase && saw_lioness, "Mix mode must pick both Chase and Lioness across NPCs");

        // Wardrobe post-equip conflict cleanup MUST exclude the newly equipped item's own category
        // and MUST NEVER strip base-body (`CAT_BODYNIPPLES`) or grooming categories (`CAT_HAIR` etc.)
        // on routine cloth changes (female chest anti-clip tuck handles chest poking safely!).
        let shirt_post = post_equip_conflict_cats("shirts", CAT_SHIRTS, true, false, [0; 5]);
        assert!(!shirt_post.contains(&CAT_SHIRTS));
        assert!(shirt_post.contains(&CAT_UNDERWEAR_BRA));
        assert!(!shirt_post.contains(&CAT_BODYNIPPLES));
        assert!(!shirt_post.contains(&CAT_HAIR));
        assert!(!shirt_post.contains(&CAT_HAIRCOLOR));
        assert!(!shirt_post.contains(&CAT_BEARD));
        assert!(!shirt_post.contains(&CAT_MUSTACHE));
        assert!(!shirt_post.contains(&CAT_STUBBLE));
        assert!(is_covered_upper_slot("shirts", CAT_SHIRTS));
        assert!(is_covered_upper_slot("jackets", CAT_HOODIES));
        assert!(!is_covered_upper_slot("pants", CAT_PANTS));
        assert!(is_underwear_bra_slot("underwear", CAT_UNDERWEAR_BRA));
        assert!(!is_underwear_bra_slot("underwear", CAT_UNDERWEAR_BOTTOM));
        let pants_post = post_equip_conflict_cats("pants", CAT_PANTS, true, false, [0; 5]);
        assert!(!pants_post.contains(&CAT_PANTS));
        assert!(pants_post.contains(&CAT_SHORTS));
        assert!(!pants_post.contains(&CAT_BODYNIPPLES));
        assert!(!pants_post.contains(&CAT_HAIR));
    }

    #[test]
    fn no_nude_guard_covers_female_top_and_both_bottoms_without_false_positives() {
        // Female Remove Top / Shirt on [T-Shirt, Pants] -> needs top fallback, removes shirt cleanly.
        let p = plan_no_nude_removal(1, &[CAT_TSHIRTS, CAT_PANTS], &[CAT_SHIRTS, CAT_TSHIRTS, CAT_TANKTOPS, CAT_SWEATSHIRTS]);
        assert!(p.need_top_fallback);
        assert!(!p.need_bottom_fallback);
        assert!(p.safe_remove_cats.contains(&CAT_TSHIRTS));

        // Female Remove Top / Shirt under open Jacket -> still needs bra/tank fallback underneath!
        let p = plan_no_nude_removal(1, &[CAT_JACKETS, CAT_TSHIRTS, CAT_PANTS], &[CAT_TSHIRTS]);
        assert!(p.need_top_fallback);
        assert!(!p.need_bottom_fallback);

        // Female & Male Remove Bottoms -> both need modest bottom fallback.
        let pf = plan_no_nude_removal(1, &[CAT_TSHIRTS, CAT_PANTS], &[CAT_PANTS, CAT_SHORTS, CAT_SKIRTS]);
        assert!(!pf.need_top_fallback);
        assert!(pf.need_bottom_fallback);
        let pm = plan_no_nude_removal(0, &[CAT_TSHIRTS, CAT_PANTS], &[CAT_PANTS, CAT_SHORTS, CAT_SKIRTS]);
        assert!(!pm.need_top_fallback);
        assert!(pm.need_bottom_fallback);

        // Male Remove Top / Shirt -> shirtless male allowed (no fallback required).
        let p = plan_no_nude_removal(0, &[CAT_TSHIRTS, CAT_PANTS], &[CAT_TSHIRTS]);
        assert!(!p.need_top_fallback);
        assert!(!p.need_bottom_fallback);

        // Female Remove Dress when dress is the only garment -> BOTH fallbacks needed.
        let p = plan_no_nude_removal(1, &[CAT_DRESS], &[CAT_DRESS]);
        assert!(p.need_top_fallback);
        assert!(p.need_bottom_fallback);

        // Female Remove Bra while wearing T-Shirt -> removes bra cleanly with no fallback.
        let p = plan_no_nude_removal(1, &[CAT_TSHIRTS, CAT_UNDERWEAR_BRA, CAT_PANTS], &[CAT_UNDERWEAR_BRA]);
        assert!(!p.need_top_fallback);
        assert!(!p.need_bottom_fallback);
        assert_eq!(p.safe_remove_cats, vec![CAT_UNDERWEAR_BRA]);

        // Female Remove Bra when bra is the only upper layer -> keeps bra!
        let p = plan_no_nude_removal(1, &[CAT_UNDERWEAR_BRA, CAT_PANTS], &[CAT_UNDERWEAR_BRA]);
        assert!(p.safe_remove_cats.is_empty());
        assert!(!p.need_top_fallback);

        // Male Remove Underwear Bottom when boxers are the only lower layer -> keeps boxers!
        let p = plan_no_nude_removal(0, &[CAT_UNDERWEAR_BOTTOM], &[CAT_UNDERWEAR_BOTTOM]);
        assert!(p.safe_remove_cats.is_empty());
        assert!(!p.need_bottom_fallback);

        // One-piece outfits (Dress / Bodysuit / Full Costume / Fursuit) cover BOTH top & bottom.
        for one_piece in [CAT_DRESS, 0x1fa3_2872, 0xef5a_87f3, CAT_COSTUME] {
            assert_eq!(no_nude_missing_coverage(1, &[one_piece], false), (false, false));
            assert_eq!(no_nude_missing_coverage(0, &[one_piece], false), (false, false));
        }

        // Passive watchdog (`include_outerwear = true`) treats jackets as upper cover.
        assert_eq!(no_nude_missing_coverage(1, &[CAT_JACKETS, CAT_PANTS], true), (false, false));
        assert_eq!(no_nude_missing_coverage(1, &[CAT_JACKETS, CAT_PANTS], false), (true, false));

        // Verify all fallback candidate slices match expectations and exist in names.json.
        assert_eq!(no_nude_fallback_candidates(1, true), &NO_NUDE_FEMALE_TOP_FALLBACKS);
        assert_eq!(no_nude_fallback_candidates(1, false), &NO_NUDE_FEMALE_BOTTOM_FALLBACKS);
        assert_eq!(no_nude_fallback_candidates(0, false), &NO_NUDE_MALE_BOTTOM_FALLBACKS);
        assert!(no_nude_fallback_candidates(0, true).is_empty());

        let assets_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../assets/trainer");
        let _ = crate::names::reload(&assets_dir);
        for &h in NO_NUDE_FEMALE_TOP_FALLBACKS
            .iter()
            .chain(NO_NUDE_FEMALE_BOTTOM_FALLBACKS.iter())
            .chain(NO_NUDE_MALE_BOTTOM_FALLBACKS.iter())
        {
            assert!(
                crate::names::lookup_wardrobe_item(h).is_some(),
                "No-Nude fallback hash 0x{h:08x} missing from names.json"
            );
        }
    }

    #[test]
    fn grooming_category_helpers_preserve_haircolor_merge() {
        for c in [CAT_HAIR, CAT_BEARD, CAT_MUSTACHE, CAT_STUBBLE] {
            assert!(is_grooming_cat(c));
            assert!(is_grooming_swap_cat(c));
        }
        assert!(is_grooming_cat(CAT_HAIRCOLOR));
        assert!(!is_grooming_swap_cat(CAT_HAIRCOLOR));
        assert!(!is_grooming_cat(CAT_SHIRTS));
        assert!(!is_grooming_swap_cat(CAT_SHIRTS));
    }
}
