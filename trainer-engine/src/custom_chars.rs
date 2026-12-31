//! M0 Custom Character Pack Loader, Layer-Order Sanitizer & Conflict Cleaner.
//!
//! Loads drop-in Custom Character Packs (`schema_version: 1`) from disk (`character.json` +
//! sibling `outfits/*.json`), automatically fixes common authoring pitfalls (backwards hat/hair or
//! jacket/shirt ordering, conflicting base-outfit footwear/facial-hair/outerwear layers, and
//! `body_height_cm` vs default `player_scale: 1.0` clobbering), and provides built-in fallback
//! packs so characters like **Arthur Morgan** work immediately out of the box while allowing live
//! disk overrides and additions.

use std::path::{Path, PathBuf};

use crate::names::{JsonParser, JsonValue};
use crate::trainer::SavedOutfit;
use crate::wardrobe::{
    CAT_BEARD, CAT_BODYNIPPLES, CAT_BOOTS, CAT_COSTUME, CAT_DRESS, CAT_GLOVES, CAT_HATS, CAT_HAIR,
    CAT_HAIRCOLOR, CAT_HOODIES, CAT_JACKETS, CAT_MASKS, CAT_MUSTACHE, CAT_PANTS, CAT_SHADES,
    CAT_SHIRTS, CAT_SHOES, CAT_SHORTS, CAT_SKIRTS, CAT_STUBBLE, CAT_SWEATSHIRTS, CAT_TANKTOPS,
    CAT_TSHIRTS, CAT_UNDERWEAR_BRA, CAT_VESTS,
};

/// Verified GTA VI 1.0.2.1 Story Mode protagonist 64-bit model keys.
pub const MODEL_HASH_LUCIA: u64 = 0x6b13_b6b4_3f95_9856; // player_story000_00
pub const MODEL_HASH_JASON: u64 = 0xfbf1_dae4_1545_b75d; // player_story000_01

/// Protected base-body MetaPed categories that MUST NEVER be stripped (prevents invisible torso/legs/head).
const PROTECTED_BODY_CATS: &[u32] = &[
    0x378a_d10c, // bodyuppers (torso/arms)
    0x610a_7b17, // bodylowers (legs)
    0x3b65_9f70, // bodyhead / head base
];

/// A single playable outfit variant inside a Custom Character Pack.
#[derive(Clone, Debug, PartialEq)]
pub struct CustomCharOutfit {
    pub name: String,
    pub base_outfit_hash: u32,
    /// `0 = Male`, `1 = Female`, `0xFF = Any`
    pub metaped_type: u8,
    /// Ordered `(item_hash, var_hash)` pairs sorted into safe RAGE9 layering order.
    pub items: Vec<(u32, u32)>,
    /// Safe post-equip categories to trim AFTER items commit (zero nudity, zero clipping).
    pub strip_cats: Vec<u32>,
    pub body_fat: f32,
    pub body_muscle: f32,
    pub body_height_cm: u16,
    pub player_scale: f32,
    pub granular_morphs: Vec<(u32, f32)>,
}

/// A discovered Custom Character Pack (`character.json` + optional `outfits/*.json`).
#[derive(Clone, Debug, PartialEq)]
pub struct CustomCharPack {
    pub id: String,
    pub name: String,
    pub author: String,
    pub version: String,
    pub tier: u8,
    /// `0 = Male`, `1 = Female`, `0xFF = Any`
    pub rig_mp_type: u8,
    pub model_name: String,
    pub model_hash64: u64,
    pub source_tag: String,
    pub outfits: Vec<CustomCharOutfit>,
}

/// Self-contained main-thread execution payload for applying a Custom Character or Saved Look
/// atomically (auto-rig swap if needed -> base outfit -> ordered items -> batched physique/morphs
/// -> post-equip anti-clip cleanup & fit rebind).
#[derive(Clone, Debug)]
pub struct CustomCharApplySpec {
    pub label: String,
    /// Optional 64-bit model hash to swap into first when player's active rig doesn't match `required_mp_type`.
    pub target_model_hash64: u64,
    /// `0 = Male`, `1 = Female`, `0xFF = Any`
    pub required_mp_type: u8,
    pub base_outfit_hash: u32,
    pub items: Vec<(u32, u32)>,
    pub strip_cats: Vec<u32>,
    pub body_fat: f32,
    pub body_muscle: f32,
    pub body_height_cm: u16,
    pub player_scale: f32,
    pub granular_morphs: Vec<(u32, f32)>,
    pub nearest_npc: bool,
    /// When `true` (Saved Outfit presets) and a Protagonist Swap is active, layer ONLY clothing
    /// garments + body morphs onto the swapped character without resetting their swapped face/head!
    pub preserve_swapped_head: bool,
}

impl CustomCharPack {
    /// Builds an atomic `CustomCharApplySpec` for `outfit_idx` (clamped safely).
    pub fn build_apply_spec(&self, outfit_idx: usize, nearest_npc: bool) -> Option<CustomCharApplySpec> {
        let outfit = self.outfits.get(outfit_idx)?;
        let req_mp = if outfit.metaped_type <= 1 {
            outfit.metaped_type
        } else {
            self.rig_mp_type
        };
        let target_model = if self.model_hash64 != 0 {
            self.model_hash64
        } else {
            default_model_hash_for_mp_type(req_mp)
        };
        Some(CustomCharApplySpec {
            label: format!("{} — {}", self.name, outfit.name),
            target_model_hash64: target_model,
            required_mp_type: req_mp,
            base_outfit_hash: outfit.base_outfit_hash,
            items: outfit.items.clone(),
            strip_cats: outfit.strip_cats.clone(),
            body_fat: outfit.body_fat,
            body_muscle: outfit.body_muscle,
            body_height_cm: outfit.body_height_cm,
            player_scale: outfit.player_scale,
            granular_morphs: outfit.granular_morphs.clone(),
            nearest_npc,
            preserve_swapped_head: false,
        })
    }
}

/// Converts a persisted `SavedOutfit` JSON preset into the exact same atomic, bug-free
/// `CustomCharApplySpec` (fixing layer ordering, boot/shoe & facial-hair cleanup, Lucia<->Jason
/// rig safety, and height-vs-scale preservation).
pub fn spec_from_saved_outfit(saved: &SavedOutfit, nearest_npc: bool) -> CustomCharApplySpec {
    let mut items = saved.items.clone();
    sort_items_for_safe_layering(&mut items, &[]);
    let strip_cats = compute_safe_post_strip_cats(&items, &[], &[], saved.metaped_type);
    CustomCharApplySpec {
        label: saved.name.clone(),
        target_model_hash64: default_model_hash_for_mp_type(saved.metaped_type),
        required_mp_type: saved.metaped_type,
        base_outfit_hash: saved.outfit_handle,
        items,
        strip_cats,
        body_fat: saved.body_fat,
        body_muscle: saved.body_muscle,
        body_height_cm: saved.body_height_cm,
        player_scale: saved.player_scale,
        granular_morphs: saved.granular_morphs.clone(),
        nearest_npc,
        preserve_swapped_head: true,
    }
}

#[inline]
pub fn default_model_hash_for_mp_type(mp_type: u8) -> u64 {
    match mp_type {
        0 => MODEL_HASH_JASON,
        1 => MODEL_HASH_LUCIA,
        _ => 0,
    }
}

/// Resolves whether an explicit `player_scale` should override the native scale derived from
/// `body_height_cm`. When a pack sets `body_height_cm: 185` alongside default `player_scale: 1.0`,
/// returns `None` so `ApplyPedHeightCm(185)` (`1.028x`) is preserved instead of getting clobbered
/// back to `1.000`!
#[inline]
pub fn effective_override_scale(body_height_cm: u16, player_scale: f32) -> Option<f32> {
    let safe_sc = if player_scale.is_finite() {
        player_scale.clamp(0.35, 3.00)
    } else {
        1.0
    };
    let explicit_scale = (safe_sc - 1.0).abs() > 0.005;
    if explicit_scale || body_height_cm == 180 {
        Some(safe_sc)
    } else {
        None
    }
}

