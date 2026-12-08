//! Built-In GTA VI 1.0.2.1 Trainer & Crash-Shielded Protagonist Swap UI (`M0 Mod Menu v1.0.0`).
//!
//! Powered by `m0-trainer-engine` (`rvas.json` + `names.json`) with live game-resource
//! 2D vehicle showroom rendering (`ttdb_ui.ttpf`) and native Protagonist Swap (`[F5]`).

use m0_trainer_engine as eng;
use m0_trainer_engine::hook::{self, MainThreadCmd};
use m0_trainer_engine::names::PedCatalogCategory;

use crate::menu::{ApplyMode, ItemAction, MenuItem, SubmenuId};

pub const CASH_ACCOUNTS: &[&str] = &["Pocket Cash", "Wallet / ATM", "Safe / Stash"];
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

#[derive(Clone, Debug)]
pub struct TrainerUiState {
    pub cash_account: u8,
    pub wanted_level: i32,
    pub player_scale_idx: usize,
    pub veh_class_idx: usize,
    pub veh_warp_in: bool,
    pub veh_keep_prev: bool,
    pub veh_ghost_preview: bool,
    pub veh_power_idx: usize,
    pub paint_primary_idx: usize,
    pub paint_secondary_idx: usize,
    pub neon_color_idx: usize,
    pub wep_cat_idx: usize,
    pub wep_dmg_idx: usize,
    pub fun_gun_idx: usize,
    pub atlas_cat_idx: usize,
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
    pub animal_filter_idx: usize,
    pub animal_mode_idx: usize,
}

impl Default for TrainerUiState {
    fn default() -> Self {
        Self {
            cash_account: 0,
            wanted_level: 0,
            player_scale_idx: 2, // 1.00x
            veh_class_idx: 0,
            veh_warp_in: true,
            veh_keep_prev: true,
            veh_ghost_preview: false,
            veh_power_idx: 0, // 1.0x
            paint_primary_idx: 0,
            paint_secondary_idx: 2,
            neon_color_idx: 1,
            wep_cat_idx: 0,
            wep_dmg_idx: 0,
            fun_gun_idx: 0,
            atlas_cat_idx: 0,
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
            animal_filter_idx: 0,
            animal_mode_idx: 0, // Play As (Morph)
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
    ToggleSuperRun,
    ToggleSuperJump,
    ToggleSuperSwim,
    ToggleNoClip,
    ToggleSuperPunch,
    ToggleTelekinesis,
    HulkGroundSlam,
    ToggleInfStamina,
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
    ToggleVehGhostPreview,
    CycleVehClass,
    SpawnVehicle(u64),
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
    OpenAllDoors,
    CloseAllDoors,
    RandomizePlate,
    BypassImmobilizerTracker,

    // Weapons & Fun Guns
    GiveAllWeapons,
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
    CycleWeaponCat,
    GiveWeapon(u32, u32, u32),

    // Teleport & FreeCam
    ToggleAutoTpWaypoint,
    ToggleRevealFullMap,
    SkyfallDrop,
    SaveCurrentSpot,
    TeleportBookmark(usize),
    CycleAtlasRegion,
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
    SpawnPed(u64),

    // Built-In Protagonist Swap (merged alpha 1.4 w/ rapid-swap crash shield)
    ToggleProtagSwapMod,
    CycleProtagChar(usize),
    CycleProtagLook(usize),
    ToggleProtagWardrobe(usize),
    ToggleProtagSwapPlaces,
    ResetProtagSwapDefaults,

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
            hook::LOOP_EX_PLAYER_SCALE,
            hook::LOOP_EX_DISABLE_VEH_CAM_AUTOCENTER,
            hook::LOOP_EX_NO_CINEMATIC_SLOWMO,
        ],
    )
}

fn vehicle_active_count() -> usize {
    let m1 = hook::active_loop_mask();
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
    )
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
        ("Teleported to Map Waypoint [F6]".to_owned(), true)
    } else {
        ("Failed to queue Waypoint Teleport".to_owned(), false)
    }
}

