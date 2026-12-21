#![allow(dead_code, unused_imports, unused_variables, clippy::all)]

#[macro_export]
macro_rules! tr_noop {
    ($($tt:tt)*) => {};
}

pub mod config;
pub mod coop;
pub mod custom_chars;
pub mod goofy;
pub mod hook;
pub mod menu;
pub mod names;
pub mod plugins;
pub mod presets;
pub mod protag_roster;
pub mod protag_swap;
pub mod scripts;
pub mod settings_bridge;
pub mod trainer;
pub mod wardrobe;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

static TK_WHEEL_CAPTURE: AtomicBool = AtomicBool::new(false);
static TK_WHEEL_DELTA: AtomicI32 = AtomicI32::new(0);
/// Cached Auto-Load Trainer Preset slot (`0 = OFF`, `1..=5 = Slot #1..#5`, `0xFF = Unloaded`).
static TRAINER_AUTOLOAD_SLOT: std::sync::atomic::AtomicU8 =
    std::sync::atomic::AtomicU8::new(0xFF);

#[cfg(test)]
pub static TEST_INPUT_LOCK: Mutex<()> = Mutex::new(());

#[inline]
pub fn proxy_log_enabled() -> bool {
    false
}

#[inline]
pub fn set_telekinesis_wheel_capture(on: bool) {
    TK_WHEEL_CAPTURE.store(on, Ordering::Relaxed);
    if !on {
        TK_WHEEL_DELTA.store(0, Ordering::Relaxed);
    }
}

#[inline]
pub fn telekinesis_wheel_capture_active() -> bool {
    TK_WHEEL_CAPTURE.load(Ordering::Relaxed)
}

#[inline]
pub fn push_telekinesis_wheel_delta(delta: i32) {
    if TK_WHEEL_CAPTURE.load(Ordering::Relaxed) {
        TK_WHEEL_DELTA.fetch_add(delta, Ordering::Relaxed);
    }
}

#[inline]
pub fn take_telekinesis_wheel_delta() -> i32 {
    TK_WHEEL_DELTA.swap(0, Ordering::Relaxed)
}

pub use goofy::{
    ChaosEffectId, ChaosHudSlot, ChaosHudSnapshot, CursedRideConfig, GoofyManifest,
    LastGoofyAction, ResolvedAnim, ResolvedHash32, ResolvedHash64, ResolvedItem,
};
pub use hook::{
    MainThreadCmd, RegisteredVehicleUiRow, RegisteredVehiclesSnapshot,
};

#[inline]
pub fn registered_vehicles_snapshot() -> RegisteredVehiclesSnapshot {
    hook::registered_vehicles_snapshot()
}

#[inline]
pub fn is_current_vehicle_registered() -> bool {
    hook::is_current_vehicle_registered()
}

pub fn take_boot_restored_vehicle_toast() -> Option<String> {
    hook::take_boot_restored_vehicle_toast()
}
pub use names::LocationEntry;

#[inline]
pub fn chaos_hud_active() -> bool {
    hook::chaos_hud_active()
}

pub fn chaos_hud_snapshot() -> ChaosHudSnapshot {
    hook::chaos_hud_snapshot()
}

pub fn goofy_manifest() -> GoofyManifest {
    GoofyManifest::resolve_live()
}

#[inline]
pub fn is_auto_sober_guard_enabled() -> bool {
    hook::is_auto_sober_guard_enabled()
}

#[inline]
pub fn cached_world_clock_hm() -> Option<(u8, u8)> {
    hook::cached_world_clock_hm()
}

#[inline]
pub fn goofy_managed_entity_count() -> u32 {
    hook::goofy_managed_entity_count()
}

pub fn record_last_goofy_action(label: impl Into<String>, cmd: MainThreadCmd) {
    goofy::record_last_goofy_action(label, cmd);
}

pub fn last_goofy_action() -> Option<LastGoofyAction> {
    goofy::last_goofy_action()
}

/// Cached list of saved Wardrobe + Body preset JSON names (`(stuff_dir, names)`).
/// Avoids synchronous `std::fs::read_dir()` disk I/O on the D3D12 `Present()` render thread.
static SAVED_OUTFITS_CACHE: OnceLock<Mutex<Option<(PathBuf, Vec<String>)>>> = OnceLock::new();

/// Cached Trainer Settings preset summaries (`(stuff_dir, summaries)`).
static PRESET_SUMMARIES_CACHE: OnceLock<
    Mutex<Option<(PathBuf, [Option<presets::TrainerPresetSummary>; presets::TRAINER_PRESET_SLOTS])>>,
> = OnceLock::new();

struct LiveOutfitsCacheEntry {
    stuff_dir: PathBuf,
    attached: bool,
    title_base: u64,
    metaped_type: u8,
    outfit_handle: u32,
    skin_swap_seq: u64,
    outfits: Vec<(u32, String, String)>,
}

/// Cached live + catalog outfits list keyed by
/// `(stuff_dir, attached, title_base, metaped_type, outfit_handle, skin_swap_seq)`.
/// Prevents `scan_live_player_outfits` (`VirtualQuery` + `CInventoryItemCatalog` + `.gxt2` main-thread
/// roundtrip) from stalling the D3D12 `Present()` render thread while `Outfits & Saves` is open,
/// while automatically refreshing on protagonist swaps or savegame loads.
static LIVE_OUTFITS_CACHE: OnceLock<Mutex<Option<LiveOutfitsCacheEntry>>> = OnceLock::new();

/// Invalidates the cached saved-outfits list so the next query rescans `Outfits\`.
pub fn invalidate_saved_outfits_cache() {
    if let Some(lock) = SAVED_OUTFITS_CACHE.get()
        && let Ok(mut g) = lock.lock()
    {
        *g = None;
    }
}

/// Invalidates the cached live/catalog outfits list so the next query rescans live MetaPed outfits.
pub fn invalidate_live_outfits_cache() {
    if let Some(lock) = LIVE_OUTFITS_CACHE.get()
        && let Ok(mut g) = lock.lock()
    {
        *g = None;
    }
}

/// Invalidates the cached trainer preset slot summaries.
pub fn invalidate_preset_summaries_cache() {
    if let Some(lock) = PRESET_SUMMARIES_CACHE.get()
        && let Ok(mut g) = lock.lock()
    {
        *g = None;
    }
}

/// Lists all saved Wardrobe + Body preset JSON names in `M0ModMenu\trainer\Outfits\` (cached;
/// invalidated automatically on save, delete, init, and reload).
pub fn saved_outfits() -> Vec<String> {
    let dir = state_lock()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .stuff_dir
        .clone();
    let lock = SAVED_OUTFITS_CACHE.get_or_init(|| Mutex::new(None));
    if let Ok(mut g) = lock.lock() {
        if let Some((ref cached_dir, ref names)) = *g
            && *cached_dir == dir
        {
            return names.clone();
        }
        let fresh = trainer::list_saved_outfits(&dir);
        *g = Some((dir, fresh.clone()));
        return fresh;
    }
    trainer::list_saved_outfits(&dir)
}

