//! M0 Trainer Settings Presets & Auto-Load on Launch (`M0ModMenu\trainer\Presets\`).
//!
//! Lets players save up to 5 full Trainer Settings presets (all Player, Vehicle, Weapon, World,
//! Wardrobe, Full Body Clothes, and Physique toggles/multipliers) into `Presets\slot_1.json..slot_5.json`
//! and optionally choose any slot to **Auto-Load on Game Launch** once the player enters the live
//! GTA VI world — eliminating manually re-toggling 7+ options every launch!

use std::path::{Path, PathBuf};

use crate::hook::{
    LOOP_AIMBOT, LOOP_ANTI_GRAV_TRAFFIC, LOOP_AUTO_CLEAN, LOOP_BULLETPROOF_IN_VEH,
    LOOP_DAMAGE_MULT, LOOP_DRUNK_MODE, LOOP_EX_AUTO_SOBER_GUARD, LOOP_EX_AUTO_TP_WAYPOINT,
    LOOP_EX_BREATHE_FIRE, LOOP_EX_BURKA_MODE, LOOP_EX_CAR_LAUNCH_GUN, LOOP_EX_DISABLE_CLONE_KEY,
    LOOP_EX_DISABLE_NPCS, LOOP_EX_DISABLE_TRACKER, LOOP_EX_DISABLE_TRAFFIC,
    LOOP_EX_DISABLE_VEH_CAM_AUTOCENTER, LOOP_EX_EAGLE_EYE, LOOP_EX_FORCEFIELD,
    LOOP_EX_GHOST_RIDER, LOOP_EX_GRAPPLE_PULL, LOOP_EX_GRAVITY_GUN, LOOP_EX_HULK_SLAM,
    LOOP_EX_LOCK_GROOMING, LOOP_EX_LOCK_PHYSIQUE, LOOP_EX_MAYHEM_TRAFFIC,
    LOOP_EX_NO_CINEMATIC_SLOWMO,
    LOOP_EX_NO_HIT_REACTIONS, LOOP_EX_NO_OPEN_CARRY_PANIC, LOOP_EX_PLAYER_SCALE,
    LOOP_EX_SIX_STAR_LOCK, LOOP_EX_STREET_VOCAL_CHAOS, LOOP_EX_SUPER_HOT, LOOP_EX_SUPER_PUNCH,
    LOOP_EX_TELEKINESIS, LOOP_EX_TRANQ_ROUNDS, LOOP_EX_TRIGGERBOT, LOOP_EX_TRIP_ACID,
    LOOP_EX_TRIP_BATH_SALTS, LOOP_EX_TRIP_LEAN, LOOP_EX_UNLOCK_CASH_CAPS, LOOP_EX_VEH_SLAM_STANCE,
    LOOP_EX_VEH_SLIPSTREAM, LOOP_EX_VEH_TOW_MAGNET, LOOP_EX_ZOMBIE_MODE, LOOP_EXPLOSIVE_AMMO,
    LOOP_EXPLOSIVE_MELEE, LOOP_FIRE_AMMO, LOOP_FUN_GUN, LOOP_IGNORED_BY_ALL, LOOP_INF_AMMO,
    LOOP_INF_CORES_SPECIAL, LOOP_INF_STAMINA, LOOP_INVISIBLE, LOOP_JUMP_AROUND, LOOP_NEVER_DROWN,
    LOOP_NEVER_WANTED, LOOP_NO_RAGDOLL, LOOP_NO_RELOAD, LOOP_NO_WEP_DEGRADATION, LOOP_NO_WITNESSES,
    LOOP_ONE_HIT_KILL, LOOP_ONE_SHOT_NPCS, LOOP_PED_RIOT, LOOP_PLAYER_GOD, LOOP_RAINBOW_TRAFFIC,
    LOOP_SEATBELT, LOOP_SUPER_JUMP, LOOP_SUPER_RUN, LOOP_SUPER_SWIM, LOOP_VEH_AUTO_FLIP,
    LOOP_VEH_AUTO_REPAIR, LOOP_VEH_CAR_JUMP, LOOP_VEH_DRIVE_ON_WATER, LOOP_VEH_FLY, LOOP_VEH_GOD,
    LOOP_VEH_HORN_BOOST, LOOP_VEH_INF_FUEL, LOOP_VEH_INVISIBLE, LOOP_VEH_POWER, LOOP_VEH_RAINBOW,
    LOOP_VEH_RAINBOW_NEON, LOOP_VEH_RAMP_PLOW, LOOP_VEH_STICKY_TIRES, LOOP_VEH_SUPER_BRAKE,
    LOOP_VEH_SUPER_DOWNFORCE, LOOP_VEH_WEAPONS,
};
use crate::names::{JsonParser, JsonValue};

/// Number of persistent Trainer Settings preset slots (`1..=5`).
pub const TRAINER_PRESET_SLOTS: usize = 5;

