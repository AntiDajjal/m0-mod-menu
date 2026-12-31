//! Built-In GTA VI 1.0.2.1 Trainer & Crash-Shielded Protagonist Swap UI (`M0 Mod Menu v1.0.0`).
//!
//! Powered by `m0-trainer-engine` (`rvas.json` + `names.json`) with live game-resource
//! 2D vehicle showroom rendering (`ttdb_ui.ttpf`) and native Protagonist Swap (`[F5]`).

use m0_trainer_engine as eng;
use m0_trainer_engine::hook::{self, MainThreadCmd};
use m0_trainer_engine::names::PedCatalogCategory;

use crate::menu::{ApplyMode, ItemAction, MenuItem, SubmenuId};

pub const CASH_ACCOUNTS: &[&str] = &[
    "Pocket Cash (Bills)",
    "BuckMe / Wallet (ATM)",
    "Safe / Stash Bag",
    "Both (Cash + BuckMe)",
];
pub const PROFILE_TARGETS: &[&str] = &["Active Protagonist", "Jason (P0)", "Lucia (P1)", "Both Leads"];
/// Fallback score per HUD tier (index 0 = lowest). Names come from `criminal_profile_tier_name`
/// (the game's own: Psycho .. Professional).
pub const CRIMINAL_PROFILE_TIER_SCORES: &[f32] = &[-750.0, -250.0, 0.0, 200.0, 450.0];
pub const RELATIONSHIP_MODES: &[(&str, i32)] = &[
    ("Frosty (Strained)", 0),
    ("Tier 1 / 4", 20),
    ("Tier 2 / 4", 45),
    ("Tier 3 / 4", 72),
    ("Tier 4 / 4 (Max Bond)", 100),
];

fn fmt_usd(amount: i64) -> String {
    let neg = amount < 0;
    let abs_s = amount.unsigned_abs().to_string();
    let mut out = String::with_capacity(abs_s.len() + abs_s.len() / 3 + 2);
    if neg {
        out.push('-');
    }
    out.push('$');
    let len = abs_s.len();
    for (i, ch) in abs_s.chars().enumerate() {
        if i > 0 && (len - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

pub const PLAYER_SCALES: &[f32] = &[0.50, 0.75, 1.00, 1.25, 1.50, 1.75, 2.00];
pub const VEH_POWER_MULTS: &[f32] = &[1.0, 1.5, 2.0, 3.0, 5.0, 10.0];
pub const WEP_DMG_MULTS: &[f32] = &[1.0, 2.0, 3.0, 5.0, 10.0];
pub const TIMESCALE_VALS: &[(&str, f32)] = &[
    ("1.00x (Normal)", 1.0),
    ("0.25x (Ultra Slow)", 0.25),
    ("0.50x (Slow-Mo)", 0.50),
    ("0.75x (Cinematic)", 0.75),
    ("1.25x (Brisk)", 1.25),
    ("1.50x (Fast)", 1.50),
    ("2.00x (Turbo)", 2.00),
];
pub const GRAVITY_VALS: &[(&str, f32)] = &[
    ("Normal (1.00)", 1.0),
    ("Moon (0.16)", 0.16),
    ("Low (0.40)", 0.40),
    ("Zero-G (0.00)", 0.0),
    ("Heavy (2.00)", 2.0),
];
pub const WIND_VALS: &[(&str, Option<f32>)] = &[
    ("Vanilla", None),
    ("Calm (0 m/s)", Some(0.0)),
    ("Breeze (8 m/s)", Some(8.0)),
    ("Gale (20 m/s)", Some(20.0)),
    ("Hurricane (40 m/s)", Some(40.0)),
];
pub const SEA_FLOOD_VALS: &[(&str, Option<f32>)] = &[
    ("Normal", None),
    ("Flood +5m", Some(5.0)),
    ("Flood +15m", Some(15.0)),
    ("Flood +35m", Some(35.0)),
    ("Atlantis +80m", Some(80.0)),
];
pub const PED_ROLES: &[&str] = &["Bodyguard", "Neutral", "Attacker"];
pub const PED_FILTERS: &[&str] = &["All Peds", "NPCs", "Animals", "Players"];
pub const ANIMAL_FILTERS: &[&str] = &[
    "All Animals",
    "Predators & Reptiles",
    "Dogs & Cats",
    "Wildlife & Farm",
    "Birds & Flying",
    "Sharks & Aquatic",
];
pub const ANIMAL_ACTION_MODES: &[&str] = &["Play As (Morph)", "Summon Invincible Pet"];
pub const CHAOS_PROFILES: &[(&str, u16, u8)] = &[
    ("Off", 0, 1),
    ("15s Insane (4 Slots)", 15, 4),
    ("25s Classic (2 Slots)", 25, 2),
    ("30s Classic (3 Slots)", 30, 3),
    ("40s Chill (1 Slot)", 40, 1),
];
pub const FREAK_BODY_PRESETS: &[&str] = &[
    "Normal (Reset)",
    "Gigachad / Johnny Bravo",
    "Absolute Unit (Balloon)",
    "Slenderman / Noodle",
    "Tiny Ant-Man Goblin",
    "Giant Titan (225cm)",
    "BBL / Pixar Overdrive",
];
pub const WALK_STYLES: &[&str] = &["Normal", "Swagger", "Drunk", "Injured", "Gangster"];
pub const VOCAL_STYLES: &[(&str, u8, u32)] = &[
    ("Taunt", 3, 0),
    ("Curse", 4, 0),
    ("Insult", 8, 0),
    ("Roar (Animal)", 10, 0),
    ("Bark (Animal)", 10, 1),
    ("Scream (Pain)", 0, 6),
];
pub const MEME_PLATES: &[&str] = &["FL MAN", "M0 GOD", "SUS 420", "YEET 69", "BYE COP", "NO CAP"];
pub const SPOONER_ATTACH_PRESETS: &[&str] = &[
    "Ramp Bumper",
    "Roof Mount",
    "Player Hat",
    "Carry Ahead",
];
pub const LOOT_BAG_TYPES: &[&str] = &[
    "Off (Remove)",
    "Backpack",
    "Duffel Bag",
    "Stash Bag",
    "Explosives Pack",
    "Briefcase",
    "Beach Cooler",
];
pub const FL_MAN_MODES: &[&str] = &["Spawn Ahead", "Play As (Morph)"];
pub const PROTAG_ROSTER_PAGE_SIZE: usize = 18;
pub const PROTAG_ROSTER_GROUPS: [&str; 6] = [
    "Main Cast (Tested)",
    "Recent Picks",
    "Same-Rig Safe Cast",
    "Other Story NPCs",
    "Cross-Gender (Exp.)",
    "All 312+ Characters",
];

fn filtered_protag_roster_indices(lead: usize, group_filter: usize) -> Vec<usize> {
    use eng::protag_swap as ps;
    let r = ps::roster(lead);
    match group_filter {
        0 => (0..ps::quick(lead).min(r.len())).collect(),
        1 => ps::recent(lead),
        2 => (0..r.len())
            .filter(|&i| ps::group(lead, i) == ps::Group::Same)
            .collect(),
        3 => (0..r.len())
            .filter(|&i| ps::group(lead, i) == ps::Group::Unknown)
            .collect(),
        4 => (0..r.len())
            .filter(|&i| ps::group(lead, i) == ps::Group::Other)
            .collect(),
        _ => (0..r.len()).collect(),
    }
}

pub const WARDROBE_PAGE_SIZE: usize = 20;
pub const SPAWNER_PAGE_SIZE: usize = 50;
pub const WARDROBE_GENDERS: &[(&str, &str)] = &[
    ("Strict Active Rig (Auto)", "auto"),
    ("Female + Unisex (Lucia)", "f+u"),
    ("Male + Unisex (Jason)", "m+u"),
    ("Female Only", "f"),
    ("Male Only", "m"),
    ("Unisex / Shared Only", "u"),
    ("All Rigs (May Clip)", "all"),
];
/// `(Label, slot_key, optional_cat_hash)` for segregated Clothing Department browsers.
pub const TOPS_SLOTS: &[(&str, &str, u32)] = &[
    ("All Tops & Outerwear", "", 0),
    ("T-Shirts", "tshirts", 0),
    ("Shirts & Blouses", "shirts", 0),
    ("Tank Tops", "tanktops", 0),
    ("Jackets & Coats", "jackets", eng::wardrobe::CAT_JACKETS),
    ("Hoodies", "jackets", eng::wardrobe::CAT_HOODIES),
    ("Vests", "jackets", eng::wardrobe::CAT_VESTS),
    ("Sweatshirts", "sweatshirts", 0),
    ("Dresses", "dress", 0),
];
pub const BOTTOMS_SLOTS: &[(&str, &str, u32)] = &[
    ("All Bottoms & Underwear", "", 0),
    ("Pants & Jeans", "pants", 0),
    ("Shorts", "shorts", 0),
    ("Skirts", "skirts", 0),
    ("Bras & Bikini Tops", "underwear", eng::wardrobe::CAT_UNDERWEAR_BRA),
    ("Bottoms & Swimwear", "underwear", eng::wardrobe::CAT_UNDERWEAR_BOTTOM),
];
pub const HEADWEAR_SLOTS: &[(&str, &str, u32)] = &[
    ("All Headwear & Face", "", 0),
    ("Hats & Headwear", "hats", 0),
    ("Shades & Glasses", "shades", 0),
    ("Masks", "masks", 0),
];
pub const FOOTWEAR_SLOTS: &[(&str, &str, u32)] = &[
    ("All Footwear & Gear", "", 0),
    ("Sneakers & Shoes", "shoes", eng::wardrobe::CAT_SHOES),
    ("Boots", "shoes", eng::wardrobe::CAT_BOOTS),
    ("Backpacks", "bags", eng::wardrobe::CAT_BACKPACK),
    ("Duffel Bags", "bags", eng::wardrobe::CAT_DUFFEL),
    ("Watches", "watches", 0),
    ("Gloves", "gloves", 0),
];
pub const OUTFIT_COLLECTIONS: &[(&str, &str)] = &[
    ("Active Rig Match", "auto"),
    ("Lucia / Female Outfits", "f"),
    ("Jason / Male Outfits", "m"),
    ("Unisex / Shared Outfits", "u"),
    ("All Outfits", "all"),
];
pub const TATTOO_MAJOR_AREAS: &[&str] = &[
    "All Body Areas",
    "Arms & Hands",
    "Chest, Torso & Back",
    "Legs, Hips & Ankles",
    "Head, Face & Neck",
    "Misc",
];
pub const QUICK_CLEAR_SLOTS: &[(&str, u8)] = &[
    ("Hat / Headwear", eng::wardrobe::CLEAR_GROUP_HAT),
    ("Shades / Eyewear", eng::wardrobe::CLEAR_GROUP_SHADES),
    ("Mask", eng::wardrobe::CLEAR_GROUP_MASK),
    ("Jacket / Hoodie / Vest", eng::wardrobe::CLEAR_GROUP_JACKET),
    ("Top / Shirt / Tank", eng::wardrobe::CLEAR_GROUP_TOP),
    ("Bra / Bikini Top", eng::wardrobe::CLEAR_GROUP_BRA),
    ("Bottoms (Pants/Shorts/Skirt)", eng::wardrobe::CLEAR_GROUP_BOTTOMS),
    ("Dress", eng::wardrobe::CLEAR_GROUP_DRESS),
    ("Footwear (Shoes & Boots)", eng::wardrobe::CLEAR_GROUP_FOOTWEAR),
    ("Bags & Backpacks", eng::wardrobe::CLEAR_GROUP_BAGS),
    ("Watch", eng::wardrobe::CLEAR_GROUP_WATCH),
    ("Gloves", eng::wardrobe::CLEAR_GROUP_GLOVES),
    ("Lower Underwear / Swim", eng::wardrobe::CLEAR_GROUP_UNDERWEAR_BOTTOM),
    ("Hairstyle", eng::wardrobe::CLEAR_GROUP_HAIR),
    ("Facial Hair (Beard/Mustache)", eng::wardrobe::CLEAR_GROUP_FACIAL_HAIR),
];
pub const CLOTHING_SLOTS: &[(&str, &str)] = &[
    ("All Clothing", ""),
    ("T-Shirts", "tshirts"),
    ("Shirts", "shirts"),
    ("Tank Tops", "tanktops"),
    ("Jackets", "jackets"),
    ("Sweatshirts", "sweatshirts"),
    ("Pants", "pants"),
    ("Shorts", "shorts"),
    ("Skirts", "skirts"),
    ("Dresses", "dress"),
    ("Shoes", "shoes"),
    ("Hats", "hats"),
    ("Shades / Glasses", "shades"),
    ("Masks", "masks"),
    ("Bags", "bags"),
    ("Watches", "watches"),
    ("Gloves", "gloves"),
    ("Underwear", "underwear"),
];
pub const GROOMING_SLOTS: &[(&str, &str)] = &[
    ("All Grooming", ""),
    ("Hairstyles", "hair"),
    ("Hair Colors", "haircolor"),
    ("Beards", "beard"),
    ("Mustaches", "mustache"),
    ("Stubble", "stubble"),
];
pub const BODY_MORPH_REGIONS: &[&str] = &[
    "All Regions (27)",
    "Bust / Chest",
    "Glutes / Buttocks",
    "Hips & Waist",
    "Belly & Torso",
    "Back & Shoulders",
    "Neck",
    "Arms",
    "Legs",
];
pub const GYM_FITNESS_PROFILES: &[(&str, i32, i32, i32, i32)] = &[
    ("Balanced (Default)", 50, 50, 50, 50),
    ("Peak Athlete", 15, 85, 100, 100),
    ("Max Bodybuilder", 10, 100, 80, 90),
    ("Heavy Powerlifter", 75, 100, 50, 75),
    ("Couch Potato", 100, 10, 15, 20),
];

#[derive(Clone, Debug)]
pub struct TrainerUiState {
    pub cash_account: u8,
    pub wanted_level: i32,
    pub profile_target: u8,
    pub profile_tier_idx: usize,
    pub profile_raw_score: f32,
    pub rel_mode_idx: usize,
    pub rel_score: i32,
    pub player_scale_idx: usize,
    pub veh_class_idx: usize,
    pub veh_warp_in: bool,
    pub veh_keep_prev: bool,
    pub veh_disable_alarm: bool,
    pub veh_ghost_preview: bool,
    pub veh_page: usize,
    /// Vehicle Spawner paint choice codes (`0` = Factory, see `eng::SPAWN_PAINT_COLORS`).
    pub spawn_paint_primary_idx: usize,
    pub spawn_paint_secondary_idx: usize,
    /// Open "Customize This Car" right after spawning from the Vehicle Spawner.
    pub veh_open_customize: bool,
    pub veh_headlights_on: bool,
    pub veh_highbeams_on: bool,
    pub veh_power_idx: usize,
    pub paint_primary_idx: usize,
    pub paint_secondary_idx: usize,
    pub neon_color_idx: usize,
    pub wep_cat_idx: usize,
    pub wep_page: usize,
    pub wep_dmg_idx: usize,
    pub fun_gun_idx: usize,
    pub atlas_cat_idx: usize,
    pub atlas_page: usize,
    pub clock_hour: i32,
    pub freeze_clock: bool,
    pub weather_idx: usize,
    pub weather_lock: bool,
    pub sky_idx: usize,
    pub wind_idx: usize,
    pub timescale_idx: usize,
    pub gravity_idx: usize,
    pub sea_idx: usize,
    pub reveal_map: bool,
    pub rainbo_traffic: bool,
    pub ped_role_idx: usize,
    pub ped_filter_idx: usize,
    pub ped_page: usize,
    pub protag_roster_lead: usize,
    pub protag_roster_group: usize,
    pub protag_roster_page: usize,
    pub animal_filter_idx: usize,
    pub animal_mode_idx: usize,
    // Goofy & Shady Mods (v1.6.0)
    pub chaos_profile_idx: usize,
    pub chaos_news_chyron: bool,
    pub freak_body_idx: usize,
    pub walk_style_idx: usize,
    pub vocal_idx: usize,
    pub meme_plate_idx: usize,
    pub spooner_attach_idx: usize,
    pub loot_bag_idx: usize,
    pub fl_man_mode_idx: usize,
    pub veh_ice_drift: bool,
    pub rainbo_peds_on: bool,
    pub rainbo_outfits_on: bool,
    pub rainbo_sky_on: bool,
    pub rainbo_colors_on: bool,
    pub nightvision_on: bool,
    pub thermal_on: bool,
    pub wave_survival_on: bool,
    // Wardrobe & Body Modification Studio (v1.6.1 / v1.6.2 Segregated + Live Preview)
    pub wardrobe_nearest_npc: bool,
    pub wardrobe_gender_idx: usize,
    pub wardrobe_live_preview: bool,
    pub wardrobe_smart_fit: bool,
    pub wardrobe_jacket_layer: bool,
    pub tops_slot_idx: usize,
    pub tops_style_idx: usize,
    pub tops_page: usize,
    pub bottoms_slot_idx: usize,
    pub bottoms_style_idx: usize,
    pub bottoms_page: usize,
    pub headwear_slot_idx: usize,
    pub headwear_style_idx: usize,
    pub headwear_page: usize,
    pub footwear_slot_idx: usize,
    pub footwear_style_idx: usize,
    pub footwear_page: usize,
    pub clothing_slot_idx: usize,
    pub clothing_style_idx: usize,
    pub clothing_page: usize,
    pub grooming_slot_idx: usize,
    pub grooming_style_idx: usize,
    pub grooming_page: usize,
    pub grooming_all_rigs: bool,
    pub outfit_collection_idx: usize,
    pub outfit_page: usize,
    pub tattoo_area_idx: usize,
    pub tattoo_zone_idx: usize,
    pub tattoo_page: usize,
    pub quick_clear_slot_idx: usize,
    pub body_shape_idx: usize,
    pub body_fat: f32,
    pub body_muscle: f32,
    pub body_muscle_def: f32,
    pub body_height_cm: u16,
    pub body_scale: f32,
    pub body_gym_idx: usize,
    pub body_morph_region_idx: usize,
    pub last_equipped_item: u32,
    pub last_equipped_var_idx: u32,
    pub body_morph_values: std::collections::HashMap<u32, f32>,
    pub pending_delete_preset: Option<(u8, std::time::Instant)>,
    pub pending_delete_look: Option<(String, std::time::Instant)>,
    // Segregated horizontal sub-tab indices (Q/E, [/], LT/RT, or mouse click)
    pub home_tab: u8,
    pub player_tab: u8,
    pub vehicles_tab: u8,
    pub customs_tab: u8,
    pub weapons_tab: u8,
    pub teleport_tab: u8,
    pub world_tab: u8,
    pub peds_tab: u8,
    pub wardrobe_tab: u8,
    /// Which of "My Loadouts" the edit rows change (0..3).
    pub loadout_edit_idx: usize,
    /// Save Look waits for a fresh read of the worn clothes: `(inspect seq before, started at)`.
    pub pending_save_look: Option<(u64, std::time::Instant)>,
}

impl Default for TrainerUiState {
    fn default() -> Self {
        Self {
            cash_account: 0,
            wanted_level: 0,
            profile_target: 0,
            profile_tier_idx: 2, // Balanced
            profile_raw_score: 0.0,
            rel_mode_idx: 4, // Tier 4/4
            rel_score: 100,
            player_scale_idx: 2, // 1.00x
            veh_class_idx: 0,
            veh_warp_in: true,
            veh_keep_prev: true,
            veh_disable_alarm: true,
            veh_ghost_preview: false,
            veh_page: 0,
            spawn_paint_primary_idx: 0,   // Factory
            spawn_paint_secondary_idx: 0, // Factory
            veh_open_customize: true,
            veh_headlights_on: false,
            veh_highbeams_on: false,
            veh_power_idx: 0, // 1.0x
            paint_primary_idx: 0,
            paint_secondary_idx: 2,
            neon_color_idx: 1,
            wep_cat_idx: 0,
            wep_page: 0,
            wep_dmg_idx: 0,
            fun_gun_idx: 0,
            atlas_cat_idx: 0,
            atlas_page: 0,
            clock_hour: 12,
            freeze_clock: false,
            weather_idx: 0,
            weather_lock: false,
            sky_idx: 0,
            wind_idx: 0,
            timescale_idx: 0,
            gravity_idx: 0,
            sea_idx: 0,
            reveal_map: false,
            rainbo_traffic: false,
            ped_role_idx: 0, // Bodyguard
            ped_filter_idx: 0,
            ped_page: 0,
            protag_roster_lead: 0, // Lucia
            protag_roster_group: 0, // Main Cast (Tested)
            protag_roster_page: 0,
            animal_filter_idx: 0,
            animal_mode_idx: 0, // Play As (Morph)
            chaos_profile_idx: 0,
            chaos_news_chyron: true,
            freak_body_idx: 0,
            walk_style_idx: 0,
            vocal_idx: 0,
            meme_plate_idx: 0,
            spooner_attach_idx: 0,
            loot_bag_idx: 0,
            fl_man_mode_idx: 0,
            veh_ice_drift: false,
            rainbo_peds_on: false,
            rainbo_outfits_on: false,
            rainbo_sky_on: false,
            rainbo_colors_on: false,
            nightvision_on: false,
            thermal_on: false,
            wave_survival_on: false,
            wardrobe_nearest_npc: false,
            wardrobe_gender_idx: 0,
            wardrobe_live_preview: true,
            wardrobe_smart_fit: true,
            wardrobe_jacket_layer: true,
            tops_slot_idx: 0,
            tops_style_idx: 0,
            tops_page: 0,
            bottoms_slot_idx: 0,
            bottoms_style_idx: 0,
            bottoms_page: 0,
            headwear_slot_idx: 0,
            headwear_style_idx: 0,
            headwear_page: 0,
            footwear_slot_idx: 0,
            footwear_style_idx: 0,
            footwear_page: 0,
            clothing_slot_idx: 0,
            clothing_style_idx: 0,
            clothing_page: 0,
            grooming_slot_idx: 0,
            grooming_style_idx: 0,
            grooming_page: 0,
            grooming_all_rigs: true,
            outfit_collection_idx: 0,
            outfit_page: 0,
            tattoo_area_idx: 0,
            tattoo_zone_idx: 0,
            tattoo_page: 0,
            quick_clear_slot_idx: 0,
            body_shape_idx: 2, // 02: Regular (Default)
            body_fat: 0.0,
            body_muscle: 0.0,
            body_muscle_def: 0.0,
            body_height_cm: 180,
            body_scale: 1.0,
            body_gym_idx: 0,
            body_morph_region_idx: 0,
            last_equipped_item: 0,
            last_equipped_var_idx: 0,
            body_morph_values: std::collections::HashMap::new(),
            pending_delete_preset: None,
            pending_delete_look: None,
            home_tab: 0,
            player_tab: 0,
            vehicles_tab: 0,
            customs_tab: 0,
            weapons_tab: 0,
            teleport_tab: 0,
            world_tab: 0,
            peds_tab: 0,
            wardrobe_tab: 0,
            pending_save_look: None,
            loadout_edit_idx: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrainerAction {
    // Quick Actions
    TeleportWaypoint,
    HealAndRepairAll,
    ClearWantedNow,
    ResetAllVanilla,

    // Player & Powers
    ToggleGodMode,
    ReplenishHealthCores,
    ToggleNeverWanted,
    CycleWantedLevel,
    WipeCrimeHeat,
    ResetProfileProfessional,
    ToggleProfileLock,
    ToggleSuperRun,
    ToggleSuperJump,
    ToggleSuperSwim,
    ToggleNoClip,
    ToggleSuperPunch,
    ToggleTelekinesis,
    HulkGroundSlam,
    ToggleInfStamina,
    ToggleInfiniteFocus,
    ToggleNeverDrown,
    ToggleNoRagdoll,
    ToggleUnflinchable,
    ToggleSeatbelt,
    ToggleInvisible,
    ToggleIgnoredByAll,
    CyclePlayerScale,
    ToggleNoVehAutoCenter,
    ToggleNoCinematicSlowMo,
    MaxAllPlayerStats,

    // Money & Cash
    ToggleUnlockCashCaps,
    CycleCashAccount,
    AddCash(i64),
    RemoveCash(i64),
    SetCashZero,
    RefreshCashBalances,

    // Vehicle Spawner
    ToggleVehWarpIn,
    ToggleVehKeepPrev,
    ToggleVehDisableAlarm,
    ToggleVehGhostPreview,
    CycleVehClass,
    CycleVehPage,
    CycleSpawnPaintPrimary,
    CycleSpawnPaintSecondary,
    ToggleVehOpenCustomize,
    DeleteLastSpawnedVeh,
    DeleteAllSpawnedVehs,
    SpawnVehicle(u64),

    // Customize This Car (real per-car paints & parts)
    CustomizeRescan,
    CustomizePaint(u8),
    CustomizeFactoryCombo,
    CustomizePart(u32),
    CustomizeReset,
    UnlockVaultRadio,
    RefreshCatalogs,

    // Vehicle Customs
    RepairAndWashVeh,
    MaxUpgradeVeh,
    FlipVehUpright,
    WarpNearestVeh,
    WarpLastSpawnedVeh,
    DeleteCurrentVeh,
    ToggleVehGod,
    ToggleVehAutoRepair,
    ToggleVehAutoClean,
    ToggleVehHornBoost,
    CycleVehPowerMult,
    ToggleVehFly,
    ToggleNoFlightHeightLimit,
    ToggleVehDriveWater,
    ToggleVehCarJump,
    ToggleVehSuperBrake,
    ToggleVehStickyTires,
    ToggleVehRampPlow,
    ToggleVehInfFuel,
    ToggleVehRainbowPaint,
    ToggleVehRainbowNeon,
    CyclePrimaryPaint,
    CycleSecondaryPaint,
    CycleNeonColor,
    ToggleVehEngine,
    ToggleVehHeadlights,
    ToggleVehHighBeams,
    OpenAllDoors,
    CloseAllDoors,
    RandomizePlate,
    BypassImmobilizerTracker,
    RegisterCurrentVeh,
    DeliverRegisteredVeh(u64),
    WarpRegisteredVeh(u64),
    SetActiveRegisteredVeh(u64),
    UnregisterVeh(u64),
    ToggleAutoRestoreRegisteredVeh,

    // Weapons & Fun Guns
    GiveAllWeapons,
    // Weapon loadouts (ideas from VISE and Kerosene, both MIT)
    EquipReadyKit(u8),
    EquipMyLoadout(u8),
    CycleLoadoutEdit,
    CycleLoadoutPlace(u8),
    ClearMyLoadout,
    SilencersOn,
    SilencersOff,
    ToggleKeepSilencers,
    FillNitrous,
    ToggleInfiniteNitrous,
    ToggleMaxPerfGrip,
    ToggleMaxPerfNeon,
    RefillAllAmmo,
    RemoveAllWeapons,
    ToggleInfAmmo,
    ToggleNoReload,
    ToggleOneHitKill,
    CycleDamageMult,
    ToggleExplosiveAmmo,
    ToggleFireAmmo,
    ToggleExplosiveMelee,
    ToggleNoWepDegrade,
    CycleFunGun,
    SetFunGunMode(usize),
    CycleWeaponCat,
    CycleWepPage,
    GiveWeapon(u32, u32, u32),

    // Teleport & FreeCam
    ToggleAutoTpWaypoint,
    ToggleRevealFullMap,
    SkyfallDrop,
    SaveCurrentSpot,
    TeleportBookmark(usize),
    CycleAtlasRegion,
    CycleAtlasPage,
    TeleportLocation(usize),

    // World, Time & Weather
    CycleClockHour,
    ToggleFreezeClock,
    SetQuickTime(i32, i32),
    CycleWeatherOnce,
    CycleWeatherOverride,
    ToggleWeatherLock,
    CycleSkyPreset,
    CycleWindSpeed,
    CycleTimeScale,
    CycleGravity,
    CycleSeaFlood,
    ToggleDisableTraffic,
    ToggleDisableNpcs,
    ToggleFreezeWorld,
    TogglePedRiot,
    ToggleZombieMode,
    ToggleRainboTraffic,
    ClearAreaAll,

    // Bodyguards & NPCs
    CloneAsBodyguard,
    CommandDefendersFollow,
    CommandDefendersAttack,
    ClearBodyguards,
    ForcePushShockwave,
    ExplodeNearbyVehs,
    LaunchNearbyPeds,
    ToggleMeteorShower,
    SpawnZombieHorde,
    ClearZombieHorde,
    CyclePedRole,
    CyclePedFilter,
    CyclePedPage,
    SpawnPed(u64),

    // Built-In Protagonist Swap (Alpha 2.0: 312+ story characters, Vicki Base Skin & glitch shield)
    ToggleProtagSwapMod,
    CycleProtagChar(usize),
    CycleProtagLook(usize),
    ToggleProtagWardrobe(usize),
    ToggleProtagSwapPlaces,
    ToggleProtagPersistSwap,
    ToggleKeepCutsceneMasks,
    ToggleIronManMode,
    ApplyIronManSuit(u8),
    ToggleIronManFlight,
    IronManRepulsorBlast,
    ResetProtagSwapDefaults,
    RepairProtagonistFaceAndBody,
    OpenProtagRoster(usize),
    CycleProtagRosterLead,
    CycleProtagRosterGroup,
    CycleProtagRosterPage,
    SelectProtagRosterChar(usize, usize),

    // Play As Animals & Pet Companions (261 GTA VI Wildlife / Predators / Dogs / Birds / Sharks)
    RestoreHumanSkin,
    CycleAnimalActionMode,
    CycleAnimalFilter,
    ToggleAnimalControlAssist,
    ToggleAnimalJump,
    ToggleAnimalBiteHotkey,
    ToggleRideNearestAnimal,
    RandomizeAnimalVariation,
    SelectAnimal(u64, bool),

    // Engine & Status
    ReloadTrainerFiles,
    FixWorldPrompts,

    // Goofy & Shady Mods (v1.6.0)
    RollChaosEffectNow,
    SoberUpAllGoofy,
    ToggleAutoSoberGuard,
    CycleChaosProfile,
    ToggleChaosNewsChyron,
    TriggerChaosMetaCombo,
    TriggerChaosMetaRefill,
    TriggerChaosMetaClear,

    // Florida Man & Body Freak-Show
    CycleFlManMode,
    TriggerFlManPed(u64, bool),
    StealNearestNpcSkin,
    StealNearestNpcOutfit,
    RandomizeMySkinOutfit,
    RestrainNearestNpc,
    UnrestrainNearestNpc,
    ToggleCarryNearestNpc,
    StreakerStripSelf,
    StripNearbyNpcs,
    ToggleNudistCity,
    ToggleBurkaMode,
    CycleBurkaStyle,
    CycleBurkaScope,
    ApplyBurkaNearbyNow,
    ApplyBurkaPlayerNow,
    RestoreDefaultOutfit,
    CycleFreakBodyPreset,
    CycleWalkStyle,
    CycleVocalize,
    ToggleStreetVocalChaos,

    // Cursed Rides & Car Mayhem
    SpawnCursedPreset(u8),
    ToggleVehWeapons,
    ToggleVehTowMagnet,
    ToggleVehSlamStance,
    ToggleGhostRider,
    ToggleVehInvisible,
    ToggleVehIceDrift,
    CycleMemePlate,
    CycleSpoonerQuickAttach,
    SpawnRandomPropCrosshair,
    SpoonerDetachAllNow,

    // Shady Black Market & Trips
    ToggleTripAcid,
    ToggleTripLean,
    ToggleTripBathSalts,
    ToggleDrunkMode,
    ToggleSuperHotTime,
    ToggleNightvisionFx,
    ToggleThermalFx,
    GiveStreetStashPack,
    GiveHeistKitPack,
    GiveBoozeMunchiesPack,
    CycleLootBag,

    // Dance Flashmobs & Joke Arsenal
    TriggerFlashmob(u32, u32),
    MassSurrenderFlashmob,
    StopAllFlashmobAnims,
    EquipJokeWeaponPack,
    GiveManureSpray,
    ArmNearbyNpcsJoke,
    DisarmNearbyNpcsNow,
    ToggleBreatheFire,
    ToggleFlamingHands,
    ToggleForcefieldBubble,
    ToggleBlackHoleVortex,
    TriggerOrbitalStrike,
    ToggleTranqRounds,
    LaunchFireworkShowNow,

    // Rainbomizer & Street Disasters
    ToggleRainboPeds,
    ToggleRainboOutfits,
    ToggleRainboSky,
    ToggleRainboTrafficColors,
    RainboSwapStreetNow,
    SkyDropWhalesNow,
    SkyDropWheelchairsNow,
    GatorSwampInvasionNow,
    StripClubStreetPartyNow,
    SpawnGangWarNow,
    SpawnEscortConvoyNow,
    ToggleWaveSurvival,
    ToggleAntiGravTraffic,
    ToggleMayhemTraffic,
    ToggleJumpAround,
    ToggleSixStarLock,

    // Wardrobe & Body Modification Studio (v1.6.1 / v1.6.2 Segregated + Live Preview)
    ToggleWardrobeTargetNpc,
    CycleWardrobeGender,
    ToggleWardrobeLivePreview,
    ToggleWardrobeSmartFit,
    ToggleWardrobeJacketLayer,
    RebindWardrobeFitNow,
    RevertWardrobePreviewNow,
    CycleQuickClearSlot,
    ClearSlotGroupNow(u8),
    ToggleMetaPedStackMode,
    RandomizeWardrobeNow,
    CycleOutfitVariationsNow,
    InspectEquippedPartsNow,
    CycleDeptSlot(u8),
    CycleDeptStyle(u8),
    CycleDeptPage(u8),
    CycleClothingSlot,
    CycleClothingPage,
    EquipWardrobePart(u32, bool),
    CycleLastEquippedVariant,
    CycleGroomingSlot,
    CycleGroomingPage,
    ToggleGroomingAllRigs,
    CycleOutfitCollection,
    CycleOutfitPage,
    ApplyNamedOutfit(u32),
    SaveCurrentLookNow,
    SavedLookAction(usize),
    CycleBodyShapePreset,
    AdjustBodyFat,
    AdjustBodyMuscle,
    AdjustBodyMuscleDef,
    AdjustBodyHeightCm,
    AdjustBodyScale,
    ToggleLockPhysique,
    CycleGymFitnessProfile,
    CycleBodyMorphRegion,
    AdjustBodyMorph(u32),
    ResetAllBodyModsNow,
    CycleTattooArea,
    CycleTattooZone,
    CycleTattooPage,
    RemoveActiveTattooZone,
    RemoveAllTattoosNow,
    EquippedPartAction(u32, u32),
    ApplyCustomCharOutfit(usize, usize),
    ReloadCustomCharPacks,
    RestoreOriginalFromCustomChar,
    CycleTrainerAutoloadSlot,
    QuickSaveAutoloadSlot1,
    LoadTrainerPresetSlot(u8),
    SaveTrainerPresetSlot(u8),
    ApplyImmortalFreeroamPreset,

    // Criminal Profile (Temperament) & Relationship (W6D) + Grooming Lock + Map Fog Reset
    CycleProfileTarget,
    CycleProfileTier,
    AdjustProfileScore,
    CycleRelationshipTier,
    AdjustRelationshipScore,
    ToggleLockRelationship,
    RefreshProfileStatus,
    ToggleLockGrooming,
    SnapshotLockedGroomingNow,
    ResetMapFogOfWarNow,
}

/// Parts most people change, shown on the main Customize page. Everything else the car has goes
/// on the "More Parts" page so the main list stays short.
const CUSTOMIZE_COMMON_PART_SLOTS: &[&str] = &[
    "Spoiler",
    "Front Bumper",
    "Rear Bumper",
    "Skirts",
    "Hood / Bonnet",
    "Grill",
    "Exhaust",
    "Roof",
    "Roof Accessories",
    "Front Bullbar",
    "Rims",
    "Wheels",
    "Livery",
    "Windows / Tint",
    "Headlights / Front Lights",
    "Horn",
    "Engine",
    "Brakes",
    "Transmission",
    "Turbo / Forced Induction",
    "Suspension",
];

/// `(common, more)` parts of the customize car (security slots hidden).
fn customize_split_parts(veh: u64) -> (Vec<hook::LscCategorySnapshot>, Vec<hook::LscCategorySnapshot>) {
    let (lsc_veh, cats) = hook::lsc_categories_snapshot();
    if veh == 0 || lsc_veh != veh {
        return (Vec::new(), Vec::new());
    }
    let (mut common, more): (Vec<_>, Vec<_>) = cats
        .into_iter()
        .filter(|c| !hook::CUSTOMIZE_SECURITY_SLOTS.contains(&c.label.as_str()))
        .partition(|c| {
            CUSTOMIZE_COMMON_PART_SLOTS
                .iter()
                .any(|k| c.label.eq_ignore_ascii_case(k))
        });
    common.sort_by_key(|c| {
        CUSTOMIZE_COMMON_PART_SLOTS
            .iter()
            .position(|k| c.label.eq_ignore_ascii_case(k))
            .unwrap_or(usize::MAX)
    });
    (common, more)
}

fn customize_part_rows(parts: &[hook::LscCategorySnapshot]) -> Vec<MenuItem> {
    parts
        .iter()
        .map(|c| {
            let opts = customize_part_options(c);
            let cur = opts.iter().position(|&h| h == c.current_item);
            let val = match cur {
                Some(i) => customize_part_name(c, opts[i], i, opts.len()),
                None => "Stock".to_owned(),
            };
            MenuItem::value(
                &c.label,
                val,
                act(TrainerAction::CustomizePart(c.cat_hash)),
                ApplyMode::LiveInstant,
                "Left/Right to swap this part live",
                format!("{} choices for this car.", opts.len()),
            )
        })
        .collect()
}

/// Menu label for a Vehicle Spawner paint choice code (`secondary` changes what code `1` means).
fn spawn_paint_label(code: usize, secondary: bool) -> &'static str {
    match code {
        0 => "Factory (game picks)",
        1 if secondary => "Same as Main Color",
        1 => "Random",
        c => eng::SPAWN_PAINT_COLORS[(c - 2).min(eng::SPAWN_PAINT_COLORS.len() - 1)].0,
    }
}

/// Choices for one part slot: "None" first if the slot started empty, then every real item.
fn customize_part_options(c: &hook::LscCategorySnapshot) -> Vec<u32> {
    let mut opts = Vec::with_capacity(c.items.len() + 1);
    if c.original_item == 0 {
        opts.push(0);
    }
    opts.extend(c.items.iter().copied().filter(|&h| h != 0));
    opts
}

fn customize_part_name(c: &hook::LscCategorySnapshot, item: u32, idx: usize, len: usize) -> String {
    if item == 0 {
        return "None".to_owned();
    }
    let named = c
        .items
        .iter()
        .position(|&h| h == item)
        .and_then(|i| c.item_names.get(i))
        .filter(|n| !n.is_empty());
    match named {
        Some(n) => n.clone(),
        None if item == c.original_item => format!("Stock ({} of {len})", idx + 1),
        None => format!("Option {} of {len}", idx + 1),
    }
}

fn act(a: TrainerAction) -> ItemAction {
    ItemAction::Trainer(a)
}

#[derive(Clone, Debug)]
struct AnimalEntry {
    hash64: u64,
    label: String,
    model: String,
    group_idx: usize, // 1=Predators/Reptiles, 2=Dogs/Cats, 3=Wildlife/Farm, 4=Birds, 5=Aquatic
    aquatic: bool,
}

fn classify_animal(label: &str, model: &str) -> (usize, bool) {
    let s = format!("{} {}", label.to_ascii_lowercase(), model.to_ascii_lowercase());
    // 5 = Sharks & Aquatic (sets `aquatic = true` for swimming morphs!)
    const AQUATIC_KW: &[&str] = &[
        "shark", "whale", "dolphin", "manatee", "stingray", " ray", "fish", "bass", "tuna",
        "grouper", "snapper", "barracuda", "eel", "jellyfish", "crab", "mermaid", "carp",
        "drum", "cobia", "snook", "tarpon", "permit", "porgy", "pickerel", "chubsucker",
        "bluegill", "mackerel", "herring", "grunt", " jack", "seagreen turtle", " gar",
    ];
    if AQUATIC_KW.iter().any(|k| s.contains(k)) {
        return (5, true);
    }
    // 1 = Predators & Reptiles
    const PRED_KW: &[&str] = &[
        "panther", "tiger", "bear", "bobcat", "alligator", "crocodile", "caiman", "coyote",
        "snake", "python", "iguana", "monitor", "tortoise", "turtle", "frog", "toad",
    ];
    if PRED_KW.iter().any(|k| s.contains(k)) {
        return (1, false);
    }
    // 2 = Dogs & Cats
    const PET_KW: &[&str] = &[
        "dog", "terrier", "shepherd", "doberman", "rottweiler", "malinois", "retriever",
        "collie", "bulldog", "chihuahua", "boxer", "poodle", "foxhound", "cat",
    ];
    if PET_KW.iter().any(|k| s.contains(k)) {
        return (2, false);
    }
    // 4 = Birds & Flying
    const BIRD_KW: &[&str] = &[
        "eagle", "hawk", "falcon", "owl", "parrot", "macaw", "cockatoo", "parakeet",
        "flamingo", "heron", "egret", "pelican", "crow", "vulture", "duck", "goose", "swan",
        "chicken", "turkey", "pigeon", "gull", "crane", "ibis", "stork", "cardinal", "robin",
        "jay", "finch", "sparrow", "oriole", "woodpecker", "chickadee", "mockingbird",
        "caracara", "anhinga", "cormorant", "tern", "frigatebird", "gannet", "loon",
        "killdeer", "sanderling", "sandpiper", "spoonbill", "gallinule", "peafowl", "dodo",
        "bat", "fly",
    ];
    if BIRD_KW.iter().any(|k| s.contains(k)) {
        return (4, false);
    }
    // 3 = Wildlife & Farm
    (3, false)
}

fn collect_animal_catalog() -> Vec<AnimalEntry> {
    let mut map = std::collections::HashMap::<u64, AnimalEntry>::new();

    // 1. All named animals from external `names.json` (261 GTA VI animals ready immediately!)
    for (hash64, info) in eng::names::peds() {
        if hash64 == 0 || info.category != PedCatalogCategory::Animal {
            continue;
        }
        let label = if !info.name.is_empty() {
            info.name
        } else {
            info.model.clone()
        };
        let (group_idx, aquatic) = classify_animal(&label, &info.model);
        map.insert(
            hash64,
            AnimalEntry {
                hash64,
                label,
                model: info.model,
                group_idx,
                aquatic,
            },
        );
    }

    // 2. Merge any additional live-scanned pool animals discovered in-world
    for p in eng::peds() {
        if p.hash64 == 0 || p.category != PedCatalogCategory::Animal {
            continue;
        }
        map.entry(p.hash64).or_insert_with(|| {
            let label = if !p.display_name.is_empty() {
                p.display_name
            } else if !p.name.is_empty() {
                p.name
            } else {
                p.model_name.clone()
            };
            let (group_idx, aquatic) = classify_animal(&label, &p.model_name);
            AnimalEntry {
                hash64: p.hash64,
                label,
                model: p.model_name,
                group_idx,
                aquatic,
            }
        });
    }

    let mut out: Vec<AnimalEntry> = map.into_values().collect();
    out.sort_by(|a, b| {
        a.label
            .to_ascii_lowercase()
            .cmp(&b.label.to_ascii_lowercase())
    });
    out
}

#[derive(Clone, Debug)]
struct ArmoryWeaponEntry {
    hash32: u32,
    award_hash32: u32,
    ammo_award_hash32: u32,
    label: String,
    model_name: String,
    category: &'static str,
}

fn infer_offline_weapon_category(name: &str) -> &'static str {
    let lo = name.to_ascii_lowercase();
    const MELEE_KW: &[&str] = &[
        "knife", "machete", "bat", "axe", "hatchet", "crowbar", "hammer", "wrench", "golf",
        "pool cue", "baton", "nightstick", "knuckle", "dagger", "sword", "katana", "switchblade",
        "flashlight", "shovel", "sledge", "chain", "unarmed", "fist", "taser baton", "cattle",
        "cleaver", "sickle", "pipe", "bottle", "brass",
    ];
    const THROWN_KW: &[&str] = &[
        "grenade", "molotov", "mine", "bomb", "sticky", "c4", "flare", "smoke", "tear gas",
        "bz gas", "snowball", "brick", "jerry", "gas can", "firework", "rpg", "launcher",
        "minigun", "railgun", "flamethrower", "homing", "cannon", "crossbow", "bow",
    ];
    if THROWN_KW.iter().any(|k| lo.contains(k)) && !lo.contains("flare gun") {
        return "Heavy & Throwables";
    }
    if MELEE_KW.iter().any(|k| lo.contains(k))
        && !lo.contains("pistol")
        && !lo.contains("rifle")
        && !lo.contains("shotgun")
        && !lo.contains("smg")
        && !lo.contains("launcher")
        && !lo.contains("pipe bomb")
    {
        return "Melee";
    }
    eng::trainer::classify_weapon_category(name, true)
}

fn collect_weapon_armory_entries() -> Vec<ArmoryWeaponEntry> {
    let mut map = std::collections::HashMap::<u32, ArmoryWeaponEntry>::new();

    // 1. Live engine-discovered GTA VI weapons (exact award/ammo hashes + verified engine class).
    for w in eng::weapons() {
        if w.hash32 == 0 {
            continue;
        }
        let label = if !w.name.is_empty() {
            w.name
        } else {
            w.model_name.clone()
        };
        let cat: &'static str = match w.category.as_str() {
            "Pistols & Sidearms" => "Pistols & Sidearms",
            "SMGs" => "SMGs",
            "Rifles & Snipers" => "Rifles & Snipers",
            "Shotguns" => "Shotguns",
            "Heavy & Throwables" => "Heavy & Throwables",
            "Melee" => "Melee",
            _ => infer_offline_weapon_category(&label),
        };
        map.insert(
            w.hash32,
            ArmoryWeaponEntry {
                hash32: w.hash32,
                award_hash32: w.award_hash32,
                ammo_award_hash32: w.ammo_award_hash32,
                label,
                model_name: w.model_name,
                category: cat,
            },
        );
    }

    // 2. Merge additional named weapons from ttdb_ui.ttpf armory index + names.json so weapon
    //    selection + category filtering works immediately even before live pool scan completes!
    for h32 in crate::veh_preview::mapped_weapon_hashes() {
        if h32 == 0 || map.contains_key(&h32) {
            continue;
        }
        if let Some(name) = eng::names::lookup_weapon(h32)
            && !name.is_empty()
        {
            let category = infer_offline_weapon_category(&name);
            map.insert(
                h32,
                ArmoryWeaponEntry {
                    hash32: h32,
                    award_hash32: 0,
                    ammo_award_hash32: 0,
                    label: name,
                    model_name: String::new(),
                    category,
                },
            );
        }
    }

    let mut out: Vec<ArmoryWeaponEntry> = map.into_values().collect();
    out.sort_by(|a, b| {
        a.label
            .to_ascii_lowercase()
            .cmp(&b.label.to_ascii_lowercase())
    });
    out
}

fn weapon_display_name(armory: &[ArmoryWeaponEntry], hash32: u32) -> String {
    if hash32 == 0 {
        return "Empty".into();
    }
    armory
        .iter()
        .find(|w| w.hash32 == hash32)
        .map(|w| w.label.clone())
        .or_else(|| eng::names::lookup_weapon(hash32))
        .filter(|n| !n.trim().is_empty())
        .unwrap_or_else(|| format!("Weapon 0x{hash32:08X}"))
}

/// "Empty" first, then every weapon that fits this place, A to Z.
fn loadout_place_choices(place: usize) -> Vec<(u32, String)> {
    let kind = eng::my_lists::PLACE_KINDS[place.min(eng::my_lists::LOADOUT_PLACES - 1)];
    let mut out = vec![(0u32, "Empty".to_owned())];
    for w in collect_weapon_armory_entries() {
        if eng::my_lists::place_accepts(kind, w.category, &w.label) {
            out.push((w.hash32, w.label));
        }
    }
    out
}

/// Swaps what you carry for these weapons (removes everything first, then gives them + full ammo).
fn equip_loadout(name: &str, hashes: &[u32], silenced: bool) -> (String, bool) {
    let armory = collect_weapon_armory_entries();
    let mut triples: Vec<(u32, u32, u32)> = Vec::new();
    let mut missing = 0usize;
    for &h in hashes {
        if h == 0 {
            continue;
        }
        if let Some(w) = armory.iter().find(|w| w.hash32 == h) {
            triples.push((w.hash32, w.award_hash32, w.ammo_award_hash32));
        } else if eng::names::lookup_weapon(h).is_some() {
            triples.push((h, 0, 0));
        } else {
            missing += 1;
        }
    }
    if triples.is_empty() {
        return (
            "None of these weapons are loaded yet. Try again in a few seconds.".into(),
            false,
        );
    }
    if !hook::enqueue_weapon_loadout(&triples, silenced) {
        return (
            "Trainer standby — load into GTA VI world to execute live".into(),
            false,
        );
    }
    if missing > 0 {
        (
            format!(
                "Equipping {name}: {} weapons ({missing} not in this game version)",
                triples.len()
            ),
            true,
        )
    } else {
        (
            format!("Equipping {name}: {} weapons + full ammo", triples.len()),
            true,
        )
    }
}

/// Finishes a Save Look started by `SaveCurrentLookNow` once the game thread has read the worn
/// clothes (or after 3 s). Returns the toast to show, or `None` while still waiting.
pub fn finish_pending_save_look(tr: &mut TrainerUiState) -> Option<(String, bool)> {
    let (seq, started) = tr.pending_save_look?;
    let fresh = hook::inspected_metaped_parts_seq() != seq;
    if !fresh && started.elapsed() < std::time::Duration::from_secs(3) {
        return None;
    }
    tr.pending_save_look = None;
    if !fresh {
        return Some(("Couldn't read your outfit, nothing saved. Try Save Look again.".into(), false));
    }
    if hook::inspected_metaped_parts().1.iter().all(|p| p.item_hash == 0) {
        return Some(("No clothes found on your character, nothing saved.".into(), false));
    }
    match eng::save_current_look(None, tr.body_fat, tr.body_muscle, tr.body_height_cm, tr.body_scale) {
        Ok(name) => Some((format!("Saved Outfit & Body preset -> {name}.json"), true)),
        Err(e) => Some((e, false)),
    }
}

fn count_bits(mask: u64, bits: &[u64]) -> usize {
    bits.iter().filter(|&&b| (mask & b) != 0).count()
}

fn player_active_count() -> usize {
    let m1 = hook::active_loop_mask();
    let m2 = hook::active_loop_mask_ex();
    count_bits(
        m1,
        &[
            hook::LOOP_PLAYER_GOD,
            hook::LOOP_NEVER_WANTED,
            hook::LOOP_SUPER_RUN,
            hook::LOOP_SUPER_JUMP,
            hook::LOOP_SUPER_SWIM,
            hook::LOOP_FREECAM_NOCLIP,
            hook::LOOP_INF_STAMINA,
            hook::LOOP_NEVER_DROWN,
            hook::LOOP_NO_RAGDOLL,
            hook::LOOP_SEATBELT,
            hook::LOOP_INVISIBLE,
            hook::LOOP_IGNORED_BY_ALL,
        ],
    ) + count_bits(
        m2,
        &[
            hook::LOOP_EX_SUPER_PUNCH,
            hook::LOOP_EX_TELEKINESIS,
            hook::LOOP_EX_NO_HIT_REACTIONS,
            hook::LOOP_EX_EAGLE_EYE,
            hook::LOOP_EX_IRON_MAN,
            hook::LOOP_EX_PLAYER_SCALE,
            hook::LOOP_EX_DISABLE_VEH_CAM_AUTOCENTER,
            hook::LOOP_EX_NO_CINEMATIC_SLOWMO,
        ],
    )
}

fn vehicle_active_count() -> usize {
    let m1 = hook::active_loop_mask();
    let m2 = hook::active_loop_mask_ex();
    count_bits(
        m1,
        &[
            hook::LOOP_VEH_GOD,
            hook::LOOP_VEH_AUTO_REPAIR,
            hook::LOOP_AUTO_CLEAN,
            hook::LOOP_VEH_HORN_BOOST,
            hook::LOOP_VEH_POWER,
            hook::LOOP_VEH_FLY,
            hook::LOOP_VEH_DRIVE_ON_WATER,
            hook::LOOP_VEH_CAR_JUMP,
            hook::LOOP_VEH_SUPER_BRAKE,
            hook::LOOP_VEH_STICKY_TIRES,
            hook::LOOP_VEH_RAMP_PLOW,
            hook::LOOP_VEH_INF_FUEL,
            hook::LOOP_VEH_RAINBOW,
            hook::LOOP_VEH_RAINBOW_NEON,
        ],
    ) + count_bits(m2, &[hook::LOOP_EX_NO_FLIGHT_HEIGHT_LIMIT])
}

fn weapon_active_count() -> usize {
    let m1 = hook::active_loop_mask();
    count_bits(
        m1,
        &[
            hook::LOOP_INF_AMMO,
            hook::LOOP_NO_RELOAD,
            hook::LOOP_ONE_HIT_KILL,
            hook::LOOP_DAMAGE_MULT,
            hook::LOOP_EXPLOSIVE_AMMO,
            hook::LOOP_FIRE_AMMO,
            hook::LOOP_EXPLOSIVE_MELEE,
            hook::LOOP_NO_WEP_DEGRADATION,
            hook::LOOP_FUN_GUN,
        ],
    )
}

fn atlas_categories(locs: &[eng::LocationEntry]) -> Vec<String> {
    let mut cats = vec!["All Regions".to_owned()];
    for l in locs {
        if !l.category.is_empty() && !cats.iter().any(|c| c.eq_ignore_ascii_case(&l.category)) {
            cats.push(l.category.clone());
        }
    }
    cats
}

pub fn trainer_quick_waypoint() -> (String, bool) {
    let st = eng::status();
    if !st.attached {
        return (
            "Trainer standby — load into GTA VI world first".to_owned(),
            false,
        );
    }
    if eng::enqueue(MainThreadCmd::TeleportToWaypointSafe) {
        crate::neural_engine::trigger_scene_reset();
        ("Teleported to Map Waypoint [F6]".to_owned(), true)
    } else {
        ("Failed to queue Waypoint Teleport".to_owned(), false)
    }
}

/// Global hotkey action: delivers the user's active registered personal vehicle ahead of them.
pub fn trainer_quick_deliver_registered_veh() -> (String, bool) {
    let st = eng::status();
    if !st.attached {
        return (
            "Trainer standby — load into GTA VI world first".to_owned(),
            false,
        );
    }
    let reg = eng::registered_vehicles_snapshot();
    if reg.active_id == 0 {
        return (
            "No active registered ride yet — register one in Vehicle Customs first!".to_owned(),
            false,
        );
    }
    if eng::enqueue(MainThreadCmd::DeliverRegisteredVehicle {
        id: 0,
        warp_inside: false,
    }) {
        crate::neural_engine::trigger_scene_reset();
        (
            format!("Delivering active registered ride: [{}] {}...", reg.active_tag, reg.active_label),
            true,
        )
    } else {
        ("Failed to queue registered ride delivery".to_owned(), false)
    }
}

/// Global hotkey `Ctrl + F4`: immediately rolls 1 random Chaos Roulette effect!
pub fn trainer_quick_chaos_roll() -> (String, bool) {
    if !eng::status().attached {
        return (
            "Trainer standby — load into GTA VI world first".to_owned(),
            false,
        );
    }
    eng::record_last_goofy_action("Instant Chaos Roll", MainThreadCmd::RollChaosEffectNow);
    if eng::enqueue(MainThreadCmd::RollChaosEffectNow) {
        ("M0 CHAOS ROLL! Triggered random chaos effect [Ctrl+F4]".to_owned(), true)
    } else {
        ("Failed to queue Chaos Roll".to_owned(), false)
    }
}

/// Global hotkey `Ctrl + F5`: 1-click panic clean-up of all Goofy/Trip/Chaos effects!
pub fn trainer_quick_sober_up() -> (String, bool) {
    if !eng::status().attached {
        return (
            "Trainer standby — load into GTA VI world first".to_owned(),
            false,
        );
    }
    if eng::enqueue(MainThreadCmd::SoberUpAndResetGoofy) {
        ("Sobered up & reset all Goofy/Chaos mods [Ctrl+F5]".to_owned(), true)
    } else {
        ("Failed to queue Sober-Up reset".to_owned(), false)
    }
}

/// Global hotkey `Ctrl + F6`: repeats the most recently triggered Goofy action!
pub fn trainer_quick_repeat_last_goofy() -> (String, bool) {
    if !eng::status().attached {
        return (
            "Trainer standby — load into GTA VI world first".to_owned(),
            false,
        );
    }
    let Some(last) = eng::last_goofy_action() else {
        return (
            "No Goofy action recorded yet — trigger one in Goofy & Shady Mods first!".to_owned(),
            false,
        );
    };
    if eng::enqueue(last.cmd) {
        (format!("Repeated: {} [Ctrl+F6]", last.label), true)
    } else {
        (format!("Failed to repeat {}", last.label), false)
    }
}

fn goofy_active_badge() -> (String, bool) {
    let snap = eng::chaos_hud_snapshot();
    if snap.enabled {
        return (format!("CHAOS {}", snap.slots.len().max(1)), true);
    }
    let trip_on = eng::is_loop_ex(hook::LOOP_EX_TRIP_ACID)
        || eng::is_loop_ex(hook::LOOP_EX_TRIP_LEAN)
        || eng::is_loop_ex(hook::LOOP_EX_TRIP_BATH_SALTS)
        || eng::is_loop_ex(hook::LOOP_EX_SUPER_HOT);
    if trip_on {
        return ("TRIP ON".into(), true);
    }
    ("CHAOS".into(), true)
}

fn wardrobe_summary_badge() -> (String, bool) {
    let w6 = hook::wave6_status();
    if w6.active_body_morph_overrides > 0 {
        return (format!("{} MORPH", w6.active_body_morph_overrides), true);
    }
    let (_, items) = eng::names::extended_stats();
    if items > 0 {
        return (format!("{:.1}K", items as f32 / 1000.0), true);
    }
    ("STUDIO".into(), true)
}

/// Visual emblem category for the Vice Glass right-hand Wardrobe Studio Preview Card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WardrobeEmblem {
    Top,
    Jacket,
    Dress,
    Bottom,
    Footwear,
    Hat,
    Shades,
    Mask,
    Bag,
    Watch,
    Gloves,
    Underwear,
    Hair,
    Beard,
    Outfit,
    Tattoo,
}

/// Complete visual & metadata preview descriptor rendered in the right-hand Inspector Card
/// for EVERY wardrobe wearable, outfit, grooming style, tattoo, and equipped part!
#[derive(Clone, Debug)]
pub struct WardrobeCardInfo {
    pub emblem: WardrobeEmblem,
    pub dept_label: String,
    pub style_label: String,
    pub rig_badge: String,
    pub rig_fit_ok: bool,
    pub swatch_primary: [u8; 3],
    pub swatch_secondary: [u8; 3],
    pub pattern_tag: &'static str,
    /// `0 = OFF`, `1 = HOVER READY`, `2 = LIVE ON PED`.
    pub live_preview_state: u8,
    pub controls_hint: &'static str,
}

pub fn active_target_metaped_type(tr: &TrainerUiState) -> u8 {
    if tr.wardrobe_nearest_npc {
        let npc_mp = hook::nearest_npc_metaped_type();
        if npc_mp != 0xFF {
            return npc_mp;
        }
    }
    hook::active_player_metaped_type()
}

pub fn effective_wardrobe_gender_code_for_state(tr: &TrainerUiState) -> &'static str {
    let raw = WARDROBE_GENDERS
        .get(tr.wardrobe_gender_idx)
        .map(|g| g.1)
        .unwrap_or("auto");
    if raw != "auto" {
        return raw;
    }
    match active_target_metaped_type(tr) {
        1 => "f+u",
        0 | 2 => "m+u",
        _ => "all",
    }
}

fn active_metaped_gender_label(tr: &TrainerUiState) -> String {
    let mp = active_target_metaped_type(tr);
    let rig = match mp {
        1 => "Female Rig",
        0 | 2 => "Male Rig",
        _ => return "Detecting Rig...".to_owned(),
    };
    if !tr.wardrobe_nearest_npc {
        let base_mp = hook::active_player_base_metaped_type();
        if let Some(swap_name) = eng::protag_swap::active_swap_character_name(base_mp) {
            return format!("{swap_name} ({rig})");
        }
    }
    match mp {
        1 => "Female (Lucia)".to_owned(),
        0 | 2 => "Male (Jason)".to_owned(),
        _ => "Detecting Rig...".to_owned(),
    }
}

/// Returns `true` only for explicit cross-rig wardrobe filter modes (`"all"`, `"m"`, `"f"`).
#[inline]
fn wardrobe_gender_allows_cross(raw: &str) -> bool {
    matches!(raw, "all" | "m" | "f")
}

/// Truncates `s` to at most `max_chars` Unicode scalar values without slicing inside a UTF-8 char.
fn truncate_chars(s: &str, max_chars: usize) -> &str {
    match s.char_indices().nth(max_chars) {
        Some((idx, _)) => &s[..idx],
        None => s,
    }
}

/// Strips leading color/pattern prefixes and trailing `#NN` numbering to extract the clean
/// garment sub-style (e.g. `"Black Pullover Hoodie #04"` -> `"Pullover Hoodie"`).
pub fn extract_wardrobe_style(name: &str) -> String {
    let base = name.split('#').next().unwrap_or(name).trim();
    const COLOR_PREFIXES: &[&str] = &[
        "black", "white", "blue", "red", "green", "yellow", "orange", "pink", "purple", "brown",
        "grey", "gray", "beige", "tan", "gold", "silver", "navy", "cream", "teal", "cyan",
        "maroon", "olive", "khaki", "camo", "plaid", "striped", "floral", "dark", "light",
        "bright", "neon", "burgundy", "turquoise", "magenta", "coral", "mint", "lavender",
        "charcoal", "crimson", "emerald", "violet", "indigo", "cobalt", "ivory", "copper",
        "bronze", "platinum", "ash", "auburn", "chestnut", "ginger", "jet",
    ];
    let mut toks: Vec<&str> = base.split_whitespace().collect();
    while toks.len() > 1 {
        let low = toks[0].to_ascii_lowercase();
        if COLOR_PREFIXES.contains(&low.as_str()) {
            toks.remove(0);
        } else {
            break;
        }
    }
    if toks.is_empty() {
        base.to_owned()
    } else {
        toks.join(" ")
    }
}

/// Maps item names & categories into rich studio color swatches + material/pattern tags for the
/// right-hand Vice Glass Wardrobe Preview Card.
fn parse_wardrobe_swatch(name: &str, hash: u32, is_tattoo: bool, is_outfit: bool) -> ([u8; 3], [u8; 3], &'static str) {
    let lo = name.to_ascii_lowercase();
    let pattern = if is_tattoo {
        "INK"
    } else if is_outfit {
        "OUTFIT"
    } else if lo.contains("camo") {
        "CAMO"
    } else if lo.contains("plaid") {
        "PLAID"
    } else if lo.contains("striped") {
        "STRIPED"
    } else if lo.contains("floral") {
        "FLORAL"
    } else if lo.contains("denim") {
        "DENIM"
    } else if lo.contains("leather") || lo.contains("biker") {
        "LEATHER"
    } else if lo.contains("satin") || lo.contains("silk") {
        "SATIN"
    } else if lo.contains("lace") {
        "LACE"
    } else if lo.contains("neon") {
        "NEON"
    } else if lo.contains("graphic") || lo.contains("branded") {
        "GRAPHIC"
    } else if lo.contains("patterned") {
        "PATTERN"
    } else {
        "SOLID"
    };

    if is_tattoo {
        return ([28, 32, 42], [116, 224, 255], pattern);
    }
    let primary: Option<[u8; 3]> = if lo.contains("black") || lo.contains("charcoal") || lo.contains("jet") {
        Some([30, 34, 42])
    } else if lo.contains("white") || lo.contains("ivory") || lo.contains("bleached") {
        Some([232, 238, 246])
    } else if lo.contains("red") || lo.contains("crimson") || lo.contains("redhead") || lo.contains("ginger") {
        Some([208, 46, 56])
    } else if lo.contains("burgundy") || lo.contains("maroon") {
        Some([134, 28, 46])
    } else if lo.contains("navy") {
        Some([30, 52, 98])
    } else if lo.contains("blue") || lo.contains("denim") || lo.contains("cobalt") {
        Some([54, 118, 212])
    } else if lo.contains("teal") || lo.contains("cyan") || lo.contains("turquoise") {
        Some([34, 178, 186])
    } else if lo.contains("olive") || lo.contains("camo") {
        Some([94, 112, 68])
    } else if lo.contains("green") || lo.contains("emerald") || lo.contains("mint") {
        Some([46, 168, 96])
    } else if lo.contains("pink") || lo.contains("magenta") || lo.contains("coral") {
        Some([232, 82, 152])
    } else if lo.contains("purple") || lo.contains("violet") || lo.contains("lavender") {
        Some([144, 78, 216])
    } else if lo.contains("orange") {
        Some([232, 122, 42])
    } else if lo.contains("yellow") || lo.contains("gold") || lo.contains("blonde") {
        Some([232, 190, 62])
    } else if lo.contains("brown") || lo.contains("brunette") || lo.contains("chestnut") {
        Some([124, 78, 48])
    } else if lo.contains("beige") || lo.contains("khaki") || lo.contains("tan") || lo.contains("cream") || lo.contains("fair") {
        Some([202, 182, 146])
    } else if lo.contains("grey") || lo.contains("gray") || lo.contains("silver") || lo.contains("ash") {
        Some([136, 146, 162])
    } else {
        None
    };

    let p = primary.unwrap_or_else(|| {
        // Deterministic rich studio swatch derived from hash for uncolored/full-outfit names.
        let palette: &[[u8; 3]] = &[
            [218, 68, 138],
            [46, 184, 216],
            [138, 86, 224],
            [56, 174, 128],
            [226, 142, 64],
            [78, 126, 214],
        ];
        palette[(hash as usize) % palette.len()]
    });
    let secondary = match pattern {
        "CAMO" => [56, 70, 44],
        "DENIM" => [94, 152, 232],
        "LEATHER" => [72, 78, 92],
        "NEON" => [48, 246, 232],
        "PLAID" | "STRIPED" | "FLORAL" | "GRAPHIC" => [
            p[0].saturating_add(48),
            p[1].saturating_add(42),
            p[2].saturating_add(54),
        ],
        _ => [
            ((u16::from(p[0]) * 7) / 10) as u8,
            ((u16::from(p[1]) * 7) / 10) as u8,
            ((u16::from(p[2]) * 7) / 10) as u8,
        ],
    };
    (p, secondary, pattern)
}

fn slot_to_emblem_and_dept(slot: &str, cat_hash: u32) -> (WardrobeEmblem, &'static str) {
    match slot.trim().to_ascii_lowercase().as_str() {
        "tshirts" | "shirts" | "tanktops" | "sweatshirts" => (WardrobeEmblem::Top, "TOPS"),
        "jackets" => {
            if cat_hash == eng::wardrobe::CAT_HOODIES {
                (WardrobeEmblem::Jacket, "HOODIES")
            } else if cat_hash == eng::wardrobe::CAT_VESTS {
                (WardrobeEmblem::Jacket, "VESTS")
            } else {
                (WardrobeEmblem::Jacket, "OUTERWEAR")
            }
        }
        "dress" => (WardrobeEmblem::Dress, "DRESSES"),
        "pants" | "shorts" | "skirts" => (WardrobeEmblem::Bottom, "BOTTOMS"),
        "underwear" => {
            if cat_hash == eng::wardrobe::CAT_UNDERWEAR_BRA {
                (WardrobeEmblem::Underwear, "BRAS & TOPS")
            } else {
                (WardrobeEmblem::Underwear, "UNDERWEAR")
            }
        }
        "shoes" => {
            if cat_hash == eng::wardrobe::CAT_BOOTS {
                (WardrobeEmblem::Footwear, "BOOTS")
            } else {
                (WardrobeEmblem::Footwear, "FOOTWEAR")
            }
        }
        "hats" => (WardrobeEmblem::Hat, "HEADWEAR"),
        "shades" => (WardrobeEmblem::Shades, "EYEWEAR"),
        "masks" => (WardrobeEmblem::Mask, "MASKS"),
        "bags" => (WardrobeEmblem::Bag, "BAGS"),
        "watches" => (WardrobeEmblem::Watch, "WATCHES"),
        "gloves" => (WardrobeEmblem::Gloves, "GLOVES"),
        "hair" | "haircolor" => (WardrobeEmblem::Hair, "GROOMING"),
        "beard" | "mustache" | "stubble" => (WardrobeEmblem::Beard, "FACIAL HAIR"),
        _ => (WardrobeEmblem::Top, "WARDROBE"),
    }
}

fn rig_fit_badge(item_gender: &str, active_mp: u8) -> (String, bool) {
    let g = eng::names::normalize_gender_code(item_gender);
    let ok = eng::wardrobe::is_gender_compatible(active_mp, g, false);
    let label = match (g, ok) {
        ("F", true) => "LUCIA [F]  •  FIT OK".to_owned(),
        ("M", true) => "JASON [M]  •  FIT OK".to_owned(),
        ("U", _) => "UNISEX [U]  •  FIT OK".to_owned(),
        ("M", false) => "MALE [M]  •  CROSS-RIG".to_owned(),
        ("F", false) => "FEMALE [F]  •  CROSS-RIG".to_owned(),
        _ => "UNIVERSAL  •  FIT OK".to_owned(),
    };
    (label, ok)
}

/// Builds the visual & metadata preview card for ANY highlighted wardrobe item, full outfit,
/// grooming style, tattoo, or equipped part in the right-hand Vice Glass Inspector.
pub fn build_wardrobe_card_info(
    action: TrainerAction,
    tr: &TrainerUiState,
) -> Option<WardrobeCardInfo> {
    let active_mp = active_target_metaped_type(tr);
    let (live_hash, live_is_outfit) = hook::active_wardrobe_preview();
    let preview_state_for = |h: u32, is_out: bool| -> u8 {
        if !tr.wardrobe_live_preview {
            0
        } else if live_hash == h && live_is_outfit == is_out && h != 0 {
            2
        } else {
            1
        }
    };

    match action {
        TrainerAction::EquipWardrobePart(item_hash, is_tattoo) => {
            if is_tattoo {
                let tat = eng::names::lookup_tattoo(item_hash)?;
                let (p, s, pat) = parse_wardrobe_swatch(&tat.name, item_hash, true, false);
                let (rig_badge, rig_fit_ok) = rig_fit_badge(&tat.gender, active_mp);
                return Some(WardrobeCardInfo {
                    emblem: WardrobeEmblem::Tattoo,
                    dept_label: format!("TATTOO  •  {}", tat.zone.to_ascii_uppercase()),
                    style_label: tat.slot.clone(),
                    rig_badge,
                    rig_fit_ok,
                    swatch_primary: p,
                    swatch_secondary: s,
                    pattern_tag: pat,
                    live_preview_state: preview_state_for(item_hash, false),
                    controls_hint: if tr.wardrobe_live_preview {
                        "HOVER = 3D TRY-ON  •  ENTER = APPLY INK"
                    } else {
                        "ENTER / CLICK = APPLY INK"
                    },
                });
            }
            let wi = eng::names::lookup_wardrobe_item(item_hash)?;
            let (emblem, dept) = slot_to_emblem_and_dept(&wi.slot, wi.cat_hash);
            let style = extract_wardrobe_style(&wi.name);
            let (p, s, pat) = parse_wardrobe_swatch(&wi.name, item_hash, false, false);
            let (rig_badge, rig_fit_ok) = rig_fit_badge(&wi.gender, active_mp);
            Some(WardrobeCardInfo {
                emblem,
                dept_label: format!("{dept}  •  {}", style.to_ascii_uppercase()),
                style_label: style,
                rig_badge,
                rig_fit_ok,
                swatch_primary: p,
                swatch_secondary: s,
                pattern_tag: pat,
                live_preview_state: preview_state_for(item_hash, false),
                controls_hint: if tr.wardrobe_live_preview {
                    "HOVER = 3D TRY-ON  •  ENTER = KEEP  •  ←/→ = VARIANT"
                } else {
                    "ENTER / CLICK = EQUIP  •  ←/→ = VARIANT"
                },
            })
        }
        TrainerAction::ApplyNamedOutfit(outfit_hash) => {
            let entry = eng::names::lookup_outfit_entry(outfit_hash);
            let (name, gender) = entry
                .map(|e| (e.name, e.gender))
                .unwrap_or_else(|| (format!("Outfit 0x{outfit_hash:08X}"), "U".to_owned()));
            let (p, s, pat) = parse_wardrobe_swatch(&name, outfit_hash, false, true);
            let (rig_badge, rig_fit_ok) = rig_fit_badge(&gender, active_mp);
            Some(WardrobeCardInfo {
                emblem: WardrobeEmblem::Outfit,
                dept_label: "FULL OUTFIT  •  COMPLETE LOOK".to_owned(),
                style_label: "Story / NPC Preset".to_owned(),
                rig_badge,
                rig_fit_ok,
                swatch_primary: p,
                swatch_secondary: s,
                pattern_tag: pat,
                live_preview_state: preview_state_for(outfit_hash, true),
                controls_hint: if tr.wardrobe_live_preview {
                    "HOVER = 3D TRY-ON  •  ENTER = APPLY OUTFIT"
                } else {
                    "ENTER / CLICK = EQUIP OUTFIT"
                },
            })
        }
        TrainerAction::EquippedPartAction(item_hash, cat_hash) => {
            if let Some(wi) = eng::names::lookup_wardrobe_item(item_hash) {
                let (emblem, dept) = slot_to_emblem_and_dept(&wi.slot, wi.cat_hash);
                let style = extract_wardrobe_style(&wi.name);
                let (p, s, pat) = parse_wardrobe_swatch(&wi.name, item_hash, false, false);
                let (rig_badge, rig_fit_ok) = rig_fit_badge(&wi.gender, active_mp);
                Some(WardrobeCardInfo {
                    emblem,
                    dept_label: format!("WORN {dept}  •  {}", style.to_ascii_uppercase()),
                    style_label: style,
                    rig_badge,
                    rig_fit_ok,
                    swatch_primary: p,
                    swatch_secondary: s,
                    pattern_tag: pat,
                    live_preview_state: 2,
                    controls_hint: "ENTER/→ = NEXT VARIANT  •  ← = REMOVE SLOT",
                })
            } else if let Some(tat) = eng::names::lookup_tattoo(item_hash) {
                let (p, s, pat) = parse_wardrobe_swatch(&tat.name, item_hash, true, false);
                Some(WardrobeCardInfo {
                    emblem: WardrobeEmblem::Tattoo,
                    dept_label: format!("WORN TATTOO  •  {}", tat.zone.to_ascii_uppercase()),
                    style_label: tat.slot,
                    rig_badge: "EQUIPPED ON PED".to_owned(),
                    rig_fit_ok: true,
                    swatch_primary: p,
                    swatch_secondary: s,
                    pattern_tag: pat,
                    live_preview_state: 2,
                    controls_hint: "← = REMOVE TATTOO SLOT",
                })
            } else {
                let (p, s, pat) = parse_wardrobe_swatch("", item_hash ^ cat_hash, false, false);
                Some(WardrobeCardInfo {
                    emblem: WardrobeEmblem::Top,
                    dept_label: format!("WORN PART  •  CAT 0x{cat_hash:08X}"),
                    style_label: "Live MetaPed Item".to_owned(),
                    rig_badge: "EQUIPPED ON PED".to_owned(),
                    rig_fit_ok: true,
                    swatch_primary: p,
                    swatch_secondary: s,
                    pattern_tag: pat,
                    live_preview_state: 2,
                    controls_hint: "ENTER/→ = NEXT VARIANT  •  ← = REMOVE SLOT",
                })
            }
        }
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CustomizeZone {
    Rear,
    Front,
    Roof,
    Sides,
    Wheels,
    Hood,
    Underbody,
    Interior,
    Livery,
    FullBody,
}

impl CustomizeZone {
    pub fn reticle_uv(self) -> Option<(f32, f32)> {
        match self {
            Self::Front => Some((0.26, 0.56)),
            Self::Hood => Some((0.34, 0.44)),
            Self::Wheels => Some((0.36, 0.67)),
            Self::Sides => Some((0.54, 0.57)),
            Self::Roof => Some((0.56, 0.31)),
            Self::Interior => Some((0.52, 0.43)),
            Self::Rear => Some((0.77, 0.44)),
            Self::Underbody => Some((0.55, 0.72)),
            Self::Livery | Self::FullBody => None,
        }
    }

    pub fn tag(self) -> &'static str {
        match self {
            Self::Rear => "REAR",
            Self::Front => "FRONT",
            Self::Roof => "ROOF",
            Self::Sides => "SIDES",
            Self::Wheels => "WHEELS",
            Self::Hood => "HOOD",
            Self::Underbody => "UNDERBODY",
            Self::Interior => "CABIN",
            Self::Livery => "LIVERY",
            Self::FullBody => "BODY",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CustomizeEmblem {
    Spoiler,
    Bumper,
    Hood,
    Exhaust,
    Wheels,
    Engine,
    Brakes,
    Turbo,
    Suspension,
    Roof,
    Skirts,
    Lights,
    BodyKit,
    Interior,
    Livery,
    Neon,
    GenericMod,
}

#[derive(Clone, Debug)]
pub struct CustomizeCardInfo {
    pub vehicle_name: String,
    pub model_hash64: u64,
    pub category_label: String,
    pub zone: CustomizeZone,
    pub zone_tag: &'static str,
    pub emblem: CustomizeEmblem,
    pub current_name: String,
    pub index_text: String,
    pub prev_name: String,
    pub next_name: String,
    pub swatch_rgb: Option<[u8; 3]>,
    pub neighbor_swatches: Vec<([u8; 3], bool)>,
    pub is_modified: bool,
    pub status_text: String,
    pub controls_hint: &'static str,
}

/// Maps an LSC/mod category label into a vehicle focus zone reticle and vector emblem.
pub fn classify_customize_part(cat_label: &str) -> (CustomizeZone, CustomizeEmblem) {
    let lo = cat_label.trim().to_ascii_lowercase();
    if lo.contains("spoiler") || lo.contains("wing") || lo.contains("tail") {
        (CustomizeZone::Rear, CustomizeEmblem::Spoiler)
    } else if lo.contains("exhaust") || lo.contains("muffler") || lo.contains("pipe") {
        (CustomizeZone::Rear, CustomizeEmblem::Exhaust)
    } else if lo.contains("rear bumper") || lo.contains("diffuser") || lo.contains("trunk") {
        (CustomizeZone::Rear, CustomizeEmblem::Bumper)
    } else if lo.contains("bumper")
        || lo.contains("splitter")
        || lo.contains("grille")
        || lo.contains("grill")
        || lo.contains("bullbar")
    {
        (CustomizeZone::Front, CustomizeEmblem::Bumper)
    } else if lo.contains("hood") || lo.contains("bonnet") || lo.contains("scoop") {
        (CustomizeZone::Hood, CustomizeEmblem::Hood)
    } else if lo.contains("engine") || lo.contains("camshaft") || lo.contains("block") {
        (CustomizeZone::Hood, CustomizeEmblem::Engine)
    } else if lo.contains("turbo") || lo.contains("supercharger") || lo.contains("intake") {
        (CustomizeZone::Hood, CustomizeEmblem::Turbo)
    } else if lo.contains("brake") || lo.contains("caliper") {
        (CustomizeZone::Wheels, CustomizeEmblem::Brakes)
    } else if lo.contains("suspension") || lo.contains("coilover") || lo.contains("slam") {
        (CustomizeZone::Wheels, CustomizeEmblem::Suspension)
    } else if lo.contains("wheel") || lo.contains("rim") || lo.contains("tire") || lo.contains("tyre") {
        (CustomizeZone::Wheels, CustomizeEmblem::Wheels)
    } else if lo.contains("roof") || lo.contains("sunroof") || lo.contains("convertible") {
        (CustomizeZone::Roof, CustomizeEmblem::Roof)
    } else if lo.contains("skirt")
        || lo.contains("fender")
        || lo.contains("arch")
        || lo.contains("mirror")
        || lo.contains("door")
        || lo.contains("trim")
    {
        (CustomizeZone::Sides, CustomizeEmblem::Skirts)
    } else if lo.contains("neon") || lo.contains("underglow") {
        (CustomizeZone::Underbody, CustomizeEmblem::Neon)
    } else if lo.contains("light") || lo.contains("headlamp") || lo.contains("xenon") {
        (CustomizeZone::Front, CustomizeEmblem::Lights)
    } else if lo.contains("livery") || lo.contains("vinyl") || lo.contains("decal") {
        (CustomizeZone::Livery, CustomizeEmblem::Livery)
    } else if lo.contains("interior")
        || lo.contains("seat")
        || lo.contains("steering")
        || lo.contains("dash")
        || lo.contains("dial")
        || lo.contains("roll")
    {
        (CustomizeZone::Interior, CustomizeEmblem::Interior)
    } else if lo.contains("chassis") || lo.contains("body") || lo.contains("kit") {
        (CustomizeZone::FullBody, CustomizeEmblem::BodyKit)
    } else {
        (CustomizeZone::FullBody, CustomizeEmblem::GenericMod)
    }
}

fn customize_vehicle_header() -> (u64, String) {
    if let Some(p) = hook::customize_paint_snapshot() {
        let name = eng::names::lookup_vehicle(p.model_hash64)
            .unwrap_or_else(|| "Current Vehicle".to_owned());
        return (p.model_hash64, name);
    }
    let (veh_h, _) = hook::lsc_categories_snapshot();
    if veh_h != 0 {
        (0, "Current Vehicle".to_owned())
    } else {
        (0, "Customize Studio".to_owned())
    }
}

fn build_preset_paint_card(
    category_label: &str,
    zone: CustomizeZone,
    emblem: CustomizeEmblem,
    raw_idx: usize,
) -> Option<CustomizeCardInfo> {
    let len = eng::VEHICLE_PAINT_PRESETS.len();
    if len == 0 {
        return None;
    }
    let idx = raw_idx % len;
    let (cur_name, rgb) = eng::VEHICLE_PAINT_PRESETS[idx];
    let prev_idx = (idx + len - 1) % len;
    let next_idx = (idx + 1) % len;
    let mut neighbor_swatches = Vec::with_capacity(5);
    let count = len.min(5);
    let half = (count / 2) as isize;
    for off in -half..=(-half + count as isize - 1) {
        let ni = ((idx as isize + off).rem_euclid(len as isize)) as usize;
        neighbor_swatches.push((eng::VEHICLE_PAINT_PRESETS[ni].1, ni == idx));
    }
    let (model_hash64, vehicle_name) = customize_vehicle_header();
    Some(CustomizeCardInfo {
        vehicle_name,
        model_hash64,
        category_label: category_label.to_owned(),
        zone,
        zone_tag: zone.tag(),
        emblem,
        current_name: cur_name.to_owned(),
        index_text: format!("{} / {}", idx + 1, len),
        prev_name: eng::VEHICLE_PAINT_PRESETS[prev_idx].0.to_owned(),
        next_name: eng::VEHICLE_PAINT_PRESETS[next_idx].0.to_owned(),
        swatch_rgb: Some(rgb),
        neighbor_swatches,
        is_modified: true,
        status_text: format!("#{:02X}{:02X}{:02X}  •  CUSTOM SWATCH", rgb[0], rgb[1], rgb[2]),
        controls_hint: "< / > Cycle  •  Enter Apply",
    })
}

/// Builds the studio vehicle + part/paint preview card for Customize This Car & Customs paint rows.
pub fn build_customize_card_info(
    action: &TrainerAction,
    tr: &TrainerUiState,
) -> Option<CustomizeCardInfo> {
    match action {
        TrainerAction::CyclePrimaryPaint => build_preset_paint_card(
            "PRIMARY PAINT",
            CustomizeZone::FullBody,
            CustomizeEmblem::BodyKit,
            tr.paint_primary_idx,
        ),
        TrainerAction::CycleSecondaryPaint => build_preset_paint_card(
            "SECONDARY TRIM",
            CustomizeZone::Sides,
            CustomizeEmblem::Skirts,
            tr.paint_secondary_idx,
        ),
        TrainerAction::CycleNeonColor => build_preset_paint_card(
            "UNDERBODY NEON",
            CustomizeZone::Underbody,
            CustomizeEmblem::Neon,
            tr.neon_color_idx,
        ),
        TrainerAction::CustomizePaint(slot) => {
            let p = hook::customize_paint_snapshot()?;
            let s = usize::from(*slot != 0);
            let vehicle_name = eng::names::lookup_vehicle(p.model_hash64)
                .unwrap_or_else(|| "Current Vehicle".to_owned());
            let cat_label = if s == 0 { "PRIMARY PAINT" } else { "SECONDARY PAINT" };
            let swatches = &p.swatches[s];
            let names = &p.names[s];
            let len = swatches.len();
            if len == 0 {
                return Some(CustomizeCardInfo {
                    vehicle_name,
                    model_hash64: p.model_hash64,
                    category_label: cat_label.to_owned(),
                    zone: CustomizeZone::FullBody,
                    zone_tag: CustomizeZone::FullBody.tag(),
                    emblem: CustomizeEmblem::BodyKit,
                    current_name: "Stock Finish".to_owned(),
                    index_text: "0 / 0".to_owned(),
                    prev_name: String::new(),
                    next_name: String::new(),
                    swatch_rgb: None,
                    neighbor_swatches: Vec::new(),
                    is_modified: false,
                    status_text: "NO CUSTOM PAINT SLOTS".to_owned(),
                    controls_hint: "Enter Rescan",
                });
            }
            let cur_id = p.current[s];
            let idx = swatches.iter().position(|(id, _)| *id == cur_id).unwrap_or(0);
            let (_, rgb) = swatches[idx];
            let cur_name = names
                .get(idx)
                .cloned()
                .unwrap_or_else(|| format!("Paint #{}", idx + 1));
            let prev_idx = (idx + len - 1) % len;
            let next_idx = (idx + 1) % len;
            let prev_name = if len > 1 {
                names.get(prev_idx).cloned().unwrap_or_default()
            } else {
                String::new()
            };
            let next_name = if len > 1 {
                names.get(next_idx).cloned().unwrap_or_default()
            } else {
                String::new()
            };
            let count = len.min(5);
            let half = (count / 2) as isize;
            let mut neighbor_swatches = Vec::with_capacity(count);
            for off in -half..=(-half + count as isize - 1) {
                let ni = ((idx as isize + off).rem_euclid(len as isize)) as usize;
                neighbor_swatches.push((swatches[ni].1, ni == idx));
            }
            let zone = if s == 0 {
                CustomizeZone::FullBody
            } else {
                CustomizeZone::Sides
            };
            Some(CustomizeCardInfo {
                vehicle_name,
                model_hash64: p.model_hash64,
                category_label: cat_label.to_owned(),
                zone,
                zone_tag: zone.tag(),
                emblem: CustomizeEmblem::BodyKit,
                current_name: cur_name,
                index_text: format!("{} / {}", idx + 1, len),
                prev_name,
                next_name,
                swatch_rgb: Some(rgb),
                neighbor_swatches,
                is_modified: hook::customize_has_changes(),
                status_text: format!("#{:02X}{:02X}{:02X}  •  LIVE PAINT", rgb[0], rgb[1], rgb[2]),
                controls_hint: "< / > Swap Paint",
            })
        }
        TrainerAction::CustomizeFactoryCombo => {
            let p = hook::customize_paint_snapshot()?;
            let vehicle_name = eng::names::lookup_vehicle(p.model_hash64)
                .unwrap_or_else(|| "Current Vehicle".to_owned());
            let total = p.combo_count.max(1);
            let idx = p.combo_idx.min(total - 1);
            Some(CustomizeCardInfo {
                vehicle_name,
                model_hash64: p.model_hash64,
                category_label: "FACTORY COLOR SET".to_owned(),
                zone: CustomizeZone::FullBody,
                zone_tag: CustomizeZone::FullBody.tag(),
                emblem: CustomizeEmblem::BodyKit,
                current_name: format!("Factory Combo #{}", idx + 1),
                index_text: format!("{} / {}", idx + 1, total),
                prev_name: if total > 1 {
                    format!("Combo #{}", ((idx + total - 1) % total) + 1)
                } else {
                    String::new()
                },
                next_name: if total > 1 {
                    format!("Combo #{}", ((idx + 1) % total) + 1)
                } else {
                    String::new()
                },
                swatch_rgb: None,
                neighbor_swatches: Vec::new(),
                is_modified: hook::customize_has_changes(),
                status_text: "FACTORY MULTI-TONE PALETTE".to_owned(),
                controls_hint: "< / > Swap Combo",
            })
        }
        TrainerAction::CustomizePart(cat_hash) => {
            let (_, cats) = hook::lsc_categories_snapshot();
            let cat = cats.into_iter().find(|c| c.cat_hash == *cat_hash)?;
            let opts = customize_part_options(&cat);
            let len = opts.len();
            let (zone, emblem) = classify_customize_part(&cat.label);
            let (model_hash64, vehicle_name) = customize_vehicle_header();
            if len == 0 {
                return Some(CustomizeCardInfo {
                    vehicle_name,
                    model_hash64,
                    category_label: cat.label.to_ascii_uppercase(),
                    zone,
                    zone_tag: zone.tag(),
                    emblem,
                    current_name: "Stock".to_owned(),
                    index_text: "1 / 1".to_owned(),
                    prev_name: String::new(),
                    next_name: String::new(),
                    swatch_rgb: None,
                    neighbor_swatches: Vec::new(),
                    is_modified: false,
                    status_text: "STOCK FACTORY PART".to_owned(),
                    controls_hint: "Only Stock Option",
                });
            }
            let idx = opts
                .iter()
                .position(|&id| id == cat.current_item)
                .unwrap_or(0);
            let current_name = customize_part_name(&cat, opts[idx], idx, len);
            let prev_name = if len > 1 {
                let pi = (idx + len - 1) % len;
                customize_part_name(&cat, opts[pi], pi, len)
            } else {
                String::new()
            };
            let next_name = if len > 1 {
                let ni = (idx + 1) % len;
                customize_part_name(&cat, opts[ni], ni, len)
            } else {
                String::new()
            };
            let is_modified = cat.current_item != cat.original_item;
            Some(CustomizeCardInfo {
                vehicle_name,
                model_hash64,
                category_label: cat.label.to_ascii_uppercase(),
                zone,
                zone_tag: zone.tag(),
                emblem,
                current_name,
                index_text: format!("{} / {}", idx + 1, len),
                prev_name,
                next_name,
                swatch_rgb: None,
                neighbor_swatches: Vec::new(),
                is_modified,
                status_text: if is_modified {
                    "MODIFIED FROM STOCK".to_owned()
                } else {
                    "STOCK FACTORY PART".to_owned()
                },
                controls_hint: if len > 1 {
                    "< / > Live Swap Part"
                } else {
                    "Stock Factory Fit"
                },
            })
        }
        TrainerAction::CustomizeRescan | TrainerAction::CustomizeReset => {
            let (model_hash64, vehicle_name) = customize_vehicle_header();
            let modified = hook::customize_has_changes();
            let is_reset = matches!(action, TrainerAction::CustomizeReset);
            Some(CustomizeCardInfo {
                vehicle_name,
                model_hash64,
                category_label: if is_reset {
                    "RESTORE VEHICLE".to_owned()
                } else {
                    "STUDIO SCAN".to_owned()
                },
                zone: CustomizeZone::FullBody,
                zone_tag: CustomizeZone::FullBody.tag(),
                emblem: CustomizeEmblem::BodyKit,
                current_name: if is_reset {
                    "Reset All To Stock".to_owned()
                } else {
                    "Scan Live Vehicle".to_owned()
                },
                index_text: String::new(),
                prev_name: String::new(),
                next_name: String::new(),
                swatch_rgb: None,
                neighbor_swatches: Vec::new(),
                is_modified: modified,
                status_text: if modified {
                    "CUSTOM PARTS ACTIVE".to_owned()
                } else {
                    "ALL STOCK PARTS".to_owned()
                },
                controls_hint: "Enter Confirm",
            })
        }
        _ => None,
    }
}

fn dept_slots_table(dept: u8) -> &'static [(&'static str, &'static str, u32)] {
    match dept {
        0 => TOPS_SLOTS,
        1 => BOTTOMS_SLOTS,
        2 => HEADWEAR_SLOTS,
        3 => FOOTWEAR_SLOTS,
        _ => TOPS_SLOTS,
    }
}

fn dept_allowed_slots(dept: u8) -> &'static [&'static str] {
    match dept {
        0 => &["tshirts", "shirts", "tanktops", "jackets", "sweatshirts", "dress"],
        1 => &["pants", "shorts", "skirts", "underwear"],
        2 => &["hats", "shades", "masks"],
        3 => &["shoes", "bags", "watches", "gloves"],
        _ => &[],
    }
}

fn collect_styles_for(items: &[eng::names::WardrobeItemEntry]) -> Vec<String> {
    let mut counts = std::collections::HashMap::<String, usize>::new();
    for it in items {
        let st = extract_wardrobe_style(&it.name);
        if !st.is_empty() {
            *counts.entry(st).or_insert(0) += 1;
        }
    }
    let mut list: Vec<(String, usize)> = counts.into_iter().collect();
    list.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    list.into_iter().take(24).map(|(s, _)| s).collect()
}

fn filtered_dept_items(
    tr: &TrainerUiState,
    dept: u8,
) -> (Vec<String>, Vec<eng::names::WardrobeItemEntry>) {
    let gcode = effective_wardrobe_gender_code_for_state(tr);
    let table = dept_slots_table(dept);
    let allowed = dept_allowed_slots(dept);
    let (slot_idx, style_idx) = match dept {
        0 => (tr.tops_slot_idx, tr.tops_style_idx),
        1 => (tr.bottoms_slot_idx, tr.bottoms_style_idx),
        2 => (tr.headwear_slot_idx, tr.headwear_style_idx),
        _ => (tr.footwear_slot_idx, tr.footwear_style_idx),
    };
    let (_, slot_key, req_cat) = table.get(slot_idx).copied().unwrap_or(("", "", 0));
    let mut base: Vec<eng::names::WardrobeItemEntry> =
        eng::names::wardrobe_items_filtered(gcode, false)
            .into_iter()
            .filter(|it| {
                if it.grooming {
                    return false;
                }
                if slot_key.is_empty() {
                    allowed.iter().any(|s| it.slot.eq_ignore_ascii_case(s))
                } else {
                    it.slot.eq_ignore_ascii_case(slot_key)
                        && (req_cat == 0 || it.cat_hash == req_cat)
                }
            })
            .collect();
    let styles = collect_styles_for(&base);
    if let Some(target_style) = style_idx.checked_sub(1).and_then(|i| styles.get(i)) {
        base.retain(|it| extract_wardrobe_style(&it.name).eq_ignore_ascii_case(target_style));
    }
    base.sort_by(|a, b| {
        a.name
            .to_ascii_lowercase()
            .cmp(&b.name.to_ascii_lowercase())
            .then_with(|| a.item_hash.cmp(&b.item_hash))
    });
    (styles, base)
}

fn filtered_clothing_items_with_styles(
    tr: &TrainerUiState,
) -> (Vec<String>, Vec<eng::names::WardrobeItemEntry>) {
    let gcode = effective_wardrobe_gender_code_for_state(tr);
    let slot_key = CLOTHING_SLOTS
        .get(tr.clothing_slot_idx)
        .map(|s| s.1)
        .unwrap_or("");
    let mut base: Vec<eng::names::WardrobeItemEntry> =
        eng::names::wardrobe_items_filtered(gcode, false)
            .into_iter()
            .filter(|it| {
                !it.grooming && (slot_key.is_empty() || it.slot.eq_ignore_ascii_case(slot_key))
            })
            .collect();
    let styles = collect_styles_for(&base);
    if let Some(target_style) = tr
        .clothing_style_idx
        .checked_sub(1)
        .and_then(|i| styles.get(i))
    {
        base.retain(|it| extract_wardrobe_style(&it.name).eq_ignore_ascii_case(target_style));
    }
    base.sort_by(|a, b| {
        a.name
            .to_ascii_lowercase()
            .cmp(&b.name.to_ascii_lowercase())
            .then_with(|| a.item_hash.cmp(&b.item_hash))
    });
    (styles, base)
}

fn filtered_grooming_items_with_styles(
    tr: &TrainerUiState,
) -> (Vec<String>, Vec<eng::names::WardrobeItemEntry>) {
    let gcode = if tr.grooming_all_rigs {
        "all"
    } else {
        effective_wardrobe_gender_code_for_state(tr)
    };
    let slot_key = GROOMING_SLOTS
        .get(tr.grooming_slot_idx)
        .map(|s| s.1)
        .unwrap_or("");
    let mut base: Vec<eng::names::WardrobeItemEntry> =
        eng::names::wardrobe_items_filtered(gcode, true)
            .into_iter()
            .filter(|it| slot_key.is_empty() || it.slot.eq_ignore_ascii_case(slot_key))
            .collect();
    let styles = collect_styles_for(&base);
    if let Some(target_style) = tr
        .grooming_style_idx
        .checked_sub(1)
        .and_then(|i| styles.get(i))
    {
        base.retain(|it| extract_wardrobe_style(&it.name).eq_ignore_ascii_case(target_style));
    }
    base.sort_by(|a, b| {
        a.name
            .to_ascii_lowercase()
            .cmp(&b.name.to_ascii_lowercase())
            .then_with(|| a.item_hash.cmp(&b.item_hash))
    });
    (styles, base)
}

fn filtered_outfits(tr: &TrainerUiState) -> Vec<(u32, String, String)> {
    let col = OUTFIT_COLLECTIONS
        .get(tr.outfit_collection_idx)
        .map(|c| c.1)
        .unwrap_or("auto");
    let gcode = if col == "auto" {
        effective_wardrobe_gender_code_for_state(tr)
    } else {
        col
    };
    eng::live_or_catalog_outfits()
        .into_iter()
        .filter(|(_, _, g)| eng::names::gender_matches(g, gcode))
        .collect()
}

pub fn tattoo_zone_major_area(zone: &str) -> usize {
    let lo = zone.to_ascii_lowercase();
    if lo.contains("arm") || lo.contains("hand") || lo.contains("wrist") {
        1 // Arms & Hands
    } else if lo.contains("chest") || lo.contains("collar") || lo.contains("torso") || lo.contains("rib") || lo.contains("back") {
        2 // Chest, Torso & Back
    } else if lo.contains("leg") || lo.contains("ankle") || lo.contains("hip") || lo.contains("butt") {
        3 // Legs, Hips & Ankles
    } else if lo.contains("head") || lo.contains("face") || lo.contains("neck") {
        4 // Head, Face & Neck
    } else {
        5 // Misc
    }
}

fn collect_tattoo_zones_for_area(area_idx: usize) -> Vec<String> {
    let mut zones: Vec<String> = Vec::new();
    for t in eng::names::tattoos() {
        if !t.zone.is_empty()
            && (area_idx == 0 || tattoo_zone_major_area(&t.zone) == area_idx)
            && !zones.iter().any(|z| z == &t.zone)
        {
            zones.push(t.zone);
        }
    }
    zones.sort();
    zones
}

fn collect_all_tattoo_zones() -> Vec<String> {
    collect_tattoo_zones_for_area(0)
}

fn filtered_tattoos(tr: &TrainerUiState) -> (Vec<String>, Vec<eng::names::TattooEntry>) {
    let zones = collect_tattoo_zones_for_area(tr.tattoo_area_idx);
    let gcode = effective_wardrobe_gender_code_for_state(tr);
    let active_zone = tr
        .tattoo_zone_idx
        .checked_sub(1)
        .and_then(|i| zones.get(i))
        .map(|s| s.as_str());
    let mut list: Vec<eng::names::TattooEntry> = eng::names::tattoos()
        .into_iter()
        .filter(|t| {
            eng::names::gender_matches(&t.gender, gcode)
                && (tr.tattoo_area_idx == 0 || tattoo_zone_major_area(&t.zone) == tr.tattoo_area_idx)
                && active_zone.map(|z| t.zone == z).unwrap_or(true)
        })
        .collect();
    list.sort_by(|a, b| {
        a.name
            .to_ascii_lowercase()
            .cmp(&b.name.to_ascii_lowercase())
            .then_with(|| a.item_hash.cmp(&b.item_hash))
    });
    (zones, list)
}

fn count_dept_items(tr: &TrainerUiState, dept: u8) -> usize {
    static DEPT_COUNT_CACHE: std::sync::OnceLock<
        std::sync::Mutex<std::collections::HashMap<String, [usize; 4]>>,
    > = std::sync::OnceLock::new();
    let gcode = effective_wardrobe_gender_code_for_state(tr);
    if dept < 4 {
        let map =
            DEPT_COUNT_CACHE.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()));
        if let Ok(guard) = map.lock()
            && let Some(counts) = guard.get(gcode)
        {
            return counts[dept as usize];
        }
        let items = eng::names::wardrobe_items_filtered(gcode, false);
        let mut counts = [0usize; 4];
        for (d, slot_count) in counts.iter_mut().enumerate() {
            let allowed = dept_allowed_slots(d as u8);
            *slot_count = items
                .iter()
                .filter(|it| !it.grooming && allowed.iter().any(|s| it.slot.eq_ignore_ascii_case(s)))
                .count();
        }
        if let Ok(mut guard) = map.lock() {
            guard.insert(gcode.to_owned(), counts);
        }
        return counts[dept as usize];
    }
    let allowed = dept_allowed_slots(dept);
    eng::names::wardrobe_items_filtered(gcode, false)
        .into_iter()
        .filter(|it| !it.grooming && allowed.iter().any(|s| it.slot.eq_ignore_ascii_case(s)))
        .count()
}

fn build_wardrobe_dept_rows(tr: &TrainerUiState, dept: u8) -> Vec<MenuItem> {
    let (styles, items) = filtered_dept_items(tr, dept);
    let total = items.len();
    let total_pages = total.div_ceil(WARDROBE_PAGE_SIZE).max(1);
    let (slot_idx, style_idx, raw_page) = match dept {
        0 => (tr.tops_slot_idx, tr.tops_style_idx, tr.tops_page),
        1 => (tr.bottoms_slot_idx, tr.bottoms_style_idx, tr.bottoms_page),
        2 => (tr.headwear_slot_idx, tr.headwear_style_idx, tr.headwear_page),
        _ => (tr.footwear_slot_idx, tr.footwear_style_idx, tr.footwear_page),
    };
    let page = raw_page.min(total_pages - 1);
    let start = page * WARDROBE_PAGE_SIZE;
    let end = (start + WARDROBE_PAGE_SIZE).min(total);
    let table = dept_slots_table(dept);
    let slot_lbl = table.get(slot_idx).map(|s| s.0).unwrap_or("All");
    let style_lbl = if style_idx == 0 {
        format!("All Styles ({})", styles.len())
    } else {
        styles
            .get(style_idx - 1)
            .cloned()
            .unwrap_or_else(|| "All Styles".to_owned())
    };
    let g_lbl = WARDROBE_GENDERS
        .get(tr.wardrobe_gender_idx)
        .map(|g| g.0)
        .unwrap_or("Strict Active Rig");

    let mut rows = vec![
        MenuItem::value(
            "Category / Slot",
            slot_lbl,
            act(TrainerAction::CycleDeptSlot(dept)),
            ApplyMode::LiveInstant,
            "Segregated clothing slot filter (Left/Right or Enter to switch)",
            format!("{total} rig-matched items in '{slot_lbl}'."),
        ),
        MenuItem::value(
            "Style Sub-Filter",
            style_lbl,
            act(TrainerAction::CycleDeptStyle(dept)),
            ApplyMode::LiveInstant,
            "Narrow by exact garment cut/style (e.g. Beanie, Hoodie, Cargo, Sneakers, Bikini...)",
            "Dynamically built from matching items in this slot.",
        ),
        MenuItem::value(
            "Rig / Gender Segregation",
            g_lbl,
            act(TrainerAction::CycleWardrobeGender),
            ApplyMode::LiveInstant,
            "Strict Active Rig prevents male clothes from floating or clipping on Lucia!",
            format!("Active Rig: {}", active_metaped_gender_label(tr)),
        ),
        MenuItem::toggle(
            "Auto-Equip on Hover (3D Preview)",
            tr.wardrobe_live_preview,
            act(TrainerAction::ToggleWardrobeLivePreview),
            ApplyMode::LiveInstant,
            "OFF (Recommended): browse safely, equip ONLY on Enter / Click • ON: auto-try-on while hovering",
            "Hovering still shows the 2D swatch card on the right without changing your character.",
        ),
        MenuItem::value(
            "Catalog Page",
            format!("Page {} / {} ({total})", page + 1, total_pages),
            act(TrainerAction::CycleDeptPage(dept)),
            ApplyMode::LiveInstant,
            "Left/Right or Enter to flip pages (20 items per page)",
            "Fast pagination with instant live preview.",
        ),
    ];

    // Department-specific quick clear & fit buttons right at the top!
    match dept {
        0 => {
            rows.push(MenuItem::action_btn(
                "Remove Top / Shirt",
                act(TrainerAction::ClearSlotGroupNow(eng::wardrobe::CLEAR_GROUP_TOP)),
                ApplyMode::Action,
                "Clears equipped T-Shirt, Shirt, Tank Top or Sweatshirt cleanly",
                "Zero clipping under jackets or bras.",
            ));
            rows.push(MenuItem::action_btn(
                "Remove Jacket / Hoodie",
                act(TrainerAction::ClearSlotGroupNow(eng::wardrobe::CLEAR_GROUP_JACKET)),
                ApplyMode::Action,
                "Clears outer Jacket, Hoodie or Vest while keeping inner shirt intact",
                "Instant outer layer strip.",
            ));
        }
        1 => {
            rows.push(MenuItem::action_btn(
                "Remove Bottoms (Pants/Shorts/Skirt)",
                act(TrainerAction::ClearSlotGroupNow(eng::wardrobe::CLEAR_GROUP_BOTTOMS)),
                ApplyMode::Action,
                "Clears equipped Pants, Shorts or Skirt cleanly",
                "Reveals swimwear/underwear cleanly.",
            ));
            rows.push(MenuItem::action_btn(
                "Remove Bra / Upper Underwear",
                act(TrainerAction::ClearSlotGroupNow(eng::wardrobe::CLEAR_GROUP_BRA)),
                ApplyMode::Action,
                "Clears inner Bra / Bikini Top if an outer shirt clips over it",
                "Fixes chest clipping instantly.",
            ));
        }
        2 => {
            rows.push(MenuItem::action_btn(
                "Remove Hat / Headwear",
                act(TrainerAction::ClearSlotGroupNow(eng::wardrobe::CLEAR_GROUP_HAT)),
                ApplyMode::Action,
                "Takes off any equipped Hat, Beanie, Cap or Helmet & rebinds hair fit",
                "Clean 1-click hat removal.",
            ));
            rows.push(MenuItem::action_btn(
                "Remove Shades / Mask",
                act(TrainerAction::ClearSlotGroupNow(eng::wardrobe::CLEAR_GROUP_SHADES)),
                ApplyMode::Action,
                "Clears Shades / Eyewear cleanly (use Fit & Worn Parts to clear Mask)",
                "Quick face-accessory clear.",
            ));
        }
        _ => {
            rows.push(MenuItem::action_btn(
                "Remove Footwear (Shoes & Boots)",
                act(TrainerAction::ClearSlotGroupNow(eng::wardrobe::CLEAR_GROUP_FOOTWEAR)),
                ApplyMode::Action,
                "Clears both Boots and Sneakers categories cleanly",
                "Barefoot mode.",
            ));
            rows.push(MenuItem::action_btn(
                "Remove Bags & Backpacks",
                act(TrainerAction::ClearSlotGroupNow(eng::wardrobe::CLEAR_GROUP_BAGS)),
                ApplyMode::Action,
                "Clears all 5 MetaPed bag & backpack slots cleanly",
                "Removes duffels & straps.",
            ));
        }
    }

    rows.push(MenuItem::divider(if tr.wardrobe_live_preview {
        "HOVER = LIVE 3D PREVIEW • ENTER = KEEP • ←/→ = COLOR"
    } else {
        "ENTER / CLICK = EQUIP • ←/→ = COLOR"
    }));
    for it in &items[start..end] {
        let g = eng::names::normalize_gender_code(&it.gender);
        let style = extract_wardrobe_style(&it.name);
        let short_style = truncate_chars(&style, 14);
        rows.push(MenuItem::value(
            &it.name,
            format!("{g} • {short_style}"),
            act(TrainerAction::EquipWardrobePart(it.item_hash, false)),
            ApplyMode::LiveInstant,
            if tr.wardrobe_live_preview {
                "Hover for live 3D try-on • Enter keeps item • Left/Right cycles color/texture variant"
            } else {
                "Press Enter or Click to equip • Left/Right cycles color/texture variant"
            },
            format!(
                "Slot: {} • Style: {} • Rig: {} • Hash: 0x{:08X}",
                it.slot,
                style,
                eng::names::gender_label(&it.gender),
                it.item_hash
            ),
        ));
    }
    if total == 0 {
        rows.push(MenuItem::status(
            "No items match this filter",
            "0",
            false,
            "Reset Style Sub-Filter to All Styles or pick another Category",
            "Strict rig filter prevents mismatched gender items from clipping.",
        ));
    }
    rows
}

fn live_body_morph_value(tr: &TrainerUiState, expr_hash: u32) -> f32 {
    if let Some(&v) = tr.body_morph_values.get(&expr_hash) {
        return v;
    }
    hook::active_custom_body_morphs()
        .into_iter()
        .find(|&(h, _)| h == expr_hash)
        .map(|(_, v)| v)
        .unwrap_or(0.0)
}

/// Direct mouse-drag handler for all Vice Glass sliders inside `Body Modification Studio`.
pub fn set_trainer_slider_fraction(
    action: TrainerAction,
    frac: f32,
    tr: &mut TrainerUiState,
) -> bool {
    use TrainerAction::*;
    let f = frac.clamp(0.0, 1.0);
    match action {
        AdjustBodyFat => {
            let v = ((-1.0 + f * 3.0) * 20.0).round() / 20.0;
            if (tr.body_fat - v).abs() < 0.005 {
                return false;
            }
            tr.body_fat = v.clamp(-1.0, 2.0);
            if eng::status().attached {
                eng::enqueue(MainThreadCmd::ApplyBodyFatMuscle {
                    fat: tr.body_fat,
                    muscle: tr.body_muscle,
                });
            }
            true
        }
        AdjustBodyMuscle => {
            let v = ((-0.5 + f * 2.5) * 20.0).round() / 20.0;
            if (tr.body_muscle - v).abs() < 0.005 {
                return false;
            }
            tr.body_muscle = v.clamp(-0.5, 2.0);
            if eng::status().attached {
                eng::enqueue(MainThreadCmd::ApplyBodyFatMuscle {
                    fat: tr.body_fat,
                    muscle: tr.body_muscle,
                });
            }
            true
        }
        AdjustBodyMuscleDef => {
            let v = ((f * 1.5) * 20.0).round() / 20.0;
            if (tr.body_muscle_def - v).abs() < 0.005 {
                return false;
            }
            tr.body_muscle_def = v.clamp(0.0, 1.5);
            if eng::status().attached {
                eng::enqueue(MainThreadCmd::SetBodyMuscleDefinition(tr.body_muscle_def));
            }
            true
        }
        AdjustBodyHeightCm => {
            let cm = (140.0 + f * 90.0).round().clamp(140.0, 230.0) as u16;
            if tr.body_height_cm == cm {
                return false;
            }
            tr.body_height_cm = cm;
            if eng::status().attached {
                eng::enqueue(MainThreadCmd::ApplyPedHeightCm(u32::from(cm)));
            }
            true
        }
        AdjustBodyScale => {
            let sc = ((0.50 + f * 1.75) * 20.0).round() / 20.0;
            if (tr.body_scale - sc).abs() < 0.005 {
                return false;
            }
            tr.body_scale = sc.clamp(0.50, 2.25);
            if eng::status().attached {
                eng::enqueue(MainThreadCmd::SetPlayerScale(tr.body_scale));
            }
            true
        }
        AdjustBodyMorph(expr_hash) => {
            let morphs = eng::names::body_morphs();
            let (lo, hi) = morphs
                .iter()
                .find(|m| m.expr_hash == expr_hash)
                .map(|m| (m.min, m.max))
                .unwrap_or((-1.0, 1.5));
            let val = ((lo + f * (hi - lo)) * 20.0).round() / 20.0;
            let clamped = val.clamp(lo, hi);
            let prev = live_body_morph_value(tr, expr_hash);
            if (prev - clamped).abs() < 0.005 {
                return false;
            }
            tr.body_morph_values.insert(expr_hash, clamped);
            if eng::status().attached {
                eng::enqueue(MainThreadCmd::SetGranularBodyMorph {
                    expr_hash,
                    value: clamped,
                    nearest_npc: tr.wardrobe_nearest_npc,
                });
            }
            true
        }
        AdjustProfileScore => {
            let score = ((-1000.0 + f * 1500.0) / 25.0).round() * 25.0;
            let clamped = score.clamp(-1000.0, 500.0);
            if (tr.profile_raw_score - clamped).abs() < 1.0 {
                return false;
            }
            tr.profile_raw_score = clamped;
            if eng::status().attached {
                let locked = eng::is_loop_ex(hook::LOOP_EX_LOCK_TEMPERAMENT);
                eng::enqueue(MainThreadCmd::ApplyTemperamentProfile {
                    target: tr.profile_target,
                    preset_hud: -1,
                    raw_score: clamped,
                    locked,
                });
            }
            true
        }
        AdjustRelationshipScore => {
            let score = (f * 100.0).round().clamp(0.0, 100.0) as i32;
            if tr.rel_score == score {
                return false;
            }
            tr.rel_score = score;
            if eng::status().attached {
                let locked = eng::is_loop_ex(hook::LOOP_EX_LOCK_RELATIONSHIP);
                let mode = if score <= 5 {
                    1
                } else if score < 35 {
                    1
                } else if score < 60 {
                    2
                } else if score < 85 {
                    3
                } else {
                    4
                };
                eng::enqueue(MainThreadCmd::ApplyRelationshipStatus {
                    mode,
                    custom_score: score,
                    locked,
                });
            }
            true
        }
        _ => false,
    }
}

fn manifest_ped_btn(
    entry: &eng::ResolvedHash64,
    label: &str,
    aquatic: bool,
    impact: &'static str,
    detail: &'static str,
) -> MenuItem {
    if let Some(h) = entry.hash_if_available() {
        MenuItem::action_btn(
            label,
            act(TrainerAction::TriggerFlManPed(h, aquatic)),
            ApplyMode::Action,
            impact,
            detail,
        )
    } else {
        MenuItem::status(
            label,
            "N/A",
            false,
            "Not present in current names.json database",
            "Gracefully disabled so missing patch assets never spawn null models.",
        )
    }
}

fn manifest_anim_btn(
    entry: &eng::ResolvedAnim,
    label: &str,
    impact: &'static str,
    detail: &'static str,
) -> MenuItem {
    if let Some((d, c, _)) = entry.hashes_if_available() {
        MenuItem::action_btn(
            label,
            act(TrainerAction::TriggerFlashmob(d, c)),
            ApplyMode::Action,
            impact,
            detail,
        )
    } else {
        MenuItem::status(
            label,
            "N/A",
            false,
            "Animation clip not present in current names.json",
            "Gracefully disabled on missing patch clips.",
        )
    }
}

fn manifest_cursed_veh_btn(
    entry: &eng::ResolvedHash64,
    preset_id: u8,
    label: &str,
    impact: &'static str,
    detail: &'static str,
) -> MenuItem {
    if entry.available && entry.hash != 0 {
        MenuItem::action_btn(
            label,
            act(TrainerAction::SpawnCursedPreset(preset_id)),
            ApplyMode::Action,
            impact,
            detail,
        )
    } else {
        MenuItem::status(
            label,
            "N/A",
            false,
            "Vehicle hash not found in current names.json",
            "Gracefully disabled on missing vehicle assets.",
        )
    }
}

/// Captures all active persistent trainer toggles, multipliers, world settings, wardrobe fit,
/// Full Body Clothes mode & body sculpting overrides into a `TrainerPreset` snapshot.
pub fn capture_trainer_preset(tr: &TrainerUiState, name: impl Into<String>) -> eng::presets::TrainerPreset {
    let mut morphs: Vec<(u32, f32)> = tr
        .body_morph_values
        .iter()
        .filter(|&(&h, &v)| h != 0 && v.is_finite() && v.abs() >= 0.005)
        .map(|(&h, &v)| (h, v))
        .collect();
    morphs.sort_by_key(|&(h, _)| h);

    eng::presets::TrainerPreset {
        schema_version: 1,
        name: name.into(),
        loop_mask: hook::active_loop_mask() & eng::presets::PERSISTABLE_LOOP_MASK,
        loop_mask_ex: hook::active_loop_mask_ex() & eng::presets::PERSISTABLE_LOOP_EX_MASK,
        player_scale_idx: tr.player_scale_idx.min(PLAYER_SCALES.len() - 1),
        veh_power_idx: tr.veh_power_idx.min(VEH_POWER_MULTS.len() - 1),
        wep_dmg_idx: tr.wep_dmg_idx.min(WEP_DMG_MULTS.len() - 1),
        fun_gun_idx: tr.fun_gun_idx.min(eng::FUN_GUN_MODES.len().saturating_sub(1)),
        veh_warp_in: tr.veh_warp_in,
        veh_keep_prev: tr.veh_keep_prev,
        veh_disable_alarm: tr.veh_disable_alarm,
        spawn_paint_primary_idx: tr.spawn_paint_primary_idx,
        spawn_paint_secondary_idx: tr.spawn_paint_secondary_idx,
        veh_ghost_preview: tr.veh_ghost_preview,
        veh_ice_drift: tr.veh_ice_drift,
        reveal_map: tr.reveal_map,
        clock_hour: tr.clock_hour.rem_euclid(24),
        freeze_clock: tr.freeze_clock,
        weather_idx: tr.weather_idx,
        weather_lock: tr.weather_lock,
        sky_idx: tr.sky_idx.min(eng::SKY_COLOR_PRESETS.len() - 1),
        wind_idx: tr.wind_idx.min(WIND_VALS.len() - 1),
        timescale_idx: tr.timescale_idx.min(TIMESCALE_VALS.len() - 1),
        gravity_idx: tr.gravity_idx.min(GRAVITY_VALS.len() - 1),
        sea_idx: tr.sea_idx.min(SEA_FLOOD_VALS.len() - 1),
        rainbo_traffic: tr.rainbo_traffic,
        rainbo_peds_on: tr.rainbo_peds_on,
        rainbo_outfits_on: tr.rainbo_outfits_on,
        rainbo_sky_on: tr.rainbo_sky_on,
        rainbo_colors_on: tr.rainbo_colors_on,
        burka_style: hook::burka_mode_style(),
        burka_scope: hook::burka_mode_scope(),
        wardrobe_gender_idx: tr.wardrobe_gender_idx.min(WARDROBE_GENDERS.len() - 1),
        wardrobe_live_preview: tr.wardrobe_live_preview,
        wardrobe_smart_fit: tr.wardrobe_smart_fit,
        wardrobe_jacket_layer: tr.wardrobe_jacket_layer,
        body_fat: tr.body_fat,
        body_muscle: tr.body_muscle,
        body_muscle_def: tr.body_muscle_def,
        body_height_cm: tr.body_height_cm.clamp(120, 240),
        body_scale: tr.body_scale,
        body_morphs: morphs,
    }
    .sanitized()
}

/// Applies a saved `TrainerPreset` atomically across BOTH `m0_trainer_engine` (loops, multipliers,
/// and side-effect `MainThreadCmd`s) AND `TrainerUiState`, returning the number of enabled options.
pub fn apply_trainer_preset(tr: &mut TrainerUiState, preset: &eng::presets::TrainerPreset) -> usize {
    let s = preset.sanitized();

    // 1. Sync persistable LOOP_MASK and LOOP_MASK_EX bitflags cleanly without touching ephemeral flags.
    let mut bit = 1u64;
    for _ in 0..64 {
        if (eng::presets::PERSISTABLE_LOOP_MASK & bit) != 0 {
            eng::set_loop(bit, (s.loop_mask & bit) != 0);
        }
        if (eng::presets::PERSISTABLE_LOOP_EX_MASK & bit) != 0 {
            eng::set_loop_ex(bit, (s.loop_mask_ex & bit) != 0);
        }
        bit = bit.wrapping_shl(1);
    }

    let has = |b: u64| (s.loop_mask & b) != 0;
    let has_ex = |b: u64| (s.loop_mask_ex & b) != 0;

    // 2. Player & QoL side-effect commands.
    if has(hook::LOOP_NEVER_WANTED) {
        tr.wanted_level = 0;
        eng::enqueue(MainThreadCmd::ClearWantedIfActive);
    }
    eng::enqueue(MainThreadCmd::SetPedNoRagdoll(has(hook::LOOP_NO_RAGDOLL)));
    eng::enqueue(MainThreadCmd::SetNoHitReactions(has_ex(hook::LOOP_EX_NO_HIT_REACTIONS)));
    eng::enqueue(MainThreadCmd::SetSeatbelt(has(hook::LOOP_SEATBELT)));
    eng::enqueue(MainThreadCmd::SetPlayerInvisible(has(hook::LOOP_INVISIBLE)));
    eng::enqueue(MainThreadCmd::SetIgnoredByAll(has(hook::LOOP_IGNORED_BY_ALL)));
    eng::set_telekinesis_wheel_capture(has_ex(hook::LOOP_EX_TELEKINESIS));
    eng::enqueue(MainThreadCmd::SetDisableVehCamAutoCenter(has_ex(
        hook::LOOP_EX_DISABLE_VEH_CAM_AUTOCENTER,
    )));
    eng::enqueue(MainThreadCmd::SetNoFlightHeightLimit(has_ex(
        hook::LOOP_EX_NO_FLIGHT_HEIGHT_LIMIT,
    )));
    eng::enqueue(MainThreadCmd::SetUnlockCashCaps(has_ex(
        hook::LOOP_EX_UNLOCK_CASH_CAPS,
    )));
    eng::enqueue(MainThreadCmd::SetDisableCloneKey(has_ex(
        hook::LOOP_EX_DISABLE_CLONE_KEY,
    )));
    eng::enqueue(MainThreadCmd::SetDisableVehicleTracker(has_ex(
        hook::LOOP_EX_DISABLE_TRACKER,
    )));

    // 3. Player Scale, Vehicle Power, Weapon Damage & Fun Gun multipliers.
    let prev_scale_idx = tr.player_scale_idx;
    tr.player_scale_idx = s.player_scale_idx.min(PLAYER_SCALES.len() - 1);
    let p_scale = PLAYER_SCALES[tr.player_scale_idx];
    let p_scale_on = (p_scale - 1.0).abs() > 0.01;
    eng::set_loop_ex(hook::LOOP_EX_PLAYER_SCALE, p_scale_on);
    if p_scale_on || prev_scale_idx != tr.player_scale_idx {
        eng::enqueue(MainThreadCmd::SetPlayerScale(p_scale));
    }

    tr.veh_warp_in = s.veh_warp_in;
    tr.veh_keep_prev = s.veh_keep_prev;
    tr.veh_disable_alarm = s.veh_disable_alarm;
    tr.spawn_paint_primary_idx = s.spawn_paint_primary_idx;
    tr.spawn_paint_secondary_idx = s.spawn_paint_secondary_idx;
    tr.veh_ghost_preview = s.veh_ghost_preview;
    if !tr.veh_ghost_preview {
        eng::enqueue(MainThreadCmd::ClearGhostVehiclePreview);
    }
    let prev_ice = tr.veh_ice_drift;
    tr.veh_ice_drift = s.veh_ice_drift;
    if tr.veh_ice_drift || prev_ice {
        eng::enqueue(MainThreadCmd::SetVehicleDriftMode(tr.veh_ice_drift));
        eng::enqueue(MainThreadCmd::SetVehicleGripMult(if tr.veh_ice_drift {
            0.25
        } else {
            1.0
        }));
    }

    eng::enqueue(MainThreadCmd::SetVehicleGodMode(has(hook::LOOP_VEH_GOD)));
    if has(hook::LOOP_VEH_RAINBOW_NEON) {
        eng::enqueue(MainThreadCmd::SetVehicleNeonEnabled(true));
    }
    tr.veh_power_idx = s.veh_power_idx.min(VEH_POWER_MULTS.len() - 1);
    let vp = VEH_POWER_MULTS[tr.veh_power_idx];
    hook::set_veh_power_mult(vp);
    eng::set_loop(hook::LOOP_VEH_POWER, vp > 1.05);

    eng::enqueue(MainThreadCmd::SetWeaponInfAmmo(has(hook::LOOP_INF_AMMO)));
    eng::enqueue(MainThreadCmd::SetWeaponNoReload(has(hook::LOOP_NO_RELOAD)));
    eng::enqueue(MainThreadCmd::SetOneHitKill(has(hook::LOOP_ONE_HIT_KILL)));
    eng::enqueue(MainThreadCmd::SetWeaponNeverDegrade(has(
        hook::LOOP_NO_WEP_DEGRADATION,
    )));
    tr.wep_dmg_idx = s.wep_dmg_idx.min(WEP_DMG_MULTS.len() - 1);
    let wd = WEP_DMG_MULTS[tr.wep_dmg_idx];
    hook::set_weapon_damage_mult(wd);
    eng::set_loop(hook::LOOP_DAMAGE_MULT, wd > 1.05);
    eng::enqueue(MainThreadCmd::SetDamageMult(wd));

    tr.fun_gun_idx = s.fun_gun_idx.min(eng::FUN_GUN_MODES.len().saturating_sub(1));
    hook::set_fun_gun_mode(tr.fun_gun_idx as u32);
    eng::set_loop(hook::LOOP_FUN_GUN, tr.fun_gun_idx != 0);

    // 4. World, Clock, Weather, Sky, Wind, Physics, Density & Rainbomizer.
    let prev_reveal = tr.reveal_map;
    tr.reveal_map = s.reveal_map;
    if tr.reveal_map || prev_reveal {
        eng::enqueue(MainThreadCmd::SetRevealFullMap(tr.reveal_map));
    }
    let prev_freeze_clock = tr.freeze_clock;
    tr.clock_hour = s.clock_hour.rem_euclid(24);
    tr.freeze_clock = s.freeze_clock;
    if tr.freeze_clock {
        eng::enqueue(MainThreadCmd::SetClockTime {
            hour: tr.clock_hour,
            minute: 0,
            second: 0,
        });
        eng::enqueue(MainThreadCmd::SetClockPaused(true));
    } else if prev_freeze_clock {
        eng::enqueue(MainThreadCmd::SetClockPaused(false));
    }
    let prev_wlock = tr.weather_lock;
    tr.weather_idx = s.weather_idx;
    tr.weather_lock = s.weather_lock;
    if tr.weather_lock || prev_wlock {
        let weathers = eng::weathers();
        let id = weathers
            .get(tr.weather_idx)
            .map(|w| w.id)
            .unwrap_or(tr.weather_idx as i32);
        eng::enqueue(MainThreadCmd::ForceWeather {
            prev: id,
            next: id,
            interp: 0.0,
            lock: tr.weather_lock,
        });
    }
    let prev_sky = tr.sky_idx;
    tr.sky_idx = s.sky_idx.min(eng::SKY_COLOR_PRESETS.len() - 1);
    if tr.sky_idx != 0 || prev_sky != 0 {
        match eng::SKY_COLOR_PRESETS[tr.sky_idx].1 {
            Some(c) => {
                eng::enqueue(MainThreadCmd::SetSkyColor {
                    enabled: true,
                    rgb: c,
                });
            }
            None => {
                eng::enqueue(MainThreadCmd::SetSkyColor {
                    enabled: false,
                    rgb: [1.0, 1.0, 1.0],
                });
            }
        }
    }
    let prev_wind = tr.wind_idx;
    tr.wind_idx = s.wind_idx.min(WIND_VALS.len() - 1);
    if tr.wind_idx != 0 || prev_wind != 0 {
        eng::enqueue(MainThreadCmd::SetWindSpeed(WIND_VALS[tr.wind_idx].1));
    }
    let prev_ts = tr.timescale_idx;
    tr.timescale_idx = s.timescale_idx.min(TIMESCALE_VALS.len() - 1);
    if tr.timescale_idx != 0 || prev_ts != 0 {
        eng::enqueue(MainThreadCmd::SetTimeScale(TIMESCALE_VALS[tr.timescale_idx].1));
    }
    let prev_grav = tr.gravity_idx;
    tr.gravity_idx = s.gravity_idx.min(GRAVITY_VALS.len() - 1);
    if tr.gravity_idx != 0 || prev_grav != 0 {
        eng::enqueue(MainThreadCmd::SetWorldGravity(GRAVITY_VALS[tr.gravity_idx].1));
    }
    let prev_sea = tr.sea_idx;
    tr.sea_idx = s.sea_idx.min(SEA_FLOOD_VALS.len() - 1);
    if tr.sea_idx != 0 || prev_sea != 0 {
        match SEA_FLOOD_VALS[tr.sea_idx].1 {
            Some(off) => {
                eng::enqueue(MainThreadCmd::SetSeaLevelOffset(off));
            }
            None => {
                eng::enqueue(MainThreadCmd::ResetWaterAndSeaLevel);
            }
        }
    }
    if !has_ex(hook::LOOP_EX_DISABLE_TRAFFIC) {
        eng::enqueue(MainThreadCmd::SetVehDensity(1.0));
    }
    if !has_ex(hook::LOOP_EX_DISABLE_NPCS) {
        eng::enqueue(MainThreadCmd::SetPedDensity(1.0));
    }

    let prev_rt = tr.rainbo_traffic || tr.rainbo_colors_on;
    tr.rainbo_traffic = s.rainbo_traffic;
    tr.rainbo_colors_on = s.rainbo_colors_on;
    let want_rt = tr.rainbo_traffic || tr.rainbo_colors_on;
    if want_rt || prev_rt {
        eng::enqueue(MainThreadCmd::SetRainbomizerTraffic {
            enabled: want_rt,
            include_all: true,
        });
        eng::enqueue(MainThreadCmd::SetRainbomizerTrafficColors(want_rt));
    }
    let prev_rp = tr.rainbo_peds_on;
    tr.rainbo_peds_on = s.rainbo_peds_on;
    if tr.rainbo_peds_on || prev_rp {
        eng::enqueue(MainThreadCmd::SetRainbomizerPeds {
            enabled: tr.rainbo_peds_on,
            include_animals: true,
        });
    }
    let prev_ro = tr.rainbo_outfits_on;
    tr.rainbo_outfits_on = s.rainbo_outfits_on;
    if tr.rainbo_outfits_on || prev_ro {
        eng::enqueue(MainThreadCmd::SetRainbomizerNpcOutfits(tr.rainbo_outfits_on));
    }
    let prev_rs = tr.rainbo_sky_on;
    tr.rainbo_sky_on = s.rainbo_sky_on;
    if tr.rainbo_sky_on || prev_rs {
        eng::enqueue(MainThreadCmd::SetRainbomizerSky(tr.rainbo_sky_on));
    }

    // 5. Full Body Clothes Mod & Wardrobe Smart-Fit settings.
    hook::set_burka_mode_style(s.burka_style);
    hook::set_burka_mode_scope(s.burka_scope);
    if has_ex(hook::LOOP_EX_BURKA_MODE) {
        eng::set_loop_ex(hook::LOOP_EX_STRIP_WORLD_NPCS, false);
        eng::enqueue(MainThreadCmd::ApplyBurkaModeNow);
    }
    tr.wardrobe_gender_idx = s.wardrobe_gender_idx.min(WARDROBE_GENDERS.len() - 1);
    tr.wardrobe_live_preview = s.wardrobe_live_preview;
    tr.wardrobe_smart_fit = s.wardrobe_smart_fit;
    tr.wardrobe_jacket_layer = s.wardrobe_jacket_layer;
    let allow_cross = wardrobe_gender_allows_cross(WARDROBE_GENDERS[tr.wardrobe_gender_idx].1);
    hook::set_wardrobe_fit_settings(tr.wardrobe_smart_fit, tr.wardrobe_jacket_layer, allow_cross);
    eng::enqueue(MainThreadCmd::SetWardrobeFitSettings {
        smart_fit: tr.wardrobe_smart_fit,
        jacket_layer_over_top: tr.wardrobe_jacket_layer,
        allow_cross_gender: allow_cross,
    });

    // 6. Physique & granular body morphs (only touched when the preset saved custom body edits!).
    if s.has_custom_physique() {
        tr.body_fat = s.body_fat;
        tr.body_muscle = s.body_muscle;
        tr.body_muscle_def = s.body_muscle_def;
        tr.body_height_cm = s.body_height_cm.clamp(120, 240);
        tr.body_scale = s.body_scale;
        tr.body_morph_values.clear();
        for &(h, v) in &s.body_morphs {
            tr.body_morph_values.insert(h, v);
        }
        eng::enqueue(MainThreadCmd::ResetAllGranularBodyMorphs { nearest_npc: false });
        eng::enqueue(MainThreadCmd::ApplyBodyFatMuscle {
            fat: tr.body_fat,
            muscle: tr.body_muscle,
        });
        if tr.body_muscle_def > 0.005 {
            eng::enqueue(MainThreadCmd::SetBodyMuscleDefinition(tr.body_muscle_def));
        }
        eng::enqueue(MainThreadCmd::ApplyPedHeightCm(u32::from(tr.body_height_cm)));
        if let Some(sc) =
            eng::custom_chars::effective_override_scale(tr.body_height_cm, tr.body_scale)
        {
            eng::enqueue(MainThreadCmd::SetPlayerScale(sc));
        }
        for &(expr_hash, value) in &s.body_morphs {
            eng::enqueue(MainThreadCmd::SetGranularBodyMorph {
                expr_hash,
                value,
                nearest_npc: false,
            });
        }
    }

    s.active_toggle_count()
}

/// Counts every currently active trainer mod, loop, character swap, animal morph, world override,
/// Rainbomizer switch, or body morph/height modification so `[F4] -> Reset All Mods` displays an
/// exact live status badge.
pub fn total_active_mods_count(tr: &TrainerUiState) -> usize {
    let mut n = (hook::active_loop_mask().count_ones() + hook::active_loop_mask_ex().count_ones()) as usize;
    if eng::protag_swap::has_active_swap() {
        n += 1;
    }
    if hook::wave3_status().is_animal_player {
        n += 1;
    }
    if tr.fun_gun_idx != 0 {
        n += 1;
    }
    if tr.freeze_clock {
        n += 1;
    }
    if tr.weather_lock {
        n += 1;
    }
    if tr.sky_idx != 0 {
        n += 1;
    }
    if tr.wind_idx != 0 {
        n += 1;
    }
    if tr.timescale_idx != 0 {
        n += 1;
    }
    if tr.gravity_idx != 0 {
        n += 1;
    }
    if tr.sea_idx != 0 {
        n += 1;
    }
    if tr.reveal_map {
        n += 1;
    }
    if tr.rainbo_traffic {
        n += 1;
    }
    if tr.rainbo_peds_on {
        n += 1;
    }
    if tr.rainbo_outfits_on {
        n += 1;
    }
    if tr.rainbo_sky_on {
        n += 1;
    }
    if tr.rainbo_colors_on {
        n += 1;
    }
    if tr.veh_ice_drift {
        n += 1;
    }
    if tr.nightvision_on {
        n += 1;
    }
    if tr.thermal_on {
        n += 1;
    }
    if tr.wave_survival_on {
        n += 1;
    }
    if tr.freak_body_idx != 0 {
        n += 1;
    }
    if tr.walk_style_idx != 0 {
        n += 1;
    }
    if tr.body_fat.abs() > 0.01
        || tr.body_muscle.abs() > 0.01
        || tr.body_muscle_def.abs() > 0.01
        || tr.body_height_cm != 180
        || (tr.body_scale - 1.0).abs() > 0.01
        || !tr.body_morph_values.is_empty()
    {
        n += 1;
    }
    n
}

fn reset_trainer_ui_body_fields(tr: &mut TrainerUiState) {
    tr.player_scale_idx = 2;
    tr.freak_body_idx = 0;
    tr.body_shape_idx = 0;
    tr.body_fat = 0.0;
    tr.body_muscle = 0.0;
    tr.body_muscle_def = 0.0;
    tr.body_height_cm = 180;
    tr.body_scale = 1.0;
    tr.body_gym_idx = 0;
    tr.body_morph_values.clear();
}

pub fn build_trainer_items(
    sub: SubmenuId,
    tr: &TrainerUiState,
    lang: crate::config::Language,
) -> Vec<MenuItem> {
    let st = eng::status();

    match sub {
        SubmenuId::TrainerHome => {
            let p_on = player_active_count();
            let v_on = vehicle_active_count();
            let w_on = weapon_active_count();
            let cash_cap = eng::is_loop_ex(hook::LOOP_EX_UNLOCK_CASH_CAPS);
            let auto_slot = eng::trainer_autoload_slot();
            let preset_sums = eng::trainer_preset_summaries();
            let saved_preset_cnt = preset_sums.iter().filter(|s| s.is_some()).count();

            let item_player = if p_on > 0 {
                MenuItem::submenu_badge(
                    "Player & Powers",
                    SubmenuId::TrainerPlayer,
                    format!("{p_on} ON"),
                    true,
                    ApplyMode::LiveInstant,
                    "God Mode, Wanted, Super Run/Jump, No-Clip, Telekinesis",
                    "Invincibility, movement powers, survival flags, and camera comfort.",
                )
            } else {
                MenuItem::submenu(
                    "Player & Powers",
                    SubmenuId::TrainerPlayer,
                    ApplyMode::LiveInstant,
                    "God Mode, Wanted, Super Run/Jump, No-Clip, Telekinesis",
                    "Invincibility, movement powers, survival flags, and camera comfort.",
                )
            };

            let w6 = hook::wave6_status();
            let profile_locked = eng::is_loop_ex(hook::LOOP_EX_LOCK_TEMPERAMENT)
                || eng::is_loop_ex(hook::LOOP_EX_LOCK_RELATIONSHIP);
            let profile_badge = if profile_locked {
                "LOCKED".to_owned()
            } else if w6.rel_mgr_valid && (0..=4).contains(&w6.temp_active_hud) {
                criminal_profile_tier_name(w6.temp_active_hud).to_ascii_uppercase()
            } else {
                "LIVE".to_owned()
            };
            let item_profile = MenuItem::submenu_badge(
                "Criminal Profile & Relationship",
                SubmenuId::TrainerProfile,
                profile_badge,
                profile_locked || w6.rel_mgr_valid,
                ApplyMode::LiveInstant,
                "Reset or lock to Professional, pick a tier (Psycho -> Professional) + Jason & Lucia bond",
                "Live save-persisted Criminal Profile (Temperament) & Relationship tier editor + locks.",
            );

            let item_protag = if let Some(badge) = eng::protag_swap::summary_badge() {
                MenuItem::submenu_badge(
                    "Protagonist Swap",
                    SubmenuId::TrainerProtagSwap,
                    badge,
                    !eng::protag_swap::restore(),
                    ApplyMode::LiveInstant,
                    "Play as 312+ story characters, Vicki Base Skin, Lucia/Jason swap & more",
                    "Alpha 2.0 swap engine w/ 312+ story cast, Base Skin composer & glitch shield.",
                )
            } else {
                MenuItem::submenu_badge(
                    "Protagonist Swap",
                    SubmenuId::TrainerProtagSwap,
                    "ALPHA 2.0",
                    eng::protag_swap::is_installed(),
                    ApplyMode::LiveInstant,
                    "Play as 312+ story characters, Vicki Base Skin, Lucia/Jason swap & more",
                    "Alpha 2.0 swap engine w/ 312+ story cast, Base Skin composer & glitch shield.",
                )
            };

            let w3 = hook::wave3_status();
            let animal_count = collect_animal_catalog().len();
            let item_animals = MenuItem::submenu_badge(
                "Play As Animals",
                SubmenuId::TrainerAnimals,
                if w3.is_animal_player {
                    "ANIMAL".into()
                } else if animal_count > 0 {
                    format!("{animal_count}")
                } else {
                    "MORPH".into()
                },
                w3.is_animal_player,
                ApplyMode::LiveInstant,
                "Transform into Bengal Tiger, Panthers, Alligators, Sharks, Dogs & Eagles",
                "Smooth camera controls, Sprint [Shift/A], Jump [Space/X], Bite [F/LMB] & live wildlife photos.",
            );

            let (pr_badge, pr_ok) = if auto_slot > 0 {
                (format!("AUTO #{auto_slot}"), true)
            } else if saved_preset_cnt > 0 {
                (format!("{saved_preset_cnt} SAVED"), true)
            } else {
                ("5 SLOTS".into(), false)
            };
            let item_presets = MenuItem::submenu_badge(
                "Trainer Presets & Auto-Load",
                SubmenuId::TrainerPresets,
                pr_badge,
                pr_ok,
                ApplyMode::Action,
                "Save all active trainer toggles into 5 slots & Auto-Load on game launch!",
                "Never manually re-toggle God Mode, Never Wanted, Inf Ammo, Veh God, etc. every launch.",
            );

            let (goofy_badge, goofy_ok) = goofy_active_badge();
            let item_goofy = MenuItem::submenu_badge(
                "Goofy & Shady Mods",
                SubmenuId::TrainerGoofyHub,
                goofy_badge,
                goofy_ok,
                ApplyMode::LiveInstant,
                "M0 Chaos Roulette, Florida Man, Cursed Rides, Trips, Flashmobs & Whale Drops",
                "6-pillar M0 Chaos sandbox w/ EffectChannel arbitrator & Ctrl+F4/F5/F6 chords.",
            );

            let (w_badge, w_ok) = wardrobe_summary_badge();
            let item_wardrobe = MenuItem::submenu_badge(
                "Wardrobe & Body Studio",
                SubmenuId::TrainerWardrobeHub,
                w_badge,
                w_ok,
                ApplyMode::LiveInstant,
                "9,987 Clothes, Hair/Beards, 353 Outfits, 1,458 Tattoos, 27 Body Morphs & Saves",
                "Full clothing manager + live body sculptor with saved JSON outfits & NPC styling.",
            );

            let groom_cnt = eng::names::wardrobe_items_filtered("all", true).len();
            let item_grooming = MenuItem::submenu_badge(
                "Hair & Barber Salon (Live Preview)",
                SubmenuId::TrainerGroomingStudio,
                if groom_cnt > 0 {
                    format!("{groom_cnt}")
                } else {
                    "SALON".to_owned()
                },
                groom_cnt > 0,
                ApplyMode::LiveInstant,
                "All 593 Hairstyles, 322 Dyes, Beards & Mustaches with live 3D hover preview",
                "Works on normal & swapped characters plus Nearest NPC — zero auto-haircut fight!",
            );

            let item_money = if cash_cap {
                MenuItem::submenu_badge(
                    "Money & Cash",
                    SubmenuId::TrainerMoney,
                    "$100M CAP",
                    true,
                    ApplyMode::LiveInstant,
                    "Pocket, BuckMe/ATM, Safe Stash + BuckMe-safe $100M cap",
                    "Add, subtract, or zero Story Mode cash safely without breaking BuckMe or saves.",
                )
            } else {
                MenuItem::submenu(
                    "Money & Cash",
                    SubmenuId::TrainerMoney,
                    ApplyMode::LiveInstant,
                    "Pocket, BuckMe/ATM, Safe Stash + BuckMe-safe $100M cap",
                    "Add, subtract, or zero Story Mode cash safely without breaking BuckMe or saves.",
                )
            };

            let item_vehicles = MenuItem::submenu_badge(
                "Vehicle Spawner",
                SubmenuId::TrainerVehicles,
                if st.vehicle_count > 0 {
                    format!("{}", st.vehicle_count)
                } else {
                    "LIVE".into()
                },
                st.vehicle_count > 0,
                ApplyMode::Action,
                "Spawn any GTA VI vehicle by class directly in front of you",
                "Auto-scans live game vehicle pool with class filters and auto-warp.",
            );

            let item_customs = if v_on > 0 {
                MenuItem::submenu_badge(
                    "Vehicle Customs",
                    SubmenuId::TrainerVehicleCustoms,
                    format!("{v_on} ON"),
                    true,
                    ApplyMode::LiveInstant,
                    "Repair, Max Upgrade, God Mode, Nitro, Fly, Paint & Neon",
                    "Tune, paint, repair, and supercharge your current ride live.",
                )
            } else {
                MenuItem::submenu(
                    "Vehicle Customs",
                    SubmenuId::TrainerVehicleCustoms,
                    ApplyMode::LiveInstant,
                    "Repair, Max Upgrade, God Mode, Nitro, Fly, Paint & Neon",
                    "Tune, paint, repair, and supercharge your current ride live.",
                )
            };

            let item_weapons = if w_on > 0 {
                MenuItem::submenu_badge(
                    "Weapons & Fun Guns",
                    SubmenuId::TrainerWeapons,
                    format!("{w_on} ON"),
                    true,
                    ApplyMode::LiveInstant,
                    "Weapon Selector, Give All, Infinite Ammo, Explosive Rounds & 21 Fun Guns",
                    "Browse & equip any GTA VI weapon with live 2D armory previews + combat mods.",
                )
            } else {
                MenuItem::submenu_badge(
                    "Weapons & Fun Guns",
                    SubmenuId::TrainerWeapons,
                    if st.weapon_count > 0 {
                        format!("{}", st.weapon_count)
                    } else {
                        "ARMORY".into()
                    },
                    st.weapon_count > 0,
                    ApplyMode::LiveInstant,
                    "Weapon Selector, Give All, Infinite Ammo, Explosive Rounds & 21 Fun Guns",
                    "Browse & equip any GTA VI weapon with live 2D armory previews + combat mods.",
                )
            };

            let item_teleport = MenuItem::submenu_badge(
                "Teleport & FreeCam",
                SubmenuId::TrainerTeleport,
                format!("{}", st.location_count),
                st.location_count > 0,
                ApplyMode::Action,
                "Waypoint TP [F6], FreeCam, Reveal Map & World Atlas",
                "Instant map waypoint warp, custom bookmarks, and verified landmarks.",
            );

            let item_world = MenuItem::submenu(
                "World, Time & Weather",
                SubmenuId::TrainerWorld,
                ApplyMode::LiveInstant,
                "Clock, Weather, Sky Tint, Wind, Gravity, Flood & Chaos",
                "Control atmosphere, time-scale, sea level, traffic, and world state.",
            );

            let item_picture = MenuItem::submenu_badge(
                "Picture & Visual Settings",
                SubmenuId::TrainerPicture,
                "LIVE",
                true,
                ApplyMode::LiveInstant,
                "No Blur, Sharpening, De-Haze, Brightness, Contrast, Vibrance & Anti-Vignette",
                "Real-time DX12 visual studio (SDR/HDR10) with live Before/After split — works on Darner, Victory, Foxhunter, Vodka & Larp!",
            );

            let item_peds = MenuItem::submenu(
                "Bodyguards & NPCs",
                SubmenuId::TrainerPeds,
                ApplyMode::Action,
                "Armed Bodyguards, Ped Spawner, Shockwave & Zombies",
                "Spawn loyal armed guards, crowd chaos, or any live ped model.",
            );

            let item_status = MenuItem::submenu_badge(
                "Engine & Hook Status",
                SubmenuId::TrainerStatus,
                if st.attached { "LIVE" } else { "WAIT" },
                st.attached,
                ApplyMode::Info,
                "RVA schema, main-thread tick health & hot-reload",
                format!("{} — Protagonist Swap built-in.", st.status_note),
            );

            let item_heal = MenuItem::action_btn(
                "Heal Player & Repair Vehicle",
                act(TrainerAction::HealAndRepairAll),
                ApplyMode::Action,
                "Full health, stamina cores, armor & spotless vehicle",
                "Instantly restores player and washes/repairs your current vehicle.",
            );
            let item_clear_wanted = MenuItem::action_btn(
                "Clear Wanted Level",
                act(TrainerAction::ClearWantedNow),
                ApplyMode::Action,
                "Drops active police stars and wipes pursuit heat",
                "Zero impact on world interaction prompts when stars are already 0.",
            );
            let active_total = total_active_mods_count(tr);
            let item_reset = MenuItem::value(
                "Reset All Mods",
                if active_total > 0 {
                    format!("{active_total} ACTIVE")
                } else {
                    "VANILLA".into()
                },
                act(TrainerAction::ResetAllVanilla),
                ApplyMode::Action,
                "Resets EVERY mod: swaps, Arthur/fursuits, body morphs, loops, chaos, world & dances",
                "1-click full restore to stock GTA VI: disables all loops, reverts Protagonist/Custom/Animal swaps, restores vanilla outfit & zeroes all 27 body morphs + height.",
            );

            match tr.home_tab {
                1 => vec![
                    item_player,
                    item_wardrobe,
                    item_grooming,
                    item_protag,
                    item_animals,
                    item_profile,
                    item_money,
                    MenuItem::divider("QUICK ACTIONS"),
                    item_heal,
                    item_clear_wanted,
                ],
                2 => {
                    let reg = eng::registered_vehicles_snapshot();
                    let armory = collect_weapon_armory_entries();
                    vec![
                        item_vehicles,
                        item_customs,
                        MenuItem::submenu(
                            "Customize This Car",
                            SubmenuId::TrainerVehicleCustomize,
                            ApplyMode::LiveInstant,
                            "Every paint, trim, wheel & body part on your current vehicle",
                            "Direct shortcut to the live garage studio for the car you are driving.",
                        ),
                        MenuItem::submenu_badge(
                            "My Registered Vehicles",
                            SubmenuId::TrainerRegisteredVehicles,
                            if reg.entries.is_empty() {
                                "EMPTY".into()
                            } else {
                                format!("{} SAVED", reg.entries.len())
                            },
                            !reg.entries.is_empty(),
                            ApplyMode::LiveInstant,
                            "Register any car, bike, boat, heli or plane as yours and summon anytime",
                            "Direct shortcut to your saved personal garage across launches.",
                        ),
                        item_weapons,
                        MenuItem::submenu_badge(
                            "Weapon Selector (Armory)",
                            SubmenuId::TrainerWeaponArmory,
                            if !armory.is_empty() {
                                format!("{}", armory.len())
                            } else {
                                "EQUIP".into()
                            },
                            !armory.is_empty(),
                            ApplyMode::Action,
                            "Browse by category & instantly equip any weapon with live 2D preview",
                            "Direct shortcut to the full GTA VI weapon armory.",
                        ),
                        MenuItem::divider("QUICK ACTIONS"),
                        item_heal,
                    ]
                }
                3 => vec![
                    item_teleport,
                    item_world,
                    item_peds,
                    item_goofy,
                    item_picture,
                    item_presets,
                    item_status,
                    MenuItem::divider("QUICK ACTIONS"),
                    item_reset,
                ],
                _ => vec![
                    item_player,
                    item_wardrobe,
                    item_grooming,
                    item_protag,
                    item_animals,
                    item_profile,
                    item_money,
                    MenuItem::divider("VEHICLES & ARSENAL"),
                    item_vehicles,
                    item_customs,
                    item_weapons,
                    MenuItem::divider("WORLD, MAP & VISUALS"),
                    item_teleport,
                    item_world,
                    item_peds,
                    item_picture,
                    MenuItem::divider("CHAOS, PRESETS & SYSTEM"),
                    item_goofy,
                    item_presets,
                    item_status,
                    MenuItem::divider("QUICK ACTIONS"),
                    item_heal,
                    item_clear_wanted,
                    item_reset,
                ],
            }
        }

        SubmenuId::TrainerPresets => {
            let auto_slot = eng::trainer_autoload_slot();
            let summaries = eng::trainer_preset_summaries();
            let cur_snap = capture_trainer_preset(tr, "Current");
            let cur_on = cur_snap.active_toggle_count();
            let auto_lbl = if auto_slot == 0 {
                "OFF".to_owned()
            } else if let Some(ref s) = summaries[(auto_slot - 1) as usize] {
                format!("Slot #{auto_slot} ({} ON)", s.active_count)
            } else {
                format!("Slot #{auto_slot} (Empty)")
            };

            let mut rows = vec![
                MenuItem::status(
                    "Active Trainer Toggles",
                    format!(
                        "{cur_on} ON  •  AUTO: {}",
                        if auto_slot == 0 {
                            "OFF".to_owned()
                        } else {
                            format!("#{auto_slot}")
                        }
                    ),
                    cur_on > 0 || auto_slot > 0,
                    "Saves Player, Vehicle, Weapon, World, Chase & Lioness & Physique settings",
                    format!(
                        "Currently active: {} • Stored in M0ModMenu\\trainer\\Presets\\.",
                        cur_snap.preview_tags()
                    ),
                ),
                MenuItem::value(
                    "Auto-Load on Game Launch",
                    auto_lbl,
                    act(TrainerAction::CycleTrainerAutoloadSlot),
                    ApplyMode::LiveInstant,
                    "Automatically applies the chosen slot once you load into the world!",
                    "Runs automatically even if HUD is off or you never open F4 — excludes unsafe traps like FreeCam.",
                ),
                MenuItem::action_btn(
                    "Quick-Save & Auto-Load on Launch (Slot #1)",
                    act(TrainerAction::QuickSaveAutoloadSlot1),
                    ApplyMode::Action,
                    "1-click: saves all active trainer options -> Slot #1 & enables Auto-Load!",
                    format!("Captures all {cur_on} active option(s) into Slot #1 — toggle your favorites once, press Enter here, done forever."),
                ),
                MenuItem::divider("LOAD SAVED TRAINER PRESET (5 SLOTS)"),
            ];

            for i in 0..eng::presets::TRAINER_PRESET_SLOTS {
                let slot = (i + 1) as u8;
                let is_auto = auto_slot == slot;
                match &summaries[i] {
                    Some(sum) => {
                        let badge = if is_auto {
                            format!("{} ON • AUTO", sum.active_count)
                        } else {
                            format!("{} ON • Click/Enter", sum.active_count)
                        };
                        rows.push(MenuItem::value(
                            &format!("Load Preset Slot #{slot}"),
                            badge,
                            act(TrainerAction::LoadTrainerPresetSlot(slot)),
                            ApplyMode::Action,
                            "Click / Enter to apply saved toggles • Press Left 2x to delete slot",
                            format!("Saved: {} • File: Presets\\slot_{slot}.json", sum.preview),
                        ));
                    }
                    None => {
                        rows.push(MenuItem::value(
                            &format!("Load Preset Slot #{slot}"),
                            "EMPTY",
                            act(TrainerAction::LoadTrainerPresetSlot(slot)),
                            ApplyMode::Action,
                            "No preset saved in this slot yet — save below first",
                            format!("Use 'Save Current -> Slot #{slot}' below to store your toggles."),
                        ));
                    }
                }
            }

            rows.push(MenuItem::divider("SAVE CURRENT SETTINGS TO SLOT"));
            for i in 0..eng::presets::TRAINER_PRESET_SLOTS {
                let slot = (i + 1) as u8;
                let overwrite_hint = if summaries[i].is_some() {
                    "Overwrite"
                } else {
                    "Empty"
                };
                rows.push(MenuItem::value(
                    &format!("Save Current Settings -> Slot #{slot}"),
                    format!("{cur_on} ON • {overwrite_hint}"),
                    act(TrainerAction::SaveTrainerPresetSlot(slot)),
                    ApplyMode::Action,
                    "Snapshots all active Player, Vehicle, Weapon, World & QoL toggles to disk",
                    format!("Writes M0ModMenu\\trainer\\Presets\\slot_{slot}.json (survives restarts & updates)."),
                ));
            }

            rows.push(MenuItem::divider("BUILT-IN STARTER PRESETS"));
            rows.push(MenuItem::action_btn(
                "Immortal Free-Roam Pack (17 QoL Toggles)",
                act(TrainerAction::ApplyImmortalFreeroamPreset),
                ApplyMode::Action,
                "God Mode, Never Wanted, Inf Stamina/Ammo/Fuel, No Reload/Ragdoll, Veh God & Auto-Repair",
                "Also enables Seatbelt, No Cam Auto-Center, No Cinematic Slow-Mo & $100M Cash Cap — save to Slot #1 after!",
            ));
            rows
        }

        SubmenuId::TrainerPlayer => {
            let scale_idx = tr.player_scale_idx.min(PLAYER_SCALES.len() - 1);
            let scale = PLAYER_SCALES[scale_idx];
            let wanted_idx = (tr.wanted_level.clamp(0, 6)) as usize;
            match tr.player_tab {
                1 => vec![
                    MenuItem::toggle(
                        "Super Run",
                        eng::is_loop(hook::LOOP_SUPER_RUN),
                        act(TrainerAction::ToggleSuperRun),
                        ApplyMode::LiveInstant,
                        "High-speed sprint multiplier on foot",
                        "Sprint across Leonida effortlessly while holding Shift / A.",
                    ),
                    MenuItem::toggle(
                        "Super Jump",
                        eng::is_loop(hook::LOOP_SUPER_JUMP),
                        act(TrainerAction::ToggleSuperJump),
                        ApplyMode::LiveInstant,
                        "Launch onto rooftops in a single leap",
                        "Tap Jump stationary for rooftops; Move/Sprint + Jump launches Long Jumps.",
                    ),
                    MenuItem::toggle(
                        "Super Swim",
                        eng::is_loop(hook::LOOP_SUPER_SWIM),
                        act(TrainerAction::ToggleSuperSwim),
                        ApplyMode::LiveInstant,
                        "Fast turbo swimming through bays & canals",
                        "Boosts underwater and surface swim velocity.",
                    ),
                    MenuItem::toggle(
                        "Super Punch",
                        eng::is_loop_ex(hook::LOOP_EX_SUPER_PUNCH),
                        act(TrainerAction::ToggleSuperPunch),
                        ApplyMode::LiveInstant,
                        "Sends enemies & cars flying on melee impact",
                        "High-impulse knockback applied cleanly to struck targets.",
                    ),
                    MenuItem::toggle(
                        "Telekinesis (Aim + Wheel)",
                        eng::is_loop_ex(hook::LOOP_EX_TELEKINESIS),
                        act(TrainerAction::ToggleTelekinesis),
                        ApplyMode::LiveInstant,
                        "Grab aimed objects/cars and push/pull with Mouse Wheel",
                        "Mouse wheel adjusts hold distance smoothly while menu is closed.",
                    ),
                    MenuItem::action_btn(
                        "Hulk Ground Slam",
                        act(TrainerAction::HulkGroundSlam),
                        ApplyMode::Action,
                        "Shockwave slam launching nearby vehicles & NPCs",
                        "Triggers an immediate radial kinetic blast around the player.",
                    ),
                    MenuItem::divider("STEALTH"),
                    MenuItem::toggle(
                        "Invisible Player",
                        eng::is_loop(hook::LOOP_INVISIBLE),
                        act(TrainerAction::ToggleInvisible),
                        ApplyMode::LiveInstant,
                        "Makes your character model invisible",
                        "Useful for clean world screenshots and stealth mischief.",
                    ),
                    MenuItem::toggle(
                        "Ignored by Police & NPCs",
                        eng::is_loop(hook::LOOP_IGNORED_BY_ALL),
                        act(TrainerAction::ToggleIgnoredByAll),
                        ApplyMode::LiveInstant,
                        "Hostiles and cops completely ignore your presence",
                        "Walk through restricted bases and gang turf undisturbed.",
                    ),
                ],
                2 => vec![
                    MenuItem::toggle(
                        "Infinite Stamina",
                        eng::is_loop(hook::LOOP_INF_STAMINA),
                        act(TrainerAction::ToggleInfStamina),
                        ApplyMode::LiveInstant,
                        "Sprint and swim forever without fatigue",
                        "Continuously refills stamina bar on the main game tick.",
                    ),
                    MenuItem::toggle(
                        "Infinite Focus",
                        eng::is_loop_ex(hook::LOOP_EX_EAGLE_EYE),
                        act(TrainerAction::ToggleInfiniteFocus),
                        ApplyMode::LiveInstant,
                        "Special ability & focus bar stay locked at 100%",
                        "Refills focus cores & bar every 4 ticks with zero health, armor, or RPG stat side effects.",
                    ),
                    MenuItem::toggle(
                        "Never Drown",
                        eng::is_loop(hook::LOOP_NEVER_DROWN),
                        act(TrainerAction::ToggleNeverDrown),
                        ApplyMode::LiveInstant,
                        "Unlimited underwater oxygen capacity",
                        "Explore sunken wrecks and deep bays without losing breath.",
                    ),
                    MenuItem::toggle(
                        "No Ragdoll",
                        eng::is_loop(hook::LOOP_NO_RAGDOLL),
                        act(TrainerAction::ToggleNoRagdoll),
                        ApplyMode::LiveInstant,
                        "Stay standing through crashes & knockdowns",
                        "Prevents stumbling or flying off ledges during chaos.",
                    ),
                    MenuItem::toggle(
                        "Unflinchable (No Hit React)",
                        eng::is_loop_ex(hook::LOOP_EX_NO_HIT_REACTIONS),
                        act(TrainerAction::ToggleUnflinchable),
                        ApplyMode::LiveInstant,
                        "Zero stagger from bullets, melee, or blasts",
                        "Sets verified ped config flags so animations never interrupt.",
                    ),
                    MenuItem::toggle(
                        "Seatbelt & Bike Grip",
                        eng::is_loop(hook::LOOP_SEATBELT),
                        act(TrainerAction::ToggleSeatbelt),
                        ApplyMode::LiveInstant,
                        "Never eject through windshields or off bikes",
                        "Keeps you locked safely inside vehicles during high-speed impacts.",
                    ),
                ],
                3 => vec![
                    MenuItem::segmented(
                        "Player Scale",
                        format!("{:.2}x", scale),
                        scale_idx,
                        PLAYER_SCALES.len(),
                        act(TrainerAction::CyclePlayerScale),
                        ApplyMode::LiveInstant,
                        "Resize character height live (0.50x to 2.00x)",
                        "Set back to 1.00x anytime to restore normal proportions.",
                    ),
                    MenuItem::toggle(
                        "Disable Veh Cam Auto-Center",
                        eng::is_loop_ex(hook::LOOP_EX_DISABLE_VEH_CAM_AUTOCENTER),
                        act(TrainerAction::ToggleNoVehAutoCenter),
                        ApplyMode::LiveInstant,
                        "Stops driving camera from snapping behind your car",
                        "Native engine toggle — leaves on-foot camera untouched.",
                    ),
                    MenuItem::toggle(
                        "Disable Cinematic Slow-Mo",
                        eng::is_loop_ex(hook::LOOP_EX_NO_CINEMATIC_SLOWMO),
                        act(TrainerAction::ToggleNoCinematicSlowMo),
                        ApplyMode::LiveInstant,
                        "Keeps full real-time speed during kills & stunts",
                        "Prevents sudden slowdown cameras during action sequences.",
                    ),
                    MenuItem::divider("APPEARANCE"),
                    MenuItem::submenu_badge(
                        "Body Modification & Sculptor",
                        SubmenuId::TrainerBodyStudio,
                        format!("{} AXES", eng::names::wave6_stats().0),
                        eng::names::wave6_stats().0 > 0,
                        ApplyMode::LiveInstant,
                        "16 Official Body Shapes, Fat/Muscle/Height/Scale sliders & 27 Granular Morphs",
                        "Direct shortcut to the body sculptor studio.",
                    ),
                    MenuItem::submenu_badge(
                        "Hair & Barber Salon (Live Preview)",
                        SubmenuId::TrainerGroomingStudio,
                        "SALON",
                        true,
                        ApplyMode::LiveInstant,
                        "All 593 Hairstyles, 322 Dyes, Beards & Mustaches with live 3D hover preview",
                        "Direct shortcut to the salon studio.",
                    ),
                ],
                _ => vec![
                    MenuItem::toggle(
                        "God Mode (Invincible)",
                        eng::is_loop(hook::LOOP_PLAYER_GOD),
                        act(TrainerAction::ToggleGodMode),
                        ApplyMode::LiveInstant,
                        "Full damage immunity + auto health floor",
                        "Keeps you alive through explosions, falls, and police shootouts.",
                    ),
                    MenuItem::action_btn(
                        "Replenish Health & Cores",
                        act(TrainerAction::ReplenishHealthCores),
                        ApplyMode::Action,
                        "Instant full HP, armor, stamina & clean blood/dirt",
                        "Tops off all player cores and removes visible battle grime.",
                    ),
                    MenuItem::toggle(
                        "Never Wanted",
                        eng::is_loop(hook::LOOP_NEVER_WANTED),
                        act(TrainerAction::ToggleNeverWanted),
                        ApplyMode::LiveInstant,
                        "Prevents police stars from ever triggering",
                        "Silently suppresses wanted heat without breaking shop prompts.",
                    ),
                    MenuItem::segmented(
                        "Wanted Level",
                        format!("{} ★", tr.wanted_level),
                        wanted_idx,
                        7,
                        act(TrainerAction::CycleWantedLevel),
                        ApplyMode::LiveInstant,
                        "Set live police response from 0 to 6 stars",
                        "Step Left/Right or click to immediately set wanted stars.",
                    ),
                    MenuItem::action_btn(
                        "Wipe All Crime & Heat",
                        act(TrainerAction::WipeCrimeHeat),
                        ApplyMode::Action,
                        "Clears active stars, witnesses & regional heat",
                        "Resets law enforcement tracking immediately.",
                    ),
                    MenuItem::action_btn(
                        "Max All Player Stats",
                        act(TrainerAction::MaxAllPlayerStats),
                        ApplyMode::Action,
                        "Maxes Driving, Shooting, Stamina, Strength & Flying",
                        "Instantly unlocks peak proficiency across character skills.",
                    ),
                    MenuItem::divider("RELATED"),
                    MenuItem::submenu(
                        "Criminal Profile & Relationship",
                        SubmenuId::TrainerProfile,
                        ApplyMode::LiveInstant,
                        "Reset or lock Temperament tier + Jason & Lucia bond",
                        "Direct shortcut to Story Mode profile & relationship controls.",
                    ),
                ],
            }
        }

        SubmenuId::TrainerProfile => {
            let w6 = hook::wave6_status();
            let tgt_name =
                PROFILE_TARGETS[(tr.profile_target as usize).min(PROFILE_TARGETS.len() - 1)];
            let tier_name = criminal_profile_tier_label(tr.profile_tier_idx);
            let rel_name = RELATIONSHIP_MODES
                [tr.rel_mode_idx.min(RELATIONSHIP_MODES.len() - 1)]
            .0;
            let live_temp = criminal_profile_readout();
            let live_rel = if w6.rel_mgr_valid {
                if w6.rel_frosty {
                    format!("Frosty ({}/100)", w6.rel_score)
                } else {
                    format!("Tier {}/4 ({}/100)", w6.rel_tier.clamp(1, 4), w6.rel_score)
                }
            } else {
                "Pending".to_owned()
            };
            vec![
                MenuItem::status(
                    "Live Save Status",
                    format!("{live_temp} • {live_rel}"),
                    w6.rel_mgr_valid,
                    "Live native Criminal Profile (Temperament) & Jason/Lucia Relationship readout",
                    format!(
                        "Jason: {} ({:.0}) • Lucia: {} ({:.0}) • Changes persist in your save file!",
                        criminal_profile_tier_name(w6.temp_p0_hud),
                        w6.temp_p0_score,
                        criminal_profile_tier_name(w6.temp_p1_hud),
                        w6.temp_p1_score
                    ),
                ),
                MenuItem::divider("CRIMINAL PROFILE"),
                MenuItem::action_btn(
                    "Reset Profile to Professional",
                    act(TrainerAction::ResetProfileProfessional),
                    ApplyMode::Action,
                    "Sets Jason AND Lucia back to Professional (checks itself and retries once)",
                    "One-shot reset. Back up Larp\\data first: the profile is saved with your game.",
                ),
                MenuItem::toggle(
                    "Lock Profile to Professional",
                    eng::is_loop_ex(hook::LOOP_EX_LOCK_TEMPERAMENT),
                    act(TrainerAction::ToggleProfileLock),
                    ApplyMode::LiveInstant,
                    "Keeps Jason and Lucia at Professional no matter what you do",
                    "Re-pins both profiles every couple of seconds. Turn OFF to let the game track you again.",
                ),
                MenuItem::divider("PICK ANY TIER (LOCK MUST BE OFF)"),
                MenuItem::segmented(
                    "Target Protagonist",
                    tgt_name,
                    (tr.profile_target as usize).min(PROFILE_TARGETS.len() - 1),
                    PROFILE_TARGETS.len(),
                    act(TrainerAction::CycleProfileTarget),
                    ApplyMode::LiveInstant,
                    "Apply Criminal Profile to Active lead, Jason (P0), Lucia (P1), or Both",
                    "Step Left/Right or Enter to switch target character.",
                ),
                MenuItem::value(
                    "Criminal Profile Tier",
                    tier_name,
                    act(TrainerAction::CycleProfileTier),
                    ApplyMode::LiveInstant,
                    "Psycho | Violent | Hardened | Professional (game's own names, applies live)",
                    "Left/Right or Enter immediately sets this Criminal Profile tier in-game.",
                ),
                MenuItem::slider(
                    "Exact Profile Score",
                    format!("{:+.0}", tr.profile_raw_score),
                    (tr.profile_raw_score + 1000.0) / 1500.0,
                    act(TrainerAction::AdjustProfileScore),
                    ApplyMode::LiveInstant,
                    "Fine-tune exact score (-1000 lowest to +500 highest; Enter = 0)",
                    "Drag slider or press Left/Right for exact native temperament score.",
                ),
                MenuItem::divider("JASON & LUCIA RELATIONSHIP"),
                MenuItem::segmented(
                    "Relationship Tier",
                    rel_name,
                    tr.rel_mode_idx.min(RELATIONSHIP_MODES.len() - 1),
                    RELATIONSHIP_MODES.len(),
                    act(TrainerAction::CycleRelationshipTier),
                    ApplyMode::LiveInstant,
                    "Frosty | Tier 1/4 | Tier 2/4 | Tier 3/4 | Tier 4/4 (Max Bond)",
                    "Left/Right or Enter immediately applies this Relationship tier live.",
                ),
                MenuItem::slider(
                    "Relationship Score",
                    format!("{} / 100", tr.rel_score),
                    (tr.rel_score as f32) / 100.0,
                    act(TrainerAction::AdjustRelationshipScore),
                    ApplyMode::LiveInstant,
                    "Drag or Left/Right (0 to 100; Enter = 100 Max Bond)",
                    "Sets exact save-persisted Jason & Lucia relationship meter.",
                ),
                MenuItem::toggle(
                    "Lock Relationship Status",
                    eng::is_loop_ex(hook::LOOP_EX_LOCK_RELATIONSHIP),
                    act(TrainerAction::ToggleLockRelationship),
                    ApplyMode::LiveInstant,
                    "Prevents story/freeroam events from lowering or shifting relationship",
                    "Sets native relationship frozen lock bit live.",
                ),
                MenuItem::action_btn(
                    "Refresh Live Profile & Relationship",
                    act(TrainerAction::RefreshProfileStatus),
                    ApplyMode::Action,
                    "Re-reads live Criminal Profile & Relationship directly from game memory",
                    "Useful right after loading a save or switching between Jason & Lucia.",
                ),
            ]
        }

        SubmenuId::TrainerMoney => {
            let acct_name = CASH_ACCOUNTS[(tr.cash_account as usize).min(CASH_ACCOUNTS.len() - 1)];
            let diag = hook::live_diag_snapshot();
            vec![
                MenuItem::status(
                    "Live Story Balances",
                    format!(
                        "Pocket {} • BuckMe {} • Safe {}",
                        fmt_usd(diag.cash_pocket),
                        fmt_usd(diag.cash_wallet),
                        fmt_usd(diag.cash_bank)
                    ),
                    st.attached,
                    "Real native Story Mode currency (NOT visual) — spendable in all unlocked shops",
                    "Note: items with a lock icon ('Not currently for sale') unlock via story progress, not cash!",
                ),
                MenuItem::toggle(
                    "Unlock $100M Cash Cap",
                    eng::is_loop_ex(hook::LOOP_EX_UNLOCK_CASH_CAPS),
                    act(TrainerAction::ToggleUnlockCashCaps),
                    ApplyMode::LiveInstant,
                    "Reversible BuckMe-safe cap unlock up to $100M/account ($300M total)",
                    "Zero BuckMe negative goal overflow! Turn OFF anytime to restore exact vanilla limits.",
                ),
                MenuItem::segmented(
                    "Target Account",
                    acct_name,
                    (tr.cash_account as usize).min(CASH_ACCOUNTS.len() - 1),
                    CASH_ACCOUNTS.len(),
                    act(TrainerAction::CycleCashAccount),
                    ApplyMode::LiveInstant,
                    "Pocket Cash (Bills) | BuckMe / Wallet (ATM) | Safe / Stash | Both (Cash + BuckMe)",
                    "Use 'Both (Cash + BuckMe)' to top up Pocket Cash & BuckMe balance together!",
                ),
                MenuItem::divider("ADD STORY CASH"),
                MenuItem::action_btn(
                    "Add +$10,000",
                    act(TrainerAction::AddCash(10_000)),
                    ApplyMode::Action,
                    "Credits +$10,000 to selected account",
                    format!("Target: {acct_name}."),
                ),
                MenuItem::action_btn(
                    "Add +$100,000",
                    act(TrainerAction::AddCash(100_000)),
                    ApplyMode::Action,
                    "Credits +$100,000 to selected account",
                    format!("Target: {acct_name}."),
                ),
                MenuItem::action_btn(
                    "Add +$1,000,000",
                    act(TrainerAction::AddCash(1_000_000)),
                    ApplyMode::Action,
                    "Credits +$1,000,000 to selected account",
                    format!("Target: {acct_name}."),
                ),
                MenuItem::action_btn(
                    "Add +$10,000,000",
                    act(TrainerAction::AddCash(10_000_000)),
                    ApplyMode::Action,
                    "Credits +$10M (enable Unlock $100M Cap if capped)",
                    format!("Target: {acct_name}."),
                ),
                MenuItem::action_btn(
                    "Add +$100,000,000",
                    act(TrainerAction::AddCash(100_000_000)),
                    ApplyMode::Action,
                    "Credits +$100M (enable Unlock $100M Cap first)",
                    format!("Target: {acct_name}."),
                ),
                MenuItem::divider("REMOVE / RESET"),
                MenuItem::action_btn(
                    "Remove -$100,000",
                    act(TrainerAction::RemoveCash(100_000)),
                    ApplyMode::Action,
                    "Safely deducts $100k (clamped at $0)",
                    format!("Target: {acct_name}."),
                ),
                MenuItem::action_btn(
                    "Remove -$1,000,000",
                    act(TrainerAction::RemoveCash(1_000_000)),
                    ApplyMode::Action,
                    "Safely deducts $1M (clamped at $0)",
                    format!("Target: {acct_name}."),
                ),
                MenuItem::action_btn(
                    "Set Account to $0",
                    act(TrainerAction::SetCashZero),
                    ApplyMode::Action,
                    "Resets selected cash account to $0",
                    format!("Target: {acct_name}."),
                ),
                MenuItem::action_btn(
                    "Refresh Live Balances",
                    act(TrainerAction::RefreshCashBalances),
                    ApplyMode::Action,
                    "Forces HUD wallet & bank balance sync",
                    "Refreshes in-game Story Mode currency readouts.",
                ),
            ]
        }

        SubmenuId::TrainerVehicles => {
            if tr.vehicles_tab == 1 {
                return vec![
                    MenuItem::toggle(
                        "Warp Into Spawned",
                        tr.veh_warp_in,
                        act(TrainerAction::ToggleVehWarpIn),
                        ApplyMode::LiveInstant,
                        "Seats you directly in the driver seat on spawn",
                        "Turn OFF to spawn the vehicle parked right in front of you.",
                    ),
                    MenuItem::toggle(
                        "Keep Previous Vehicle",
                        tr.veh_keep_prev,
                        act(TrainerAction::ToggleVehKeepPrev),
                        ApplyMode::LiveInstant,
                        "Keeps your old spawned car in the world",
                        "Turn OFF to automatically replace the previous spawned car.",
                    ),
                    MenuItem::toggle(
                        "Spawn With Alarm Disabled",
                        tr.veh_disable_alarm,
                        act(TrainerAction::ToggleVehDisableAlarm),
                        ApplyMode::LiveInstant,
                        "Strips factory Alarm, Immobilizer & Tracker on spawned cars",
                        "Prevents supercars & luxury cars from triggering their car alarm on spawn or entry.",
                    ),
                    MenuItem::toggle(
                        "3D World Ghost Preview",
                        tr.veh_ghost_preview,
                        act(TrainerAction::ToggleVehGhostPreview),
                        ApplyMode::LiveInstant,
                        "Floats a live spinning 3D vehicle ahead of camera",
                        "Optional companion to the live 2D showroom photo on the right card.",
                    ),
                    MenuItem::divider("SPAWN PAINT & TUNING"),
                    MenuItem::value(
                        "Spawn Color: Main",
                        spawn_paint_label(tr.spawn_paint_primary_idx, false),
                        act(TrainerAction::CycleSpawnPaintPrimary),
                        ApplyMode::LiveInstant,
                        "Body color for the next car you spawn (Left/Right to pick)",
                        "Factory = the game's own color. Uses the closest paint that car offers.",
                    ),
                    MenuItem::value(
                        "Spawn Color: Second",
                        spawn_paint_label(tr.spawn_paint_secondary_idx, true),
                        act(TrainerAction::CycleSpawnPaintSecondary),
                        ApplyMode::LiveInstant,
                        "Trim / two-tone color for the next car you spawn",
                        "Cars without a second paint slot ignore this.",
                    ),
                    MenuItem::toggle(
                        "Customize After Spawn",
                        tr.veh_open_customize,
                        act(TrainerAction::ToggleVehOpenCustomize),
                        ApplyMode::LiveInstant,
                        "Opens Customize This Car right after you spawn",
                        "Pick from the car's real paints and parts (spoilers, racks, bumpers...).",
                    ),
                ];
            }
            if tr.vehicles_tab == 2 {
                let reg = eng::registered_vehicles_snapshot();
                return vec![
                    MenuItem::submenu_badge(
                        "My Registered Vehicles",
                        SubmenuId::TrainerRegisteredVehicles,
                        if reg.entries.is_empty() {
                            "EMPTY".into()
                        } else {
                            format!("{} SAVED", reg.entries.len())
                        },
                        !reg.entries.is_empty(),
                        ApplyMode::LiveInstant,
                        "Register any car, bike, boat, heli or plane as yours and summon anytime",
                        "Keeps registered vehicles unlocked, alarm-free & protected across sessions.",
                    ),
                    MenuItem::submenu(
                        "Vehicle Customs",
                        SubmenuId::TrainerVehicleCustoms,
                        ApplyMode::LiveInstant,
                        "Repair, Max Upgrade, God Mode, Nitro, Fly, Paint & Neon",
                        "Tune, paint, repair, and supercharge your current ride live.",
                    ),
                    MenuItem::divider("SPAWNED CLEANUP"),
                    MenuItem::action_btn(
                        "Delete Last Spawned Car",
                        act(TrainerAction::DeleteLastSpawnedVeh),
                        ApplyMode::Action,
                        "Removes the newest car you spawned here",
                        "Steps you out first if you're inside it.",
                    ),
                    MenuItem::action_btn(
                        "Delete All My Spawned Cars",
                        act(TrainerAction::DeleteAllSpawnedVehs),
                        ApplyMode::Action,
                        "Removes every car you spawned here that's still around",
                        format!(
                            "Tracking {} spawned car(s). Never touches cars you didn't spawn.",
                            hook::my_spawned_vehicle_count()
                        ),
                    ),
                    MenuItem::action_btn(
                        "Refresh Live Catalog",
                        act(TrainerAction::RefreshCatalogs),
                        ApplyMode::Action,
                        "Re-scans vehicle, weapon, and ped pools from game RAM",
                        "Populates every streamable GTA VI vehicle automatically.",
                    ),
                ];
            }

            let all_vehs = eng::vehicles();
            let class_name = spawner_class_name(&all_vehs, tr.veh_class_idx);
            let class_name = class_name.as_str();
            let filtered: Vec<_> = all_vehs
                .iter()
                .filter(|v| spawner_matches_class(v, class_name))
                .collect();
            let photo_cnt = crate::veh_preview::mapped_vehicle_count();

            let mut rows = vec![MenuItem::value(
                "Vehicle Class",
                class_name,
                act(TrainerAction::CycleVehClass),
                ApplyMode::LiveInstant,
                "Filter live GTA VI vehicle pool by class",
                format!(
                    "Showing {} of {} live vehicles ({} showroom photos ready).",
                    filtered.len(),
                    all_vehs.len(),
                    photo_cnt
                ),
            )];

            if !filtered.is_empty() {
                let total = filtered.len();
                let total_pages = total.div_ceil(SPAWNER_PAGE_SIZE).max(1);
                let page = tr.veh_page.min(total_pages - 1);
                let start = page * SPAWNER_PAGE_SIZE;
                let end = (start + SPAWNER_PAGE_SIZE).min(total);
                rows.push(MenuItem::divider(&format!("LIVE CATALOG ({total})")));
                if total_pages > 1 {
                    rows.push(MenuItem::value(
                        "Vehicle Page",
                        format!("Page {} / {} ({total})", page + 1, total_pages),
                        act(TrainerAction::CycleVehPage),
                        ApplyMode::LiveInstant,
                        "Use Left / Right arrows or click to browse all vehicles",
                        format!(
                            "Showing #{}–#{} of {total} matching live vehicles.",
                            start + 1,
                            end
                        ),
                    ));
                }
                for v in &filtered[start..end] {
                    let label = if !v.name.is_empty() {
                        v.name.clone()
                    } else {
                        v.model_name.clone()
                    };
                    let detail = if v.model_name.is_empty() {
                        format!("Class: {}  •  ID: 0x{:016X}", v.category, v.hash64)
                    } else {
                        format!("Class: {}  •  {}", v.category, v.model_name)
                    };
                    rows.push(MenuItem::action_btn(
                        &label,
                        act(TrainerAction::SpawnVehicle(v.hash64)),
                        ApplyMode::Action,
                        "Select to spawn — live showroom photo loaded from ttdb_ui.ttpf",
                        detail,
                    ));
                }
            } else if !all_vehs.is_empty() {
                rows.push(MenuItem::divider("NO MATCHES IN CLASS"));
                rows.push(MenuItem::status(
                    "No Vehicles",
                    class_name,
                    false,
                    "Cycle Vehicle Class above to view all vehicles",
                    format!("{} live vehicles available under All.", all_vehs.len()),
                ));
            } else {
                // Offline / pre-world showroom browser powered directly by ttdb_ui.ttpf + names.json!
                let mut showroom: Vec<(String, u64)> = crate::veh_preview::mapped_vehicle_hashes()
                    .into_iter()
                    .filter_map(|h| eng::names::lookup_vehicle(h).map(|n| (n, h)))
                    .collect();
                showroom.sort_by(|a, b| a.0.to_ascii_lowercase().cmp(&b.0.to_ascii_lowercase()));

                let total = showroom.len();
                rows.push(MenuItem::divider(&format!("SHOWROOM CATALOG ({total})")));
                if showroom.is_empty() {
                    rows.push(MenuItem::status(
                        "Catalog Standby",
                        if st.attached { "SCANNING" } else { "IN-WORLD" },
                        st.attached,
                        "Auto-scans live GTA VI models once loaded into world",
                        "Load into gameplay and press Refresh Live Catalog if empty.",
                    ));
                    rows.push(MenuItem::action_btn(
                        "Refresh Live Catalog",
                        act(TrainerAction::RefreshCatalogs),
                        ApplyMode::Action,
                        "Re-scans vehicle, weapon, and ped pools from game RAM",
                        "Populates every streamable GTA VI vehicle automatically.",
                    ));
                } else {
                    let total_pages = total.div_ceil(SPAWNER_PAGE_SIZE).max(1);
                    let page = tr.veh_page.min(total_pages - 1);
                    let start = page * SPAWNER_PAGE_SIZE;
                    let end = (start + SPAWNER_PAGE_SIZE).min(total);
                    if total_pages > 1 {
                        rows.push(MenuItem::value(
                            "Vehicle Page",
                            format!("Page {} / {} ({total})", page + 1, total_pages),
                            act(TrainerAction::CycleVehPage),
                            ApplyMode::LiveInstant,
                            "Use Left / Right arrows or click to browse all showroom vehicles",
                            format!(
                                "Showing #{}–#{} of {total} showroom vehicles.",
                                start + 1,
                                end
                            ),
                        ));
                    }
                    for (name, h64) in &showroom[start..end] {
                        rows.push(MenuItem::action_btn(
                            name,
                            act(TrainerAction::SpawnVehicle(*h64)),
                            ApplyMode::Action,
                            "Showroom render loaded directly from data\\ttdb\\ui\\ttdb_ui.ttpf",
                            format!("Asset ID: 0x{:016X}  •  Spawns in-world.", *h64),
                        ));
                    }
                }
            }
            rows
        }

        SubmenuId::TrainerVehicleCustomize => {
            let mut rows = Vec::new();
            let Some(p) = hook::customize_paint_snapshot() else {
                rows.push(MenuItem::status(
                    "No Car Yet",
                    "LOADING / GET IN",
                    false,
                    "A car you just spawned shows up here in a second",
                    "Otherwise sit in a car and press Scan. This page edits one car at a time.",
                ));
                rows.push(MenuItem::action_btn(
                    "Scan the Car I'm In / Last Spawned",
                    act(TrainerAction::CustomizeRescan),
                    ApplyMode::Action,
                    "Reads this car's real paints and parts",
                    "Use this after getting into a different car.",
                ));
                return rows;
            };
            let car_name = eng::names::lookup_vehicle(p.model_hash64)
                .unwrap_or_else(|| "Your car".to_owned());
            rows.push(MenuItem::status(
                "Editing",
                car_name,
                true,
                "Changes show on the car right away",
                "Only paints and parts this car really has are listed.",
            ));
            rows.push(MenuItem::action_btn(
                "Scan the Car I'm In / Last Spawned",
                act(TrainerAction::CustomizeRescan),
                ApplyMode::Action,
                "Switch this page to another car",
                "Use this after getting into a different car.",
            ));
            rows.push(MenuItem::action_btn(
                "Reset to Original",
                act(TrainerAction::CustomizeReset),
                ApplyMode::Action,
                "Puts every part back the way this car came",
                if hook::customize_has_changes() {
                    "Also undoes paint picked on this page."
                } else {
                    "Nothing changed on this page yet."
                },
            ));

            rows.push(MenuItem::divider("PAINT (EVERY GAME COLOR)"));
            let mut any_paint = false;
            for (slot, label) in [(0u8, "Main Color"), (1u8, "Second Color")] {
                let sw = &p.swatches[slot as usize];
                if sw.is_empty() {
                    continue;
                }
                any_paint = true;
                let names = &p.names[slot as usize];
                let name_of = |i: usize| names.get(i).cloned().unwrap_or_else(|| format!("Paint {}", i + 1));
                let cur = p.current[slot as usize];
                let (val, detail) = match sw.iter().position(|&(h, _)| h == cur) {
                    Some(i) => (
                        name_of(i),
                        format!(
                            "Paint {} of {}  •  RGB #{:02X}{:02X}{:02X}",
                            i + 1,
                            sw.len(),
                            sw[i].1[0],
                            sw[i].1[1],
                            sw[i].1[2]
                        ),
                    ),
                    None => (
                        "Factory".to_owned(),
                        format!("{} paints (every paint in the game). Left/Right or hold to scroll.", sw.len()),
                    ),
                };
                rows.push(MenuItem::value(
                    label,
                    val,
                    act(TrainerAction::CustomizePaint(slot)),
                    ApplyMode::LiveInstant,
                    "Left/Right to try paints, sorted greys first, then by color",
                    detail,
                ));
            }
            if !any_paint {
                if p.combo_count > 0 {
                    let val = if p.combo_idx == u32::MAX {
                        "Factory".to_owned()
                    } else {
                        format!("Combo {} of {}", p.combo_idx + 1, p.combo_count)
                    };
                    rows.push(MenuItem::value(
                        "Factory Colors",
                        val,
                        act(TrainerAction::CustomizeFactoryCombo),
                        ApplyMode::LiveInstant,
                        "This car can't be repainted, only its factory color sets",
                        format!("{} factory color sets. Left/Right to try them.", p.combo_count),
                    ));
                } else {
                    rows.push(MenuItem::status(
                        "No Paint Options",
                        "FACTORY ONLY",
                        false,
                        "The game doesn't offer paint for this car",
                        "Try Scan again a second after spawning.",
                    ));
                }
            }

            let (common, more) = customize_split_parts(p.veh);
            rows.push(MenuItem::divider(&format!("PARTS ({})", common.len())));
            if common.is_empty() && more.is_empty() {
                rows.push(MenuItem::status(
                    "No Swappable Parts",
                    "STOCK ONLY",
                    false,
                    "This car has no optional parts in the game",
                    "Try Scan again a second after spawning.",
                ));
            }
            rows.extend(customize_part_rows(&common));
            if !more.is_empty() {
                rows.push(MenuItem::submenu(
                    &format!("More Parts ({})", more.len()),
                    SubmenuId::TrainerVehicleCustomizeMore,
                    ApplyMode::LiveInstant,
                    "Everything else this car has (trim, interior, lights, stickers...)",
                    "Reset to Original on the main page undoes these too.",
                ));
            }
            rows
        }

        SubmenuId::TrainerVehicleCustomizeMore => {
            let mut rows = Vec::new();
            let veh = hook::customize_paint_snapshot().map_or(0, |p| p.veh);
            let (_, more) = customize_split_parts(veh);
            if more.is_empty() {
                rows.push(MenuItem::status(
                    "No Other Parts",
                    "NONE",
                    false,
                    "Everything this car has is on the main page",
                    "Go back with B / Backspace.",
                ));
            }
            rows.extend(customize_part_rows(&more));
            rows
        }

        SubmenuId::TrainerRegisteredVehicles => {
            let reg = eng::registered_vehicles_snapshot();
            let reg_btn_badge = if reg.current_is_registered {
                format!("REGISTERED [{}]", reg.current_type_tag)
            } else {
                "MARK AS MINE".into()
            };
            let active_label = if reg.active_id != 0 {
                format!(
                    "[{}] {}{}",
                    reg.active_tag,
                    reg.active_label,
                    if reg.active_live { " • LIVE" } else { " • STORED" }
                )
            } else {
                "NONE".into()
            };
            let mut rows = vec![
                MenuItem::value(
                    "Register Current Vehicle as Mine",
                    reg_btn_badge,
                    act(TrainerAction::RegisterCurrentVeh),
                    ApplyMode::Action,
                    "Register ANY vehicle you're in or next to — car, bike, boat, heli or plane",
                    "If already registered, updates its saved paint/parts/plate snapshot cleanly.",
                ),
                MenuItem::value(
                    "Deliver Active Registered Ride",
                    active_label,
                    act(TrainerAction::DeliverRegisteredVeh(0)),
                    ApplyMode::Action,
                    "Summons your active registered vehicle right in front of you",
                    "Works across sessions — respawns & restores saved customizations if despawned.",
                ),
                MenuItem::action_btn(
                    "Warp Into Active Registered Ride",
                    act(TrainerAction::WarpRegisteredVeh(0)),
                    ApplyMode::Action,
                    "Teleports directly into the driver/pilot/helm seat of your active personal ride",
                    "Respawns your registered car, boat, heli or plane if it isn't currently spawned.",
                ),
                MenuItem::toggle(
                    "Auto-Restore Ride on Restart",
                    reg.auto_restore_on_boot,
                    act(TrainerAction::ToggleAutoRestoreRegisteredVeh),
                    ApplyMode::LiveInstant,
                    "Auto-spawns your active personal ride at your last parked spot after every restart",
                    "Saved globally in %LOCALAPPDATA%\\M0ModMenu\\garage\\ — survives restarts, updates & port switches, and auto-syncs paint/mods.",
                ),
                MenuItem::submenu(
                    "Summon Hotkey & Controller",
                    SubmenuId::HudThemes,
                    ApplyMode::LiveInstant,
                    "Bind a keyboard key or controller chord for your active registered ride",
                    "Configure Registered Ride Hotkey, Waypoint TP, Trainer key, Theme & Language.",
                ),
            ];
            if reg.active_id != 0 {
                rows.push(MenuItem::action_btn(
                    "Unregister Active Vehicle",
                    act(TrainerAction::UnregisterVeh(reg.active_id)),
                    ApplyMode::Action,
                    "Removes the active vehicle from your persistent registered garage",
                    "Never destroys the physical vehicle in the world.",
                ));
            }
            rows.push(MenuItem::divider(&format!(
                "PERSONAL GARAGE ({} / {})",
                reg.entries.len(),
                eng::trainer::MAX_REGISTERED_VEHICLES
            )));
            if reg.entries.is_empty() {
                rows.push(MenuItem::status(
                    "No Registered Vehicles Yet",
                    "GET IN ANY RIDE",
                    false,
                    "Enter or stand near any car, boat, plane or heli and click Register above",
                    "Your registered rides persist across restarts and stay unlocked & alarm-free.",
                ));
            } else {
                for entry in &reg.entries {
                    let badge = match (entry.is_active, entry.is_current, entry.is_live_in_world) {
                        (_, true, _) => "IN THIS RIDE",
                        (true, false, true) => "ACTIVE • LIVE",
                        (true, false, false) => "ACTIVE • STORED",
                        (false, false, true) => "LIVE",
                        (false, false, false) => "STORED",
                    };
                    let plate_part = if entry.plate.trim().is_empty() {
                        String::new()
                    } else {
                        format!("  •  Plate: {}", entry.plate)
                    };
                    rows.push(MenuItem::value(
                        &format!("[{}] {}", entry.type_tag, entry.name),
                        badge,
                        act(TrainerAction::SetActiveRegisteredVeh(entry.id)),
                        ApplyMode::LiveInstant,
                        "Click or press Enter to select this registered vehicle as active",
                        format!(
                            "Type: {}{}  •  Then click Deliver or Warp above anytime.",
                            entry.type_tag, plate_part
                        ),
                    ));
                }
            }
            rows
        }

        SubmenuId::TrainerVehicleCustoms => {
            let pwr_idx = tr.veh_power_idx.min(VEH_POWER_MULTS.len() - 1);
            let pwr = VEH_POWER_MULTS[pwr_idx];
            let p1 = eng::VEHICLE_PAINT_PRESETS
                [tr.paint_primary_idx.min(eng::VEHICLE_PAINT_PRESETS.len() - 1)]
                .0;
            let p2 = eng::VEHICLE_PAINT_PRESETS
                [tr.paint_secondary_idx.min(eng::VEHICLE_PAINT_PRESETS.len() - 1)]
                .0;
            let neon = eng::VEHICLE_PAINT_PRESETS
                [tr.neon_color_idx.min(eng::VEHICLE_PAINT_PRESETS.len() - 1)]
                .0;
            let reg = eng::registered_vehicles_snapshot();
            let reg_btn_badge = if reg.current_is_registered {
                format!("SAVED [{}]", reg.current_type_tag)
            } else {
                "SAVE".into()
            };
            let active_ride_badge = if reg.active_id != 0 {
                format!("SUMMON [{}]", reg.active_tag)
            } else {
                "NONE".into()
            };
            let customize_item = || {
                if reg.current_is_registered {
                    MenuItem::submenu_badge(
                        "Customize This Car",
                        SubmenuId::TrainerVehicleCustomize,
                        format!("REGISTERED [{}]", reg.current_type_tag),
                        true,
                        ApplyMode::LiveInstant,
                        "Every paint, trim, wheel & body part this car actually has",
                        "Current ride is registered as yours! Live auto-synced — never disappears.",
                    )
                } else {
                    MenuItem::submenu(
                        "Customize This Car",
                        SubmenuId::TrainerVehicleCustomize,
                        ApplyMode::LiveInstant,
                        "Every paint, trim, wheel & body part this car actually has",
                        "Reads the car you're driving right now (spoilers, racks, bumpers, tint, wheels...).",
                    )
                }
            };
            let vault_radio_item = || {
                MenuItem::value(
                    "Unlock The Vault Radio (Experimental)",
                    match (hook::vault_radio_on_wheel(), hook::vault_radio_result()) {
                        (Some(true), _) => "UNLOCKED".to_owned(),
                        (_, 1) => "WAIT FOR RADIO".to_owned(),
                        (_, 2) => "NO AUDIO YET".to_owned(),
                        (_, 3) => "BUSY, RETRY".to_owned(),
                        (_, 4) => "NOT ON 1.0.2.1".to_owned(),
                        (_, 5) => "IN-GAME ONLY".to_owned(),
                        (_, 6) => "FAILED".to_owned(),
                        _ => "LOCKED".to_owned(),
                    },
                    act(TrainerAction::UnlockVaultRadio),
                    ApplyMode::Action,
                    "Puts The Vault (hidden 36-song station) on your radio wheel",
                    "Experimental: edits the game's radio station list in memory so The Vault appears in the car radio wheel. Needs no restart, lasts until you close the game. May not show in every build or save.",
                )
            };

            match tr.customs_tab {
                1 => vec![
                    MenuItem::divider("PROTECTION & BOOST"),
                    MenuItem::toggle(
                        "Vehicle God Mode",
                        eng::is_loop(hook::LOOP_VEH_GOD),
                        act(TrainerAction::ToggleVehGod),
                        ApplyMode::LiveInstant,
                        "Protects current vehicle from blasts & crashes",
                        "Makes your ride bulletproof, crush-proof, and fireproof.",
                    ),
                    MenuItem::toggle(
                        "Auto-Repair",
                        eng::is_loop(hook::LOOP_VEH_AUTO_REPAIR),
                        act(TrainerAction::ToggleVehAutoRepair),
                        ApplyMode::LiveInstant,
                        "Continuously heals dents and engine damage",
                        "Always keeps body panels pristine after collisions.",
                    ),
                    MenuItem::toggle(
                        "Auto-Clean",
                        eng::is_loop(hook::LOOP_AUTO_CLEAN),
                        act(TrainerAction::ToggleVehAutoClean),
                        ApplyMode::LiveInstant,
                        "Keeps mud, dust, and grime permanently off",
                        "Fresh-from-the-wash shine everywhere you drive.",
                    ),
                    MenuItem::toggle(
                        "Infinite Fuel",
                        eng::is_loop(hook::LOOP_VEH_INF_FUEL),
                        act(TrainerAction::ToggleVehInfFuel),
                        ApplyMode::LiveInstant,
                        "Gas tank stays permanently full",
                        "Cross Leonida without stopping at fuel stations.",
                    ),
                    MenuItem::action_btn(
                        "Fill Nitrous",
                        act(TrainerAction::FillNitrous),
                        ApplyMode::Action,
                        "Gives the car you're in nitrous if it has none, then fills it",
                        "Uses the game's own Nitrous Boost part where the car takes it, else a nitrous tank.",
                    ),
                    MenuItem::toggle(
                        "Infinite Nitrous",
                        hook::infinite_nitrous_on(),
                        act(TrainerAction::ToggleInfiniteNitrous),
                        ApplyMode::LiveInstant,
                        "On: tops up nitrous every second while you drive",
                        "Any car you get into gets nitrous too.",
                    ),
                    MenuItem::toggle(
                        "Horn Boost (Nitro)",
                        eng::is_loop(hook::LOOP_VEH_HORN_BOOST),
                        act(TrainerAction::ToggleVehHornBoost),
                        ApplyMode::LiveInstant,
                        "Hold Horn [E / H / L3] for jet acceleration",
                        "Launches your ride forward smoothly while holding horn.",
                    ),
                    MenuItem::segmented(
                        "Power Multiplier",
                        format!("{:.1}x", pwr),
                        pwr_idx,
                        VEH_POWER_MULTS.len(),
                        act(TrainerAction::CycleVehPowerMult),
                        ApplyMode::LiveInstant,
                        "Scale engine torque from 1.0x up to 10.0x",
                        "Applies real-time acceleration boost to your active vehicle.",
                    ),
                    MenuItem::divider("FLIGHT & HANDLING"),
                    MenuItem::toggle(
                        "Flying Car",
                        eng::is_loop(hook::LOOP_VEH_FLY),
                        act(TrainerAction::ToggleVehFly),
                        ApplyMode::LiveInstant,
                        "Fly any car: W/S Thrust, A/D Turn, Space/Ctrl Alt, Shift Boost",
                        "Smooth native hover flight (RB=Up, LB=Down, RT/LT=Fwd/Back on gamepad).",
                    ),
                    MenuItem::toggle(
                        "No Flight Height Limit",
                        eng::is_loop_ex(hook::LOOP_EX_NO_FLIGHT_HEIGHT_LIMIT),
                        act(TrainerAction::ToggleNoFlightHeightLimit),
                        ApplyMode::LiveInstant,
                        "Raises ceiling to 15,000 m for planes, helis & Flying Car",
                        "Patched live: removes aircraft ceiling stall, engine cutoff, and RAGE world-Z clamp (2,700 m -> 15,000 m).",
                    ),
                    MenuItem::toggle(
                        "Drive on Water",
                        eng::is_loop(hook::LOOP_VEH_DRIVE_ON_WATER),
                        act(TrainerAction::ToggleVehDriveWater),
                        ApplyMode::LiveInstant,
                        "Turns any car into an amphibious skimmer",
                        "Glide cleanly across Vice Beach waves and bays.",
                    ),
                    MenuItem::toggle(
                        "Car Jump",
                        eng::is_loop(hook::LOOP_VEH_CAR_JUMP),
                        act(TrainerAction::ToggleVehCarJump),
                        ApplyMode::LiveInstant,
                        "Press Space / RB to bunny-hop over traffic",
                        "Launches vehicle upward with smooth momentum preservation.",
                    ),
                    MenuItem::toggle(
                        "Super Brake",
                        eng::is_loop(hook::LOOP_VEH_SUPER_BRAKE),
                        act(TrainerAction::ToggleVehSuperBrake),
                        ApplyMode::LiveInstant,
                        "Hold S+Space (or LT+A) for instant anchor stops",
                        "Stops dead from top speed without spinning out.",
                    ),
                    MenuItem::toggle(
                        "Sticky Tires (Super Grip)",
                        eng::is_loop(hook::LOOP_VEH_STICKY_TIRES),
                        act(TrainerAction::ToggleVehStickyTires),
                        ApplyMode::LiveInstant,
                        "Locks chassis to tarmac during extreme cornering",
                        "Massive downforce for high-speed street racing.",
                    ),
                    MenuItem::toggle(
                        "Ramp Plow",
                        eng::is_loop(hook::LOOP_VEH_RAMP_PLOW),
                        act(TrainerAction::ToggleVehRampPlow),
                        ApplyMode::LiveInstant,
                        "Flips blocking cars aside at high speed",
                        "Clears highway traffic cleanly without slowing down.",
                    ),
                ],
                2 => vec![
                    customize_item(),
                    MenuItem::divider("QUICK PAINT & NEON"),
                    MenuItem::value(
                        "Primary Paint",
                        p1,
                        act(TrainerAction::CyclePrimaryPaint),
                        ApplyMode::LiveInstant,
                        "Instant body color swap (12 preset shades)",
                        "Cycle Left/Right or click to apply immediately.",
                    ),
                    MenuItem::value(
                        "Secondary Paint",
                        p2,
                        act(TrainerAction::CycleSecondaryPaint),
                        ApplyMode::LiveInstant,
                        "Instant trim & two-tone color swap",
                        "Applies secondary finish to your current vehicle.",
                    ),
                    MenuItem::value(
                        "Neon Underglow",
                        neon,
                        act(TrainerAction::CycleNeonColor),
                        ApplyMode::LiveInstant,
                        "Vice-style glowing underbody neon kit",
                        "Applies RGB underglow lights underneath your chassis.",
                    ),
                    MenuItem::toggle(
                        "Rainbow Paint",
                        eng::is_loop(hook::LOOP_VEH_RAINBOW),
                        act(TrainerAction::ToggleVehRainbowPaint),
                        ApplyMode::LiveInstant,
                        "Smoothly cycles chassis RGB paint continuously",
                        "True Vice City party mode for your vehicle.",
                    ),
                    MenuItem::toggle(
                        "Rainbow Neon",
                        eng::is_loop(hook::LOOP_VEH_RAINBOW_NEON),
                        act(TrainerAction::ToggleVehRainbowNeon),
                        ApplyMode::LiveInstant,
                        "Smoothly cycles glowing neon underbody colors",
                        "Syncs vivid neon wave across all 4 underbody bars.",
                    ),
                    MenuItem::action_btn(
                        "Randomize License Plate",
                        act(TrainerAction::RandomizePlate),
                        ApplyMode::Action,
                        "Generates a fresh custom Leonida license plate",
                        "Fun randomized tags applied immediately.",
                    ),
                ],
                3 => vec![
                    MenuItem::action_btn(
                        "Toggle Engine On / Off",
                        act(TrainerAction::ToggleVehEngine),
                        ApplyMode::Action,
                        "Kill or ignite current engine instantly",
                        "Great for stealth parking or car meets.",
                    ),
                    MenuItem::toggle(
                        "Headlights",
                        tr.veh_headlights_on,
                        act(TrainerAction::ToggleVehHeadlights),
                        ApplyMode::LiveInstant,
                        "Forces current vehicle headlights ON or OFF natively",
                        "Calls native vehicle headlight setter + lighting state buffer directly.",
                    ),
                    MenuItem::toggle(
                        "High Beams",
                        tr.veh_highbeams_on,
                        act(TrainerAction::ToggleVehHighBeams),
                        ApplyMode::LiveInstant,
                        "Forces current vehicle high beams ON or OFF natively",
                        "Useful when testing or overriding dim/stuck vehicle lamps at night.",
                    ),
                    MenuItem::action_btn(
                        "Open All Doors",
                        act(TrainerAction::OpenAllDoors),
                        ApplyMode::Action,
                        "Pops hood, trunk, and every door open",
                        "Show off your interior and engine bay.",
                    ),
                    MenuItem::action_btn(
                        "Close All Doors",
                        act(TrainerAction::CloseAllDoors),
                        ApplyMode::Action,
                        "Cleanly latches every door, hood, and trunk",
                        "Instant button-up before takeoff.",
                    ),
                    MenuItem::action_btn(
                        "Disarm Alarm, Immobilizer & Tracker",
                        act(TrainerAction::BypassImmobilizerTracker),
                        ApplyMode::Action,
                        "Silences active alarm siren, kills tracker/LoJack & unlocks ignition",
                        "Works on any stolen or spawned vehicle right now — never triggers alarm again.",
                    ),
                    MenuItem::divider("RADIO"),
                    vault_radio_item(),
                ],
                _ => vec![
                    customize_item(),
                    MenuItem::value(
                        "Register Current Vehicle as Mine",
                        reg_btn_badge,
                        act(TrainerAction::RegisterCurrentVeh),
                        ApplyMode::Action,
                        "Marks any car, bike, boat, heli or plane as yours permanently!",
                        "Disables alarm/tracker, unlocks doors, persists across launches & auto-protects it from despawning.",
                    ),
                    MenuItem::value(
                        "Deliver My Registered Ride",
                        active_ride_badge,
                        act(TrainerAction::DeliverRegisteredVeh(0)),
                        ApplyMode::Action,
                        "Summons your active registered vehicle right in front of you (or warps it back)",
                        "Works for cars, motorcycles, boats, helicopters & planes from any spot on the map.",
                    ),
                    MenuItem::action_btn(
                        "Warp Into My Registered Ride",
                        act(TrainerAction::WarpRegisteredVeh(0)),
                        ApplyMode::Action,
                        "Instantly seats you inside your active registered vehicle",
                        "Teleports you into it if parked nearby, or summons a fresh copy.",
                    ),
                    MenuItem::submenu_badge(
                        "My Registered Vehicles",
                        SubmenuId::TrainerRegisteredVehicles,
                        if reg.entries.is_empty() {
                            "EMPTY".into()
                        } else {
                            format!("{} SAVED", reg.entries.len())
                        },
                        !reg.entries.is_empty(),
                        ApplyMode::LiveInstant,
                        "Manage all saved personal cars, bikes, boats & aircraft across launches",
                        "Deliver, warp into, set active, or unregister any saved vehicle.",
                    ),
                    MenuItem::divider("VEHICLE ACTIONS"),
                    MenuItem::action_btn(
                        "Fully Repair & Wash My Car",
                        act(TrainerAction::RepairAndWashVeh),
                        ApplyMode::Action,
                        "Fixes dents, restores engine, refills tires & washes dirt",
                        "Works inside any car or on your last driven vehicle.",
                    ),
                    MenuItem::action_btn(
                        "Max Performance Upgrade",
                        act(TrainerAction::MaxUpgradeVeh),
                        ApplyMode::Action,
                        "Best engine, brakes, transmission & turbo, nitrous, repair (+ grip & neon if on below)",
                        "Only the car you're in. Doesn't change body parts or ride height. Customize This Car > Reset to Original undoes the parts. What it fitted goes in M0_mod_menu.log.",
                    ),
                    MenuItem::toggle(
                        "Max Performance: Race Grip",
                        hook::max_perf_grip(),
                        act(TrainerAction::ToggleMaxPerfGrip),
                        ApplyMode::LiveInstant,
                        "On: Max Performance also sets 1.35x grip",
                        "Off: the car keeps its own grip. Takes effect on the next Max Performance press.",
                    ),
                    MenuItem::toggle(
                        "Max Performance: Random Neon",
                        hook::max_perf_neon(),
                        act(TrainerAction::ToggleMaxPerfNeon),
                        ApplyMode::LiveInstant,
                        "On: Max Performance also turns on neon in a random colour",
                        "Off: no neon change.",
                    ),
                    MenuItem::status(
                        "Quick Shortcuts",
                        crate::quick_shortcuts::summary(),
                        crate::quick_shortcuts::any_active(),
                        "One press runs one action, no menu needed",
                        "Change them in M0ModMenu\\trainer\\QuickShortcuts.ini (works within 2 s, even in game).",
                    ),
                    MenuItem::action_btn(
                        "Flip Upright",
                        act(TrainerAction::FlipVehUpright),
                        ApplyMode::Action,
                        "Levels an upside-down vehicle safely onto its wheels",
                        "Zero damage and instant recovery.",
                    ),
                    MenuItem::action_btn(
                        "Warp Into Nearest Vehicle",
                        act(TrainerAction::WarpNearestVeh),
                        ApplyMode::Action,
                        "Seats you in the closest vehicle immediately",
                        "Fast rescue when stuck on foot.",
                    ),
                    MenuItem::action_btn(
                        "Warp Into Last Spawned",
                        act(TrainerAction::WarpLastSpawnedVeh),
                        ApplyMode::Action,
                        "Jumps straight back into your previous ride",
                        "Always keeps track of your spawned vehicles.",
                    ),
                    MenuItem::action_btn(
                        "Delete Current Vehicle",
                        act(TrainerAction::DeleteCurrentVeh),
                        ApplyMode::Action,
                        "Removes the vehicle you're currently in",
                        "Clean despawn without leaving wrecks.",
                    ),
                    MenuItem::divider("RADIO"),
                    vault_radio_item(),
                ],
            }
        }

        SubmenuId::TrainerWeapons => {
            let dmg_idx = tr.wep_dmg_idx.min(WEP_DMG_MULTS.len() - 1);
            let dmg = WEP_DMG_MULTS[dmg_idx];
            let fg_name = eng::FUN_GUN_MODES[tr.fun_gun_idx.min(eng::FUN_GUN_MODES.len() - 1)];
            let armory = collect_weapon_armory_entries();
            let wpn_photo_cnt = crate::veh_preview::mapped_weapon_count();

            match tr.weapons_tab {
                1 => vec![
                    MenuItem::toggle(
                        "One-Hit Kill",
                        eng::is_loop(hook::LOOP_ONE_HIT_KILL),
                        act(TrainerAction::ToggleOneHitKill),
                        ApplyMode::LiveInstant,
                        "Instant takedown on any target hit",
                        "Applies lethal multiplier to bullets and melee.",
                    ),
                    MenuItem::segmented(
                        "Damage Multiplier",
                        format!("{:.0}x", dmg),
                        dmg_idx,
                        WEP_DMG_MULTS.len(),
                        act(TrainerAction::CycleDamageMult),
                        ApplyMode::LiveInstant,
                        "Scale bullet damage from 1x up to 10x",
                        "Fine-tuned alternative to One-Hit Kill.",
                    ),
                    MenuItem::toggle(
                        "Explosive Ammo",
                        eng::is_loop(hook::LOOP_EXPLOSIVE_AMMO),
                        act(TrainerAction::ToggleExplosiveAmmo),
                        ApplyMode::LiveInstant,
                        "Every shot detonates on impact",
                        "Turns pistols and SMGs into rapid-fire launchers.",
                    ),
                    MenuItem::toggle(
                        "Fire Ammo",
                        eng::is_loop(hook::LOOP_FIRE_AMMO),
                        act(TrainerAction::ToggleFireAmmo),
                        ApplyMode::LiveInstant,
                        "Incendiary rounds ignite targets & vehicles",
                        "Sparks flames wherever your bullets land.",
                    ),
                    MenuItem::toggle(
                        "Explosive Melee",
                        eng::is_loop(hook::LOOP_EXPLOSIVE_MELEE),
                        act(TrainerAction::ToggleExplosiveMelee),
                        ApplyMode::LiveInstant,
                        "Punches trigger explosive blasts on contact",
                        "Best paired with God Mode!",
                    ),
                ],
                2 => {
                    let mut rows = vec![
                        MenuItem::value(
                            "Fun Gun Mode",
                            fg_name,
                            act(TrainerAction::CycleFunGun),
                            ApplyMode::LiveInstant,
                            "21 crosshair bullet effects (Teleport, Magnet, Airstrike...)",
                            "Select any mode other than Off and shoot at any surface or target!",
                        ),
                        MenuItem::divider("QUICK FUN GUN PICKS"),
                    ];
                    for (idx, desc) in [
                        (0usize, "Turns Fun Gun effects OFF (normal bullets)"),
                        (1usize, "Warps you straight to where your bullet lands"),
                        (2usize, "High-explosive blast at your crosshair impact"),
                        (5usize, "Pulls aimed cars and props toward you"),
                        (6usize, "Calls down an airstrike barrage on the target"),
                        (19usize, "Strikes aimed spot with a lightning bolt"),
                    ] {
                        let name = eng::FUN_GUN_MODES[idx];
                        let is_active = tr.fun_gun_idx == idx;
                        rows.push(MenuItem::value(
                            name,
                            if is_active { "ACTIVE" } else { "SET" },
                            act(TrainerAction::SetFunGunMode(idx)),
                            ApplyMode::LiveInstant,
                            desc,
                            "1-click quick preset — cycle Fun Gun Mode above for all 21 effects.",
                        ));
                    }
                    rows.push(MenuItem::divider("MORE CHAOS"));
                    rows.push(MenuItem::submenu(
                        "Flashmobs & Joke Arsenal",
                        SubmenuId::TrainerFlashmobArsenal,
                        ApplyMode::Action,
                        "Dance flashmobs, joke powers & street spectacle",
                        "Direct shortcut to Goofy & Shady's Flashmobs & Fun arsenal.",
                    ));
                    rows
                }
                _ => vec![
                    MenuItem::submenu_badge(
                        "Weapon Selector (Armory)",
                        SubmenuId::TrainerWeaponArmory,
                        if !armory.is_empty() {
                            format!("{}", armory.len())
                        } else {
                            "EQUIP".into()
                        },
                        !armory.is_empty(),
                        ApplyMode::Action,
                        "Browse by category & instantly equip any weapon with live 2D preview",
                        format!(
                            "{} weapons cataloged ({} live 2D armory renders from ttdb_ui.ttpf).",
                            armory.len(),
                            wpn_photo_cnt
                        ),
                    ),
                    MenuItem::submenu_badge(
                        "Weapon Loadouts",
                        SubmenuId::TrainerWeaponLoadouts,
                        "KITS",
                        true,
                        ApplyMode::Action,
                        "One press swaps what you carry for a full set of 6 weapons",
                        "8 ready-made kits (one silenced) + 3 loadouts you build yourself.",
                    ),
                    MenuItem::action_btn(
                        "Give All Weapons",
                        act(TrainerAction::GiveAllWeapons),
                        ApplyMode::Action,
                        "Grants complete firearm & melee arsenal across every class with full ammo",
                        "Queues verified multi-class weapon loadout + tops off all ammo pools.",
                    ),
                    MenuItem::action_btn(
                        "Refill All Ammo",
                        act(TrainerAction::RefillAllAmmo),
                        ApplyMode::Action,
                        "Tops off every owned weapon & active magazine",
                        "Instant reload across all ammo pools.",
                    ),
                    MenuItem::action_btn(
                        "Remove All Weapons",
                        act(TrainerAction::RemoveAllWeapons),
                        ApplyMode::Action,
                        "Clears your current weapon inventory",
                        "Useful for clean roleplay resets.",
                    ),
                    MenuItem::divider("SILENCERS"),
                    MenuItem::action_btn(
                        "Silencers On",
                        act(TrainerAction::SilencersOn),
                        ApplyMode::Action,
                        "Fits each gun you carry with its own silencer (guns that take one)",
                        "Result goes in M0_mod_menu.log. Revolvers, the .50 pistol and some others have no silencer in the game.",
                    ),
                    MenuItem::action_btn(
                        "Silencers Off",
                        act(TrainerAction::SilencersOff),
                        ApplyMode::Action,
                        "Takes the silencers off the guns you carry",
                        "Result goes in M0_mod_menu.log.",
                    ),
                    MenuItem::toggle(
                        "Keep Silencers On",
                        hook::keep_silencers_on(),
                        act(TrainerAction::ToggleKeepSilencers),
                        ApplyMode::LiveInstant,
                        "On: re-fits silencers every 2 seconds",
                        "For when a silencer drops off after switching or picking up guns.",
                    ),
                    MenuItem::divider("AMMO & CONDITION"),
                    MenuItem::toggle(
                        "Infinite Ammo",
                        eng::is_loop(hook::LOOP_INF_AMMO),
                        act(TrainerAction::ToggleInfAmmo),
                        ApplyMode::LiveInstant,
                        "Reserve ammo never runs out",
                        "Fire continuously without visiting gun shops.",
                    ),
                    MenuItem::toggle(
                        "No Reload (Bottomless Clip)",
                        eng::is_loop(hook::LOOP_NO_RELOAD),
                        act(TrainerAction::ToggleNoReload),
                        ApplyMode::LiveInstant,
                        "Never stop firing to swap magazines",
                        "Keeps active clip topped up automatically.",
                    ),
                    MenuItem::toggle(
                        "Never Degrade Weapons",
                        eng::is_loop(hook::LOOP_NO_WEP_DEGRADATION),
                        act(TrainerAction::ToggleNoWepDegrade),
                        ApplyMode::LiveInstant,
                        "Zero dirt, soot, rust, or jam wear",
                        "Keeps every firearm in pristine factory condition.",
                    ),
                ],
            }
        }

        SubmenuId::TrainerWeaponLoadouts => {
            let armory = collect_weapon_armory_entries();
            let mut rows = vec![MenuItem::divider("READY-MADE KITS")];
            for (i, kit) in eng::my_lists::READY_KITS.iter().enumerate() {
                let names: Vec<String> =
                    kit.weapons.iter().map(|&h| weapon_display_name(&armory, h)).collect();
                rows.push(MenuItem::action_btn(
                    kit.name,
                    act(TrainerAction::EquipReadyKit(i as u8)),
                    ApplyMode::Action,
                    "Removes what you carry, then gives these 6 weapons + full ammo",
                    format!("{}  •  {}", kit.blurb, names.join(", ")),
                ));
            }
            rows.push(MenuItem::divider("MY LOADOUTS"));
            for i in 0..eng::my_lists::MY_LOADOUT_COUNT {
                let lo = eng::my_lists::my_loadout(i);
                let names: Vec<String> = lo
                    .iter()
                    .filter(|&&h| h != 0)
                    .map(|&h| weapon_display_name(&armory, h))
                    .collect();
                rows.push(MenuItem::action_btn(
                    &format!("Equip My Loadout {}", i + 1),
                    act(TrainerAction::EquipMyLoadout(i as u8)),
                    ApplyMode::Action,
                    "Removes what you carry, then gives this loadout + full ammo",
                    if names.is_empty() {
                        "Empty. Pick its weapons under Edit My Loadout below.".to_owned()
                    } else {
                        names.join(", ")
                    },
                ));
            }
            let idx = tr.loadout_edit_idx.min(eng::my_lists::MY_LOADOUT_COUNT - 1);
            let lo = eng::my_lists::my_loadout(idx);
            rows.push(MenuItem::divider("EDIT MY LOADOUT"));
            rows.push(MenuItem::value(
                "Editing",
                format!("My Loadout {}", idx + 1),
                act(TrainerAction::CycleLoadoutEdit),
                ApplyMode::LiveInstant,
                "Left / Right picks which of your 3 loadouts the rows below change",
                "Every change saves right away to MyLoadouts.ini.",
            ));
            for (place, &h) in lo.iter().enumerate() {
                rows.push(MenuItem::value(
                    eng::my_lists::PLACE_NAMES[place],
                    weapon_display_name(&armory, h),
                    act(TrainerAction::CycleLoadoutPlace(place as u8)),
                    ApplyMode::LiveInstant,
                    "Left / Right to pick a weapon (only ones that fit this place)",
                    "You carry 2 long guns, 2 handguns, 1 melee and 1 throwable.",
                ));
            }
            rows.push(MenuItem::action_btn(
                "Empty This Loadout",
                act(TrainerAction::ClearMyLoadout),
                ApplyMode::Action,
                "Sets all 6 places of the loadout you're editing to Empty",
                "",
            ));
            rows
        }
        SubmenuId::TrainerWeaponArmory => {
            let cat_name = eng::WEAPON_CATEGORIES[tr.wep_cat_idx.min(eng::WEAPON_CATEGORIES.len() - 1)];
            let armory = collect_weapon_armory_entries();
            let filtered: Vec<&ArmoryWeaponEntry> = armory
                .iter()
                .filter(|w| cat_name == "All Weapons" || w.category.eq_ignore_ascii_case(cat_name))
                .collect();
            let wpn_photo_cnt = crate::veh_preview::mapped_weapon_count();

            let mut rows = vec![
                MenuItem::value(
                    "Weapon Category",
                    cat_name,
                    act(TrainerAction::CycleWeaponCat),
                    ApplyMode::LiveInstant,
                    "Step Left/Right to filter Pistols, SMGs, Rifles, Shotguns, Heavy & Melee",
                    format!(
                        "Showing {} of {} weapons ({} studio armory renders ready).",
                        filtered.len(),
                        armory.len(),
                        wpn_photo_cnt
                    ),
                ),
                MenuItem::divider(&format!("SELECT & EQUIP ({})", filtered.len())),
            ];

            if !filtered.is_empty() {
                let total = filtered.len();
                let total_pages = total.div_ceil(SPAWNER_PAGE_SIZE).max(1);
                let page = tr.wep_page.min(total_pages - 1);
                let start = page * SPAWNER_PAGE_SIZE;
                let end = (start + SPAWNER_PAGE_SIZE).min(total);
                if total_pages > 1 {
                    rows.push(MenuItem::value(
                        "Weapon Page",
                        format!("Page {} / {} ({total})", page + 1, total_pages),
                        act(TrainerAction::CycleWepPage),
                        ApplyMode::LiveInstant,
                        "Use Left / Right arrows or click to browse every armory weapon",
                        format!("Showing #{}–#{} of {total} weapons.", start + 1, end),
                    ));
                }
                for w in &filtered[start..end] {
                    let detail = if !w.model_name.is_empty() {
                        format!(
                            "{}  •  {}  •  Hash: 0x{:08X}",
                            w.category, w.model_name, w.hash32
                        )
                    } else {
                        format!("{}  •  Hash: 0x{:08X}", w.category, w.hash32)
                    };
                    rows.push(MenuItem::action_btn(
                        &w.label,
                        act(TrainerAction::GiveWeapon(
                            w.hash32,
                            w.award_hash32,
                            w.ammo_award_hash32,
                        )),
                        ApplyMode::Action,
                        "Click to give & equip directly in hand • Live 2D photo from ttdb_ui.ttpf",
                        detail,
                    ));
                }
            } else if !armory.is_empty() {
                rows.push(MenuItem::status(
                    "No Weapons",
                    cat_name,
                    false,
                    "Cycle Weapon Category above to view all weapons",
                    format!("{} weapons available under All Weapons.", armory.len()),
                ));
            } else {
                rows.push(MenuItem::status(
                    "Arsenal Standby",
                    if st.attached { "SCANNING" } else { "IN-WORLD" },
                    st.attached,
                    "Populates live weapons once loaded into gameplay",
                    "Check Larp\\M0ModMenu\\trainer\\names.json or load into world.",
                ));
            }
            rows
        }

        SubmenuId::TrainerTeleport => {
            if tr.teleport_tab == 1 {
                let locs = eng::locations();
                let cats = atlas_categories(&locs);
                let active_cat = cats
                    .get(tr.atlas_cat_idx.min(cats.len().saturating_sub(1)))
                    .map(String::as_str)
                    .unwrap_or("All Regions");
                let filtered_locs: Vec<(usize, &eng::LocationEntry)> = locs
                    .iter()
                    .enumerate()
                    .filter(|(_, l)| {
                        active_cat == "All Regions" || l.category.eq_ignore_ascii_case(active_cat)
                    })
                    .collect();
                let mut rows = vec![MenuItem::value(
                    "Region Filter",
                    active_cat,
                    act(TrainerAction::CycleAtlasRegion),
                    ApplyMode::LiveInstant,
                    "Filter verified GTA VI landmarks by region",
                    format!("{} total verified spots loaded from names.json.", locs.len()),
                )];
                let total_locs = filtered_locs.len();
                let total_pages = total_locs.div_ceil(SPAWNER_PAGE_SIZE).max(1);
                let page = tr.atlas_page.min(total_pages - 1);
                let start = page * SPAWNER_PAGE_SIZE;
                let end = (start + SPAWNER_PAGE_SIZE).min(total_locs);
                rows.push(MenuItem::divider(&format!("WORLD ATLAS ({total_locs})")));
                if total_pages > 1 {
                    rows.push(MenuItem::value(
                        "Atlas Page",
                        format!("Page {} / {} ({total_locs})", page + 1, total_pages),
                        act(TrainerAction::CycleAtlasPage),
                        ApplyMode::LiveInstant,
                        "Use Left / Right arrows or click to browse all World Atlas spots",
                        format!("Showing #{}–#{} of {total_locs} landmarks.", start + 1, end),
                    ));
                }
                for &(orig_idx, loc) in &filtered_locs[start..end] {
                    rows.push(MenuItem::action_btn(
                        &loc.name,
                        act(TrainerAction::TeleportLocation(orig_idx)),
                        ApplyMode::Action,
                        "Verified GTA VI World Atlas landmark",
                        if loc.desc.is_empty() {
                            format!(
                                "{}  •  XYZ {:.0}, {:.0}, {:.0}",
                                loc.category, loc.x, loc.y, loc.z
                            )
                        } else {
                            format!("{} — {}", loc.category, loc.desc)
                        },
                    ));
                }
                return rows;
            }
            if tr.teleport_tab == 2 {
                let bookmarks = eng::bookmarks();
                let mut rows = vec![MenuItem::action_btn(
                    "Save Current Spot",
                    act(TrainerAction::SaveCurrentSpot),
                    ApplyMode::Action,
                    "Bookmarks your current XYZ to Favourites.ini",
                    "Saved spots appear immediately below for 1-click return.",
                )];
                rows.push(MenuItem::divider(&format!("SAVED BOOKMARKS ({})", bookmarks.len())));
                if bookmarks.is_empty() {
                    rows.push(MenuItem::status(
                        "No Saved Bookmarks",
                        "EMPTY",
                        false,
                        "Click Save Current Spot above to add your first coordinate",
                        "Bookmarks persist in Favourites.ini across launches.",
                    ));
                } else {
                    for (idx, b) in bookmarks.iter().enumerate().take(40) {
                        rows.push(MenuItem::action_btn(
                            &b.name,
                            act(TrainerAction::TeleportBookmark(idx)),
                            ApplyMode::Action,
                            "1-click warp to your saved coordinate",
                            format!(
                                "XYZ: {:.1}, {:.1}, {:.1}",
                                b.coords[0], b.coords[1], b.coords[2]
                            ),
                        ));
                    }
                }
                return rows;
            }

            vec![
                MenuItem::action_btn(
                    "Teleport to Waypoint [F6]",
                    act(TrainerAction::TeleportWaypoint),
                    ApplyMode::Action,
                    "Instant ground-safe warp to your map marker",
                    "Press [F6] anytime even with the overlay closed.",
                ),
                MenuItem::toggle(
                    "Auto-TP on Waypoint",
                    eng::is_loop_ex(hook::LOOP_EX_AUTO_TP_WAYPOINT),
                    act(TrainerAction::ToggleAutoTpWaypoint),
                    ApplyMode::LiveInstant,
                    "Automatically warps the moment you place a map pin",
                    "Zero extra keypresses — open map, click anywhere, arrive.",
                ),
                MenuItem::toggle(
                    "FreeCam / No-Clip",
                    eng::is_loop(hook::LOOP_FREECAM_NOCLIP),
                    act(TrainerAction::ToggleNoClip),
                    ApplyMode::LiveInstant,
                    "Roam anywhere freely with WASD + Mouse look",
                    "Explore interiors, rooftops, and off-map areas.",
                ),
                MenuItem::action_btn(
                    "Skyfall Drop",
                    act(TrainerAction::SkyfallDrop),
                    ApplyMode::Action,
                    "Launches you high into the sky for freefall",
                    "Pair with God Mode for cinematic rooftop landings.",
                ),
                MenuItem::action_btn(
                    "Save Current Spot",
                    act(TrainerAction::SaveCurrentSpot),
                    ApplyMode::Action,
                    "Bookmarks your current XYZ to Favourites.ini",
                    "Saved spots appear under the Bookmarks tab [E] for 1-click return.",
                ),
                MenuItem::divider("MAP VISIBILITY"),
                MenuItem::toggle(
                    "Reveal Full Map (No Fog)",
                    tr.reveal_map,
                    act(TrainerAction::ToggleRevealFullMap),
                    ApplyMode::LiveInstant,
                    "Removes all GPS Fog of War & reveals the entire Leonida map immediately",
                    "Turn OFF or reset inside World, Time & Weather -> Map & Time.",
                ),
            ]
        }

        SubmenuId::TrainerWorld => {
            let weathers = eng::weathers();
            let w_label = if !weathers.is_empty() {
                weathers[tr.weather_idx.min(weathers.len() - 1)]
                    .name
                    .clone()
            } else {
                format!("Preset #{}", tr.weather_idx)
            };
            let sky_name = eng::SKY_COLOR_PRESETS[tr.sky_idx.min(eng::SKY_COLOR_PRESETS.len() - 1)].0;
            let wind_idx = tr.wind_idx.min(WIND_VALS.len() - 1);
            let wind_name = WIND_VALS[wind_idx].0;
            let ts_idx = tr.timescale_idx.min(TIMESCALE_VALS.len() - 1);
            let ts_name = TIMESCALE_VALS[ts_idx].0;
            let grav_idx = tr.gravity_idx.min(GRAVITY_VALS.len() - 1);
            let grav_name = GRAVITY_VALS[grav_idx].0;
            let sea_idx = tr.sea_idx.min(SEA_FLOOD_VALS.len() - 1);
            let sea_name = SEA_FLOOD_VALS[sea_idx].0;

            match tr.world_tab {
                1 => vec![
                    MenuItem::action_btn(
                        "Cycle Next Weather",
                        act(TrainerAction::CycleWeatherOnce),
                        ApplyMode::Action,
                        "Steps cleanly to the next weather state",
                        "Smooth transition through sun, clouds, rain, and storms.",
                    ),
                    MenuItem::value(
                        "Force Weather",
                        w_label,
                        act(TrainerAction::CycleWeatherOverride),
                        ApplyMode::LiveInstant,
                        "Pick any live GTA VI weather type directly",
                        "Applies immediately with optional Weather Lock below.",
                    ),
                    MenuItem::toggle(
                        "Lock Weather",
                        tr.weather_lock,
                        act(TrainerAction::ToggleWeatherLock),
                        ApplyMode::LiveInstant,
                        "Prevents dynamic weather drift",
                        "Keeps your chosen weather active indefinitely.",
                    ),
                    MenuItem::value(
                        "Sky Atmosphere Tint",
                        sky_name,
                        act(TrainerAction::CycleSkyPreset),
                        ApplyMode::LiveInstant,
                        "Reversible live CTimeCycle sky tint (9 moods)",
                        "Select Vanilla anytime to restore stock sky lighting.",
                    ),
                    MenuItem::segmented(
                        "Wind Speed",
                        wind_name,
                        wind_idx,
                        WIND_VALS.len(),
                        act(TrainerAction::CycleWindSpeed),
                        ApplyMode::LiveInstant,
                        "Live wind physics from Calm to Hurricane (40 m/s)",
                        "Sways palm trees, rain sheets, and airborne debris.",
                    ),
                ],
                2 => vec![
                    MenuItem::segmented(
                        "Game Speed (TimeScale)",
                        ts_name,
                        ts_idx,
                        TIMESCALE_VALS.len(),
                        act(TrainerAction::CycleTimeScale),
                        ApplyMode::LiveInstant,
                        "Slow-mo action (0.25x) up to 2.00x turbo",
                        "Controls global simulation clock speed.",
                    ),
                    MenuItem::segmented(
                        "World Gravity",
                        grav_name,
                        grav_idx,
                        GRAVITY_VALS.len(),
                        act(TrainerAction::CycleGravity),
                        ApplyMode::LiveInstant,
                        "Normal, Moon, Low, Zero-G, or Heavy gravity",
                        "Affects vehicles, ragdolls, jumps, and explosions.",
                    ),
                    MenuItem::segmented(
                        "Sea Level Flood",
                        sea_name,
                        sea_idx,
                        SEA_FLOOD_VALS.len(),
                        act(TrainerAction::CycleSeaFlood),
                        ApplyMode::LiveInstant,
                        "Raise Leonida water height up to +80m",
                        "Select Normal to drain the map back to vanilla sea level.",
                    ),
                    MenuItem::toggle(
                        "Freeze World",
                        eng::is_loop_ex(hook::LOOP_EX_FREEZE_WORLD),
                        act(TrainerAction::ToggleFreezeWorld),
                        ApplyMode::LiveInstant,
                        "Freezes nearby vehicles & NPCs in place",
                        "Ideal for cinematic action shots.",
                    ),
                ],
                3 => vec![
                    MenuItem::toggle(
                        "Disable Traffic",
                        eng::is_loop_ex(hook::LOOP_EX_DISABLE_TRAFFIC),
                        act(TrainerAction::ToggleDisableTraffic),
                        ApplyMode::LiveInstant,
                        "Empties roads for clean high-speed runs & FPS tests",
                        "Stops ambient traffic spawns around the player.",
                    ),
                    MenuItem::toggle(
                        "Disable NPCs",
                        eng::is_loop_ex(hook::LOOP_EX_DISABLE_NPCS),
                        act(TrainerAction::ToggleDisableNpcs),
                        ApplyMode::LiveInstant,
                        "Clears pedestrian crowds for quiet exploration",
                        "Stops ambient street pedestrians from spawning.",
                    ),
                    MenuItem::toggle(
                        "Ped Riot Mode",
                        eng::is_loop(hook::LOOP_PED_RIOT),
                        act(TrainerAction::TogglePedRiot),
                        ApplyMode::LiveInstant,
                        "Turns nearby street crowds into chaotic brawls",
                        "Classic GTA mayhem toggle.",
                    ),
                    MenuItem::toggle(
                        "Zombie Apocalypse",
                        eng::is_loop_ex(hook::LOOP_EX_ZOMBIE_MODE),
                        act(TrainerAction::ToggleZombieMode),
                        ApplyMode::LiveInstant,
                        "Hostile zombie waves hunt you down across town",
                        "Turn OFF anytime to end the outbreak.",
                    ),
                    MenuItem::toggle(
                        "Rainbomizer Traffic",
                        tr.rainbo_traffic,
                        act(TrainerAction::ToggleRainboTraffic),
                        ApplyMode::LiveInstant,
                        "Randomizes street vehicle models & wild RGB paints",
                        "Spawns unexpected cars, boats, and rare rides on every block.",
                    ),
                    MenuItem::action_btn(
                        "Clear Nearby Area",
                        act(TrainerAction::ClearAreaAll),
                        ApplyMode::Action,
                        "Removes nearby vehicles & peds within 120m",
                        "Instant clean street around your character.",
                    ),
                ],
                _ => vec![
                    MenuItem::divider("MAP & FOG OF WAR"),
                    MenuItem::toggle(
                        "Reveal Full Map (No Fog)",
                        tr.reveal_map,
                        act(TrainerAction::ToggleRevealFullMap),
                        ApplyMode::LiveInstant,
                        "Removes all GPS Fog of War & reveals the entire Leonida map immediately",
                        "Turn OFF or click Reset Fog below to restore.",
                    ),
                    MenuItem::action_btn(
                        "Reset Map Fog of War",
                        act(TrainerAction::ResetMapFogOfWarNow),
                        ApplyMode::Action,
                        "Restores default fog-of-war discovery state on the pause map",
                        "Turns Reveal Full Map OFF and invokes native fog reset.",
                    ),
                    MenuItem::divider("CLOCK & TIME OF DAY"),
                    MenuItem::value(
                        "Clock Hour",
                        format!("{:02}:00", tr.clock_hour),
                        act(TrainerAction::CycleClockHour),
                        ApplyMode::LiveInstant,
                        "Scrub time of day live (00:00 to 23:00)",
                        "Instant sunlight & shadow lighting preview.",
                    ),
                    MenuItem::toggle(
                        "Freeze Clock",
                        tr.freeze_clock,
                        act(TrainerAction::ToggleFreezeClock),
                        ApplyMode::LiveInstant,
                        "Locks current time of day permanently",
                        "Great for permanent golden hour or neon midnight.",
                    ),
                    MenuItem::action_btn(
                        "Set Sunrise (06:30)",
                        act(TrainerAction::SetQuickTime(6, 30)),
                        ApplyMode::Action,
                        "Warm morning Vice Beach lighting",
                        "Sets world clock to 06:30 immediately.",
                    ),
                    MenuItem::action_btn(
                        "Set High Noon (12:00)",
                        act(TrainerAction::SetQuickTime(12, 0)),
                        ApplyMode::Action,
                        "Bright midday sun for clear visibility",
                        "Sets world clock to 12:00 immediately.",
                    ),
                    MenuItem::action_btn(
                        "Set Golden Hour (18:30)",
                        act(TrainerAction::SetQuickTime(18, 30)),
                        ApplyMode::Action,
                        "Deep sunset reflections for RT & DLSS 5",
                        "Sets world clock to 18:30 immediately.",
                    ),
                    MenuItem::action_btn(
                        "Set Midnight (00:00)",
                        act(TrainerAction::SetQuickTime(0, 0)),
                        ApplyMode::Action,
                        "Neon night glow across Ocean Beach",
                        "Sets world clock to 00:00 immediately.",
                    ),
                ],
            }
        }

        SubmenuId::TrainerPeds => {
            if tr.peds_tab == 1 {
                let role_idx = tr.ped_role_idx.min(PED_ROLES.len() - 1);
                let role_name = PED_ROLES[role_idx];
                let filt_idx = tr.ped_filter_idx.min(PED_FILTERS.len() - 1);
                let filt_name = PED_FILTERS[filt_idx];
                let all_peds = eng::peds();
                let filtered: Vec<_> = all_peds
                    .iter()
                    .filter(|p| match tr.ped_filter_idx {
                        1 => p.category == PedCatalogCategory::Npc,
                        2 => p.category == PedCatalogCategory::Animal,
                        3 => p.category == PedCatalogCategory::Player,
                        _ => true,
                    })
                    .collect();
                let mut rows = vec![
                    MenuItem::segmented(
                        "Spawn Role",
                        role_name,
                        role_idx,
                        PED_ROLES.len(),
                        act(TrainerAction::CyclePedRole),
                        ApplyMode::LiveInstant,
                        "Choose Bodyguard, Neutral, or Hostile Attacker",
                        "Applied when spawning any ped from the catalog below.",
                    ),
                    MenuItem::segmented(
                        "Ped Filter",
                        filt_name,
                        filt_idx,
                        PED_FILTERS.len(),
                        act(TrainerAction::CyclePedFilter),
                        ApplyMode::LiveInstant,
                        "Filter live GTA VI ped pool by category",
                        format!("Showing {} of {} live ped models.", filtered.len(), all_peds.len()),
                    ),
                    MenuItem::divider(&format!("PED SPAWNER ({})", filtered.len())),
                ];
                if filtered.is_empty() {
                    rows.push(MenuItem::status(
                        "Ped Pool Standby",
                        if st.attached { "SCANNING" } else { "IN-WORLD" },
                        st.attached,
                        "Auto-scans live ped models once loaded into world",
                        "Use Clone Self as Bodyguard on the Bodyguards tab or Refresh Catalog in-world.",
                    ));
                } else {
                    let total = filtered.len();
                    let total_pages = total.div_ceil(SPAWNER_PAGE_SIZE).max(1);
                    let page = tr.ped_page.min(total_pages - 1);
                    let start = page * SPAWNER_PAGE_SIZE;
                    let end = (start + SPAWNER_PAGE_SIZE).min(total);
                    rows.push(MenuItem::value(
                        "Ped Page",
                        format!("Page {} / {} ({total})", page + 1, total_pages),
                        act(TrainerAction::CyclePedPage),
                        ApplyMode::LiveInstant,
                        "Use Left / Right arrows (or Enter / Click) to browse every spawnable ped",
                        format!(
                            "Showing #{}–#{} of {total} matching live ped models ({} total loaded).",
                            start + 1,
                            end,
                            all_peds.len()
                        ),
                    ));
                    for p in &filtered[start..end] {
                        let label = if !p.display_name.is_empty() {
                            p.display_name.clone()
                        } else if !p.name.is_empty() {
                            p.name.clone()
                        } else {
                            p.model_name.clone()
                        };
                        rows.push(MenuItem::action_btn(
                            &label,
                            act(TrainerAction::SpawnPed(p.hash64)),
                            ApplyMode::Action,
                            "Spawns ped ahead of you with chosen role",
                            format!("{}  •  Model: {}", p.category.label(), p.model_name),
                        ));
                    }
                }
                return rows;
            }
            if tr.peds_tab == 2 {
                return vec![
                    MenuItem::action_btn(
                        "Force Push Shockwave",
                        act(TrainerAction::ForcePushShockwave),
                        ApplyMode::Action,
                        "Blasts everything within 35m outward",
                        "Massive kinetic wave around the player.",
                    ),
                    MenuItem::action_btn(
                        "Explode Nearby Vehicles",
                        act(TrainerAction::ExplodeNearbyVehs),
                        ApplyMode::Action,
                        "Detonates all nearby cars (except yours!)",
                        "Instant Hollywood chain reaction within 60m.",
                    ),
                    MenuItem::action_btn(
                        "Launch Nearby Peds",
                        act(TrainerAction::LaunchNearbyPeds),
                        ApplyMode::Action,
                        "Sends nearby NPCs skyward within 45m",
                        "Instant crowd launch.",
                    ),
                    MenuItem::toggle(
                        "Meteor Shower",
                        eng::is_loop(hook::LOOP_METEOR_SHOWER),
                        act(TrainerAction::ToggleMeteorShower),
                        ApplyMode::LiveInstant,
                        "Rains explosive meteors around your position",
                        "Enable God Mode before unleashing the sky!",
                    ),
                    MenuItem::action_btn(
                        "Spawn Zombie Horde (10)",
                        act(TrainerAction::SpawnZombieHorde),
                        ApplyMode::Action,
                        "Drops 10 hostile zombies right around your location",
                        "Use Clear Zombie Horde below to despawn them.",
                    ),
                    MenuItem::action_btn(
                        "Clear Zombie Horde",
                        act(TrainerAction::ClearZombieHorde),
                        ApplyMode::Action,
                        "Removes spawned zombie waves immediately",
                        "Restores peace on the street.",
                    ),
                ];
            }

            vec![
                MenuItem::action_btn(
                    "Clone Self as Bodyguard",
                    act(TrainerAction::CloneAsBodyguard),
                    ApplyMode::Action,
                    "Spawns an invincible armed bodyguard that rides with you",
                    "Defends you from cops and hostile NPCs automatically.",
                ),
                MenuItem::action_btn(
                    "Bodyguards: Follow Me",
                    act(TrainerAction::CommandDefendersFollow),
                    ApplyMode::Action,
                    "Calls all spawned bodyguards to your side",
                    "Regroups squad members quickly.",
                ),
                MenuItem::action_btn(
                    "Bodyguards: Attack Threats",
                    act(TrainerAction::CommandDefendersAttack),
                    ApplyMode::Action,
                    "Orders squad to engage nearest hostiles",
                    "Bodyguards open fire on active threats.",
                ),
                MenuItem::action_btn(
                    "Clear All Bodyguards",
                    act(TrainerAction::ClearBodyguards),
                    ApplyMode::Action,
                    "Dismisses all spawned guards cleanly",
                    "Frees ped pool slots immediately.",
                ),
            ]
        }

        SubmenuId::TrainerProtagSwap => {
            use eng::protag_swap as ps;
            let snap = ps::status_snapshot();
            let l_char = ps::character(0);
            let j_char = ps::character(1);

            let fmt_char = |c: &ps::Character, lead_st: usize, is_other: bool| -> String {
                match lead_st {
                    ps::NO_LOOKS if c.key != 0 => format!("{} (no looks)", c.name),
                    ps::NOT_FOUND if c.key != 0 => format!("{} (missing)", c.name),
                    _ if is_other => format!("{} (exp)", c.name),
                    _ => c.name.to_owned(),
                }
            };
            let fmt_look = |lead: usize, c: &ps::Character, cur: usize, cnt: usize, extra: usize| -> String {
                if c.key == 0 {
                    "-".into()
                } else if ps::is_base_skin_index(lead, cur, cnt) {
                    "Base Skin".into()
                } else if let Some(lbl) = ps::look_display_name(c.key, cur) {
                    if cnt > 0 {
                        format!("{cur} • {lbl} (0..{})", cnt - 1)
                    } else {
                        format!("{cur} • {lbl}")
                    }
                } else if cnt > 0 && extra > 0 {
                    format!("{}  (0..{} + Base)", cur.min(cnt - 1), cnt - 1)
                } else if cnt > 0 {
                    format!("{}  (0..{})", cur.min(cnt - 1), cnt - 1)
                } else {
                    format!("{cur}")
                }
            };
            let look_label = |c: &ps::Character, fallback: &str| -> String {
                let who = if c.key == 0 { fallback } else { c.name };
                format!("{who}'s Outfit")
            };

            let engine_badge = if snap.external_dll_detected {
                "CONFLICT"
            } else if snap.installed {
                if snap.pending_debounce {
                    "APPLYING"
                } else {
                    "ALPHA 2.0"
                }
            } else {
                "STANDBY"
            };

            let l_roster_cnt = ps::roster(0).len().saturating_sub(1);
            let j_roster_cnt = ps::roster(1).len().saturating_sub(1);
            let custom_packs = eng::custom_char_packs();
            let custom_badge = if let Some(first) = custom_packs.first()
                && custom_packs.len() == 1
            {
                format!("{} ({})", first.name.to_ascii_uppercase(), first.outfits.len())
            } else {
                format!("{} PACKS", custom_packs.len())
            };

            vec![
                MenuItem::toggle(
                    "Protagonist Swap Mod",
                    snap.enabled,
                    act(TrainerAction::ToggleProtagSwapMod),
                    ApplyMode::LiveInstant,
                    "Master switch — OFF restores both leads to vanilla immediately",
                    "Alpha 2.0 engine w/ self-identity guard, early streaming, fit rebind & zero F5 conflict.",
                ),
                MenuItem::submenu_badge(
                    "Custom Characters",
                    SubmenuId::TrainerCustomChars,
                    custom_badge,
                    !custom_packs.is_empty(),
                    ApplyMode::Action,
                    "Play Custom Character Packs (Arthur Morgan + Furverts Fursuits + Iron Man + characters\\ packs!)",
                    "Auto-switches rig if needed, equips layer-sorted clothes & locks physique/morphs.",
                ),
                MenuItem::divider("IRON MAN"),
                MenuItem::toggle(
                    "Iron Man Mode (Flight + Repulsors)",
                    eng::is_loop_ex(hook::LOOP_EX_IRON_MAN),
                    act(TrainerAction::ToggleIronManMode),
                    ApplyMode::LiveInstant,
                    "Impact shield + F11 / LB+RB flight + MMB / R3 repulsor blast",
                    "100% original pure-Rust M0 suit mode inspired by armored flight concepts.",
                ),
                MenuItem::action_btn(
                    "Suit Up: Iron Man (Red & Gold)",
                    act(TrainerAction::ApplyIronManSuit(0)),
                    ApplyMode::Action,
                    "Equips Mark Red & Gold suit (or Rescue Suit on Lucia) + enables Iron Man Mode",
                    "Verified GTA VI 1.0.2.1 wardrobe items with cutscene mask protection ON.",
                ),
                MenuItem::action_btn(
                    "Suit Up: Iron Man (Stealth Tact)",
                    act(TrainerAction::ApplyIronManSuit(1)),
                    ApplyMode::Action,
                    "Equips Stealth Tactical suit (or Rescue Suit on Lucia) + enables Iron Man Mode",
                    "Verified GTA VI 1.0.2.1 wardrobe items with cutscene mask protection ON.",
                ),
                MenuItem::toggle(
                    "Iron Man Flight (F11 / LB+RB)",
                    hook::iron_man_flight_active(),
                    act(TrainerAction::ToggleIronManFlight),
                    ApplyMode::LiveInstant,
                    "Hover in mid-air; WASD/Stick move, Space/X up, Ctrl/B down, Shift/RT/L3 boost",
                    "Plain F11 avoids larp/VISE/M0's reserved Ctrl+F11 & F8 keys.",
                ),
                MenuItem::action_btn(
                    "Fire Repulsor Blast",
                    act(TrainerAction::IronManRepulsorBlast),
                    ApplyMode::Action,
                    "Fires a camera-aimed repulsor blast with radial knockback",
                    "While flying you can also tap Middle Mouse or R3 to fire.",
                ),
                MenuItem::status(
                    "VIronMan.asi (VISE Plugin)",
                    if hook::iron_man_external_asi_detected() {
                        "DETECTED"
                    } else {
                        "NOT FOUND"
                    },
                    hook::iron_man_external_asi_detected(),
                    "Optional closed-source plugin by ApolloVulpez (not bundled by M0)",
                    "Info only: github.com/ApolloVulpez/VIronMan — M0's built-in mode is 100% original Rust.",
                ),
                MenuItem::divider("LUCIA"),
                MenuItem::value(
                    "Lucia Plays As",
                    fmt_char(l_char, snap.lucia_status, snap.lucia_other_kind),
                    act(TrainerAction::CycleProtagChar(0)),
                    ApplyMode::LiveInstant,
                    "Quick Main Cast: Lucia, Vicki, Mandy, Bae-Luxe, Roxy, Chase, Apex, or Jason",
                    "Scroll Main Cast freely (500ms crash-guard) or open the 317+ Story Roster below.",
                ),
                MenuItem::value(
                    "Browse Story Roster (Lucia)",
                    format!("{l_roster_cnt} CHARS >"),
                    act(TrainerAction::OpenProtagRoster(0)),
                    ApplyMode::LiveInstant,
                    "All 312+ GTA VI story characters segregated by rig fit & Recent Picks",
                    "Same-Rig Safe Cast fits Lucia cleanly; Cross-Gender characters are marked Experimental.",
                ),
                MenuItem::value(
                    &look_label(l_char, "Lucia"),
                    fmt_look(0, l_char, snap.lucia_look, snap.lucia_look_count, snap.lucia_extra_looks),
                    act(TrainerAction::CycleProtagLook(0)),
                    ApplyMode::LiveInstant,
                    "Cycles built-in story outfits (plus Vicki's composed Base Skin)",
                    "Picking an outfit turns Lucia's Wardrobe OFF so the game keeps this look.",
                ),
                MenuItem::toggle(
                    "Lucia's Wardrobe",
                    snap.lucia_wardrobe_on,
                    act(TrainerAction::ToggleProtagWardrobe(0)),
                    ApplyMode::LiveInstant,
                    "ON = in-game shops & wardrobe apply on swapped characters; OFF = keep look above",
                    "M0 Wardrobe, Outfits, Saved Looks & Chase/Lioness Mod also work cleanly on swapped chars!",
                ),
                MenuItem::divider("JASON"),
                MenuItem::value(
                    "Jason Plays As",
                    fmt_char(j_char, snap.jason_status, snap.jason_other_kind),
                    act(TrainerAction::CycleProtagChar(1)),
                    ApplyMode::LiveInstant,
                    "Quick Main Cast: Jason, Cal, Boobie, Dre'Quan, Raul, Brian, Chase, Apex, or Lucia",
                    "Includes Chase (Fox Fursuit) & Apex (Lioness Fursuit) + Alpha 2.0 glitch shield.",
                ),
                MenuItem::value(
                    "Browse Story Roster (Jason)",
                    format!("{j_roster_cnt} CHARS >"),
                    act(TrainerAction::OpenProtagRoster(1)),
                    ApplyMode::LiveInstant,
                    "All 312+ GTA VI story characters segregated by rig fit & Recent Picks",
                    "Same-Rig Safe Cast fits Jason cleanly; Cross-Gender characters are marked Experimental.",
                ),
                MenuItem::value(
                    &look_label(j_char, "Jason"),
                    fmt_look(1, j_char, snap.jason_look, snap.jason_look_count, snap.jason_extra_looks),
                    act(TrainerAction::CycleProtagLook(1)),
                    ApplyMode::LiveInstant,
                    "Cycles built-in story outfits (plus Vicki's composed Base Skin)",
                    "Picking an outfit turns Jason's Wardrobe OFF so the game keeps this look.",
                ),
                MenuItem::toggle(
                    "Jason's Wardrobe",
                    snap.jason_wardrobe_on,
                    act(TrainerAction::ToggleProtagWardrobe(1)),
                    ApplyMode::LiveInstant,
                    "ON = in-game shops & wardrobe apply on swapped characters; OFF = keep look above",
                    "M0 Wardrobe, Outfits, Saved Looks & Chase/Lioness Mod also work cleanly on swapped chars!",
                ),
                MenuItem::divider("SCENE & ENGINE"),
                MenuItem::toggle(
                    "Swap Places (No Doubles)",
                    snap.swap_places,
                    act(TrainerAction::ToggleProtagSwapPlaces),
                    ApplyMode::LiveInstant,
                    "NPC you play as appears as Lucia/Jason in story scenes",
                    "Prevents duplicate characters in cutscenes; activates next time scene loads.",
                ),
                MenuItem::toggle(
                    "Save Swap Across Launches",
                    snap.persist_swap,
                    act(TrainerAction::ToggleProtagPersistSwap),
                    ApplyMode::LiveInstant,
                    "OFF (Recommended): Character Swap is session-only — boots vanilla next launch",
                    "Keep OFF so trying a character never auto-saves or auto-swaps Lucia/Jason on your next game launch.",
                ),
                MenuItem::toggle(
                    "Keep Masks & Headgear in Cutscenes",
                    snap.keep_masks_in_cutscenes,
                    act(TrainerAction::ToggleKeepCutsceneMasks),
                    ApplyMode::LiveInstant,
                    "Stops cutscenes & cars from stripping masks, hats, helmets & fursuit heads",
                    "Chase/Apex/Gorilla/Swamp fursuits are auto-protected! Turn ON to keep ANY mask, hat, helmet, bandana, or headgear on Lucia/Jason & swapped characters during cutscenes.",
                ),
                MenuItem::action_btn(
                    "Reset Both to Default",
                    act(TrainerAction::ResetProtagSwapDefaults),
                    ApplyMode::Action,
                    "Restores Lucia & Jason, clears Arthur/fursuits, clothes & all 27 body morphs",
                    "Instantly reverts Protagonist Swap, Custom Characters, Animal Morphs & zeroed physique.",
                ),
                MenuItem::action_btn(
                    "Repair Lucia/Jason Face & Body (Fix Save)",
                    act(TrainerAction::RepairProtagonistFaceAndBody),
                    ApplyMode::Action,
                    "Fixes faceless Lucia/Jason (floating eyes/mouth) — save game once after clicking!",
                    "Forces full native player_story000 head, face, skin & outfit rebuild. Save your game once afterward to permanently un-corrupt the save file.",
                ),
                MenuItem::status(
                    "Built-In Swap Engine",
                    engine_badge,
                    snap.installed && !snap.external_dll_detected,
                    "Alpha 2.0 hooks + Base Skin composer + rendering glitch fixes",
                    snap.note,
                ),
            ]
        }

        SubmenuId::TrainerProtagRoster => {
            use eng::protag_swap as ps;
            let lead = tr.protag_roster_lead.min(1);
            let lead_name = if lead == 0 { "Lucia" } else { "Jason" };
            let group_idx = tr.protag_roster_group.min(PROTAG_ROSTER_GROUPS.len() - 1);
            let roster = ps::roster(lead);
            let active_idx = ps::character_index(lead);
            let indices = filtered_protag_roster_indices(lead, group_idx);
            let total_chars = indices.len();
            let total_pages = total_chars.div_ceil(PROTAG_ROSTER_PAGE_SIZE).max(1);
            let page = tr.protag_roster_page.min(total_pages - 1);
            let start = page * PROTAG_ROSTER_PAGE_SIZE;
            let end = (start + PROTAG_ROSTER_PAGE_SIZE).min(total_chars);

            let mut rows = vec![
                MenuItem::value(
                    "Target Lead",
                    lead_name,
                    act(TrainerAction::CycleProtagRosterLead),
                    ApplyMode::LiveInstant,
                    "Switches which protagonist this 312+ character picker assigns",
                    "Left/Right switches between Lucia and Jason cleanly.",
                ),
                MenuItem::value(
                    "Roster Group",
                    PROTAG_ROSTER_GROUPS[group_idx],
                    act(TrainerAction::CycleProtagRosterGroup),
                    ApplyMode::LiveInstant,
                    "Segregates 312+ story characters by Tested, Recent, Rig Fit & Cross-Gender",
                    "Same-Rig Safe Cast avoids stretched hands; Cross-Gender is experimental.",
                ),
                MenuItem::value(
                    "Page",
                    format!("{} / {}  ({total_chars} chars)", page + 1, total_pages),
                    act(TrainerAction::CycleProtagRosterPage),
                    ApplyMode::LiveInstant,
                    "Paginates 18 story characters per page",
                    "Use Left/Right or Enter to flip pages.",
                ),
                MenuItem::divider(&format!(
                    "{} — {}",
                    lead_name.to_ascii_uppercase(),
                    PROTAG_ROSTER_GROUPS[group_idx].to_ascii_uppercase()
                )),
            ];

            if indices.is_empty() {
                rows.push(MenuItem::status(
                    "No Recent Picks Yet",
                    "EMPTY",
                    false,
                    "Pick any story character from Main Cast or Same-Rig Safe Cast first",
                    "Your 5 most recently chosen story characters are saved here automatically.",
                ));
            } else {
                for &idx in &indices[start..end] {
                    let c = &roster[idx];
                    let is_active = idx == active_idx;
                    let is_cross = ps::other_kind(lead, idx);
                    let grp = ps::group(lead, idx);
                    let badge = if is_active {
                        "ACTIVE".to_owned()
                    } else if c.key == ps::VICKI_KEY {
                        "TESTED • BASE".to_owned()
                    } else if is_cross {
                        "EXP • CROSS-RIG".to_owned()
                    } else {
                        match grp {
                            ps::Group::Own => "DEFAULT".to_owned(),
                            ps::Group::Main => "TESTED".to_owned(),
                            ps::Group::Same => "FIT OK".to_owned(),
                            ps::Group::Unknown => "STORY NPC".to_owned(),
                            ps::Group::Other => "EXP • CROSS-RIG".to_owned(),
                        }
                    };
                    let detail = if is_cross {
                        format!(
                            "Experimental cross-gender rig ({}) • ID: {} • May stretch hands on {lead_name}'s skeleton.",
                            if c.kind == b'm' { "Male look" } else { "Female look" },
                            c.id
                        )
                    } else if c.key == ps::VICKI_KEY {
                        format!("Tested main cast • Includes composed Base Skin look • ID: {}", c.id)
                    } else if c.key == 0 {
                        format!("Restores {lead_name} to vanilla protagonist model.")
                    } else {
                        format!(
                            "Alpha 2.0 story character • ID: {} • Key: 0x{:016X}",
                            c.id, c.key
                        )
                    };
                    rows.push(MenuItem::value(
                        c.name,
                        badge,
                        act(TrainerAction::SelectProtagRosterChar(lead, idx)),
                        ApplyMode::LiveInstant,
                        "Enter applies character immediately (500ms crash-guard + auto fit rebind)",
                        detail,
                    ));
                }
            }
            rows
        }

        SubmenuId::TrainerCustomChars => {
            let packs = eng::custom_char_packs();
            let total_outfits: usize = packs.iter().map(|p| p.outfits.len()).sum();
            let busy = hook::custom_char_apply_busy();
            let status_badge = if busy {
                "APPLYING...".to_owned()
            } else {
                format!(
                    "{} • {} PACK{} • {} OUTFITS",
                    active_metaped_gender_label(tr),
                    packs.len(),
                    if packs.len() == 1 { "" } else { "S" },
                    total_outfits
                )
            };

            let mut rows = vec![MenuItem::status(
                "Custom Character Loader",
                status_badge,
                !packs.is_empty(),
                "Scans M0ModMenu\\characters\\ & <GameRoot>\\characters\\ for character.json packs",
                "Auto-switches Lucia <-> Jason rig if needed, fixes layer order, trims overlapping shoes/beards & locks height/morphs.",
            )];

            for (p_idx, pack) in packs.iter().enumerate() {
                let rig_lbl = match pack.rig_mp_type {
                    0 => "JASON RIG [M]",
                    1 => "LUCIA RIG [F]",
                    _ => "ANY RIG",
                };
                rows.push(MenuItem::divider(&format!(
                    "{}  •  {}  •  TIER {}  •  {}",
                    pack.name.to_ascii_uppercase(),
                    rig_lbl,
                    pack.tier,
                    pack.source_tag
                )));

                for (o_idx, outfit) in pack.outfits.iter().enumerate() {
                    let rig_tag = if pack.rig_mp_type > 1 {
                        match outfit.metaped_type {
                            0 => "M • ",
                            1 => "F • ",
                            _ => "",
                        }
                    } else {
                        ""
                    };
                    let badge = if o_idx == 0 {
                        format!("{rig_tag}DEFAULT • {} ITEMS", outfit.items.len())
                    } else {
                        format!("{rig_tag}{} ITEMS • {}cm", outfit.items.len(), outfit.body_height_cm)
                    };
                    let detail = format!(
                        "{} v{} by {} • Height: {} cm • Fat {:+.2} / Muscle {:+.2} • {} morphs • Enter applies (auto-switches rig if needed).",
                        pack.name,
                        pack.version,
                        pack.author,
                        outfit.body_height_cm,
                        outfit.body_fat,
                        outfit.body_muscle,
                        outfit.granular_morphs.len(),
                    );
                    rows.push(MenuItem::value(
                        &format!("{} — {}", pack.name, outfit.name),
                        badge,
                        act(TrainerAction::ApplyCustomCharOutfit(p_idx, o_idx)),
                        ApplyMode::Action,
                        "Press Enter to equip character outfit, physique & morphs cleanly",
                        detail,
                    ));
                }
            }

            rows.push(MenuItem::divider("RESTORE & PACK MANAGEMENT"));
            rows.push(MenuItem::action_btn(
                "Restore Original Character & Physique",
                act(TrainerAction::RestoreOriginalFromCustomChar),
                ApplyMode::Action,
                "Restores original protagonist skin, default outfit & vanilla height/body morphs",
                "Reverses any auto Lucia -> Jason rig swap and resets body sliders to 0.",
            ));
            rows.push(MenuItem::action_btn(
                "Reload Custom Character Packs",
                act(TrainerAction::ReloadCustomCharPacks),
                ApplyMode::Action,
                "Rescans characters\\*\\character.json + outfits\\*.json on disk live",
                "Edit or drop new character packs on disk and click here — no restart needed!",
            ));
            rows
        }

        SubmenuId::TrainerAnimals => {
            let w3 = hook::wave3_status();
            let all_animals = collect_animal_catalog();
            let filt_idx = tr.animal_filter_idx.min(ANIMAL_FILTERS.len() - 1);
            let mode_idx = tr.animal_mode_idx.min(ANIMAL_ACTION_MODES.len() - 1);
            let filt_name = ANIMAL_FILTERS[filt_idx];
            let mode_name = ANIMAL_ACTION_MODES[mode_idx];
            let anml_photo_cnt = crate::veh_preview::mapped_animal_count();
            let filtered: Vec<&AnimalEntry> = all_animals
                .iter()
                .filter(|a| filt_idx == 0 || a.group_idx == filt_idx)
                .collect();

            let mut rows = vec![
                MenuItem::action_btn(
                    "Restore Human (Jason / Lucia)",
                    act(TrainerAction::RestoreHumanSkin),
                    ApplyMode::Action,
                    if w3.is_animal_player {
                        "Currently morphed as an animal — click to turn back human!"
                    } else {
                        "Instantly restores your original human protagonist skin"
                    },
                    "Clears animal morph and returns cleanly to Jason or Lucia.",
                ),
                MenuItem::segmented(
                    "Click Action Mode",
                    mode_name,
                    mode_idx,
                    ANIMAL_ACTION_MODES.len(),
                    act(TrainerAction::CycleAnimalActionMode),
                    ApplyMode::LiveInstant,
                    "Choose whether selecting an animal transforms YOU or spawns a loyal pet",
                    "Play As (Morph) turns you into the animal; Summon Pet spawns an invincible companion.",
                ),
                MenuItem::toggle(
                    "Smooth Animal Controls",
                    hook::animal_control_assist_enabled(),
                    act(TrainerAction::ToggleAnimalControlAssist),
                    ApplyMode::LiveInstant,
                    "Camera-aligned turning, predator sprint [Shift/A], flight & 3D swimming",
                    "Fixes sluggish AI animal turning, refills stamina & prevents curb ragdolls.",
                ),
                MenuItem::toggle(
                    "Animal Jump [Space / X]",
                    hook::animal_jump_enabled(),
                    act(TrainerAction::ToggleAnimalJump),
                    ApplyMode::LiveInstant,
                    "Smooth physics leap while playing as land animals (or hold to fly as birds)",
                    "Press Spacebar or Gamepad X/Square to leap — Shift/A sprints without jumping!",
                ),
                MenuItem::toggle(
                    "Bite / Pounce & Roar [F / LMB]",
                    hook::npc_animal_attack_hotkey(),
                    act(TrainerAction::ToggleAnimalBiteHotkey),
                    ApplyMode::LiveInstant,
                    "Predator pounce, maul damage & species roar on F, LMB, R, RT, or B",
                    "Works with or without a nearby target and won't cancel while sprinting forward!",
                ),
                MenuItem::toggle(
                    "Ride Nearest Animal / Ped",
                    eng::is_loop_ex(hook::LOOP_EX_ANIMAL_RIDE),
                    act(TrainerAction::ToggleRideNearestAnimal),
                    ApplyMode::LiveInstant,
                    "Mounts the closest animal or ped within 18m (WASD + Shift to steer)",
                    "Click again anytime to dismount cleanly.",
                ),
                MenuItem::action_btn(
                    "Randomize Fur / Coat Variation",
                    act(TrainerAction::RandomizeAnimalVariation),
                    ApplyMode::Action,
                    "Cycles coat color, pattern, or texture variant on your current animal",
                    "Works on both animals and human peds live.",
                ),
                MenuItem::divider(&format!("ANIMAL CATALOG ({})", filtered.len())),
                MenuItem::segmented(
                    "Species Category",
                    filt_name,
                    filt_idx,
                    ANIMAL_FILTERS.len(),
                    act(TrainerAction::CycleAnimalFilter),
                    ApplyMode::LiveInstant,
                    "Filter GTA VI animals by species group (Predators, Dogs, Birds, Sharks...)",
                    format!(
                        "Showing {} of {} GTA VI animals ({} wildlife photos ready).",
                        filtered.len(),
                        all_animals.len(),
                        anml_photo_cnt
                    ),
                ),
            ];

            if filtered.is_empty() {
                rows.push(MenuItem::status(
                    "Animal Database Empty",
                    "RELOAD",
                    false,
                    "names.json not loaded yet — check Larp\\M0ModMenu\\trainer\\names.json",
                    "Run M0-Mod-Menu-Larp.exe or open Engine & Hook Status -> Reload.",
                ));
            } else {
                for a in filtered.iter().take(280) {
                    let subtitle = if mode_idx == 1 {
                        "Summons an invincible pet companion • Live photo from ttdb_ui.ttpf"
                    } else if a.aquatic {
                        "Aquatic morph — WASD + Space/Ctrl to swim 3D • Live photo from ttdb_ui.ttpf"
                    } else if a.group_idx == 4 {
                        "Bird morph — hold Space/X to fly & glide • Live photo from ttdb_ui.ttpf"
                    } else {
                        "Play as this animal • Shift/A=Sprint • Space/X=Jump • F/LMB=Bite"
                    };
                    let tag = ANIMAL_FILTERS[a.group_idx.min(ANIMAL_FILTERS.len() - 1)];
                    rows.push(MenuItem::action_btn(
                        &a.label,
                        act(TrainerAction::SelectAnimal(a.hash64, a.aquatic)),
                        ApplyMode::Action,
                        subtitle,
                        format!(
                            "{tag}{}  •  Hash: 0x{:016X}",
                            if a.model.is_empty() {
                                String::new()
                            } else {
                                format!("  •  {}", a.model)
                            },
                            a.hash64
                        ),
                    ));
                }
            }
            rows
        }

        SubmenuId::TrainerStatus => {
            let coords = st
                .world
                .player_xyz
                .map(|c| format!("{:.0}, {:.0}, {:.0}", c[0], c[1], c[2]))
                .unwrap_or_else(|| "Waiting for world".into());
            let hp = st
                .health
                .map(|(cur, max)| format!("{cur:.0} / {max:.0}"))
                .unwrap_or_else(|| "--".into());
            let hook_pill = if st.attached {
                match eng::hook::attach_mode_label() {
                    "chained" => "ATTACHED (CHAIN)",
                    "fallback tick" => "ATTACHED (ALT)",
                    _ => "ATTACHED",
                }
            } else if st.status_note.starts_with("Build mismatch") {
                "BUILD MISMATCH"
            } else if st.title_base != 0 {
                "HOOK PENDING"
            } else {
                "STANDBY"
            };
            vec![
                MenuItem::status(
                    "Engine Hook",
                    hook_pill,
                    st.attached,
                    "5-byte CALL rel32 main-thread tick dispatcher",
                    st.status_note.clone(),
                ),
                MenuItem::status(
                    "RVA Database",
                    if st.rvas_loaded {
                        format!("{} RVAs", st.rva_count)
                    } else {
                        "MISSING".into()
                    },
                    st.rvas_loaded,
                    "Loaded from Larp\\M0ModMenu\\trainer\\rvas.json",
                    "Schema v37 verified Xbox 1.0.2.1 title offsets.",
                ),
                MenuItem::status(
                    "Title Base / Ticks",
                    if st.title_base != 0 {
                        if st.attached {
                            format!("0x{:X} ({})", st.title_base, st.ticks)
                        } else {
                            format!("0x{:X} (hook standby)", st.title_base)
                        }
                    } else {
                        "Pending launch".into()
                    },
                    st.title_base != 0,
                    "Mapped game_scarlett_master.exe image base",
                    "Auto-attaches smoothly once Larp loads GTA VI.",
                ),
                MenuItem::status(
                    "Player Coords / HP",
                    format!("{coords} | HP {hp}"),
                    st.world.player_xyz.is_some(),
                    "Live world telemetry updated every 250ms",
                    format!(
                        "Wanted: {}★  •  Active Cheats: {}  •  Vehicle: {}",
                        st.wanted_level,
                        st.active_cheats,
                        if st.world.in_vehicle { "Yes" } else { "On Foot" }
                    ),
                ),
                MenuItem::status(
                    "Live Catalogs",
                    format!(
                        "{}V / {}W / {}P / {}L",
                        st.vehicle_count, st.weapon_count, st.ped_count, st.location_count
                    ),
                    st.location_count > 0,
                    "Vehicles / Weapons / Peds / World Atlas Locations",
                    "Vehicles, weapons & peds auto-populate from RAM in-world.",
                ),
                MenuItem::status(
                    "Protagonist Swap",
                    if eng::protag_swap::is_installed() {
                        "MERGED LIVE"
                    } else {
                        "MERGED WAIT"
                    },
                    eng::protag_swap::is_installed(),
                    "Built into [F4] Trainer — no standalone DLL or F5 clash",
                    "Insert=Boost | F4=Trainer+Swap | F6=Waypoint | F7-F10=Larp.",
                ),
                {
                    let mod_rep = eng::mod_compat::scan_installed_mods_cached();
                    MenuItem::status(
                        "Installed Mods Health",
                        mod_rep.short_badge(),
                        mod_rep.is_clean(),
                        "Read-only conflict & dependency scan across mods/ and plugins/",
                        mod_rep.summary_line(),
                    )
                },
                MenuItem::divider("MAINTENANCE"),
                MenuItem::value(
                    "Language / Dil / 语言",
                    lang.name(),
                    ItemAction::CycleLanguage,
                    ApplyMode::LiveInstant,
                    "Switch UI language live (English / Türkçe / 简体中文)",
                    "Saved to M0Config.ini — also works in F4-Only & Standalone mode.",
                ),
                MenuItem::action_btn(
                    "Reload rvas.json & names.json",
                    act(TrainerAction::ReloadTrainerFiles),
                    ApplyMode::Action,
                    "Hot-reloads RVAs, names, and re-scans live pools",
                    "No game restart required after updating trainer data files.",
                ),
                MenuItem::action_btn(
                    "Fix World Interaction Prompts",
                    act(TrainerAction::FixWorldPrompts),
                    ApplyMode::Action,
                    "Recovers stuck door/shop/car prompts instantly",
                    "Safe 1-click prompt recovery if a mission script hangs.",
                ),
            ]
        }

        SubmenuId::TrainerGoofyHub => {
            let snap = eng::chaos_hud_snapshot();
            let manifest = eng::goofy_manifest();
            let (avail, total) = manifest.availability_counts();
            let managed = eng::goofy_managed_entity_count();
            let auto_sober = eng::is_auto_sober_guard_enabled();
            let status_val = if snap.enabled {
                format!("CHAOS ({} active)", snap.slots.len())
            } else {
                format!("READY ({avail}/{total} • {managed}/32)")
            };
            vec![
                MenuItem::status(
                    "M0 Chaos Engine",
                    status_val,
                    avail > 0,
                    "Arbitrated channels + 32-entity ring buffer + indoor clearance guard",
                    "Hotkeys: Ctrl+F4 Roll Chaos | Ctrl+F5 Sober Up | Ctrl+F6 Repeat Last.",
                ),
                MenuItem::divider("INSTANT CHAOS"),
                MenuItem::action_btn(
                    "Sober Up & Reset All Goofy Mods [Ctrl+F5]",
                    act(TrainerAction::SoberUpAllGoofy),
                    ApplyMode::Action,
                    "1-click panic reset restoring character, outfit, body morphs & VanillaBaseline",
                    "Stops Chaos Roulette, Trips, Super-Hot, restores morphed Goofy characters & clears spawns.",
                ),
                MenuItem::toggle(
                    "Auto-Sober on Wasted / Cutscene",
                    auto_sober,
                    act(TrainerAction::ToggleAutoSoberGuard),
                    ApplyMode::LiveInstant,
                    "Automatically resets goofy physics/scale on death so cameras never desync",
                    "Recommended ON — prevents Wasted/Busted softlocks.",
                ),
                MenuItem::divider("6 GOOFY & SHADY PILLARS"),
                MenuItem::submenu_badge(
                    "1. Chaos Roulette (Timed Mod)",
                    SubmenuId::TrainerChaosRoulette,
                    if snap.enabled { "LIVE" } else { "24 FX" },
                    snap.enabled,
                    ApplyMode::LiveInstant,
                    "Multi-slot M0 Chaos Roulette (1-4 slots), Meta-Effects & News Banner",
                    "Compatible effects stack cleanly while Sky/Time/Gravity/Scale conflicts auto-evict.",
                ),
                MenuItem::submenu(
                    "2. Florida Man & Body Freak-Show",
                    SubmenuId::TrainerFloridaMan,
                    ApplyMode::Action,
                    "Leonida cryptids, Naked John, Identity Theft, Handcuff/Carry & 7 Body Morphs",
                    "Spawn or morph into cursed NPCs, steal outfits, or sculpt Gigachad / Tiny Goblin.",
                ),
                MenuItem::submenu(
                    "3. Cursed Rides & Car Mayhem",
                    SubmenuId::TrainerCursedRides,
                    ApplyMode::Action,
                    "Rocket Wheelchair, Taco Plow, Swamp Airboat, Tow Magnet & Meme Plates",
                    "Async 60-tick vehicle setup applies plates, RGB paint/neon & physics cleanly.",
                ),
                MenuItem::submenu(
                    "4. Shady Black Market & Trips",
                    SubmenuId::TrainerBlackMarket,
                    ApplyMode::LiveInstant,
                    "Acid, Purple Drank, Bath Salts, Super-Hot Time & real GTA VI Stash Packs",
                    "Ref-counted EffectChannel arbitrator lets trips stack & unwind losslessly!",
                ),
                MenuItem::submenu(
                    "5. Dance Flashmobs & Joke Arsenal",
                    SubmenuId::TrainerFlashmobArsenal,
                    ApplyMode::Action,
                    "Street Twerk / Pole / Rave Flashmobs, Manure Spray, Breathe Fire & Black Hole",
                    "Streams clip dicts once and animates up to 28 nearby street NPCs simultaneously!",
                ),
                MenuItem::submenu(
                    "6. Rainbomizer & Street Disasters",
                    SubmenuId::TrainerDisasters,
                    ApplyMode::LiveInstant,
                    "Full Rainbomizer, Gator Invasion, Strip Club Party, Anti-Grav & 6-Star Lock",
                    "Transform Leonida streets into pure unpredictable comedy.",
                ),
            ]
        }

        SubmenuId::TrainerChaosRoulette => {
            let snap = eng::chaos_hud_snapshot();
            let prof_lbl = CHAOS_PROFILES
                .get(tr.chaos_profile_idx)
                .map(|p| p.0)
                .unwrap_or("Off");
            let live_txt = if snap.enabled {
                format!(
                    "{} active • Next {:.0}s • #{}",
                    snap.slots.len(),
                    snap.next_roll_secs.ceil(),
                    snap.total_rolled
                )
            } else {
                format!("Idle • Total rolled: {}", snap.total_rolled)
            };
            vec![
                MenuItem::status(
                    "Chaos Roulette Status",
                    live_txt,
                    snap.enabled,
                    "Multi-slot scheduler (MAX_ACTIVE_SLOTS = 4) with conflict-group arbitration",
                    if snap.headline.is_empty() {
                        "Pick a Chaos Profile below or press Ctrl+F4 anytime for an instant roll!".into()
                    } else {
                        snap.headline.clone()
                    },
                ),
                MenuItem::segmented(
                    "Chaos Roulette Profile",
                    prof_lbl,
                    tr.chaos_profile_idx.min(CHAOS_PROFILES.len() - 1),
                    CHAOS_PROFILES.len(),
                    act(TrainerAction::CycleChaosProfile),
                    ApplyMode::LiveInstant,
                    "Off | 15s Insane (4 Slots) | 25s Classic (2) | 30s Classic (3) | 40s Chill (1)",
                    "Use Left/Right or Enter to switch timer cadence and simultaneous slot cap.",
                ),
                MenuItem::toggle(
                    "M0 Chaos News Banner",
                    tr.chaos_news_chyron,
                    act(TrainerAction::ToggleChaosNewsChyron),
                    ApplyMode::LiveInstant,
                    "Displays live breaking news chaos headlines at bottom-center",
                    "Zero-RVA Vice Glass overlay strip synced to every rolled chaos effect.",
                ),
                MenuItem::action_btn(
                    "Roll 1 Random Effect Now! [Ctrl+F4]",
                    act(TrainerAction::RollChaosEffectNow),
                    ApplyMode::Action,
                    "Rolls 1 random effect immediately from the 24-effect M0 Chaos pool",
                    "Whale Drop, 2-Headed Gators, Twerk Flashmob, Acid Sky, Super-Hot, Tiny Ant-Man...",
                ),
                MenuItem::divider("META-EFFECTS"),
                MenuItem::action_btn(
                    "Combo Time! (3 Rapid Effects)",
                    act(TrainerAction::TriggerChaosMetaCombo),
                    ApplyMode::Action,
                    "Triggers 3 back-to-back random effects spaced over 6 seconds",
                    "Classic Chaos Mod combo burst — compatible slots stack automatically!",
                ),
                MenuItem::action_btn(
                    "Refill All Active Timers",
                    act(TrainerAction::TriggerChaosMetaRefill),
                    ApplyMode::Action,
                    "Resets remaining duration on every currently running chaos bar to 100%",
                    "Keep your favorite stacked chaos combo going longer!",
                ),
                MenuItem::action_btn(
                    "Clear Active Chaos Effects",
                    act(TrainerAction::TriggerChaosMetaClear),
                    ApplyMode::Action,
                    "Cleanly expires & reverts all active timed slots without stopping the loop",
                    "Restores arbitrated channels cleanly via VanillaBaseline.",
                ),
            ]
        }

        SubmenuId::TrainerFloridaMan => {
            let m = eng::goofy_manifest();
            let mode_lbl = FL_MAN_MODES.get(tr.fl_man_mode_idx).copied().unwrap_or("Spawn Ahead");
            let body_lbl = FREAK_BODY_PRESETS.get(tr.freak_body_idx).copied().unwrap_or("Normal");
            let walk_lbl = WALK_STYLES.get(tr.walk_style_idx).copied().unwrap_or("Normal");
            let vocal_lbl = VOCAL_STYLES.get(tr.vocal_idx).map(|v| v.0).unwrap_or("Taunt");
            vec![
                MenuItem::divider("FLORIDA MAN & CRYPTIDS"),
                MenuItem::value(
                    "Character Action Mode",
                    mode_lbl,
                    act(TrainerAction::CycleFlManMode),
                    ApplyMode::LiveInstant,
                    "Switch between spawning the character ahead or morphing into them",
                    "Works for both Leonida cryptids and cursed NPCs.",
                ),
                manifest_ped_btn(&m.ped_naked_john, "Naked John", false, "Leonida's most notorious streaker", "Real GTA VI ped from names.json."),
                manifest_ped_btn(&m.ped_two_headed_gator, "Two-Headed Alligator", false, "Grassrivers mutated swamp legend", "Spawn or morph into the 2-Headed Gator."),
                manifest_ped_btn(&m.ped_mutated_croc, "Mutated Crocodile", false, "Radioactive Grassrivers apex predator", "Spawn or play as Mutated Crocodile."),
                manifest_ped_btn(&m.ped_mermaid, "Formaldehyde Mermaid", true, "Cursed Leonida museum cryptid", "Aquatic-safe morph or street spawn."),
                manifest_ped_btn(&m.ped_swamp_cult, "Swamp Cultist", false, "Gullet Marsh secret cult member", "Real GTA VI event ped."),
                manifest_ped_btn(&m.ped_strip_dancer, "Strip Club Dancer", false, "Mariana County club dancer", "Pair with Twerk or Pole Dance flashmob!"),
                manifest_ped_btn(&m.ped_jimmy, "Jimmy De Santa", false, "Classic GTA cameo ped", "Real names.json cameo."),
                manifest_ped_btn(&m.ped_chimpanzee, "Western Chimpanzee", false, "Return to monke in Vice City", "Real GTA VI animal ped."),
                MenuItem::divider("IDENTITY THEFT & SHENANIGANS"),
                MenuItem::action_btn("Steal Nearest NPC's Skin", act(TrainerAction::StealNearestNpcSkin), ApplyMode::Action, "Instantly morphs you into the closest street NPC", "Uses verified BecomeNearestNpc native swap."),
                MenuItem::action_btn("Randomize My Skin & Outfit", act(TrainerAction::RandomizeMySkinOutfit), ApplyMode::Action, "Rolls a random ped & chaotic wardrobe seed", "Instant cursed drip."),
                MenuItem::action_btn("Handcuff Nearest NPC", act(TrainerAction::RestrainNearestNpc), ApplyMode::Action, "Restrains the closest pedestrian in handcuffs", "Use Uncuff below to release."),
                MenuItem::action_btn("Uncuff Nearest NPC", act(TrainerAction::UnrestrainNearestNpc), ApplyMode::Action, "Releases cuffs from the closest NPC", "Restores normal AI."),
                MenuItem::action_btn("Carry / Piggyback Nearest NPC", act(TrainerAction::ToggleCarryNearestNpc), ApplyMode::Action, "Picks up or drops the nearest NPC over your shoulder", "Run around Vice City carrying anyone!"),
                MenuItem::action_btn("Strip Nearby NPCs", act(TrainerAction::StripNearbyNpcs), ApplyMode::Action, "Strips outfits off nearby pedestrians", "Single-player comedy chaos."),
                MenuItem::toggle("Nudist City (World NPCs)", eng::is_loop_ex(hook::LOOP_EX_STRIP_WORLD_NPCS), act(TrainerAction::ToggleNudistCity), ApplyMode::LiveInstant, "Continuously strips ambient street NPCs as they stream in", "Toggle OFF or Sober Up to stop."),
                MenuItem::toggle(
                    "Chase & Lioness Fursuit Mod (City)",
                    eng::is_loop_ex(hook::LOOP_EX_BURKA_MODE),
                    act(TrainerAction::ToggleBurkaMode),
                    ApplyMode::LiveInstant,
                    "Swaps female player (Lucia) & female world NPCs into Chase (Fox) and Apex (Lioness) fursuits",
                    format!(
                        "{} • {} • Swapped: {} (pick Style/Scope in Wardrobe & Outfits)",
                        m0_trainer_engine::wardrobe::BURKA_STYLE_NAMES[hook::burka_mode_style() as usize % m0_trainer_engine::wardrobe::BURKA_STYLE_NAMES.len()],
                        m0_trainer_engine::wardrobe::BURKA_SCOPE_NAMES[hook::burka_mode_scope() as usize % m0_trainer_engine::wardrobe::BURKA_SCOPE_NAMES.len()],
                        hook::burka_dressed_count()
                    ),
                ),
                MenuItem::divider("BODY FREAK-SHOW & VOICE"),
                MenuItem::value("Body Freak Preset", body_lbl, act(TrainerAction::CycleFreakBodyPreset), ApplyMode::LiveInstant, "Normal | Gigachad | Balloon | Slenderman | Tiny Goblin | Titan | BBL", "Arbitrated via EffectChannel — resets cleanly with Sober Up!"),
                MenuItem::value("Walk Style", walk_lbl, act(TrainerAction::CycleWalkStyle), ApplyMode::LiveInstant, "Normal | Swagger | Drunk | Injured | Gangster", "Applies live movement clipset."),
                MenuItem::value("Vocalizer (Press Enter)", vocal_lbl, act(TrainerAction::CycleVocalize), ApplyMode::Action, "Taunt | Curse | Insult | Roar | Bark | Scream", "Left/Right picks line; Enter shouts it!"),
                MenuItem::toggle("Street Trash-Talk Chaos", eng::is_loop_ex(hook::LOOP_EX_STREET_VOCAL_CHAOS), act(TrainerAction::ToggleStreetVocalChaos), ApplyMode::LiveInstant, "Makes nearby street NPCs randomly curse, taunt & roar", "Runs safely at 1 Hz."),
            ]
        }

        SubmenuId::TrainerCursedRides => {
            let m = eng::goofy_manifest();
            let plate_lbl = MEME_PLATES.get(tr.meme_plate_idx).copied().unwrap_or("FL MAN");
            let att_lbl = SPOONER_ATTACH_PRESETS
                .get(tr.spooner_attach_idx)
                .copied()
                .unwrap_or("Ramp Bumper");
            vec![
                MenuItem::divider("1-CLICK CURSED RIDE PRESETS"),
                manifest_cursed_veh_btn(&m.veh_wheelchair, 0, "Turbo Rocket Wheelchair (YEET 69)", "6x power + RGB paint/neon + Horn Boost + Car Jump", "Async 60-tick setup guarantees plate & boosts stick!"),
                manifest_cursed_veh_btn(&m.veh_taco_van, 1, "Taco Truck Ramp Plow (TACO420)", "4x power + Ramp Plow + Horn Boost", "Fling traffic like bowling pins."),
                manifest_cursed_veh_btn(&m.veh_airboat, 2, "Florida Swamp Airboat (FL MAN)", "5x power + Drive on Water + Car Jump", "Authentic Grassrivers street menace."),
                manifest_cursed_veh_btn(&m.veh_tow_ring, 3, "Inflatable Tow Ring of Doom", "6x power + RGB Neon + Drive on Water", "The most cursed ride in Leonida."),
                manifest_cursed_veh_btn(&m.veh_caddy, 4, "Grandpa's Turbo Golf Cart (PAR 420)", "8x power + Ice Drift + Horn Boost", "200 MPH Vice Links terror."),
                manifest_cursed_veh_btn(&m.veh_bulldozer, 5, "Bulldozer Chaos Rig (M0 GOD)", "5x power + Ramp Plow + Horn Boost", "Unstoppable downtown demolition."),
                manifest_cursed_veh_btn(&m.veh_airtug, 6, "Airtug Micro-Monster (SUS 420)", "8x power + Car Jump + RGB Paint", "Tiny airport tractor with rocket thrust."),
                MenuItem::divider("UNTAPPED CAR MAYHEM TOGGLES"),
                MenuItem::toggle("Vehicle Rockets / Guns", eng::is_loop(hook::LOOP_VEH_WEAPONS), act(TrainerAction::ToggleVehWeapons), ApplyMode::LiveInstant, "Fire rockets/explosive rounds directly from your car", "Works on any vehicle including the Wheelchair!"),
                MenuItem::toggle("Tow Magnet (Drag Cars)", eng::is_loop_ex(hook::LOOP_EX_VEH_TOW_MAGNET), act(TrainerAction::ToggleVehTowMagnet), ApplyMode::LiveInstant, "Magnetically tethers & drags nearby traffic behind you", "Instant rolling wrecking ball."),
                MenuItem::toggle("Slam Stance Lowrider", eng::is_loop_ex(hook::LOOP_EX_VEH_SLAM_STANCE), act(TrainerAction::ToggleVehSlamStance), ApplyMode::LiveInstant, "Drops suspension into extreme slammed lowrider stance", "Live physics suspension tweak."),
                MenuItem::toggle("Ghost Rider Flaming Wheels", eng::is_loop_ex(hook::LOOP_EX_GHOST_RIDER), act(TrainerAction::ToggleGhostRider), ApplyMode::LiveInstant, "Ignites vehicle tires in continuous hellfire trails", "Zero vehicle self-damage when Veh God is on."),
                MenuItem::toggle("Invisible Mermaid-Man Car", eng::is_loop(hook::LOOP_VEH_INVISIBLE), act(TrainerAction::ToggleVehInvisible), ApplyMode::LiveInstant, "Turns your vehicle invisible while you float in the air", "Classic SpongeBob invisible boatmobile."),
                MenuItem::toggle("Zero-Friction Ice Drift", tr.veh_ice_drift, act(TrainerAction::ToggleVehIceDrift), ApplyMode::LiveInstant, "Sets drift mode ON and tire grip to 0.25x ice", "Toggle OFF to restore 1.0x grip."),
                MenuItem::value("Meme License Plate", plate_lbl, act(TrainerAction::CycleMemePlate), ApplyMode::Action, "FL MAN | M0 GOD | SUS 420 | YEET 69 | BYE COP | NO CAP", "Applies immediately to your active or last vehicle."),
                MenuItem::divider("SPOONER CONTRAPTIONS"),
                MenuItem::value("Spooner Quick-Attach Preset", att_lbl, act(TrainerAction::CycleSpoonerQuickAttach), ApplyMode::Action, "Ramp Bumper | Roof Mount | Player Hat | Carry Ahead", "Press Enter to attach selected Spooner object!"),
                MenuItem::action_btn("Spawn Random Prop at Crosshair", act(TrainerAction::SpawnRandomPropCrosshair), ApplyMode::Action, "Drops a random physics prop 2.5m above your aim point", "Great for makeshift barricades & chaos."),
                MenuItem::action_btn("Detach All Spooner Objects", act(TrainerAction::SpoonerDetachAllNow), ApplyMode::Action, "Cleanly detaches all glued Spooner contraptions", "Instant reset."),
            ]
        }

        SubmenuId::TrainerBlackMarket => {
            let m = eng::goofy_manifest();
            let bag_lbl = LOOT_BAG_TYPES.get(tr.loot_bag_idx).copied().unwrap_or("Off");
            vec![
                MenuItem::divider("COMPOSABLE TRIPS (ARBITRATED)"),
                MenuItem::toggle("Acid / Shrooms Trip", eng::is_loop_ex(hook::LOOP_EX_TRIP_ACID), act(TrainerAction::ToggleTripAcid), ApplyMode::LiveInstant, "Rainbow cycling sky + breathing 72-96° FOV + drunk sway", "Ref-counted via EffectArbitrator — restores baseline cleanly on OFF!"),
                MenuItem::toggle("Purple Drank (Lean) Mode", eng::is_loop_ex(hook::LOOP_EX_TRIP_LEAN), act(TrainerAction::ToggleTripLean), ApplyMode::LiveInstant, "Purple sky tint + 0.55x dreamy slow-mo + 0.45x floaty gravity", "Stacks safely with Super-Hot or Chaos without losing 0.55x!"),
                MenuItem::toggle("Bath Salts / Anabolics Overdrive", eng::is_loop_ex(hook::LOOP_EX_TRIP_BATH_SALTS), act(TrainerAction::ToggleTripBathSalts), ApplyMode::LiveInstant, "Crimson sky + Gigachad morph + Super Run + Super Punch + Unflinchable", "Full Florida Man boss mode."),
                MenuItem::toggle("Drunk Mode", eng::is_loop(hook::LOOP_DRUNK_MODE), act(TrainerAction::ToggleDrunkMode), ApplyMode::LiveInstant, "Classic GTA wasted ragdoll wobble & camera sway", "Pure native drunk state."),
                MenuItem::toggle("Super-Hot Time (Move = Time)", eng::is_loop_ex(hook::LOOP_EX_SUPER_HOT), act(TrainerAction::ToggleSuperHotTime), ApplyMode::LiveInstant, "Time slows to 0.15x when standing still and speeds to 1.0x as you move", "Works on foot AND inside vehicles!"),
                MenuItem::toggle("Night Vision Goggles FX", tr.nightvision_on, act(TrainerAction::ToggleNightvisionFx), ApplyMode::LiveInstant, "Native green night-vision shader pass", "Zero performance cost."),
                MenuItem::toggle("Thermal Vision FX", tr.thermal_on, act(TrainerAction::ToggleThermalFx), ApplyMode::LiveInstant, "Native heat-signature predator vision", "Spot every NPC through walls/foliage."),
                MenuItem::divider("SHADY STASH PACKS (REAL GTA VI ITEMS)"),
                if !m.street_stash_items().is_empty() {
                    MenuItem::action_btn("Give Street Stash Pack", act(TrainerAction::GiveStreetStashPack), ApplyMode::Action, "Acid, Shrooms, Molly, Purple Drank, Cocaine, Weed, Joint, Vape & Anabolics", "Adds authentic GTA VI inventory items via GiveInventoryItem.")
                } else {
                    MenuItem::status("Give Street Stash Pack", "N/A", false, "Stash items missing from names.json", "Gracefully disabled.")
                },
                if !m.heist_kit_items().is_empty() {
                    MenuItem::action_btn("Give Heist & Burglar Kit", act(TrainerAction::GiveHeistKitPack), ApplyMode::Action, "Key Cloner, Lockpick, Stash Bag of Cash, Gold & Diamond Chain", "Real heist tools & loot items.")
                } else {
                    MenuItem::status("Give Heist & Burglar Kit", "N/A", false, "Heist items missing from names.json", "Gracefully disabled.")
                },
                if !m.booze_munchies_items().is_empty() {
                    MenuItem::action_btn("Give Booze & Munchies Pack", act(TrainerAction::GiveBoozeMunchiesPack), ApplyMode::Action, "Macbeth Whiskey, Champagne, Barracho Beer, Belial Hot Sauce & Donut", "Full Leonida party pack.")
                } else {
                    MenuItem::status("Give Booze & Munchies Pack", "N/A", false, "Consumable items missing from names.json", "Gracefully disabled.")
                },
                MenuItem::value("Functional Loot Bag", bag_lbl, act(TrainerAction::CycleLootBag), ApplyMode::Action, "Off | Backpack | Duffel | Stash Bag | Explosives | Briefcase | Cooler", "Equips a visible 3D bag on your character's back."),
            ]
        }

        SubmenuId::TrainerFlashmobArsenal => {
            let m = eng::goofy_manifest();
            vec![
                MenuItem::divider("STREET FLASHMOBS (UP TO 28 NPCS)"),
                manifest_anim_btn(&m.anim_twerk, "Twerk-Pocalypse Flashmob", "Player + up to 28 nearby NPCs start twerking simultaneously", "Streams clip dictionary once, zero hitch!"),
                manifest_anim_btn(&m.anim_pole_dance, "Strip Club Pole Dance Mob", "Turns the whole sidewalk into Delights Cabaret", "Loops cleanly across ped_pool."),
                manifest_anim_btn(&m.anim_techno_rave, "Vice Techno Rave Mob", "Max-energy rave dance party within 45m", "Pair with Acid Sky & Fireworks!"),
                manifest_anim_btn(&m.anim_cringe_dance, "Cringe Awkward Dance Mob", "Everyone does peak awkward hip-hop moves", "Pure comedy clips."),
                manifest_anim_btn(&m.anim_drunk_dance, "Drunk Street Dance Mob", "Stumbling bar-close dance choreography", "Everyone within 45m joins."),
                manifest_anim_btn(&m.anim_pushups, "Fitness Cult (Pushups)", "Instant outdoor Leonida bootcamp", "Up to 28 NPCs drop and give you 20."),
                manifest_anim_btn(&m.anim_yoga, "Sidewalk Yoga Cult", "Synchronized Zen meditation in traffic", "Peaceful chaos."),
                MenuItem::action_btn("Mass Surrender (Hands Up)", act(TrainerAction::MassSurrenderFlashmob), ApplyMode::Action, "Forces everyone within 60m to put their hands in the air", "Instant stick-up energy."),
                manifest_anim_btn(&m.anim_sleep_ground, "Mass Sleep Face Down", "Knocks the entire block out cold face-down on the pavement", "Looks like an alien abduction."),
                MenuItem::action_btn("Stop All Animations", act(TrainerAction::StopAllFlashmobAnims), ApplyMode::Action, "Clears your current scripted dance/emote immediately", "Back to normal controls."),
                MenuItem::divider("JOKE ARSENAL & SUPERPOWERS"),
                if !m.joke_pack_weapons().is_empty() {
                    MenuItem::action_btn("Equip Florida Man Joke Pack", act(TrainerAction::EquipJokeWeaponPack), ApplyMode::Action, "Manure Spray, Wheee Disc, Football, Easter Egg, Coil Shocker, Golf Club...", "Grants 11 verified comedy weapons from names.json.")
                } else {
                    MenuItem::status("Equip Florida Man Joke Pack", "N/A", false, "Joke weapons missing from names.json", "Gracefully disabled.")
                },
                if m.wep_manure_spray.available {
                    MenuItem::action_btn("Give Manure Spray (Poop Sprayer)", act(TrainerAction::GiveManureSpray), ApplyMode::Action, "Equips the legendary Manure Spray directly into your hand", "Real GTA VI weapon hash 0x85E41350.")
                } else {
                    MenuItem::status("Give Manure Spray (Poop Sprayer)", "N/A", false, "Weapon hash unavailable in names.json", "Gracefully disabled.")
                },
                MenuItem::action_btn("Arm Nearby NPCs (Joke / Chaos)", act(TrainerAction::ArmNearbyNpcsJoke), ApplyMode::Action, "Hands Manure Spray / Joke weapons to up to 16 nearby pedestrians", "Watch the neighborhood lose its mind."),
                MenuItem::action_btn("Disarm Everyone Nearby", act(TrainerAction::DisarmNearbyNpcsNow), ApplyMode::Action, "Strips weapons from up to 24 nearby NPCs", "Instant fistfight arena."),
                MenuItem::toggle("Breathe Fire", eng::is_loop_ex(hook::LOOP_EX_BREATHE_FIRE), act(TrainerAction::ToggleBreatheFire), ApplyMode::LiveInstant, "Spew a jet of flame straight from your mouth", "Hold F (keyboard) or RB (controller) to breathe fire."),
                MenuItem::toggle("Flaming Hands PTFX", eng::is_loop_ex(hook::LOOP_EX_PTFX_HAND_FLAME), act(TrainerAction::ToggleFlamingHands), ApplyMode::LiveInstant, "Ignites both of your hands in blazing visual fire", "Pair with Super Punch!"),
                MenuItem::toggle("Forcefield Ragdoll Bubble", eng::is_loop_ex(hook::LOOP_EX_FORCEFIELD), act(TrainerAction::ToggleForcefieldBubble), ApplyMode::LiveInstant, "Repels every nearby ped & car outward continuously", "Personal space enforced."),
                MenuItem::toggle("Black Hole Vortex", eng::is_loop(hook::LOOP_BLACK_HOLE), act(TrainerAction::ToggleBlackHoleVortex), ApplyMode::LiveInstant, "Sucks nearby vehicles & NPCs into a swirling gravity well", "Pure disaster energy."),
                MenuItem::action_btn("Orbital Laser Strike at Crosshair", act(TrainerAction::TriggerOrbitalStrike), ApplyMode::Action, "Calls down an orbital laser obliteration right where you aim", "Uses exact WorldProbe raycast."),
                MenuItem::toggle("Tranquilizer Ragdoll Rounds", eng::is_loop_ex(hook::LOOP_EX_TRANQ_ROUNDS), act(TrainerAction::ToggleTranqRounds), ApplyMode::LiveInstant, "Shots instantly ragdoll-tranquilize targets", "Non-lethal slapstick."),
                MenuItem::action_btn("Launch Firework Show!", act(TrainerAction::LaunchFireworkShowNow), ApplyMode::Action, "Fires a 6-burst celebratory firework barrage overhead", "Lights up Vice City sky."),
            ]
        }

        SubmenuId::TrainerDisasters => {
            let m = eng::goofy_manifest();
            vec![
                MenuItem::divider("FULL RAINBOMIZER SUITE"),
                MenuItem::toggle("Rainbomizer Street Peds (+ Animals)", tr.rainbo_peds_on, act(TrainerAction::ToggleRainboPeds), ApplyMode::LiveInstant, "Randomizes newly spawned pedestrians into wild NPCs & animals", "Expect alligators walking down Ocean Beach."),
                MenuItem::toggle("Rainbomizer NPC Outfits", tr.rainbo_outfits_on, act(TrainerAction::ToggleRainboOutfits), ApplyMode::LiveInstant, "Randomizes street NPC wardrobe variations on the fly", "Budgeted per-tick so FPS stays locked."),
                MenuItem::toggle("Rainbomizer Disco Sky", tr.rainbo_sky_on, act(TrainerAction::ToggleRainboSky), ApplyMode::LiveInstant, "Continuously cycles CTimeCycle atmosphere into random neon hues", "Reverts cleanly on OFF."),
                MenuItem::toggle("Rainbomizer Traffic + Wild Colors", tr.rainbo_colors_on, act(TrainerAction::ToggleRainboTrafficColors), ApplyMode::LiveInstant, "Randomizes traffic models and vibrant paint schemes", "Every intersection becomes a clown show."),
                MenuItem::action_btn("Swap Street Now!", act(TrainerAction::RainboSwapStreetNow), ApplyMode::Action, "Instantly randomizes nearby street cars & outfits in place", "1-click street scramble."),
                MenuItem::divider("INSTANT COMEDY DISASTERS"),
                if m.ped_humpback_whale.available {
                    MenuItem::action_btn("Drop Humpback Whales From Sky", act(TrainerAction::SkyDropWhalesNow), ApplyMode::Action, "Rains 2 Humpback Whales ahead (indoor-safe + 32-entity cap)", "Classic GTA Chaos mod staple.")
                } else {
                    MenuItem::status("Drop Humpback Whales From Sky", "N/A", false, "Whale hash missing from names.json", "Gracefully disabled.")
                },
                if m.veh_wheelchair.available {
                    MenuItem::action_btn("Sky-Drop Obey Wheelchairs!", act(TrainerAction::SkyDropWheelchairsNow), ApplyMode::Action, "Rains 3 Obey Wheelchairs from 14m above the road", "Tracked in ManagedEntityRing.")
                } else {
                    MenuItem::status("Sky-Drop Obey Wheelchairs!", "N/A", false, "Wheelchair hash missing from names.json", "Gracefully disabled.")
                },
                if m.ped_two_headed_gator.available {
                    MenuItem::action_btn("Florida Swamp Gator Invasion", act(TrainerAction::GatorSwampInvasionNow), ApplyMode::Action, "Drops Two-Headed Alligators, Mutated Crocs & Swamp Folk!", "Grassrivers comes to Vice City.")
                } else {
                    MenuItem::status("Florida Swamp Gator Invasion", "N/A", false, "Gator hash missing from names.json", "Gracefully disabled.")
                },
                MenuItem::action_btn("Strip Club Street Party!", act(TrainerAction::StripClubStreetPartyNow), ApplyMode::Action, "Spawns Club Dancers + launches Fireworks + starts Twerk Flashmob", "Instant chaotic block party."),
                MenuItem::action_btn("Spawn Gang War Shootout Squad", act(TrainerAction::SpawnGangWarNow), ApplyMode::Action, "Spawns rival armed defenders & attackers right in front of you", "Instant street war."),
                MenuItem::action_btn("Spawn Armed Escort Convoy", act(TrainerAction::SpawnEscortConvoyNow), ApplyMode::Action, "Summons an armed escort vehicle & driver chasing behind you", "VIP Florida Man protection."),
                MenuItem::toggle("Wave Survival Arena", tr.wave_survival_on, act(TrainerAction::ToggleWaveSurvival), ApplyMode::LiveInstant, "Starts or stops escalating survival waves around your position", "Toggle OFF anytime to end."),
                MenuItem::divider("WORLD PHYSICS CHAOS"),
                MenuItem::toggle("Anti-Grav Floating Traffic", eng::is_loop(hook::LOOP_ANTI_GRAV_TRAFFIC), act(TrainerAction::ToggleAntiGravTraffic), ApplyMode::LiveInstant, "Nearby cars lose gravity and drift into the sky", "Instant sci-fi chaos."),
                MenuItem::toggle("Mayhem Pinball Traffic", eng::is_loop_ex(hook::LOOP_EX_MAYHEM_TRAFFIC), act(TrainerAction::ToggleMayhemTraffic), ApplyMode::LiveInstant, "Traffic accelerates wildly and ricochets off everything", "Classic GTA 3 'Mad Drivers' energy."),
                MenuItem::toggle("Jump Around!", eng::is_loop(hook::LOOP_JUMP_AROUND), act(TrainerAction::ToggleJumpAround), ApplyMode::LiveInstant, "Every nearby pedestrian and car periodically hops into the air", "Maximum slapstick."),
                MenuItem::toggle("6-Star Instant Chaos Lock", eng::is_loop_ex(hook::LOOP_EX_SIX_STAR_LOCK), act(TrainerAction::ToggleSixStarLock), ApplyMode::LiveInstant, "Locks maximum 6-star Leonida police response permanently", "Toggle OFF + Clear Wanted to escape."),
            ]
        }

        SubmenuId::TrainerWardrobeHub => {
            let (_, total_wardrobe) = eng::names::extended_stats();
            let (morph_cnt, tat_cnt) = eng::names::wave6_stats();
            let outfit_cnt = eng::names::outfits().len();
            let saved_cnt = eng::saved_outfits().len();
            let w6 = hook::wave6_status();
            let (_, equipped) = hook::inspected_metaped_parts();
            let target_lbl = if tr.wardrobe_nearest_npc {
                "Nearest NPC"
            } else {
                "Player"
            };
            let tops_cnt = count_dept_items(tr, 0);
            let bottoms_cnt = count_dept_items(tr, 1);
            let headwear_cnt = count_dept_items(tr, 2);
            let footwear_cnt = count_dept_items(tr, 3);
            let fit_tag = if tr.wardrobe_smart_fit { "FIT ON" } else { "MANUAL" };
            let prev_tag = if tr.wardrobe_live_preview { "HOVER PREVIEW" } else { "ENTER TO EQUIP" };
            let status_row = MenuItem::status(
                "Active Rig & Fitting Room",
                format!(
                    "{} • {} • {} • {} saved",
                    active_metaped_gender_label(tr),
                    fit_tag,
                    prev_tag,
                    saved_cnt
                ),
                total_wardrobe > 0,
                "Segregated clothing departments, auto-fit anti-clip engine & live 3D hover try-on",
                format!(
                    "Active body morph overrides: {} • Auto-detects Lucia/Jason rig cleanly.",
                    w6.active_body_morph_overrides
                ),
            );

            match tr.wardrobe_tab {
                1 => vec![
                    status_row,
                    MenuItem::value(
                        "Styling Target",
                        target_lbl,
                        act(TrainerAction::ToggleWardrobeTargetNpc),
                        ApplyMode::LiveInstant,
                        "Switch between styling yourself (Player) or dressing/sculpting the Nearest NPC",
                        "Works for clothes, hair, tattoos, variations & 27-axis body sculpting!",
                    ),
                    MenuItem::toggle(
                        "Auto-Equip on Hover (3D Preview)",
                        tr.wardrobe_live_preview,
                        act(TrainerAction::ToggleWardrobeLivePreview),
                        ApplyMode::LiveInstant,
                        "OFF (Recommended): nothing equips until you press Enter / Click • ON: auto-try-on on hover",
                        "Keep OFF for clean browsing & zero unintended outfit swaps while scrolling.",
                    ),
                    MenuItem::toggle(
                        "Smart Auto-Fit & Anti-Clip Engine",
                        tr.wardrobe_smart_fit,
                        act(TrainerAction::ToggleWardrobeSmartFit),
                        ApplyMode::LiveInstant,
                        "Clears conflicting under-layers (bra/old shirts/boots vs sneakers) + runs 2-pass expression fit rebind",
                        "Recommended ON — fixes chest clipping, floating hats & loose shoulders!",
                    ),
                    MenuItem::toggle(
                        "Layer Open Jackets Over Shirts",
                        tr.wardrobe_jacket_layer,
                        act(TrainerAction::ToggleWardrobeJacketLayer),
                        ApplyMode::LiveInstant,
                        "ON = Wear jackets/blazers over your T-shirt/tank | OFF = Replace inner top cleanly",
                        "Pullover hoodies always clear bulky inner layers automatically.",
                    ),
                    MenuItem::toggle(
                        "Keep Masks & Headgear in Cutscenes",
                        eng::is_loop_ex(hook::LOOP_EX_KEEP_CUTSCENE_MASKS),
                        act(TrainerAction::ToggleKeepCutsceneMasks),
                        ApplyMode::LiveInstant,
                        "Stops cutscenes & cars from stripping masks, hats, helmets & fursuit heads",
                        "Chase/Apex/Gorilla/Swamp fursuits are auto-protected! Turn ON to keep ANY mask, hat, helmet, bandana, or headgear on Lucia/Jason & swapped characters during cutscenes.",
                    ),
                ],
                2 => vec![
                    MenuItem::action_btn(
                        "Rebind Clothing Fit & Morphs Now",
                        act(TrainerAction::RebindWardrobeFitNow),
                        ApplyMode::Action,
                        "Forces immediate 2-pass MetaPed expression & body-fit rebind on your active character",
                        "Fixes any stiff shoulders, floating hats, or body-morph clipping instantly!",
                    ),
                    MenuItem::action_btn(
                        "Cycle Outfit Color / Texture Variants",
                        act(TrainerAction::CycleOutfitVariationsNow),
                        ApplyMode::Action,
                        "Steps colorways & textures across your currently equipped clothing",
                        "Preserves Smart Auto-Fit mode.",
                    ),
                    MenuItem::action_btn(
                        "Randomize Full Wardrobe",
                        act(TrainerAction::RandomizeWardrobeNow),
                        ApplyMode::Action,
                        "Instantly rolls a fresh outfit seed for your character",
                        "Fast inspiration button.",
                    ),
                    MenuItem::action_btn(
                        "Steal Nearest NPC's Outfit",
                        act(TrainerAction::StealNearestNpcOutfit),
                        ApplyMode::Action,
                        "Copies the closest pedestrian's exact clothes onto you",
                        "Works on almost any street NPC.",
                    ),
                    MenuItem::action_btn(
                        "Strip to Underwear",
                        act(TrainerAction::StreakerStripSelf),
                        ApplyMode::Action,
                        "Removes outer layers to inspect body morphs & tattoos clearly",
                        "Click Restore Default Outfit anytime.",
                    ),
                    MenuItem::action_btn(
                        "Restore Default Outfit",
                        act(TrainerAction::RestoreDefaultOutfit),
                        ApplyMode::Action,
                        "Cleanly restores your character's default wardrobe",
                        "Instant wardrobe reset.",
                    ),
                ],
                3 => vec![
                    MenuItem::toggle(
                        "Chase & Lioness Mod (Females + NPCs)",
                        eng::is_loop_ex(hook::LOOP_EX_BURKA_MODE),
                        act(TrainerAction::ToggleBurkaMode),
                        ApplyMode::LiveInstant,
                        "Swaps every female player (Lucia) & female NPC (strippers, dancers, pedestrians) into Chase & Lioness fursuits!",
                        format!(
                            "Auto-swaps nearby NPCs within 90 m via native Fursuit Looks (zero nudity/clipping) • Swapped: {}",
                            hook::burka_dressed_count()
                        ),
                    ),
                    MenuItem::value(
                        "Fursuit Style",
                        m0_trainer_engine::wardrobe::BURKA_STYLE_NAMES[hook::burka_mode_style() as usize
                            % m0_trainer_engine::wardrobe::BURKA_STYLE_NAMES.len()],
                        act(TrainerAction::CycleBurkaStyle),
                        ApplyMode::LiveInstant,
                        "Chase & Lioness Mix (50/50) | Chase Only (Fox Fursuit) | Lioness Only (Apex Fursuit)",
                        "Uses GTA VI's native Furverts Chase (Look #2) & Apex Lioness (Look #3) archetypes.",
                    ),
                    MenuItem::value(
                        "Fursuit Target Scope",
                        m0_trainer_engine::wardrobe::BURKA_SCOPE_NAMES[hook::burka_mode_scope() as usize
                            % m0_trainer_engine::wardrobe::BURKA_SCOPE_NAMES.len()],
                        act(TrainerAction::CycleBurkaScope),
                        ApplyMode::LiveInstant,
                        "All Females (Lucia + Female NPCs) | Female NPCs Only | Everyone | Player Only",
                        "Default swaps Lucia + every female NPC (strippers, beach & street NPCs) into Chase & Lioness.",
                    ),
                    MenuItem::action_btn(
                        "Swap Player to Chase / Lioness Now",
                        act(TrainerAction::ApplyBurkaPlayerNow),
                        ApplyMode::Action,
                        "Immediately swaps your player character into the selected Chase or Lioness fursuit",
                        "Uses native FURVERTS_KEY fursuit streaming with clean look protection.",
                    ),
                    MenuItem::action_btn(
                        "Swap All Nearby Females Now (Burst)",
                        act(TrainerAction::ApplyBurkaNearbyNow),
                        ApplyMode::Action,
                        "Immediately swaps eligible player + nearby female NPCs, strippers & dancers within 90 m into Chase & Lioness",
                        "Great inside clubs, Vice Beach, or crowded streets!",
                    ),
                ],
                _ => vec![
                    status_row,
                    MenuItem::divider("SEGREGATED CLOTHING DEPARTMENTS"),
                    MenuItem::submenu_badge(
                        "1. Tops & Outerwear",
                        SubmenuId::TrainerClothingTops,
                        format!("{tops_cnt}"),
                        tops_cnt > 0,
                        ApplyMode::Action,
                        "T-Shirts, Shirts & Blouses, Tank Tops, Jackets, Hoodies, Vests, Sweatshirts & Dresses",
                        "Segregated by garment type + dynamic style sub-filter + live 3D hover preview.",
                    ),
                    MenuItem::submenu_badge(
                        "2. Bottoms & Underwear",
                        SubmenuId::TrainerClothingBottoms,
                        format!("{bottoms_cnt}"),
                        bottoms_cnt > 0,
                        ApplyMode::Action,
                        "Pants & Jeans, Shorts, Skirts, Bras & Bikini Tops, and Bottoms & Swimwear",
                        "Cleanly separates Bras from Swim/Bottom underwear with 1-click anti-clip clear.",
                    ),
                    MenuItem::submenu_badge(
                        "3. Headwear, Eyewear & Masks",
                        SubmenuId::TrainerClothingHeadwear,
                        format!("{headwear_cnt}"),
                        headwear_cnt > 0,
                        ApplyMode::Action,
                        "Hats (Beanies, Caps, Bucket, Visors, Fedoras, Cowboy), Shades & Tactical Masks",
                        "Uses native REPLACE + skull/hair fit rebind so hats sit cleanly on your head!",
                    ),
                    MenuItem::submenu_badge(
                        "4. Footwear & Accessories",
                        SubmenuId::TrainerClothingFootwear,
                        format!("{footwear_cnt}"),
                        footwear_cnt > 0,
                        ApplyMode::Action,
                        "Sneakers & Shoes, Boots, Backpacks, Duffel Bags, Watches & Gloves",
                        "Boots & Sneakers cleanly exclude each other; Bags/Watches/Gloves stack cleanly!",
                    ),
                    MenuItem::submenu_badge(
                        "5. All Clothing Catalog (Unified)",
                        SubmenuId::TrainerClothingBrowser,
                        format!("{total_wardrobe}"),
                        total_wardrobe > 0,
                        ApplyMode::Action,
                        "Unified browser across all 17 clothing slots with Style Sub-Filter & Live 3D Preview",
                        "Full catalog view with instant pagination & colorway cycling.",
                    ),
                    MenuItem::divider("OUTFITS, SALON, BODY & FIT STUDIO"),
                    MenuItem::submenu_badge(
                        "Custom Characters (Arthur Morgan & Packs)",
                        SubmenuId::TrainerCustomChars,
                        format!("{} PACKS", eng::custom_char_packs().len()),
                        true,
                        ApplyMode::Action,
                        "Load drop-in Custom Character Packs from characters\\ (Arthur Morgan & custom packs)",
                        "Applies full outfits, 185 cm physique & morphs with zero nudity or boot/beard clipping.",
                    ),
                    MenuItem::submenu_badge(
                        "6. Full Outfits & Saved Looks",
                        SubmenuId::TrainerOutfitsManager,
                        format!("{saved_cnt} SAVED"),
                        saved_cnt > 0 || outfit_cnt > 0,
                        ApplyMode::Action,
                        "Save/Load Outfit+Body JSON presets & browse segregated Lucia / Jason / Unisex Outfits",
                        "Live 3D hover preview works across all 353+ full outfits!",
                    ),
                    MenuItem::submenu_badge(
                        "7. Hair, Beard & Grooming",
                        SubmenuId::TrainerGroomingStudio,
                        "SALON",
                        total_wardrobe > 0,
                        ApplyMode::Action,
                        "593 Hairstyles, 322 Hair Colors, 128 Beards, Mustaches & Stubble with Style Sub-Filter",
                        "Live 3D salon try-on • Auto-hides male facial hair on Lucia under Strict Rig.",
                    ),
                    MenuItem::submenu_badge(
                        "8. Tattoo Studio (By Area & Zone)",
                        SubmenuId::TrainerTattooStudio,
                        format!("{tat_cnt}"),
                        tat_cnt > 0,
                        ApplyMode::Action,
                        "1,458 GTA VI Tattoos grouped into 5 Major Body Areas + 13 Exact Sub-Zones",
                        "Live 3D hover preview + 1-click zone or full laser removal.",
                    ),
                    MenuItem::submenu_badge(
                        "9. Body Modification & Sculptor",
                        SubmenuId::TrainerBodyStudio,
                        format!("{morph_cnt} AXES"),
                        morph_cnt > 0,
                        ApplyMode::LiveInstant,
                        "16 Official Body Shapes, Fat/Muscle/Height/Scale sliders & 27 Granular Morphs",
                        "Drag sliders with mouse or use Left/Right — Lock Physique across outfits!",
                    ),
                    MenuItem::submenu_badge(
                        "10. Fit Adjustments & Worn Parts",
                        SubmenuId::TrainerEquippedParts,
                        format!("{}", equipped.len()),
                        !equipped.is_empty() || total_wardrobe > 0,
                        ApplyMode::Action,
                        "Rebind Clothing Fit Now, Quick-Clear Any Slot (15 groups) & inspect live worn items",
                        "Auto-scans worn parts on open — Left removes any slot, Enter/Right cycles colors!",
                    ),
                ],
            }
        }

        SubmenuId::TrainerClothingTops => build_wardrobe_dept_rows(tr, 0),
        SubmenuId::TrainerClothingBottoms => build_wardrobe_dept_rows(tr, 1),
        SubmenuId::TrainerClothingHeadwear => build_wardrobe_dept_rows(tr, 2),
        SubmenuId::TrainerClothingFootwear => build_wardrobe_dept_rows(tr, 3),

        SubmenuId::TrainerClothingBrowser => {
            let (styles, items) = filtered_clothing_items_with_styles(tr);
            let total = items.len();
            let total_pages = total.div_ceil(WARDROBE_PAGE_SIZE).max(1);
            let page = tr.clothing_page.min(total_pages - 1);
            let start = page * WARDROBE_PAGE_SIZE;
            let end = (start + WARDROBE_PAGE_SIZE).min(total);
            let slot_lbl = CLOTHING_SLOTS
                .get(tr.clothing_slot_idx)
                .map(|s| s.0)
                .unwrap_or("All Clothing");
            let style_lbl = if tr.clothing_style_idx == 0 {
                format!("All Styles ({})", styles.len())
            } else {
                styles
                    .get(tr.clothing_style_idx - 1)
                    .cloned()
                    .unwrap_or_else(|| "All Styles".to_owned())
            };
            let g_lbl = WARDROBE_GENDERS
                .get(tr.wardrobe_gender_idx)
                .map(|g| g.0)
                .unwrap_or("Strict Active Rig");

            let mut rows = vec![
                MenuItem::value(
                    "Clothing Slot Filter",
                    slot_lbl,
                    act(TrainerAction::CycleClothingSlot),
                    ApplyMode::LiveInstant,
                    "Filter across 17 clothing & accessory slots (T-Shirts, Jackets, Pants, Shoes...)",
                    format!("{total} rig-matched items in current slot."),
                ),
                MenuItem::value(
                    "Style Sub-Filter",
                    style_lbl,
                    act(TrainerAction::CycleDeptStyle(4)),
                    ApplyMode::LiveInstant,
                    "Filter by exact garment style (Beanie, Hoodie, Cargo, Sneakers, Bikini...)",
                    "Dynamically grouped from active slot.",
                ),
                MenuItem::value(
                    "Rig / Gender Segregation",
                    g_lbl,
                    act(TrainerAction::CycleWardrobeGender),
                    ApplyMode::LiveInstant,
                    "Strict Active Rig prevents cross-gender clipping on Lucia & Jason",
                    format!("Active Rig: {}", active_metaped_gender_label(tr)),
                ),
                MenuItem::value(
                    "Catalog Page",
                    format!("Page {} / {} ({total})", page + 1, total_pages),
                    act(TrainerAction::CycleClothingPage),
                    ApplyMode::LiveInstant,
                    "Left/Right or Enter to flip pages (20 items per page)",
                    "Instant pagination across all 9,987 GTA VI wardrobe items.",
                ),
            ];
            rows.push(MenuItem::divider(if tr.wardrobe_live_preview {
                "HOVER = LIVE 3D PREVIEW • ENTER = KEEP • ←/→ = COLOR"
            } else {
                "ENTER / CLICK = EQUIP • ←/→ = COLOR"
            }));
            for it in &items[start..end] {
                let g = eng::names::normalize_gender_code(&it.gender);
                let style = extract_wardrobe_style(&it.name);
                let short_style = truncate_chars(&style, 14);
                rows.push(MenuItem::value(
                    &it.name,
                    format!("{g} • {short_style}"),
                    act(TrainerAction::EquipWardrobePart(it.item_hash, false)),
                    ApplyMode::LiveInstant,
                    if tr.wardrobe_live_preview {
                        "Hover for live 3D try-on • Enter keeps item • Left/Right cycles colorway"
                    } else {
                        "Press Enter or Click to equip • Left/Right cycles colorway"
                    },
                    format!(
                        "Slot: {} • Style: {} • Rig: {} • Hash: 0x{:08X}",
                        it.slot,
                        style,
                        eng::names::gender_label(&it.gender),
                        it.item_hash
                    ),
                ));
            }
            if total == 0 {
                rows.push(MenuItem::status(
                    "No items match this filter",
                    "0",
                    false,
                    "Try resetting Style Sub-Filter to All Styles or picking another Slot",
                    "names.json catalog filter returned 0 items.",
                ));
            }
            rows
        }

        SubmenuId::TrainerOutfitsManager => {
            let saved = eng::saved_outfits();
            let outfits = filtered_outfits(tr);
            let total = outfits.len();
            let total_pages = total.div_ceil(WARDROBE_PAGE_SIZE).max(1);
            let page = tr.outfit_page.min(total_pages - 1);
            let start = page * WARDROBE_PAGE_SIZE;
            let end = (start + WARDROBE_PAGE_SIZE).min(total);
            let col_lbl = OUTFIT_COLLECTIONS
                .get(tr.outfit_collection_idx)
                .map(|c| c.0)
                .unwrap_or("Active Rig Match");

            let mut rows = vec![
                MenuItem::divider("SAVED OUTFIT & BODY PRESETS"),
                MenuItem::action_btn(
                    "Save Current Outfit & Body Preset",
                    act(TrainerAction::SaveCurrentLookNow),
                    ApplyMode::Action,
                    "Saves worn clothes, base outfit, fat/muscle/height/scale & all 27 body morphs",
                    "Stored as JSON in M0ModMenu\\trainer\\Outfits\\ — survives game restarts!",
                ),
            ];
            if saved.is_empty() {
                rows.push(MenuItem::status(
                    "Saved Looks",
                    "None Yet",
                    false,
                    "Click 'Save Current Outfit & Body Preset' above to create Look_01",
                    "Tip: Visit 'Fit Adjustments & Worn Parts' once before saving to capture every piece.",
                ));
            } else {
                for (idx, name) in saved.iter().enumerate() {
                    rows.push(MenuItem::value(
                        name,
                        "Click/Enter=Load | 2x Left=Del",
                        act(TrainerAction::SavedLookAction(idx)),
                        ApplyMode::Action,
                        "Click / Enter to apply saved outfit + body; press Left 2x to delete",
                        format!("Saved JSON preset: Outfits\\{name}.json"),
                    ));
                }
            }
            rows.push(MenuItem::divider("SEGREGATED FULL GTA VI OUTFITS"));
            rows.push(MenuItem::value(
                "Outfit Collection",
                col_lbl,
                act(TrainerAction::CycleOutfitCollection),
                ApplyMode::LiveInstant,
                "Active Rig Match | Lucia (Female) | Jason (Male) | Unisex Shared | All Outfits",
                format!(
                    "{total} outfits in '{col_lbl}' • Active Rig: {}.",
                    active_metaped_gender_label(tr)
                ),
            ));
            rows.push(MenuItem::value(
                "Outfits Page",
                format!("Page {} / {} ({total})", page + 1, total_pages),
                act(TrainerAction::CycleOutfitPage),
                ApplyMode::LiveInstant,
                "Left/Right or Enter to flip pages",
                "Browse all 353+ segregated GTA VI outfits.",
            ));
            for (h, name, gender) in &outfits[start..end] {
                let g = eng::names::normalize_gender_code(gender);
                let g_badge = match g {
                    "F" => "Lucia [F]",
                    "M" => "Jason [M]",
                    _ => "Unisex [U]",
                };
                rows.push(MenuItem::value(
                    name,
                    g_badge,
                    act(TrainerAction::ApplyNamedOutfit(*h)),
                    ApplyMode::LiveInstant,
                    if tr.wardrobe_live_preview {
                        "Hover for live 3D outfit try-on • Enter confirms & keeps full outfit"
                    } else {
                        "Press Enter or Click to equip this full outfit"
                    },
                    format!(
                        "Collection: {} • Handle: 0x{:08X}",
                        eng::names::gender_label(gender),
                        h
                    ),
                ));
            }
            rows
        }

        SubmenuId::TrainerGroomingStudio => {
            let (styles, items) = filtered_grooming_items_with_styles(tr);
            let total = items.len();
            let total_pages = total.div_ceil(WARDROBE_PAGE_SIZE).max(1);
            let page = tr.grooming_page.min(total_pages - 1);
            let start = page * WARDROBE_PAGE_SIZE;
            let end = (start + WARDROBE_PAGE_SIZE).min(total);
            let slot_lbl = GROOMING_SLOTS
                .get(tr.grooming_slot_idx)
                .map(|s| s.0)
                .unwrap_or("All Grooming");
            let style_lbl = if tr.grooming_style_idx == 0 {
                format!("All Styles ({})", styles.len())
            } else {
                styles
                    .get(tr.grooming_style_idx - 1)
                    .cloned()
                    .unwrap_or_else(|| "All Styles".to_owned())
            };
            let g_lbl = WARDROBE_GENDERS
                .get(tr.wardrobe_gender_idx)
                .map(|g| g.0)
                .unwrap_or("Strict Active Rig");
            let lock_hair_on = eng::is_loop_ex(hook::LOOP_EX_LOCK_GROOMING);
            let locked_groom_cnt = hook::locked_grooming_count();
            let target_lbl = if tr.wardrobe_nearest_npc {
                "Nearest NPC"
            } else {
                "Player"
            };
            let mut rows = vec![
                MenuItem::toggle(
                    "Live 3D Salon Preview (Hover)",
                    tr.wardrobe_live_preview,
                    act(TrainerAction::ToggleWardrobeLivePreview),
                    ApplyMode::LiveInstant,
                    "Hover any hairstyle, dye, or beard to preview it live on the character (Back reverts)",
                    "Safe preview mode: never overwrites Lock Hair & Beard until you press Enter/Click.",
                ),
                MenuItem::value(
                    "Salon Target",
                    target_lbl,
                    act(TrainerAction::ToggleWardrobeTargetNpc),
                    ApplyMode::LiveInstant,
                    "Apply & preview hairstyles on your character (normal or swapped) or Nearest NPC",
                    "Works identically on Lucia, Jason, swapped story/custom characters, and NPCs.",
                ),
                MenuItem::toggle(
                    "All Hairstyles & Cuts (Cross-Rig)",
                    tr.grooming_all_rigs,
                    act(TrainerAction::ToggleGroomingAllRigs),
                    ApplyMode::LiveInstant,
                    "Unlocks ALL 593 hairstyles, 322 hair colors & 142 facial hairs on any character",
                    "Turn OFF to follow Wardrobe's Strict Active Rig / Gender filter.",
                ),
                MenuItem::toggle(
                    "Lock Hair & Beard (Stop Auto Haircut)",
                    lock_hair_on,
                    act(TrainerAction::ToggleLockGrooming),
                    ApplyMode::LiveInstant,
                    "Stops GTA VI auto hair/beard growth & haircut resets on outfits, hats & cutscenes",
                    if locked_groom_cnt > 0 {
                        format!(
                            "Watchdog active ({locked_groom_cnt} grooming slot{} pinned) • Saved in Trainer Presets!",
                            if locked_groom_cnt == 1 { "" } else { "s" }
                        )
                    } else {
                        "Turn ON to snapshot & permanently lock your current haircut, dye & beard!".to_owned()
                    },
                ),
                MenuItem::action_btn(
                    "Snapshot Current Barber / Haircut",
                    act(TrainerAction::SnapshotLockedGroomingNow),
                    ApplyMode::Action,
                    "Captures your current in-game barber haircut & beard for Lock Hair above",
                    "Got a haircut at a barber shop? Click once to update the pinned look!",
                ),
                MenuItem::value(
                    "Grooming Category",
                    slot_lbl,
                    act(TrainerAction::CycleGroomingSlot),
                    ApplyMode::LiveInstant,
                    "All Grooming | Hairstyles | Hair Colors | Beards | Mustaches | Stubble",
                    if tr.grooming_all_rigs {
                        format!("{total} salon items (all rigs unlocked).")
                    } else {
                        format!("{total} rig-matched salon items.")
                    },
                ),
                MenuItem::value(
                    "Style Sub-Filter",
                    style_lbl,
                    act(TrainerAction::CycleDeptStyle(5)),
                    ApplyMode::LiveInstant,
                    "Filter by cut or dye family (Ponytail, Long, Bun, Bob, Blonde, Dyed, Goatee...)",
                    "Dynamically grouped for fast salon browsing.",
                ),
                MenuItem::value(
                    "Rig / Gender Segregation",
                    g_lbl,
                    act(TrainerAction::CycleWardrobeGender),
                    ApplyMode::LiveInstant,
                    "Applies when All Hairstyles & Cuts (Cross-Rig) is OFF",
                    format!("Active Rig: {}", active_metaped_gender_label(tr)),
                ),
                MenuItem::action_btn(
                    "Remove Hairstyle (Bald)",
                    act(TrainerAction::ClearSlotGroupNow(eng::wardrobe::CLEAR_GROUP_HAIR)),
                    ApplyMode::Action,
                    "Clears current hairstyle cleanly without affecting clothes or facial hair",
                    "Instant bald / clean head reset.",
                ),
                MenuItem::action_btn(
                    "Remove Facial Hair (Clean Shave)",
                    act(TrainerAction::ClearSlotGroupNow(eng::wardrobe::CLEAR_GROUP_FACIAL_HAIR)),
                    ApplyMode::Action,
                    "Clears Beard, Mustache & Stubble categories atomically",
                    "Instant clean-shaven look.",
                ),
                MenuItem::value(
                    "Salon Page",
                    format!("Page {} / {} ({total})", page + 1, total_pages),
                    act(TrainerAction::CycleGroomingPage),
                    ApplyMode::LiveInstant,
                    "Left/Right or Enter to flip pages (20 per page)",
                    "Instant salon browsing.",
                ),
                MenuItem::divider(if tr.wardrobe_live_preview {
                    "HOVER = LIVE 3D SALON PREVIEW • ENTER = KEEP"
                } else {
                    "ENTER / CLICK = APPLY • ←/→ = SHADE"
                }),
            ];
            for it in &items[start..end] {
                let g = eng::names::normalize_gender_code(&it.gender);
                let style = extract_wardrobe_style(&it.name);
                let short_style = truncate_chars(&style, 14);
                rows.push(MenuItem::value(
                    &it.name,
                    format!("{g} • {short_style}"),
                    act(TrainerAction::EquipWardrobePart(it.item_hash, false)),
                    ApplyMode::LiveInstant,
                    if tr.wardrobe_live_preview {
                        "Hover for live 3D salon preview • Enter keeps style • Left/Right cycles shade"
                    } else {
                        "Press Enter or Click to apply • Left/Right cycles shade"
                    },
                    format!(
                        "Slot: {} • Style: {} • Rig: {} • Hash: 0x{:08X}",
                        it.slot,
                        style,
                        eng::names::gender_label(&it.gender),
                        it.item_hash
                    ),
                ));
            }
            rows
        }

        SubmenuId::TrainerBodyStudio => {
            let shape_lbl = eng::OFFICIAL_BODY_SHAPE_PRESETS
                .get(tr.body_shape_idx)
                .map(|p| p.label)
                .unwrap_or("02: Regular (Default)");
            let gym_lbl = GYM_FITNESS_PROFILES
                .get(tr.body_gym_idx)
                .map(|g| g.0)
                .unwrap_or("Balanced (Default)");
            let reg_lbl = BODY_MORPH_REGIONS
                .get(tr.body_morph_region_idx)
                .copied()
                .unwrap_or("All Regions (27)");
            let target_lbl = if tr.wardrobe_nearest_npc {
                "Nearest NPC"
            } else {
                "Player"
            };
            let lock_on = eng::is_loop_ex(hook::LOOP_EX_LOCK_PHYSIQUE);

            let mut rows = vec![
                MenuItem::divider("GLOBAL PHYSIQUE & PRESETS"),
                MenuItem::value(
                    "Sculpt Target",
                    target_lbl,
                    act(TrainerAction::ToggleWardrobeTargetNpc),
                    ApplyMode::LiveInstant,
                    "Sculpt your own character (Player) or modify the Nearest NPC's body!",
                    "Granular morphs support both Player and Nearest NPC.",
                ),
                MenuItem::toggle(
                    "Lock Physique Across Outfits & Cutscenes",
                    lock_on,
                    act(TrainerAction::ToggleLockPhysique),
                    ApplyMode::LiveInstant,
                    "Automatically reapplies your fat, muscle & 27 morphs when clothes change",
                    "Recommended ON so changing outfits never resets your custom body.",
                ),
                MenuItem::value(
                    "Official Body Shape Preset (16)",
                    shape_lbl,
                    act(TrainerAction::CycleBodyShapePreset),
                    ApplyMode::LiveInstant,
                    "Left/Right cycles all 16 official GTA VI body shapes live!",
                    "Thin, Regular, Heavy, Muscle, Athletic, Linebacker, Belly & more.",
                ),
                MenuItem::slider(
                    "Body Fat",
                    format!("{:+.2}", tr.body_fat),
                    (tr.body_fat + 1.0) / 3.0,
                    act(TrainerAction::AdjustBodyFat),
                    ApplyMode::LiveInstant,
                    "Drag or Left/Right (-1.00 Lean to +2.00 Heavy; Enter = 0.00)",
                    "Drives native skeleton + MetaPed fat sculpting live.",
                ),
                MenuItem::slider(
                    "Body Muscle",
                    format!("{:+.2}", tr.body_muscle),
                    (tr.body_muscle + 0.5) / 2.5,
                    act(TrainerAction::AdjustBodyMuscle),
                    ApplyMode::LiveInstant,
                    "Drag or Left/Right (-0.50 Slim to +2.00 Jacked; Enter = 0.00)",
                    "Live muscle mass sculptor.",
                ),
                MenuItem::slider(
                    "Muscle Definition / Tone",
                    format!("{:.2}", tr.body_muscle_def),
                    tr.body_muscle_def / 1.5,
                    act(TrainerAction::AdjustBodyMuscleDef),
                    ApplyMode::LiveInstant,
                    "Drag or Left/Right (0.00 Soft to 1.50 Shredded; Enter = 0.00)",
                    "Controls muscular definition & vascularity.",
                ),
                MenuItem::slider(
                    "Character Height (cm)",
                    format!("{} cm", tr.body_height_cm),
                    (f32::from(tr.body_height_cm) - 140.0) / 90.0,
                    act(TrainerAction::AdjustBodyHeightCm),
                    ApplyMode::LiveInstant,
                    "Drag or Left/Right (140 cm to 230 cm; Enter = 180 cm default)",
                    "Native Mat34V + metabolism height scaling (vehicle-safe!).",
                ),
                MenuItem::slider(
                    "Character Overall Scale",
                    format!("{:.2}x", tr.body_scale),
                    (tr.body_scale - 0.50) / 1.75,
                    act(TrainerAction::AdjustBodyScale),
                    ApplyMode::LiveInstant,
                    "Drag or Left/Right (0.50x to 2.25x; Enter = 1.00x default)",
                    "Scales full body proportions uniformly.",
                ),
                MenuItem::value(
                    "Gym & Fitness Stats Profile",
                    gym_lbl,
                    act(TrainerAction::CycleGymFitnessProfile),
                    ApplyMode::Action,
                    "Syncs GTA VI Fat / Muscle / Cardio / Focus gym fitness levels",
                    "Press Enter or Left/Right to apply fitness profile.",
                ),
                MenuItem::action_btn(
                    "Reset All Body Morphs & Height",
                    act(TrainerAction::ResetAllBodyModsNow),
                    ApplyMode::Action,
                    "Cleanly resets fat, muscle, height, scale & all 27 morph axes to stock",
                    "Instant return to vanilla proportions.",
                ),
                MenuItem::divider("27-AXIS GRANULAR BODY SCULPTOR"),
                MenuItem::value(
                    "Body Region Filter",
                    reg_lbl,
                    act(TrainerAction::CycleBodyMorphRegion),
                    ApplyMode::LiveInstant,
                    "Filter the 27 morph sliders by body zone (Bust, Glutes, Hips, Arms, Legs...)",
                    "Drag any slider below or use Left/Right (-0.15/+0.15) • Enter resets axis to 0.",
                ),
            ];
            let all_morphs = eng::names::body_morphs();
            for m in all_morphs {
                if tr.body_morph_region_idx > 0
                    && !m.region.eq_ignore_ascii_case(reg_lbl)
                {
                    continue;
                }
                let cur = live_body_morph_value(tr, m.expr_hash);
                let span = (m.max - m.min).max(0.01);
                let frac = ((cur - m.min) / span).clamp(0.0, 1.0);
                rows.push(MenuItem::slider(
                    &m.name,
                    format!("{cur:+.2}"),
                    frac,
                    act(TrainerAction::AdjustBodyMorph(m.expr_hash)),
                    ApplyMode::LiveInstant,
                    "Drag or Left/Right to sculpt live • Press Enter to reset axis to 0.00",
                    format!(
                        "Region: {} • Range: {:+.1}..{:+.1} • Hash: 0x{:08X}",
                        m.region, m.min, m.max, m.expr_hash
                    ),
                ));
            }
            rows
        }

        SubmenuId::TrainerTattooStudio => {
            let (zones, list) = filtered_tattoos(tr);
            let total = list.len();
            let total_pages = total.div_ceil(WARDROBE_PAGE_SIZE).max(1);
            let page = tr.tattoo_page.min(total_pages - 1);
            let start = page * WARDROBE_PAGE_SIZE;
            let end = (start + WARDROBE_PAGE_SIZE).min(total);
            let area_lbl = TATTOO_MAJOR_AREAS
                .get(tr.tattoo_area_idx)
                .copied()
                .unwrap_or("All Body Areas");
            let zone_lbl = if tr.tattoo_zone_idx == 0 {
                format!("All Zones ({})", zones.len())
            } else {
                zones
                    .get(tr.tattoo_zone_idx - 1)
                    .cloned()
                    .unwrap_or_else(|| "All Zones".to_owned())
            };

            let mut rows = vec![
                MenuItem::value(
                    "Major Body Area",
                    area_lbl,
                    act(TrainerAction::CycleTattooArea),
                    ApplyMode::LiveInstant,
                    "Arms & Hands | Chest, Torso & Back | Legs, Hips & Ankles | Head, Face & Neck | Misc",
                    format!("{total} tattoos in '{area_lbl}'."),
                ),
                MenuItem::value(
                    "Exact Tattoo Sub-Zone",
                    zone_lbl.clone(),
                    act(TrainerAction::CycleTattooZone),
                    ApplyMode::LiveInstant,
                    "Drill down to exact Left/Right arm, chest, back, neck, face or leg sub-zones",
                    "Filtered cleanly to the active Major Body Area.",
                ),
                MenuItem::value(
                    "Tattoo Page",
                    format!("Page {} / {} ({total})", page + 1, total_pages),
                    act(TrainerAction::CycleTattooPage),
                    ApplyMode::LiveInstant,
                    "Left/Right or Enter to flip pages (20 tattoos per page)",
                    "Instant browsing across all 1,458 tattoos.",
                ),
                MenuItem::action_btn(
                    "Remove Tattoos in Selected Zone",
                    act(TrainerAction::RemoveActiveTattooZone),
                    ApplyMode::Action,
                    "Clears ink only from the selected sub-zone / body area",
                    "Safe category-targeted laser removal.",
                ),
                MenuItem::action_btn(
                    "Remove All Tattoos",
                    act(TrainerAction::RemoveAllTattoosNow),
                    ApplyMode::Action,
                    "1-click laser removal of every tattoo on your target character",
                    "Clean slate.",
                ),
                MenuItem::divider(if tr.wardrobe_live_preview {
                    "HOVER = LIVE 3D PREVIEW • ENTER = APPLY TATTOO"
                } else {
                    "ENTER / CLICK = APPLY TATTOO"
                }),
            ];
            for t in &list[start..end] {
                rows.push(MenuItem::value(
                    &t.name,
                    &t.zone,
                    act(TrainerAction::EquipWardrobePart(t.item_hash, true)),
                    ApplyMode::LiveInstant,
                    if tr.wardrobe_live_preview {
                        "Hover for live 3D ink preview • Enter applies & stacks tattoo cleanly"
                    } else {
                        "Press Enter or Click to apply & stack this tattoo"
                    },
                    format!(
                        "Area: {} • Sub-Zone: {} ({}) • Hash: 0x{:08X}",
                        TATTOO_MAJOR_AREAS
                            .get(tattoo_zone_major_area(&t.zone))
                            .copied()
                            .unwrap_or("Misc"),
                        t.zone,
                        t.slot,
                        t.item_hash
                    ),
                ));
            }
            rows
        }

        SubmenuId::TrainerEquippedParts => {
            let (_, parts) = hook::inspected_metaped_parts();
            let target_lbl = if tr.wardrobe_nearest_npc {
                "Nearest NPC"
            } else {
                "Player"
            };
            let clear_lbl = QUICK_CLEAR_SLOTS
                .get(tr.quick_clear_slot_idx)
                .map(|s| s.0)
                .unwrap_or("Hat / Headwear");
            let clear_group = QUICK_CLEAR_SLOTS
                .get(tr.quick_clear_slot_idx)
                .map(|s| s.1)
                .unwrap_or(0);
            let mut rows = vec![
                MenuItem::divider("WEARABLE FIT & ADJUSTMENT CONTROLS"),
                MenuItem::value(
                    "Inspect / Adjust Target",
                    target_lbl,
                    act(TrainerAction::ToggleWardrobeTargetNpc),
                    ApplyMode::LiveInstant,
                    "Inspect & adjust clothing fit on Player or Nearest NPC",
                    "Auto-scans worn parts when switching targets or opening this page.",
                ),
                MenuItem::value(
                    "Quick-Clear Slot Selector",
                    clear_lbl,
                    act(TrainerAction::CycleQuickClearSlot),
                    ApplyMode::LiveInstant,
                    "Left/Right selects any of 15 wearable groups; click button below to remove it cleanly",
                    "Hat, Shades, Mask, Jacket, Top, Bra, Bottoms, Dress, Footwear, Bags, Watch, Gloves...",
                ),
                MenuItem::action_btn(
                    &format!("Remove Selected Slot ({clear_lbl})"),
                    act(TrainerAction::ClearSlotGroupNow(clear_group)),
                    ApplyMode::Action,
                    "Atomically removes the selected slot group & rebinds clothing fit",
                    "Instant targeted anti-clip fix without stripping your whole outfit.",
                ),
                MenuItem::action_btn(
                    "Rescan Live Worn Parts",
                    act(TrainerAction::InspectEquippedPartsNow),
                    ApplyMode::Action,
                    "Reads live MetaPed component table directly from the active ped",
                    "Refreshes every worn clothing, hair, accessory & tattoo item below.",
                ),
                MenuItem::divider("WORN PARTS (ENTER/→=COLOR • ←=REMOVE)"),
            ];
            if parts.is_empty() {
                rows.push(MenuItem::status(
                    "No scanned parts cached yet",
                    "SCAN",
                    false,
                    "Click 'Rescan Live Worn Parts' above while in-world",
                    "Once scanned, you can remove individual slots or cycle item colorways!",
                ));
            } else {
                for p in parts.iter().take(48) {
                    let (name, slot_str) = if let Some(wi) = eng::names::lookup_wardrobe_item(p.item_hash) {
                        (wi.name, wi.slot)
                    } else if let Some(tat) = eng::names::lookup_tattoo(p.item_hash) {
                        (tat.name, format!("tattoo:{}", tat.zone))
                    } else {
                        (format!("Item 0x{:08X}", p.item_hash), "part".to_owned())
                    };
                    rows.push(MenuItem::value(
                        &name,
                        "→Var | ←Rem",
                        act(TrainerAction::EquippedPartAction(p.item_hash, p.category_hash)),
                        ApplyMode::Action,
                        "Enter/Right cycles item variation; Left removes this clothing category",
                        format!(
                            "Slot: {slot_str} • Item: 0x{:08X} • Cat: 0x{:08X}",
                            p.item_hash, p.category_hash
                        ),
                    ));
                }
            }
            rows
        }

        _ => Vec::new(),
    }
}

/// Vehicle Spawner class filter order. Only classes that have at least one car in the live
/// pool are offered, so every car the game reports is reachable from a class (not just "All").
const SPAWNER_CLASS_ORDER: &[&str] = &[
    "Super",
    "Sports",
    "Sports Classics",
    "Muscle",
    "Coupes",
    "Sedans",
    "Compacts",
    SPAWNER_TRUCKS,
    "SUVs",
    "Off-Road",
    "Vans",
    "Motorcycles",
    "Cycles",
    "Commercial",
    "Industrial",
    "Utility",
    "Service",
    "Emergency",
    "Military",
    "Armored",
    "Weaponized",
    "Helicopters",
    "Planes",
    "Boats",
    "Trains",
    "Special Vehicles",
];

/// Extra "Trucks" filter: the game files pickups and work trucks under several classes
/// (Off-Road, SUVs, Industrial, Commercial...), so it is matched by model family name.
const SPAWNER_TRUCKS: &str = "Trucks";
const TRUCK_NAME_WORDS: &[&str] = &[
    "truck", "pickup", "flatbed", "tanker", "bison", "sandking", "yosemite", "kamacho",
    "bobcat", "caracara", "guardian", "rebel", "contender", "sadler", "dump", "mule",
    "hauler", "rubble", "benson", "packer", "biff", "phantom", "pounder", "mixer", "tipper",
    "ratloader", "dloader", "picador", "slamtruck",
];

fn spawner_is_truck(v: &eng::CheatVehicleEntry) -> bool {
    const NOT_TRUCK: &[&str] = &["Boats", "Trains", "Planes", "Helicopters", "Motorcycles", "Cycles"];
    if NOT_TRUCK.iter().any(|c| v.category.eq_ignore_ascii_case(c)) {
        return false;
    }
    let hay = format!("{} {}", v.name, v.model_name).to_ascii_lowercase();
    if hay.contains("train") || hay.contains("tow ring") {
        return false;
    }
    TRUCK_NAME_WORDS.iter().any(|w| hay.contains(w))
}

/// "All", then "Trucks" (if any), then every class present in the live pool.
pub(crate) fn spawner_classes(all: &[eng::CheatVehicleEntry]) -> Vec<String> {
    let mut out = vec!["All".to_owned()];
    // Cars first (Super ... Compacts), then Trucks, SUVs, Off-Road and vans, bikes, work
    // vehicles, and air/sea/rail last.
    for c in SPAWNER_CLASS_ORDER {
        let present = if *c == SPAWNER_TRUCKS {
            all.iter().any(spawner_is_truck)
        } else {
            all.iter().any(|v| v.category.eq_ignore_ascii_case(c))
        };
        if present {
            out.push((*c).to_owned());
        }
    }
    let mut extra: Vec<String> = all
        .iter()
        .map(|v| v.category.clone())
        .filter(|c| {
            !c.is_empty()
                && !SPAWNER_CLASS_ORDER.iter().any(|k| c.eq_ignore_ascii_case(k))
                && !out.iter().any(|k| c.eq_ignore_ascii_case(k))
        })
        .collect();
    extra.sort();
    extra.dedup();
    out.extend(extra);
    out
}

fn spawner_class_name(all: &[eng::CheatVehicleEntry], idx: usize) -> String {
    let list = spawner_classes(all);
    list[idx.min(list.len() - 1)].clone()
}

pub(crate) fn spawner_matches_class(v: &eng::CheatVehicleEntry, class_name: &str) -> bool {
    match class_name {
        "All" => true,
        SPAWNER_TRUCKS => spawner_is_truck(v),
        c => v.category.eq_ignore_ascii_case(c),
    }
}

fn step_idx(cur: usize, len: usize, delta: i32) -> usize {
    if len == 0 {
        return 0;
    }
    let d = if delta == 0 { 1 } else { delta };
    (cur as i32 + d).rem_euclid(len as i32) as usize
}

/// HUD tier -> name, counted down from the game's top tier (Professional). In-game testing showed
/// "Psycho" at HUD 0 with score -78, so the lowest HUD value is Psycho. Irredeemable is a
/// separate permanent story state, not a HUD tier, so it isn't shown here.
fn criminal_profile_tier_name(hud: i32) -> &'static str {
    if hud < 0 {
        return "Unknown";
    }
    let top = match hook::temperament_hud_max() {
        t if t >= 3 => t,
        _ => 4,
    };
    match top - hud {
        0 => "Professional",
        1 => "Hardened",
        2 => "Violent",
        _ => "Psycho",
    }
}

/// Highest HUD tier the game uses (Professional), 3 or 4; 4 until the game has been probed.
fn criminal_profile_top() -> usize {
    match hook::temperament_hud_max() {
        t if t >= 3 => (t as usize).min(CRIMINAL_PROFILE_TIER_SCORES.len() - 1),
        _ => CRIMINAL_PROFILE_TIER_SCORES.len() - 1,
    }
}

fn criminal_profile_tier_label(idx: usize) -> String {
    let top = criminal_profile_top();
    let idx = idx.min(top);
    format!("{} ({idx}/{top})", criminal_profile_tier_name(idx as i32))
}

fn criminal_profile_readout() -> String {
    let w6 = hook::wave6_status();
    // Default (never polled) snapshot is all zeros; a real score of 0 reads as HUD 4, not 0.
    if w6.temp_active_hud == 0 && w6.temp_active_score == 0.0 && w6.temp_active_lock == 0 {
        return "Not read yet (press Refresh Live Profile)".into();
    }
    if w6.temp_active_hud == -2 {
        return "Not found yet (try after a save/load)".into();
    }
    let lock = if w6.temp_active_lock != 0 { " • LOCKED" } else { "" };
    format!(
        "{} ({:.0}){}",
        criminal_profile_tier_name(w6.temp_active_hud),
        w6.temp_active_score,
        lock
    )
}

fn require_attached_or_warn() -> Option<(String, bool)> {
    if eng::status().attached {
        None
    } else {
        Some((
            "Trainer standby — load into GTA VI world to execute live".to_owned(),
            false,
        ))
    }
}

pub fn execute_trainer_action(
    action: TrainerAction,
    delta: i32,
    tr: &mut TrainerUiState,
) -> Option<(String, bool)> {
    use TrainerAction::*;

    let is_button_only = matches!(
        action,
        TeleportWaypoint
            | HealAndRepairAll
            | ClearWantedNow
            | ResetAllVanilla
            | ReplenishHealthCores
            | WipeCrimeHeat
            | ResetProfileProfessional
            | HulkGroundSlam
            | MaxAllPlayerStats
            | AddCash(_)
            | RemoveCash(_)
            | SetCashZero
            | RefreshCashBalances
            | SpawnVehicle(_)
            | RefreshCatalogs
            | DeleteLastSpawnedVeh
            | DeleteAllSpawnedVehs
            | CustomizeRescan
            | CustomizeReset
            | UnlockVaultRadio
            | RepairAndWashVeh
            | MaxUpgradeVeh
            | FlipVehUpright
            | WarpNearestVeh
            | WarpLastSpawnedVeh
            | DeleteCurrentVeh
            | ToggleVehEngine
            | OpenAllDoors
            | CloseAllDoors
            | RandomizePlate
            | BypassImmobilizerTracker
            | RegisterCurrentVeh
            | DeliverRegisteredVeh(_)
            | WarpRegisteredVeh(_)
            | SetActiveRegisteredVeh(_)
            | UnregisterVeh(_)
            | GiveAllWeapons
            | RefillAllAmmo
            | RemoveAllWeapons
            | GiveWeapon(_, _, _)
            | EquipReadyKit(_)
            | EquipMyLoadout(_)
            | ClearMyLoadout
            | SilencersOn
            | SilencersOff
            | FillNitrous
            | SkyfallDrop
            | SaveCurrentSpot
            | TeleportBookmark(_)
            | TeleportLocation(_)
            | SetQuickTime(_, _)
            | CycleWeatherOnce
            | ClearAreaAll
            | CloneAsBodyguard
            | CommandDefendersFollow
            | CommandDefendersAttack
            | ClearBodyguards
            | ForcePushShockwave
            | ExplodeNearbyVehs
            | LaunchNearbyPeds
            | SpawnZombieHorde
            | ClearZombieHorde
            | SpawnPed(_)
            | ResetProtagSwapDefaults
            | ApplyIronManSuit(_)
            | IronManRepulsorBlast
            | RepairProtagonistFaceAndBody
            | OpenProtagRoster(_)
            | SelectProtagRosterChar(_, _)
            | ApplyCustomCharOutfit(_, _)
            | ReloadCustomCharPacks
            | RestoreOriginalFromCustomChar
            | QuickSaveAutoloadSlot1
            | SaveTrainerPresetSlot(_)
            | ApplyImmortalFreeroamPreset
            | RefreshProfileStatus
            | SnapshotLockedGroomingNow
            | ResetMapFogOfWarNow
            | ReloadTrainerFiles
            | FixWorldPrompts
            | RollChaosEffectNow
            | SoberUpAllGoofy
            | TriggerChaosMetaCombo
            | TriggerChaosMetaRefill
            | TriggerChaosMetaClear
            | TriggerFlManPed(_, _)
            | StealNearestNpcSkin
            | StealNearestNpcOutfit
            | RandomizeMySkinOutfit
            | RestrainNearestNpc
            | UnrestrainNearestNpc
            | ToggleCarryNearestNpc
            | StreakerStripSelf
            | StripNearbyNpcs
            | RestoreDefaultOutfit
            | SpawnCursedPreset(_)
            | SpawnRandomPropCrosshair
            | SpoonerDetachAllNow
            | GiveStreetStashPack
            | GiveHeistKitPack
            | GiveBoozeMunchiesPack
            | TriggerFlashmob(_, _)
            | MassSurrenderFlashmob
            | StopAllFlashmobAnims
            | EquipJokeWeaponPack
            | GiveManureSpray
            | ArmNearbyNpcsJoke
            | DisarmNearbyNpcsNow
            | TriggerOrbitalStrike
            | LaunchFireworkShowNow
            | RainboSwapStreetNow
            | SkyDropWhalesNow
            | SkyDropWheelchairsNow
            | GatorSwampInvasionNow
            | StripClubStreetPartyNow
            | SpawnGangWarNow
            | SpawnEscortConvoyNow
            | RandomizeWardrobeNow
            | CycleOutfitVariationsNow
            | InspectEquippedPartsNow
            | CycleLastEquippedVariant
            | ApplyNamedOutfit(_)
            | SaveCurrentLookNow
            | ResetAllBodyModsNow
            | RemoveActiveTattooZone
            | RemoveAllTattoosNow
    );
    if is_button_only && delta != 0 {
        return None;
    }

    match action {
        // --- Quick Actions ---
        TeleportWaypoint => return Some(trainer_quick_waypoint()),
        HealAndRepairAll => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(MainThreadCmd::ReplenishAllCores);
            eng::enqueue(MainThreadCmd::ReplenishAndRepair);
            eng::enqueue(MainThreadCmd::WashVehicleNative);
            return Some(("Player healed & vehicle repaired".into(), true));
        }
        ClearWantedNow => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            tr.wanted_level = 0;
            eng::enqueue(MainThreadCmd::ClearWantedIfActive);
            eng::enqueue(MainThreadCmd::ClearBountyAndHeat);
            return Some(("Wanted stars & heat cleared".into(), true));
        }
        ResetAllVanilla => {
            // Lock Profile to Professional also sets the game's own profile lock. Release it before the loop bits are
            // cleared, or the profile stays frozen (and gets saved that way) with the toggle showing OFF.
            if eng::is_loop_ex(hook::LOOP_EX_LOCK_TEMPERAMENT) {
                eng::enqueue(MainThreadCmd::SetTemperamentLock {
                    target: 3,
                    locked: false,
                });
            }
            eng::reset_all_to_vanilla();
            let _ = eng::set_trainer_autoload_slot(0);
            tr.wanted_level = 0;
            tr.veh_power_idx = 0;
            tr.wep_dmg_idx = 0;
            tr.fun_gun_idx = 0;
            tr.freeze_clock = false;
            tr.weather_lock = false;
            tr.sky_idx = 0;
            tr.wind_idx = 0;
            tr.timescale_idx = 0;
            tr.gravity_idx = 0;
            tr.sea_idx = 0;
            tr.reveal_map = false;
            tr.rainbo_traffic = false;
            tr.rainbo_peds_on = false;
            tr.rainbo_outfits_on = false;
            tr.rainbo_sky_on = false;
            tr.rainbo_colors_on = false;
            tr.veh_ice_drift = false;
            tr.nightvision_on = false;
            tr.thermal_on = false;
            tr.wave_survival_on = false;
            tr.walk_style_idx = 0;
            reset_trainer_ui_body_fields(tr);
            return Some((
                "Reset ALL mods, character swaps, outfits, body morphs & loops to vanilla!".into(),
                true,
            ));
        }

        // --- Player & Powers ---
        ToggleGodMode => {
            let on = !eng::is_loop(hook::LOOP_PLAYER_GOD);
            eng::set_loop(hook::LOOP_PLAYER_GOD, on);
            eng::enqueue(MainThreadCmd::SetPlayerGodMode(on));
            return Some((
                format!("God Mode {}", if on { "ON" } else { "OFF" }),
                true,
            ));
        }
        ReplenishHealthCores => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(MainThreadCmd::ReplenishAllCores);
            eng::enqueue(MainThreadCmd::PedReplenishSilent);
            eng::enqueue(MainThreadCmd::CleanPedDamage);
            return Some(("Health, cores & armor replenished".into(), true));
        }
        ToggleNeverWanted => {
            let on = !eng::is_loop(hook::LOOP_NEVER_WANTED);
            eng::set_loop(hook::LOOP_NEVER_WANTED, on);
            if on {
                eng::set_loop_ex(hook::LOOP_EX_SIX_STAR_LOCK, false);
                tr.wanted_level = 0;
                eng::enqueue(MainThreadCmd::ClearWantedIfActive);
            }
            return Some((
                format!("Never Wanted {}", if on { "ON" } else { "OFF" }),
                true,
            ));
        }
        CycleWantedLevel => {
            let d = if delta == 0 { 1 } else { delta };
            tr.wanted_level = (tr.wanted_level + d).rem_euclid(7);
            if tr.wanted_level > 0 {
                eng::set_loop(hook::LOOP_NEVER_WANTED, false);
            }
            eng::enqueue(MainThreadCmd::SetWantedLevel(tr.wanted_level));
            return Some((format!("Wanted Level -> {} ★", tr.wanted_level), true));
        }
        WipeCrimeHeat => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            tr.wanted_level = 0;
            eng::enqueue(MainThreadCmd::WipeAllCrimeHeat);
            return Some(("All crime heat & witnesses wiped".into(), true));
        }
        ResetProfileProfessional => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            // target 3 = both protagonists; HUD tier 4 = Professional (score probed live).
            // Keep the lock if Lock Profile is on so the re-pin loop stays armed.
            let locked = eng::is_loop_ex(hook::LOOP_EX_LOCK_TEMPERAMENT);
            eng::enqueue(MainThreadCmd::ApplyTemperamentProfile {
                target: 3,
                preset_hud: 4,
                raw_score: 0.0,
                locked,
            });
            return Some(("Criminal Profile -> Professional (Jason + Lucia)".into(), true));
        }
        ToggleProfileLock => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            let on = !eng::is_loop_ex(hook::LOOP_EX_LOCK_TEMPERAMENT);
            if on {
                eng::enqueue(MainThreadCmd::ApplyTemperamentProfile {
                    target: 3,
                    preset_hud: 4,
                    raw_score: 0.0,
                    locked: true,
                });
            } else {
                eng::enqueue(MainThreadCmd::SetTemperamentLock {
                    target: 3,
                    locked: false,
                });
            }
            eng::set_loop_ex(hook::LOOP_EX_LOCK_TEMPERAMENT, on);
            return Some((
                if on {
                    "Profile locked to Professional".into()
                } else {
                    "Profile unlocked: the game tracks you again".into()
                },
                true,
            ));
        }
        ToggleSuperRun => {
            let on = !eng::is_loop(hook::LOOP_SUPER_RUN);
            eng::set_loop(hook::LOOP_SUPER_RUN, on);
        }
        ToggleSuperJump => {
            let on = !eng::is_loop(hook::LOOP_SUPER_JUMP);
            eng::set_loop(hook::LOOP_SUPER_JUMP, on);
        }
        ToggleSuperSwim => {
            let on = !eng::is_loop(hook::LOOP_SUPER_SWIM);
            eng::set_loop(hook::LOOP_SUPER_SWIM, on);
        }
        ToggleNoClip => {
            let on = !eng::is_loop(hook::LOOP_FREECAM_NOCLIP);
            eng::set_loop(hook::LOOP_FREECAM_NOCLIP, on);
            return Some((
                format!(
                    "No-Clip Flight {}",
                    if on { "ON (WASD + Shift/Ctrl)" } else { "OFF" }
                ),
                true,
            ));
        }
        ToggleSuperPunch => {
            let on = !eng::is_loop_ex(hook::LOOP_EX_SUPER_PUNCH);
            eng::set_loop_ex(hook::LOOP_EX_SUPER_PUNCH, on);
        }
        ToggleTelekinesis => {
            let on = !eng::is_loop_ex(hook::LOOP_EX_TELEKINESIS);
            eng::set_loop_ex(hook::LOOP_EX_TELEKINESIS, on);
            eng::set_telekinesis_wheel_capture(on);
            return Some((
                format!(
                    "Telekinesis {}",
                    if on { "ON (Aim + Mouse Wheel)" } else { "OFF" }
                ),
                true,
            ));
        }
        HulkGroundSlam => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(MainThreadCmd::HulkGroundSlam);
            return Some(("Hulk Ground Slam!".into(), true));
        }
        ToggleInfStamina => {
            let on = !eng::is_loop(hook::LOOP_INF_STAMINA);
            eng::set_loop(hook::LOOP_INF_STAMINA, on);
        }
        ToggleInfiniteFocus => {
            let on = !eng::is_loop_ex(hook::LOOP_EX_EAGLE_EYE);
            eng::set_loop_ex(hook::LOOP_EX_EAGLE_EYE, on);
        }
        ToggleNeverDrown => {
            let on = !eng::is_loop(hook::LOOP_NEVER_DROWN);
            eng::set_loop(hook::LOOP_NEVER_DROWN, on);
        }
        ToggleNoRagdoll => {
            let on = !eng::is_loop(hook::LOOP_NO_RAGDOLL);
            eng::set_loop(hook::LOOP_NO_RAGDOLL, on);
            eng::enqueue(MainThreadCmd::SetPedNoRagdoll(on));
        }
        ToggleUnflinchable => {
            let on = !eng::is_loop_ex(hook::LOOP_EX_NO_HIT_REACTIONS);
            eng::set_loop_ex(hook::LOOP_EX_NO_HIT_REACTIONS, on);
            eng::enqueue(MainThreadCmd::SetNoHitReactions(on));
        }
        ToggleSeatbelt => {
            let on = !eng::is_loop(hook::LOOP_SEATBELT);
            eng::set_loop(hook::LOOP_SEATBELT, on);
            eng::enqueue(MainThreadCmd::SetSeatbelt(on));
        }
        ToggleInvisible => {
            let on = !eng::is_loop(hook::LOOP_INVISIBLE);
            eng::set_loop(hook::LOOP_INVISIBLE, on);
            eng::enqueue(MainThreadCmd::SetPlayerInvisible(on));
        }
        ToggleIgnoredByAll => {
            let on = !eng::is_loop(hook::LOOP_IGNORED_BY_ALL);
            eng::set_loop(hook::LOOP_IGNORED_BY_ALL, on);
            eng::enqueue(MainThreadCmd::SetIgnoredByAll(on));
        }
        CyclePlayerScale => {
            tr.player_scale_idx = step_idx(tr.player_scale_idx, PLAYER_SCALES.len(), delta);
            let s = PLAYER_SCALES[tr.player_scale_idx];
            eng::set_loop_ex(hook::LOOP_EX_PLAYER_SCALE, (s - 1.0).abs() > 0.01);
            eng::enqueue(MainThreadCmd::SetPlayerScale(s));
        }
        ToggleNoVehAutoCenter => {
            let on = !eng::is_loop_ex(hook::LOOP_EX_DISABLE_VEH_CAM_AUTOCENTER);
            eng::set_loop_ex(hook::LOOP_EX_DISABLE_VEH_CAM_AUTOCENTER, on);
            eng::enqueue(MainThreadCmd::SetDisableVehCamAutoCenter(on));
        }
        ToggleNoCinematicSlowMo => {
            let on = !eng::is_loop_ex(hook::LOOP_EX_NO_CINEMATIC_SLOWMO);
            eng::set_loop_ex(hook::LOOP_EX_NO_CINEMATIC_SLOWMO, on);
        }
        MaxAllPlayerStats => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(MainThreadCmd::MaxAllPlayerStats);
            return Some(("Maxed all player skills & stats".into(), true));
        }

        // --- Money & Cash ---
        ToggleUnlockCashCaps => {
            let on = !eng::is_loop_ex(hook::LOOP_EX_UNLOCK_CASH_CAPS);
            eng::set_loop_ex(hook::LOOP_EX_UNLOCK_CASH_CAPS, on);
            eng::enqueue(MainThreadCmd::SetUnlockCashCaps(on));
            return Some((
                format!(
                    "$100M Cash Cap Unlock {}",
                    if on { "ON" } else { "OFF (Vanilla Caps)" }
                ),
                true,
            ));
        }
        CycleCashAccount => {
            tr.cash_account = step_idx(tr.cash_account as usize, CASH_ACCOUNTS.len(), delta) as u8;
        }
        AddCash(amt) => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(MainThreadCmd::AddStoryCashAccount {
                amount: amt,
                account: tr.cash_account,
            });
            return Some((
                format!(
                    "+${amt} -> {}",
                    CASH_ACCOUNTS[tr.cash_account as usize]
                ),
                true,
            ));
        }
        RemoveCash(amt) => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(MainThreadCmd::RemoveStoryCashAccount {
                amount: amt,
                account: tr.cash_account,
            });
            return Some((
                format!(
                    "-${amt} <- {}",
                    CASH_ACCOUNTS[tr.cash_account as usize]
                ),
                true,
            ));
        }
        SetCashZero => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(MainThreadCmd::SetStoryCashAccount {
                amount: 0,
                account: tr.cash_account,
            });
            return Some((
                format!("Zeroed {}", CASH_ACCOUNTS[tr.cash_account as usize]),
                true,
            ));
        }
        RefreshCashBalances => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(MainThreadCmd::RefreshCashBalances);
            return Some(("Refreshed Story Mode cash balances".into(), true));
        }

        // --- Vehicle Spawner ---
        ToggleVehWarpIn => tr.veh_warp_in = !tr.veh_warp_in,
        ToggleVehKeepPrev => tr.veh_keep_prev = !tr.veh_keep_prev,
        ToggleVehDisableAlarm => {
            tr.veh_disable_alarm = !tr.veh_disable_alarm;
            return Some((
                format!(
                    "Spawn With Alarm Disabled {}",
                    if tr.veh_disable_alarm { "ON" } else { "OFF (Stock Alarm)" }
                ),
                true,
            ));
        }
        ToggleVehGhostPreview => {
            tr.veh_ghost_preview = !tr.veh_ghost_preview;
            if !tr.veh_ghost_preview {
                eng::enqueue(MainThreadCmd::ClearGhostVehiclePreview);
            }
            return Some((
                format!(
                    "3D World Ghost Preview {}",
                    if tr.veh_ghost_preview { "ON" } else { "OFF" }
                ),
                true,
            ));
        }
        CycleVehClass => {
            let n = spawner_classes(&eng::vehicles()).len();
            tr.veh_class_idx = step_idx(tr.veh_class_idx.min(n - 1), n, delta);
            tr.veh_page = 0;
        }
        CycleVehPage => {
            let all_vehs = eng::vehicles();
            let class_name = spawner_class_name(&all_vehs, tr.veh_class_idx);
            let count = if !all_vehs.is_empty() {
                all_vehs
                    .iter()
                    .filter(|v| spawner_matches_class(v, &class_name))
                    .count()
            } else {
                crate::veh_preview::mapped_vehicle_hashes()
                    .into_iter()
                    .filter(|&h| eng::names::lookup_vehicle(h).is_some())
                    .count()
            };
            let pages = count.div_ceil(SPAWNER_PAGE_SIZE).max(1);
            tr.veh_page = step_idx(tr.veh_page, pages, delta);
        }
        ToggleVehOpenCustomize => tr.veh_open_customize = !tr.veh_open_customize,
        DeleteLastSpawnedVeh | DeleteAllSpawnedVehs => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            let all = matches!(action, DeleteAllSpawnedVehs);
            if hook::my_spawned_vehicle_count() == 0 {
                return Some(("No spawned cars to delete".into(), false));
            }
            eng::enqueue(MainThreadCmd::DeleteMySpawnedVehicles { all });
            return Some((
                if all {
                    "Deleting all your spawned cars".into()
                } else {
                    "Deleting your last spawned car".into()
                },
                true,
            ));
        }
        UnlockVaultRadio => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(MainThreadCmd::UnlockVaultRadio);
            return Some(("Adding The Vault Radio to your radio wheel...".into(), true));
        }
        CustomizeReset => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            hook::customize_paint_snapshot()?;
            hook::customize_reset();
            return Some(("Putting this car back to original...".into(), true));
        }
        CustomizeRescan => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(MainThreadCmd::CustomizeRescan);
            return Some(("Scanning this car's paints & parts...".into(), true));
        }
        CustomizePaint(slot) => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            let p = hook::customize_paint_snapshot()?;
            let sw = &p.swatches[usize::from(slot.min(1))];
            if sw.is_empty() {
                return None;
            }
            let next = match sw.iter().position(|&(h, _)| h == p.current[usize::from(slot.min(1))]) {
                Some(i) => step_idx(i, sw.len(), delta),
                None if delta < 0 => sw.len() - 1,
                None => 0,
            };
            hook::customize_set_paint(slot, sw[next].0);
            let name = p.names[usize::from(slot.min(1))]
                .get(next)
                .cloned()
                .unwrap_or_else(|| format!("Paint {}", next + 1));
            let which = if slot == 0 { "Main Color" } else { "Second Color" };
            return Some((format!("{which} -> {name}"), true));
        }
        CustomizeFactoryCombo => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            let p = hook::customize_paint_snapshot()?;
            if p.combo_count == 0 {
                return None;
            }
            let n = p.combo_count as usize;
            let next = if p.combo_idx == u32::MAX {
                if delta < 0 { n - 1 } else { 0 }
            } else {
                step_idx(p.combo_idx as usize, n, delta)
            };
            hook::customize_set_factory_combo(next as u32);
            return Some((format!("Factory Colors -> Combo {} of {n}", next + 1), true));
        }
        CustomizePart(cat_hash) => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            let (_, cats) = hook::lsc_categories_snapshot();
            let c = cats.iter().find(|c| c.cat_hash == cat_hash)?;
            let opts = customize_part_options(c);
            if opts.is_empty() {
                return None;
            }
            let next = match opts.iter().position(|&h| h == c.current_item) {
                Some(i) => step_idx(i, opts.len(), delta),
                None if delta < 0 => opts.len() - 1,
                None => 0,
            };
            hook::customize_set_part(cat_hash, opts[next]);
            let name = customize_part_name(c, opts[next], next, opts.len());
            return Some((format!("{} -> {name}", c.label), true));
        }
        CycleSpawnPaintPrimary => {
            tr.spawn_paint_primary_idx =
                step_idx(tr.spawn_paint_primary_idx, eng::SPAWN_PAINT_CHOICES, delta);
            let name = spawn_paint_label(tr.spawn_paint_primary_idx, false);
            return Some((format!("Spawn Color: Main -> {name}"), true));
        }
        CycleSpawnPaintSecondary => {
            tr.spawn_paint_secondary_idx =
                step_idx(tr.spawn_paint_secondary_idx, eng::SPAWN_PAINT_CHOICES, delta);
            let name = spawn_paint_label(tr.spawn_paint_secondary_idx, true);
            return Some((format!("Spawn Color: Second -> {name}"), true));
        }
        SpawnVehicle(hash64) => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            hook::customize_clear();
            eng::enqueue(MainThreadCmd::SpawnVehicleHash64 {
                hash64,
                keep_prev: tr.veh_keep_prev,
                warp_inside: tr.veh_warp_in,
                disable_alarm: tr.veh_disable_alarm,
                primary_paint: tr.spawn_paint_primary_idx.min(eng::SPAWN_PAINT_CHOICES - 1) as u8,
                secondary_paint: tr.spawn_paint_secondary_idx.min(eng::SPAWN_PAINT_CHOICES - 1)
                    as u8,
            });
            crate::neural_engine::trigger_scene_reset();
            return Some((
                if tr.veh_disable_alarm {
                    "Spawning vehicle (alarm disabled)...".into()
                } else {
                    "Spawning vehicle...".into()
                },
                true,
            ));
        }
        RefreshCatalogs => {
            let msg = eng::reload();
            return Some((msg, true));
        }

        // --- Vehicle Customs ---
        RepairAndWashVeh => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(MainThreadCmd::VehicleRepairSilent);
            eng::enqueue(MainThreadCmd::WashVehicleNative);
            return Some(("Vehicle repaired & washed".into(), true));
        }
        MaxUpgradeVeh => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            if hook::player_in_vehicle_sampled() && !hook::player_in_vehicle() {
                return Some((
                    "Get in the car first: Max Performance only upgrades the car you're in".into(),
                    false,
                ));
            }
            eng::enqueue(MainThreadCmd::MaxUpgradeVehicle);
            eng::enqueue(MainThreadCmd::MaxOutVehicleLscMods);
            return Some(("Installed Max Performance & LSC Upgrades".into(), true));
        }
        FlipVehUpright => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(MainThreadCmd::FlipVehicleUpright);
            return Some(("Flipped vehicle upright".into(), true));
        }
        WarpNearestVeh => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(MainThreadCmd::TeleportIntoNearestVehicle);
            crate::neural_engine::trigger_scene_reset();
            return Some(("Warped into nearest vehicle".into(), true));
        }
        WarpLastSpawnedVeh => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(MainThreadCmd::WarpIntoLastSpawnedVehicle);
            crate::neural_engine::trigger_scene_reset();
            return Some(("Warped into last spawned vehicle".into(), true));
        }
        DeleteCurrentVeh => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(MainThreadCmd::DeleteCurrentVehicle);
            return Some(("Deleted current vehicle".into(), true));
        }
        ToggleVehGod => {
            let on = !eng::is_loop(hook::LOOP_VEH_GOD);
            eng::set_loop(hook::LOOP_VEH_GOD, on);
            eng::enqueue(MainThreadCmd::SetVehicleGodMode(on));
        }
        ToggleVehAutoRepair => {
            let on = !eng::is_loop(hook::LOOP_VEH_AUTO_REPAIR);
            eng::set_loop(hook::LOOP_VEH_AUTO_REPAIR, on);
        }
        ToggleVehAutoClean => {
            let on = !eng::is_loop(hook::LOOP_AUTO_CLEAN);
            eng::set_loop(hook::LOOP_AUTO_CLEAN, on);
        }
        ToggleVehHornBoost => {
            let on = !eng::is_loop(hook::LOOP_VEH_HORN_BOOST);
            eng::set_loop(hook::LOOP_VEH_HORN_BOOST, on);
        }
        CycleVehPowerMult => {
            tr.veh_power_idx = step_idx(tr.veh_power_idx, VEH_POWER_MULTS.len(), delta);
            let m = VEH_POWER_MULTS[tr.veh_power_idx];
            hook::set_veh_power_mult(m);
            eng::set_loop(hook::LOOP_VEH_POWER, m > 1.05);
        }
        ToggleVehFly => {
            let on = !eng::is_loop(hook::LOOP_VEH_FLY);
            eng::set_loop(hook::LOOP_VEH_FLY, on);
        }
        ToggleNoFlightHeightLimit => {
            let on = !eng::is_loop_ex(hook::LOOP_EX_NO_FLIGHT_HEIGHT_LIMIT);
            eng::set_loop_ex(hook::LOOP_EX_NO_FLIGHT_HEIGHT_LIMIT, on);
            eng::enqueue(MainThreadCmd::SetNoFlightHeightLimit(on));
        }
        ToggleVehDriveWater => {
            let on = !eng::is_loop(hook::LOOP_VEH_DRIVE_ON_WATER);
            eng::set_loop(hook::LOOP_VEH_DRIVE_ON_WATER, on);
        }
        ToggleVehCarJump => {
            let on = !eng::is_loop(hook::LOOP_VEH_CAR_JUMP);
            eng::set_loop(hook::LOOP_VEH_CAR_JUMP, on);
        }
        ToggleVehSuperBrake => {
            let on = !eng::is_loop(hook::LOOP_VEH_SUPER_BRAKE);
            eng::set_loop(hook::LOOP_VEH_SUPER_BRAKE, on);
        }
        ToggleVehStickyTires => {
            let on = !eng::is_loop(hook::LOOP_VEH_STICKY_TIRES);
            eng::set_loop(hook::LOOP_VEH_STICKY_TIRES, on);
        }
        ToggleVehRampPlow => {
            let on = !eng::is_loop(hook::LOOP_VEH_RAMP_PLOW);
            eng::set_loop(hook::LOOP_VEH_RAMP_PLOW, on);
        }
        ToggleVehInfFuel => {
            let on = !eng::is_loop(hook::LOOP_VEH_INF_FUEL);
            eng::set_loop(hook::LOOP_VEH_INF_FUEL, on);
        }
        ToggleVehRainbowPaint => {
            let on = !eng::is_loop(hook::LOOP_VEH_RAINBOW);
            eng::set_loop(hook::LOOP_VEH_RAINBOW, on);
        }
        ToggleVehRainbowNeon => {
            let on = !eng::is_loop(hook::LOOP_VEH_RAINBOW_NEON);
            eng::set_loop(hook::LOOP_VEH_RAINBOW_NEON, on);
            if on {
                eng::enqueue(MainThreadCmd::SetVehicleNeonEnabled(true));
            }
        }
        CyclePrimaryPaint => {
            tr.paint_primary_idx =
                step_idx(tr.paint_primary_idx, eng::VEHICLE_PAINT_PRESETS.len(), delta);
            let (name, rgb) = eng::VEHICLE_PAINT_PRESETS[tr.paint_primary_idx];
            eng::enqueue(MainThreadCmd::SetVehicleCustomRgb(rgb));
            return Some((format!("Primary Paint -> {name}"), true));
        }
        CycleSecondaryPaint => {
            tr.paint_secondary_idx =
                step_idx(tr.paint_secondary_idx, eng::VEHICLE_PAINT_PRESETS.len(), delta);
            let (name, rgb) = eng::VEHICLE_PAINT_PRESETS[tr.paint_secondary_idx];
            eng::enqueue(MainThreadCmd::SetVehicleSecondaryRgb(rgb));
            return Some((format!("Secondary Paint -> {name}"), true));
        }
        CycleNeonColor => {
            tr.neon_color_idx =
                step_idx(tr.neon_color_idx, eng::VEHICLE_PAINT_PRESETS.len(), delta);
            let (name, rgb) = eng::VEHICLE_PAINT_PRESETS[tr.neon_color_idx];
            eng::enqueue(MainThreadCmd::SetVehicleNeonEnabled(true));
            eng::enqueue(MainThreadCmd::SetVehicleNeonRgb(rgb));
            return Some((format!("Neon Underglow -> {name}"), true));
        }
        ToggleVehEngine => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(MainThreadCmd::ToggleVehicleEngine);
            return Some(("Toggled vehicle engine".into(), true));
        }
        ToggleVehHeadlights => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            tr.veh_headlights_on = !tr.veh_headlights_on;
            eng::enqueue(MainThreadCmd::SetVehicleHeadlights(tr.veh_headlights_on));
            return Some((
                format!(
                    "Vehicle Headlights {}",
                    if tr.veh_headlights_on { "ON" } else { "OFF" }
                ),
                true,
            ));
        }
        ToggleVehHighBeams => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            tr.veh_highbeams_on = !tr.veh_highbeams_on;
            eng::enqueue(MainThreadCmd::SetVehicleHighBeams(tr.veh_highbeams_on));
            return Some((
                format!(
                    "Vehicle High Beams {}",
                    if tr.veh_highbeams_on { "ON" } else { "OFF" }
                ),
                true,
            ));
        }
        OpenAllDoors => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(vehicle_doors_all_cmd(true));
            return Some(("Opened all doors".into(), true));
        }
        CloseAllDoors => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(vehicle_doors_all_cmd(false));
            return Some(("Closed all doors".into(), true));
        }
        RandomizePlate => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(MainThreadCmd::RandomizeVehiclePlate);
            return Some(("Randomized license plate".into(), true));
        }
        BypassImmobilizerTracker => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(MainThreadCmd::DisarmCurrentOrNearestVehAlarm);
            eng::enqueue(MainThreadCmd::BypassCurrentOrNearestVehCloneKey);
            eng::enqueue(MainThreadCmd::DisableCurrentOrNearestVehTracker);
            return Some(("Disarmed vehicle alarm, immobilizer & GPS tracker".into(), true));
        }
        RegisterCurrentVeh => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(MainThreadCmd::RegisterCurrentVehicle);
            return Some((
                "Registered current vehicle as yours (alarm & tracker cleared)".into(),
                true,
            ));
        }
        DeliverRegisteredVeh(id) => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(MainThreadCmd::DeliverRegisteredVehicle {
                id,
                warp_inside: false,
            });
            crate::neural_engine::trigger_scene_reset();
            return Some(("Delivering your registered vehicle ahead...".into(), true));
        }
        WarpRegisteredVeh(id) => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(MainThreadCmd::DeliverRegisteredVehicle {
                id,
                warp_inside: true,
            });
            crate::neural_engine::trigger_scene_reset();
            return Some(("Warping into your registered vehicle...".into(), true));
        }
        SetActiveRegisteredVeh(id) => {
            eng::enqueue(MainThreadCmd::SetActiveRegisteredVehicle(id));
            return Some(("Selected active registered vehicle".into(), true));
        }
        UnregisterVeh(id) => {
            eng::enqueue(MainThreadCmd::UnregisterVehicle(id));
            return Some(("Removed vehicle from registered garage".into(), true));
        }
        ToggleAutoRestoreRegisteredVeh => {
            let next = !eng::registered_vehicles_snapshot().auto_restore_on_boot;
            eng::enqueue(MainThreadCmd::SetAutoRestoreRegisteredVehicle(next));
            return Some((
                format!(
                    "Auto-Restore Registered Ride on Restart: {}",
                    if next { "ON" } else { "OFF" }
                ),
                true,
            ));
        }

        // --- Weapons & Fun Guns ---
        GiveAllWeapons => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            let live = eng::weapons();
            let triples: Vec<(u32, u32, u32)> = if !live.is_empty() {
                eng::trainer::select_balanced_loadout(&live, 48)
            } else {
                collect_weapon_armory_entries()
                    .into_iter()
                    .take(48)
                    .map(|w| (w.hash32, w.award_hash32, w.ammo_award_hash32))
                    .collect()
            };
            if triples.is_empty() {
                return Some((
                    "Weapon catalog still scanning — try again in a second".into(),
                    false,
                ));
            }
            hook::enqueue_give_weapon_list(&triples);
            eng::enqueue(MainThreadCmd::RefillAllAmmo);
            eng::enqueue(MainThreadCmd::InstantRefillWeaponAmmo);
            return Some((
                format!("Granted {} GTA VI weapons + full ammo", triples.len()),
                true,
            ));
        }
        EquipReadyKit(i) => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            let kits = &eng::my_lists::READY_KITS;
            let kit = &kits[(i as usize).min(kits.len() - 1)];
            return Some(equip_loadout(kit.name, &kit.weapons, kit.silenced));
        }
        EquipMyLoadout(i) => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            let lo = eng::my_lists::my_loadout(i as usize);
            if lo.iter().all(|&h| h == 0) {
                return Some((
                    format!(
                        "My Loadout {} is empty. Pick its weapons under Edit My Loadout first.",
                        i as usize + 1
                    ),
                    false,
                ));
            }
            return Some(equip_loadout(&format!("My Loadout {}", i as usize + 1), &lo, false));
        }
        CycleLoadoutEdit => {
            tr.loadout_edit_idx =
                step_idx(tr.loadout_edit_idx, eng::my_lists::MY_LOADOUT_COUNT, delta);
            return Some((format!("Editing My Loadout {}", tr.loadout_edit_idx + 1), true));
        }
        CycleLoadoutPlace(place) => {
            let place = (place as usize).min(eng::my_lists::LOADOUT_PLACES - 1);
            let cands = loadout_place_choices(place);
            let idx = tr.loadout_edit_idx.min(eng::my_lists::MY_LOADOUT_COUNT - 1);
            let cur = eng::my_lists::my_loadout(idx)[place];
            let pos = cands.iter().position(|c| c.0 == cur).unwrap_or(0);
            let next = step_idx(pos, cands.len(), delta);
            let (hash32, name) = cands[next].clone();
            return Some(match eng::my_lists::set_my_loadout_place(idx, place, hash32) {
                Ok(()) => (
                    format!("{}: {name}", eng::my_lists::PLACE_NAMES[place]),
                    true,
                ),
                Err(e) => (e, false),
            });
        }
        ClearMyLoadout => {
            let idx = tr.loadout_edit_idx.min(eng::my_lists::MY_LOADOUT_COUNT - 1);
            return Some(
                match eng::my_lists::set_my_loadout(idx, [0; eng::my_lists::LOADOUT_PLACES]) {
                    Ok(()) => (format!("Emptied My Loadout {}", idx + 1), true),
                    Err(e) => (e, false),
                },
            );
        }
        SilencersOn => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(MainThreadCmd::Silencers(true));
            return Some(("Fitting silencers (result in M0_mod_menu.log)".into(), true));
        }
        SilencersOff => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(MainThreadCmd::Silencers(false));
            return Some(("Taking silencers off".into(), true));
        }
        ToggleKeepSilencers => {
            let on = !hook::keep_silencers_on();
            hook::set_keep_silencers(on);
            return Some((
                if on { "Keep Silencers On: ON" } else { "Keep Silencers On: OFF" }.into(),
                true,
            ));
        }
        FillNitrous => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            if hook::player_in_vehicle_sampled() && !hook::player_in_vehicle() {
                return Some(("Get in a car first".into(), false));
            }
            eng::enqueue(MainThreadCmd::FillNitrous);
            return Some(("Filling nitrous (result in M0_mod_menu.log)".into(), true));
        }
        ToggleInfiniteNitrous => {
            let on = !hook::infinite_nitrous_on();
            hook::set_infinite_nitrous(on);
            return Some((
                if on { "Infinite Nitrous ON" } else { "Infinite Nitrous OFF" }.into(),
                true,
            ));
        }
        ToggleMaxPerfGrip => {
            let on = !hook::max_perf_grip();
            hook::set_max_perf_grip(on);
            return Some((format!("Max Performance race grip {}", if on { "ON" } else { "OFF" }), true));
        }
        ToggleMaxPerfNeon => {
            let on = !hook::max_perf_neon();
            hook::set_max_perf_neon(on);
            return Some((format!("Max Performance neon {}", if on { "ON" } else { "OFF" }), true));
        }
        RefillAllAmmo => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(MainThreadCmd::RefillAllAmmo);
            eng::enqueue(MainThreadCmd::InstantRefillWeaponAmmo);
            return Some(("Refilled all weapon ammo".into(), true));
        }
        RemoveAllWeapons => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(MainThreadCmd::RemoveAllWeapons);
            return Some(("Removed all weapons".into(), true));
        }
        ToggleInfAmmo => {
            let on = !eng::is_loop(hook::LOOP_INF_AMMO);
            eng::set_loop(hook::LOOP_INF_AMMO, on);
            eng::enqueue(MainThreadCmd::SetWeaponInfAmmo(on));
        }
        ToggleNoReload => {
            let on = !eng::is_loop(hook::LOOP_NO_RELOAD);
            eng::set_loop(hook::LOOP_NO_RELOAD, on);
            eng::enqueue(MainThreadCmd::SetWeaponNoReload(on));
        }
        ToggleOneHitKill => {
            let on = !eng::is_loop(hook::LOOP_ONE_HIT_KILL);
            eng::set_loop(hook::LOOP_ONE_HIT_KILL, on);
            eng::enqueue(MainThreadCmd::SetOneHitKill(on));
        }
        CycleDamageMult => {
            tr.wep_dmg_idx = step_idx(tr.wep_dmg_idx, WEP_DMG_MULTS.len(), delta);
            let m = WEP_DMG_MULTS[tr.wep_dmg_idx];
            hook::set_weapon_damage_mult(m);
            eng::set_loop(hook::LOOP_DAMAGE_MULT, m > 1.05);
            eng::enqueue(MainThreadCmd::SetDamageMult(m));
        }
        ToggleExplosiveAmmo => {
            let on = !eng::is_loop(hook::LOOP_EXPLOSIVE_AMMO);
            eng::set_loop(hook::LOOP_EXPLOSIVE_AMMO, on);
        }
        ToggleFireAmmo => {
            let on = !eng::is_loop(hook::LOOP_FIRE_AMMO);
            eng::set_loop(hook::LOOP_FIRE_AMMO, on);
        }
        ToggleExplosiveMelee => {
            let on = !eng::is_loop(hook::LOOP_EXPLOSIVE_MELEE);
            eng::set_loop(hook::LOOP_EXPLOSIVE_MELEE, on);
        }
        ToggleNoWepDegrade => {
            let on = !eng::is_loop(hook::LOOP_NO_WEP_DEGRADATION);
            eng::set_loop(hook::LOOP_NO_WEP_DEGRADATION, on);
            eng::enqueue(MainThreadCmd::SetWeaponNeverDegrade(on));
        }
        CycleFunGun => {
            tr.fun_gun_idx = step_idx(tr.fun_gun_idx, eng::FUN_GUN_MODES.len(), delta);
            hook::set_fun_gun_mode(tr.fun_gun_idx as u32);
            eng::set_loop(hook::LOOP_FUN_GUN, tr.fun_gun_idx != 0);
            return Some((
                format!("Fun Gun -> {}", eng::FUN_GUN_MODES[tr.fun_gun_idx]),
                true,
            ));
        }
        SetFunGunMode(idx) => {
            tr.fun_gun_idx = idx.min(eng::FUN_GUN_MODES.len().saturating_sub(1));
            hook::set_fun_gun_mode(tr.fun_gun_idx as u32);
            eng::set_loop(hook::LOOP_FUN_GUN, tr.fun_gun_idx != 0);
            return Some((
                format!("Fun Gun -> {}", eng::FUN_GUN_MODES[tr.fun_gun_idx]),
                true,
            ));
        }
        CycleWeaponCat => {
            tr.wep_cat_idx = step_idx(tr.wep_cat_idx, eng::WEAPON_CATEGORIES.len(), delta);
            tr.wep_page = 0;
        }
        CycleWepPage => {
            let cat_name =
                eng::WEAPON_CATEGORIES[tr.wep_cat_idx.min(eng::WEAPON_CATEGORIES.len() - 1)];
            let armory = collect_weapon_armory_entries();
            let count = armory
                .iter()
                .filter(|w| cat_name == "All Weapons" || w.category.eq_ignore_ascii_case(cat_name))
                .count();
            let pages = count.div_ceil(SPAWNER_PAGE_SIZE).max(1);
            tr.wep_page = step_idx(tr.wep_page, pages, delta);
        }
        GiveWeapon(hash32, award_hash32, ammo_award_hash32) => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            let wep_name = eng::names::lookup_weapon(hash32)
                .filter(|n| !n.is_empty())
                .or_else(|| {
                    eng::weapons()
                        .into_iter()
                        .find(|w| w.hash32 == hash32)
                        .map(|w| {
                            if !w.name.is_empty() {
                                w.name
                            } else {
                                w.model_name
                            }
                        })
                })
                .unwrap_or_else(|| format!("0x{hash32:08X}"));
            eng::enqueue(MainThreadCmd::GiveWeapon {
                hash32,
                award_hash32,
                ammo_award_hash32,
                equip: true,
            });
            return Some((format!("Equipped {wep_name}"), true));
        }

        // --- Teleport & FreeCam ---
        ToggleAutoTpWaypoint => {
            let on = !eng::is_loop_ex(hook::LOOP_EX_AUTO_TP_WAYPOINT);
            eng::set_loop_ex(hook::LOOP_EX_AUTO_TP_WAYPOINT, on);
        }
        ToggleRevealFullMap => {
            tr.reveal_map = !tr.reveal_map;
            eng::enqueue(MainThreadCmd::SetRevealFullMap(tr.reveal_map));
            return Some((
                format!(
                    "Full Map Fog Reveal {}",
                    if tr.reveal_map { "ON" } else { "OFF" }
                ),
                true,
            ));
        }
        SkyfallDrop => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(MainThreadCmd::ForcePlayerSkyfall);
            crate::neural_engine::trigger_scene_reset();
            return Some(("Skyfall launched!".into(), true));
        }
        SaveCurrentSpot => {
            return Some(match eng::save_current_bookmark() {
                Ok(m) => (m, true),
                Err(e) => (e, false),
            });
        }
        TeleportBookmark(idx) => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            let list = eng::bookmarks();
            if let Some(b) = list.get(idx) {
                eng::enqueue(MainThreadCmd::TeleportSafe(b.coords));
                crate::neural_engine::trigger_scene_reset();
                return Some((format!("Warped -> {}", b.name), true));
            }
        }
        CycleAtlasRegion => {
            let cats = atlas_categories(&eng::locations());
            tr.atlas_cat_idx = step_idx(tr.atlas_cat_idx, cats.len(), delta);
            tr.atlas_page = 0;
        }
        CycleAtlasPage => {
            let locs = eng::locations();
            let cats = atlas_categories(&locs);
            let active_cat = cats
                .get(tr.atlas_cat_idx)
                .map(String::as_str)
                .unwrap_or("All Regions");
            let count = locs
                .iter()
                .filter(|l| {
                    active_cat == "All Regions" || l.category.eq_ignore_ascii_case(active_cat)
                })
                .count();
            let pages = count.div_ceil(SPAWNER_PAGE_SIZE).max(1);
            tr.atlas_page = step_idx(tr.atlas_page, pages, delta);
        }
        TeleportLocation(idx) => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            let locs = eng::locations();
            if let Some(loc) = locs.get(idx) {
                eng::enqueue(MainThreadCmd::TeleportSafe([loc.x, loc.y, loc.z]));
                crate::neural_engine::trigger_scene_reset();
                return Some((format!("Warped -> {}", loc.name), true));
            }
        }

        // --- World, Time & Weather ---
        CycleClockHour => {
            let d = if delta == 0 { 1 } else { delta };
            tr.clock_hour = (tr.clock_hour + d).rem_euclid(24);
            eng::enqueue(MainThreadCmd::SetClockTime {
                hour: tr.clock_hour,
                minute: 0,
                second: 0,
            });
        }
        ToggleFreezeClock => {
            tr.freeze_clock = !tr.freeze_clock;
            eng::enqueue(MainThreadCmd::SetClockPaused(tr.freeze_clock));
        }
        SetQuickTime(h, m) => {
            tr.clock_hour = h;
            eng::enqueue(MainThreadCmd::SetClockTime {
                hour: h,
                minute: m,
                second: 0,
            });
            return Some((format!("World Clock -> {:02}:{:02}", h, m), true));
        }
        CycleWeatherOnce => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(MainThreadCmd::CycleWeather);
            return Some(("Cycled to next weather".into(), true));
        }
        CycleWeatherOverride => {
            let weathers = eng::weathers();
            let len = weathers.len().max(12);
            tr.weather_idx = step_idx(tr.weather_idx, len, delta);
            let id = weathers
                .get(tr.weather_idx)
                .map(|w| w.id)
                .unwrap_or(tr.weather_idx as i32);
            eng::enqueue(MainThreadCmd::ForceWeather {
                prev: id,
                next: id,
                interp: 0.0,
                lock: tr.weather_lock,
            });
        }
        ToggleWeatherLock => {
            tr.weather_lock = !tr.weather_lock;
            let weathers = eng::weathers();
            let id = weathers
                .get(tr.weather_idx)
                .map(|w| w.id)
                .unwrap_or(tr.weather_idx as i32);
            eng::enqueue(MainThreadCmd::ForceWeather {
                prev: id,
                next: id,
                interp: 0.0,
                lock: tr.weather_lock,
            });
        }
        CycleSkyPreset => {
            tr.sky_idx = step_idx(tr.sky_idx, eng::SKY_COLOR_PRESETS.len(), delta);
            let (name, rgb) = eng::SKY_COLOR_PRESETS[tr.sky_idx];
            match rgb {
                Some(c) => eng::enqueue(MainThreadCmd::SetSkyColor {
                    enabled: true,
                    rgb: c,
                }),
                None => eng::enqueue(MainThreadCmd::SetSkyColor {
                    enabled: false,
                    rgb: [1.0, 1.0, 1.0],
                }),
            };
            return Some((format!("Sky Atmosphere -> {name}"), true));
        }
        CycleWindSpeed => {
            tr.wind_idx = step_idx(tr.wind_idx, WIND_VALS.len(), delta);
            let (_, spd) = WIND_VALS[tr.wind_idx];
            eng::enqueue(MainThreadCmd::SetWindSpeed(spd));
        }
        CycleTimeScale => {
            tr.timescale_idx = step_idx(tr.timescale_idx, TIMESCALE_VALS.len(), delta);
            let (_, ts) = TIMESCALE_VALS[tr.timescale_idx];
            eng::enqueue(MainThreadCmd::SetTimeScale(ts));
        }
        CycleGravity => {
            tr.gravity_idx = step_idx(tr.gravity_idx, GRAVITY_VALS.len(), delta);
            let (_, g) = GRAVITY_VALS[tr.gravity_idx];
            eng::enqueue(MainThreadCmd::SetWorldGravity(g));
        }
        CycleSeaFlood => {
            tr.sea_idx = step_idx(tr.sea_idx, SEA_FLOOD_VALS.len(), delta);
            match SEA_FLOOD_VALS[tr.sea_idx].1 {
                Some(off) => {
                    eng::enqueue(MainThreadCmd::SetSeaLevelOffset(off));
                }
                None => {
                    eng::enqueue(MainThreadCmd::ResetWaterAndSeaLevel);
                }
            }
        }
        ToggleDisableTraffic => {
            let on = !eng::is_loop_ex(hook::LOOP_EX_DISABLE_TRAFFIC);
            eng::set_loop_ex(hook::LOOP_EX_DISABLE_TRAFFIC, on);
            if !on {
                eng::enqueue(MainThreadCmd::SetVehDensity(1.0));
            }
        }
        ToggleDisableNpcs => {
            let on = !eng::is_loop_ex(hook::LOOP_EX_DISABLE_NPCS);
            eng::set_loop_ex(hook::LOOP_EX_DISABLE_NPCS, on);
            if !on {
                eng::enqueue(MainThreadCmd::SetPedDensity(1.0));
            }
        }
        ToggleFreezeWorld => {
            let on = !eng::is_loop_ex(hook::LOOP_EX_FREEZE_WORLD);
            eng::set_loop_ex(hook::LOOP_EX_FREEZE_WORLD, on);
        }
        TogglePedRiot => {
            let on = !eng::is_loop(hook::LOOP_PED_RIOT);
            eng::set_loop(hook::LOOP_PED_RIOT, on);
        }
        ToggleZombieMode => {
            let on = !eng::is_loop_ex(hook::LOOP_EX_ZOMBIE_MODE);
            eng::set_loop_ex(hook::LOOP_EX_ZOMBIE_MODE, on);
        }
        ToggleRainboTraffic => {
            tr.rainbo_traffic = !tr.rainbo_traffic;
            eng::enqueue(MainThreadCmd::SetRainbomizerTraffic {
                enabled: tr.rainbo_traffic,
                include_all: true,
            });
            eng::enqueue(MainThreadCmd::SetRainbomizerTrafficColors(tr.rainbo_traffic));
        }
        ClearAreaAll => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(MainThreadCmd::ClearArea {
                vehicles: true,
                peds: true,
                props: false,
                radius: 120.0,
            });
            return Some(("Cleared nearby vehicles & NPCs (120m)".into(), true));
        }

        // --- Bodyguards & NPCs ---
        CloneAsBodyguard => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(MainThreadCmd::ClonePlayerPed {
                role: 1,
                weapon_hash32: 0,
                invincible: true,
            });
            eng::set_loop(hook::LOOP_BODYGUARD_FOLLOW, true);
            return Some(("Spawned invincible armed bodyguard".into(), true));
        }
        CommandDefendersFollow => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(MainThreadCmd::CommandDefenders { mode: 1 });
            return Some(("Bodyguards regrouping on you".into(), true));
        }
        CommandDefendersAttack => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(MainThreadCmd::CommandDefenders { mode: 0 });
            return Some(("Bodyguards engaging threats".into(), true));
        }
        ClearBodyguards => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::set_loop(hook::LOOP_BODYGUARD_FOLLOW, false);
            eng::enqueue(MainThreadCmd::ClearBodyguards);
            return Some(("Cleared all spawned bodyguards".into(), true));
        }
        ForcePushShockwave => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(MainThreadCmd::ForcePushShockwave {
                radius: 35.0,
                strength: 28.0,
            });
            return Some(("Force Push Shockwave!".into(), true));
        }
        ExplodeNearbyVehs => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(MainThreadCmd::ExplodeNearbyVehicles { radius: 60.0 });
            return Some(("Exploded nearby vehicles".into(), true));
        }
        LaunchNearbyPeds => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(MainThreadCmd::LaunchNearbyPeds { radius: 45.0 });
            return Some(("Launched nearby NPCs".into(), true));
        }
        ToggleMeteorShower => {
            let on = !eng::is_loop(hook::LOOP_METEOR_SHOWER);
            eng::set_loop(hook::LOOP_METEOR_SHOWER, on);
        }
        SpawnZombieHorde => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(MainThreadCmd::SpawnZombieHorde(10));
            return Some(("Spawned 10 zombies nearby".into(), true));
        }
        ClearZombieHorde => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(MainThreadCmd::ClearZombieHorde);
            return Some(("Cleared zombie horde".into(), true));
        }
        CyclePedRole => {
            tr.ped_role_idx = step_idx(tr.ped_role_idx, PED_ROLES.len(), delta);
        }
        CyclePedFilter => {
            tr.ped_filter_idx = step_idx(tr.ped_filter_idx, PED_FILTERS.len(), delta);
            tr.ped_page = 0;
        }
        CyclePedPage => {
            let all_peds = eng::peds();
            let count = all_peds
                .iter()
                .filter(|p| match tr.ped_filter_idx {
                    1 => p.category == PedCatalogCategory::Npc,
                    2 => p.category == PedCatalogCategory::Animal,
                    3 => p.category == PedCatalogCategory::Player,
                    _ => true,
                })
                .count();
            let pages = count.div_ceil(SPAWNER_PAGE_SIZE).max(1);
            tr.ped_page = step_idx(tr.ped_page, pages, delta);
        }
        SpawnPed(hash64) => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            let role = match tr.ped_role_idx {
                0 => 1u8, // Bodyguard
                2 => 2u8, // Attacker
                _ => 0u8, // Neutral
            };
            eng::enqueue(MainThreadCmd::SpawnPedEx {
                hash64,
                role,
                weapon_hash32: 0,
                invincible: role == 1,
                add_to_spooner: false,
            });
            if role == 1 {
                eng::set_loop(hook::LOOP_BODYGUARD_FOLLOW, true);
            }
            return Some((format!("Spawned {} ped", PED_ROLES[tr.ped_role_idx]), true));
        }

        // --- Built-In Protagonist Swap (Alpha 2.0) ---
        ToggleProtagSwapMod => {
            let now_on = eng::protag_swap::restore();
            eng::protag_swap::set_enabled(now_on);
            crate::neural_engine::trigger_scene_reset();
            return Some((
                format!("Protagonist Swap {}", if now_on { "ON" } else { "OFF (Vanilla)" }),
                true,
            ));
        }
        CycleProtagChar(lead) => {
            let who = eng::protag_swap::cycle_character(lead, delta);
            crate::neural_engine::trigger_scene_reset();
            let lead_name = if lead == 0 { "Lucia" } else { "Jason" };
            return Some((format!("{lead_name} -> {who} (applying in 0.5s)"), true));
        }
        CycleProtagLook(lead) => {
            if let Some((idx, cnt)) = eng::protag_swap::cycle_look(lead, delta) {
                let c = eng::protag_swap::character(lead);
                let label = if eng::protag_swap::is_base_skin_index(lead, idx, cnt) {
                    format!("{} outfit -> Base Skin", c.name)
                } else if cnt > 0 {
                    format!("{} outfit -> {idx}/{}", c.name, cnt - 1)
                } else {
                    format!("{} outfit -> {idx}", c.name)
                };
                return Some((label, true));
            }
            return Some(("Pick a character first to cycle outfits".into(), false));
        }
        ToggleProtagWardrobe(lead) => {
            let on = eng::protag_swap::toggle_wardrobe(lead);
            let lead_name = if lead == 0 { "Lucia" } else { "Jason" };
            return Some((
                format!(
                    "{lead_name}'s Wardrobe {}",
                    if on { "ON (Game Clothes)" } else { "OFF (Keep Outfit)" }
                ),
                true,
            ));
        }
        ToggleProtagSwapPlaces => {
            let on = eng::protag_swap::toggle_swap_places();
            crate::neural_engine::trigger_scene_reset();
            return Some((
                format!("Swap Places {}", if on { "ON (No Doubles)" } else { "OFF" }),
                true,
            ));
        }
        ToggleProtagPersistSwap => {
            let on = eng::protag_swap::toggle_persist_swap();
            return Some((
                format!(
                    "Save Swap Across Launches {}",
                    if on {
                        "ON (Will auto-apply next boot)"
                    } else {
                        "OFF (Session-only — clean vanilla next boot)"
                    }
                ),
                true,
            ));
        }
        ToggleKeepCutsceneMasks => {
            let on = !eng::is_loop_ex(hook::LOOP_EX_KEEP_CUTSCENE_MASKS);
            eng::set_loop_ex(hook::LOOP_EX_KEEP_CUTSCENE_MASKS, on);
            if on {
                eng::enqueue(MainThreadCmd::InspectEquippedMetaPedParts { nearest_npc: false });
            } else {
                eng::protag_swap::invalidate_unswapped_headgear_cats(&[]);
            }
            let snap = eng::protag_swap::status_snapshot();
            let bits = eng::protag_swap::cutscene_mask_hooks_detail();
            return Some((
                if on {
                    if !snap.cutscene_mask_hooks_active {
                        format!(
                            "Keep Masks & Headgear in Cutscenes ON — warning: native mask hooks inactive (bits={bits:#x}, check protagonist-swap.log)!"
                        )
                    } else if bits != 0b111 {
                        format!(
                            "Keep Masks & Headgear in Cutscenes ON (partial native hooks bits={bits:#x} — see protagonist-swap.log)"
                        )
                    } else {
                        "Keep Masks & Headgear in Cutscenes ON — cutscenes/cars won't strip your mask, hat or fursuit head!".into()
                    }
                } else {
                    "Keep Masks & Headgear in Cutscenes OFF (Chase/Apex/Gorilla fursuits remain auto-protected)".into()
                },
                true,
            ));
        }
        ToggleIronManMode => {
            let on = !eng::is_loop_ex(hook::LOOP_EX_IRON_MAN);
            eng::set_loop_ex(hook::LOOP_EX_IRON_MAN, on);
            if !on {
                hook::set_iron_man_flight(false);
                eng::enqueue(MainThreadCmd::SetIronManFlight(false));
            }
            return Some((
                if on {
                    "Iron Man Mode ON — press F11 / LB+RB to fly, MMB / R3 for Repulsor Blast!".into()
                } else {
                    "Iron Man Mode OFF".into()
                },
                true,
            ));
        }
        ApplyIronManSuit(variant) => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            let packs = eng::custom_char_packs();
            let Some(pack_idx) = packs.iter().position(|p| p.id == "iron_man") else {
                return Some(("Iron Man built-in suit pack not found".into(), false));
            };
            let outfit_idx = if hook::active_player_metaped_type() == 1 {
                2
            } else {
                usize::from(variant.min(1))
            };
            eng::set_loop_ex(hook::LOOP_EX_IRON_MAN, true);
            eng::set_loop_ex(hook::LOOP_EX_KEEP_CUTSCENE_MASKS, true);
            eng::enqueue(MainThreadCmd::ConfirmWardrobePreview);
            match eng::apply_custom_char_outfit(pack_idx, outfit_idx, false) {
                Ok((label, outfit)) => {
                    tr.body_fat = outfit.body_fat;
                    tr.body_muscle = outfit.body_muscle;
                    tr.body_height_cm = outfit.body_height_cm;
                    tr.body_scale = eng::custom_chars::effective_override_scale(
                        outfit.body_height_cm,
                        outfit.player_scale,
                    )
                    .unwrap_or((f32::from(outfit.body_height_cm) / 180.0).clamp(0.65, 1.35));
                    tr.body_morph_values.clear();
                    for (h, v) in outfit.granular_morphs {
                        tr.body_morph_values.insert(h, v);
                    }
                    return Some((format!("Suiting up: {label} (Iron Man Mode ON)!"), true));
                }
                Err(e) => return Some((e, false)),
            }
        }
        ToggleIronManFlight => {
            let next = !hook::iron_man_flight_active();
            if next {
                eng::set_loop_ex(hook::LOOP_EX_IRON_MAN, true);
            }
            hook::set_iron_man_flight(next);
            eng::enqueue(MainThreadCmd::SetIronManFlight(next));
            return Some((
                if next {
                    "Iron Man Flight ON — WASD/Stick move, Space/X up, Ctrl/B down, Shift/RT boost, MMB/R3 blast".into()
                } else {
                    "Iron Man Flight OFF".into()
                },
                true,
            ));
        }
        IronManRepulsorBlast => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(MainThreadCmd::IronManRepulsorBlast);
            return Some(("Repulsor Blast!".into(), true));
        }
        ResetProtagSwapDefaults => {
            eng::set_loop_ex(hook::LOOP_EX_IRON_MAN, false);
            hook::set_iron_man_flight(false);
            eng::enqueue(MainThreadCmd::SetIronManFlight(false));
            eng::protag_swap::force_repair_protagonist_bodies();
            eng::enqueue(MainThreadCmd::RestoreOriginalCharacterClean {
                restore_default_outfit: true,
            });
            crate::neural_engine::trigger_scene_reset();
            reset_trainer_ui_body_fields(tr);
            return Some((
                "Reset Lucia & Jason, custom outfits & all body morphs to default!".into(),
                true,
            ));
        }
        RepairProtagonistFaceAndBody => {
            eng::protag_swap::force_repair_protagonist_bodies();
            eng::enqueue(MainThreadCmd::RestoreOriginalCharacterClean {
                restore_default_outfit: true,
            });
            reset_trainer_ui_body_fields(tr);
            return Some((
                "Repaired Lucia & Jason native face, head & body — save your game once to permanently fix your save!".into(),
                true,
            ));
        }
        OpenProtagRoster(lead) => {
            tr.protag_roster_lead = lead.min(1);
            tr.protag_roster_page = 0;
        }
        CycleProtagRosterLead => {
            tr.protag_roster_lead = (tr.protag_roster_lead + 1) % 2;
            tr.protag_roster_page = 0;
        }
        CycleProtagRosterGroup => {
            tr.protag_roster_group = step_idx(tr.protag_roster_group, PROTAG_ROSTER_GROUPS.len(), delta);
            tr.protag_roster_page = 0;
        }
        CycleProtagRosterPage => {
            let lead = tr.protag_roster_lead.min(1);
            let grp = tr.protag_roster_group.min(PROTAG_ROSTER_GROUPS.len() - 1);
            let pages = filtered_protag_roster_indices(lead, grp)
                .len()
                .div_ceil(PROTAG_ROSTER_PAGE_SIZE)
                .max(1);
            tr.protag_roster_page = step_idx(tr.protag_roster_page, pages, delta);
        }
        SelectProtagRosterChar(lead, idx) => {
            let l = lead.min(1);
            let who = eng::protag_swap::set_character(l, idx);
            let lead_name = if l == 0 { "Lucia" } else { "Jason" };
            let warn = if eng::protag_swap::other_kind(l, idx) {
                " [Experimental cross-rig]"
            } else {
                ""
            };
            return Some((format!("{lead_name} -> {who}{warn} (applying in 0.5s)"), true));
        }

        // --- Play As Animals & Pet Companions ---
        RestoreHumanSkin => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(MainThreadCmd::ClearPermanentSkinAndRestore);
            return Some(("Restoring original human protagonist (Jason / Lucia)...".into(), true));
        }
        CycleAnimalActionMode => {
            tr.animal_mode_idx = step_idx(tr.animal_mode_idx, ANIMAL_ACTION_MODES.len(), delta);
            return Some((
                format!("Animal Mode -> {}", ANIMAL_ACTION_MODES[tr.animal_mode_idx]),
                true,
            ));
        }
        CycleAnimalFilter => {
            tr.animal_filter_idx = step_idx(tr.animal_filter_idx, ANIMAL_FILTERS.len(), delta);
        }
        ToggleAnimalControlAssist => {
            let next = !hook::animal_control_assist_enabled();
            hook::set_animal_control_assist(next);
            return Some((
                format!("Smooth Animal Controls {}", if next { "ON" } else { "OFF" }),
                true,
            ));
        }
        ToggleAnimalJump => {
            let next = !hook::animal_jump_enabled();
            hook::set_animal_jump(next);
            return Some((
                format!("Animal Jump [Space / X] {}", if next { "ON" } else { "OFF" }),
                true,
            ));
        }
        ToggleAnimalBiteHotkey => {
            let next = !hook::npc_animal_attack_hotkey();
            hook::set_npc_animal_attack_hotkey(next);
            return Some((
                format!(
                    "Animal Bite & Roar [F / LMB] {}",
                    if next { "ON" } else { "OFF" }
                ),
                true,
            ));
        }
        ToggleRideNearestAnimal => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            let was_riding = eng::is_loop_ex(hook::LOOP_EX_ANIMAL_RIDE);
            eng::enqueue(MainThreadCmd::ToggleRideNearestPed);
            return Some((
                if was_riding {
                    "Dismounted animal".into()
                } else {
                    "Mounting nearest animal/ped within 18m (WASD + Shift)...".into()
                },
                true,
            ));
        }
        RandomizeAnimalVariation => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(MainThreadCmd::RandomizePedVariation);
            return Some(("Randomized fur / coat variation".into(), true));
        }
        SelectAnimal(hash64, aquatic) => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            let name = eng::names::lookup_ped(hash64)
                .map(|e| e.name)
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| format!("0x{hash64:016X}"));
            if tr.animal_mode_idx == 1 {
                eng::enqueue(MainThreadCmd::SummonPetCompanion { ped_hash64: hash64 });
                eng::set_loop(hook::LOOP_BODYGUARD_FOLLOW, true);
                return Some((format!("Summoned invincible pet: {name}"), true));
            }
            eng::enqueue(MainThreadCmd::BecomeAnimalSkin { hash64, aquatic });
            return Some((
                if aquatic {
                    format!("Morphing into {name} (Aquatic) — WASD + Space/Ctrl to swim!")
                } else {
                    format!("Morphing into {name} — Shift/A=Sprint, Space/X=Jump, F/LMB=Bite!")
                },
                true,
            ));
        }

        // --- Engine & Status ---
        ReloadTrainerFiles => {
            eng::mod_compat::invalidate_mod_compat_cache();
            let msg = eng::reload();
            return Some((msg, true));
        }
        FixWorldPrompts => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(MainThreadCmd::FixWorldPrompts);
            return Some(("Recovered world interaction prompts".into(), true));
        }

        // --- Goofy & Shady Mods (v1.6.0) ---
        RollChaosEffectNow => return Some(trainer_quick_chaos_roll()),
        SoberUpAllGoofy => {
            tr.chaos_profile_idx = 0;
            tr.freak_body_idx = 0;
            tr.walk_style_idx = 0;
            tr.body_shape_idx = 2;
            tr.body_fat = 0.0;
            tr.body_muscle = 0.0;
            tr.body_muscle_def = 0.0;
            tr.body_height_cm = 180;
            tr.body_scale = 1.0;
            tr.body_morph_values.clear();
            tr.rainbo_peds_on = false;
            tr.rainbo_outfits_on = false;
            tr.rainbo_sky_on = false;
            tr.rainbo_colors_on = false;
            tr.nightvision_on = false;
            tr.thermal_on = false;
            tr.wave_survival_on = false;
            tr.veh_ice_drift = false;
            return Some(trainer_quick_sober_up());
        }
        ToggleAutoSoberGuard => {
            let next = !eng::is_auto_sober_guard_enabled();
            eng::enqueue(MainThreadCmd::SetAutoSoberGuard(next));
            return Some((
                if next {
                    "Auto-Sober on Wasted/Cutscene ON".into()
                } else {
                    "Auto-Sober on Wasted/Cutscene OFF".into()
                },
                true,
            ));
        }
        CycleChaosProfile => {
            tr.chaos_profile_idx = step_idx(tr.chaos_profile_idx, CHAOS_PROFILES.len(), delta);
            let (lbl, secs, slots) = CHAOS_PROFILES[tr.chaos_profile_idx];
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            let enabled = secs > 0;
            eng::enqueue(MainThreadCmd::SetChaosRoulette {
                enabled,
                interval_secs: secs.max(15),
                max_slots: slots,
            });
            return Some((format!("Chaos Roulette: {lbl}"), true));
        }
        ToggleChaosNewsChyron => {
            tr.chaos_news_chyron = !tr.chaos_news_chyron;
            eng::enqueue(MainThreadCmd::SetChaosNewsChyron(tr.chaos_news_chyron));
            return Some((
                if tr.chaos_news_chyron {
                    "M0 Chaos News Banner ON".into()
                } else {
                    "M0 Chaos News Banner OFF".into()
                },
                true,
            ));
        }
        TriggerChaosMetaCombo => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            let cmd = MainThreadCmd::TriggerChaosEffect(eng::ChaosEffectId::MetaComboTime);
            eng::record_last_goofy_action("Combo Time (3x Chaos)", cmd);
            eng::enqueue(cmd);
            return Some(("COMBO TIME! Rolling 3 chaos effects over 6 seconds!".into(), true));
        }
        TriggerChaosMetaRefill => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(MainThreadCmd::TriggerChaosEffect(
                eng::ChaosEffectId::MetaRefillTimers,
            ));
            return Some(("Refilled all active Chaos timers!".into(), true));
        }
        TriggerChaosMetaClear => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(MainThreadCmd::TriggerChaosEffect(
                eng::ChaosEffectId::MetaClearActive,
            ));
            return Some(("Cleared all active timed Chaos effects".into(), true));
        }

        // --- Florida Man & Body Freak-Show ---
        CycleFlManMode => {
            tr.fl_man_mode_idx = step_idx(tr.fl_man_mode_idx, FL_MAN_MODES.len(), delta);
            return Some((format!("Character Mode: {}", FL_MAN_MODES[tr.fl_man_mode_idx]), true));
        }
        TriggerFlManPed(hash64, aquatic) => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            if hash64 == 0 {
                return Some(("Asset unavailable in names.json".into(), false));
            }
            let name = eng::names::lookup_ped(hash64)
                .map(|e| e.name)
                .unwrap_or_else(|| format!("0x{hash64:016X}"));
            let cmd = if tr.fl_man_mode_idx == 1 {
                if aquatic || eng::names::lookup_ped(hash64).is_some_and(|e| e.category == PedCatalogCategory::Animal) {
                    MainThreadCmd::BecomeAnimalSkin { hash64, aquatic }
                } else {
                    MainThreadCmd::SpawnPedEx {
                        hash64,
                        role: 5,
                        weapon_hash32: 0,
                        invincible: false,
                        add_to_spooner: false,
                    }
                }
            } else {
                MainThreadCmd::SpawnPedEx {
                    hash64,
                    role: 9,
                    weapon_hash32: 0,
                    invincible: false,
                    add_to_spooner: false,
                }
            };
            eng::record_last_goofy_action(format!("Florida Man: {name}"), cmd);
            eng::enqueue(cmd);
            return Some((
                if tr.fl_man_mode_idx == 1 {
                    format!("Morphing into {name}!")
                } else {
                    format!("Spawned {name} ahead!")
                },
                true,
            ));
        }
        StealNearestNpcSkin => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::record_last_goofy_action("Steal Nearest NPC Skin", MainThreadCmd::BecomeNearestNpc);
            eng::enqueue(MainThreadCmd::BecomeNearestNpc);
            return Some(("Stealing nearest NPC's identity...".into(), true));
        }
        StealNearestNpcOutfit => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            let cmd = MainThreadCmd::TakeNearestNpcOutfit { strip_first: false };
            eng::record_last_goofy_action("Steal Nearest NPC Outfit", cmd);
            eng::enqueue(cmd);
            return Some(("Stole nearest NPC's outfit!".into(), true));
        }
        RandomizeMySkinOutfit => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::record_last_goofy_action(
                "Randomize Skin & Outfit",
                MainThreadCmd::RainboRandomizePlayerAndOutfit,
            );
            eng::enqueue(MainThreadCmd::RainboRandomizePlayerAndOutfit);
            return Some(("Randomized character skin & cursed drip!".into(), true));
        }
        RestrainNearestNpc => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::record_last_goofy_action("Handcuff Nearest NPC", MainThreadCmd::RestrainNearestPed);
            eng::enqueue(MainThreadCmd::RestrainNearestPed);
            return Some(("Handcuffed nearest NPC!".into(), true));
        }
        UnrestrainNearestNpc => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(MainThreadCmd::UnrestrainNearestPed);
            return Some(("Uncuffed nearest NPC".into(), true));
        }
        ToggleCarryNearestNpc => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(MainThreadCmd::ToggleCarryNearestPed);
            return Some(("Toggled carrying nearest NPC".into(), true));
        }
        StreakerStripSelf => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(MainThreadCmd::ApplyPlayerUnderwearPreset);
            return Some(("Streaker Mode activated! (Underwear preset)".into(), true));
        }
        StripNearbyNpcs => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::record_last_goofy_action("Strip Nearby NPCs", MainThreadCmd::StripNearbyNpcsClothes);
            eng::enqueue(MainThreadCmd::StripNearbyNpcsClothes);
            return Some(("Stripped nearby street NPCs!".into(), true));
        }
        ToggleNudistCity => {
            let on = !eng::is_loop_ex(hook::LOOP_EX_STRIP_WORLD_NPCS);
            if on {
                eng::set_loop_ex(hook::LOOP_EX_BURKA_MODE, false);
            }
            eng::set_loop_ex(hook::LOOP_EX_STRIP_WORLD_NPCS, on);
            return Some((
                if on {
                    "Nudist City ON (ambient NPCs stripped)".into()
                } else {
                    "Nudist City OFF".into()
                },
                true,
            ));
        }
        ToggleBurkaMode => {
            let on = !eng::is_loop_ex(hook::LOOP_EX_BURKA_MODE);
            if on {
                eng::set_loop_ex(hook::LOOP_EX_STRIP_WORLD_NPCS, false);
                hook::reset_burka_mode_cache();
            }
            eng::set_loop_ex(hook::LOOP_EX_BURKA_MODE, on);
            if on && eng::status().attached {
                eng::enqueue(MainThreadCmd::ApplyBurkaModeNow);
            }
            let style_name = m0_trainer_engine::wardrobe::BURKA_STYLE_NAMES
                [hook::burka_mode_style() as usize % m0_trainer_engine::wardrobe::BURKA_STYLE_NAMES.len()];
            let scope_name = m0_trainer_engine::wardrobe::BURKA_SCOPE_NAMES
                [hook::burka_mode_scope() as usize % m0_trainer_engine::wardrobe::BURKA_SCOPE_NAMES.len()];
            return Some((
                if on {
                    format!("Chase & Lioness Mod ON — {style_name} ({scope_name})")
                } else {
                    "Chase & Lioness Mod OFF".into()
                },
                true,
            ));
        }
        CycleBurkaStyle => {
            let cnt = m0_trainer_engine::wardrobe::BURKA_STYLE_COUNT as usize;
            let cur = hook::burka_mode_style() as usize % cnt;
            let next = step_idx(cur, cnt, delta) as u8;
            hook::set_burka_mode_style(next);
            if eng::is_loop_ex(hook::LOOP_EX_BURKA_MODE) && eng::status().attached {
                eng::enqueue(MainThreadCmd::ApplyBurkaModeNow);
            }
            let name = m0_trainer_engine::wardrobe::BURKA_STYLE_NAMES[next as usize];
            return Some((format!("Fursuit Style: {name}"), true));
        }
        CycleBurkaScope => {
            let cnt = m0_trainer_engine::wardrobe::BURKA_SCOPE_COUNT as usize;
            let cur = hook::burka_mode_scope() as usize % cnt;
            let next = step_idx(cur, cnt, delta) as u8;
            hook::set_burka_mode_scope(next);
            if eng::is_loop_ex(hook::LOOP_EX_BURKA_MODE) && eng::status().attached {
                eng::enqueue(MainThreadCmd::ApplyBurkaModeNow);
            }
            let name = m0_trainer_engine::wardrobe::BURKA_SCOPE_NAMES[next as usize];
            return Some((format!("Fursuit Target Scope: {name}"), true));
        }
        ApplyBurkaNearbyNow => {
            hook::reset_burka_mode_cache();
            if eng::status().attached {
                eng::enqueue(MainThreadCmd::ApplyBurkaModeNow);
            }
            return Some(("Swapping eligible peds nearby into Chase & Lioness!".into(), true));
        }
        ApplyBurkaPlayerNow => {
            if eng::status().attached {
                eng::enqueue(MainThreadCmd::ApplyBurkaToPlayerNow);
            }
            let name = m0_trainer_engine::wardrobe::BURKA_STYLE_NAMES
                [hook::burka_mode_style() as usize % m0_trainer_engine::wardrobe::BURKA_STYLE_NAMES.len()];
            return Some((format!("Player Fursuit Swap: {name}"), true));
        }
        RestoreDefaultOutfit => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(MainThreadCmd::RestoreDefaultOutfit);
            return Some(("Restored default outfit".into(), true));
        }
        CycleFreakBodyPreset => {
            tr.freak_body_idx = step_idx(tr.freak_body_idx, FREAK_BODY_PRESETS.len(), delta);
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            let cmd = MainThreadCmd::ApplyFreakBodyPreset(tr.freak_body_idx as u8);
            eng::record_last_goofy_action(
                format!("Body: {}", FREAK_BODY_PRESETS[tr.freak_body_idx]),
                cmd,
            );
            eng::enqueue(cmd);
            return Some((
                format!("Body Preset: {}", FREAK_BODY_PRESETS[tr.freak_body_idx]),
                true,
            ));
        }
        CycleWalkStyle => {
            tr.walk_style_idx = step_idx(tr.walk_style_idx, WALK_STYLES.len(), delta);
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(MainThreadCmd::SetMovementClipSetStyle(tr.walk_style_idx as u8));
            return Some((format!("Walk Style: {}", WALK_STYLES[tr.walk_style_idx]), true));
        }
        CycleVocalize => {
            if delta != 0 {
                tr.vocal_idx = step_idx(tr.vocal_idx, VOCAL_STYLES.len(), delta);
                return None;
            }
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            let (lbl, style_idx, pain_type) = VOCAL_STYLES[tr.vocal_idx];
            let cmd = MainThreadCmd::PedVocalize {
                style_idx,
                pain_type,
            };
            eng::record_last_goofy_action(format!("Vocalize: {lbl}"), cmd);
            eng::enqueue(cmd);
            return Some((format!("Vocalized: {lbl}"), true));
        }
        ToggleStreetVocalChaos => {
            let on = !eng::is_loop_ex(hook::LOOP_EX_STREET_VOCAL_CHAOS);
            eng::set_loop_ex(hook::LOOP_EX_STREET_VOCAL_CHAOS, on);
            return Some((
                if on {
                    "Street Trash-Talk Chaos ON".into()
                } else {
                    "Street Trash-Talk Chaos OFF".into()
                },
                true,
            ));
        }

        // --- Cursed Rides & Car Mayhem ---
        SpawnCursedPreset(preset_id) => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            let m = eng::goofy_manifest();
            let (label, cfg_opt) = match preset_id {
                0 => (
                    "Turbo Rocket Wheelchair",
                    m.veh_wheelchair.hash_if_available().map(|h| eng::CursedRideConfig {
                        hash64: h,
                        power_mult: 6.0,
                        plate: eng::CursedRideConfig::plate_from_str("YEET 69"),
                        rainbow_paint: true,
                        rainbow_neon: true,
                        horn_boost: true,
                        car_jump: true,
                        ramp_plow: false,
                        drive_water: false,
                        drift_ice: false,
                    }),
                ),
                1 => (
                    "Taco Truck Ramp Plow",
                    m.veh_taco_van.hash_if_available().map(|h| eng::CursedRideConfig {
                        hash64: h,
                        power_mult: 4.0,
                        plate: eng::CursedRideConfig::plate_from_str("TACO420"),
                        rainbow_paint: false,
                        rainbow_neon: true,
                        horn_boost: true,
                        car_jump: false,
                        ramp_plow: true,
                        drive_water: false,
                        drift_ice: false,
                    }),
                ),
                2 => (
                    "Florida Swamp Airboat",
                    m.veh_airboat.hash_if_available().map(|h| eng::CursedRideConfig {
                        hash64: h,
                        power_mult: 5.0,
                        plate: eng::CursedRideConfig::plate_from_str("FL MAN"),
                        rainbow_paint: false,
                        rainbow_neon: true,
                        horn_boost: true,
                        car_jump: true,
                        ramp_plow: false,
                        drive_water: true,
                        drift_ice: false,
                    }),
                ),
                3 => (
                    "Inflatable Tow Ring of Doom",
                    m.veh_tow_ring.hash_if_available().map(|h| eng::CursedRideConfig {
                        hash64: h,
                        power_mult: 6.0,
                        plate: eng::CursedRideConfig::plate_from_str("SUS 420"),
                        rainbow_paint: true,
                        rainbow_neon: true,
                        horn_boost: true,
                        car_jump: true,
                        ramp_plow: false,
                        drive_water: true,
                        drift_ice: false,
                    }),
                ),
                4 => (
                    "Grandpa's Turbo Golf Cart",
                    m.veh_caddy.hash_if_available().map(|h| eng::CursedRideConfig {
                        hash64: h,
                        power_mult: 8.0,
                        plate: eng::CursedRideConfig::plate_from_str("PAR 420"),
                        rainbow_paint: false,
                        rainbow_neon: true,
                        horn_boost: true,
                        car_jump: true,
                        ramp_plow: false,
                        drive_water: false,
                        drift_ice: true,
                    }),
                ),
                5 => (
                    "Bulldozer Chaos Rig",
                    m.veh_bulldozer.hash_if_available().map(|h| eng::CursedRideConfig {
                        hash64: h,
                        power_mult: 5.0,
                        plate: eng::CursedRideConfig::plate_from_str("M0 GOD"),
                        rainbow_paint: false,
                        rainbow_neon: false,
                        horn_boost: true,
                        car_jump: false,
                        ramp_plow: true,
                        drive_water: false,
                        drift_ice: false,
                    }),
                ),
                _ => (
                    "Airtug Micro-Monster",
                    m.veh_airtug.hash_if_available().map(|h| eng::CursedRideConfig {
                        hash64: h,
                        power_mult: 8.0,
                        plate: eng::CursedRideConfig::plate_from_str("SUS 420"),
                        rainbow_paint: true,
                        rainbow_neon: true,
                        horn_boost: true,
                        car_jump: true,
                        ramp_plow: false,
                        drive_water: false,
                        drift_ice: false,
                    }),
                ),
            };
            let Some(cfg) = cfg_opt else {
                return Some((format!("{label} unavailable in names.json"), false));
            };
            let cmd = MainThreadCmd::SpawnCursedRide(cfg);
            eng::record_last_goofy_action(format!("Spawn {label}"), cmd);
            eng::enqueue(cmd);
            return Some((format!("Spawning {label} (plate: {})...", cfg.plate_str()), true));
        }
        ToggleVehWeapons => {
            let on = !eng::is_loop(hook::LOOP_VEH_WEAPONS);
            eng::set_loop(hook::LOOP_VEH_WEAPONS, on);
            return Some((if on { "Vehicle Weapons ON".into() } else { "Vehicle Weapons OFF".into() }, true));
        }
        ToggleVehTowMagnet => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            let was_on = eng::is_loop_ex(hook::LOOP_EX_VEH_TOW_MAGNET);
            eng::enqueue(MainThreadCmd::ToggleVehicleTowMagnet);
            return Some((
                if was_on {
                    "Tow Magnet: detaching...".into()
                } else {
                    "Tow Magnet: locking nearest car behind you".into()
                },
                true,
            ));
        }
        ToggleVehSlamStance => {
            let on = !eng::is_loop_ex(hook::LOOP_EX_VEH_SLAM_STANCE);
            if on {
                hook::set_veh_slam_z(-0.35);
                eng::set_loop_ex(hook::LOOP_EX_VEH_SLAM_STANCE, true);
            } else {
                hook::set_veh_slam_z(0.0);
                eng::set_loop_ex(hook::LOOP_EX_VEH_SLAM_STANCE, false);
                eng::enqueue(MainThreadCmd::SetVehicleGravityFloat(9.8));
            }
            return Some((if on { "Slam Stance Lowrider ON".into() } else { "Slam Stance OFF".into() }, true));
        }
        ToggleGhostRider => {
            let on = !eng::is_loop_ex(hook::LOOP_EX_GHOST_RIDER);
            eng::set_loop_ex(hook::LOOP_EX_GHOST_RIDER, on);
            eng::set_loop_ex(hook::LOOP_EX_PTFX_WHEEL_FIRE, on);
            return Some((if on { "Ghost Rider Flaming Wheels ON".into() } else { "Ghost Rider OFF".into() }, true));
        }
        ToggleVehInvisible => {
            let on = !eng::is_loop(hook::LOOP_VEH_INVISIBLE);
            eng::set_loop(hook::LOOP_VEH_INVISIBLE, on);
            eng::enqueue(MainThreadCmd::SetVehicleInvisible(on));
            return Some((if on { "Invisible Boatmobile ON".into() } else { "Vehicle Visible".into() }, true));
        }
        ToggleVehIceDrift => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            tr.veh_ice_drift = !tr.veh_ice_drift;
            eng::enqueue(MainThreadCmd::SetVehicleDriftMode(tr.veh_ice_drift));
            eng::enqueue(MainThreadCmd::SetVehicleGripMult(if tr.veh_ice_drift { 0.25 } else { 1.0 }));
            return Some((
                if tr.veh_ice_drift {
                    "Zero-Friction Ice Drift ON (0.25x grip)".into()
                } else {
                    "Ice Drift OFF (1.0x grip restored)".into()
                },
                true,
            ));
        }
        CycleMemePlate => {
            tr.meme_plate_idx = step_idx(tr.meme_plate_idx, MEME_PLATES.len(), delta);
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            let txt = MEME_PLATES[tr.meme_plate_idx];
            eng::enqueue(MainThreadCmd::SetVehiclePlateText(
                eng::CursedRideConfig::plate_from_str(txt),
            ));
            return Some((format!("License Plate set -> {txt}"), true));
        }
        CycleSpoonerQuickAttach => {
            if delta != 0 {
                tr.spooner_attach_idx = step_idx(tr.spooner_attach_idx, SPOONER_ATTACH_PRESETS.len(), delta);
                return None;
            }
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            let lbl = SPOONER_ATTACH_PRESETS[tr.spooner_attach_idx];
            eng::enqueue(MainThreadCmd::SpoonerQuickAttachPreset(tr.spooner_attach_idx as u8));
            return Some((format!("Spooner Quick-Attach: {lbl}"), true));
        }
        SpawnRandomPropCrosshair => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::record_last_goofy_action(
                "Spawn Random Prop",
                MainThreadCmd::SpawnRandomPropAtCrosshair,
            );
            eng::enqueue(MainThreadCmd::SpawnRandomPropAtCrosshair);
            return Some(("Dropped random physics prop at crosshair!".into(), true));
        }
        SpoonerDetachAllNow => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(MainThreadCmd::SpoonerDetachAll);
            return Some(("Detached all Spooner objects".into(), true));
        }

        // --- Shady Black Market & Trips ---
        ToggleTripAcid => {
            let on = !eng::is_loop_ex(hook::LOOP_EX_TRIP_ACID);
            eng::set_loop_ex(hook::LOOP_EX_TRIP_ACID, on);
            return Some((if on { "Acid / Shrooms Trip ON (Arbitrated)".into() } else { "Acid Trip OFF — baseline restored".into() }, true));
        }
        ToggleTripLean => {
            let on = !eng::is_loop_ex(hook::LOOP_EX_TRIP_LEAN);
            eng::set_loop_ex(hook::LOOP_EX_TRIP_LEAN, on);
            return Some((if on { "Purple Drank (Lean) ON (0.55x slow-mo)".into() } else { "Purple Drank OFF — baseline restored".into() }, true));
        }
        ToggleTripBathSalts => {
            let on = !eng::is_loop_ex(hook::LOOP_EX_TRIP_BATH_SALTS);
            eng::set_loop_ex(hook::LOOP_EX_TRIP_BATH_SALTS, on);
            return Some((if on { "Bath Salts / Anabolics Overdrive ON!".into() } else { "Bath Salts OFF — baseline restored".into() }, true));
        }
        ToggleDrunkMode => {
            let on = !eng::is_loop(hook::LOOP_DRUNK_MODE);
            eng::set_loop(hook::LOOP_DRUNK_MODE, on);
            return Some((if on { "Drunk Mode ON".into() } else { "Drunk Mode OFF".into() }, true));
        }
        ToggleSuperHotTime => {
            let on = !eng::is_loop_ex(hook::LOOP_EX_SUPER_HOT);
            eng::set_loop_ex(hook::LOOP_EX_SUPER_HOT, on);
            return Some((if on { "SUPER-HOT TIME ON (Move = Time Moves!)".into() } else { "Super-Hot Time OFF — prior layer restored".into() }, true));
        }
        ToggleNightvisionFx => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            tr.nightvision_on = !tr.nightvision_on;
            eng::enqueue(MainThreadCmd::SetNativeVisionFx {
                kind: 0,
                enable: tr.nightvision_on,
            });
            return Some((if tr.nightvision_on { "Night Vision ON".into() } else { "Night Vision OFF".into() }, true));
        }
        ToggleThermalFx => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            tr.thermal_on = !tr.thermal_on;
            eng::enqueue(MainThreadCmd::SetNativeVisionFx {
                kind: 1,
                enable: tr.thermal_on,
            });
            return Some((if tr.thermal_on { "Thermal Vision ON".into() } else { "Thermal Vision OFF".into() }, true));
        }
        GiveStreetStashPack => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            let items = eng::goofy_manifest().street_stash_items();
            for (h, q) in &items {
                eng::enqueue(MainThreadCmd::GiveInventoryItem {
                    item_hash32: *h,
                    quantity: *q,
                });
            }
            return Some((format!("Added {} shady street stash items!", items.len()), true));
        }
        GiveHeistKitPack => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            let items = eng::goofy_manifest().heist_kit_items();
            for (h, q) in &items {
                eng::enqueue(MainThreadCmd::GiveInventoryItem {
                    item_hash32: *h,
                    quantity: *q,
                });
            }
            return Some((format!("Added {} heist & burglar kit items!", items.len()), true));
        }
        GiveBoozeMunchiesPack => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            let items = eng::goofy_manifest().booze_munchies_items();
            for (h, q) in &items {
                eng::enqueue(MainThreadCmd::GiveInventoryItem {
                    item_hash32: *h,
                    quantity: *q,
                });
            }
            return Some((format!("Added {} Leonida booze & munchies items!", items.len()), true));
        }
        CycleLootBag => {
            tr.loot_bag_idx = step_idx(tr.loot_bag_idx, LOOT_BAG_TYPES.len(), delta);
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            if tr.loot_bag_idx == 0 {
                eng::enqueue(MainThreadCmd::RemoveFunctionalBag);
            } else {
                eng::enqueue(MainThreadCmd::EquipFunctionalBag((tr.loot_bag_idx - 1) as u8));
            }
            return Some((format!("Loot Bag: {}", LOOT_BAG_TYPES[tr.loot_bag_idx]), true));
        }

        // --- Dance Flashmobs & Joke Arsenal ---
        TriggerFlashmob(dict_hash, clip_hash) => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            let cmd = MainThreadCmd::StreetFlashmobAnim {
                dict_hash,
                clip_hash,
                radius: 45.0,
                max_npcs: 28,
                include_player: true,
            };
            eng::record_last_goofy_action("Street Dance Flashmob", cmd);
            eng::enqueue(cmd);
            return Some(("FLASHMOB! Animating player + up to 28 nearby NPCs!".into(), true));
        }
        MassSurrenderFlashmob => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            let cmd = MainThreadCmd::MakeNearbyPedsSurrender { radius: 60.0 };
            eng::record_last_goofy_action("Mass Surrender", cmd);
            eng::enqueue(cmd);
            return Some(("Everyone within 60m surrendered!".into(), true));
        }
        StopAllFlashmobAnims => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(MainThreadCmd::StopScriptedAnim {
                nearest_npc: false,
                immediate: true,
            });
            return Some(("Stopped active flashmob animation".into(), true));
        }
        EquipJokeWeaponPack => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            let weps = eng::goofy_manifest().joke_pack_weapons();
            for (idx, h) in weps.iter().enumerate() {
                eng::enqueue(MainThreadCmd::GiveWeapon {
                    hash32: *h,
                    award_hash32: 0,
                    ammo_award_hash32: 0,
                    equip: idx == 0,
                });
            }
            eng::enqueue(MainThreadCmd::InstantRefillWeaponAmmo);
            return Some((format!("Equipped {} Florida Man Joke weapons!", weps.len()), true));
        }
        GiveManureSpray => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            let Some(h) = eng::goofy_manifest().wep_manure_spray.hash_if_available() else {
                return Some(("Manure Spray unavailable in names.json".into(), false));
            };
            let cmd = MainThreadCmd::GiveWeapon {
                hash32: h,
                award_hash32: 0,
                ammo_award_hash32: 0,
                equip: true,
            };
            eng::record_last_goofy_action("Give Manure Spray", cmd);
            eng::enqueue(cmd);
            eng::enqueue(MainThreadCmd::InstantRefillWeaponAmmo);
            return Some(("Equipped Manure Spray (Poop Sprayer)!".into(), true));
        }
        ArmNearbyNpcsJoke => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            let h = eng::goofy_manifest()
                .wep_manure_spray
                .hash_if_available()
                .or_else(|| eng::goofy_manifest().wep_golf_club.hash_if_available())
                .unwrap_or(0);
            if h == 0 {
                return Some(("Joke weapons unavailable in names.json".into(), false));
            }
            let cmd = MainThreadCmd::AssignWeaponNearbyNpcs {
                weapon_hash32: h,
                max_radius: 45.0,
                max_count: 16,
            };
            eng::record_last_goofy_action("Arm Nearby NPCs (Joke)", cmd);
            eng::enqueue(cmd);
            return Some(("Armed up to 16 nearby NPCs with Joke weapons!".into(), true));
        }
        DisarmNearbyNpcsNow => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(MainThreadCmd::DisarmNearbyNpcs {
                max_radius: 50.0,
                max_count: 24,
            });
            return Some(("Disarmed up to 24 nearby NPCs!".into(), true));
        }
        ToggleBreatheFire => {
            let on = !eng::is_loop_ex(hook::LOOP_EX_BREATHE_FIRE);
            eng::set_loop_ex(hook::LOOP_EX_BREATHE_FIRE, on);
            return Some((if on { "Breathe Fire ON".into() } else { "Breathe Fire OFF".into() }, true));
        }
        ToggleFlamingHands => {
            let on = !eng::is_loop_ex(hook::LOOP_EX_PTFX_HAND_FLAME);
            eng::set_loop_ex(hook::LOOP_EX_PTFX_HAND_FLAME, on);
            return Some((if on { "Flaming Hands ON".into() } else { "Flaming Hands OFF".into() }, true));
        }
        ToggleForcefieldBubble => {
            let on = !eng::is_loop_ex(hook::LOOP_EX_FORCEFIELD);
            eng::set_loop_ex(hook::LOOP_EX_FORCEFIELD, on);
            return Some((if on { "Forcefield Bubble ON".into() } else { "Forcefield OFF".into() }, true));
        }
        ToggleBlackHoleVortex => {
            let on = !eng::is_loop(hook::LOOP_BLACK_HOLE);
            eng::set_loop(hook::LOOP_BLACK_HOLE, on);
            return Some((if on { "Black Hole Vortex ON!".into() } else { "Black Hole OFF".into() }, true));
        }
        TriggerOrbitalStrike => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::record_last_goofy_action("Orbital Laser Strike", MainThreadCmd::OrbitalStrikeAtCrosshair);
            eng::enqueue(MainThreadCmd::OrbitalStrikeAtCrosshair);
            return Some(("ORBITAL STRIKE INBOUND AT CROSSHAIR!".into(), true));
        }
        ToggleTranqRounds => {
            let on = !eng::is_loop_ex(hook::LOOP_EX_TRANQ_ROUNDS);
            eng::set_loop_ex(hook::LOOP_EX_TRANQ_ROUNDS, on);
            return Some((if on { "Tranquilizer Ragdoll Rounds ON".into() } else { "Tranq Rounds OFF".into() }, true));
        }
        LaunchFireworkShowNow => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::record_last_goofy_action("Firework Show", MainThreadCmd::LaunchFireworkShow);
            eng::enqueue(MainThreadCmd::LaunchFireworkShow);
            return Some(("Launched 6-burst Leonida Firework Show!".into(), true));
        }

        // --- Rainbomizer & Street Disasters ---
        ToggleRainboPeds => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            tr.rainbo_peds_on = !tr.rainbo_peds_on;
            eng::enqueue(MainThreadCmd::SetRainbomizerPeds {
                enabled: tr.rainbo_peds_on,
                include_animals: true,
            });
            return Some((if tr.rainbo_peds_on { "Rainbomizer Peds (+ Animals) ON".into() } else { "Rainbomizer Peds OFF".into() }, true));
        }
        ToggleRainboOutfits => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            tr.rainbo_outfits_on = !tr.rainbo_outfits_on;
            eng::enqueue(MainThreadCmd::SetRainbomizerNpcOutfits(tr.rainbo_outfits_on));
            return Some((if tr.rainbo_outfits_on { "Rainbomizer NPC Outfits ON".into() } else { "Rainbomizer Outfits OFF".into() }, true));
        }
        ToggleRainboSky => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            tr.rainbo_sky_on = !tr.rainbo_sky_on;
            eng::enqueue(MainThreadCmd::SetRainbomizerSky(tr.rainbo_sky_on));
            return Some((if tr.rainbo_sky_on { "Rainbomizer Disco Sky ON".into() } else { "Rainbomizer Sky OFF".into() }, true));
        }
        ToggleRainboTrafficColors => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            tr.rainbo_colors_on = !tr.rainbo_colors_on;
            eng::enqueue(MainThreadCmd::SetRainbomizerTraffic {
                enabled: tr.rainbo_colors_on,
                include_all: true,
            });
            eng::enqueue(MainThreadCmd::SetRainbomizerTrafficColors(tr.rainbo_colors_on));
            return Some((if tr.rainbo_colors_on { "Rainbomizer Traffic + Colors ON".into() } else { "Rainbomizer Traffic OFF".into() }, true));
        }
        RainboSwapStreetNow => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::record_last_goofy_action("Rainbomizer Swap Street", MainThreadCmd::RainbomizerSwapStreetNow);
            eng::enqueue(MainThreadCmd::RainbomizerSwapStreetNow);
            return Some(("Scrambled nearby street vehicles & outfits!".into(), true));
        }
        SkyDropWhalesNow => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            let Some(h) = eng::goofy_manifest().ped_humpback_whale.hash_if_available() else {
                return Some(("Humpback Whale unavailable in names.json".into(), false));
            };
            let cmd = MainThreadCmd::SkyDropPed {
                hash64: h,
                count: 2,
                height_m: 18.0,
                role: 9,
            };
            eng::record_last_goofy_action("Whale Sky-Drop", cmd);
            eng::enqueue(cmd);
            return Some(("WHALE DROP! Dropping 2 Humpback Whales from the sky!".into(), true));
        }
        SkyDropWheelchairsNow => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            let Some(h) = eng::goofy_manifest().veh_wheelchair.hash_if_available() else {
                return Some(("Obey Wheelchair unavailable in names.json".into(), false));
            };
            let cmd = MainThreadCmd::SkyDropVehicles {
                hash64: h,
                count: 3,
                height_m: 14.0,
            };
            eng::record_last_goofy_action("Wheelchair Sky-Drop", cmd);
            eng::enqueue(cmd);
            return Some(("WHEELCHAIR RAIN! Dropping 3 Obey Wheelchairs!".into(), true));
        }
        GatorSwampInvasionNow => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            let m = eng::goofy_manifest();
            if let Some(h) = m.ped_two_headed_gator.hash_if_available() {
                let cmd = MainThreadCmd::SkyDropPed {
                    hash64: h,
                    count: 3,
                    height_m: 12.0,
                    role: 9,
                };
                eng::record_last_goofy_action("Gator Swamp Invasion", cmd);
                eng::enqueue(cmd);
            }
            if let Some(h) = m.ped_mutated_croc.hash_if_available() {
                eng::enqueue(MainThreadCmd::SkyDropPed {
                    hash64: h,
                    count: 2,
                    height_m: 10.0,
                    role: 9,
                });
            }
            return Some(("SWAMP INVASION! Two-Headed Gators & Mutated Crocs incoming!".into(), true));
        }
        StripClubStreetPartyNow => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            let m = eng::goofy_manifest();
            if let Some(h) = m.ped_strip_dancer.hash_if_available() {
                eng::enqueue(MainThreadCmd::SkyDropPed {
                    hash64: h,
                    count: 4,
                    height_m: 2.5,
                    role: 9,
                });
            }
            eng::enqueue(MainThreadCmd::LaunchFireworkShow);
            if let Some((d, c, _)) = m.anim_twerk.hashes_if_available() {
                let cmd = MainThreadCmd::StreetFlashmobAnim {
                    dict_hash: d,
                    clip_hash: c,
                    radius: 45.0,
                    max_npcs: 28,
                    include_player: true,
                };
                eng::record_last_goofy_action("Strip Club Street Party", cmd);
                eng::enqueue(cmd);
            }
            return Some(("DELIGHTS STREET PARTY! Dancers + Fireworks + Twerk Mob!".into(), true));
        }
        SpawnGangWarNow => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            let m = eng::goofy_manifest();
            let ped_h = m.ped_party_redneck.hash_if_available().unwrap_or(0);
            let cmd = MainThreadCmd::SpawnGangWarSquad {
                hash64: ped_h,
                weapon_hash32: 0,
                defenders: 3,
                attackers: 3,
            };
            eng::record_last_goofy_action("Gang War Shootout", cmd);
            eng::enqueue(cmd);
            return Some(("Spawned 3v3 Leonida Gang War shootout!".into(), true));
        }
        SpawnEscortConvoyNow => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            let m = eng::goofy_manifest();
            let veh_h = m.veh_caddy.hash_if_available().unwrap_or(0);
            let ped_h = m.ped_bouncer.hash_if_available().unwrap_or(0);
            let cmd = MainThreadCmd::SpawnEscortConvoy {
                veh_hash64: veh_h,
                ped_hash64: ped_h,
                weapon_hash32: 0,
            };
            eng::record_last_goofy_action("Armed Escort Convoy", cmd);
            eng::enqueue(cmd);
            return Some(("Summoned Armed Escort Convoy!".into(), true));
        }
        ToggleWaveSurvival => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            tr.wave_survival_on = !tr.wave_survival_on;
            if tr.wave_survival_on {
                eng::enqueue(MainThreadCmd::StartWaveSurvival { weapon_hash32: 0 });
                return Some(("Wave Survival Arena STARTED!".into(), true));
            } else {
                eng::enqueue(MainThreadCmd::StopWaveSurvival);
                return Some(("Wave Survival Arena STOPPED".into(), true));
            }
        }
        ToggleAntiGravTraffic => {
            let on = !eng::is_loop(hook::LOOP_ANTI_GRAV_TRAFFIC);
            eng::set_loop(hook::LOOP_ANTI_GRAV_TRAFFIC, on);
            return Some((if on { "Anti-Grav Floating Traffic ON".into() } else { "Anti-Grav Traffic OFF".into() }, true));
        }
        ToggleMayhemTraffic => {
            let on = !eng::is_loop_ex(hook::LOOP_EX_MAYHEM_TRAFFIC);
            eng::set_loop_ex(hook::LOOP_EX_MAYHEM_TRAFFIC, on);
            return Some((if on { "Mayhem Pinball Traffic ON".into() } else { "Mayhem Traffic OFF".into() }, true));
        }
        ToggleJumpAround => {
            let on = !eng::is_loop(hook::LOOP_JUMP_AROUND);
            eng::set_loop(hook::LOOP_JUMP_AROUND, on);
            return Some((if on { "Jump Around! ON".into() } else { "Jump Around OFF".into() }, true));
        }
        ToggleSixStarLock => {
            let on = !eng::is_loop_ex(hook::LOOP_EX_SIX_STAR_LOCK);
            eng::set_loop_ex(hook::LOOP_EX_SIX_STAR_LOCK, on);
            if on {
                eng::set_loop(hook::LOOP_NEVER_WANTED, false);
            }
            return Some((if on { "6-Star Chaos Lock ON!".into() } else { "6-Star Lock OFF".into() }, true));
        }

        // --- Wardrobe & Body Modification Studio (v1.6.1 / v1.6.2 Segregated + Live Preview) ---
        ToggleWardrobeTargetNpc => {
            tr.wardrobe_nearest_npc = !tr.wardrobe_nearest_npc;
            if eng::status().attached {
                eng::enqueue(MainThreadCmd::InspectEquippedMetaPedParts {
                    nearest_npc: tr.wardrobe_nearest_npc,
                });
            }
            return Some((
                if tr.wardrobe_nearest_npc {
                    "Wardrobe & Body Target: Nearest NPC".into()
                } else {
                    "Wardrobe & Body Target: Player".into()
                },
                true,
            ));
        }
        CycleWardrobeGender => {
            tr.wardrobe_gender_idx = step_idx(tr.wardrobe_gender_idx, WARDROBE_GENDERS.len(), delta);
            tr.tops_page = 0;
            tr.tops_style_idx = 0;
            tr.bottoms_page = 0;
            tr.bottoms_style_idx = 0;
            tr.headwear_page = 0;
            tr.headwear_style_idx = 0;
            tr.footwear_page = 0;
            tr.footwear_style_idx = 0;
            tr.clothing_page = 0;
            tr.clothing_style_idx = 0;
            tr.grooming_page = 0;
            tr.grooming_style_idx = 0;
            tr.outfit_page = 0;
            tr.tattoo_page = 0;
            let raw = WARDROBE_GENDERS[tr.wardrobe_gender_idx].1;
            let allow_cross = wardrobe_gender_allows_cross(raw);
            hook::set_wardrobe_fit_settings(tr.wardrobe_smart_fit, tr.wardrobe_jacket_layer, allow_cross);
            if eng::status().attached {
                eng::enqueue(MainThreadCmd::SetWardrobeFitSettings {
                    smart_fit: tr.wardrobe_smart_fit,
                    jacket_layer_over_top: tr.wardrobe_jacket_layer,
                    allow_cross_gender: allow_cross,
                });
            }
            return Some((
                format!("Rig Segregation: {}", WARDROBE_GENDERS[tr.wardrobe_gender_idx].0),
                true,
            ));
        }
        ToggleWardrobeLivePreview => {
            tr.wardrobe_live_preview = !tr.wardrobe_live_preview;
            if !tr.wardrobe_live_preview && eng::status().attached {
                eng::enqueue(MainThreadCmd::RevertWardrobePreview);
            }
            return Some((
                if tr.wardrobe_live_preview {
                    "Auto-Equip on Hover (3D Preview) ON!".into()
                } else {
                    "Auto-Equip on Hover OFF (Enter / Click to equip)".into()
                },
                true,
            ));
        }
        ToggleWardrobeSmartFit => {
            tr.wardrobe_smart_fit = !tr.wardrobe_smart_fit;
            let (_, _, allow_cross) = hook::wardrobe_fit_settings();
            hook::set_wardrobe_fit_settings(tr.wardrobe_smart_fit, tr.wardrobe_jacket_layer, allow_cross);
            if eng::status().attached {
                eng::enqueue(MainThreadCmd::SetWardrobeFitSettings {
                    smart_fit: tr.wardrobe_smart_fit,
                    jacket_layer_over_top: tr.wardrobe_jacket_layer,
                    allow_cross_gender: allow_cross,
                });
            }
            return Some((
                if tr.wardrobe_smart_fit {
                    "Smart Auto-Fit & Anti-Clip ON!".into()
                } else {
                    "Smart Auto-Fit OFF (Manual Layering)".into()
                },
                true,
            ));
        }
        ToggleWardrobeJacketLayer => {
            tr.wardrobe_jacket_layer = !tr.wardrobe_jacket_layer;
            let (_, _, allow_cross) = hook::wardrobe_fit_settings();
            hook::set_wardrobe_fit_settings(tr.wardrobe_smart_fit, tr.wardrobe_jacket_layer, allow_cross);
            if eng::status().attached {
                eng::enqueue(MainThreadCmd::SetWardrobeFitSettings {
                    smart_fit: tr.wardrobe_smart_fit,
                    jacket_layer_over_top: tr.wardrobe_jacket_layer,
                    allow_cross_gender: allow_cross,
                });
            }
            return Some((
                if tr.wardrobe_jacket_layer {
                    "Jackets: Layer Over Inner Shirt".into()
                } else {
                    "Jackets: Replace Inner Top Cleanly".into()
                },
                true,
            ));
        }
        RebindWardrobeFitNow => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(MainThreadCmd::RebindWardrobeFit {
                nearest_npc: tr.wardrobe_nearest_npc,
            });
            return Some(("Rebound clothing fit expressions & body morphs!".into(), true));
        }
        RevertWardrobePreviewNow => {
            if eng::status().attached {
                eng::enqueue(MainThreadCmd::RevertWardrobePreview);
            }
            return Some(("Reverted unconfirmed hover preview".into(), true));
        }
        CycleQuickClearSlot => {
            tr.quick_clear_slot_idx =
                step_idx(tr.quick_clear_slot_idx, QUICK_CLEAR_SLOTS.len(), delta);
            return Some((
                format!("Quick-Clear Target: {}", QUICK_CLEAR_SLOTS[tr.quick_clear_slot_idx].0),
                true,
            ));
        }
        ClearSlotGroupNow(group) => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(MainThreadCmd::ConfirmWardrobePreview);
            eng::enqueue(MainThreadCmd::ClearWardrobeSlotGroup {
                group,
                nearest_npc: tr.wardrobe_nearest_npc,
            });
            eng::enqueue(MainThreadCmd::InspectEquippedMetaPedParts {
                nearest_npc: tr.wardrobe_nearest_npc,
            });
            let lbl = QUICK_CLEAR_SLOTS
                .iter()
                .find(|s| s.1 == group)
                .map(|s| s.0)
                .unwrap_or("Slot");
            return Some((format!("Removed {lbl} & rebound fit!"), true));
        }
        ToggleMetaPedStackMode => {
            let next = !hook::metaped_stack_mode();
            hook::set_metaped_stack_mode(next);
            if eng::status().attached {
                eng::enqueue(MainThreadCmd::SetMetaPedStackMode(next));
            }
            return Some((
                if next {
                    "Multi-Accessory Stack Mode ON".into()
                } else {
                    "Multi-Accessory Stack Mode OFF".into()
                },
                true,
            ));
        }
        RandomizeWardrobeNow => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(MainThreadCmd::ConfirmWardrobePreview);
            eng::enqueue(MainThreadCmd::RandomizePlayerWardrobe);
            return Some(("Randomized full wardrobe!".into(), true));
        }
        CycleOutfitVariationsNow => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(MainThreadCmd::ConfirmWardrobePreview);
            eng::enqueue(MainThreadCmd::CycleEquippedOutfitVariations {
                step_or_random: 1,
                nearest_npc: tr.wardrobe_nearest_npc,
            });
            return Some(("Cycled outfit color/texture variations!".into(), true));
        }
        InspectEquippedPartsNow => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(MainThreadCmd::InspectEquippedMetaPedParts {
                nearest_npc: tr.wardrobe_nearest_npc,
            });
            return Some(("Scanning live equipped MetaPed parts...".into(), true));
        }
        CycleDeptSlot(dept) => {
            let table = dept_slots_table(dept);
            let idx = match dept {
                0 => {
                    tr.tops_slot_idx = step_idx(tr.tops_slot_idx, table.len(), delta);
                    tr.tops_style_idx = 0;
                    tr.tops_page = 0;
                    tr.tops_slot_idx
                }
                1 => {
                    tr.bottoms_slot_idx = step_idx(tr.bottoms_slot_idx, table.len(), delta);
                    tr.bottoms_style_idx = 0;
                    tr.bottoms_page = 0;
                    tr.bottoms_slot_idx
                }
                2 => {
                    tr.headwear_slot_idx = step_idx(tr.headwear_slot_idx, table.len(), delta);
                    tr.headwear_style_idx = 0;
                    tr.headwear_page = 0;
                    tr.headwear_slot_idx
                }
                _ => {
                    tr.footwear_slot_idx = step_idx(tr.footwear_slot_idx, table.len(), delta);
                    tr.footwear_style_idx = 0;
                    tr.footwear_page = 0;
                    tr.footwear_slot_idx
                }
            };
            return Some((format!("Category: {}", table[idx].0), true));
        }
        CycleDeptStyle(dept) => {
            let styles = match dept {
                0..=3 => filtered_dept_items(tr, dept).0,
                4 => filtered_clothing_items_with_styles(tr).0,
                _ => filtered_grooming_items_with_styles(tr).0,
            };
            let n = styles.len() + 1;
            let idx = match dept {
                0 => {
                    tr.tops_style_idx = step_idx(tr.tops_style_idx, n, delta);
                    tr.tops_page = 0;
                    tr.tops_style_idx
                }
                1 => {
                    tr.bottoms_style_idx = step_idx(tr.bottoms_style_idx, n, delta);
                    tr.bottoms_page = 0;
                    tr.bottoms_style_idx
                }
                2 => {
                    tr.headwear_style_idx = step_idx(tr.headwear_style_idx, n, delta);
                    tr.headwear_page = 0;
                    tr.headwear_style_idx
                }
                3 => {
                    tr.footwear_style_idx = step_idx(tr.footwear_style_idx, n, delta);
                    tr.footwear_page = 0;
                    tr.footwear_style_idx
                }
                4 => {
                    tr.clothing_style_idx = step_idx(tr.clothing_style_idx, n, delta);
                    tr.clothing_page = 0;
                    tr.clothing_style_idx
                }
                _ => {
                    tr.grooming_style_idx = step_idx(tr.grooming_style_idx, n, delta);
                    tr.grooming_page = 0;
                    tr.grooming_style_idx
                }
            };
            let lbl = if idx == 0 {
                "All Styles"
            } else {
                styles.get(idx - 1).map(|s| s.as_str()).unwrap_or("All Styles")
            };
            return Some((format!("Style Filter: {lbl}"), true));
        }
        CycleDeptPage(dept) => {
            let total_pages = filtered_dept_items(tr, dept)
                .1
                .len()
                .div_ceil(WARDROBE_PAGE_SIZE)
                .max(1);
            match dept {
                0 => tr.tops_page = step_idx(tr.tops_page, total_pages, delta),
                1 => tr.bottoms_page = step_idx(tr.bottoms_page, total_pages, delta),
                2 => tr.headwear_page = step_idx(tr.headwear_page, total_pages, delta),
                _ => tr.footwear_page = step_idx(tr.footwear_page, total_pages, delta),
            }
            return None;
        }
        CycleClothingSlot => {
            tr.clothing_slot_idx = step_idx(tr.clothing_slot_idx, CLOTHING_SLOTS.len(), delta);
            tr.clothing_style_idx = 0;
            tr.clothing_page = 0;
            return Some((
                format!("Clothing Slot: {}", CLOTHING_SLOTS[tr.clothing_slot_idx].0),
                true,
            ));
        }
        CycleClothingPage => {
            let total_pages = filtered_clothing_items_with_styles(tr)
                .1
                .len()
                .div_ceil(WARDROBE_PAGE_SIZE)
                .max(1);
            tr.clothing_page = step_idx(tr.clothing_page, total_pages, delta);
            return None;
        }
        EquipWardrobePart(item_hash, is_tattoo) => {
            if delta != 0 && is_tattoo {
                return None;
            }
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            let name = eng::names::lookup_wardrobe_item(item_hash)
                .map(|e| e.name)
                .or_else(|| eng::names::lookup_tattoo(item_hash).map(|t| t.name))
                .unwrap_or_else(|| format!("0x{item_hash:08X}"));

            // Confirm live hover preview so leaving the browser keeps this confirmed piece!
            eng::enqueue(MainThreadCmd::ConfirmWardrobePreview);

            // Pressing Left/Right directly on any wearable row cycles its live Color/Texture Variant!
            if delta != 0 && !is_tattoo {
                if tr.last_equipped_item != item_hash {
                    tr.last_equipped_item = item_hash;
                    tr.last_equipped_var_idx = 1;
                } else {
                    tr.last_equipped_var_idx =
                        ((tr.last_equipped_var_idx as i32 + delta).rem_euclid(16)) as u32;
                }
                eng::enqueue(MainThreadCmd::EquipMetaPedItemVariant {
                    item_hash,
                    var_idx: tr.last_equipped_var_idx,
                    nearest_npc: tr.wardrobe_nearest_npc,
                });
                return Some((
                    format!("{name} • Colorway #{}", tr.last_equipped_var_idx + 1),
                    true,
                ));
            }

            tr.last_equipped_item = item_hash;
            tr.last_equipped_var_idx = 0;
            let cmd = if is_tattoo {
                MainThreadCmd::EquipMetaPedItemStacked {
                    item_hash,
                    var_hash: 0,
                    nearest_npc: tr.wardrobe_nearest_npc,
                }
            } else {
                MainThreadCmd::EquipMetaPedItem {
                    item_hash,
                    var_hash: 0,
                    nearest_npc: tr.wardrobe_nearest_npc,
                }
            };
            eng::enqueue(cmd);
            eng::enqueue(MainThreadCmd::InspectMetaPedItemVariations { item_hash });
            return Some((format!("Equipped & confirmed: {name}"), true));
        }
        CycleLastEquippedVariant => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            if tr.last_equipped_item == 0 {
                return Some(("Equip any clothing item first!".into(), false));
            }
            tr.last_equipped_var_idx = tr.last_equipped_var_idx.wrapping_add(1) % 16;
            eng::enqueue(MainThreadCmd::ConfirmWardrobePreview);
            eng::enqueue(MainThreadCmd::EquipMetaPedItemVariant {
                item_hash: tr.last_equipped_item,
                var_idx: tr.last_equipped_var_idx,
                nearest_npc: tr.wardrobe_nearest_npc,
            });
            return Some((
                format!("Applied color/texture Variant #{}", tr.last_equipped_var_idx + 1),
                true,
            ));
        }
        CycleGroomingSlot => {
            tr.grooming_slot_idx = step_idx(tr.grooming_slot_idx, GROOMING_SLOTS.len(), delta);
            tr.grooming_style_idx = 0;
            tr.grooming_page = 0;
            return Some((
                format!("Grooming: {}", GROOMING_SLOTS[tr.grooming_slot_idx].0),
                true,
            ));
        }
        CycleGroomingPage => {
            let total_pages = filtered_grooming_items_with_styles(tr)
                .1
                .len()
                .div_ceil(WARDROBE_PAGE_SIZE)
                .max(1);
            tr.grooming_page = step_idx(tr.grooming_page, total_pages, delta);
            return None;
        }
        ToggleGroomingAllRigs => {
            tr.grooming_all_rigs = !tr.grooming_all_rigs;
            tr.grooming_style_idx = 0;
            tr.grooming_page = 0;
            hook::set_grooming_allow_cross_rig(tr.grooming_all_rigs);
            return Some((
                if tr.grooming_all_rigs {
                    "All Hairstyles & Cuts UNLOCKED (Cross-Rig ON)!".into()
                } else {
                    "Hairstyles filtered to Active Rig / Gender".into()
                },
                true,
            ));
        }
        CycleOutfitCollection => {
            tr.outfit_collection_idx =
                step_idx(tr.outfit_collection_idx, OUTFIT_COLLECTIONS.len(), delta);
            tr.outfit_page = 0;
            return Some((
                format!("Outfit Collection: {}", OUTFIT_COLLECTIONS[tr.outfit_collection_idx].0),
                true,
            ));
        }
        CycleOutfitPage => {
            let total_pages = filtered_outfits(tr)
                .len()
                .div_ceil(WARDROBE_PAGE_SIZE)
                .max(1);
            tr.outfit_page = step_idx(tr.outfit_page, total_pages, delta);
            return None;
        }
        ApplyNamedOutfit(handle) => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(MainThreadCmd::ConfirmWardrobePreview);
            eng::enqueue(MainThreadCmd::ApplyPedOutfitHandle(handle));
            let name = eng::names::lookup_outfit(handle)
                .unwrap_or_else(|| format!("Outfit 0x{handle:08X}"));
            return Some((format!("Applied & confirmed outfit: {name}"), true));
        }
        SaveCurrentLookNow => {
            if eng::status().attached {
                // The read runs later on the game thread, so save only once it has finished
                // (see `finish_pending_save_look`); saving right away wrote the previous read,
                // which is empty when nothing was read yet this session.
                if tr.pending_save_look.is_some() {
                    return Some(("Still reading your outfit...".into(), true));
                }
                let seq = hook::inspected_metaped_parts_seq();
                eng::enqueue(MainThreadCmd::InspectEquippedMetaPedParts { nearest_npc: false });
                tr.pending_save_look = Some((seq, std::time::Instant::now()));
                return Some(("Reading your outfit...".into(), true));
            }
            match eng::save_current_look(
                None,
                tr.body_fat,
                tr.body_muscle,
                tr.body_height_cm,
                tr.body_scale,
            ) {
                Ok(name) => return Some((format!("Saved Outfit & Body preset -> {name}.json"), true)),
                Err(e) => return Some((e, false)),
            }
        }
        SavedLookAction(idx) => {
            let list = eng::saved_outfits();
            let Some(name) = list.get(idx) else {
                tr.pending_delete_look = None;
                return Some(("Saved look not found".into(), false));
            };
            if delta < 0 {
                let confirmed = tr
                    .pending_delete_look
                    .as_ref()
                    .is_some_and(|(n, at)| n == name && at.elapsed() < std::time::Duration::from_secs(4));
                if !confirmed {
                    tr.pending_delete_look = Some((name.clone(), std::time::Instant::now()));
                    return Some((
                        format!("Press Left again to delete saved look '{name}'"),
                        false,
                    ));
                }
                tr.pending_delete_look = None;
                match eng::delete_saved_look(name) {
                    Ok(m) => return Some((m, true)),
                    Err(e) => return Some((e, false)),
                }
            }
            tr.pending_delete_look = None;
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(MainThreadCmd::ConfirmWardrobePreview);
            match eng::load_and_apply_saved_look(name, tr.wardrobe_nearest_npc) {
                Ok(saved) => {
                    tr.body_fat = saved.body_fat;
                    tr.body_muscle = saved.body_muscle;
                    tr.body_height_cm = saved.body_height_cm;
                    tr.body_scale = saved.player_scale;
                    tr.body_morph_values.clear();
                    for (h, v) in saved.granular_morphs {
                        tr.body_morph_values.insert(h, v);
                    }
                    return Some((format!("Loaded Outfit & Body preset: {name}"), true));
                }
                Err(e) => return Some((e, false)),
            }
        }
        CycleBodyShapePreset => {
            tr.body_shape_idx =
                step_idx(tr.body_shape_idx, eng::OFFICIAL_BODY_SHAPE_PRESETS.len(), delta);
            let spec = &eng::OFFICIAL_BODY_SHAPE_PRESETS[tr.body_shape_idx];
            tr.body_fat = spec.fat;
            tr.body_muscle = spec.muscle;
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(MainThreadCmd::ApplyOfficialBodyShapePreset(tr.body_shape_idx));
            return Some((format!("Body Shape: {}", spec.label), true));
        }
        AdjustBodyFat => {
            let next = if delta == 0 {
                0.0
            } else {
                (tr.body_fat + (delta as f32) * 0.10).clamp(-1.0, 2.0)
            };
            tr.body_fat = (next * 20.0).round() / 20.0;
            if eng::status().attached {
                eng::enqueue(MainThreadCmd::ApplyBodyFatMuscle {
                    fat: tr.body_fat,
                    muscle: tr.body_muscle,
                });
            }
            return Some((format!("Body Fat: {:+.2}", tr.body_fat), true));
        }
        AdjustBodyMuscle => {
            let next = if delta == 0 {
                0.0
            } else {
                (tr.body_muscle + (delta as f32) * 0.10).clamp(-0.5, 2.0)
            };
            tr.body_muscle = (next * 20.0).round() / 20.0;
            if eng::status().attached {
                eng::enqueue(MainThreadCmd::ApplyBodyFatMuscle {
                    fat: tr.body_fat,
                    muscle: tr.body_muscle,
                });
            }
            return Some((format!("Body Muscle: {:+.2}", tr.body_muscle), true));
        }
        AdjustBodyMuscleDef => {
            let next = if delta == 0 {
                0.0
            } else {
                (tr.body_muscle_def + (delta as f32) * 0.10).clamp(0.0, 1.5)
            };
            tr.body_muscle_def = (next * 20.0).round() / 20.0;
            if eng::status().attached {
                eng::enqueue(MainThreadCmd::SetBodyMuscleDefinition(tr.body_muscle_def));
            }
            return Some((format!("Muscle Definition: {:.2}", tr.body_muscle_def), true));
        }
        AdjustBodyHeightCm => {
            let next = if delta == 0 {
                180i32
            } else {
                (i32::from(tr.body_height_cm) + delta * 5).clamp(140, 230)
            };
            tr.body_height_cm = next as u16;
            if eng::status().attached {
                eng::enqueue(MainThreadCmd::ApplyPedHeightCm(u32::from(tr.body_height_cm)));
            }
            return Some((format!("Height: {} cm", tr.body_height_cm), true));
        }
        AdjustBodyScale => {
            let next = if delta == 0 {
                1.0
            } else {
                (tr.body_scale + (delta as f32) * 0.05).clamp(0.50, 2.25)
            };
            tr.body_scale = (next * 20.0).round() / 20.0;
            if eng::status().attached {
                eng::enqueue(MainThreadCmd::SetPlayerScale(tr.body_scale));
            }
            return Some((format!("Character Scale: {:.2}x", tr.body_scale), true));
        }
        ToggleLockPhysique => {
            let on = !eng::is_loop_ex(hook::LOOP_EX_LOCK_PHYSIQUE);
            eng::set_loop_ex(hook::LOOP_EX_LOCK_PHYSIQUE, on);
            return Some((
                if on {
                    "Lock Physique ON (persists across outfit changes)".into()
                } else {
                    "Lock Physique OFF".into()
                },
                true,
            ));
        }
        CycleGymFitnessProfile => {
            tr.body_gym_idx = step_idx(tr.body_gym_idx, GYM_FITNESS_PROFILES.len(), delta);
            let (lbl, fat, mus, cardio, focus) = GYM_FITNESS_PROFILES[tr.body_gym_idx];
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(MainThreadCmd::SetGymFitnessLevels {
                fat_lvl: fat,
                muscle_lvl: mus,
                cardio_lvl: cardio,
                focus_lvl: focus,
                sync_body: true,
            });
            return Some((format!("Applied Gym Fitness Profile: {lbl}"), true));
        }
        CycleBodyMorphRegion => {
            tr.body_morph_region_idx =
                step_idx(tr.body_morph_region_idx, BODY_MORPH_REGIONS.len(), delta);
            return Some((
                format!("Morph Region: {}", BODY_MORPH_REGIONS[tr.body_morph_region_idx]),
                true,
            ));
        }
        AdjustBodyMorph(expr_hash) => {
            let morphs = eng::names::body_morphs();
            let (name, lo, hi) = morphs
                .iter()
                .find(|m| m.expr_hash == expr_hash)
                .map(|m| (m.name.as_str(), m.min, m.max))
                .unwrap_or(("Body Morph", -1.0, 1.5));
            let cur = live_body_morph_value(tr, expr_hash);
            let next = if delta == 0 {
                0.0
            } else {
                (cur + (delta as f32) * 0.15).clamp(lo, hi)
            };
            let rounded = (next * 20.0).round() / 20.0;
            tr.body_morph_values.insert(expr_hash, rounded);
            if eng::status().attached {
                eng::enqueue(MainThreadCmd::SetGranularBodyMorph {
                    expr_hash,
                    value: rounded,
                    nearest_npc: tr.wardrobe_nearest_npc,
                });
            }
            return Some((format!("{name}: {rounded:+.2}"), true));
        }
        ResetAllBodyModsNow => {
            tr.body_shape_idx = 2;
            tr.body_fat = 0.0;
            tr.body_muscle = 0.0;
            tr.body_muscle_def = 0.0;
            tr.body_height_cm = 180;
            tr.body_scale = 1.0;
            tr.body_morph_values.clear();
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(MainThreadCmd::ResetBodyMorphs);
            eng::enqueue(MainThreadCmd::ResetAllGranularBodyMorphs {
                nearest_npc: tr.wardrobe_nearest_npc,
            });
            if !tr.wardrobe_nearest_npc {
                eng::enqueue(MainThreadCmd::ApplyBodyFatMuscle {
                    fat: 0.0,
                    muscle: 0.0,
                });
                eng::enqueue(MainThreadCmd::SetBodyMuscleDefinition(0.0));
                eng::enqueue(MainThreadCmd::ApplyPedHeightCm(180));
                eng::enqueue(MainThreadCmd::SetPlayerScale(1.0));
            }
            return Some(("Reset all body morphs, physique & height to vanilla!".into(), true));
        }
        CycleTattooArea => {
            tr.tattoo_area_idx = step_idx(tr.tattoo_area_idx, TATTOO_MAJOR_AREAS.len(), delta);
            tr.tattoo_zone_idx = 0;
            tr.tattoo_page = 0;
            return Some((
                format!("Tattoo Area: {}", TATTOO_MAJOR_AREAS[tr.tattoo_area_idx]),
                true,
            ));
        }
        CycleTattooZone => {
            let zones = collect_tattoo_zones_for_area(tr.tattoo_area_idx);
            tr.tattoo_zone_idx = step_idx(tr.tattoo_zone_idx, zones.len() + 1, delta);
            tr.tattoo_page = 0;
            let lbl = if tr.tattoo_zone_idx == 0 {
                "All Zones"
            } else {
                zones
                    .get(tr.tattoo_zone_idx - 1)
                    .map(|s| s.as_str())
                    .unwrap_or("All Zones")
            };
            return Some((format!("Tattoo Sub-Zone: {lbl}"), true));
        }
        CycleTattooPage => {
            let (_, list) = filtered_tattoos(tr);
            let total_pages = list.len().div_ceil(WARDROBE_PAGE_SIZE).max(1);
            tr.tattoo_page = step_idx(tr.tattoo_page, total_pages, delta);
            return None;
        }
        RemoveActiveTattooZone => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            let all_zones = collect_all_tattoo_zones();
            let area_zones = collect_tattoo_zones_for_area(tr.tattoo_area_idx);
            if tr.tattoo_zone_idx > 0 {
                if let Some(target_zone) = area_zones.get(tr.tattoo_zone_idx - 1)
                    && let Some(global_idx) = all_zones.iter().position(|z| z == target_zone)
                {
                    eng::enqueue(MainThreadCmd::RemoveTattooZone {
                        zone_idx: global_idx as u16,
                        nearest_npc: tr.wardrobe_nearest_npc,
                    });
                    return Some((format!("Removed tattoos in '{target_zone}'"), true));
                }
            }
            if tr.tattoo_area_idx == 0 {
                eng::enqueue(MainThreadCmd::RemoveAllTattoos {
                    nearest_npc: tr.wardrobe_nearest_npc,
                });
                return Some(("Removed all tattoos across all zones".into(), true));
            }
            for z in &area_zones {
                if let Some(global_idx) = all_zones.iter().position(|az| az == z) {
                    eng::enqueue(MainThreadCmd::RemoveTattooZone {
                        zone_idx: global_idx as u16,
                        nearest_npc: tr.wardrobe_nearest_npc,
                    });
                }
            }
            return Some((
                format!("Removed tattoos in {}", TATTOO_MAJOR_AREAS[tr.tattoo_area_idx]),
                true,
            ));
        }
        RemoveAllTattoosNow => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(MainThreadCmd::RemoveAllTattoos {
                nearest_npc: tr.wardrobe_nearest_npc,
            });
            return Some(("Removed all tattoos!".into(), true));
        }
        EquippedPartAction(item_hash, cat_hash) => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            if delta < 0 {
                if cat_hash == 0 {
                    return Some(("Category hash unknown for this slot".into(), false));
                }
                eng::enqueue(MainThreadCmd::RemoveMetaPedCategory {
                    cat_hash,
                    nearest_npc: tr.wardrobe_nearest_npc,
                });
                eng::enqueue(MainThreadCmd::InspectEquippedMetaPedParts {
                    nearest_npc: tr.wardrobe_nearest_npc,
                });
                return Some((format!("Removed clothing slot 0x{cat_hash:08X}"), true));
            }
            tr.last_equipped_item = item_hash;
            tr.last_equipped_var_idx = tr.last_equipped_var_idx.wrapping_add(1) % 16;
            eng::enqueue(MainThreadCmd::ConfirmWardrobePreview);
            eng::enqueue(MainThreadCmd::EquipMetaPedItemVariant {
                item_hash,
                var_idx: tr.last_equipped_var_idx,
                nearest_npc: tr.wardrobe_nearest_npc,
            });
            return Some((
                format!("Cycled variant #{} for item 0x{item_hash:08X}", tr.last_equipped_var_idx + 1),
                true,
            ));
        }
        ApplyCustomCharOutfit(pack_idx, outfit_idx) => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(MainThreadCmd::ConfirmWardrobePreview);
            match eng::apply_custom_char_outfit(pack_idx, outfit_idx, false) {
                Ok((label, outfit)) => {
                    tr.body_fat = outfit.body_fat;
                    tr.body_muscle = outfit.body_muscle;
                    tr.body_height_cm = outfit.body_height_cm;
                    tr.body_scale = eng::custom_chars::effective_override_scale(
                        outfit.body_height_cm,
                        outfit.player_scale,
                    )
                    .unwrap_or((f32::from(outfit.body_height_cm) / 180.0).clamp(0.65, 1.35));
                    tr.body_morph_values.clear();
                    for (h, v) in outfit.granular_morphs {
                        tr.body_morph_values.insert(h, v);
                    }
                    return Some((format!("Applying {label}..."), true));
                }
                Err(e) => return Some((e, false)),
            }
        }
        ReloadCustomCharPacks => {
            let list = eng::reload_custom_char_packs();
            let outfits: usize = list.iter().map(|p| p.outfits.len()).sum();
            return Some((
                format!(
                    "Reloaded {} custom character pack(s) ({outfits} outfits)",
                    list.len()
                ),
                true,
            ));
        }
        RestoreOriginalFromCustomChar => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::protag_swap::reset_both_to_default();
            eng::enqueue(MainThreadCmd::RestoreOriginalCharacterClean {
                restore_default_outfit: true,
            });
            reset_trainer_ui_body_fields(tr);
            return Some((
                "Restoring original protagonist, clean outfit & zeroed body morphs...".into(),
                true,
            ));
        }
        CycleTrainerAutoloadSlot => {
            let cur = eng::trainer_autoload_slot();
            let count = (eng::presets::TRAINER_PRESET_SLOTS + 1) as i32;
            let step = if delta == 0 { 1 } else { delta };
            let next = ((cur as i32 + step).rem_euclid(count)) as u8;
            match eng::set_trainer_autoload_slot(next) {
                Ok(0) => return Some(("Trainer Auto-Load on Launch: OFF".into(), true)),
                Ok(slot) => {
                    let has_file = eng::load_trainer_preset_slot(slot).is_some();
                    if has_file {
                        return Some((
                            format!("Auto-Load on Game Launch -> Slot #{slot} (Active!)"),
                            true,
                        ));
                    }
                    return Some((
                        format!("Auto-Load -> Slot #{slot} (save toggles into Slot #{slot} below!)"),
                        true,
                    ));
                }
                Err(e) => return Some((e, false)),
            }
        }
        QuickSaveAutoloadSlot1 => {
            tr.pending_delete_preset = None;
            let snap = capture_trainer_preset(tr, "Slot #1 (Launch Default)");
            let n = snap.active_toggle_count();
            if n == 0 {
                return Some((
                    "No trainer options are ON — enable toggles first before saving Launch Default!"
                        .into(),
                    false,
                ));
            }
            if let Err(e) = eng::save_trainer_preset_slot(1, &snap) {
                crate::config::append_boost_log(&format!(
                    "Trainer Preset QuickSave failed for Slot #1: {e}"
                ));
                return Some((e, false));
            }
            if let Err(e) = eng::set_trainer_autoload_slot(1) {
                crate::config::append_boost_log(&format!(
                    "Trainer Preset Auto-Load write failed for Slot #1: {e}"
                ));
                return Some((e, false));
            }
            crate::config::append_boost_log(&format!(
                "Trainer Preset: Quick-Saved {n} option(s) -> Slot #1 & armed Auto-Load in {}",
                eng::config::resolve_stuff_dir().join("Presets").display()
            ));
            return Some((
                format!(
                    "Saved {n} option{} -> Slot #1 & enabled Auto-Load on Launch!",
                    if n == 1 { "" } else { "s" }
                ),
                true,
            ));
        }
        SaveTrainerPresetSlot(slot) => {
            tr.pending_delete_preset = None;
            let snap = capture_trainer_preset(tr, format!("Slot #{slot}"));
            let n = snap.active_toggle_count();
            match eng::save_trainer_preset_slot(slot, &snap) {
                Ok(()) => {
                    let prev_auto = eng::trainer_autoload_slot();
                    if n > 0 && prev_auto == 0 {
                        match eng::set_trainer_autoload_slot(slot) {
                            Ok(_) => {
                                crate::config::append_boost_log(&format!(
                                    "Trainer Preset: Saved {n} option(s) -> Slot #{slot} & auto-enabled Auto-Load in {}",
                                    eng::config::resolve_stuff_dir().join("Presets").display()
                                ));
                                return Some((
                                    format!(
                                        "Saved {n} trainer option{} -> Slot #{slot} & enabled Auto-Load!",
                                        if n == 1 { "" } else { "s" }
                                    ),
                                    true,
                                ));
                            }
                            Err(e) => {
                                crate::config::append_boost_log(&format!(
                                    "Trainer Preset: Saved Slot #{slot}, but failed to enable Auto-Load: {e}"
                                ));
                            }
                        }
                    }
                    crate::config::append_boost_log(&format!(
                        "Trainer Preset: Saved {n} option(s) -> Slot #{slot} (Auto-Load={prev_auto}) in {}",
                        eng::config::resolve_stuff_dir().join("Presets").display()
                    ));
                    let note = if n == 0 && prev_auto == 0 {
                        " (Auto-Load is OFF — toggle options ON first)".to_owned()
                    } else if prev_auto > 0 {
                        format!(" (Auto-Load: Slot #{prev_auto})")
                    } else {
                        String::new()
                    };
                    return Some((
                        format!(
                            "Saved {n} trainer option{} -> Preset Slot #{slot}{note}",
                            if n == 1 { "" } else { "s" }
                        ),
                        true,
                    ));
                }
                Err(e) => {
                    crate::config::append_boost_log(&format!(
                        "Trainer Preset save FAILED for Slot #{slot}: {e}"
                    ));
                    return Some((e, false));
                }
            }
        }
        LoadTrainerPresetSlot(slot) => {
            if delta < 0 {
                if eng::load_trainer_preset_slot(slot).is_none() {
                    tr.pending_delete_preset = None;
                    return Some((format!("Preset Slot #{slot} is already empty"), false));
                }
                let confirmed = tr
                    .pending_delete_preset
                    .is_some_and(|(s, at)| s == slot && at.elapsed() < std::time::Duration::from_secs(4));
                if !confirmed {
                    tr.pending_delete_preset = Some((slot, std::time::Instant::now()));
                    return Some((
                        format!("Press Left again to delete Preset Slot #{slot}"),
                        false,
                    ));
                }
                tr.pending_delete_preset = None;
                if eng::delete_trainer_preset_slot(slot) {
                    crate::config::append_boost_log(&format!(
                        "Trainer Preset: Deleted Slot #{slot} via double-Left confirm"
                    ));
                    return Some((format!("Deleted Trainer Preset Slot #{slot}"), true));
                }
                return Some((format!("Preset Slot #{slot} is already empty"), false));
            }
            tr.pending_delete_preset = None;
            let Some(preset) = eng::load_trainer_preset_slot(slot) else {
                return Some((
                    format!("Preset Slot #{slot} is empty — save your settings first"),
                    false,
                ));
            };
            let n = apply_trainer_preset(tr, &preset);
            return Some((
                format!(
                    "Loaded Trainer Preset #{slot} ({n} option{} ON)",
                    if n == 1 { "" } else { "s" }
                ),
                true,
            ));
        }
        ApplyImmortalFreeroamPreset => {
            let preset = eng::presets::TrainerPreset::immortal_freeroam_preset();
            let n = apply_trainer_preset(tr, &preset);
            return Some((
                format!("Applied Immortal Free-Roam Pack ({n} options ON — save to Slot #1 to keep!)"),
                true,
            ));
        }
        CycleProfileTarget => {
            tr.profile_target =
                step_idx(tr.profile_target as usize, PROFILE_TARGETS.len(), delta) as u8;
            return Some((
                format!(
                    "Criminal Profile Target -> {}",
                    PROFILE_TARGETS[tr.profile_target as usize]
                ),
                true,
            ));
        }
        CycleProfileTier => {
            if eng::is_loop_ex(hook::LOOP_EX_LOCK_TEMPERAMENT) {
                return Some(("Turn off Lock Profile to Professional first".into(), false));
            }
            if delta != 0 {
                tr.profile_tier_idx =
                    step_idx(tr.profile_tier_idx, criminal_profile_top() + 1, delta);
            }
            tr.profile_tier_idx = tr.profile_tier_idx.min(criminal_profile_top());
            let lbl = criminal_profile_tier_label(tr.profile_tier_idx);
            let score = CRIMINAL_PROFILE_TIER_SCORES[tr.profile_tier_idx.min(CRIMINAL_PROFILE_TIER_SCORES.len() - 1)];
            tr.profile_raw_score = score;
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            let locked = eng::is_loop_ex(hook::LOOP_EX_LOCK_TEMPERAMENT);
            eng::enqueue(MainThreadCmd::ApplyTemperamentProfile {
                target: tr.profile_target,
                preset_hud: tr.profile_tier_idx as i8,
                raw_score: score,
                locked,
            });
            return Some((
                format!(
                    "Criminal Profile ({}) -> {lbl}",
                    PROFILE_TARGETS[tr.profile_target as usize]
                ),
                true,
            ));
        }
        AdjustProfileScore => {
            if eng::is_loop_ex(hook::LOOP_EX_LOCK_TEMPERAMENT) {
                return Some(("Turn off Lock Profile to Professional first".into(), false));
            }
            tr.profile_raw_score = if delta == 0 {
                0.0
            } else {
                (tr.profile_raw_score + (delta as f32) * 50.0).clamp(-1000.0, 500.0)
            };
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            let locked = eng::is_loop_ex(hook::LOOP_EX_LOCK_TEMPERAMENT);
            eng::enqueue(MainThreadCmd::ApplyTemperamentProfile {
                target: tr.profile_target,
                preset_hud: -1,
                raw_score: tr.profile_raw_score,
                locked,
            });
            return Some((
                format!(
                    "Criminal Profile Score ({}) -> {:+.0}",
                    PROFILE_TARGETS[tr.profile_target as usize], tr.profile_raw_score
                ),
                true,
            ));
        }
        CycleRelationshipTier => {
            if delta != 0 {
                tr.rel_mode_idx = step_idx(tr.rel_mode_idx, RELATIONSHIP_MODES.len(), delta);
            }
            let (lbl, score) = RELATIONSHIP_MODES[tr.rel_mode_idx];
            tr.rel_score = score;
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            let locked = eng::is_loop_ex(hook::LOOP_EX_LOCK_RELATIONSHIP);
            eng::enqueue(MainThreadCmd::ApplyRelationshipStatus {
                mode: tr.rel_mode_idx as u8,
                custom_score: -1,
                locked,
            });
            return Some((format!("Jason & Lucia Relationship -> {lbl}"), true));
        }
        AdjustRelationshipScore => {
            tr.rel_score = if delta == 0 {
                100
            } else {
                (tr.rel_score + delta * 5).clamp(0, 100)
            };
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            let locked = eng::is_loop_ex(hook::LOOP_EX_LOCK_RELATIONSHIP);
            let mode = if tr.rel_score < 35 {
                1
            } else if tr.rel_score < 60 {
                2
            } else if tr.rel_score < 85 {
                3
            } else {
                4
            };
            eng::enqueue(MainThreadCmd::ApplyRelationshipStatus {
                mode,
                custom_score: tr.rel_score,
                locked,
            });
            return Some((
                format!("Jason & Lucia Relationship Score -> {}/100", tr.rel_score),
                true,
            ));
        }
        ToggleLockRelationship => {
            let on = !eng::is_loop_ex(hook::LOOP_EX_LOCK_RELATIONSHIP);
            eng::set_loop_ex(hook::LOOP_EX_LOCK_RELATIONSHIP, on);
            if eng::status().attached {
                eng::enqueue(MainThreadCmd::SetRelationshipLock(on));
            }
            return Some((
                format!(
                    "Lock Relationship Status {}",
                    if on { "ON" } else { "OFF" }
                ),
                true,
            ));
        }
        RefreshProfileStatus => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(MainThreadCmd::RefreshWave6Status);
            return Some(("Refreshed live Criminal Profile & Relationship".into(), true));
        }
        ToggleLockGrooming => {
            let on = !eng::is_loop_ex(hook::LOOP_EX_LOCK_GROOMING);
            eng::set_loop_ex(hook::LOOP_EX_LOCK_GROOMING, on);
            if on && eng::status().attached {
                eng::enqueue(MainThreadCmd::SnapshotLockedGrooming);
            }
            return Some((
                if on {
                    "Lock Hair & Beard ON — current haircut & beard pinned against auto-changes!"
                        .into()
                } else {
                    "Lock Hair & Beard OFF (normal hair/beard growth resumed)".into()
                },
                true,
            ));
        }
        SnapshotLockedGroomingNow => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::set_loop_ex(hook::LOOP_EX_LOCK_GROOMING, true);
            eng::enqueue(MainThreadCmd::SnapshotLockedGrooming);
            return Some((
                "Snapshotted current haircut & beard (Lock Hair & Beard ON)".into(),
                true,
            ));
        }
        ResetMapFogOfWarNow => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            tr.reveal_map = false;
            eng::enqueue(MainThreadCmd::SetRevealFullMap(false));
            eng::enqueue(MainThreadCmd::ResetMapFogOfWar);
            return Some(("Map Fog of War reset to default".into(), true));
        }
    }
    None
}

#[inline]
pub(crate) fn vehicle_doors_all_cmd(open: bool) -> MainThreadCmd {
    MainThreadCmd::VehicleDoors {
        mode: if open {
            hook::VEH_DOOR_MODE_OPEN
        } else {
            hook::VEH_DOOR_MODE_SHUT
        },
        door_idx: -1,
    }
}

#[cfg(test)]
mod registered_vehicle_ui_tests {
    use super::*;

    #[test]
    fn registered_vehicle_menus_and_non_stepper_buttons_build_cleanly() {
        let tr = TrainerUiState::default();

        let customs = build_trainer_items(
            SubmenuId::TrainerVehicleCustoms,
            &tr,
            crate::config::Language::English,
        );
        assert!(
            customs
                .iter()
                .any(|it| it.action == ItemAction::Trainer(TrainerAction::RegisterCurrentVeh))
        );
        assert!(
            customs
                .iter()
                .any(|it| it.action == ItemAction::OpenSubmenu(SubmenuId::TrainerRegisteredVehicles))
        );

        let reg_menu = build_trainer_items(
            SubmenuId::TrainerRegisteredVehicles,
            &tr,
            crate::config::Language::English,
        );
        assert!(
            reg_menu
                .iter()
                .any(|it| it.action == ItemAction::Trainer(TrainerAction::DeliverRegisteredVeh(0)))
        );
        assert!(
            reg_menu
                .iter()
                .any(|it| it.action == ItemAction::Trainer(TrainerAction::WarpRegisteredVeh(0)))
        );
        assert!(ItemAction::Trainer(TrainerAction::RegisterCurrentVeh).is_non_stepper_button());
        assert!(ItemAction::Trainer(TrainerAction::DeliverRegisteredVeh(0)).is_non_stepper_button());
        assert!(ItemAction::Trainer(TrainerAction::SetActiveRegisteredVeh(1)).is_non_stepper_button());
    }
}

#[cfg(test)]
mod loadout_ui_tests {
    use super::*;

    #[test]
    fn loadouts_page_lists_kits_mine_and_edit_rows() {
        let tr = TrainerUiState::default();
        let items = build_trainer_items(
            SubmenuId::TrainerWeaponLoadouts,
            &tr,
            crate::config::Language::English,
        );
        let count = |f: &dyn Fn(&TrainerAction) -> bool| {
            items
                .iter()
                .filter(|it| matches!(&it.action, ItemAction::Trainer(a) if f(a)))
                .count()
        };
        assert_eq!(count(&|a| matches!(a, TrainerAction::EquipReadyKit(_))), 8);
        assert_eq!(count(&|a| matches!(a, TrainerAction::EquipMyLoadout(_))), 3);
        assert_eq!(count(&|a| matches!(a, TrainerAction::CycleLoadoutPlace(_))), 6);
        assert_eq!(count(&|a| matches!(a, TrainerAction::ClearMyLoadout)), 1);

        let weapons = build_trainer_items(SubmenuId::TrainerWeapons, &tr, crate::config::Language::English);
        assert!(weapons
            .iter()
            .any(|it| it.action == ItemAction::OpenSubmenu(SubmenuId::TrainerWeaponLoadouts)));
        assert!(weapons
            .iter()
            .any(|it| it.action == ItemAction::Trainer(TrainerAction::SilencersOn)));

        // The rows sit on different sub-tabs, so look through all of them.
        let customs: Vec<MenuItem> = (0..crate::menu::TRAINER_CUSTOMS_SUBTABS.len() as u8)
            .flat_map(|t| {
                let tr = TrainerUiState { customs_tab: t, ..TrainerUiState::default() };
                build_trainer_items(SubmenuId::TrainerVehicleCustoms, &tr, crate::config::Language::English)
            })
            .collect();
        for a in [
            TrainerAction::FillNitrous,
            TrainerAction::ToggleInfiniteNitrous,
            TrainerAction::ToggleMaxPerfGrip,
            TrainerAction::ToggleMaxPerfNeon,
        ] {
            assert!(customs.iter().any(|it| it.action == ItemAction::Trainer(a)), "{a:?}");
        }
    }

    #[test]
    fn truncate_chars_handles_multibyte_utf8_safely() {
        assert_eq!(truncate_chars("Pullover Hoodie", 14), "Pullover Hoodi");
        assert_eq!(truncate_chars("Short", 14), "Short");
        assert_eq!(truncate_chars("Şık Ceketler & Üstler", 14), "Şık Ceketler &");
        assert_eq!(truncate_chars("夹克外套牛仔长裤运动休闲短袖", 6), "夹克外套牛仔");
    }

    #[test]
    fn wardrobe_gender_allows_cross_matches_only_cross_modes() {
        for strict in ["auto", "f+u", "m+u", "u"] {
            assert!(!wardrobe_gender_allows_cross(strict), "{strict}");
        }
        for cross in ["f", "m", "all"] {
            assert!(wardrobe_gender_allows_cross(cross), "{cross}");
        }
    }

    #[test]
    fn infinite_focus_and_iron_man_controls_are_present() {
        let player_survival = build_trainer_items(
            SubmenuId::TrainerPlayer,
            &TrainerUiState {
                player_tab: 2,
                ..TrainerUiState::default()
            },
            crate::config::Language::English,
        );
        assert!(player_survival.iter().any(|it| {
            it.label == "Infinite Focus"
                && it.action == ItemAction::Trainer(TrainerAction::ToggleInfiniteFocus)
        }));

        let swapped = build_trainer_items(
            SubmenuId::TrainerProtagSwap,
            &TrainerUiState::default(),
            crate::config::Language::English,
        );
        for label in [
            "IRON MAN",
            "Iron Man Mode (Flight + Repulsors)",
            "Suit Up: Iron Man (Red & Gold)",
            "Suit Up: Iron Man (Stealth Tact)",
            "Iron Man Flight (F11 / LB+RB)",
            "Fire Repulsor Blast",
            "VIronMan.asi (VISE Plugin)",
        ] {
            assert!(
                swapped.iter().any(|it| it.label == label),
                "missing Iron Man item '{label}' in TrainerProtagSwap"
            );
        }

        let status_items = build_trainer_items(
            SubmenuId::TrainerStatus,
            &TrainerUiState::default(),
            crate::config::Language::English,
        );
        assert!(
            status_items
                .iter()
                .any(|it| it.label == "Installed Mods Health"),
            "missing Installed Mods Health row in TrainerStatus"
        );
    }
}