/// Captures the player's current MetaPed outfit, stacked wardrobe items, and body modification
/// (fat, muscle, height, scale, and all active granular body morphs) into `Outfits/<name>.json`.
pub fn save_current_look(
    name: Option<&str>,
    body_fat: f32,
    body_muscle: f32,
    body_height_cm: u16,
    player_scale: f32,
) -> Result<String, String> {
    let dir = state_lock()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .stuff_dir
        .clone();
    let existing = trainer::list_saved_outfits(&dir);
    let resolved_name = match name {
        Some(n) if !n.trim().is_empty() => n.trim().to_owned(),
        _ => {
            let mut idx = existing.len() + 1;
            loop {
                let cand = format!("Look_{idx:02}");
                if !existing.iter().any(|e| e.eq_ignore_ascii_case(&cand)) {
                    break cand;
                }
                idx += 1;
            }
        }
    };
    let (_, inspected) = hook::inspected_metaped_parts();
    let items: Vec<(u32, u32)> = inspected
        .into_iter()
        .filter(|p| p.item_hash != 0)
        .map(|p| (p.item_hash, p.var_hash))
        .collect();
    let outfit = SavedOutfit {
        name: resolved_name.clone(),
        seed: 0,
        outfit_handle: hook::active_outfit_handle(),
        metaped_type: hook::active_player_metaped_type(),
        items,
        body_fat,
        body_muscle,
        body_height_cm: body_height_cm.clamp(120, 240),
        player_scale: player_scale.clamp(0.35, 3.0),
        granular_morphs: hook::active_custom_body_morphs(),
    };
    trainer::save_outfit(&dir, &outfit).map_err(|e| format!("Save outfit failed: {e}"))?;
    invalidate_saved_outfits_cache();
    Ok(resolved_name)
}

/// Cached Custom Character Packs (`character.json` + sibling `outfits/*.json` + built-in packs).
static CUSTOM_CHAR_CACHE: OnceLock<Mutex<Option<Vec<custom_chars::CustomCharPack>>>> =
    OnceLock::new();

/// Lists all discovered Custom Character Packs (cached; call `reload_custom_char_packs()` to rescan disk).
pub fn custom_char_packs() -> Vec<custom_chars::CustomCharPack> {
    let lock = CUSTOM_CHAR_CACHE.get_or_init(|| Mutex::new(None));
    if let Ok(mut g) = lock.lock() {
        if let Some(ref list) = *g {
            return list.clone();
        }
        let dir = state_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .stuff_dir
            .clone();
        let discovered = custom_chars::discover_custom_char_packs(&dir);
        *g = Some(discovered.clone());
        return discovered;
    }
    vec![
        custom_chars::builtin_arthur_morgan_pack(),
        custom_chars::builtin_furverts_pack(),
    ]
}

/// Rescans disk character pack directories (`M0ModMenu\characters\`, `<game_root>\characters\`, etc.)
/// immediately without restarting the game.
pub fn reload_custom_char_packs() -> Vec<custom_chars::CustomCharPack> {
    let dir = state_lock()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .stuff_dir
        .clone();
    let discovered = custom_chars::discover_custom_char_packs(&dir);
    let lock = CUSTOM_CHAR_CACHE.get_or_init(|| Mutex::new(None));
    if let Ok(mut g) = lock.lock() {
        *g = Some(discovered.clone());
    }
    discovered
}

/// Applies a Custom Character Pack outfit atomically (auto-switches Lucia <-> Jason if needed,
/// applies base look, equips layer-sorted items, locks physique/height/morphs, and trims conflicts).
pub fn apply_custom_char_outfit(
    pack_idx: usize,
    outfit_idx: usize,
    nearest_npc: bool,
) -> Result<(String, custom_chars::CustomCharOutfit), String> {
    let packs = custom_char_packs();
    let Some(pack) = packs.get(pack_idx) else {
        return Err("Custom character pack not found".into());
    };
    let Some(outfit) = pack.outfits.get(outfit_idx).cloned() else {
        return Err("Custom character outfit not found".into());
    };
    let Some(spec) = pack.build_apply_spec(outfit_idx, nearest_npc) else {
        return Err("Could not build custom character spec".into());
    };
    let label = spec.label.clone();
    hook::enqueue_custom_character(spec);
    Ok((label, outfit))
}

/// Loads a saved Wardrobe + Body preset JSON and applies all clothing, stacked accessories,
/// and body physique/morph overrides atomically onto the target ped (`nearest_npc == false` for Player).
pub fn load_and_apply_saved_look(name: &str, nearest_npc: bool) -> Result<SavedOutfit, String> {
    let dir = state_lock()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .stuff_dir
        .clone();
    let Some(saved) = trainer::load_outfit(&dir, name) else {
        return Err(format!("Saved look '{name}' not found"));
    };
    let spec = custom_chars::spec_from_saved_outfit(&saved, nearest_npc);
    hook::enqueue_custom_character(spec);
    Ok(saved)
}

/// Deletes a saved Wardrobe + Body preset JSON from `M0ModMenu\trainer\Outfits\`.
pub fn delete_saved_look(name: &str) -> Result<String, String> {
    let dir = state_lock()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .stuff_dir
        .clone();
    if trainer::delete_outfit(&dir, name) {
        invalidate_saved_outfits_cache();
        Ok(format!("Deleted saved look '{name}'"))
    } else {
        Err(format!("Could not delete '{name}'"))
    }
}

/// Returns `true` once the game has spawned a live player `CPed*` in the world (`tick >= 90`).
#[inline]
pub fn live_player_ready() -> bool {
    hook::live_player_ready()
}

/// Returns the configured Auto-Load Trainer Preset slot (`0 = OFF`, `1..=5 = Slot #1..#5`).
pub fn trainer_autoload_slot() -> u8 {
    let cached = TRAINER_AUTOLOAD_SLOT.load(Ordering::Acquire);
    if cached != 0xFF {
        return cached;
    }
    let dir = state_lock()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .stuff_dir
        .clone();
    let loaded = presets::load_autoload_slot(&dir);
    TRAINER_AUTOLOAD_SLOT.store(loaded, Ordering::Release);
    loaded
}

/// Persists the Auto-Load Trainer Preset slot (`0 = OFF`, `1..=5 = Slot #1..#5`) to `Presets\autoload.json`.
pub fn set_trainer_autoload_slot(slot: u8) -> Result<u8, String> {
    let clamped = if slot <= presets::TRAINER_PRESET_SLOTS as u8 {
        slot
    } else {
        0
    };
    let dir = state_lock()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .stuff_dir
        .clone();
    presets::save_autoload_slot(&dir, clamped)
        .map_err(|e| format!("Save auto-load slot failed: {e}"))?;
    TRAINER_AUTOLOAD_SLOT.store(clamped, Ordering::Release);
    Ok(clamped)
}