/// Resolves a wardrobe item's `(slot_name, cat_hash)` using live `names.json` first and falling
/// back to explicit `slot` hints from `character.json` (and known Arthur/common hashes).
fn resolve_item_slot_and_cat(item_hash: u32, slot_hints: &[(u32, String)]) -> (String, u32) {
    if let Some(wi) = crate::names::lookup_wardrobe_item(item_hash) {
        return (wi.slot.to_ascii_lowercase(), wi.cat_hash);
    }
    if let Some((_, s)) = slot_hints.iter().find(|(h, _)| *h == item_hash) {
        let sl = s.trim().to_ascii_lowercase();
        let cat = slot_name_to_cat_hash(&sl, item_hash);
        return (sl, cat);
    }
    if let Some((sl, cat)) = known_builtin_item_slot_cat(item_hash) {
        return (sl.to_owned(), cat);
    }
    (String::new(), 0)
}

fn known_builtin_item_slot_cat(item_hash: u32) -> Option<(&'static str, u32)> {
    match item_hash {
        0x0ed7_bb50 | 0x262e_b537 => Some(("hair", CAT_HAIR)),
        0x0285_1771 | 0x02f4_5b60 => Some(("haircolor", CAT_HAIRCOLOR)),
        0x0f97_3a16 | 0x11e6_da7c => Some(("beard", CAT_BEARD)),
        0x11aa_daad => Some(("mustache", CAT_MUSTACHE)),
        0x3e0b_897a => Some(("stubble", CAT_STUBBLE)),
        0x1e33_7955 | 0x05ce_7a16 => Some(("shirts", CAT_SHIRTS)),
        0x0eb3_e3c1 | 0x25d5_d997 => Some(("tshirts", CAT_TSHIRTS)),
        0x058c_8f69 | 0xed80_2095 => Some(("jackets", CAT_JACKETS)),
        0x00eb_36e5 => Some(("hoodies", CAT_HOODIES)),
        0x0fe3_fed5 | 0x33e6_9689 | 0x3160_5944 => Some(("pants", CAT_PANTS)),
        0x17e3_7633 | 0x257c_c9f8 | 0x5fbc_5b9f => Some(("shoes", CAT_BOOTS)),
        0x42d4_e165 | 0xab91_e761 => Some(("hats", CAT_HATS)),
        0xe330_5e00 | 0x343a_b304 | 0xb993_6c3b | 0xd160_cba6 => Some(("gloves", CAT_GLOVES)),
        // Verified Furverts / Animal Fursuit Player Wardrobe items (`packs.rpf@0x11ccb2000`).
        0x6df7_e091
        | 0xfb1e_bace
        | 0xf8d3_6144
        | 0x22ec_826c
        | 0x696f_8cd4
        | 0xc620_dae0
        | 0xad37_e894 => Some(("costume", CAT_COSTUME)),
        0xc698_79c5
        | 0xf253_ef95
        | 0x73a6_2cb1
        | 0xb6f2_da7a
        | 0x45c5_6b41
        | 0x54a6_0902
        | 0x4b7b_1777 => Some(("masks", CAT_MASKS)),
        0x7c92_e429 | 0x37d1_4207 => Some(("shoes", CAT_SHOES)),
        // Verified Iron Man suit wardrobe items (`assets/trainer/names.json`).
        0x6518_1c04 => Some(("tshirts", CAT_TSHIRTS)),
        0x2eb4_cf52 | 0x24f9_b9b8 => Some(("shirts", CAT_SHIRTS)),
        0x758b_2de7 | 0x4e58_07f7 | 0xb81a_5005 => Some(("jackets", CAT_JACKETS)),
        0x30b4_0252 | 0x1ad7_5980 | 0x56ce_cf54 => Some(("pants", CAT_PANTS)),
        0x0284_d4c7 | 0x6fbb_b44b => Some(("shoes", CAT_BOOTS)),
        0x7b3d_c03d => Some(("gloves", CAT_GLOVES)),
        0x07d3_65ef | 0xf55f_a026 | 0xa89f_199b => Some(("masks", CAT_MASKS)),
        _ => None,
    }
}

fn slot_name_to_cat_hash(slot: &str, item_hash: u32) -> u32 {
    if let Some((_, cat)) = known_builtin_item_slot_cat(item_hash) {
        return cat;
    }
    match slot {
        "hair" => CAT_HAIR,
        "haircolor" => CAT_HAIRCOLOR,
        "beard" => CAT_BEARD,
        "mustache" => CAT_MUSTACHE,
        "stubble" => CAT_STUBBLE,
        "shirts" => CAT_SHIRTS,
        "tshirts" => CAT_TSHIRTS,
        "tanktops" => CAT_TANKTOPS,
        "sweatshirts" => CAT_SWEATSHIRTS,
        "jackets" => CAT_JACKETS,
        "hoodies" => CAT_HOODIES,
        "vests" => CAT_VESTS,
        "dress" => CAT_DRESS,
        "costume" | "costumes" => CAT_COSTUME,
        "pants" => CAT_PANTS,
        "shorts" => CAT_SHORTS,
        "skirts" => CAT_SKIRTS,
        "boots" => CAT_BOOTS,
        "shoes" => CAT_SHOES,
        "hats" => CAT_HATS,
        "shades" => CAT_SHADES,
        "masks" => CAT_MASKS,
        "gloves" => CAT_GLOVES,
        _ => 0,
    }
}

fn layer_order_rank(slot: &str, cat_hash: u32) -> u8 {
    match cat_hash {
        CAT_HAIR => return 0,
        CAT_HAIRCOLOR => return 1,
        CAT_STUBBLE | CAT_BEARD | CAT_MUSTACHE => return 2,
        CAT_SHIRTS | CAT_TSHIRTS | CAT_TANKTOPS | CAT_SWEATSHIRTS | CAT_DRESS | CAT_COSTUME => {
            return 3;
        }
        CAT_JACKETS | CAT_HOODIES | CAT_VESTS => return 4,
        CAT_PANTS | CAT_SHORTS | CAT_SKIRTS => return 5,
        CAT_BOOTS | CAT_SHOES => return 6,
        CAT_HATS => return 7,
        CAT_GLOVES | CAT_SHADES | CAT_MASKS => return 8,
        _ => {}
    }
    match slot {
        "hair" => 0,
        "haircolor" => 1,
        "stubble" | "beard" | "mustache" => 2,
        "shirts" | "tshirts" | "tanktops" | "sweatshirts" | "dress" | "costume" | "costumes" => 3,
        "jackets" | "hoodies" | "vests" => 4,
        "pants" | "shorts" | "skirts" => 5,
        "shoes" | "boots" => 6,
        "hats" => 7,
        _ => 8,
    }
}

/// Stable-sorts wardrobe items into safe RAGE9 MetaPed equip order so hair always precedes hats
/// and inner shirts always precede outer jackets (automatically fixing reversed `character.json`
/// `wardrobe_additions` arrays).
pub fn sort_items_for_safe_layering(items: &mut [(u32, u32)], slot_hints: &[(u32, String)]) {
    items.sort_by_key(|&(item_hash, _)| {
        let (slot, cat) = resolve_item_slot_and_cat(item_hash, slot_hints);
        layer_order_rank(&slot, cat)
    });
}