/// Safe, launch-persistable `LOOP_*` bitmask (strictly excludes ephemeral/camera-locking modes
/// like FreeCam/NoClip, Spooner Mode/Attach, Bodyguard Follow, Meteor Shower, and Black Hole).
pub const PERSISTABLE_LOOP_MASK: u64 = LOOP_PLAYER_GOD
    | LOOP_NEVER_WANTED
    | LOOP_VEH_AUTO_REPAIR
    | LOOP_VEH_GOD
    | LOOP_VEH_RAINBOW
    | LOOP_EXPLOSIVE_AMMO
    | LOOP_FIRE_AMMO
    | LOOP_EXPLOSIVE_MELEE
    | LOOP_SUPER_JUMP
    | LOOP_NO_RAGDOLL
    | LOOP_SUPER_RUN
    | LOOP_VEH_HORN_BOOST
    | LOOP_VEH_FLY
    | LOOP_AUTO_CLEAN
    | LOOP_JUMP_AROUND
    | LOOP_INVISIBLE
    | LOOP_SEATBELT
    | LOOP_IGNORED_BY_ALL
    | LOOP_INF_AMMO
    | LOOP_NO_RELOAD
    | LOOP_ONE_HIT_KILL
    | LOOP_DAMAGE_MULT
    | LOOP_INF_STAMINA
    | LOOP_VEH_WEAPONS
    | LOOP_VEH_POWER
    | LOOP_FUN_GUN
    | LOOP_INF_CORES_SPECIAL
    | LOOP_VEH_INF_FUEL
    | LOOP_NO_WITNESSES
    | LOOP_ONE_SHOT_NPCS
    | LOOP_NO_WEP_DEGRADATION
    | LOOP_NEVER_DROWN
    | LOOP_BULLETPROOF_IN_VEH
    | LOOP_VEH_CAR_JUMP
    | LOOP_VEH_SUPER_BRAKE
    | LOOP_VEH_STICKY_TIRES
    | LOOP_VEH_RAINBOW_NEON
    | LOOP_VEH_AUTO_FLIP
    | LOOP_VEH_INVISIBLE
    | LOOP_PED_RIOT
    | LOOP_VEH_DRIVE_ON_WATER
    | LOOP_VEH_SUPER_DOWNFORCE
    | LOOP_VEH_RAMP_PLOW
    | LOOP_AIMBOT
    | LOOP_DRUNK_MODE
    | LOOP_SUPER_SWIM
    | LOOP_ANTI_GRAV_TRAFFIC
    | LOOP_RAINBOW_TRAFFIC;

/// Safe, launch-persistable `LOOP_EX_*` bitmask (strictly excludes Freeze World, Detached Cam,
/// Carry Ped, Animal Ride, Parachute/Scuba/Bird Flight, Permanent Skin, and Strip World NPCs).
pub const PERSISTABLE_LOOP_EX_MASK: u64 = LOOP_EX_BREATHE_FIRE
    | LOOP_EX_GHOST_RIDER
    | LOOP_EX_FORCEFIELD
    | LOOP_EX_EAGLE_EYE
    | LOOP_EX_VEH_TOW_MAGNET
    | LOOP_EX_VEH_SLAM_STANCE
    | LOOP_EX_TRIGGERBOT
    | LOOP_EX_TRANQ_ROUNDS
    | LOOP_EX_VEH_SLIPSTREAM
    | LOOP_EX_NO_OPEN_CARRY_PANIC
    | LOOP_EX_SIX_STAR_LOCK
    | LOOP_EX_PLAYER_SCALE
    | LOOP_EX_MAYHEM_TRAFFIC
    | LOOP_EX_HULK_SLAM
    | LOOP_EX_GRAPPLE_PULL
    | LOOP_EX_DISABLE_NPCS
    | LOOP_EX_DISABLE_TRAFFIC
    | LOOP_EX_LOCK_PHYSIQUE
    | LOOP_EX_AUTO_TP_WAYPOINT
    | LOOP_EX_GRAVITY_GUN
    | LOOP_EX_CAR_LAUNCH_GUN
    | LOOP_EX_ZOMBIE_MODE
    | LOOP_EX_DISABLE_CLONE_KEY
    | LOOP_EX_DISABLE_TRACKER
    | LOOP_EX_NO_HIT_REACTIONS
    | LOOP_EX_NO_CINEMATIC_SLOWMO
    | LOOP_EX_DISABLE_VEH_CAM_AUTOCENTER
    | LOOP_EX_UNLOCK_CASH_CAPS
    | LOOP_EX_SUPER_PUNCH
    | LOOP_EX_TELEKINESIS
    | LOOP_EX_SUPER_HOT
    | LOOP_EX_TRIP_ACID
    | LOOP_EX_TRIP_LEAN
    | LOOP_EX_TRIP_BATH_SALTS
    | LOOP_EX_STREET_VOCAL_CHAOS
    | LOOP_EX_AUTO_SOBER_GUARD
    | LOOP_EX_BURKA_MODE
    | LOOP_EX_LOCK_GROOMING;