/// Returns summaries for all 5 persistent Trainer Settings preset slots (`M0ModMenu\trainer\Presets\`),
/// cached in memory to avoid synchronous file reads on the render thread.
pub fn trainer_preset_summaries() -> [Option<presets::TrainerPresetSummary>; presets::TRAINER_PRESET_SLOTS] {
    let dir = state_lock()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .stuff_dir
        .clone();
    let lock = PRESET_SUMMARIES_CACHE.get_or_init(|| Mutex::new(None));
    if let Ok(mut g) = lock.lock() {
        if let Some((ref cached_dir, ref summaries)) = *g
            && *cached_dir == dir
        {
            return summaries.clone();
        }
        let fresh = presets::list_trainer_preset_summaries(&dir);
        *g = Some((dir, fresh.clone()));
        return fresh;
    }
    presets::list_trainer_preset_summaries(&dir)
}

/// Saves a full Trainer Settings preset snapshot into `M0ModMenu\trainer\Presets\slot_{slot}.json`.
pub fn save_trainer_preset_slot(slot: u8, preset: &presets::TrainerPreset) -> Result<(), String> {
    let dir = state_lock()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .stuff_dir
        .clone();
    let res = presets::save_trainer_preset(&dir, slot, preset)
        .map_err(|e| format!("Save preset slot #{slot} failed: {e}"));
    if res.is_ok() {
        invalidate_preset_summaries_cache();
    }
    res
}

/// Loads a saved Trainer Settings preset snapshot from `M0ModMenu\trainer\Presets\slot_{slot}.json`.
pub fn load_trainer_preset_slot(slot: u8) -> Option<presets::TrainerPreset> {
    let dir = state_lock()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .stuff_dir
        .clone();
    presets::load_trainer_preset(&dir, slot)
}

/// Deletes a saved Trainer Settings preset slot (clearing Auto-Load if it pointed to that slot).
pub fn delete_trainer_preset_slot(slot: u8) -> bool {
    let dir = state_lock()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .stuff_dir
        .clone();
    let ok = presets::delete_trainer_preset(&dir, slot);
    if ok {
        invalidate_preset_summaries_cache();
        if TRAINER_AUTOLOAD_SLOT.load(Ordering::Acquire) == slot {
            TRAINER_AUTOLOAD_SLOT.store(0, Ordering::Release);
        }
    }
    ok
}

/// Returns live-scanned story MetaPed outfits when attached, merged with external `names.json` outfits.
/// Cached by `(stuff_dir, attached, title_base, active_player_metaped_type)` so opening or scrolling
/// `Outfits & Saves` never repeatedly scans `g_MetaPedOutfitStore` / `CInventoryItemCatalog` on `Present()`.
pub fn live_or_catalog_outfits() -> Vec<(u32, String, String)> {
    let (stuff_dir, attached, base, rvas) = {
        let st = state_lock().lock().unwrap_or_else(|e| e.into_inner());
        (
            st.stuff_dir.clone(),
            st.attached && hook::is_installed(),
            st.title_base,
            st.rvas.clone(),
        )
    };
    let (metaped_type, outfit_handle, skin_swap_seq) = if attached {
        (
            hook::active_player_metaped_type(),
            hook::active_outfit_handle(),
            hook::player_skin_swap_seq(),
        )
    } else {
        (0, 0, 0)
    };
    let lock = LIVE_OUTFITS_CACHE.get_or_init(|| Mutex::new(None));
    if let Ok(g) = lock.lock()
        && let Some(ref entry) = *g
        && entry.stuff_dir == stuff_dir
        && entry.attached == attached
        && entry.title_base == base
        && entry.metaped_type == metaped_type
        && entry.outfit_handle == outfit_handle
        && entry.skin_swap_seq == skin_swap_seq
    {
        return entry.outfits.clone();
    }

    let mut map = std::collections::HashMap::<u32, (String, String)>::new();
    for (h, entry) in names::outfits() {
        if h != 0 {
            map.insert(h, (entry.name, entry.gender));
        }
    }
    if attached && base != 0 {
        for o in trainer::scan_live_player_outfits(base, &rvas) {
            if o.handle != 0 {
                map.entry(o.handle).or_insert_with(|| {
                    let lbl = if !o.name.is_empty() {
                        o.name
                    } else if !o.model_name.is_empty() {
                        o.model_name
                    } else {
                        format!("Outfit 0x{:08X}", o.handle)
                    };
                    (lbl, "U".to_owned())
                });
            }
        }
    }
    let mut out: Vec<(u32, String, String)> = map
        .into_iter()
        .map(|(h, (name, gender))| (h, name, gender))
        .collect();
    out.sort_by(|a, b| {
        a.1.to_ascii_lowercase()
            .cmp(&b.1.to_ascii_lowercase())
            .then_with(|| a.0.cmp(&b.0))
    });

    if let Ok(mut g) = lock.lock() {
        *g = Some(LiveOutfitsCacheEntry {
            stuff_dir,
            attached,
            title_base: base,
            metaped_type,
            outfit_handle,
            skin_swap_seq,
            outfits: out.clone(),
        });
    }
    out
}
pub use trainer::{
    CheatVehicleEntry, OFFICIAL_BODY_SHAPE_PRESETS, OutfitCatalogEntry, PedCatalogEntry, RvaTable,
    SavedMetaPedPart, SavedOutfit, WEAPON_CATEGORIES, WeaponCatalogEntry, WeatherCatalogEntry,
    WorldTelemetry,
};

pub const FUN_GUN_MODES: &[&str] = &[
    "Off",
    "Teleport Gun",
    "Explosive Impact",
    "Delete Gun",
    "Vehicle Launcher",
    "Gravity Magnet",
    "Airstrike Barrage",
    "Slingshot Launch",
    "Bodyguard Spawner",
    "Attacker Spawner",
    "Flame Stream",
    "Grapple Hook",
    "Freeze Entity",
    "Vehicle Hijack",
    "Soul-Switch",
    "Revive / Heal",
    "Rope / Tow Tether",
    "Paintball Recolor",
    "World Fire Impact",
    "Lightning Strike",
    "Water Hydrant",
    "Firework Bullet",
];

pub const SKY_COLOR_PRESETS: &[(&str, Option<[f32; 3]>)] = &[
    ("Vanilla", None),
    ("Vice Neon", Some([1.0, 0.36, 0.82])),
    ("Golden Hour", Some([1.0, 0.68, 0.28])),
    ("Cyber Cyan", Some([0.22, 0.88, 1.0])),
    ("Blood Moon", Some([0.96, 0.16, 0.18])),
    ("Emerald Haze", Some([0.24, 0.92, 0.56])),
    ("Midnight Blue", Some([0.16, 0.28, 0.78])),
    ("Synth Sunset", Some([0.82, 0.34, 1.0])),
    ("Ice White", Some([0.88, 0.96, 1.0])),
];

pub const VEHICLE_PAINT_PRESETS: &[(&str, [u8; 3])] = &[
    ("Vice Hot Pink", [255, 28, 148]),
    ("Cyber Cyan", [0, 224, 255]),
    ("Midnight Black", [10, 12, 16]),
    ("Pearl White", [244, 248, 255]),
    ("Crimson Red", [220, 18, 28]),
    ("Solar Gold", [255, 194, 34]),
    ("Emerald Green", [18, 214, 118]),
    ("Royal Violet", [132, 48, 255]),
    ("Electric Blue", [26, 108, 255]),
    ("Sunset Orange", [255, 98, 20]),
];