pub fn build_trainer_items(sub: SubmenuId, tr: &TrainerUiState) -> Vec<MenuItem> {
    let st = eng::status();

    match sub {
        SubmenuId::TrainerHome => {
            let p_on = player_active_count();
            let v_on = vehicle_active_count();
            let w_on = weapon_active_count();
            let cash_cap = eng::is_loop_ex(hook::LOOP_EX_UNLOCK_CASH_CAPS);

            let mut rows = Vec::new();
            rows.push(if p_on > 0 {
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
            });

            rows.push(if let Some(badge) = eng::protag_swap::summary_badge() {
                MenuItem::submenu_badge(
                    "Protagonist Swap",
                    SubmenuId::TrainerProtagSwap,
                    badge,
                    !eng::protag_swap::restore(),
                    ApplyMode::LiveInstant,
                    "Play as Vicki, Mandy, Bae-Luxe, Roxy, Cal, Boobie, Raul & more",
                    "Merged alpha 1.4 swap engine w/ outfits, wardrobe, Swap Places & crash guard.",
                )
            } else {
                MenuItem::submenu_badge(
                    "Protagonist Swap",
                    SubmenuId::TrainerProtagSwap,
                    "BUILT-IN",
                    eng::protag_swap::is_installed(),
                    ApplyMode::LiveInstant,
                    "Play as Vicki, Mandy, Bae-Luxe, Roxy, Cal, Boobie, Raul & more",
                    "Merged alpha 1.4 swap engine w/ outfits, wardrobe, Swap Places & crash guard.",
                )
            });

            let w3 = hook::wave3_status();
            let animal_count = collect_animal_catalog().len();
            rows.push(MenuItem::submenu_badge(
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
            ));

            rows.push(if cash_cap {
                MenuItem::submenu_badge(
                    "Money & Cash",
                    SubmenuId::TrainerMoney,
                    "$2B CAP",
                    true,
                    ApplyMode::LiveInstant,
                    "Pocket, Wallet/ATM, Safe Stash + reversible $2B cap",
                    "Add, subtract, or zero Story Mode cash safely without breaking saves.",
                )
            } else {
                MenuItem::submenu(
                    "Money & Cash",
                    SubmenuId::TrainerMoney,
                    ApplyMode::LiveInstant,
                    "Pocket, Wallet/ATM, Safe Stash + reversible $2B cap",
                    "Add, subtract, or zero Story Mode cash safely without breaking saves.",
                )
            });

            rows.push(MenuItem::submenu_badge(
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
            ));

            rows.push(if v_on > 0 {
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
            });

            rows.push(if w_on > 0 {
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
            });

            rows.push(MenuItem::submenu_badge(
                "Teleport & FreeCam",
                SubmenuId::TrainerTeleport,
                format!("{}", st.location_count),
                st.location_count > 0,
                ApplyMode::Action,
                "Waypoint TP [F6], FreeCam, Reveal Map & World Atlas",
                "Instant map waypoint warp, custom bookmarks, and verified landmarks.",
            ));

            rows.push(MenuItem::submenu(
                "World, Time & Weather",
                SubmenuId::TrainerWorld,
                ApplyMode::LiveInstant,
                "Clock, Weather, Sky Tint, Wind, Gravity, Flood & Chaos",
                "Control atmosphere, time-scale, sea level, traffic, and world state.",
            ));

            rows.push(MenuItem::submenu(
                "Bodyguards & NPCs",
                SubmenuId::TrainerPeds,
                ApplyMode::Action,
                "Armed Bodyguards, Ped Spawner, Shockwave & Zombies",
                "Spawn loyal armed guards, crowd chaos, or any live ped model.",
            ));

            rows.push(MenuItem::submenu_badge(
                "Engine & Hook Status",
                SubmenuId::TrainerStatus,
                if st.attached { "LIVE" } else { "WAIT" },
                st.attached,
                ApplyMode::Info,
                "RVA schema, main-thread tick health & hot-reload",
                format!("{} — Protagonist Swap built-in.", st.status_note),
            ));

            rows.push(MenuItem::divider("QUICK ACTIONS"));
            rows.push(MenuItem::action_btn(
                "Teleport to Waypoint [F6]",
                act(TrainerAction::TeleportWaypoint),
                ApplyMode::Action,
                "Safely ground-snaps you to your active map marker",
                "Press [F6] anytime in-world — works even while the menu is closed.",
            ));
            rows.push(MenuItem::action_btn(
                "Heal Player & Repair Vehicle",
                act(TrainerAction::HealAndRepairAll),
                ApplyMode::Action,
                "Full health, stamina cores, armor & spotless vehicle",
                "Instantly restores player and washes/repairs your current vehicle.",
            ));
            rows.push(MenuItem::action_btn(
                "Clear Wanted Level",
                act(TrainerAction::ClearWantedNow),
                ApplyMode::Action,
                "Drops active police stars and wipes pursuit heat",
                "Zero impact on world interaction prompts when stars are already 0.",
            ));
            rows.push(MenuItem::action_btn(
                "Reset All Cheats to Vanilla",
                act(TrainerAction::ResetAllVanilla),
                ApplyMode::Action,
                "Cleanly disables every active loop & restores defaults",
                "Safe 1-click return to stock gameplay physics, weather, and flags.",
            ));
            rows
        }

        SubmenuId::TrainerPlayer => {
            let scale = PLAYER_SCALES[tr.player_scale_idx.min(PLAYER_SCALES.len() - 1)];
            vec![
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
                MenuItem::value(
                    "Wanted Level",
                    format!("{} ★", tr.wanted_level),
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
                MenuItem::divider("MOVEMENT & POWERS"),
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
                    "Pair with God Mode or No Ragdoll for smooth landings.",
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
                    "No-Clip Flight",
                    eng::is_loop(hook::LOOP_FREECAM_NOCLIP),
                    act(TrainerAction::ToggleNoClip),
                    ApplyMode::LiveInstant,
                    "Fly freely through walls with WASD + Shift/Ctrl",
                    "Uses live camera direction; toggle OFF to drop smoothly onto ground.",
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
                MenuItem::divider("SURVIVAL & COMFORT"),
                MenuItem::toggle(
                    "Infinite Stamina",
                    eng::is_loop(hook::LOOP_INF_STAMINA),
                    act(TrainerAction::ToggleInfStamina),
                    ApplyMode::LiveInstant,
                    "Sprint and swim forever without fatigue",
                    "Continuously refills stamina bar on the main game tick.",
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
                MenuItem::value(
                    "Player Scale",
                    format!("{:.2}x", scale),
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
                MenuItem::action_btn(
                    "Max All Player Stats",
                    act(TrainerAction::MaxAllPlayerStats),
                    ApplyMode::Action,
                    "Maxes Driving, Shooting, Stamina, Strength & Flying",
                    "Instantly unlocks peak proficiency across character skills.",
                ),
            ]
        }

        SubmenuId::TrainerMoney => {
            let acct_name = CASH_ACCOUNTS[(tr.cash_account as usize).min(CASH_ACCOUNTS.len() - 1)];
            vec![
                MenuItem::toggle(
                    "Unlock $2B Cash Cap",
                    eng::is_loop_ex(hook::LOOP_EX_UNLOCK_CASH_CAPS),
                    act(TrainerAction::ToggleUnlockCashCaps),
                    ApplyMode::LiveInstant,
                    "Reversible native Chapter 1 cap unlock up to $2B",
                    "Turn OFF anytime to restore original Story Mode cash ceilings.",
                ),
                MenuItem::value(
                    "Target Account",
                    acct_name,
                    act(TrainerAction::CycleCashAccount),
                    ApplyMode::LiveInstant,
                    "Choose Pocket, Wallet/ATM, or Safe/Stash",
                    "All Add / Remove / Zero buttons below credit this account.",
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
                    "Credits +$10M (enable Unlock $2B Cap if capped)",
                    format!("Target: {acct_name}."),
                ),
                MenuItem::action_btn(
                    "Add +$100,000,000",
                    act(TrainerAction::AddCash(100_000_000)),
                    ApplyMode::Action,
                    "Credits +$100M (enable Unlock $2B Cap first)",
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
            let class_name =
                eng::VEHICLE_CLASSES[tr.veh_class_idx.min(eng::VEHICLE_CLASSES.len() - 1)];
            let all_vehs = eng::vehicles();
            let filtered: Vec<_> = all_vehs
                .iter()
                .filter(|v| {
                    class_name == "All"
                        || v.category.eq_ignore_ascii_case(class_name)
                        || v.category
                            .to_ascii_lowercase()
                            .contains(&class_name.to_ascii_lowercase())
                })
                .collect();
            let photo_cnt = crate::veh_preview::mapped_vehicle_count();

            let mut rows = vec![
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
                    "3D World Ghost Preview",
                    tr.veh_ghost_preview,
                    act(TrainerAction::ToggleVehGhostPreview),
                    ApplyMode::LiveInstant,
                    "Floats a live spinning 3D vehicle ahead of camera",
                    "Optional companion to the live 2D showroom photo on the right card.",
                ),
                MenuItem::value(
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
                ),
            ];

            if !filtered.is_empty() {
                rows.push(MenuItem::divider(&format!(
                    "LIVE CATALOG ({})",
                    filtered.len()
                )));
                for v in filtered.iter().take(250) {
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

                rows.push(MenuItem::divider(&format!(
                    "SHOWROOM CATALOG ({})",
                    showroom.len()
                )));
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
                    for (name, h64) in showroom.into_iter().take(280) {
                        rows.push(MenuItem::action_btn(
                            &name,
                            act(TrainerAction::SpawnVehicle(h64)),
                            ApplyMode::Action,
                            "Showroom render loaded directly from data\\ttdb\\ui\\ttdb_ui.ttpf",
                            format!("Asset ID: 0x{:016X}  •  Spawns in-world.", h64),
                        ));
                    }
                }
            }
            rows
        }

        SubmenuId::TrainerVehicleCustoms => {
            let pwr = VEH_POWER_MULTS[tr.veh_power_idx.min(VEH_POWER_MULTS.len() - 1)];
            let p1 = eng::VEHICLE_PAINT_PRESETS
                [tr.paint_primary_idx.min(eng::VEHICLE_PAINT_PRESETS.len() - 1)]
            .0;
            let p2 = eng::VEHICLE_PAINT_PRESETS
                [tr.paint_secondary_idx.min(eng::VEHICLE_PAINT_PRESETS.len() - 1)]
            .0;
            let neon = eng::VEHICLE_PAINT_PRESETS
                [tr.neon_color_idx.min(eng::VEHICLE_PAINT_PRESETS.len() - 1)]
            .0;
            vec![
                MenuItem::action_btn(
                    "Repair & Wash Vehicle",
                    act(TrainerAction::RepairAndWashVeh),
                    ApplyMode::Action,
                    "Fixes engine, bodywork, glass & dirt instantly",
                    "Restores your current vehicle to showroom condition.",
                ),
                MenuItem::action_btn(
                    "Max Performance Upgrade",
                    act(TrainerAction::MaxUpgradeVeh),
                    ApplyMode::Action,
                    "Installs top engine, turbo, brakes, armor & LSC mods",
                    "Applies full performance upgrades to your active vehicle.",
                ),
                MenuItem::action_btn(
                    "Flip Upright",
                    act(TrainerAction::FlipVehUpright),
                    ApplyMode::Action,
                    "Sets rolled or stuck vehicles cleanly back on wheels",
                    "Zero damage recovery from bad landings.",
                ),
                MenuItem::action_btn(
                    "Warp Into Nearest Vehicle",
                    act(TrainerAction::WarpNearestVeh),
                    ApplyMode::Action,
                    "Instant driver-seat hijack of closest nearby car",
                    "Searches nearby traffic or parked cars automatically.",
                ),
                MenuItem::action_btn(
                    "Warp Into Last Spawned",
                    act(TrainerAction::WarpLastSpawnedVeh),
                    ApplyMode::Action,
                    "Teleports directly back into your last spawned ride",
                    "Great after walking away or dying during chaos.",
                ),
                MenuItem::action_btn(
                    "Delete Current Vehicle",
                    act(TrainerAction::DeleteCurrentVeh),
                    ApplyMode::Action,
                    "Cleanly removes the vehicle you are inside",
                    "Clears unwanted cars from tight spots.",
                ),
                MenuItem::divider("LIVE VEHICLE MODS"),
                MenuItem::toggle(
                    "Vehicle God Mode",
                    eng::is_loop(hook::LOOP_VEH_GOD),
                    act(TrainerAction::ToggleVehGod),
                    ApplyMode::LiveInstant,
                    "Indestructible hull, engine, tires & windows",
                    "Survive RPG blasts, head-on collisions, and police rams.",
                ),
                MenuItem::toggle(
                    "Auto-Repair",
                    eng::is_loop(hook::LOOP_VEH_AUTO_REPAIR),
                    act(TrainerAction::ToggleVehAutoRepair),
                    ApplyMode::LiveInstant,
                    "Continuously repairs scratches & dents on the fly",
                    "Keeps bodywork crisp while driving aggressively.",
                ),
                MenuItem::toggle(
                    "Auto-Clean",
                    eng::is_loop(hook::LOOP_AUTO_CLEAN),
                    act(TrainerAction::ToggleVehAutoClean),
                    ApplyMode::LiveInstant,
                    "Zero mud, dust, or road grime buildup",
                    "Keeps paint glossy in swamps and dirt roads.",
                ),
                MenuItem::toggle(
                    "Horn Boost (Nitro)",
                    eng::is_loop(hook::LOOP_VEH_HORN_BOOST),
                    act(TrainerAction::ToggleVehHornBoost),
                    ApplyMode::LiveInstant,
                    "Press Horn (E / L3) for instant rocket acceleration",
                    "Works on cars, bikes, trucks, and boats.",
                ),
                MenuItem::value(
                    "Power Multiplier",
                    format!("{:.1}x", pwr),
                    act(TrainerAction::CycleVehPowerMult),
                    ApplyMode::LiveInstant,
                    "Boosts engine torque & top speed (1.0x to 10.0x)",
                    "Applies smoothly on every tick while > 1.0x.",
                ),
                MenuItem::toggle(
                    "Flying Car",
                    eng::is_loop(hook::LOOP_VEH_FLY),
                    act(TrainerAction::ToggleVehFly),
                    ApplyMode::LiveInstant,
                    "Take off and steer any vehicle through the sky",
                    "Use standard driving + pitch controls to soar over Vice City.",
                ),
                MenuItem::toggle(
                    "Drive on Water",
                    eng::is_loop(hook::LOOP_VEH_DRIVE_ON_WATER),
                    act(TrainerAction::ToggleVehDriveWater),
                    ApplyMode::LiveInstant,
                    "Skim across oceans & rivers with zero sinking",
                    "Turns any car or bike into a high-speed hydroplane.",
                ),
                MenuItem::toggle(
                    "Car Jump",
                    eng::is_loop(hook::LOOP_VEH_CAR_JUMP),
                    act(TrainerAction::ToggleVehCarJump),
                    ApplyMode::LiveInstant,
                    "Tap Jump / Handbrake to bunny-hop over traffic",
                    "Hop barriers, police roadblocks, and oncoming trucks.",
                ),
                MenuItem::toggle(
                    "Super Brake",
                    eng::is_loop(hook::LOOP_VEH_SUPER_BRAKE),
                    act(TrainerAction::ToggleVehSuperBrake),
                    ApplyMode::LiveInstant,
                    "Stops on a dime from 200+ MPH",
                    "Instant deceleration when hitting brakes.",
                ),
                MenuItem::toggle(
                    "Sticky Tires (Super Grip)",
                    eng::is_loop(hook::LOOP_VEH_STICKY_TIRES),
                    act(TrainerAction::ToggleVehStickyTires),
                    ApplyMode::LiveInstant,
                    "Maximum cornering traction on wet or off-road surfaces",
                    "Eliminates spinouts during sharp high-speed turns.",
                ),
                MenuItem::toggle(
                    "Ramp Plow",
                    eng::is_loop(hook::LOOP_VEH_RAMP_PLOW),
                    act(TrainerAction::ToggleVehRampPlow),
                    ApplyMode::LiveInstant,
                    "Launches oncoming cars cleanly over your roof",
                    "Blast through downtown gridlock without slowing down.",
                ),
                MenuItem::toggle(
                    "Infinite Fuel",
                    eng::is_loop(hook::LOOP_VEH_INF_FUEL),
                    act(TrainerAction::ToggleVehInfFuel),
                    ApplyMode::LiveInstant,
                    "Gas tank stays permanently at 100%",
                    "Never stall out on long highway chases.",
                ),
                MenuItem::toggle(
                    "Rainbow Paint",
                    eng::is_loop(hook::LOOP_VEH_RAINBOW),
                    act(TrainerAction::ToggleVehRainbowPaint),
                    ApplyMode::LiveInstant,
                    "Smooth animated RGB paint cycle",
                    "Continuously shifts your vehicle's live body color.",
                ),
                MenuItem::toggle(
                    "Rainbow Neon",
                    eng::is_loop(hook::LOOP_VEH_RAINBOW_NEON),
                    act(TrainerAction::ToggleVehRainbowNeon),
                    ApplyMode::LiveInstant,
                    "Animated RGB neon underglow cycle",
                    "Best seen cruising Ocean Beach at night.",
                ),
                MenuItem::divider("PAINT, DOORS & SECURITY"),
                MenuItem::value(
                    "Primary Paint",
                    p1,
                    act(TrainerAction::CyclePrimaryPaint),
                    ApplyMode::LiveInstant,
                    "Apply custom primary RGB finish live",
                    "Click or press Left/Right to repaint instantly.",
                ),
                MenuItem::value(
                    "Secondary Paint",
                    p2,
                    act(TrainerAction::CycleSecondaryPaint),
                    ApplyMode::LiveInstant,
                    "Apply custom secondary trim RGB live",
                    "Matches accent stripes, roofs, and calipers.",
                ),
                MenuItem::value(
                    "Neon Underglow",
                    neon,
                    act(TrainerAction::CycleNeonColor),
                    ApplyMode::LiveInstant,
                    "Enables neon kit and applies chosen RGB glow",
                    "Instant underbody lighting for night drives.",
                ),
                MenuItem::action_btn(
                    "Toggle Engine On / Off",
                    act(TrainerAction::ToggleVehEngine),
                    ApplyMode::Action,
                    "Starts or kills engine immediately",
                    "Useful for stealth parking or quick restarts.",
                ),
                MenuItem::action_btn(
                    "Open All Doors",
                    act(TrainerAction::OpenAllDoors),
                    ApplyMode::Action,
                    "Pops doors, hood & trunk for inspection/photos",
                    "Works on all cars, SUVs, and trucks.",
                ),
                MenuItem::action_btn(
                    "Close All Doors",
                    act(TrainerAction::CloseAllDoors),
                    ApplyMode::Action,
                    "Shuts every door, hood & trunk cleanly",
                    "Instant tidy-up before driving off.",
                ),
                MenuItem::action_btn(
                    "Randomize License Plate",
                    act(TrainerAction::RandomizePlate),
                    ApplyMode::Action,
                    "Generates a fresh randomized Leonida plate",
                    "Updates physical rear plate text live.",
                ),
                MenuItem::action_btn(
                    "Bypass Immobilizer & Tracker",
                    act(TrainerAction::BypassImmobilizerTracker),
                    ApplyMode::Action,
                    "Disables keyless clone-key lock & GPS tracker",
                    "Steal and keep high-end security vehicles cleanly.",
                ),
            ]
        }

        SubmenuId::TrainerWeapons => {
            let dmg = WEP_DMG_MULTS[tr.wep_dmg_idx.min(WEP_DMG_MULTS.len() - 1)];
            let fg_name = eng::FUN_GUN_MODES[tr.fun_gun_idx.min(eng::FUN_GUN_MODES.len() - 1)];
            let cat_name = eng::WEAPON_CATEGORIES[tr.wep_cat_idx.min(eng::WEAPON_CATEGORIES.len() - 1)];
            let armory = collect_weapon_armory_entries();
            let filtered: Vec<&ArmoryWeaponEntry> = armory
                .iter()
                .filter(|w| cat_name == "All Weapons" || w.category.eq_ignore_ascii_case(cat_name))
                .collect();
            let wpn_photo_cnt = crate::veh_preview::mapped_weapon_count();

            let mut rows = vec![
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
                MenuItem::divider("COMBAT MODS"),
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
                    "One-Hit Kill",
                    eng::is_loop(hook::LOOP_ONE_HIT_KILL),
                    act(TrainerAction::ToggleOneHitKill),
                    ApplyMode::LiveInstant,
                    "Instant takedown on any target hit",
                    "Applies lethal multiplier to bullets and melee.",
                ),
                MenuItem::value(
                    "Damage Multiplier",
                    format!("{:.0}x", dmg),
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
                MenuItem::toggle(
                    "Never Degrade Weapons",
                    eng::is_loop(hook::LOOP_NO_WEP_DEGRADATION),
                    act(TrainerAction::ToggleNoWepDegrade),
                    ApplyMode::LiveInstant,
                    "Zero dirt, soot, rust, or jam wear",
                    "Keeps every firearm in pristine factory condition.",
                ),
                MenuItem::value(
                    "Fun Gun Mode",
                    fg_name,
                    act(TrainerAction::CycleFunGun),
                    ApplyMode::LiveInstant,
                    "21 crosshair bullet effects (Teleport, Magnet, Airstrike...)",
                    "Select any mode other than Off and shoot at any surface or target!",
                ),
                MenuItem::divider(&format!("QUICK ARSENAL ({})", filtered.len())),
                MenuItem::value(
                    "Weapon Category",
                    cat_name,
                    act(TrainerAction::CycleWeaponCat),
                    ApplyMode::LiveInstant,
                    "Filter GTA VI weapons by type (Pistols, SMGs, Rifles, Shotguns, Heavy, Melee)",
                    format!(
                        "Showing {} of {} weapons ({} armory photos ready).",
                        filtered.len(),
                        armory.len(),
                        wpn_photo_cnt
                    ),
                ),
            ];

            if !filtered.is_empty() {
                for w in filtered.iter().take(200) {
                    let detail = if !w.model_name.is_empty() {
                        format!("Category: {}  •  Model: {}", w.category, w.model_name)
                    } else {
                        format!("Category: {}  •  Hash: 0x{:08X}", w.category, w.hash32)
                    };
                    rows.push(MenuItem::action_btn(
                        &w.label,
                        act(TrainerAction::GiveWeapon(
                            w.hash32,
                            w.award_hash32,
                            w.ammo_award_hash32,
                        )),
                        ApplyMode::Action,
                        "Equips weapon in hand with full ammo — live photo from ttdb_ui.ttpf",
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
                    "Use Give All Weapons above or Refresh Catalog in-world.",
                ));
            }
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
                MenuItem::action_btn(
                    "Give All Weapons",
                    act(TrainerAction::GiveAllWeapons),
                    ApplyMode::Action,
                    "Grants complete multi-class firearm & melee arsenal with full ammo",
                    "Equips a full weapon wheel across every category cleanly.",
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
                MenuItem::divider(&format!("SELECT & EQUIP ({})", filtered.len())),
            ];

            if !filtered.is_empty() {
                for w in filtered.iter().take(220) {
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
            let locs = eng::locations();
            let cats = atlas_categories(&locs);
            let active_cat = cats
                .get(tr.atlas_cat_idx.min(cats.len().saturating_sub(1)))
                .map(String::as_str)
                .unwrap_or("All Regions");
            let bookmarks = eng::bookmarks();

            let mut rows = vec![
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
                MenuItem::toggle(
                    "Reveal Full Map (No Fog)",
                    tr.reveal_map,
                    act(TrainerAction::ToggleRevealFullMap),
                    ApplyMode::LiveInstant,
                    "Unlocks full Leonida pause map fog-of-war",
                    "Turn OFF to restore vanilla exploration fog.",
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
                    "Saved spots appear immediately below for 1-click return.",
                ),
            ];

            if !bookmarks.is_empty() {
                rows.push(MenuItem::divider(&format!("SAVED BOOKMARKS ({})", bookmarks.len())));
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

            let filtered_locs: Vec<(usize, &eng::LocationEntry)> = locs
                .iter()
                .enumerate()
                .filter(|(_, l)| {
                    active_cat == "All Regions" || l.category.eq_ignore_ascii_case(active_cat)
                })
                .collect();

            rows.push(MenuItem::divider(&format!(
                "WORLD ATLAS ({})",
                filtered_locs.len()
            )));
            rows.push(MenuItem::value(
                "Region Filter",
                active_cat,
                act(TrainerAction::CycleAtlasRegion),
                ApplyMode::LiveInstant,
                "Filter verified GTA VI landmarks by region",
                format!("{} total verified spots loaded from names.json.", locs.len()),
            ));
            for (orig_idx, loc) in filtered_locs.into_iter().take(200) {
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
            rows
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
            let wind_name = WIND_VALS[tr.wind_idx.min(WIND_VALS.len() - 1)].0;
            let ts_name = TIMESCALE_VALS[tr.timescale_idx.min(TIMESCALE_VALS.len() - 1)].0;
            let grav_name = GRAVITY_VALS[tr.gravity_idx.min(GRAVITY_VALS.len() - 1)].0;
            let sea_name = SEA_FLOOD_VALS[tr.sea_idx.min(SEA_FLOOD_VALS.len() - 1)].0;

            vec![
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
                MenuItem::divider("WEATHER & ATMOSPHERE"),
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
                MenuItem::value(
                    "Wind Speed",
                    wind_name,
                    act(TrainerAction::CycleWindSpeed),
                    ApplyMode::LiveInstant,
                    "Live wind physics from Calm to Hurricane (40 m/s)",
                    "Sways palm trees, rain sheets, and airborne debris.",
                ),
                MenuItem::divider("PHYSICS & POPULATION"),
                MenuItem::value(
                    "Game Speed (TimeScale)",
                    ts_name,
                    act(TrainerAction::CycleTimeScale),
                    ApplyMode::LiveInstant,
                    "Slow-mo action (0.25x) up to 2.00x turbo",
                    "Controls global simulation clock speed.",
                ),
                MenuItem::value(
                    "World Gravity",
                    grav_name,
                    act(TrainerAction::CycleGravity),
                    ApplyMode::LiveInstant,
                    "Normal, Moon, Low, Zero-G, or Heavy gravity",
                    "Affects vehicles, ragdolls, jumps, and explosions.",
                ),
                MenuItem::value(
                    "Sea Level Flood",
                    sea_name,
                    act(TrainerAction::CycleSeaFlood),
                    ApplyMode::LiveInstant,
                    "Raise Leonida water height up to +80m",
                    "Select Normal to drain the map back to vanilla sea level.",
                ),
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
                    "Freeze World",
                    eng::is_loop_ex(hook::LOOP_EX_FREEZE_WORLD),
                    act(TrainerAction::ToggleFreezeWorld),
                    ApplyMode::LiveInstant,
                    "Freezes nearby vehicles & NPCs in place",
                    "Ideal for cinematic action shots.",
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
            ]
        }

        SubmenuId::TrainerPeds => {
            let role_name = PED_ROLES[tr.ped_role_idx.min(PED_ROLES.len() - 1)];
            let filt_name = PED_FILTERS[tr.ped_filter_idx.min(PED_FILTERS.len() - 1)];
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
                MenuItem::divider("WORLD CHAOS"),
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
                MenuItem::divider(&format!("PED SPAWNER ({})", filtered.len())),
                MenuItem::value(
                    "Spawn Role",
                    role_name,
                    act(TrainerAction::CyclePedRole),
                    ApplyMode::LiveInstant,
                    "Choose Bodyguard, Neutral, or Hostile Attacker",
                    "Applied when spawning any ped from the catalog below.",
                ),
                MenuItem::value(
                    "Ped Filter",
                    filt_name,
                    act(TrainerAction::CyclePedFilter),
                    ApplyMode::LiveInstant,
                    "Filter live GTA VI ped pool by category",
                    format!("Showing {} of {} live ped models.", filtered.len(), all_peds.len()),
                ),
            ];

            if filtered.is_empty() {
                rows.push(MenuItem::status(
                    "Ped Pool Standby",
                    if st.attached { "SCANNING" } else { "IN-WORLD" },
                    st.attached,
                    "Auto-scans live ped models once loaded into world",
                    "Use Clone Self as Bodyguard above or Refresh Catalog in-world.",
                ));
            } else {
                for p in filtered.iter().take(180) {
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
            rows
        }

        SubmenuId::TrainerProtagSwap => {
            use eng::protag_swap as ps;
            let snap = ps::status_snapshot();
            let l_char = ps::character(0);
            let j_char = ps::character(1);

            let fmt_char = |c: &ps::Character, lead_st: usize| -> String {
                match lead_st {
                    ps::NO_LOOKS if c.key != 0 => format!("{} (no looks)", c.name),
                    ps::NOT_FOUND if c.key != 0 => format!("{} (missing)", c.name),
                    _ => c.name.to_owned(),
                }
            };
            let fmt_look = |c: &ps::Character, cur: usize, cnt: usize| -> String {
                if c.key == 0 {
                    "-".into()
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
                    "ACTIVE"
                }
            } else {
                "STANDBY"
            };

            vec![
                MenuItem::toggle(
                    "Protagonist Swap Mod",
                    snap.enabled,
                    act(TrainerAction::ToggleProtagSwapMod),
                    ApplyMode::LiveInstant,
                    "Master switch — OFF restores both leads to vanilla immediately",
                    "Merged alpha 1.4 engine w/ 450ms rapid-swap crash guard & zero F5 conflict.",
                ),
                MenuItem::divider("LUCIA"),
                MenuItem::value(
                    "Lucia Plays As",
                    fmt_char(l_char, snap.lucia_status),
                    act(TrainerAction::CycleProtagChar(0)),
                    ApplyMode::LiveInstant,
                    "Lucia, Vicki, Mandy, Bae-Luxe, or Roxy (debounced 450ms)",
                    "Scroll freely — waits 450ms after your last click before streaming look files.",
                ),
                MenuItem::value(
                    &look_label(l_char, "Lucia"),
                    fmt_look(l_char, snap.lucia_look, snap.lucia_look_count),
                    act(TrainerAction::CycleProtagLook(0)),
                    ApplyMode::LiveInstant,
                    "Cycles that character's built-in story outfits (0..N)",
                    "Picking an outfit turns Lucia's Wardrobe OFF so the game keeps this look.",
                ),
                MenuItem::toggle(
                    "Lucia's Wardrobe",
                    snap.lucia_wardrobe_on,
                    act(TrainerAction::ToggleProtagWardrobe(0)),
                    ApplyMode::LiveInstant,
                    "ON = in-game wardrobe/shops apply; OFF = keep outfit above",
                    "Save & load once after swapping character before using in-game wardrobe/armor.",
                ),
                MenuItem::divider("JASON"),
                MenuItem::value(
                    "Jason Plays As",
                    fmt_char(j_char, snap.jason_status),
                    act(TrainerAction::CycleProtagChar(1)),
                    ApplyMode::LiveInstant,
                    "Jason, Cal, Boobie Ike, Dre'Quan, Raul, or Brian Heder",
                    "Includes alpha 1.4 return-to-self body guard & deduplicated look streaming.",
                ),
                MenuItem::value(
                    &look_label(j_char, "Jason"),
                    fmt_look(j_char, snap.jason_look, snap.jason_look_count),
                    act(TrainerAction::CycleProtagLook(1)),
                    ApplyMode::LiveInstant,
                    "Cycles that character's built-in story outfits (0..N)",
                    "Picking an outfit turns Jason's Wardrobe OFF so the game keeps this look.",
                ),
                MenuItem::toggle(
                    "Jason's Wardrobe",
                    snap.jason_wardrobe_on,
                    act(TrainerAction::ToggleProtagWardrobe(1)),
                    ApplyMode::LiveInstant,
                    "ON = in-game wardrobe/shops apply; OFF = keep outfit above",
                    "Save & load once after swapping character before using in-game wardrobe/armor.",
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
                MenuItem::action_btn(
                    "Reset Both to Default",
                    act(TrainerAction::ResetProtagSwapDefaults),
                    ApplyMode::Action,
                    "Sets Lucia & Jason back to themselves cleanly",
                    "Saves defaults to Larp\\M0ModMenu\\trainer\\protagonist-swap.ini.",
                ),
                MenuItem::status(
                    "Built-In Swap Engine",
                    engine_badge,
                    snap.installed && !snap.external_dll_detected,
                    "Alpha 1.4 hooks merged directly into M0 Mod Menu",
                    snap.note,
                ),
            ]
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
                MenuItem::value(
                    "Click Action Mode",
                    mode_name,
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
                MenuItem::value(
                    "Species Category",
                    filt_name,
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
                    "Run M0-Mod-Menu-Setup.exe or open Engine & Hook Status -> Reload.",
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
                MenuItem::divider("MAINTENANCE"),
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
                MenuItem::action_btn(
                    "Reset All Cheats to Vanilla",
                    act(TrainerAction::ResetAllVanilla),
                    ApplyMode::Action,
                    "Turns off every loop and restores stock physics",
                    "Cleanly resets player, vehicle, weapon, and world overrides.",
                ),
            ]
        }

        _ => Vec::new(),
    }
}

fn step_idx(cur: usize, len: usize, delta: i32) -> usize {
    if len == 0 {
        return 0;
    }
    let d = if delta == 0 { 1 } else { delta };
    (cur as i32 + d).rem_euclid(len as i32) as usize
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
            | HulkGroundSlam
            | MaxAllPlayerStats
            | AddCash(_)
            | RemoveCash(_)
            | SetCashZero
            | RefreshCashBalances
            | SpawnVehicle(_)
            | RefreshCatalogs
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
            | GiveAllWeapons
            | RefillAllAmmo
            | RemoveAllWeapons
            | GiveWeapon(_, _, _)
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
            | ReloadTrainerFiles
            | FixWorldPrompts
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
            eng::reset_all_to_vanilla();
            tr.wanted_level = 0;
            tr.player_scale_idx = 2;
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
            return Some(("Reset all trainer cheats to vanilla".into(), true));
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
                    "$2B Cash Cap Unlock {}",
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
            tr.veh_class_idx = step_idx(tr.veh_class_idx, eng::VEHICLE_CLASSES.len(), delta);
        }
        SpawnVehicle(hash64) => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(MainThreadCmd::SpawnVehicleHash64 {
                hash64,
                keep_prev: tr.veh_keep_prev,
                warp_inside: tr.veh_warp_in,
            });
            return Some(("Spawning vehicle...".into(), true));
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
            return Some(("Warped into nearest vehicle".into(), true));
        }
        WarpLastSpawnedVeh => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(MainThreadCmd::WarpIntoLastSpawnedVehicle);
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
            eng::enqueue(MainThreadCmd::SetVehiclePrimaryRgbNative(rgb));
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
        OpenAllDoors => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(MainThreadCmd::VehicleDoors {
                mode: 1,
                door_idx: -1,
            });
            return Some(("Opened all doors".into(), true));
        }
        CloseAllDoors => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            eng::enqueue(MainThreadCmd::VehicleDoors {
                mode: 2,
                door_idx: -1,
            });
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
            eng::enqueue(MainThreadCmd::BypassCurrentOrNearestVehCloneKey);
            eng::enqueue(MainThreadCmd::DisableCurrentOrNearestVehTracker);
            return Some(("Bypassed vehicle immobilizer & GPS tracker".into(), true));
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
        CycleWeaponCat => {
            tr.wep_cat_idx = step_idx(tr.wep_cat_idx, eng::WEAPON_CATEGORIES.len(), delta);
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
            eng::enqueue(MainThreadCmd::InstantRefillWeaponAmmo);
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
                return Some((format!("Warped -> {}", b.name), true));
            }
        }
        CycleAtlasRegion => {
            let cats = atlas_categories(&eng::locations());
            tr.atlas_cat_idx = step_idx(tr.atlas_cat_idx, cats.len(), delta);
        }
        TeleportLocation(idx) => {
            if let Some(w) = require_attached_or_warn() {
                return Some(w);
            }
            let locs = eng::locations();
            if let Some(loc) = locs.get(idx) {
                eng::enqueue(MainThreadCmd::TeleportSafe([loc.x, loc.y, loc.z]));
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

        // --- Built-In Protagonist Swap ---
        ToggleProtagSwapMod => {
            let now_on = eng::protag_swap::restore();
            eng::protag_swap::set_enabled(now_on);
            return Some((
                format!("Protagonist Swap {}", if now_on { "ON" } else { "OFF (Vanilla)" }),
                true,
            ));
        }
        CycleProtagChar(lead) => {
            let who = eng::protag_swap::cycle_character(lead, delta);
            let lead_name = if lead == 0 { "Lucia" } else { "Jason" };
            return Some((format!("{lead_name} -> {who} (applying in 0.45s)"), true));
        }
        CycleProtagLook(lead) => {
            if let Some((idx, cnt)) = eng::protag_swap::cycle_look(lead, delta) {
                let c = eng::protag_swap::character(lead);
                let label = if cnt > 0 {
                    format!("{} outfit -> {idx}/{}", c.name, cnt - 1)
                } else {
                    format!("{} outfit -> {idx}", c.name)
                };
                return Some((label, true));
            }
            return Some(("Pick a side character first to cycle outfits".into(), false));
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
            return Some((
                format!("Swap Places {}", if on { "ON (No Doubles)" } else { "OFF" }),
                true,
            ));
        }
        ResetProtagSwapDefaults => {
            eng::protag_swap::reset_both_to_default();
            return Some(("Reset Lucia & Jason to default protagonists".into(), true));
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
    }
    None
}