/// Full persistent snapshot of M0 Trainer settings saved to `Presets\slot_N.json`.
#[derive(Clone, Debug, PartialEq)]
pub struct TrainerPreset {
    pub schema_version: u32,
    pub name: String,
    pub loop_mask: u64,
    pub loop_mask_ex: u64,
    pub player_scale_idx: usize,
    pub veh_power_idx: usize,
    pub wep_dmg_idx: usize,
    pub fun_gun_idx: usize,
    pub veh_warp_in: bool,
    pub veh_keep_prev: bool,
    pub veh_disable_alarm: bool,
    /// Vehicle Spawner paint choice codes (`0` = Factory, see `crate::SPAWN_PAINT_COLORS`).
    pub spawn_paint_primary_idx: usize,
    pub spawn_paint_secondary_idx: usize,
    pub veh_ghost_preview: bool,
    pub veh_ice_drift: bool,
    pub reveal_map: bool,
    pub clock_hour: i32,
    pub freeze_clock: bool,
    pub weather_idx: usize,
    pub weather_lock: bool,
    pub sky_idx: usize,
    pub wind_idx: usize,
    pub timescale_idx: usize,
    pub gravity_idx: usize,
    pub sea_idx: usize,
    pub rainbo_traffic: bool,
    pub rainbo_peds_on: bool,
    pub rainbo_outfits_on: bool,
    pub rainbo_sky_on: bool,
    pub rainbo_colors_on: bool,
    pub burka_style: u8,
    pub burka_scope: u8,
    pub wardrobe_gender_idx: usize,
    pub wardrobe_live_preview: bool,
    pub wardrobe_smart_fit: bool,
    pub wardrobe_jacket_layer: bool,
    pub body_fat: f32,
    pub body_muscle: f32,
    pub body_muscle_def: f32,
    pub body_height_cm: u16,
    pub body_scale: f32,
    pub body_morphs: Vec<(u32, f32)>,
}

impl Default for TrainerPreset {
    fn default() -> Self {
        Self {
            schema_version: 1,
            name: "Trainer Preset".into(),
            loop_mask: 0,
            loop_mask_ex: 0,
            player_scale_idx: 2, // 1.00x
            veh_power_idx: 0,    // 1.0x
            wep_dmg_idx: 0,      // 1.0x
            fun_gun_idx: 0,      // Off
            veh_warp_in: true,
            veh_keep_prev: true,
            veh_disable_alarm: true,
            spawn_paint_primary_idx: 0,
            spawn_paint_secondary_idx: 0,
            veh_ghost_preview: false,
            veh_ice_drift: false,
            reveal_map: false,
            clock_hour: 12,
            freeze_clock: false,
            weather_idx: 0,
            weather_lock: false,
            sky_idx: 0,
            wind_idx: 0,
            timescale_idx: 0,
            gravity_idx: 0,
            sea_idx: 0,
            rainbo_traffic: false,
            rainbo_peds_on: false,
            rainbo_outfits_on: false,
            rainbo_sky_on: false,
            rainbo_colors_on: false,
            burka_style: 0,
            burka_scope: 0,
            wardrobe_gender_idx: 0,
            wardrobe_live_preview: false,
            wardrobe_smart_fit: true,
            wardrobe_jacket_layer: true,
            body_fat: 0.0,
            body_muscle: 0.0,
            body_muscle_def: 0.0,
            body_height_cm: 180,
            body_scale: 1.0,
            body_morphs: Vec::new(),
        }
    }
}

/// Compact summary for UI slot rows (`Load Preset Slot #1` -> `"11 ON • God, Never Wanted..."`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrainerPresetSummary {
    pub name: String,
    pub active_count: usize,
    pub preview: String,
}