/// Computes the exact non-worn MetaPed categories to safely trim AFTER a character pack's garments
/// have finished equipping (zero nude flashes, zero boot/sneaker or beard/stubble overlap).
pub fn compute_safe_post_strip_cats(
    items: &[(u32, u32)],
    slot_hints: &[(u32, String)],
    explicit_strips: &[u32],
    mp_type: u8,
) -> Vec<u32> {
    let mut worn_cats: Vec<u32> = Vec::new();
    let mut has_covered_upper = false;
    for &(item_hash, _) in items {
        let (slot, cat) = resolve_item_slot_and_cat(item_hash, slot_hints);
        if cat != 0 && !worn_cats.contains(&cat) {
            worn_cats.push(cat);
        }
        if crate::wardrobe::is_covered_upper_slot(&slot, cat) {
            has_covered_upper = true;
        }
    }

    let mut out: Vec<u32> = Vec::new();
    let mut push_if_safe = |c: u32| {
        if c != 0
            && !PROTECTED_BODY_CATS.contains(&c)
            && !worn_cats.contains(&c)
            && !out.contains(&c)
        {
            out.push(c);
        }
    };

    for &c in explicit_strips {
        push_if_safe(c);
    }

    // Footwear mutual exclusion: Cowboy/Work Boots vs Sneakers/Shoes (fixes Summer Gunslinger clipping!).
    if worn_cats.contains(&CAT_BOOTS) {
        push_if_safe(CAT_SHOES);
    } else if worn_cats.contains(&CAT_SHOES) {
        push_if_safe(CAT_BOOTS);
    }

    // Facial-hair mutual exclusion: clean transitions between Full Beard, Mustache & Stubble.
    if worn_cats.contains(&CAT_STUBBLE) {
        push_if_safe(CAT_BEARD);
        push_if_safe(CAT_MUSTACHE);
    }
    if worn_cats.contains(&CAT_BEARD) {
        push_if_safe(CAT_STUBBLE);
        push_if_safe(CAT_MUSTACHE);
    }

    // Full-body animal fursuit / costume exclusion: trims leftover street clothes, hats & glasses
    // cleanly AFTER the fursuit commits (zero nudity, zero clipping through the fursuit mesh!).
    if worn_cats.contains(&CAT_COSTUME) {
        for c in [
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
            CAT_HATS,
            CAT_SHADES,
            CAT_UNDERWEAR_BRA,
            CAT_BODYNIPPLES,
        ] {
            push_if_safe(c);
        }
    }

    // Upper-body layer exclusion: wearing a shirt without outerwear trims leftover jackets/hoodies/vests.
    let wears_inner_top = worn_cats.contains(&CAT_SHIRTS)
        || worn_cats.contains(&CAT_TSHIRTS)
        || worn_cats.contains(&CAT_TANKTOPS)
        || worn_cats.contains(&CAT_SWEATSHIRTS);
    let wears_outer = worn_cats.contains(&CAT_JACKETS)
        || worn_cats.contains(&CAT_HOODIES)
        || worn_cats.contains(&CAT_VESTS);
    if wears_inner_top {
        push_if_safe(CAT_SHIRTS);
        push_if_safe(CAT_TSHIRTS);
        push_if_safe(CAT_TANKTOPS);
        push_if_safe(CAT_SWEATSHIRTS);
        push_if_safe(CAT_DRESS);
        push_if_safe(CAT_COSTUME);
        if !wears_outer {
            push_if_safe(CAT_JACKETS);
            push_if_safe(CAT_HOODIES);
            push_if_safe(CAT_VESTS);
        }
    } else if worn_cats.contains(&CAT_HOODIES) {
        // Pullover hoodie worn as a standalone upper suit: strip bulky under-shirts/jackets/costumes
        // cleanly AFTER the hoodie commits so nothing clips through the hoodie (zero nudity!).
        for c in [
            CAT_SHIRTS,
            CAT_TSHIRTS,
            CAT_TANKTOPS,
            CAT_SWEATSHIRTS,
            CAT_JACKETS,
            CAT_VESTS,
            CAT_DRESS,
            CAT_COSTUME,
        ] {
            push_if_safe(c);
        }
    }
    if worn_cats.contains(&CAT_PANTS) {
        push_if_safe(CAT_SHORTS);
        push_if_safe(CAT_SKIRTS);
        push_if_safe(CAT_DRESS);
        push_if_safe(CAT_COSTUME);
    }
    // Keep face/hands clean if this preset intentionally has no gloves/shades/mask.
    if !items.is_empty() {
        push_if_safe(CAT_GLOVES);
        push_if_safe(CAT_SHADES);
        push_if_safe(CAT_MASKS);
    }
    if mp_type == 1 && has_covered_upper {
        push_if_safe(CAT_UNDERWEAR_BRA);
        push_if_safe(CAT_BODYNIPPLES);
    }
    out
}

/// Candidate directories scanned for `<pack_id>/character.json` (in priority order; zero hardcoded paths).
pub fn candidate_character_dirs(stuff_dir: &Path) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    // 1. `<Larp>/M0ModMenu/characters`
    if let Some(m0_dir) = stuff_dir.parent() {
        dirs.push(m0_dir.join("characters"));
    }
    // 2. `<Larp>/M0ModMenu/trainer/characters`
    dirs.push(stuff_dir.join("characters"));
    // 3. `<Larp>/characters`
    if let Some(larp_dir) = stuff_dir.parent().and_then(|p| p.parent()) {
        dirs.push(larp_dir.join("characters"));
        // 4. `<GameRoot>/characters` (e.g. sibling to `Larp\`)
        if let Some(game_root) = larp_dir.parent() {
            dirs.push(game_root.join("characters"));
        }
    }
    // Deduplicate while preserving priority order.
    let mut unique = Vec::new();
    for d in dirs {
        if !unique.contains(&d) {
            unique.push(d);
        }
    }
    unique
}

/// Discovers all Custom Character Packs from disk (`character.json` + sibling `outfits/*.json`),
/// merging with verified built-in packs (disk packs override built-in packs by `id`).
pub fn discover_custom_char_packs(stuff_dir: &Path) -> Vec<CustomCharPack> {
    let mut packs: Vec<CustomCharPack> = Vec::new();
    for root in candidate_character_dirs(stuff_dir) {
        let Ok(rd) = std::fs::read_dir(&root) else {
            continue;
        };
        let mut subdirs: Vec<PathBuf> = rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        subdirs.sort();
        for dir in subdirs {
            let char_json = dir.join("character.json");
            if !char_json.is_file() {
                continue;
            }
            if let Some(pack) = load_pack_from_dir(&dir) {
                if !packs.iter().any(|p| p.id.eq_ignore_ascii_case(&pack.id)) {
                    packs.push(pack);
                }
            }
        }
    }

    // Ensure built-in packs (Arthur Morgan + Furverts Fursuits + Iron Man) are always available
    // out of the box even without external files on disk (disk packs with matching `id` take priority).
    for builtin in [
        builtin_arthur_morgan_pack(),
        builtin_furverts_pack(),
        builtin_iron_man_pack(),
    ] {
        if !packs.iter().any(|p| p.id.eq_ignore_ascii_case(&builtin.id)) {
            packs.push(builtin);
        }
    }
    packs
}

/// Loads a single Custom Character Pack directory (`character.json` + optional `outfits/*.json`).
pub fn load_pack_from_dir(pack_dir: &Path) -> Option<CustomCharPack> {
    let raw = std::fs::read_to_string(pack_dir.join("character.json")).ok()?;
    let mut pack = parse_character_json(&raw, "DISK")?;

    // Discover sibling `outfits/*.json` files and attach them cleanly to this pack.
    let outfits_dir = pack_dir.join("outfits");
    if let Ok(rd) = std::fs::read_dir(&outfits_dir) {
        let mut files: Vec<PathBuf> = rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.is_file()
                    && p.extension()
                        .and_then(|e| e.to_str())
                        .is_some_and(|e| e.eq_ignore_ascii_case("json"))
            })
            .collect();
        files.sort();

        let mut disk_outfits = Vec::new();
        for f in files {
            if let Ok(text) = std::fs::read_to_string(&f) {
                let stem = f
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("Outfit")
                    .to_owned();
                if let Some(o) = parse_outfit_json(&text, &stem, &pack.name, pack.rig_mp_type) {
                    disk_outfits.push(o);
                }
            }
        }

        if !disk_outfits.is_empty() {
            // Keep the default outfit from `character.json` FIRST if none of the sibling outfits
            // share its exact item set; otherwise put the matching signature outfit first!
            let default_items = pack.outfits.first().map(|o| o.items.clone()).unwrap_or_default();
            if let Some(pos) = disk_outfits.iter().position(|o| o.items == default_items) {
                let sig = disk_outfits.remove(pos);
                disk_outfits.insert(0, sig);
                pack.outfits = disk_outfits;
            } else {
                pack.outfits.extend(disk_outfits);
            }
        }
    }
    Some(pack)
}

