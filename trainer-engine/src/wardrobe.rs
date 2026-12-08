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
pub const CAT_HAIR: u32 = 0x864b_03ae;
pub const CAT_HAIRCOLOR: u32 = 0x83bc_550a;
pub const CAT_BEARD: u32 = 0x44d2_709f;
pub const CAT_MUSTACHE: u32 = 0x1a19_ee85;
pub const CAT_STUBBLE: u32 = 0x129c_4311;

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
                // Pullover/zip hoodies or Replace-Top mode: clean bulky inner tops & bra so nothing pokes through.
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
                vec![CAT_JACKETS, CAT_HOODIES, CAT_VESTS, CAT_SWEATSHIRTS, CAT_DRESS]
            }
        }
        "dress" => vec![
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

/// Decides whether `apply_metaped_item_direct` should use native `REPLACE` (`mode_flag = 2`,
/// returns `true`) vs `MERGE` (`mode_flag = 1`, returns `false`).
///
/// Main garments & hats MUST use `REPLACE` (`2`) so RAGE's MetaPed engine executes native
/// slot exclusion + hair-under-hat / collar / shoulder fit rules; stackable accessories,
/// hair dye, open-layered jackets, and tattoos use `MERGE` (`1`) so they never strip clothes.
pub fn should_use_replace_mode(
    slot: &str,
    cat_hash: u32,
    force_stack: bool,
    smart_fit: bool,
    jacket_layer_over_top: bool,
    is_tattoo: bool,
) -> bool {
    if is_tattoo || force_stack || !smart_fit {
        return false;
    }
    let s = slot.trim().to_ascii_lowercase();
    match s.as_str() {
        "shirts" | "tshirts" | "tanktops" | "sweatshirts" | "dress" | "pants" | "shorts"
        | "skirts" | "shoes" | "hats" | "underwear" | "hair" | "beard" | "mustache" | "stubble" => {
            true
        }
        "jackets" => cat_hash == CAT_HOODIES || !jacket_layer_over_top,
        "shades" | "masks" | "watches" | "gloves" | "bags" | "haircolor" => false,
        _ => false,
    }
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
        assert!(should_use_replace_mode("shirts", CAT_SHIRTS, false, true, true, false));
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
        assert!(should_use_replace_mode("jackets", CAT_HOODIES, false, true, true, false));
    }

    #[test]
    fn footwear_clears_both_boots_and_sneakers_and_accessories_stay_merge() {
        let shoes = conflict_categories_for_item("shoes", CAT_SHOES, true, false, [0; 5]);
        assert!(shoes.contains(&CAT_BOOTS));
        assert!(shoes.contains(&CAT_SHOES));
        assert!(should_use_replace_mode("shoes", CAT_SHOES, false, true, true, false));

        let hats = conflict_categories_for_item("hats", CAT_HATS, true, false, [0; 5]);
        assert_eq!(hats, vec![CAT_HATS]);
        assert!(should_use_replace_mode("hats", CAT_HATS, false, true, true, false));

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
}