impl TrainerPreset {
    /// Returns a sanitized copy with non-persistable boot traps masked off and numeric bounds clamped.
    pub fn sanitized(&self) -> Self {
        let mut out = self.clone();
        out.schema_version = 1;
        out.loop_mask &= PERSISTABLE_LOOP_MASK;
        out.loop_mask_ex &= PERSISTABLE_LOOP_EX_MASK;
        out.clock_hour = out.clock_hour.rem_euclid(24);
        out.spawn_paint_primary_idx = out.spawn_paint_primary_idx.min(crate::SPAWN_PAINT_CHOICES - 1);
        out.spawn_paint_secondary_idx =
            out.spawn_paint_secondary_idx.min(crate::SPAWN_PAINT_CHOICES - 1);
        out.burka_style %= crate::wardrobe::BURKA_STYLE_COUNT;
        out.burka_scope %= crate::wardrobe::BURKA_SCOPE_COUNT;
        out.body_fat = if out.body_fat.is_finite() {
            out.body_fat.clamp(-1.5, 2.0)
        } else {
            0.0
        };
        out.body_muscle = if out.body_muscle.is_finite() {
            out.body_muscle.clamp(-1.0, 2.0)
        } else {
            0.0
        };
        out.body_muscle_def = if out.body_muscle_def.is_finite() {
            out.body_muscle_def.clamp(0.0, 1.5)
        } else {
            0.0
        };
        out.body_height_cm = out.body_height_cm.clamp(120, 240);
        out.body_scale = if out.body_scale.is_finite() {
            out.body_scale.clamp(0.35, 3.0)
        } else {
            1.0
        };
        out.body_morphs
            .retain(|&(h, v)| h != 0 && v.is_finite() && v.abs() >= 0.005);
        for (_, v) in &mut out.body_morphs {
            *v = v.clamp(-2.0, 2.5);
        }
        out
    }

    /// Counts how many active toggles & non-default trainer overrides this preset enables.
    pub fn active_toggle_count(&self) -> usize {
        let s = self.sanitized();
        let mut n = (s.loop_mask.count_ones() + s.loop_mask_ex.count_ones()) as usize;
        if s.reveal_map {
            n += 1;
        }
        if s.freeze_clock {
            n += 1;
        }
        if s.weather_lock {
            n += 1;
        }
        if s.sky_idx != 0 {
            n += 1;
        }
        if s.wind_idx != 0 {
            n += 1;
        }
        if s.timescale_idx != 0 {
            n += 1;
        }
        if s.gravity_idx != 0 {
            n += 1;
        }
        if s.sea_idx != 0 {
            n += 1;
        }
        if s.veh_ice_drift {
            n += 1;
        }
        if s.rainbo_traffic {
            n += 1;
        }
        if s.rainbo_peds_on {
            n += 1;
        }
        if s.rainbo_outfits_on {
            n += 1;
        }
        if s.rainbo_sky_on {
            n += 1;
        }
        if s.rainbo_colors_on {
            n += 1;
        }
        if s.has_custom_physique() {
            n += 1;
        }
        n
    }

    /// Returns `true` if any body sculpting override differs from vanilla defaults.
    pub fn has_custom_physique(&self) -> bool {
        self.body_fat.abs() > 0.01
            || self.body_muscle.abs() > 0.01
            || self.body_muscle_def.abs() > 0.01
            || self.body_height_cm != 180
            || (self.body_scale - 1.0).abs() > 0.01
            || !self.body_morphs.is_empty()
    }