/// Vehicle Spawner paint palette. Spawn paint choice codes: `0` = Factory (game's own colour),
/// `1` = Random (primary) / Same as Primary (secondary), `2..` = `SPAWN_PAINT_COLORS[code - 2]`.
/// Each colour is matched to the closest paint the spawned model actually offers.
pub const SPAWN_PAINT_COLORS: &[(&str, [u8; 3])] = &[
    ("Black", [12, 13, 16]),
    ("Graphite", [40, 42, 46]),
    ("Gunmetal Gray", [74, 78, 84]),
    ("Silver", [170, 174, 178]),
    ("Pearl White", [244, 246, 250]),
    ("Candy Red", [196, 12, 24]),
    ("Dark Crimson", [120, 10, 20]),
    ("Sunset Orange", [255, 98, 20]),
    ("Race Yellow", [255, 207, 32]),
    ("Solar Gold", [214, 164, 52]),
    ("Lime Green", [152, 210, 35]),
    ("Emerald Green", [18, 160, 90]),
    ("Racing Green", [18, 52, 40]),
    ("Teal", [0, 128, 128]),
    ("Cyber Cyan", [0, 224, 255]),
    ("Sky Blue", [90, 170, 235]),
    ("Electric Blue", [26, 108, 255]),
    ("Midnight Blue", [18, 30, 80]),
    ("Royal Violet", [110, 40, 200]),
    ("Vice Hot Pink", [255, 28, 148]),
    ("Bubblegum Pink", [250, 160, 200]),
    ("Bronze", [142, 111, 62]),
    ("Chocolate Brown", [70, 42, 26]),
    ("Sand Beige", [205, 190, 160]),
];

/// Number of Vehicle Spawner paint choice codes (Factory + Random/Same + every palette colour).
pub const SPAWN_PAINT_CHOICES: usize = SPAWN_PAINT_COLORS.len() + 2;

pub const VEHICLE_CLASSES: &[&str] = &[
    "All",
    "Super",
    "Sports",
    "Sports Classics",
    "Muscle",
    "Coupes",
    "Sedans",
    "SUVs",
    "Off-Road",
    "Motorcycles",
    "Emergency",
    "Military",
    "Helicopters",
    "Planes",
    "Boats",
    "Commercial",
    "Vans",
];

#[derive(Clone, Debug, Default)]
pub struct TrainerStatus {
    pub rvas_loaded: bool,
    pub rva_count: usize,
    pub attached: bool,
    pub title_base: u64,
    pub ticks: u64,
    pub world: WorldTelemetry,
    pub health: Option<(f32, f32)>,
    pub wanted_level: u32,
    pub active_cheats: usize,
    pub vehicle_count: usize,
    pub weapon_count: usize,
    pub ped_count: usize,
    pub weather_count: usize,
    pub location_count: usize,
    pub bookmark_count: usize,
    pub status_note: String,
}

struct EngineState {
    stuff_dir: PathBuf,
    rvas: RvaTable,
    title_base: u64,
    attached: bool,
    status_note: String,
    last_telemetry: WorldTelemetry,
    last_health: Option<(f32, f32)>,
    last_wanted: u32,
    last_poll: Instant,
    last_catalog_scan: Instant,
    vehicles: Vec<CheatVehicleEntry>,
    weapons: Vec<WeaponCatalogEntry>,
    peds: Vec<PedCatalogEntry>,
    weathers: Vec<WeatherCatalogEntry>,
    locations: Vec<LocationEntry>,
    bookmarks: Vec<menu::SavedCoord>,
}

static STATE: OnceLock<Mutex<EngineState>> = OnceLock::new();
static WATCHER_STARTED: AtomicBool = AtomicBool::new(false);
static STOP_WATCHER: AtomicBool = AtomicBool::new(false);
static LOG_CALLBACK: OnceLock<fn(&str)> = OnceLock::new();
static LAST_LOGGED_NOTE: Mutex<String> = Mutex::new(String::new());

/// Registers an optional log sink (e.g., `M0_mod_menu.log`) for deduplicated trainer lifecycle logs.
pub fn set_log_callback(cb: fn(&str)) {
    let _ = LOG_CALLBACK.set(cb);
}

fn log_trainer_once(msg: &str) {
    if let Ok(mut last) = LAST_LOGGED_NOTE.lock() {
        if *last == msg {
            return;
        }
        *last = msg.to_owned();
    }
    if let Some(&cb) = LOG_CALLBACK.get() {
        cb(&format!("[M0 Mod Menu] [Trainer] {msg}"));
    }
}

pub(crate) fn state_lock() -> &'static Mutex<EngineState> {
    STATE.get_or_init(|| {
        let dir = config::resolve_stuff_dir();
        if names::stats() == (0, 0, 0, 0) {
            let _ = names::reload(&dir);
        }
        let rvas = RvaTable::load(&dir);
        let locations = names::locations();
        let bookmarks = trainer::load_favourites(&dir);
        let note = if rvas.loaded {
            format!("Ready ({} RVAs) — waiting for game", rvas.populated_count())
        } else {
            "rvas.json missing in M0ModMenu\\trainer\\".into()
        };
        Mutex::new(EngineState {
            stuff_dir: dir,
            rvas,
            title_base: 0,
            attached: false,
            status_note: note,
            last_telemetry: WorldTelemetry::default(),
            last_health: None,
            last_wanted: 0,
            last_poll: Instant::now() - Duration::from_secs(2),
            last_catalog_scan: Instant::now() - Duration::from_secs(60),
            vehicles: Vec::new(),
            weapons: Vec::new(),
            peds: Vec::new(),
            weathers: Vec::new(),
            locations,
            bookmarks,
        })
    })
}

/// Initializes the embedded trainer engine and launches the background attach watcher.
pub fn init(trainer_dir: PathBuf) {
    let _ = std::fs::create_dir_all(&trainer_dir);
    config::set_stuff_dir(trainer_dir.clone());
    protag_swap::init(&trainer_dir);
    TRAINER_AUTOLOAD_SLOT.store(presets::load_autoload_slot(&trainer_dir), Ordering::Release);
    invalidate_saved_outfits_cache();
    invalidate_live_outfits_cache();
    invalidate_preset_summaries_cache();
    {
        let mut st = state_lock().lock().unwrap_or_else(|e| e.into_inner());
        st.stuff_dir = trainer_dir.clone();
        let _ = names::reload(&trainer_dir);
        st.rvas = RvaTable::load(&trainer_dir);
        st.locations = names::locations();
        st.bookmarks = trainer::load_favourites(&trainer_dir);
        if st.rvas.loaded {
            st.status_note = format!("Ready ({} RVAs) — scanning game", st.rvas.populated_count());
        } else {
            st.status_note = "rvas.json not found in M0ModMenu\\trainer\\".into();
        }
    }
    if !WATCHER_STARTED.swap(true, Ordering::AcqRel) {
        let _ = std::thread::Builder::new()
            .name("m0-trainer-attach".into())
            .spawn(attach_watcher_loop);
    }
}

