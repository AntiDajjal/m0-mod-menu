#![allow(dead_code, unused_imports, unused_variables, clippy::all)]

#[macro_export]
macro_rules! tr_noop {
    ($($tt:tt)*) => {};
}

pub mod config;
pub mod coop;
pub mod hook;
pub mod menu;
pub mod names;
pub mod plugins;
pub mod protag_swap;
pub mod scripts;
pub mod trainer;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

static TK_WHEEL_CAPTURE: AtomicBool = AtomicBool::new(false);
static TK_WHEEL_DELTA: AtomicI32 = AtomicI32::new(0);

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

pub use hook::MainThreadCmd;
pub use names::LocationEntry;
pub use trainer::{
    CheatVehicleEntry, PedCatalogEntry, RvaTable, WEAPON_CATEGORIES, WeaponCatalogEntry,
    WeatherCatalogEntry, WorldTelemetry,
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

fn state_lock() -> &'static Mutex<EngineState> {
    STATE.get_or_init(|| {
        let dir = config::resolve_stuff_dir();
        let _ = names::reload(&dir);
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

        let rvas_opt = {
            let st = state_lock().lock().unwrap_or_else(|e| e.into_inner());
            st.rvas.loaded.then(|| st.rvas.clone())
        };
        if let Some(rvas) = rvas_opt
            && let Some(base) = auto_detect_title_image_base(&rvas)
        {
            match hook::install(base as u64, &rvas) {
                Ok(()) => {
                    {
                        let mut st = state_lock().lock().unwrap_or_else(|e| e.into_inner());
                        st.title_base = base as u64;
                        st.attached = true;
                        st.status_note = format!("Attached @ 0x{base:X}");
                    }
                    // Give the game 1.5s to finish initializing pools, then install built-in
                    // Protagonist Swap hooks and scan live catalogs.
                    std::thread::sleep(Duration::from_millis(1500));
                    let _ = protag_swap::try_install(base);
                    refresh_catalogs_internal();
                }
                Err(e) => {
                    let mut st = state_lock().lock().unwrap_or_else(|e| e.into_inner());
                    st.status_note = format!("Hook pending: {e}");
                }
            }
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
    if hook::is_installed() {
        refresh_catalogs_internal();
    }
    format!("Reloaded {rva_cnt} RVAs & {name_cnt} names")
}

pub fn shutdown() {
    STOP_WATCHER.store(true, Ordering::Release);
    protag_swap::uninstall();
    if hook::is_installed() {
        let _ = hook::uninstall();
    }
}

pub fn poll_telemetry_if_due() {
    let (base, rvas) = {
        let mut st = state_lock().lock().unwrap_or_else(|e| e.into_inner());
        if !st.attached || st.title_base == 0 || st.last_poll.elapsed() < Duration::from_millis(250)
        {
            return;
        }
        st.last_poll = Instant::now();
        (st.title_base, st.rvas.clone())
    };
    let wt = trainer::poll_world_telemetry(base, &rvas);
    let hp = if wt.ped_ptr > 0x10000 {
        hook::ensure_read_ped_health(base, &rvas, wt.ped_ptr)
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
    hook::set_loop_mask(0);
    hook::set_loop_mask_ex(0);
    hook::set_fun_gun_mode(0);
    hook::set_weapon_damage_mult(1.0);
    hook::set_veh_power_mult(1.0);
    let _ = hook::enqueue(MainThreadCmd::ResetAllToVanilla);
}

/// Scans the current process to locate the mapped `game_scarlett_master.exe` image base matching
/// `rvas.main_tick_callsite -> rvas.main_tick_orig_target`.
#[cfg(windows)]
pub fn auto_detect_title_image_base(rvas: &RvaTable) -> Option<usize> {
    if !rvas.loaded || rvas.main_tick_callsite == 0 || rvas.main_tick_orig_target == 0 {
        return None;
    }
    let matches_base = |base: usize| -> bool {
        if base < 0x10000 {
            return false;
        }
        let callsite = base.wrapping_add(rvas.main_tick_callsite as usize);
        let expected = base.wrapping_add(rvas.main_tick_orig_target as usize);
        if trainer::safe_read::<u8>(callsite) != Some(0xE8) {
            return false;
        }
        let Some(rel32) = trainer::safe_read::<i32>(callsite + 1) else {
            return false;
        };
        let actual = ((callsite + 5) as isize).wrapping_add(rel32 as isize) as usize;
        actual == expected
    };

    let main_mod = unsafe {
        windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(std::ptr::null()) as usize
    };
    if matches_base(main_mod) {
        return Some(main_mod);
    }

    {
        use windows_sys::Win32::System::ProcessStatus::K32EnumProcessModules;
        use windows_sys::Win32::System::Threading::GetCurrentProcess;
        let mut mods: Vec<*mut std::ffi::c_void> = vec![std::ptr::null_mut(); 2048];
        let mut needed = 0u32;
        let ok = unsafe {
            K32EnumProcessModules(
                GetCurrentProcess(),
                mods.as_mut_ptr(),
                (mods.len() * std::mem::size_of::<*mut std::ffi::c_void>()) as u32,
                &mut needed,
            ) != 0
        };
        if ok {
            let count = (needed as usize / std::mem::size_of::<*mut std::ffi::c_void>())
                .min(mods.len());
            for &h in &mods[..count] {
                let b = h as usize;
                if b >= 0x10000 && b != main_mod && matches_base(b) {
                    return Some(b);
                }
            }
        }
    }

    const PREFERRED_TITLE_BASE: usize = 0x1_4000_0000;
    if PREFERRED_TITLE_BASE != main_mod && matches_base(PREFERRED_TITLE_BASE) {
        return Some(PREFERRED_TITLE_BASE);
    }

    use windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory;
    use windows_sys::Win32::System::Memory::{
        MEM_COMMIT, MEMORY_BASIC_INFORMATION, PAGE_GUARD, PAGE_NOACCESS, VirtualQuery,
    };
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    let proc = unsafe { GetCurrentProcess() };
    let check_pe = |cand: usize| -> bool {
        if cand < 0x10000 || cand == main_mod || (cand & 0xFFFF) != 0 {
            return false;
        }
        let mut dos = [0u8; 64];
        let mut got = 0usize;
        let ok = unsafe {
            ReadProcessMemory(
                proc,
                cand as *const _,
                dos.as_mut_ptr().cast(),
                dos.len(),
                &mut got,
            ) != 0
        };
        if !ok || got < 64 || dos[0] != b'M' || dos[1] != b'Z' {
            return false;
        }
        let e_lfanew = u32::from_le_bytes([dos[0x3C], dos[0x3D], dos[0x3E], dos[0x3F]]);
        if !(0x40..0x4000).contains(&e_lfanew) {
            return false;
        }
        let mut sig = 0u32;
        let mut sig_got = 0usize;
        let sig_ok = unsafe {
            ReadProcessMemory(
                proc,
                cand.wrapping_add(e_lfanew as usize) as *const _,
                (&mut sig as *mut u32).cast(),
                4,
                &mut sig_got,
            ) != 0
        };
        sig_ok && sig_got == 4 && sig == 0x0000_4550 && matches_base(cand)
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
            if alloc_base != region_base && alloc_base != last_alloc {
                last_alloc = alloc_base;
                if (alloc_base & 0xFFFF) == 0 && check_pe(alloc_base) {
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

#[cfg(not(windows))]
pub fn auto_detect_title_image_base(_rvas: &RvaTable) -> Option<usize> {
    None
}