    /// Builds a short human-readable preview of key enabled options (e.g. `"God Mode, Never Wanted, Inf Ammo..."`).
    pub fn preview_tags(&self) -> String {
        let s = self.sanitized();
        let mut tags: Vec<&'static str> = Vec::new();
        let checks: &[(bool, &'static str)] = &[
            ((s.loop_mask & LOOP_PLAYER_GOD) != 0, "God Mode"),
            ((s.loop_mask & LOOP_NEVER_WANTED) != 0, "Never Wanted"),
            ((s.loop_mask & LOOP_INF_STAMINA) != 0, "Inf Stamina"),
            ((s.loop_mask & LOOP_SUPER_RUN) != 0, "Super Run"),
            ((s.loop_mask & LOOP_SUPER_JUMP) != 0, "Super Jump"),
            ((s.loop_mask & LOOP_NO_RAGDOLL) != 0, "No Ragdoll"),
            ((s.loop_mask & LOOP_SEATBELT) != 0, "Seatbelt"),
            ((s.loop_mask & LOOP_INF_AMMO) != 0, "Inf Ammo"),
            ((s.loop_mask & LOOP_NO_RELOAD) != 0, "No Reload"),
            ((s.loop_mask & LOOP_VEH_GOD) != 0, "Veh God"),
            ((s.loop_mask & LOOP_VEH_AUTO_REPAIR) != 0, "Auto-Repair"),
            ((s.loop_mask & LOOP_VEH_INF_FUEL) != 0, "Inf Fuel"),
            ((s.loop_mask_ex & LOOP_EX_DISABLE_VEH_CAM_AUTOCENTER) != 0, "No Cam Center"),
            ((s.loop_mask_ex & LOOP_EX_UNLOCK_CASH_CAPS) != 0, "$500M Cap"),
            ((s.loop_mask_ex & LOOP_EX_BURKA_MODE) != 0, "Chase & Lioness"),
            ((s.loop_mask_ex & LOOP_EX_LOCK_GROOMING) != 0, "Lock Hair"),
            (s.reveal_map, "Full Map"),
            (s.has_custom_physique(), "Body Sculpt"),
        ];
        for &(on, label) in checks {
            if on {
                tags.push(label);
            }
        }
        if tags.is_empty() {
            let cnt = s.active_toggle_count();
            if cnt == 0 {
                "All options OFF (Vanilla)".into()
            } else {
                format!("{cnt} custom trainer setting(s)")
            }
        } else if tags.len() <= 5 {
            tags.join(", ")
        } else {
            format!("{} +{} more", tags[..5].join(", "), tags.len() - 5)
        }
    }

    pub fn summary(&self) -> TrainerPresetSummary {
        TrainerPresetSummary {
            name: self.name.clone(),
            active_count: self.active_toggle_count(),
            preview: self.preview_tags(),
        }
    }

    /// Built-in 1-click "Immortal Free-Roam Pack" with the most commonly re-toggled QoL options.
    pub fn immortal_freeroam_preset() -> Self {
        Self {
            name: "Immortal Free-Roam".into(),
            loop_mask: LOOP_PLAYER_GOD
                | LOOP_NEVER_WANTED
                | LOOP_INF_STAMINA
                | LOOP_NEVER_DROWN
                | LOOP_NO_RAGDOLL
                | LOOP_SEATBELT
                | LOOP_INF_AMMO
                | LOOP_NO_RELOAD
                | LOOP_NO_WEP_DEGRADATION
                | LOOP_VEH_GOD
                | LOOP_VEH_AUTO_REPAIR
                | LOOP_AUTO_CLEAN
                | LOOP_VEH_INF_FUEL,
            loop_mask_ex: LOOP_EX_NO_HIT_REACTIONS
                | LOOP_EX_DISABLE_VEH_CAM_AUTOCENTER
                | LOOP_EX_NO_CINEMATIC_SLOWMO
                | LOOP_EX_UNLOCK_CASH_CAPS,
            ..Self::default()
        }
    }

    /// Serializes cleanly to human-readable JSON (zero external crates).
    pub fn to_json(&self) -> String {
        let s = self.sanitized();
        let name_esc = escape_json_str(&s.name);
        let mut morphs = String::from("[");
        for (i, &(h, v)) in s.body_morphs.iter().enumerate() {
            if i > 0 {
                morphs.push_str(", ");
            }
            morphs.push_str(&format!("{{\"expr\": \"0x{h:08x}\", \"val\": {v:.3}}}"));
        }
        morphs.push(']');
        format!(
            "{{\n\
             \x20\x20\"schema_version\": 1,\n\
             \x20\x20\"name\": \"{name_esc}\",\n\
             \x20\x20\"loop_mask\": \"0x{:016x}\",\n\
             \x20\x20\"loop_mask_ex\": \"0x{:016x}\",\n\
             \x20\x20\"player_scale_idx\": {},\n\
             \x20\x20\"veh_power_idx\": {},\n\
             \x20\x20\"wep_dmg_idx\": {},\n\
             \x20\x20\"fun_gun_idx\": {},\n\
             \x20\x20\"veh_warp_in\": {},\n\
             \x20\x20\"veh_keep_prev\": {},\n\
             \x20\x20\"veh_disable_alarm\": {},\n\
             \x20\x20\"spawn_paint_primary_idx\": {},\n\
             \x20\x20\"spawn_paint_secondary_idx\": {},\n\
             \x20\x20\"veh_ghost_preview\": {},\n\
             \x20\x20\"veh_ice_drift\": {},\n\
             \x20\x20\"reveal_map\": {},\n\
             \x20\x20\"clock_hour\": {},\n\
             \x20\x20\"freeze_clock\": {},\n\
             \x20\x20\"weather_idx\": {},\n\
             \x20\x20\"weather_lock\": {},\n\
             \x20\x20\"sky_idx\": {},\n\
             \x20\x20\"wind_idx\": {},\n\
             \x20\x20\"timescale_idx\": {},\n\
             \x20\x20\"gravity_idx\": {},\n\
             \x20\x20\"sea_idx\": {},\n\
             \x20\x20\"rainbo_traffic\": {},\n\
             \x20\x20\"rainbo_peds_on\": {},\n\
             \x20\x20\"rainbo_outfits_on\": {},\n\
             \x20\x20\"rainbo_sky_on\": {},\n\
             \x20\x20\"rainbo_colors_on\": {},\n\
             \x20\x20\"burka_style\": {},\n\
             \x20\x20\"burka_scope\": {},\n\
             \x20\x20\"wardrobe_gender_idx\": {},\n\
             \x20\x20\"wardrobe_live_preview\": {},\n\
             \x20\x20\"wardrobe_smart_fit\": {},\n\
             \x20\x20\"wardrobe_jacket_layer\": {},\n\
             \x20\x20\"body_fat\": {:.3},\n\
             \x20\x20\"body_muscle\": {:.3},\n\
             \x20\x20\"body_muscle_def\": {:.3},\n\
             \x20\x20\"body_height_cm\": {},\n\
             \x20\x20\"body_scale\": {:.3},\n\
             \x20\x20\"body_morphs\": {}\n\
             }}\n",
            s.loop_mask,
            s.loop_mask_ex,
            s.player_scale_idx,
            s.veh_power_idx,
            s.wep_dmg_idx,
            s.fun_gun_idx,
            s.veh_warp_in,
            s.veh_keep_prev,
            s.veh_disable_alarm,
            s.spawn_paint_primary_idx,
            s.spawn_paint_secondary_idx,
            s.veh_ghost_preview,
            s.veh_ice_drift,
            s.reveal_map,
            s.clock_hour,
            s.freeze_clock,
            s.weather_idx,
            s.weather_lock,
            s.sky_idx,
            s.wind_idx,
            s.timescale_idx,
            s.gravity_idx,
            s.sea_idx,
            s.rainbo_traffic,
            s.rainbo_peds_on,
            s.rainbo_outfits_on,
            s.rainbo_sky_on,
            s.rainbo_colors_on,
            s.burka_style,
            s.burka_scope,
            s.wardrobe_gender_idx,
            s.wardrobe_live_preview,
            s.wardrobe_smart_fit,
            s.wardrobe_jacket_layer,
            s.body_fat,
            s.body_muscle,
            s.body_muscle_def,
            s.body_height_cm,
            s.body_scale,
            morphs,
        )
    }

    /// Parses a `TrainerPreset` JSON cleanly using `JsonParser`.
    pub fn from_json(raw: &str) -> Option<Self> {
        let trimmed = raw.strip_prefix('\u{FEFF}').unwrap_or(raw);
        let JsonValue::Object(root) = JsonParser::new(trimmed).parse()? else {
            return None;
        };
        let d = Self::default();
        let mut morphs = Vec::new();
        if let Some(JsonValue::Array(arr)) = obj_get(&root, "body_morphs") {
            for item in arr {
                if let JsonValue::Object(mo) = item {
                    let h = obj_u64(mo, "expr").unwrap_or(0) as u32;
                    let v = obj_f32(mo, "val").unwrap_or(0.0);
                    if h != 0 && v.is_finite() {
                        morphs.push((h, v));
                    }
                }
            }
        }
        let parsed = Self {
            schema_version: obj_u64(&root, "schema_version").unwrap_or(1) as u32,
            name: obj_str(&root, "name").unwrap_or(d.name),
            loop_mask: obj_u64(&root, "loop_mask").unwrap_or(0),
            loop_mask_ex: obj_u64(&root, "loop_mask_ex").unwrap_or(0),
            player_scale_idx: obj_u64(&root, "player_scale_idx").unwrap_or(d.player_scale_idx as u64) as usize,
            veh_power_idx: obj_u64(&root, "veh_power_idx").unwrap_or(0) as usize,
            wep_dmg_idx: obj_u64(&root, "wep_dmg_idx").unwrap_or(0) as usize,
            fun_gun_idx: obj_u64(&root, "fun_gun_idx").unwrap_or(0) as usize,
            veh_warp_in: obj_bool(&root, "veh_warp_in").unwrap_or(d.veh_warp_in),
            veh_keep_prev: obj_bool(&root, "veh_keep_prev").unwrap_or(d.veh_keep_prev),
            veh_disable_alarm: obj_bool(&root, "veh_disable_alarm").unwrap_or(d.veh_disable_alarm),
            spawn_paint_primary_idx: obj_u64(&root, "spawn_paint_primary_idx").unwrap_or(0) as usize,
            spawn_paint_secondary_idx: obj_u64(&root, "spawn_paint_secondary_idx").unwrap_or(0)
                as usize,
            veh_ghost_preview: obj_bool(&root, "veh_ghost_preview").unwrap_or(d.veh_ghost_preview),
            veh_ice_drift: obj_bool(&root, "veh_ice_drift").unwrap_or(false),
            reveal_map: obj_bool(&root, "reveal_map").unwrap_or(false),
            clock_hour: obj_i32(&root, "clock_hour").unwrap_or(d.clock_hour),
            freeze_clock: obj_bool(&root, "freeze_clock").unwrap_or(false),
            weather_idx: obj_u64(&root, "weather_idx").unwrap_or(0) as usize,
            weather_lock: obj_bool(&root, "weather_lock").unwrap_or(false),
            sky_idx: obj_u64(&root, "sky_idx").unwrap_or(0) as usize,
            wind_idx: obj_u64(&root, "wind_idx").unwrap_or(0) as usize,
            timescale_idx: obj_u64(&root, "timescale_idx").unwrap_or(0) as usize,
            gravity_idx: obj_u64(&root, "gravity_idx").unwrap_or(0) as usize,
            sea_idx: obj_u64(&root, "sea_idx").unwrap_or(0) as usize,
            rainbo_traffic: obj_bool(&root, "rainbo_traffic").unwrap_or(false),
            rainbo_peds_on: obj_bool(&root, "rainbo_peds_on").unwrap_or(false),
            rainbo_outfits_on: obj_bool(&root, "rainbo_outfits_on").unwrap_or(false),
            rainbo_sky_on: obj_bool(&root, "rainbo_sky_on").unwrap_or(false),
            rainbo_colors_on: obj_bool(&root, "rainbo_colors_on").unwrap_or(false),
            burka_style: obj_u64(&root, "burka_style").unwrap_or(0) as u8,
            burka_scope: obj_u64(&root, "burka_scope").unwrap_or(0) as u8,
            wardrobe_gender_idx: obj_u64(&root, "wardrobe_gender_idx").unwrap_or(0) as usize,
            wardrobe_live_preview: obj_bool(&root, "wardrobe_live_preview").unwrap_or(d.wardrobe_live_preview),
            wardrobe_smart_fit: obj_bool(&root, "wardrobe_smart_fit").unwrap_or(d.wardrobe_smart_fit),
            wardrobe_jacket_layer: obj_bool(&root, "wardrobe_jacket_layer").unwrap_or(d.wardrobe_jacket_layer),
            body_fat: obj_f32(&root, "body_fat").unwrap_or(0.0),
            body_muscle: obj_f32(&root, "body_muscle").unwrap_or(0.0),
            body_muscle_def: obj_f32(&root, "body_muscle_def").unwrap_or(0.0),
            body_height_cm: obj_u64(&root, "body_height_cm").unwrap_or(180) as u16,
            body_scale: obj_f32(&root, "body_scale").unwrap_or(1.0),
            body_morphs: morphs,
        };
        Some(parsed.sanitized())
    }
}

fn presets_dir(stuff_dir: &Path) -> PathBuf {
    stuff_dir.join("Presets")
}

fn slot_path(stuff_dir: &Path, slot: u8) -> Option<PathBuf> {
    if (1..=TRAINER_PRESET_SLOTS as u8).contains(&slot) {
        Some(presets_dir(stuff_dir).join(format!("slot_{slot}.json")))
    } else {
        None
    }
}

pub fn save_trainer_preset(
    stuff_dir: &Path,
    slot: u8,
    preset: &TrainerPreset,
) -> std::io::Result<()> {
    let Some(path) = slot_path(stuff_dir, slot) else {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "invalid trainer preset slot",
        ));
    };
    std::fs::create_dir_all(presets_dir(stuff_dir))?;
    let mut named = preset.sanitized();
    if named.name.trim().is_empty() || named.name == "Trainer Preset" {
        named.name = format!("Slot #{slot}");
    }
    std::fs::write(path, named.to_json())
}