fn try_attach_once() -> bool {
    if hook::is_installed() {
        return true;
    }
    let rvas_opt = {
        let st = state_lock().lock().unwrap_or_else(|e| e.into_inner());
        st.rvas.loaded.then(|| st.rvas.clone())
    };
    let Some(rvas) = rvas_opt else {
        return false;
    };

    if let Some(base) = auto_detect_title_image_base(&rvas) {
        {
            let mut st = state_lock().lock().unwrap_or_else(|e| e.into_inner());
            st.title_base = base as u64;
        }
        match hook::install(base as u64, &rvas) {
            Ok(()) => {
                let mode = hook::attach_mode_label();
                let note = if mode == "direct" {
                    format!("Attached @ 0x{base:X}")
                } else {
                    format!("Attached @ 0x{base:X} ({mode})")
                };
                {
                    let mut st = state_lock().lock().unwrap_or_else(|e| e.into_inner());
                    st.title_base = base as u64;
                    st.attached = true;
                    st.status_note = note.clone();
                }
                log_trainer_once(&note);
                let _ = settings_bridge::try_install(base);
                return true;
            }
            Err(e) => {
                let note = format!("Hook pending @ 0x{base:X}: {e}");
                {
                    let mut st = state_lock().lock().unwrap_or_else(|e| e.into_inner());
                    st.title_base = base as u64;
                    st.status_note = note.clone();
                }
                log_trainer_once(&note);
                if !protag_swap::is_installed() {
                    let _ = protag_swap::try_install(base);
                }
                if !settings_bridge::is_hooked() {
                    let _ = settings_bridge::try_install(base);
                }
            }
        }
    } else if let Some(diag) = diagnose_title_scan(&rvas) {
        {
            let mut st = state_lock().lock().unwrap_or_else(|e| e.into_inner());
            st.status_note = diag.clone();
        }
        log_trainer_once(&diag);
    }
    false
}

fn attach_watcher_loop() {
    while !STOP_WATCHER.load(Ordering::Acquire) {
        let already = hook::is_installed();
        if already {
            if !protag_swap::is_installed() {
                let base_now = state_lock()
                    .lock()
                    .map(|st| st.title_base as usize)
                    .unwrap_or(0);
                if base_now != 0 {
                    let _ = protag_swap::try_install(base_now);
                }
            }
            // Once attached, periodically refresh catalogs if they were empty during boot loading.
            let need_scan = {
                let st = state_lock().lock().unwrap_or_else(|e| e.into_inner());
                (st.vehicles.is_empty() || st.weapons.is_empty())
                    && st.last_catalog_scan.elapsed() >= Duration::from_secs(4)
            };
            if need_scan {
                refresh_catalogs_internal();
            }
            std::thread::sleep(Duration::from_secs(2));
            continue;
        }

        if try_attach_once() {
            let base = state_lock()
                .lock()
                .map(|st| st.title_base as usize)
                .unwrap_or(0);
            // Give the game 1.5s to finish initializing pools, then install built-in
            // Protagonist Swap hooks and scan live catalogs.
            std::thread::sleep(Duration::from_millis(1500));
            if base != 0 {
                let _ = protag_swap::try_install(base);
            }
            refresh_catalogs_internal();
        }
        std::thread::sleep(Duration::from_millis(1200));
    }
}

fn refresh_catalogs_internal() {
    let (base, rvas) = {
        let mut st = state_lock().lock().unwrap_or_else(|e| e.into_inner());
        if st.title_base == 0 || !st.rvas.loaded {
            return;
        }
        st.last_catalog_scan = Instant::now();
        (st.title_base, st.rvas.clone())
    };
    let vehicles = trainer::scan_live_vehicle_catalog(base, &rvas);
    let weapons = trainer::scan_live_weapon_catalog(base, &rvas);
    let weathers = trainer::scan_live_weather_catalog(base, &rvas);
    let peds = trainer::scan_live_ped_catalog(base, &rvas);

    if !vehicles.is_empty() {
        let hashes: Vec<u64> = vehicles.iter().map(|v| v.hash64).collect();
        hook::update_launch_vehicle_pool(&hashes);
    }
    if !peds.is_empty() {
        let human: Vec<u64> = peds
            .iter()
            .filter(|p| p.category != names::PedCatalogCategory::Animal)
            .map(|p| p.hash64)
            .collect();
        hook::update_humanoid_ped_pool(&human);
    }

    let mut st = state_lock().lock().unwrap_or_else(|e| e.into_inner());
    if !vehicles.is_empty() {
        st.vehicles = vehicles;
    }
    if !weapons.is_empty() {
        st.weapons = weapons;
    }
    if !weathers.is_empty() {
        st.weathers = weathers;
    }
    if !peds.is_empty() {
        st.peds = peds;
    }
}

pub fn reload() -> String {
    let dir = {
        let st = state_lock().lock().unwrap_or_else(|e| e.into_inner());
        st.stuff_dir.clone()
    };
    let name_cnt = names::reload(&dir);
    let rvas = RvaTable::load(&dir);
    let locations = names::locations();
    let bookmarks = trainer::load_favourites(&dir);
    let rva_cnt = rvas.populated_count();
    let loaded = rvas.loaded;
    if loaded {
        hook::refresh_rvas(&rvas);
    }
    {
        let mut st = state_lock().lock().unwrap_or_else(|e| e.into_inner());
        st.rvas = rvas;
        st.locations = locations;
        st.bookmarks = bookmarks;
        st.status_note = if loaded {
            if st.attached {
                format!("Reloaded ({rva_cnt} RVAs, {name_cnt} names)")
            } else {
                format!("Loaded ({rva_cnt} RVAs) — scanning game")
            }
        } else {
            "rvas.json missing".into()
        };
    }
    if let Ok(mut last) = LAST_LOGGED_NOTE.lock() {
        last.clear();
    }
    if loaded && !hook::is_installed() && try_attach_once() {
        let base = state_lock()
            .lock()
            .map(|st| st.title_base as usize)
            .unwrap_or(0);
        if base != 0 && !protag_swap::is_installed() {
            let _ = protag_swap::try_install(base);
        }
    }
    if hook::is_installed() {
        refresh_catalogs_internal();
    }
    invalidate_saved_outfits_cache();
    invalidate_live_outfits_cache();
    invalidate_preset_summaries_cache();
    let note = state_lock()
        .lock()
        .map(|st| st.status_note.clone())
        .unwrap_or_default();
    if hook::is_installed() {
        format!("Reloaded {rva_cnt} RVAs & {name_cnt} names — {note}")
    } else if !note.is_empty() {
        format!("Reloaded {rva_cnt} RVAs — {note}")
    } else {
        format!("Reloaded {rva_cnt} RVAs & {name_cnt} names")
    }
}

