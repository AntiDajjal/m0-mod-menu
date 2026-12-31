//! Weapon loadouts: ready-made kits and 3 loadouts you build yourself.
//!
//! Ideas borrowed (re-written in Rust for M0, no code copied):
//! - VISE, MIT License, Copyright (c) 2026 letilav0 (https://github.com/letilav0/VISE):
//!   one-press weapon loadout presets.
//! - Kerosene, MIT License, Copyright (c) 2026 ACDevkit and the Kerosene contributors
//!   (https://github.com/ACDevkit/Kerosene): the carry rule (2 long guns, 2 handguns, 1 melee,
//!   1 throwable) and the in-game-checked weapon hashes the ready-made kits below are built from.
//!
//! File (in `M0ModMenu\trainer\`):
//! - `MyLoadouts.ini`: `loadout1=` .. `loadout3=`, six hex weapon hashes each (`0` = empty place).

use std::path::PathBuf;
use std::sync::Mutex;

pub const MY_LOADOUT_COUNT: usize = 3;
pub const LOADOUT_PLACES: usize = 6;

/// What fits in each of the six places a GTA VI character carries weapons in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaceKind {
    LongGun,
    Handgun,
    Melee,
    Throwable,
}

pub const PLACE_KINDS: [PlaceKind; LOADOUT_PLACES] = [
    PlaceKind::LongGun,
    PlaceKind::LongGun,
    PlaceKind::Handgun,
    PlaceKind::Handgun,
    PlaceKind::Melee,
    PlaceKind::Throwable,
];

pub const PLACE_NAMES: [&str; LOADOUT_PLACES] = [
    "Long Gun 1",
    "Long Gun 2",
    "Handgun 1",
    "Handgun 2",
    "Melee",
    "Throwable",
];

pub struct ReadyKit {
    pub name: &'static str,
    pub blurb: &'static str,
    /// Same order as `PLACE_KINDS`.
    pub weapons: [u32; LOADOUT_PLACES],
    /// Silencers are fitted once the weapons are in.
    pub silenced: bool,
}

/// Ready-made kits. Every hash is in M0's `names.json`, and each kit keeps the carry rule, so
/// nothing gets swapped out or dropped when it's handed out.
pub const READY_KITS: [ReadyKit; 8] = [
    ReadyKit {
        name: "Street Kit",
        blurb: "Close-range: SMG, shotgun, 2 pistols, machete, Molotov.",
        weapons: [
            0x9B87_7501, // Vom Feuer VF5
            0x2E40_179C, // Girardi AZ1200
            0x5875_B5DC, // Klose K17
            0xA96D_4140, // Scorpio Akulus
            0xED6E_6008, // Machete
            0x517A_B3F0, // Molotov
        ],
        silenced: false,
    },
    ReadyKit {
        name: "Assault Kit",
        blurb: "All-rounder: 2 assault rifles, 2 pistols, combat knife, frag grenade.",
        weapons: [
            0x298D_4E30, // Duke 556
            0x5DD5_E66D, // Kozlov KZ-59
            0x5875_B5DC, // Klose K17
            0x40C2_BFB8, // Wortham WCR1
            0x4969_611C, // Combat Knife
            0xC24E_18BF, // Frag Grenade
        ],
        silenced: false,
    },
    ReadyKit {
        name: "Marksman Kit",
        blurb: "Long range: sniper, rifle, 2 pistols, hunting knife, flash grenade.",
        weapons: [
            0xF6F0_83A9, // Fairview FF-50
            0xACBF_3E81, // Hillinger M306
            0x5875_B5DC, // Klose K17
            0xA96D_4140, // Scorpio Akulus
            0x6B99_2EEE, // Hunting Knife
            0x82AC_E2D4, // Flash Grenade
        ],
        silenced: false,
    },
    ReadyKit {
        name: "Heavy Kit",
        blurb: "Big guns: machine gun, rocket launcher, 2 pistols, sledgehammer, sticky bomb.",
        weapons: [
            0xD188_2243, // AdB M350
            0x1FEF_3CBD, // Hauners H-AT
            0x5875_B5DC, // Klose K17
            0x40C2_BFB8, // Wortham WCR1
            0x027D_F103, // Sledgehammer
            0x25EA_E03C, // Sticky Bomb
        ],
        silenced: false,
    },
    ReadyKit {
        name: "Stealth Kit (silenced)",
        blurb: "Quiet work: silenced SMG, rifle and 2 pistols, combat knife, flash grenade.",
        weapons: [
            0x9B87_7501, // Vom Feuer VF5
            0x298D_4E30, // Duke 556
            0x5875_B5DC, // Klose K17
            0x362C_337E, // Girardi ES9
            0x4969_611C, // Combat Knife
            0x82AC_E2D4, // Flash Grenade
        ],
        silenced: true,
    },
    ReadyKit {
        name: "Hunter Kit",
        blurb: "Countryside: hunting rifle, scoped rifle, revolver, pistol, hunting knife, Molotov.",
        weapons: [
            0x13A8_DC79, // Fortune & Son Laird 350
            0x7708_0F3E, // Wortham W-14
            0xA96D_4140, // Scorpio Akulus
            0x6370_1876, // Duke 1922
            0x6B99_2EEE, // Hunting Knife
            0x517A_B3F0, // Molotov
        ],
        silenced: false,
    },
    ReadyKit {
        name: "Gangster Kit",
        blurb: "Street crew: machine pistol, sawn-off style double barrel, 2 pistols, machete, Molotov.",
        weapons: [
            0x241C_85A2, // Wortham W-10
            0x6EE1_85AC, // Mason & Keen Longshot
            0xA0F6_D6A7, // Scorpio Nipper .38
            0x362C_337E, // Girardi ES9
            0xED6E_6008, // Machete
            0x517A_B3F0, // Molotov
        ],
        silenced: false,
    },
    ReadyKit {
        name: "Cop Kit",
        blurb: "Patrol gear: carbine, pump shotgun, 2 pistols, baton, flash grenade.",
        weapons: [
            0xE685_E32F, // Hawk & Little Mediator
            0xF238_661C, // Fortune & Son Moreland 850
            0x6370_1876, // Duke 1922
            0x5875_B5DC, // Klose K17
            0x3043_58ED, // Baton
            0x82AC_E2D4, // Flash Grenade
        ],
        silenced: false,
    },
];