pub fn load_trainer_preset(stuff_dir: &Path, slot: u8) -> Option<TrainerPreset> {
    let path = slot_path(stuff_dir, slot)?;
    let raw = std::fs::read_to_string(path).ok()?;
    TrainerPreset::from_json(&raw)
}

pub fn delete_trainer_preset(stuff_dir: &Path, slot: u8) -> bool {
    let Some(path) = slot_path(stuff_dir, slot) else {
        return false;
    };
    let removed = std::fs::remove_file(path).is_ok();
    if removed && load_autoload_slot(stuff_dir) == slot {
        let _ = save_autoload_slot(stuff_dir, 0);
    }
    removed
}

pub fn list_trainer_preset_summaries(
    stuff_dir: &Path,
) -> [Option<TrainerPresetSummary>; TRAINER_PRESET_SLOTS] {
    std::array::from_fn(|i| {
        load_trainer_preset(stuff_dir, (i + 1) as u8).map(|p| p.summary())
    })
}

pub fn load_autoload_slot(stuff_dir: &Path) -> u8 {
    let path = presets_dir(stuff_dir).join("autoload.json");
    let Ok(raw) = std::fs::read_to_string(path) else {
        return 0;
    };
    let trimmed = raw.strip_prefix('\u{FEFF}').unwrap_or(&raw);
    let Some(JsonValue::Object(root)) = JsonParser::new(trimmed).parse() else {
        return 0;
    };
    let slot = obj_u64(&root, "auto_load_slot").unwrap_or(0) as u8;
    if slot <= TRAINER_PRESET_SLOTS as u8 {
        slot
    } else {
        0
    }
}