pub fn shutdown() {
    STOP_WATCHER.store(true, Ordering::Release);
    settings_bridge::uninstall();
    protag_swap::uninstall();
    if hook::is_installed() {
        let _ = hook::uninstall();
    }
}

pub fn poll_telemetry_if_due() {
    let (base, rvas) = {
        let mut st = state_lock().lock().unwrap_or_else(|e| e.into_inner());
        if st.title_base == 0 || st.last_poll.elapsed() < Duration::from_millis(250) {
            return;
        }
        st.last_poll = Instant::now();
        (st.title_base, st.rvas.clone())
    };
    let wt = trainer::poll_world_telemetry(base, &rvas);
    if let Some((h, m, _)) = wt.clock_hms {
        hook::store_cached_world_clock_hm(h, m);
    }
    // NEVER invoke GTA VI's `get_ped_health_comp` from the Input Polling Thread (`F4`) or
    // D3D12 Present Thread: its lazy allocator (`create=1` -> `0x0052a0ba`) dereferences RAGE9 TLS
    // `gs:[0x58]`, which is NULL on non-engine threads (instant `0xC0000005` / `exit -1073741819`).
    // Read the lock-free snapshot refreshed strictly on GTA VI's main simulation thread instead.
    let hp = if wt.ped_ptr > 0x10000 {
        hook::cached_player_health()
    } else {
        None
    };
    let wanted = hook::wanted_points_diag(base, &rvas).0;
    let mut st = state_lock().lock().unwrap_or_else(|e| e.into_inner());
    st.last_telemetry = wt;
    st.last_health = hp;
    st.last_wanted = wanted;
}

pub fn status() -> TrainerStatus {
    let st = state_lock().lock().unwrap_or_else(|e| e.into_inner());
    let m1 = hook::active_loop_mask();
    let m2 = hook::active_loop_mask_ex();
    TrainerStatus {
        rvas_loaded: st.rvas.loaded,
        rva_count: st.rvas.populated_count(),
        attached: hook::is_installed(),
        title_base: st.title_base,
        ticks: hook::tick_count(),
        world: st.last_telemetry.clone(),
        health: st.last_health,
        wanted_level: st.last_wanted,
        active_cheats: (m1.count_ones() + m2.count_ones()) as usize,
        vehicle_count: st.vehicles.len(),
        weapon_count: st.weapons.len(),
        ped_count: st.peds.len(),
        weather_count: st.weathers.len(),
        location_count: st.locations.len(),
        bookmark_count: st.bookmarks.len(),
        status_note: st.status_note.clone(),
    }
}

pub fn vehicles() -> Vec<CheatVehicleEntry> {
    state_lock()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .vehicles
        .clone()
}

pub fn weapons() -> Vec<WeaponCatalogEntry> {
    state_lock()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .weapons
        .clone()
}

pub fn peds() -> Vec<PedCatalogEntry> {
    state_lock()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .peds
        .clone()
}

pub fn weathers() -> Vec<WeatherCatalogEntry> {
    state_lock()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .weathers
        .clone()
}

pub fn locations() -> Vec<LocationEntry> {
    state_lock()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .locations
        .clone()
}

pub fn bookmarks() -> Vec<menu::SavedCoord> {
    state_lock()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .bookmarks
        .clone()
}

pub fn save_current_bookmark() -> Result<String, String> {
    let (dir, xyz, mut list) = {
        let st = state_lock().lock().unwrap_or_else(|e| e.into_inner());
        let Some(xyz) = st.last_telemetry.player_xyz else {
            return Err("Load into world first to save coordinates".into());
        };
        (st.stuff_dir.clone(), xyz, st.bookmarks.clone())
    };
    let name = format!(
        "Spot #{} ({:.0}, {:.0})",
        list.len() + 1,
        xyz[0],
        xyz[1]
    );
    list.push(menu::SavedCoord {
        name: name.clone(),
        coords: xyz,
    });
    trainer::save_favourites(&dir, &list).map_err(|e| format!("Save bookmark failed: {e}"))?;
    let mut st = state_lock().lock().unwrap_or_else(|e| e.into_inner());
    st.bookmarks = list;
    Ok(format!("Saved bookmark: {name}"))
}

#[inline]
pub fn enqueue(cmd: MainThreadCmd) -> bool {
    hook::enqueue(cmd)
}

#[inline]
pub fn set_loop(bit: u64, on: bool) {
    hook::set_loop_bit(bit, on);
}

#[inline]
pub fn is_loop(bit: u64) -> bool {
    (hook::active_loop_mask() & bit) != 0
}

#[inline]
pub fn set_loop_ex(bit: u64, on: bool) {
    let cur = hook::active_loop_mask_ex();
    let next = if on { cur | bit } else { cur & !bit };
    hook::set_loop_mask_ex(next);
}

#[inline]
pub fn is_loop_ex(bit: u64) -> bool {
    (hook::active_loop_mask_ex() & bit) != 0
}

#[inline]
pub fn sync_menu_open(open: bool) {
    menu::BRIDGE.menu_open.store(open, Ordering::Relaxed);
}

#[inline]
pub fn sync_gamepad(buttons: u32, lt: u8, rt: u8, lx: f32, ly: f32) {
    menu::BRIDGE.pad_buttons.store(buttons, Ordering::Relaxed);
    menu::BRIDGE.pad_lt_u8.store(u32::from(lt), Ordering::Relaxed);
    menu::BRIDGE.pad_rt_u8.store(u32::from(rt), Ordering::Relaxed);
    menu::BRIDGE.pad_lx_bits.store(lx.to_bits(), Ordering::Relaxed);
    menu::BRIDGE.pad_ly_bits.store(ly.to_bits(), Ordering::Relaxed);
}

pub fn reset_all_to_vanilla() {
    let had_pswap = protag_swap::has_active_swap();
    let pswap_installed = protag_swap::is_installed();
    protag_swap::reset_both_to_default();
    hook::set_reset_vanilla_restore_outfit(!had_pswap && !pswap_installed);
    hook::set_loop_mask(0);
    hook::set_loop_mask_ex(0);
    hook::set_fun_gun_mode(0);
    hook::set_weapon_damage_mult(1.0);
    hook::set_veh_power_mult(1.0);
    let _ = hook::enqueue(MainThreadCmd::ResetAllToVanilla);
}

#[cfg(windows)]
fn read_bytes_fallback(addr: usize, dst: &mut [u8]) -> bool {
    if addr < 0x10000 || dst.is_empty() {
        return false;
    }
    if trainer::safe_read_bytes(addr, dst) {
        return true;
    }
    use windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory;
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    let mut got = 0usize;
    let ok = unsafe {
        ReadProcessMemory(
            GetCurrentProcess(),
            addr as *const _,
            dst.as_mut_ptr().cast(),
            dst.len(),
            &mut got,
        ) != 0
    };
    ok && got == dst.len()
}

