//! Curated Leonida Goofy & Shady Asset Manifest with canonical hash + `names.json`
//! fallback resolution and graceful degradation.
//!
//! Never emits hash `0` on missing assets: every row carries an explicit `available: bool`
//! flag so `src/trainer_ui.rs` cleanly marks unresolved rows unavailable if a future
//! GTA VI patch renames or drops an entry.

use crate::names;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedHash64 {
    pub id: &'static str,
    pub display_name: String,
    pub hash: u64,
    pub available: bool,
}

impl ResolvedHash64 {
    #[inline]
    pub fn hash_if_available(&self) -> Option<u64> {
        (self.available && self.hash != 0).then_some(self.hash)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedHash32 {
    pub id: &'static str,
    pub display_name: String,
    pub hash: u32,
    pub available: bool,
}

impl ResolvedHash32 {
    #[inline]
    pub fn hash_if_available(&self) -> Option<u32> {
        (self.available && self.hash != 0).then_some(self.hash)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedAnim {
    pub id: &'static str,
    pub display_name: String,
    pub dict_hash: u32,
    pub clip_hash: u32,
    pub looped: bool,
    pub available: bool,
}

impl ResolvedAnim {
    #[inline]
    pub fn hashes_if_available(&self) -> Option<(u32, u32, bool)> {
        (self.available && self.dict_hash != 0 && self.clip_hash != 0)
            .then_some((self.dict_hash, self.clip_hash, self.looped))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedItem {
    pub id: &'static str,
    pub display_name: String,
    pub item_hash: u32,
    pub default_qty: u32,
    pub available: bool,
}

impl ResolvedItem {
    #[inline]
    pub fn hash_if_available(&self) -> Option<(u32, u32)> {
        (self.available && self.item_hash != 0).then_some((self.item_hash, self.default_qty.max(1)))
    }
}

/// Abstract lookup provider so tests can verify both live `names.json` resolution AND
/// synthetic missing-hash degradation without mutating global `names` state.
pub trait ManifestLookup {
    fn lookup_vehicle_hash(&self, hash64: u64) -> Option<String>;
    fn find_vehicle_name(&self, name: &str) -> Option<(u64, String)>;
    fn lookup_ped_hash(&self, hash64: u64) -> Option<String>;
    fn find_ped_name(&self, name: &str) -> Option<(u64, String)>;
    fn lookup_weapon_hash(&self, hash32: u32) -> Option<String>;
    fn find_weapon_name(&self, name: &str) -> Option<(u32, String)>;
    fn animations(&self) -> Vec<names::AnimCatalogEntry>;
    fn items(&self) -> Vec<names::InventoryItemEntry>;
}

pub struct LiveNamesLookup;

impl ManifestLookup for LiveNamesLookup {
    fn lookup_vehicle_hash(&self, hash64: u64) -> Option<String> {
        names::lookup_vehicle(hash64)
    }

    fn find_vehicle_name(&self, name: &str) -> Option<(u64, String)> {
        names::find_vehicle_hash_by_name(name)
    }

    fn lookup_ped_hash(&self, hash64: u64) -> Option<String> {
        names::lookup_ped(hash64).map(|e| e.name)
    }

    fn find_ped_name(&self, name: &str) -> Option<(u64, String)> {
        names::find_ped_hash_by_name(name)
    }

    fn lookup_weapon_hash(&self, hash32: u32) -> Option<String> {
        names::lookup_weapon(hash32)
    }

    fn find_weapon_name(&self, name: &str) -> Option<(u32, String)> {
        names::find_weapon_hash_by_name(name)
    }

    fn animations(&self) -> Vec<names::AnimCatalogEntry> {
        names::animations()
    }

    fn items(&self) -> Vec<names::InventoryItemEntry> {
        names::inventory_items()
    }
}

fn resolve_veh<L: ManifestLookup>(
    lk: &L,
    id: &'static str,
    canonical_hash: u64,
    fallback_name: &'static str,
) -> ResolvedHash64 {
    if let Some(name) = lk.lookup_vehicle_hash(canonical_hash) {
        return ResolvedHash64 {
            id,
            display_name: name,
            hash: canonical_hash,
            available: true,
        };
    }
    if let Some((h, name)) = lk.find_vehicle_name(fallback_name)
        && h != 0
    {
        return ResolvedHash64 {
            id,
            display_name: name,
            hash: h,
            available: true,
        };
    }
    ResolvedHash64 {
        id,
        display_name: fallback_name.to_owned(),
        hash: 0,
        available: false,
    }
}

fn resolve_ped<L: ManifestLookup>(
    lk: &L,
    id: &'static str,
    canonical_hash: u64,
    fallback_name: &'static str,
) -> ResolvedHash64 {
    if let Some(name) = lk.lookup_ped_hash(canonical_hash) {
        return ResolvedHash64 {
            id,
            display_name: name,
            hash: canonical_hash,
            available: true,
        };
    }
    if let Some((h, name)) = lk.find_ped_name(fallback_name)
        && h != 0
    {
        return ResolvedHash64 {
            id,
            display_name: name,
            hash: h,
            available: true,
        };
    }
    ResolvedHash64 {
        id,
        display_name: fallback_name.to_owned(),
        hash: 0,
        available: false,
    }
}

fn resolve_wep<L: ManifestLookup>(
    lk: &L,
    id: &'static str,
    canonical_hash: u32,
    fallback_name: &'static str,
) -> ResolvedHash32 {
    if let Some(name) = lk.lookup_weapon_hash(canonical_hash) {
        return ResolvedHash32 {
            id,
            display_name: name,
            hash: canonical_hash,
            available: true,
        };
    }
    if let Some((h, name)) = lk.find_weapon_name(fallback_name)
        && h != 0
    {
        return ResolvedHash32 {
            id,
            display_name: name,
            hash: h,
            available: true,
        };
    }
    ResolvedHash32 {
        id,
        display_name: fallback_name.to_owned(),
        hash: 0,
        available: false,
    }
}

fn resolve_anim(
    anims: &[names::AnimCatalogEntry],
    id: &'static str,
    canonical_dict: u32,
    canonical_clip: u32,
    fallback_name: &'static str,
) -> ResolvedAnim {
    if let Some(a) = anims
        .iter()
        .find(|a| a.dict_hash == canonical_dict && a.clip_hash == canonical_clip)
    {
        return ResolvedAnim {
            id,
            display_name: a.name.clone(),
            dict_hash: a.dict_hash,
            clip_hash: a.clip_hash,
            looped: a.looped,
            available: true,
        };
    }
    let q = fallback_name.to_ascii_lowercase();
    if let Some(a) = anims
        .iter()
        .find(|a| a.name.to_ascii_lowercase().contains(&q))
    {
        return ResolvedAnim {
            id,
            display_name: a.name.clone(),
            dict_hash: a.dict_hash,
            clip_hash: a.clip_hash,
            looped: a.looped,
            available: a.dict_hash != 0 && a.clip_hash != 0,
        };
    }
    ResolvedAnim {
        id,
        display_name: fallback_name.to_owned(),
        dict_hash: 0,
        clip_hash: 0,
        looped: true,
        available: false,
    }
}

fn resolve_item(
    items: &[names::InventoryItemEntry],
    id: &'static str,
    canonical_hash: u32,
    fallback_name: &'static str,
) -> ResolvedItem {
    if let Some(it) = items.iter().find(|it| it.item_hash == canonical_hash) {
        return ResolvedItem {
            id,
            display_name: it.name.clone(),
            item_hash: it.item_hash,
            default_qty: it.default_qty.max(1),
            available: true,
        };
    }
    let q = fallback_name.to_ascii_lowercase();
    if let Some(it) = items
        .iter()
        .find(|it| it.name.to_ascii_lowercase() == q)
        .or_else(|| {
            items
                .iter()
                .find(|it| it.name.to_ascii_lowercase().contains(&q))
        })
    {
        return ResolvedItem {
            id,
            display_name: it.name.clone(),
            item_hash: it.item_hash,
            default_qty: it.default_qty.max(1),
            available: it.item_hash != 0,
        };
    }
    ResolvedItem {
        id,
        display_name: fallback_name.to_owned(),
        item_hash: 0,
        default_qty: 1,
        available: false,
    }
}

/// Complete resolved Phase-1 Leonida Goofy & Shady manifest.
#[derive(Clone, Debug)]
pub struct GoofyManifest {
    // Cursed Vehicles
    pub veh_wheelchair: ResolvedHash64,
    pub veh_taco_van: ResolvedHash64,
    pub veh_airboat: ResolvedHash64,
    pub veh_tow_ring: ResolvedHash64,
    pub veh_caddy: ResolvedHash64,
    pub veh_bulldozer: ResolvedHash64,
    pub veh_airtug: ResolvedHash64,

    // Florida Man, Cryptids & Comedy Peds
    pub ped_humpback_whale: ResolvedHash64,
    pub ped_sperm_whale: ResolvedHash64,
    pub ped_two_headed_gator: ResolvedHash64,
    pub ped_mutated_croc: ResolvedHash64,
    pub ped_mermaid: ResolvedHash64,
    pub ped_naked_john: ResolvedHash64,
    pub ped_jimmy: ResolvedHash64,
    pub ped_dodo_steve: ResolvedHash64,
    pub ped_dealergoon_joe: ResolvedHash64,
    pub ped_swamp_cult: ResolvedHash64,
    pub ped_swamp_folk: ResolvedHash64,
    pub ped_party_redneck: ResolvedHash64,
    pub ped_strip_dancer: ResolvedHash64,
    pub ped_bar_dancer: ResolvedHash64,
    pub ped_bouncer: ResolvedHash64,
    pub ped_arcade_zombie: ResolvedHash64,
    pub ped_chimpanzee: ResolvedHash64,

    // Florida Man Joke Arsenal Weapons
    pub wep_manure_spray: ResolvedHash32,
    pub wep_spray_chemicals: ResolvedHash32,
    pub wep_wheee_disc: ResolvedHash32,
    pub wep_football: ResolvedHash32,
    pub wep_basketball: ResolvedHash32,
    pub wep_tennis_racket: ResolvedHash32,
    pub wep_golf_club: ResolvedHash32,
    pub wep_easter_egg: ResolvedHash32,
    pub wep_coil_shocker: ResolvedHash32,
    pub wep_metal_detector: ResolvedHash32,
    pub wep_sledgehammer: ResolvedHash32,

    // Flashmob Animations
    pub anim_twerk: ResolvedAnim,
    pub anim_pole_dance: ResolvedAnim,
    pub anim_techno_rave: ResolvedAnim,
    pub anim_cringe_dance: ResolvedAnim,
    pub anim_drunk_dance: ResolvedAnim,
    pub anim_pushups: ResolvedAnim,
    pub anim_squats: ResolvedAnim,
    pub anim_yoga: ResolvedAnim,
    pub anim_hands_up: ResolvedAnim,
    pub anim_sleep_ground: ResolvedAnim,

    // Shady Black Market Items
    pub item_acid: ResolvedItem,
    pub item_shrooms: ResolvedItem,
    pub item_molly: ResolvedItem,
    pub item_purple_drank: ResolvedItem,
    pub item_cocaine: ResolvedItem,
    pub item_weed: ResolvedItem,
    pub item_joint: ResolvedItem,
    pub item_driip_vape: ResolvedItem,
    pub item_anabolics: ResolvedItem,
    pub item_key_cloner: ResolvedItem,
    pub item_lockpick: ResolvedItem,
    pub item_stash_cash: ResolvedItem,
    pub item_gold: ResolvedItem,
    pub item_diamond_chain: ResolvedItem,
    pub item_whiskey: ResolvedItem,
    pub item_champagne: ResolvedItem,
    pub item_beer: ResolvedItem,
    pub item_hot_sauce: ResolvedItem,
    pub item_donut: ResolvedItem,
}

impl GoofyManifest {
    /// Resolves all curated assets from the live loaded `names.json` database.
    pub fn resolve_live() -> Self {
        Self::resolve_with(&LiveNamesLookup)
    }

    /// Resolves all curated assets using an arbitrary [`ManifestLookup`] provider.
    pub fn resolve_with<L: ManifestLookup>(lk: &L) -> Self {
        let anims = lk.animations();
        let items = lk.items();

        Self {
            // Curated Vehicles (verified canonical hashes from `names.json`)
            veh_wheelchair: resolve_veh(lk, "wheelchair", 0x7f6580222551992e, "Obey Wheelchair"),
            veh_taco_van: resolve_veh(lk, "taco_van", 0x17cbd2686317a450, "Brute Taco Van"),
            veh_airboat: resolve_veh(lk, "airboat", 0x10880fec5b245c35, "Airgator Airboat"),
            veh_tow_ring: resolve_veh(lk, "tow_ring", 0xb65a13c589daa389, "Inflatable Tow Ring"),
            veh_caddy: resolve_veh(lk, "caddy", 0x7859cdc26928ce2d, "Maibatsu Caddy"),
            veh_bulldozer: resolve_veh(lk, "bulldozer", 0xdb4399e43a1c19de, "HVY Bulldozer"),
            veh_airtug: resolve_veh(lk, "airtug", 0xf5ccdb992ca0bfd0, "HVY Airtug"),

            // Curated Leonida Peds & Cryptids
            ped_humpback_whale: resolve_ped(lk, "humpback_whale", 0xedac520b2013a1b1, "Humpback Whale"),
            ped_sperm_whale: resolve_ped(lk, "sperm_whale", 0xdd7f9e77506b9b78, "Sperm Whale"),
            ped_two_headed_gator: resolve_ped(lk, "two_headed_gator", 0x16ce78044eed2b21, "Two-Headed Alligator"),
            ped_mutated_croc: resolve_ped(lk, "mutated_croc", 0x261b04d6faf12141, "Mutated Crocodile"),
            ped_mermaid: resolve_ped(lk, "mermaid", 0xe525fb690d0f7922, "Formaldehyde Mermaid"),
            ped_naked_john: resolve_ped(lk, "naked_john", 0x2a48446c69f9d5fa, "Naked John"),
            ped_jimmy: resolve_ped(lk, "jimmy", 0x3c8873a0accdab46, "Jimmy De Santa"),
            ped_dodo_steve: resolve_ped(lk, "dodo_steve", 0x2b0c04be04a78598, "Dodo Steve"),
            ped_dealergoon_joe: resolve_ped(lk, "dealergoon_joe", 0x16ef8d8fbb7f364e, "Dealergoon Joe"),
            ped_swamp_cult: resolve_ped(lk, "swamp_cult", 0x542fd00a22f3d6c9, "Swamp Cult"),
            ped_swamp_folk: resolve_ped(lk, "swamp_folk", 0x734f1ca9f10eb25c, "Budget Swamp Folk"),
            ped_party_redneck: resolve_ped(lk, "party_redneck", 0x32f1634ae46fb05c, "Party Redneck"),
            ped_strip_dancer: resolve_ped(lk, "strip_dancer", 0x220511637ce6ab91, "Strip Club Dancer"),
            ped_bar_dancer: resolve_ped(lk, "bar_dancer", 0x7591e3692bc9a4f6, "Bar Dancer"),
            ped_bouncer: resolve_ped(lk, "bouncer", 0x96d92d9f2d39d637, "Delights Bouncer"),
            ped_arcade_zombie: resolve_ped(lk, "arcade_zombie", 0xfbc06c02c6060292, "Arcade Zombie"),
            ped_chimpanzee: resolve_ped(lk, "chimpanzee", 0x813496669306689d, "Western Chimpanzee"),

            // Curated Joke Arsenal Weapons
            wep_manure_spray: resolve_wep(lk, "manure_spray", 0x85e41350, "Manure Spray"),
            wep_spray_chemicals: resolve_wep(lk, "spray_chemicals", 0x0555971d, "Spray Chemicals"),
            wep_wheee_disc: resolve_wep(lk, "wheee_disc", 0x48281305, "Wheee Disc"),
            wep_football: resolve_wep(lk, "football", 0x300aea9f, "Football"),
            wep_basketball: resolve_wep(lk, "basketball", 0x665a20b5, "Basketball"),
            wep_tennis_racket: resolve_wep(lk, "tennis_racket", 0x7b806ace, "Tennis Racket"),
            wep_golf_club: resolve_wep(lk, "golf_club", 0x0208ac5f, "Golf Club"),
            wep_easter_egg: resolve_wep(lk, "easter_egg", 0xb77a8708, "Easter Egg"),
            wep_coil_shocker: resolve_wep(lk, "coil_shocker", 0xf591e1d5, "Coil Shocker"),
            wep_metal_detector: resolve_wep(lk, "metal_detector", 0xd17e2826, "Metal Detector"),
            wep_sledgehammer: resolve_wep(lk, "sledgehammer", 0x027df103, "Sledgehammer"),

            // Curated Flashmob Animations
            anim_twerk: resolve_anim(&anims, "twerk", 0xffd974c1, 0xe58ba1fc, "Twerk Dance"),
            anim_pole_dance: resolve_anim(&anims, "pole_dance", 0x12a9760f, 0x095f918d, "Pole Dance Loop A"),
            anim_techno_rave: resolve_anim(&anims, "techno_rave", 0x9a3fb9f1, 0xe58ba1fc, "Techno / Rave (Max Energy)"),
            anim_cringe_dance: resolve_anim(&anims, "cringe_dance", 0x0ed20e6a, 0xe58ba1fc, "Cringe / Awkward"),
            anim_drunk_dance: resolve_anim(&anims, "drunk_dance", 0x4bec2241, 0xe58ba1fc, "Drunk Dance"),
            anim_pushups: resolve_anim(&anims, "pushups", 0xf3e7fe50, 0xe58ba1fc, "Pushups"),
            anim_squats: resolve_anim(&anims, "squats", 0xad370fbb, 0xe58ba1fc, "Squats"),
            anim_yoga: resolve_anim(&anims, "yoga", 0x62c251e0, 0xe58ba1fc, "Yoga Pose"),
            anim_hands_up: resolve_anim(&anims, "hands_up", 0x4e8aa0c8, 0x4c633d07, "Hands Up Loop"),
            anim_sleep_ground: resolve_anim(&anims, "sleep_ground", 0x1037cb85, 0xe58ba1fc, "Sleep Face Down"),

            // Curated Shady Black Market Items
            item_acid: resolve_item(&items, "acid", 0x1447376b, "Acid"),
            item_shrooms: resolve_item(&items, "shrooms", 0x849efa14, "Shrooms"),
            item_molly: resolve_item(&items, "molly", 0xf7e34c21, "Molly"),
            item_purple_drank: resolve_item(&items, "purple_drank", 0x2344ad8c, "Purple Drank"),
            item_cocaine: resolve_item(&items, "cocaine", 0xe60d02f5, "Cocaine"),
            item_weed: resolve_item(&items, "weed", 0xbefb879f, "Weed"),
            item_joint: resolve_item(&items, "joint", 0xa1de5a95, "Joint"),
            item_driip_vape: resolve_item(&items, "driip_vape", 0xdbeca8c0, "Driip Vape"),
            item_anabolics: resolve_item(&items, "anabolics", 0xb86e6a13, "Anabolics"),
            item_key_cloner: resolve_item(&items, "key_cloner", 0x80718941, "Key Cloner"),
            item_lockpick: resolve_item(&items, "lockpick", 0x54e65fba, "Lockpick"),
            item_stash_cash: resolve_item(&items, "stash_cash", 0x6dd5a792, "Stash Bag of Cash"),
            item_gold: resolve_item(&items, "gold", 0xb6fb86ed, "Gold"),
            item_diamond_chain: resolve_item(&items, "diamond_chain", 0x42356b56, "Diamond Chain"),
            item_whiskey: resolve_item(&items, "whiskey", 0x2a91a3b2, "Macbeth Whiskey"),
            item_champagne: resolve_item(&items, "champagne", 0x2f757aa2, "Champagne (#1)"),
            item_beer: resolve_item(&items, "beer", 0x9a004546, "Barracho Beer"),
            item_hot_sauce: resolve_item(&items, "hot_sauce", 0xa73aaf14, "Belial Hot Sauce"),
            item_donut: resolve_item(&items, "donut", 0xb8399391, "Glazed Donut"),
        }
    }

    pub fn joke_pack_weapons(&self) -> Vec<u32> {
        [
            &self.wep_manure_spray,
            &self.wep_spray_chemicals,
            &self.wep_wheee_disc,
            &self.wep_football,
            &self.wep_basketball,
            &self.wep_tennis_racket,
            &self.wep_golf_club,
            &self.wep_easter_egg,
            &self.wep_coil_shocker,
            &self.wep_metal_detector,
            &self.wep_sledgehammer,
        ]
        .into_iter()
        .filter_map(|w| w.hash_if_available())
        .collect()
    }

    pub fn street_stash_items(&self) -> Vec<(u32, u32)> {
        [
            &self.item_acid,
            &self.item_shrooms,
            &self.item_molly,
            &self.item_purple_drank,
            &self.item_cocaine,
            &self.item_weed,
            &self.item_joint,
            &self.item_driip_vape,
            &self.item_anabolics,
        ]
        .into_iter()
        .filter_map(|it| it.hash_if_available())
        .collect()
    }

    pub fn heist_kit_items(&self) -> Vec<(u32, u32)> {
        [
            &self.item_key_cloner,
            &self.item_lockpick,
            &self.item_stash_cash,
            &self.item_gold,
            &self.item_diamond_chain,
        ]
        .into_iter()
        .filter_map(|it| it.hash_if_available())
        .collect()
    }

    pub fn booze_munchies_items(&self) -> Vec<(u32, u32)> {
        [
            &self.item_whiskey,
            &self.item_champagne,
            &self.item_beer,
            &self.item_hot_sauce,
            &self.item_donut,
        ]
        .into_iter()
        .filter_map(|it| it.hash_if_available())
        .collect()
    }

    pub fn availability_counts(&self) -> (usize, usize) {
        let flags = [
            self.veh_wheelchair.available,
            self.veh_taco_van.available,
            self.veh_airboat.available,
            self.veh_tow_ring.available,
            self.veh_caddy.available,
            self.veh_bulldozer.available,
            self.veh_airtug.available,
            self.ped_humpback_whale.available,
            self.ped_sperm_whale.available,
            self.ped_two_headed_gator.available,
            self.ped_mutated_croc.available,
            self.ped_mermaid.available,
            self.ped_naked_john.available,
            self.ped_jimmy.available,
            self.ped_dodo_steve.available,
            self.ped_dealergoon_joe.available,
            self.ped_swamp_cult.available,
            self.ped_swamp_folk.available,
            self.ped_party_redneck.available,
            self.ped_strip_dancer.available,
            self.ped_bar_dancer.available,
            self.ped_bouncer.available,
            self.ped_arcade_zombie.available,
            self.ped_chimpanzee.available,
            self.wep_manure_spray.available,
            self.wep_spray_chemicals.available,
            self.wep_wheee_disc.available,
            self.wep_football.available,
            self.wep_basketball.available,
            self.wep_tennis_racket.available,
            self.wep_golf_club.available,
            self.wep_easter_egg.available,
            self.wep_coil_shocker.available,
            self.wep_metal_detector.available,
            self.wep_sledgehammer.available,
            self.anim_twerk.available,
            self.anim_pole_dance.available,
            self.anim_techno_rave.available,
            self.anim_cringe_dance.available,
            self.anim_drunk_dance.available,
            self.anim_pushups.available,
            self.anim_squats.available,
            self.anim_yoga.available,
            self.anim_hands_up.available,
            self.anim_sleep_ground.available,
            self.item_acid.available,
            self.item_shrooms.available,
            self.item_molly.available,
            self.item_purple_drank.available,
            self.item_cocaine.available,
            self.item_weed.available,
            self.item_joint.available,
            self.item_driip_vape.available,
            self.item_anabolics.available,
            self.item_key_cloner.available,
            self.item_lockpick.available,
            self.item_stash_cash.available,
            self.item_gold.available,
            self.item_diamond_chain.available,
            self.item_whiskey.available,
            self.item_champagne.available,
            self.item_beer.available,
            self.item_hot_sauce.available,
            self.item_donut.available,
        ];
        let avail = flags.iter().filter(|&&b| b).count();
        (avail, flags.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    struct EmptyLookup;
    impl ManifestLookup for EmptyLookup {
        fn lookup_vehicle_hash(&self, _: u64) -> Option<String> { None }
        fn find_vehicle_name(&self, _: &str) -> Option<(u64, String)> { None }
        fn lookup_ped_hash(&self, _: u64) -> Option<String> { None }
        fn find_ped_name(&self, _: &str) -> Option<(u64, String)> { None }
        fn lookup_weapon_hash(&self, _: u32) -> Option<String> { None }
        fn find_weapon_name(&self, _: &str) -> Option<(u32, String)> { None }
        fn animations(&self) -> Vec<names::AnimCatalogEntry> { Vec::new() }
        fn items(&self) -> Vec<names::InventoryItemEntry> { Vec::new() }
    }

    #[test]
    fn names_json_manifest_graceful_degradation() {
        // 1. Verify graceful degradation when `names.json` lacks entries: NEVER emits hash 0!
        let degraded = GoofyManifest::resolve_with(&EmptyLookup);
        assert!(!degraded.veh_wheelchair.available);
        assert_eq!(degraded.veh_wheelchair.hash_if_available(), None);
        assert!(!degraded.ped_humpback_whale.available);
        assert_eq!(degraded.ped_humpback_whale.hash_if_available(), None);
        assert!(!degraded.wep_manure_spray.available);
        assert_eq!(degraded.wep_manure_spray.hash_if_available(), None);
        assert!(!degraded.anim_twerk.available);
        assert_eq!(degraded.anim_twerk.hashes_if_available(), None);
        assert!(!degraded.item_acid.available);
        assert_eq!(degraded.item_acid.hash_if_available(), None);
        assert!(degraded.joke_pack_weapons().is_empty());
        assert!(degraded.street_stash_items().is_empty());
        assert_eq!(degraded.availability_counts().0, 0);

        // 2. Verify live resolution against real `assets/trainer/names.json` resolves 100%!
        let assets_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("assets")
            .join("trainer");
        let loaded = names::reload(&assets_dir);
        assert!(loaded > 1000, "expected full names.json, got {loaded}");

        let live = GoofyManifest::resolve_live();
        let (avail, total) = live.availability_counts();
        assert_eq!(
            avail, total,
            "all {total} curated Leonida goofy assets must resolve from assets/trainer/names.json (resolved {avail}/{total})"
        );
        assert!(live.veh_wheelchair.hash_if_available().is_some());
        assert!(live.ped_two_headed_gator.hash_if_available().is_some());
        assert!(live.wep_manure_spray.hash_if_available().is_some());
        assert!(live.anim_twerk.hashes_if_available().is_some());
        assert!(live.item_purple_drank.hash_if_available().is_some());
    }
}