/// Parses a `character.json` (`schema_version: 1`) descriptor cleanly using `JsonParser`.
pub fn parse_character_json(raw: &str, source_tag: &str) -> Option<CustomCharPack> {
    let trimmed = raw.strip_prefix('\u{FEFF}').unwrap_or(raw);
    let JsonValue::Object(root) = JsonParser::new(trimmed).parse()? else {
        return None;
    };

    let id = obj_str(&root, "id")
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())?;
    let name = obj_str(&root, "name")
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| id.clone());
    let author = obj_str(&root, "author").unwrap_or_else(|| "Custom Pack".into());
    let version = obj_str(&root, "version").unwrap_or_else(|| "1.0.0".into());
    let tier = obj_u64(&root, "tier").unwrap_or(1).min(9) as u8;
    let rig_mp_type = match obj_str(&root, "rig")
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "male" | "m" | "jason" => 0,
        "female" | "f" | "lucia" => 1,
        _ => 0xFF,
    };

    let mut model_name = String::new();
    let mut model_hash64 = default_model_hash_for_mp_type(rig_mp_type);
    let mut base_look_hash = 0u32;
    let mut base_look_name = String::from("Signature Look");
    let mut explicit_strips: Vec<u32> = Vec::new();

    if let Some(JsonValue::Object(bm)) = obj_get(&root, "base_model") {
        if let Some(mn) = obj_str(bm, "model_name") {
            model_name = mn;
        }
        if let Some(k64) = obj_u64(bm, "key64")
            && k64 != 0
        {
            model_hash64 = k64;
        }
        if let Some(blh) = obj_u64(bm, "base_look_hash") {
            base_look_hash = blh as u32;
        }
        if let Some(bln) = obj_str(bm, "base_look_name")
            && !bln.trim().is_empty()
        {
            base_look_name = bln;
        }
        if let Some(JsonValue::Array(arr)) = obj_get(bm, "strip_components") {
            for v in arr {
                if let Some(h) = val_u64(v)
                    && h != 0
                {
                    explicit_strips.push(h as u32);
                }
            }
        }
    }

    let mut items: Vec<(u32, u32)> = Vec::new();
    let mut slot_hints: Vec<(u32, String)> = Vec::new();
    if let Some(JsonValue::Array(arr)) = obj_get(&root, "wardrobe_additions") {
        for v in arr {
            if let JsonValue::Object(o) = v {
                let ih = obj_u64(o, "item_hash")
                    .or_else(|| obj_u64(o, "item"))
                    .unwrap_or(0) as u32;
                let vh = obj_u64(o, "var_hash")
                    .or_else(|| obj_u64(o, "var"))
                    .unwrap_or(0) as u32;
                if ih != 0 {
                    items.push((ih, vh));
                    if let Some(sl) = obj_str(o, "slot") {
                        slot_hints.push((ih, sl));
                    }
                }
            }
        }
    }
    sort_items_for_safe_layering(&mut items, &slot_hints);

    let mut body_fat = 0.0f32;
    let mut body_muscle = 0.0f32;
    let mut body_height_cm = 180u16;
    let mut player_scale = 1.0f32;
    let mut granular_morphs: Vec<(u32, f32)> = Vec::new();

    if let Some(JsonValue::Object(bp)) = obj_get(&root, "body_profile") {
        body_fat = obj_f32(bp, "fat").unwrap_or(0.0).clamp(-1.5, 2.0);
        body_muscle = obj_f32(bp, "muscle").unwrap_or(0.0).clamp(-1.0, 2.0);
        body_height_cm = obj_u64(bp, "height_cm").unwrap_or(180).clamp(120, 240) as u16;
        player_scale = obj_f32(bp, "scale").unwrap_or(1.0).clamp(0.35, 3.00);
        if let Some(JsonValue::Array(arr)) = obj_get(bp, "granular_morphs") {
            for v in arr {
                if let JsonValue::Object(mo) = v {
                    let eh = obj_u64(mo, "expr_hash")
                        .or_else(|| obj_u64(mo, "expr"))
                        .unwrap_or(0) as u32;
                    let val = obj_f32(mo, "value")
                        .or_else(|| obj_f32(mo, "val"))
                        .unwrap_or(0.0);
                    if eh != 0 && val.is_finite() {
                        granular_morphs.push((eh, val.clamp(-2.0, 2.5)));
                    }
                }
            }
        }
    }

    let strip_cats = compute_safe_post_strip_cats(&items, &slot_hints, &explicit_strips, rig_mp_type);
    let default_outfit = CustomCharOutfit {
        name: if base_look_name.eq_ignore_ascii_case("Jacket, Pants & Boots (Jason)") {
            "Default Look".into()
        } else {
            base_look_name
        },
        base_outfit_hash: base_look_hash,
        metaped_type: rig_mp_type,
        items,
        strip_cats,
        body_fat,
        body_muscle,
        body_height_cm,
        player_scale,
        granular_morphs,
    };

    Some(CustomCharPack {
        id,
        name,
        author,
        version,
        tier,
        rig_mp_type,
        model_name,
        model_hash64,
        source_tag: source_tag.to_owned(),
        outfits: vec![default_outfit],
    })
}

/// Parses an individual outfit JSON (`outfits/*.json`, matching M0 `SavedOutfit` schema).
fn parse_outfit_json(
    raw: &str,
    fallback_stem: &str,
    char_name: &str,
    fallback_mp_type: u8,
) -> Option<CustomCharOutfit> {
    let trimmed = raw.strip_prefix('\u{FEFF}').unwrap_or(raw);
    let JsonValue::Object(root) = JsonParser::new(trimmed).parse()? else {
        return None;
    };

    let full_name = obj_str(&root, "name").unwrap_or_else(|| fallback_stem.to_owned());
    // Strip redundant `"Arthur Morgan - "` prefix for crisp submenu labels!
    let prefix = format!("{char_name} - ");
    let short_name = full_name
        .strip_prefix(&prefix)
        .unwrap_or(&full_name)
        .trim()
        .to_owned();

    let base_outfit_hash = obj_u64(&root, "base_outfit_hash")
        .or_else(|| obj_u64(&root, "outfit_handle"))
        .unwrap_or(0) as u32;
    let metaped_type = obj_u64(&root, "metaped_type")
        .map(|v| v as u8)
        .unwrap_or(fallback_mp_type);

    let mut items: Vec<(u32, u32)> = Vec::new();
    let mut slot_hints: Vec<(u32, String)> = Vec::new();
    if let Some(JsonValue::Array(arr)) = obj_get(&root, "items") {
        for v in arr {
            if let JsonValue::Object(o) = v {
                let ih = obj_u64(o, "item")
                    .or_else(|| obj_u64(o, "item_hash"))
                    .unwrap_or(0) as u32;
                let vh = obj_u64(o, "var")
                    .or_else(|| obj_u64(o, "var_hash"))
                    .unwrap_or(0) as u32;
                if ih != 0 {
                    items.push((ih, vh));
                    if let Some(sl) = obj_str(o, "slot") {
                        slot_hints.push((ih, sl));
                    }
                }
            }
        }
    }
    sort_items_for_safe_layering(&mut items, &slot_hints);

    let body_fat = obj_f32(&root, "body_fat").unwrap_or(0.0).clamp(-1.5, 2.0);
    let body_muscle = obj_f32(&root, "body_muscle").unwrap_or(0.0).clamp(-1.0, 2.0);
    let body_height_cm = obj_u64(&root, "body_height_cm")
        .unwrap_or(180)
        .clamp(120, 240) as u16;
    let player_scale = obj_f32(&root, "player_scale")
        .unwrap_or(1.0)
        .clamp(0.35, 3.00);

    let mut granular_morphs: Vec<(u32, f32)> = Vec::new();
    if let Some(JsonValue::Array(arr)) = obj_get(&root, "granular_morphs") {
        for v in arr {
            if let JsonValue::Object(mo) = v {
                let eh = obj_u64(mo, "expr")
                    .or_else(|| obj_u64(mo, "expr_hash"))
                    .unwrap_or(0) as u32;
                let val = obj_f32(mo, "val")
                    .or_else(|| obj_f32(mo, "value"))
                    .unwrap_or(0.0);
                if eh != 0 && val.is_finite() {
                    granular_morphs.push((eh, val.clamp(-2.0, 2.5)));
                }
            }
        }
    }

    let strip_cats = compute_safe_post_strip_cats(&items, &slot_hints, &[], metaped_type);
    Some(CustomCharOutfit {
        name: if short_name.is_empty() {
            full_name
        } else {
            short_name
        },
        base_outfit_hash,
        metaped_type,
        items,
        strip_cats,
        body_fat,
        body_muscle,
        body_height_cm,
        player_scale,
        granular_morphs,
    })
}