#[cfg(windows)]
fn callsite_rva_matches(base: usize, site_rva: u64, target_rva: u64) -> bool {
    if base < 0x10000 || site_rva == 0 || target_rva == 0 {
        return false;
    }
    let callsite = base.wrapping_add(site_rva as usize);
    let expected = base.wrapping_add(target_rva as usize);
    let mut bytes = [0u8; 5];
    if !read_bytes_fallback(callsite, &mut bytes) || bytes[0] != 0xE8 {
        return false;
    }
    let rel32 = i32::from_le_bytes([bytes[1], bytes[2], bytes[3], bytes[4]]);
    let actual = ((callsite + 5) as isize).wrapping_add(rel32 as isize) as usize;
    actual == expected
}

/// Counts how many of the 5 independent secondary `CALL rel32` signatures in `rvas` match at `base`.
#[cfg(windows)]
fn count_secondary_rva_matches(base: usize, rvas: &RvaTable) -> usize {
    let pairs = [
        (rvas.pause_safe_tick_callsite, rvas.pause_safe_tick_orig_target),
        (rvas.cam_update_callsite, rvas.cam_update_orig_target),
        (rvas.ped_factory_callsite_1, rvas.ped_factory_orig_target),
        (rvas.dress_ped_callsite_1, rvas.dress_ped_orig_target),
        (rvas.skin_mtx_callsite, rvas.skin_mtx_orig_target),
    ];
    pairs
        .into_iter()
        .filter(|&(site, target)| callsite_rva_matches(base, site, target))
        .count()
}

/// Verifies that `base` is the mapped GTA VI 1.0.2.1 title image matching `rvas`.
///
/// Fast path: exact untouched `main_tick_callsite -> main_tick_orig_target`.
/// Coexistence path: if another mod/trainer already patched `main_tick_callsite`, requires at
/// least 2 of the 5 independent secondary `CALL rel32` RVA signatures to match (`< 2^-80` false
/// positive probability).
#[cfg(windows)]
pub fn verify_title_image_base(base: usize, rvas: &RvaTable) -> bool {
    if !rvas.loaded || base < 0x10000 {
        return false;
    }
    if callsite_rva_matches(base, rvas.main_tick_callsite, rvas.main_tick_orig_target) {
        return true;
    }
    count_secondary_rva_matches(base, rvas) >= 2
}

#[cfg(not(windows))]
pub fn verify_title_image_base(_base: usize, _rvas: &RvaTable) -> bool {
    false
}

#[cfg(windows)]
fn is_title_module_name(lower_name: &str) -> bool {
    lower_name.starts_with("larp-image-")
        || lower_name.starts_with("clancy-image-")
        || lower_name.starts_with("victory-image-")
        || lower_name.starts_with("darner-image-")
        || lower_name.starts_with("foxhunter-image-")
        || lower_name.starts_with("vodka-image-")
        || lower_name.contains("-image-")
        || lower_name.contains("game_scarlett")
        || lower_name.contains("gta6")
        || lower_name.contains("gtavi")
}

#[cfg(windows)]
fn enum_process_modules_all() -> Vec<*mut std::ffi::c_void> {
    use windows_sys::Win32::System::ProcessStatus::{
        K32EnumProcessModules, K32EnumProcessModulesEx, LIST_MODULES_ALL,
    };
    use windows_sys::Win32::System::Threading::GetCurrentProcess;

    let proc = unsafe { GetCurrentProcess() };
    let ptr_sz = std::mem::size_of::<*mut std::ffi::c_void>();
    let mut cap = 2048usize;
    for _ in 0..3 {
        let mut mods: Vec<*mut std::ffi::c_void> = vec![std::ptr::null_mut(); cap];
        let mut needed = 0u32;
        let ok = unsafe {
            K32EnumProcessModulesEx(
                proc,
                mods.as_mut_ptr(),
                (mods.len() * ptr_sz) as u32,
                &mut needed,
                LIST_MODULES_ALL,
            ) != 0
                || K32EnumProcessModules(
                    proc,
                    mods.as_mut_ptr(),
                    (mods.len() * ptr_sz) as u32,
                    &mut needed,
                ) != 0
        };
        if !ok {
            return Vec::new();
        }
        let count = needed as usize / ptr_sz;
        if count <= mods.len() {
            mods.truncate(count);
            return mods;
        }
        cap = count.min(32_768);
    }
    Vec::new()
}

#[cfg(windows)]
fn module_basename_lower(hmod: *mut std::ffi::c_void) -> Option<String> {
    use windows_sys::Win32::System::LibraryLoader::GetModuleFileNameW;
    if hmod.is_null() {
        return None;
    }
    let mut buf = [0u16; 512];
    let len = unsafe { GetModuleFileNameW(hmod, buf.as_mut_ptr(), buf.len() as u32) as usize };
    if len == 0 || len >= buf.len() {
        return None;
    }
    let full = String::from_utf16_lossy(&buf[..len]);
    let base = full.rsplit(['\\', '/']).next().unwrap_or(&full);
    Some(base.to_ascii_lowercase())
}

#[cfg(windows)]
fn module_image_size(hmod: *mut std::ffi::c_void) -> usize {
    use windows_sys::Win32::System::ProcessStatus::{K32GetModuleInformation, MODULEINFO};
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    if hmod.is_null() {
        return 0;
    }
    let mut mi = MODULEINFO::default();
    let ok = unsafe {
        K32GetModuleInformation(
            GetCurrentProcess(),
            hmod,
            &mut mi,
            std::mem::size_of::<MODULEINFO>() as u32,
        ) != 0
    };
    if ok { mi.SizeOfImage as usize } else { 0 }
}