/// The silenced kit (used by the quick shortcut "Equip the Stealth Kit").
pub const STEALTH_KIT: usize = 4;

struct Lists {
    loaded: bool,
    loadouts: [[u32; LOADOUT_PLACES]; MY_LOADOUT_COUNT],
}

static LISTS: Mutex<Lists> = Mutex::new(Lists {
    loaded: false,
    loadouts: [[0; LOADOUT_PLACES]; MY_LOADOUT_COUNT],
});

fn loadouts_path() -> PathBuf {
    crate::config::resolve_stuff_dir().join("MyLoadouts.ini")
}

fn with_lists<R>(f: impl FnOnce(&mut Lists) -> R) -> R {
    let mut g = LISTS.lock().unwrap_or_else(|e| e.into_inner());
    if !g.loaded {
        g.loaded = true;
        if let Ok(text) = std::fs::read_to_string(loadouts_path()) {
            g.loadouts = parse_loadouts(&text);
        }
    }
    f(&mut g)
}

fn save_loadouts(l: &Lists) -> Result<(), String> {
    let path = loadouts_path();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let data = render_loadouts(&l.loadouts);
    let tmp = path.with_extension("ini.tmp");
    if std::fs::write(&tmp, &data).is_ok() && std::fs::rename(&tmp, &path).is_ok() {
        return Ok(());
    }
    let _ = std::fs::remove_file(&tmp);
    std::fs::write(&path, data).map_err(|e| format!("Couldn't save MyLoadouts.ini: {e}"))
}

// ---- Weapon loadouts -----------------------------------------------------------------------

pub fn my_loadout(idx: usize) -> [u32; LOADOUT_PLACES] {
    with_lists(|l| l.loadouts[idx.min(MY_LOADOUT_COUNT - 1)])
}

pub fn set_my_loadout_place(idx: usize, place: usize, hash32: u32) -> Result<(), String> {
    if place >= LOADOUT_PLACES {
        return Err("No such place".into());
    }
    with_lists(|l| {
        l.loadouts[idx.min(MY_LOADOUT_COUNT - 1)][place] = hash32;
        save_loadouts(l)
    })
}

pub fn set_my_loadout(idx: usize, weapons: [u32; LOADOUT_PLACES]) -> Result<(), String> {
    with_lists(|l| {
        l.loadouts[idx.min(MY_LOADOUT_COUNT - 1)] = weapons;
        save_loadouts(l)
    })
}