pub fn save_autoload_slot(stuff_dir: &Path, slot: u8) -> std::io::Result<()> {
    let clamped = if slot <= TRAINER_PRESET_SLOTS as u8 {
        slot
    } else {
        0
    };
    std::fs::create_dir_all(presets_dir(stuff_dir))?;
    let json = format!("{{\n  \"schema_version\": 1,\n  \"auto_load_slot\": {clamped}\n}}\n");
    std::fs::write(presets_dir(stuff_dir).join("autoload.json"), json)
}

fn escape_json_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {}
            c => out.push(c),
        }
    }
    out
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

fn obj_bool(pairs: &[(String, JsonValue)], key: &str) -> Option<bool> {
    match obj_get(pairs, key) {
        Some(JsonValue::Bool(b)) => Some(*b),
        _ => None,
    }
}

fn obj_f32(pairs: &[(String, JsonValue)], key: &str) -> Option<f32> {
    match obj_get(pairs, key) {
        Some(JsonValue::Number(n)) if n.is_finite() => Some(*n as f32),
        _ => None,
    }
}

fn obj_i32(pairs: &[(String, JsonValue)], key: &str) -> Option<i32> {
    match obj_get(pairs, key) {
        Some(JsonValue::Number(n)) if n.is_finite() => Some(*n as i32),
        _ => None,
    }
}