/// Scans the current process to locate the mapped `game_scarlett_master.exe` image base matching
/// `rvas` (either untouched `main_tick_callsite` OR >= 2 independent secondary RVA signatures
/// when another mod/trainer already hooked `main_tick_callsite`).
#[cfg(windows)]
pub fn auto_detect_title_image_base(rvas: &RvaTable) -> Option<usize> {
    if !rvas.loaded || rvas.main_tick_callsite == 0 || rvas.main_tick_orig_target == 0 {
        return None;
    }
    let matches_base = |base: usize| -> bool { verify_title_image_base(base, rvas) };

    let main_mod = unsafe {
        windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(std::ptr::null()) as usize
    };
    if matches_base(main_mod) {
        return Some(main_mod);
    }

    // 1. Enumerate all loaded modules; check known title image names first for instant O(1) hit.
    let mods = enum_process_modules_all();
    let mut deferred: Vec<usize> = Vec::with_capacity(mods.len());
    for &h in &mods {
        let b = h as usize;
        if b < 0x10000 || b == main_mod {
            continue;
        }
        if module_basename_lower(h).is_some_and(|n| is_title_module_name(&n)) {
            if matches_base(b) {
                return Some(b);
            }
        } else {
            deferred.push(b);
        }
    }
    for b in deferred {
        if matches_base(b) {
            return Some(b);
        }
    }

    // 2. Preferred Xbox Series / PE base fast check.
    const PREFERRED_TITLE_BASE: usize = 0x1_4000_0000;
    if PREFERRED_TITLE_BASE != main_mod && matches_base(PREFERRED_TITLE_BASE) {
        return Some(PREFERRED_TITLE_BASE);
    }

    // 3. Full VirtualQuery address-space fallback (covers manually mapped or header-stripped images).
    use windows_sys::Win32::System::Memory::{
        MEM_COMMIT, MEM_IMAGE, MEMORY_BASIC_INFORMATION, PAGE_GUARD, PAGE_NOACCESS, VirtualQuery,
    };
    let check_pe = |cand: usize| -> bool {
        if cand < 0x10000 || cand == main_mod || (cand & 0xFFFF) != 0 {
            return false;
        }
        let mut dos = [0u8; 64];
        if !read_bytes_fallback(cand, &mut dos) || dos[0] != b'M' || dos[1] != b'Z' {
            return false;
        }
        let e_lfanew = u32::from_le_bytes([dos[0x3C], dos[0x3D], dos[0x3E], dos[0x3F]]);
        if !(0x40..0x4000).contains(&e_lfanew) {
            return false;
        }
        let mut sig = [0u8; 4];
        if !read_bytes_fallback(cand.wrapping_add(e_lfanew as usize), &mut sig) {
            return false;
        }
        u32::from_le_bytes(sig) == 0x0000_4550 && matches_base(cand)
    };

    let mut cur: usize = 0x10000;
    let mut mbi = MEMORY_BASIC_INFORMATION::default();
    let max_addr: usize = 0x0000_7FFF_FFFF_0000;
    let mut probed = 0usize;
    let mut last_alloc = 0usize;
    while cur < max_addr && probed < 524_288 {
        probed += 1;
        let n = unsafe {
            VirtualQuery(
                cur as *const _,
                &mut mbi,
                std::mem::size_of::<MEMORY_BASIC_INFORMATION>(),
            )
        };
        if n == 0 || mbi.RegionSize == 0 {
            break;
        }
        let region_base = mbi.BaseAddress as usize;
        let alloc_base = mbi.AllocationBase as usize;
        let readable = mbi.State == MEM_COMMIT
            && (mbi.Protect & (PAGE_NOACCESS | PAGE_GUARD)) == 0
            && mbi.Protect != 0;
        if readable {
            if (region_base & 0xFFFF) == 0 && check_pe(region_base) {
                return Some(region_base);
            }
            if alloc_base != 0 && alloc_base != last_alloc {
                last_alloc = alloc_base;
                if (alloc_base & 0xFFFF) == 0
                    && (check_pe(alloc_base)
                        || ((mbi.Type == MEM_IMAGE || mbi.RegionSize >= 16 * 1024 * 1024)
                            && matches_base(alloc_base)))
                {
                    return Some(alloc_base);
                }
            }
        }
        let next = region_base.saturating_add(mbi.RegionSize);
        if next <= cur {
            break;
        }
        cur = next;
    }
    None
}

/// Produces a concise, actionable diagnostic message if a large `larp-image-*` / `game_scarlett*`
/// module is loaded in the process but failed RVA signature validation (e.g. different game build).
#[cfg(windows)]
fn diagnose_title_scan(rvas: &RvaTable) -> Option<String> {
    if !rvas.loaded || rvas.main_tick_callsite == 0 {
        return None;
    }
    for h in enum_process_modules_all() {
        let Some(name) = module_basename_lower(h) else {
            continue;
        };
        if !is_title_module_name(&name) {
            continue;
        }
        let img_sz = module_image_size(h);
        if img_sz > 0 && img_sz < 32 * 1024 * 1024 {
            continue;
        }
        let base = h as usize;
        let sec = count_secondary_rva_matches(base, rvas);
        let callsite = base.wrapping_add(rvas.main_tick_callsite as usize);
        let mut bytes = [0u8; 5];
        let bytes_desc = if read_bytes_fallback(callsite, &mut bytes) {
            format!(
                "{:02X} {:02X} {:02X} {:02X} {:02X}",
                bytes[0], bytes[1], bytes[2], bytes[3], bytes[4]
            )
        } else {
            "unreadable".into()
        };
        return Some(format!(
            "Build mismatch: {name} @ 0x{base:X} ({sec}/5 sigs, +0x{:X}=[{bytes_desc}]) — needs GTA VI 1.0.2.1",
            rvas.main_tick_callsite
        ));
    }
    None
}

#[cfg(not(windows))]
fn diagnose_title_scan(_rvas: &RvaTable) -> Option<String> {
    None
}

#[cfg(not(windows))]
pub fn auto_detect_title_image_base(_rvas: &RvaTable) -> Option<usize> {
    None
}

#[cfg(test)]
mod outfit_cache_tests {
    use super::*;

    #[test]
    fn saved_outfits_cache_serves_memory_and_invalidates_on_save_and_delete() {
        let dir = std::env::temp_dir().join(format!(
            "m0_outfit_cache_test_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        {
            let mut st = state_lock().lock().unwrap_or_else(|e| e.into_inner());
            st.stuff_dir = dir.clone();
        }
        invalidate_saved_outfits_cache();
        assert!(saved_outfits().is_empty());

        // Creating a file externally while cached returns the cached snapshot (no disk I/O),
        // proving `saved_outfits()` serves from memory on the render thread.
        let external = SavedOutfit {
            name: "ExternalLook".into(),
            seed: 0,
            outfit_handle: 0,
            metaped_type: 0,
            items: Vec::new(),
            body_fat: 0.0,
            body_muscle: 0.0,
            body_height_cm: 180,
            player_scale: 1.0,
            granular_morphs: Vec::new(),
        };
        trainer::save_outfit(&dir, &external).unwrap();
        assert!(
            saved_outfits().is_empty(),
            "cached saved_outfits() must not hit disk on every render tick"
        );

        // Saving via the public API invalidates the cache immediately.
        let created = save_current_look(Some("PlayerLook"), 0.0, 0.0, 180, 1.0).unwrap();
        assert_eq!(created, "PlayerLook");
        let after_save = saved_outfits();
        assert!(after_save.iter().any(|n| n == "PlayerLook"));
        assert!(after_save.iter().any(|n| n == "ExternalLook"));

        // Deleting via the public API also invalidates the cache immediately.
        delete_saved_look("PlayerLook").unwrap();
        let after_del = saved_outfits();
        assert!(!after_del.iter().any(|n| n == "PlayerLook"));
        assert!(after_del.iter().any(|n| n == "ExternalLook"));

        // Cached live_or_catalog_outfits() tracks `(outfit_handle, skin_swap_seq)` so any
        // protagonist swap, skin change, or mid-session savegame load invalidates automatically!
        invalidate_live_outfits_cache();
        let a = live_or_catalog_outfits();
        let b = live_or_catalog_outfits();
        assert_eq!(a, b);
        {
            let lock = LIVE_OUTFITS_CACHE.get().unwrap().lock().unwrap();
            let entry = lock.as_ref().expect("cache populated");
            assert_eq!(entry.outfit_handle, 0);
            assert_eq!(entry.skin_swap_seq, 0);
        }
        invalidate_live_outfits_cache();
        assert!(LIVE_OUTFITS_CACHE.get().unwrap().lock().unwrap().is_none());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