pub fn parse_loadouts(text: &str) -> [[u32; LOADOUT_PLACES]; MY_LOADOUT_COUNT] {
    let mut out = [[0u32; LOADOUT_PLACES]; MY_LOADOUT_COUNT];
    for raw in text.lines() {
        let line = raw.trim();
        let Some((key, val)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim().to_ascii_lowercase();
        let Some(num) = key.strip_prefix("loadout") else {
            continue;
        };
        let Ok(n) = num.trim().parse::<usize>() else {
            continue;
        };
        if n == 0 || n > MY_LOADOUT_COUNT {
            continue;
        }
        for (place, part) in val.split(',').take(LOADOUT_PLACES).enumerate() {
            let p = part.trim();
            let hex = p
                .strip_prefix("0x")
                .or_else(|| p.strip_prefix("0X"))
                .unwrap_or(p);
            out[n - 1][place] = u32::from_str_radix(hex, 16).unwrap_or(0);
        }
    }
    out
}

pub fn render_loadouts(loadouts: &[[u32; LOADOUT_PLACES]; MY_LOADOUT_COUNT]) -> String {
    let mut out = String::from(
        "; M0 My Loadouts: 6 places each (long gun 1, long gun 2, handgun 1, handgun 2, melee,\n\
         ; throwable), as hex weapon hashes. 0 = empty. Safe to edit while the game is closed.\n",
    );
    for (i, lo) in loadouts.iter().enumerate() {
        let parts: Vec<String> = lo.iter().map(|h| format!("{h:08X}")).collect();
        out.push_str(&format!("loadout{}={}\n", i + 1, parts.join(",")));
    }
    out
}

/// Not something a character carries: animal attacks, vehicle guns, balls, tools.
pub fn is_carryable_weapon_name(name: &str) -> bool {
    const NOT_CARRIED: &[&str] = &[
        "bite", "maul", "kick", "attack", "venom", "antler", "unarmed", "ball", "spray",
        "turret", "missile", "rocket", "cannon", "metal detector", "thrown item", "disc",
        "easter egg", "manure", "gas can",
    ];
    let lo = name.to_ascii_lowercase();
    !lo.is_empty() && !NOT_CARRIED.iter().any(|k| lo.contains(k))
}

pub fn is_throwable_name(name: &str) -> bool {
    let lo = name.to_ascii_lowercase();
    ["grenade", "molotov", "bomb", "mine"]
        .iter()
        .any(|k| lo.contains(k))
        && !lo.contains("launcher")
}

/// Whether a weapon (by M0 armory category + name) belongs in a place of this kind.
pub fn place_accepts(kind: PlaceKind, category: &str, name: &str) -> bool {
    if !is_carryable_weapon_name(name) {
        return false;
    }
    let throwable = is_throwable_name(name);
    match kind {
        PlaceKind::Throwable => throwable,
        PlaceKind::Melee => !throwable && category == "Melee",
        PlaceKind::Handgun => !throwable && category == "Pistols & Sidearms",
        PlaceKind::LongGun => {
            !throwable
                && matches!(
                    category,
                    "SMGs" | "Rifles & Snipers" | "Shotguns" | "Heavy & Throwables"
                )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loadouts_round_trip() {
        let mut lo = [[0u32; LOADOUT_PLACES]; MY_LOADOUT_COUNT];
        lo[0] = READY_KITS[1].weapons;
        lo[2][4] = 0x4969_611C;
        let back = parse_loadouts(&render_loadouts(&lo));
        assert_eq!(back, lo);
        assert_eq!(parse_loadouts("loadout9=1,2\nloadout0=3\n"), [[0; 6]; 3]);
    }

    #[test]
    fn kits_keep_the_carry_rule() {
        for kit in &READY_KITS {
            assert!(kit.weapons.iter().all(|&h| h != 0), "{}", kit.name);
            assert!(is_throwable_name(match kit.weapons[5] {
                0x517A_B3F0 => "Molotov",
                0xC24E_18BF => "Frag Grenade",
                0x82AC_E2D4 => "Flash Grenade",
                0x25EA_E03C => "Sticky Bomb",
                _ => "",
            }), "{}", kit.name);
        }
    }

    #[test]
    fn one_silenced_kit() {
        assert_eq!(READY_KITS.iter().filter(|k| k.silenced).count(), 1);
        assert!(READY_KITS[STEALTH_KIT].silenced);
    }

    #[test]
    fn places_sort_weapons() {
        assert!(place_accepts(PlaceKind::Handgun, "Pistols & Sidearms", "Klose K17"));
        assert!(place_accepts(PlaceKind::LongGun, "Heavy & Throwables", "Hauners H-AT"));
        assert!(!place_accepts(PlaceKind::LongGun, "Heavy & Throwables", "Frag Grenade"));
        assert!(place_accepts(PlaceKind::Throwable, "Heavy & Throwables", "Sticky Bomb"));
        assert!(place_accepts(PlaceKind::Melee, "Melee", "Machete"));
        assert!(!place_accepts(PlaceKind::Melee, "Melee", "Shark Bite"));
        assert!(!place_accepts(PlaceKind::LongGun, "Heavy & Throwables", "Tank Cannon"));
    }
}