/// Built-in Arthur Morgan pack (verified hashes + all 3 outfits + fixed RAGE9 layering order,
/// slim crewneck inner tees under jackets to prevent chest clipping, and calibrated cowboy morphs).
/// Automatically overridden if a user edits `characters/arthur_morgan/character.json` on disk.
pub fn builtin_arthur_morgan_pack() -> CustomCharPack {
    // Calibrated athletic cowboy morphs (0.10..0.15): broadens shoulders/arms cleanly WITHOUT
    // compounding into a 1.40x barrel chest or pushing inner shirts through closed jackets!
    let arthur_morphs: Vec<(u32, f32)> = vec![
        (0x4fa3_7eea, 0.15), // Shoulders Width
        (0xf499_2b1f, 0.12), // Shoulders / Delts
        (0xacc9_e540, 0.12), // Chest / Pecs Muscle
        (0x9ce1_3ca4, 0.12), // Back / Lats Muscle
        (0x9ced_fc34, 0.10), // Neck Thickness
        (0x7f76_781d, 0.14), // Upper Arms / Biceps
        (0x10e5_dba7, 0.15), // Forearms Muscle
    ];

    let mut gunslinger_items = vec![
        (0x0ed7_bb50, 0), // Medium Hairstyle #06
        (0x0285_1771, 0), // Brunette Hair Color #01
        (0x11e6_da7c, 0), // Full Beard #02 (rugged trimmed Arthur beard)
        (0x0eb3_e3c1, 0), // Blue Crewneck T-Shirt #02 (layers cleanly inside Brown Jacket #01)
        (0x058c_8f69, 0), // Brown Jacket #01
        (0x0fe3_fed5, 0), // Blue Denim Pants #03
        (0x17e3_7633, 0), // Cowboy Boots #03
        (0x42d4_e165, 0), // Brown Cowboy Hat
        (0xe330_5e00, 0), // Brown Tactical Gloves
    ];
    sort_items_for_safe_layering(&mut gunslinger_items, &[]);
    let gunslinger_strips = compute_safe_post_strip_cats(&gunslinger_items, &[], &[], 0);

    let mut summer_items = vec![
        (0x0ed7_bb50, 0), // Medium Hairstyle #06
        (0x0285_1771, 0), // Brunette Hair Color #01
        (0x3e0b_897a, 0), // Stubble #01
        (0x1e33_7955, 0), // Blue Casual Shirt #01 (standalone, no jacket -> zero clipping)
        (0x0fe3_fed5, 0), // Blue Denim Pants #03
        (0x17e3_7633, 0), // Cowboy Boots #03
        (0x42d4_e165, 0), // Brown Cowboy Hat
    ];
    sort_items_for_safe_layering(&mut summer_items, &[]);
    let summer_strips = compute_safe_post_strip_cats(&summer_items, &[], &[], 0);

    let mut rugged_items = vec![
        (0x262e_b537, 0), // Medium Hairstyle #07
        (0x02f4_5b60, 0), // Brunette Hair Color #02
        (0x11e6_da7c, 0), // Full Beard #02
        (0x11aa_daad, 0), // Chevron Mustache #01
        (0x25d5_d997, 0), // Brown Crewneck T-Shirt #01 (layers cleanly inside Denim Jacket #01)
        (0xed80_2095, 0), // Brown Denim Jacket #01
        (0x33e6_9689, 0), // Black Work Pants #01
        (0x257c_c9f8, 0), // Brown Work Boots #02
        (0xab91_e761, 0), // Black Cowboy Hat #03
        (0x343a_b304, 0), // Khaki Work Gloves
    ];
    sort_items_for_safe_layering(&mut rugged_items, &[]);
    let rugged_strips = compute_safe_post_strip_cats(&rugged_items, &[], &[], 0);

    CustomCharPack {
        id: "arthur_morgan".into(),
        name: "Arthur Morgan".into(),
        author: "M0 Custom Character Builder".into(),
        version: "1.1.0".into(),
        tier: 1,
        rig_mp_type: 0,
        model_name: "player_story000_01".into(),
        model_hash64: MODEL_HASH_JASON,
        source_tag: "BUILT-IN".into(),
        outfits: vec![
            CustomCharOutfit {
                name: "Gunslinger".into(),
                base_outfit_hash: 0xb955_3f0c,
                metaped_type: 0,
                items: gunslinger_items,
                strip_cats: gunslinger_strips,
                body_fat: 0.05,
                body_muscle: 0.25,
                body_height_cm: 184,
                player_scale: 1.0,
                granular_morphs: arthur_morphs.clone(),
            },
            CustomCharOutfit {
                name: "Summer Gunslinger".into(),
                base_outfit_hash: 0x990f_de26,
                metaped_type: 0,
                items: summer_items,
                strip_cats: summer_strips,
                body_fat: 0.04,
                body_muscle: 0.25,
                body_height_cm: 184,
                player_scale: 1.0,
                granular_morphs: arthur_morphs.clone(),
            },
            CustomCharOutfit {
                name: "Rugged Outlaw".into(),
                base_outfit_hash: 0xb955_3f0c,
                metaped_type: 0,
                items: rugged_items,
                strip_cats: rugged_strips,
                body_fat: 0.06,
                body_muscle: 0.28,
                body_height_cm: 184,
                player_scale: 1.0,
                granular_morphs: arthur_morphs,
            },
        ],
    }
}