fn obj_u64(pairs: &[(String, JsonValue)], key: &str) -> Option<u64> {
    match obj_get(pairs, key) {
        Some(JsonValue::Number(n)) if n.is_finite() && *n >= 0.0 => Some(*n as u64),
        Some(JsonValue::String(s)) => {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hook::{LOOP_EX_DETACHED_CAM, LOOP_EX_FREEZE_WORLD, LOOP_FREECAM_NOCLIP, LOOP_SPOONER_MODE};

    #[test]
    fn trainer_preset_json_roundtrip_and_boot_trap_sanitization() {
        let mut p = TrainerPreset::immortal_freeroam_preset();
        // Deliberately inject unsafe boot-trap flags to prove sanitizer strips them!
        p.loop_mask |= LOOP_FREECAM_NOCLIP | LOOP_SPOONER_MODE;
        p.loop_mask_ex |= LOOP_EX_FREEZE_WORLD | LOOP_EX_DETACHED_CAM | LOOP_EX_BURKA_MODE;
        p.veh_power_idx = 3;
        p.wep_dmg_idx = 2;
        p.burka_style = 2;
        p.burka_scope = 1;
        p.reveal_map = true;
        p.body_height_cm = 185;
        p.body_muscle = 0.55;
        p.body_morphs = vec![(0x4fa3_7eea, 0.45), (0xacc9_e540, 0.40)];
        p.spawn_paint_primary_idx = 3;
        p.spawn_paint_secondary_idx = 999;

        let json = p.to_json();
        let back = TrainerPreset::from_json(&json).expect("valid preset json");
        assert_eq!(back.loop_mask & LOOP_FREECAM_NOCLIP, 0);
        assert_eq!(back.loop_mask & LOOP_SPOONER_MODE, 0);
        assert_eq!(back.loop_mask_ex & LOOP_EX_FREEZE_WORLD, 0);
        assert_eq!(back.loop_mask_ex & LOOP_EX_DETACHED_CAM, 0);
        assert_ne!(back.loop_mask & LOOP_PLAYER_GOD, 0);
        assert_ne!(back.loop_mask & LOOP_NEVER_WANTED, 0);
        assert_ne!(back.loop_mask_ex & LOOP_EX_BURKA_MODE, 0);
        assert_eq!(back.veh_power_idx, 3);
        assert_eq!(back.wep_dmg_idx, 2);
        assert_eq!(back.burka_style, 2);
        assert_eq!(back.burka_scope, 1);
        assert!(back.reveal_map);
        assert_eq!(back.body_height_cm, 185);
        assert_eq!(back.body_morphs.len(), 2);
        assert_eq!(back.spawn_paint_primary_idx, 3);
        assert_eq!(back.spawn_paint_secondary_idx, crate::SPAWN_PAINT_CHOICES - 1);
    }

    #[test]
    fn trainer_preset_disk_slots_and_autoload_roundtrip() {
        let tmp = std::env::temp_dir().join(format!(
            "m0_trainer_presets_test_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&tmp);

        assert_eq!(load_autoload_slot(&tmp), 0);
        let p = TrainerPreset::immortal_freeroam_preset();
        save_trainer_preset(&tmp, 1, &p).unwrap();
        save_autoload_slot(&tmp, 1).unwrap();

        assert_eq!(load_autoload_slot(&tmp), 1);
        let loaded = load_trainer_preset(&tmp, 1).expect("slot 1 exists");
        assert_eq!(loaded.loop_mask, p.loop_mask);
        assert_eq!(loaded.loop_mask_ex, p.loop_mask_ex);

        let sums = list_trainer_preset_summaries(&tmp);
        assert!(sums[0].is_some());
        assert!(sums[1].is_none());
        assert!(sums[0].as_ref().unwrap().active_count >= 16);

        // Deleting the active auto-load slot automatically clears auto-load back to 0!
        assert!(delete_trainer_preset(&tmp, 1));
        assert_eq!(load_autoload_slot(&tmp), 0);
        assert!(load_trainer_preset(&tmp, 1).is_none());

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
