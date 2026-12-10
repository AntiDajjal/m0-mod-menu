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
            CAT_BODYNIPPLES,
        ],
        "jackets" => {
            if cat_hash == CAT_HOODIES || !jacket_layer_over_top {
                // Pullover/zip hoodies or Replace-Top mode: clean bulky inner tops, bra & nipple overlay.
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
                    CAT_BODYNIPPLES,
                ]
            } else {
                // Open jacket/vest layered over shirt/tank: only replace other outerwear, sweatshirts & dresses.
                vec![
                    CAT_JACKETS,
                    CAT_HOODIES,
                    CAT_VESTS,
                    CAT_SWEATSHIRTS,
                    CAT_DRESS,
                    CAT_BODYNIPPLES,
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
            CAT_BODYNIPPLES,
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
// M0 v1.6.8: Full Body Clothes Mod (World NPCs + Player, Zero-Nudity & Anti-Clip Chest Fit)
// =================================================================================================

/// Full Body Clothes style presets (built from 100% verified native GTA VI MetaPed items).
pub const BURKA_STYLE_FULL_BURKA: u8 = 0;
pub const BURKA_STYLE_NIQAB: u8 = 1;
pub const BURKA_STYLE_HIJAB: u8 = 2;
pub const BURKA_STYLE_DUPATTA: u8 = 3;
pub const BURKA_STYLE_COUNT: u8 = 4;

pub const BURKA_STYLE_NAMES: [&str; 4] = [
    "Full Cover Black (Hoodie + Mask)",
    "Layered Black Coat & Mask",
    "Full Cover Black (Face Open)",
    "Modest Navy & Emerald (Face Open)",
];

/// Target scope options for Full Body Clothes Mod.
pub const BURKA_SCOPE_EVERYONE: u8 = 0;
pub const BURKA_SCOPE_ALL_WOMEN: u8 = 1;
pub const BURKA_SCOPE_WORLD_ALL: u8 = 2;
pub const BURKA_SCOPE_WORLD_WOMEN: u8 = 3;
pub const BURKA_SCOPE_PLAYER_ONLY: u8 = 4;
pub const BURKA_SCOPE_COUNT: u8 = 5;

pub const BURKA_SCOPE_NAMES: [&str; 5] = [
    "Everyone (All Peds + Player)",
    "All Women (Female NPCs + Lucia)",
    "World NPCs Only (Everyone)",
    "World Women Only (Strippers & NPCs)",
    "Player Only",
];

/// All outer wearable + revealing + bare-chest detail + hair categories trimmed AFTER Full Body
/// Clothes have landed so bikinis, nipples, shorts, tank tops, shades, or hair never clip through.
/// NEVER includes `bodyuppers`/`bodylowers`!
pub const BURKA_CLEAR_CATS: [u32; 22] = [
    CAT_SHIRTS,
    CAT_TSHIRTS,
    CAT_TANKTOPS,
    CAT_SWEATSHIRTS,
    CAT_JACKETS,
    CAT_HOODIES,
    CAT_VESTS,
    CAT_DRESS,
    CAT_PANTS,
    CAT_SHORTS,
    CAT_SKIRTS,
    CAT_UNDERWEAR_BRA,
    CAT_UNDERWEAR_BOTTOM,
    CAT_BODYNIPPLES,
    CAT_BOOTS,
    CAT_SHOES,
    CAT_HATS,
    CAT_SHADES,
    CAT_MASKS,
    CAT_GLOVES,
    CAT_WATCHES,
    CAT_HAIR,
];

/// Returns `true` if a live MetaPed (`is_player`, `mp_type`: `1 = Female`, `0 = Male`) should be
/// dressed under the selected `scope`.
#[inline]
pub fn burka_should_affect_ped(scope: u8, is_player: bool, mp_type: u8) -> bool {
    match scope % BURKA_SCOPE_COUNT {
        BURKA_SCOPE_EVERYONE => true,
        BURKA_SCOPE_ALL_WOMEN => mp_type == 1,
        BURKA_SCOPE_WORLD_ALL => !is_player,
        BURKA_SCOPE_WORLD_WOMEN => !is_player && mp_type == 1,
        BURKA_SCOPE_PLAYER_ONLY => is_player,
        _ => true,
    }
}

/// Returns the ordered list of verified native GTA VI 1.0.2.1 MetaPed item hashes
/// (`assets/trainer/names.json`) for `(style, mp_type)` (`1 = Female`, `0 = Male`).
/// Every item strictly matches its rig gender and occupies a non-conflicting category slot so
/// all layers equip cleanly together with solid dark fabrics (zero checkered/skeleton textures!).
pub fn burka_garments_for_ped(style: u8, mp_type: u8) -> &'static [u32] {
    let is_female = mp_type == 1;
    match (style % BURKA_STYLE_COUNT, is_female) {
        // 0: Full Cover Black (Solid Black Pullover Hoodie + Black Dress Pants + Boots +
        //    Black Tactical Gloves + Clean Beanie + Black Face Mask)
        (BURKA_STYLE_FULL_BURKA, true) => &[
            0x00eb_36e5, // Black Pullover Hoodie #03 (F)
            0x6e37_33f4, // Black Dress Pants #08 (F)
            0x5fbc_5b9f, // Black Boots #02 (F)
            0xd160_cba6, // Black Tactical Gloves #02 (F) — clean solid black (no skeleton print!)
            0x6e42_5b34, // Beanie Hat #02 (F) — clean snug beanie (no checkered tall hat!)
            0x5e75_d4f2, // Black Mask #01 (F) — clean black face cover (no respirator snout!)
        ],
        (BURKA_STYLE_FULL_BURKA, false) => &[
            0x01b9_ea0a, // Black Pullover Hoodie #01 (M)
            0x0e4c_e3c3, // Black Dress Pants #01 (M)
            0x2ff8_fff7, // Black Boots #01 (M)
            0x4dbf_0664, // Black Gloves #01 (M)
            0x8fc9_17c1, // Black Beanie Hat #02 (M)
            0x6fa0_a94b, // Black Mask #02 (M)
        ],
        // 1: Layered Black Coat & Mask (Black Dress Shirt + Long Black Cardigan + Full Pants + Gloves + Mask)
        (BURKA_STYLE_NIQAB, true) => &[
            0x249d_1f28, // Black Dress Shirt #04 (F)
            0x5555_e524, // Black Cardigan Jacket #01 (F)
            0xa868_84d4, // Black Dress Pants #09 (F)
            0x0173_2501, // Black Shoes #01 (F)
            0x17a4_3eea, // Black Gloves #07 (F)
            0x6e42_5b34, // Beanie Hat #02 (F)
            0xe247_3ae8, // Black Mask #04 (F)
        ],
        (BURKA_STYLE_NIQAB, false) => &[
            0xab96_d66c, // Black Pullover Hoodie #02 (M)
            0x2bdb_9191, // Black Dress Pants #02 (M)
            0x64c3_dc17, // Black Boots #03 (M)
            0x5159_87ea, // Black Gloves #02 (M)
            0xa0ee_4a34, // Black Beanie Hat #03 (M)
            0x6fa0_a94b, // Black Mask #02 (M)
        ],
        // 2: Full Cover Black (Face Open: Black Sweatshirt + Black Cardigan + Full Pants + Shoes + Beanie)
        (BURKA_STYLE_HIJAB, true) => &[
            0x324e_cb8c, // Black Crewneck Sweatshirt #01 (F)
            0x5555_e524, // Black Cardigan Jacket #01 (F)
            0xc56a_ed90, // Black Dress Pants #10 (F)
            0x0277_eb31, // Black Shoes #02 (F)
            0x6e42_5b34, // Beanie Hat #02 (F)
        ],
        (BURKA_STYLE_HIJAB, false) => &[
            0x43f5_b0c5, // Black Crewneck Sweatshirt #02 (M)
            0x4506_512d, // Black Dress Pants #03 (M)
            0x2ff8_fff7, // Black Boots #01 (M)
            0xd43f_4b5a, // Black Beanie Hat #04 (M)
        ],
        // 3: Modest Navy & Emerald (Face Open: Emerald/Navy Sweatshirt + Navy Cardigan + Black Pants + Beanie)
        (BURKA_STYLE_DUPATTA, true) => &[
            0x1dba_9c94, // Green Crewneck Sweatshirt #01 (F)
            0x85cb_7ec3, // Navy Cardigan Jacket #01 (F)
            0xe4ff_680d, // Black Dress Pants #11 (F)
            0x0999_0404, // Black Shoes #04 (F)
            0x6e42_5b34, // Beanie Hat #02 (F)
        ],
        (BURKA_STYLE_DUPATTA, false) => &[
            0x054f_2796, // Navy Crewneck Sweatshirt #01 (M)
            0x475e_ad28, // Black Dress Pants #04 (M)
            0x64c3_dc17, // Black Boots #03 (M)
            0x8fc9_17c1, // Black Beanie Hat #02 (M)
        ],
        _ => &[],
    }
}

/// Returns the exact non-worn categories to trim AFTER a Full Body Clothes ensemble has already
/// applied onto the ped — strictly excluding every category worn by `(style, mp_type)` so hair,
/// shades, bikinis, nipples, shorts & skirts are cleaned up AFTER full coverage is already on screen
/// (ZERO nude frame before equipping!).
pub fn burka_post_cleanup_cats(style: u8, mp_type: u8) -> Vec<u32> {
    let is_female = mp_type == 1;
    let worn_cats: &[u32] = match (style % BURKA_STYLE_COUNT, is_female) {
        (BURKA_STYLE_FULL_BURKA, true) => &[
            CAT_HOODIES,
            CAT_PANTS,
            CAT_BOOTS,
            CAT_GLOVES,
            CAT_HATS,
            CAT_MASKS,
        ],
        (BURKA_STYLE_FULL_BURKA, false) => &[
            CAT_HOODIES,
            CAT_PANTS,
            CAT_BOOTS,
            CAT_GLOVES,
            CAT_HATS,
            CAT_MASKS,
        ],
        (BURKA_STYLE_NIQAB, true) => &[
            CAT_SHIRTS,
            CAT_JACKETS,
            CAT_PANTS,
            CAT_SHOES,
            CAT_GLOVES,
            CAT_HATS,
            CAT_MASKS,
        ],
        (BURKA_STYLE_NIQAB, false) => &[
            CAT_HOODIES,
            CAT_PANTS,
            CAT_BOOTS,
            CAT_GLOVES,
            CAT_HATS,
            CAT_MASKS,
        ],
        (BURKA_STYLE_HIJAB, true) => &[CAT_SWEATSHIRTS, CAT_JACKETS, CAT_PANTS, CAT_SHOES, CAT_HATS],
        (BURKA_STYLE_HIJAB, false) => &[CAT_SWEATSHIRTS, CAT_PANTS, CAT_BOOTS, CAT_HATS],
        (BURKA_STYLE_DUPATTA, true) => {
            &[CAT_SWEATSHIRTS, CAT_JACKETS, CAT_PANTS, CAT_SHOES, CAT_HATS]
        }
        (BURKA_STYLE_DUPATTA, false) => &[CAT_SWEATSHIRTS, CAT_PANTS, CAT_BOOTS, CAT_HATS],
        _ => &[],
    };
    BURKA_CLEAR_CATS
        .iter()
        .copied()
        .filter(|c| !worn_cats.contains(c))
        .collect()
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
        // Scope truth table: Everyone, All Women, World All, World Women, Player Only.
        assert!(burka_should_affect_ped(BURKA_SCOPE_EVERYONE, true, 0));
        assert!(burka_should_affect_ped(BURKA_SCOPE_EVERYONE, true, 1));
        assert!(burka_should_affect_ped(BURKA_SCOPE_EVERYONE, false, 0));
        assert!(burka_should_affect_ped(BURKA_SCOPE_EVERYONE, false, 1));

        assert!(burka_should_affect_ped(BURKA_SCOPE_ALL_WOMEN, true, 1));
        assert!(burka_should_affect_ped(BURKA_SCOPE_ALL_WOMEN, false, 1));
        assert!(!burka_should_affect_ped(BURKA_SCOPE_ALL_WOMEN, true, 0));
        assert!(!burka_should_affect_ped(BURKA_SCOPE_ALL_WOMEN, false, 0));

        assert!(!burka_should_affect_ped(BURKA_SCOPE_WORLD_ALL, true, 1));
        assert!(burka_should_affect_ped(BURKA_SCOPE_WORLD_ALL, false, 0));
        assert!(burka_should_affect_ped(BURKA_SCOPE_WORLD_ALL, false, 1));

        assert!(!burka_should_affect_ped(BURKA_SCOPE_WORLD_WOMEN, true, 1));
        assert!(!burka_should_affect_ped(BURKA_SCOPE_WORLD_WOMEN, false, 0));
        assert!(burka_should_affect_ped(BURKA_SCOPE_WORLD_WOMEN, false, 1));

        assert!(burka_should_affect_ped(BURKA_SCOPE_PLAYER_ONLY, true, 0));
        assert!(burka_should_affect_ped(BURKA_SCOPE_PLAYER_ONLY, true, 1));
        assert!(!burka_should_affect_ped(BURKA_SCOPE_PLAYER_ONLY, false, 1));

        // Verify EVERY garment hash in every Burka/Niqab/Hijab/Dupatta style exists in
        // `assets/trainer/names.json`, matches its strict rig gender (`F` for 1, `M` for 0),
        // and never duplicates a category slot inside the same ensemble!
        let names_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("workspace root")
            .join("assets")
            .join("trainer");
        let _ = crate::names::reload(&names_dir);
        let all_items = crate::names::wardrobe_items();
        assert!(!all_items.is_empty(), "assets/trainer/names.json must load wardrobe_items");
        for style in 0..BURKA_STYLE_COUNT {
            for mp_type in [0u8, 1u8] {
                let items = burka_garments_for_ped(style, mp_type);
                assert!(items.len() >= 4, "style {style} mp {mp_type} must have >=4 full-cover layers");
                let mut seen_cats = Vec::new();
                for &h in items {
                    let entry = all_items
                        .iter()
                        .find(|w| w.item_hash == h)
                        .unwrap_or_else(|| {
                            panic!("missing burka garment {h:#010x} (style={style}, mp={mp_type})")
                        });
                    assert!(
                        is_gender_compatible(mp_type, &entry.gender, false),
                        "garment {} ({h:#010x}, gender={}) incompatible with mp_type={mp_type}",
                        entry.name,
                        entry.gender
                    );
                    assert!(
                        !seen_cats.contains(&entry.cat_hash),
                        "duplicate category {:#010x} in style {style} mp {mp_type}",
                        entry.cat_hash
                    );
                    seen_cats.push(entry.cat_hash);
                }
                // Post-equip cleanup list MUST NEVER remove any category actually worn by this
                // Burka/Niqab/Hijab/Dupatta ensemble!
                let cleanup = burka_post_cleanup_cats(style, mp_type);
                assert!(
                    cleanup.contains(&CAT_HAIR),
                    "burka post-cleanup must trim protruding hair after coverage lands"
                );
                for &wc in &seen_cats {
                    assert!(
                        !cleanup.contains(&wc),
                        "burka post-cleanup for style {style} mp {mp_type} must not remove worn cat {wc:#010x}"
                    );
                }
            }
        }

        // Wardrobe post-equip conflict cleanup MUST exclude the newly equipped item's own category
        // and MUST include CAT_BODYNIPPLES on covered tops so female chest never pokes through!
        let shirt_post = post_equip_conflict_cats("shirts", CAT_SHIRTS, true, false, [0; 5]);
        assert!(!shirt_post.contains(&CAT_SHIRTS));
        assert!(shirt_post.contains(&CAT_UNDERWEAR_BRA));
        assert!(shirt_post.contains(&CAT_BODYNIPPLES));
        assert!(is_covered_upper_slot("shirts", CAT_SHIRTS));
        assert!(is_covered_upper_slot("jackets", CAT_HOODIES));
        assert!(!is_covered_upper_slot("pants", CAT_PANTS));
        assert!(is_underwear_bra_slot("underwear", CAT_UNDERWEAR_BRA));
        assert!(!is_underwear_bra_slot("underwear", CAT_UNDERWEAR_BOTTOM));
        let pants_post = post_equip_conflict_cats("pants", CAT_PANTS, true, false, [0; 5]);
        assert!(!pants_post.contains(&CAT_PANTS));
        assert!(pants_post.contains(&CAT_SHORTS));
        // Full Body post-cleanup must also clear CAT_BODYNIPPLES!
        let fb_clean = burka_post_cleanup_cats(BURKA_STYLE_FULL_BURKA, 1);
        assert!(fb_clean.contains(&CAT_BODYNIPPLES));
    }
}