/// Built-in Furverts / Animal Fursuits pack using 100%-verified GTA VI 1.0.2.1 Player Wardrobe
/// (`packs.rpf@0x11ccb2000`) hashes — adds Chase (Fox), Apex (Lioness), Rottweiler/Dog, Black
/// Wolf (Jason rig), and Female Cat / Animal Suit (Lucia rig) out of the box.
pub fn builtin_furverts_pack() -> CustomCharPack {
    let make_outfit = |name: &str, base_outfit_hash: u32, metaped_type: u8, raw_items: Vec<(u32, u32)>| {
        let mut items = raw_items;
        sort_items_for_safe_layering(&mut items, &[]);
        let strip_cats = compute_safe_post_strip_cats(&items, &[], &[], metaped_type);
        CustomCharOutfit {
            name: name.into(),
            base_outfit_hash,
            metaped_type,
            items,
            strip_cats,
            body_fat: 0.0,
            body_muscle: 0.0,
            body_height_cm: 180,
            player_scale: 1.0,
            granular_morphs: Vec::new(),
        }
    };

    CustomCharPack {
        id: "furverts_pack".into(),
        name: "Furverts & Fursuits".into(),
        author: "M0 Built-In (GTA VI 1.0.2.1)".into(),
        version: "1.0.0".into(),
        tier: 1,
        rig_mp_type: 0xFF,
        model_name: "player_story000_01 / _00".into(),
        model_hash64: 0,
        source_tag: "BUILT-IN".into(),
        outfits: vec![
            make_outfit(
                "Chase (Fox Fursuit)",
                0xb955_3f0c,
                0,
                vec![
                    (0xf8d3_6144, 0), // costumeanimal_mr1_004 (White-Belly Spotted Fursuit Body)
                    (0xc698_79c5, 0), // Chase Fox Fursuit Head (Star Eyes)
                    (0xb993_6c3b, 0), // Fursuit Paw Gloves
                    (0x37d1_4207, 0), // Chase Fursuit Paw Feet
                ],
            ),
            make_outfit(
                "Apex (Lioness Fursuit)",
                0xb955_3f0c,
                0,
                vec![
                    (0xfb1e_bace, 0), // costumeanimal_mr1_004 (Base Animal Fursuit)
                    (0xf253_ef95, 0), // Apex Lioness Fursuit Head (Heart Eyes)
                    (0xb993_6c3b, 0), // Fursuit Paw Gloves
                    (0x7c92_e429, 0), // Fursuit Paw Feet
                ],
            ),
            make_outfit(
                "Rottweiler / Dog Fursuit",
                0xb955_3f0c,
                0,
                vec![
                    (0x6df7_e091, 0), // costumeanimal_mr1_004 (Solid Black / Charcoal Fursuit Body)
                    (0x73a6_2cb1, 0), // Dog Fursuit Head (Tan & Brown)
                    (0xb993_6c3b, 0), // Fursuit Paw Gloves
                    (0x7c92_e429, 0), // Fursuit Paw Feet
                ],
            ),
            make_outfit(
                "Black Wolf Fursuit",
                0xb955_3f0c,
                0,
                vec![
                    (0x6df7_e091, 0), // costumeanimal_mr1_004 (Solid Black Fursuit Body)
                    (0xb6f2_da7a, 0), // Black Wolf Fursuit Head (Amber Eyes)
                    (0xb993_6c3b, 0), // Fursuit Paw Gloves
                    (0x7c92_e429, 0), // Fursuit Paw Feet
                ],
            ),
            make_outfit(
                "Lucia Black Cat Suit",
                0x2ecb_a5eb, // Hoodie, Pants & Shoes (Lucia) #1 — zero nude flash!
                1,
                vec![
                    (0x00eb_36e5, 0), // Black Pullover Hoodie #03 (F) — verified solid black torso cover
                    (0x3160_5944, 0), // Black Leather Pants (F) — sleek catsuit bottoms
                    (0x5fbc_5b9f, 0), // Black Boots #02 (F)
                    (0xd160_cba6, 0), // Black Tactical Gloves #02 (F) — solid black paws
                    (0x4b7b_1777, 0), // Cat / Bunny Fursuit Head (Mask #26, F)
                ],
            ),
            make_outfit(
                "Lucia Tactical Cat Suit",
                0xc7ee_b79b, // Tactical, Full-Body Suit & Shoes (Lucia) — real native full-body suit!
                1,
                vec![
                    (0xd160_cba6, 0), // Black Tactical Gloves #02 (F)
                    (0x4b7b_1777, 0), // Cat / Bunny Fursuit Head (Mask #26, F)
                ],
            ),
        ],
    }
}

/// Built-in original Iron Man suit pack using verified GTA VI 1.0.2.1 Player Wardrobe hashes
/// (`assets/trainer/names.json`). Zero proprietary assets — inspired by armored flight concepts.
pub fn builtin_iron_man_pack() -> CustomCharPack {
    let hero_morphs: Vec<(u32, f32)> = vec![
        (0x4fa3_7eea, 0.14), // Shoulders Width
        (0xf499_2b1f, 0.12), // Shoulders / Delts
        (0xacc9_e540, 0.12), // Chest / Pecs Muscle
        (0x9ce1_3ca4, 0.10), // Back / Lats Muscle
        (0x7f76_781d, 0.12), // Upper Arms / Biceps
        (0x10e5_dba7, 0.14), // Forearms Muscle
    ];

    let make_outfit = |name: &str,
                       base_outfit_hash: u32,
                       metaped_type: u8,
                       raw_items: Vec<(u32, u32)>,
                       morphs: Vec<(u32, f32)>| {
        let mut items = raw_items;
        sort_items_for_safe_layering(&mut items, &[]);
        let strip_cats = compute_safe_post_strip_cats(&items, &[], &[], metaped_type);
        CustomCharOutfit {
            name: name.into(),
            base_outfit_hash,
            metaped_type,
            items,
            strip_cats,
            body_fat: 0.02,
            body_muscle: 0.25,
            body_height_cm: 185,
            player_scale: 1.0,
            granular_morphs: morphs,
        }
    };

    CustomCharPack {
        id: "iron_man".into(),
        name: "Iron Man".into(),
        author: "M0 Built-In (Original Rust)".into(),
        version: "1.0.0".into(),
        tier: 1,
        rig_mp_type: 0xFF,
        model_name: "player_story000_01 / _00".into(),
        model_hash64: 0,
        source_tag: "BUILT-IN".into(),
        outfits: vec![
            make_outfit(
                "Mark Red & Gold (Jason)",
                0xb955_3f0c,
                0,
                vec![
                    (0x6518_1c04, 0), // Red Branded T-Shirt #01 (M)
                    (0x758b_2de7, 0), // Red Bomber Jacket (M)
                    (0x30b4_0252, 0), // Red Denim Pants (M)
                    (0x0284_d4c7, 0), // Red Tactical Boots #03 (M)
                    (0x7b3d_c03d, 0), // Black Tactical Gloves #01 (M)
                    (0x07d3_65ef, 0), // Red Mask #01 (M)
                ],
                hero_morphs.clone(),
            ),
            make_outfit(
                "Stealth Tactical (Jason)",
                0xb955_3f0c,
                0,
                vec![
                    (0x2eb4_cf52, 0), // Black Tactical Shirt #02 (M)
                    (0x758b_2de7, 0), // Red Bomber Jacket (M)
                    (0x1ad7_5980, 0), // Black Tactical Pants #01 (M)
                    (0x0284_d4c7, 0), // Red Tactical Boots #03 (M)
                    (0x7b3d_c03d, 0), // Black Tactical Gloves #01 (M)
                    (0xf55f_a026, 0), // Black Tactical Mask #03 (M)
                ],
                hero_morphs,
            ),
            make_outfit(
                "Rescue Suit (Lucia)",
                0x2ecb_a5eb,
                1,
                vec![
                    (0x24f9_b9b8, 0), // Black Tactical Shirt #01 (F)
                    (0xb81a_5005, 0), // Red Blazer Jacket (F)
                    (0x56ce_cf54, 0), // Gold Cargo Pants (F)
                    (0x6fbb_b44b, 0), // Red Tactical Boots #01 (F)
                    (0xd160_cba6, 0), // Black Tactical Gloves #02 (F)
                    (0xa89f_199b, 0), // Red Mask #02 (F)
                ],
                Vec::new(),
            ),
        ],
    }
}

fn obj_get<'a>(pairs: &'a [(String, JsonValue)], key: &str) -> Option<&'a JsonValue> {
    pairs.iter().find(|(k, _)| k == key).map(|(_, v)| v)
}

fn obj_str(pairs: &[(String, JsonValue)], key: &str) -> Option<String> {
    match obj_get(pairs, key) {
        Some(JsonValue::String(s)) => Some(s.clone()),
        _ => None,
    }
}

fn obj_f32(pairs: &[(String, JsonValue)], key: &str) -> Option<f32> {
    match obj_get(pairs, key) {
        Some(JsonValue::Number(n)) if n.is_finite() => Some(*n as f32),
        Some(JsonValue::String(s)) => s.trim().parse::<f32>().ok().filter(|v| v.is_finite()),
        _ => None,
    }
}

fn val_u64(v: &JsonValue) -> Option<u64> {
    match v {
        JsonValue::Number(n) if n.is_finite() && *n >= 0.0 => Some(*n as u64),
        JsonValue::String(s) => {
            let t = s.trim();
            if let Some(hex) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
                u64::from_str_radix(hex, 16).ok()
            } else {
                t.parse::<u64>().ok()
            }
        }
        _ => None,
    }
}

fn obj_u64(pairs: &[(String, JsonValue)], key: &str) -> Option<u64> {
    obj_get(pairs, key).and_then(val_u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_arthur_character_json_and_autocorrects_reversed_layer_order() {
        let raw = r#"{
            "schema_version": 1,
            "id": "arthur_morgan",
            "name": "Arthur Morgan",
            "author": "M0 Custom Character Builder",
            "version": "1.0.0",
            "tier": 1,
            "rig": "male",
            "base_model": {
                "model_name": "player_story000_01",
                "key64": "0xfbf1dae41545b75d",
                "base_look_hash": "0xb9553f0c",
                "base_look_name": "Jacket, Pants & Boots (Jason)",
                "strip_components": []
            },
            "wardrobe_additions": [
                { "item_hash": "0x42d4e165", "var_hash": "0x00000000", "slot": "hats" },
                { "item_hash": "0x0ed7bb50", "var_hash": "0x00000000", "slot": "hair" },
                { "item_hash": "0x02851771", "var_hash": "0x00000000", "slot": "haircolor" },
                { "item_hash": "0x0f973a16", "var_hash": "0x00000000", "slot": "beard" },
                { "item_hash": "0x058c8f69", "var_hash": "0x00000000", "slot": "jackets" },
                { "item_hash": "0x1e337955", "var_hash": "0x00000000", "slot": "shirts" },
                { "item_hash": "0x0fe3fed5", "var_hash": "0x00000000", "slot": "pants" },
                { "item_hash": "0x17e37633", "var_hash": "0x00000000", "slot": "shoes" },
                { "item_hash": "0xe3305e00", "var_hash": "0x00000000", "slot": "gloves" }
            ],
            "body_profile": {
                "fat": 0.15,
                "muscle": 0.55,
                "height_cm": 185,
                "scale": 1.0,
                "granular_morphs": [
                    { "expr_hash": "0x4fa37eea", "value": 0.45 }
                ]
            }
        }"#;
        let pack = parse_character_json(raw, "DISK").expect("valid arthur json");
        assert_eq!(pack.id, "arthur_morgan");
        assert_eq!(pack.rig_mp_type, 0);
        assert_eq!(pack.model_hash64, MODEL_HASH_JASON);
        let o = &pack.outfits[0];
        // Hair & haircolor must come BEFORE hat; shirt must come BEFORE jacket!
        let pos = |h: u32| o.items.iter().position(|&(ih, _)| ih == h).unwrap();
        assert!(pos(0x0ed7_bb50) < pos(0x0285_1771));
        assert!(pos(0x0285_1771) < pos(0x42d4_e165));
        assert!(pos(0x1e33_7955) < pos(0x058c_8f69));
        // Cowboy boots (CAT_BOOTS) must strip base sneakers (CAT_SHOES), NEVER boots themselves or body!
        assert!(o.strip_cats.contains(&CAT_SHOES));
        assert!(!o.strip_cats.contains(&CAT_BOOTS));
        assert!(!o.strip_cats.contains(&CAT_JACKETS));
        for &prot in PROTECTED_BODY_CATS {
            assert!(!o.strip_cats.contains(&prot));
        }
    }

    #[test]
    fn summer_gunslinger_strips_sneakers_beard_jacket_and_gloves_without_nudity() {
        let pack = builtin_arthur_morgan_pack();
        assert_eq!(pack.outfits.len(), 3);
        let summer = &pack.outfits[1];
        assert_eq!(summer.name, "Summer Gunslinger");
        assert!(summer.strip_cats.contains(&CAT_SHOES));
        assert!(summer.strip_cats.contains(&CAT_BEARD));
        assert!(summer.strip_cats.contains(&CAT_MUSTACHE));
        assert!(summer.strip_cats.contains(&CAT_JACKETS));
        assert!(summer.strip_cats.contains(&CAT_GLOVES));
        // Must NEVER strip its own worn slots!
        assert!(!summer.strip_cats.contains(&CAT_SHIRTS));
        assert!(!summer.strip_cats.contains(&CAT_PANTS));
        assert!(!summer.strip_cats.contains(&CAT_BOOTS));
        assert!(!summer.strip_cats.contains(&CAT_HATS));
        assert!(!summer.strip_cats.contains(&CAT_STUBBLE));

        // Arthur Morgan v1.1.0 Gunslinger & Rugged Outlaw use slim crewneck tees (`CAT_TSHIRTS`)
        // under fitted jackets, strip bulky `CAT_SHIRTS` to eliminate chest clipping, use the
        // rugged short beard (`0x11e6_da7c`), and stay within calibrated non-bloated morph limits!
        for idx in [0usize, 2usize] {
            let o = &pack.outfits[idx];
            assert!(
                o.strip_cats.contains(&CAT_SHIRTS),
                "Arthur jacket outfit '{}' must strip bulky CAT_SHIRTS",
                o.name
            );
            assert!(!o.strip_cats.contains(&CAT_TSHIRTS));
            assert!(!o.strip_cats.contains(&CAT_JACKETS));
            assert!(o.items.iter().any(|&(h, _)| h == 0x11e6_da7c));
            assert!(o.body_muscle <= 0.30);
            assert!(o.granular_morphs.iter().all(|&(_, v)| v <= 0.20));
        }
    }

    #[test]
    fn height_cm_185_with_default_scale_1_0_is_not_clobbered() {
        assert_eq!(effective_override_scale(185, 1.0), None);
        assert_eq!(effective_override_scale(185, 1.000), None);
        assert_eq!(effective_override_scale(185, 1.25), Some(1.25));
        assert_eq!(effective_override_scale(180, 1.0), Some(1.0));
    }

    #[test]
    fn disk_pack_discovery_links_sibling_outfits_and_overrides_builtin() {
        let tmp = std::env::temp_dir().join(format!(
            "m0_custom_char_test_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&tmp);
        let stuff_dir = tmp.join("Larp").join("M0ModMenu").join("trainer");
        let pack_dir = tmp.join("characters").join("arthur_morgan");
        let outfits_dir = pack_dir.join("outfits");
        std::fs::create_dir_all(&stuff_dir).unwrap();
        std::fs::create_dir_all(&outfits_dir).unwrap();

        std::fs::write(
            pack_dir.join("character.json"),
            r#"{
                "schema_version": 1,
                "id": "arthur_morgan",
                "name": "Arthur Morgan",
                "author": "Test Builder",
                "version": "1.0.1",
                "tier": 1,
                "rig": "male",
                "base_model": { "model_name": "player_story000_01", "key64": "0xfbf1dae41545b75d", "base_look_hash": "0xb9553f0c" },
                "wardrobe_additions": [
                    { "item_hash": "0x42d4e165", "var_hash": "0x00000000", "slot": "hats" },
                    { "item_hash": "0x0ed7bb50", "var_hash": "0x00000000", "slot": "hair" }
                ],
                "body_profile": { "fat": 0.15, "muscle": 0.55, "height_cm": 185, "scale": 1.0, "granular_morphs": [] }
            }"#,
        )
        .unwrap();
        std::fs::write(
            outfits_dir.join("Arthur Morgan - Gunslinger.json"),
            r#"{"name": "Arthur Morgan - Gunslinger", "base_outfit_hash": "0xb9553f0c", "metaped_type": 0, "items": [{"item": "0x0ed7bb50", "var": "0x00000000"}, {"item": "0x42d4e165", "var": "0x00000000"}], "body_fat": 0.15, "body_muscle": 0.55, "body_height_cm": 185, "player_scale": 1.0, "granular_morphs": []}"#,
        )
        .unwrap();
        std::fs::write(
            outfits_dir.join("Arthur Morgan - Summer Gunslinger.json"),
            r#"{"name": "Arthur Morgan - Summer Gunslinger", "base_outfit_hash": "0x990fde26", "metaped_type": 0, "items": [{"item": "0x3e0b897a", "var": "0x00000000"}, {"item": "0x17e37633", "var": "0x00000000"}], "body_fat": 0.12, "body_muscle": 0.55, "body_height_cm": 185, "player_scale": 1.0, "granular_morphs": []}"#,
        )
        .unwrap();

        let packs = discover_custom_char_packs(&stuff_dir);
        assert_eq!(packs.len(), 3);
        assert_eq!(packs[0].id, "arthur_morgan");
        assert_eq!(packs[0].source_tag, "DISK");
        assert_eq!(packs[0].version, "1.0.1");
        assert_eq!(packs[0].outfits.len(), 2);
        assert_eq!(packs[0].outfits[0].name, "Gunslinger");
        assert_eq!(packs[0].outfits[1].name, "Summer Gunslinger");
        assert_eq!(packs[1].id, "furverts_pack");
        assert_eq!(packs[1].source_tag, "BUILT-IN");
        assert_eq!(packs[2].id, "iron_man");
        assert_eq!(packs[2].source_tag, "BUILT-IN");

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn builtin_furverts_pack_has_verified_outfits_and_safe_costume_strips() {
        let pack = builtin_furverts_pack();
        assert_eq!(pack.id, "furverts_pack");
        assert_eq!(pack.outfits.len(), 6);
        assert_eq!(pack.outfits[0].name, "Chase (Fox Fursuit)");
        assert_eq!(pack.outfits[1].name, "Apex (Lioness Fursuit)");
        assert_eq!(pack.outfits[2].name, "Rottweiler / Dog Fursuit");
        assert_eq!(pack.outfits[3].name, "Black Wolf Fursuit");
        assert_eq!(pack.outfits[4].name, "Lucia Black Cat Suit");
        assert_eq!(pack.outfits[5].name, "Lucia Tactical Cat Suit");

        // Chase uses the white-belly spotted fursuit (`0xf8d3_6144`) and Black Wolf uses the solid
        // black fursuit (`0x6df7_e091`) — matching their heads cleanly!
        let chase_spec = pack.build_apply_spec(0, false).expect("chase spec");
        assert_eq!(chase_spec.required_mp_type, 0);
        assert_eq!(chase_spec.target_model_hash64, MODEL_HASH_JASON);
        assert_eq!(chase_spec.items[0].0, 0xf8d3_6144); // CAT_COSTUME first
        assert!(chase_spec.strip_cats.contains(&CAT_SHIRTS));
        assert!(chase_spec.strip_cats.contains(&CAT_PANTS));
        assert!(chase_spec.strip_cats.contains(&CAT_HATS));
        assert!(!chase_spec.strip_cats.contains(&CAT_COSTUME));
        assert!(!chase_spec.strip_cats.contains(&CAT_MASKS));
        assert!(!chase_spec.strip_cats.contains(&CAT_GLOVES));
        assert!(!chase_spec.strip_cats.contains(&CAT_SHOES));
        for &prot in PROTECTED_BODY_CATS {
            assert!(!chase_spec.strip_cats.contains(&prot));
        }

        let wolf_spec = pack.build_apply_spec(3, false).expect("wolf spec");
        assert_eq!(wolf_spec.items[0].0, 0x6df7_e091); // Solid black fursuit body!

        // Female Lucia Black Cat Suit uses 100%-verified clothed hoodie + leather pants + boots +
        // gloves + Cat head (NEVER broken `0xad37_e894`, zero nudity!) and strips bra/nipples safely!
        let lucia_spec = pack.build_apply_spec(4, false).expect("lucia cat suit spec");
        assert_eq!(lucia_spec.required_mp_type, 1);
        assert_eq!(lucia_spec.target_model_hash64, MODEL_HASH_LUCIA);
        assert!(!lucia_spec.items.iter().any(|&(h, _)| h == 0xad37_e894));
        assert!(lucia_spec.strip_cats.contains(&CAT_UNDERWEAR_BRA));
        assert!(lucia_spec.strip_cats.contains(&CAT_BODYNIPPLES));
        assert!(!lucia_spec.strip_cats.contains(&CAT_HOODIES));
        assert!(!lucia_spec.strip_cats.contains(&CAT_PANTS));
        assert!(!lucia_spec.strip_cats.contains(&CAT_BOOTS));
        assert!(!lucia_spec.strip_cats.contains(&CAT_GLOVES));
        assert!(!lucia_spec.strip_cats.contains(&CAT_MASKS));

        // Lucia Tactical Cat Suit preserves her native Full-Body Tactical Suit (`0xc7ee_b79b`)!
        let lucia_tac = pack.build_apply_spec(5, false).expect("lucia tactical cat suit spec");
        assert_eq!(lucia_tac.required_mp_type, 1);
        assert_eq!(lucia_tac.base_outfit_hash, 0xc7ee_b79b);
        assert!(!lucia_tac.strip_cats.contains(&CAT_COSTUME));
        assert!(!lucia_tac.strip_cats.contains(&CAT_MASKS));
    }

    #[test]
    fn builtin_iron_man_pack_has_verified_outfits_and_safe_strips() {
        let pack = builtin_iron_man_pack();
        assert_eq!(pack.id, "iron_man");
        assert_eq!(pack.outfits.len(), 3);
        assert_eq!(pack.outfits[0].name, "Mark Red & Gold (Jason)");
        assert_eq!(pack.outfits[1].name, "Stealth Tactical (Jason)");
        assert_eq!(pack.outfits[2].name, "Rescue Suit (Lucia)");

        let mk_red = pack.build_apply_spec(0, false).expect("mark red spec");
        assert_eq!(mk_red.required_mp_type, 0);
        assert_eq!(mk_red.target_model_hash64, MODEL_HASH_JASON);
        assert!(mk_red.items.iter().any(|&(h, _)| h == 0x758b_2de7));
        assert!(mk_red.items.iter().any(|&(h, _)| h == 0x07d3_65ef));
        assert!(!mk_red.strip_cats.contains(&CAT_TSHIRTS));
        assert!(!mk_red.strip_cats.contains(&CAT_JACKETS));
        assert!(!mk_red.strip_cats.contains(&CAT_PANTS));
        assert!(!mk_red.strip_cats.contains(&CAT_BOOTS));
        assert!(!mk_red.strip_cats.contains(&CAT_GLOVES));
        assert!(!mk_red.strip_cats.contains(&CAT_MASKS));
        for &prot in PROTECTED_BODY_CATS {
            assert!(!mk_red.strip_cats.contains(&prot));
        }

        let stealth = pack.build_apply_spec(1, false).expect("stealth spec");
        assert_eq!(stealth.required_mp_type, 0);
        assert!(stealth.items.iter().any(|&(h, _)| h == 0xf55f_a026));
        assert!(stealth.strip_cats.contains(&CAT_TSHIRTS));
        assert!(!stealth.strip_cats.contains(&CAT_SHIRTS));
        assert!(!stealth.strip_cats.contains(&CAT_JACKETS));

        let rescue = pack.build_apply_spec(2, false).expect("rescue spec");
        assert_eq!(rescue.required_mp_type, 1);
        assert_eq!(rescue.target_model_hash64, MODEL_HASH_LUCIA);
        assert!(rescue.strip_cats.contains(&CAT_UNDERWEAR_BRA));
        assert!(rescue.strip_cats.contains(&CAT_BODYNIPPLES));
        assert!(!rescue.strip_cats.contains(&CAT_SHIRTS));
        assert!(!rescue.strip_cats.contains(&CAT_JACKETS));
        assert!(!rescue.strip_cats.contains(&CAT_PANTS));
        assert!(!rescue.strip_cats.contains(&CAT_BOOTS));
        assert!(!rescue.strip_cats.contains(&CAT_GLOVES));
        assert!(!rescue.strip_cats.contains(&CAT_MASKS));
    }
}
