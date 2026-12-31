//! Quick shortcuts: one controller combo or key runs one trainer action, menu closed.
//!
//! Set in `M0ModMenu\trainer\QuickShortcuts.ini` (made on first launch). Changes are picked up
//! within 2 seconds, even in game. A controller bind fires only when exactly those buttons are held;
//! a bind that overlaps M0's own controller shortcuts is ignored.

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};

use crate::gamepad::{
    PAD_A, PAD_ALL_VALID, PAD_B, PAD_BACK, PAD_DPAD_DOWN, PAD_DPAD_LEFT, PAD_DPAD_RIGHT, PAD_DPAD_UP,
    PAD_L3, PAD_LB, PAD_LT, PAD_R3, PAD_RB, PAD_RT, PAD_START, PAD_X, PAD_Y,
};
use crate::trainer_ui::TrainerAction;

pub const FILE_NAME: &str = "QuickShortcuts.ini";

/// `(id, description, default controller bind)`.
const ACTIONS: &[(&str, &str, &str)] = &[
    ("repair", "Repair & wash the car you're in", "LB + D-Down"),
    ("max_performance", "Max Performance Upgrade", "Off"),
    ("fill_nitrous", "Fill Nitrous", "Off"),
    ("infinite_nitrous", "Infinite Nitrous on/off", "Off"),
    ("flip", "Flip the car upright", "Off"),
    ("heal", "Heal and repair everything", "Off"),
    ("infinite_focus", "Infinite Focus on/off", "Off"),
    ("iron_man_mode", "Iron Man Mode on/off", "Off"),
    ("iron_man_flight", "Iron Man Flight on/off", "Off"),
    ("iron_man_repulsor", "Fire Iron Man Repulsor Blast", "Off"),
    ("clear_wanted", "Clear your wanted level", "Off"),
    ("silencers_on", "Silencers On", "Off"),
    ("silencers_off", "Silencers Off", "Off"),
    ("keep_silencers", "Keep Silencers On on/off", "Off"),
    ("stealth_kit", "Equip the Stealth Kit (silenced)", "Off"),
    ("my_loadout_1", "Equip My Loadout 1", "Off"),
];

fn action_for(id: &str) -> Option<TrainerAction> {
    Some(match id {
        "repair" => TrainerAction::RepairAndWashVeh,
        "max_performance" => TrainerAction::MaxUpgradeVeh,
        "fill_nitrous" => TrainerAction::FillNitrous,
        "infinite_nitrous" => TrainerAction::ToggleInfiniteNitrous,
        "flip" => TrainerAction::FlipVehUpright,
        "heal" => TrainerAction::HealAndRepairAll,
        "infinite_focus" => TrainerAction::ToggleInfiniteFocus,
        "iron_man_mode" => TrainerAction::ToggleIronManMode,
        "iron_man_flight" => TrainerAction::ToggleIronManFlight,
        "iron_man_repulsor" => TrainerAction::IronManRepulsorBlast,
        "clear_wanted" => TrainerAction::ClearWantedNow,
        "silencers_on" => TrainerAction::SilencersOn,
        "silencers_off" => TrainerAction::SilencersOff,
        "keep_silencers" => TrainerAction::ToggleKeepSilencers,
        "stealth_kit" => TrainerAction::EquipReadyKit(m0_trainer_engine::my_lists::STEALTH_KIT as u8),
        "my_loadout_1" => TrainerAction::EquipMyLoadout(0),
        _ => return None,
    })
}

const PAD_NAMES: &[(&str, u32)] = &[
    ("LB", PAD_LB),
    ("RB", PAD_RB),
    ("LT", PAD_LT),
    ("RT", PAD_RT),
    ("A", PAD_A),
    ("B", PAD_B),
    ("X", PAD_X),
    ("Y", PAD_Y),
    ("D-UP", PAD_DPAD_UP),
    ("D-DOWN", PAD_DPAD_DOWN),
    ("D-LEFT", PAD_DPAD_LEFT),
    ("D-RIGHT", PAD_DPAD_RIGHT),
    ("LS", PAD_L3),
    ("RS", PAD_R3),
    ("VIEW", PAD_BACK),
    ("MENU", PAD_START),
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct KeyBind {
    pub vk: i32,
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
}

#[derive(Clone, Debug, Default)]
struct Bind {
    id: &'static str,
    pad: u32,
    key: Option<KeyBind>,
}

#[derive(Default)]
struct State {
    binds: Vec<Bind>,
    loaded: bool,
    mtime: Option<SystemTime>,
    last_check: Option<Instant>,
    prev_pad: u32,
    prev_keys: Vec<bool>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn file_path() -> PathBuf {
    m0_trainer_engine::config::resolve_stuff_dir().join(FILE_NAME)
}

/// Parses a controller bind such as `LB + RB + D-Down` (`Off` or empty = 0).
pub fn parse_pad(raw: &str) -> Option<u32> {
    let s = raw.trim();
    if s.is_empty() || s.eq_ignore_ascii_case("off") {
        return Some(0);
    }
    let mut mask = 0u32;
    for part in s.split('+') {
        let name = part.trim().to_ascii_uppercase().replace(' ', "");
        let bit = PAD_NAMES.iter().find(|(n, _)| *n == name).map(|&(_, b)| b)?;
        mask |= bit;
    }
    Some(mask)
}

fn vk_for(name: &str) -> Option<i32> {
    let n = name.trim().to_ascii_uppercase();
    if let Some(rest) = n.strip_prefix('F')
        && let Ok(v) = rest.parse::<i32>()
        && (1..=24).contains(&v)
    {
        return Some(0x70 + v - 1);
    }
    if let Some(rest) = n.strip_prefix("NUMPAD")
        && let Ok(v) = rest.parse::<i32>()
        && (0..=9).contains(&v)
    {
        return Some(0x60 + v);
    }
    if n.len() == 1 {
        let c = n.as_bytes()[0];
        if c.is_ascii_uppercase() || c.is_ascii_digit() {
            return Some(i32::from(c));
        }
    }
    Some(match n.as_str() {
        "INSERT" | "INS" => 0x2D,
        "DELETE" | "DEL" => 0x2E,
        "HOME" => 0x24,
        "END" => 0x23,
        "PAGEUP" | "PGUP" => 0x21,
        "PAGEDOWN" | "PGDN" => 0x22,
        "SPACE" => 0x20,
        "UP" => 0x26,
        "DOWN" => 0x28,
        "LEFT" => 0x25,
        "RIGHT" => 0x27,
        _ => return None,
    })
}

/// Parses a key bind such as `Ctrl+F2`, `Shift+Insert` or `Numpad5` (`Off` or empty = none).
pub fn parse_key(raw: &str) -> Option<Option<KeyBind>> {
    let s = raw.trim();
    if s.is_empty() || s.eq_ignore_ascii_case("off") {
        return Some(None);
    }
    let mut kb = KeyBind::default();
    let parts: Vec<&str> = s.split('+').map(str::trim).filter(|p| !p.is_empty()).collect();
    let (key, mods) = parts.split_last()?;
    for m in mods {
        match m.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => kb.ctrl = true,
            "shift" => kb.shift = true,
            "alt" => kb.alt = true,
            _ => return None,
        }
    }
    kb.vk = vk_for(key)?;
    Some(Some(kb))
}

/// `true` when `mask` contains one of M0's own controller shortcuts (open menu, trainer, waypoint, registered ride).
fn clashes_with_m0(mask: u32) -> bool {
    let own = [
        crate::open_pad_mask(),
        crate::trainer_pad_mask(),
        crate::waypoint_pad_mask(),
        crate::deliver_veh_pad_mask(),
        crate::gamepad::DEFAULT_OPEN_PAD,
        crate::gamepad::DEFAULT_TRAINER_PAD,
        crate::gamepad::DEFAULT_WAYPOINT_PAD,
    ];
    own.iter().any(|&m| m != 0 && (mask & m) == m)
}

pub fn render_default() -> String {
    let mut s = String::from(
        "; M0 quick shortcuts. Saved changes work within 2 seconds, even in game.\r\n\
         ; Controller: buttons joined with +. Names: LB RB LT RT A B X Y D-Up D-Down D-Left D-Right\r\n\
         ;   LS RS View Menu. A bind fires only when exactly those buttons are held.\r\n\
         ;   Avoid anything with LB + D-Right, LB + D-Up or LB + D-Left (M0's own shortcuts).\r\n\
         ; Keyboard: a key, optionally with Ctrl+ Shift+ Alt+ (F11, Ctrl+F2, Shift+Insert, Numpad5).\r\n\
         ;   Keys larp, VISE and M0 already use: F1-F10, F12, Insert, Ctrl+F11.\r\n\
         ; Off = not used.\r\n",
    );
    for (id, label, pad) in ACTIONS {
        s.push_str(&format!("\r\n; {label}\r\n{id}_pad = {pad}\r\n{id}_key = Off\r\n"));
    }
    s
}

fn parse_file(text: &str) -> Vec<Bind> {
    let mut binds: Vec<Bind> = ACTIONS
        .iter()
        .map(|&(id, _, _)| Bind { id, pad: 0, key: None })
        .collect();
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let k = k.trim().to_ascii_lowercase();
        if let Some(id) = k.strip_suffix("_pad") {
            if let (Some(b), Some(mask)) = (binds.iter_mut().find(|b| b.id == id), parse_pad(v))
                && !clashes_with_m0(mask)
            {
                b.pad = mask;
            }
        } else if let Some(id) = k.strip_suffix("_key")
            && let (Some(b), Some(key)) = (binds.iter_mut().find(|b| b.id == id), parse_key(v))
        {
            b.key = key;
        }
    }
    binds
}

fn reload_if_changed(st: &mut State) {
    let due = st.last_check.is_none_or(|t| t.elapsed() >= Duration::from_secs(2));
    if st.loaded && !due {
        return;
    }
    st.last_check = Some(Instant::now());
    let path = file_path();
    let mtime = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
    if st.loaded && mtime == st.mtime {
        return;
    }
    let text = match std::fs::read_to_string(&path) {
        Ok(t) => t,
        Err(_) => {
            let t = render_default();
            if let Some(dir) = path.parent()
                && dir.is_dir()
            {
                let _ = std::fs::write(&path, &t);
            }
            t
        }
    };
    st.binds = parse_file(&text);
    st.prev_keys = vec![false; st.binds.len()];
    st.mtime = std::fs::metadata(&path).and_then(|m| m.modified()).ok().or(mtime);
    st.loaded = true;
}

/// A controller bind fires once, when a button press completes it. Letting go of one button of a
/// bigger combo (LB + RB + D-Down down to LB + D-Down) doesn't count.
fn pad_bind_fires(bind: u32, now: u32, prev: u32) -> bool {
    bind != 0 && now == bind && now & !prev != 0
}

/// Polls the binds. `pad` is the controller's held buttons; `key_down(vk)` reads the real keyboard.
/// Returns the actions to run (nothing while the menu is open).
pub fn poll(pad: u32, menu_open: bool, key_down: impl Fn(i32) -> bool) -> Vec<TrainerAction> {
    let mut g = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let st = g.get_or_insert_with(State::default);
    reload_if_changed(st);
    let pad = pad & PAD_ALL_VALID;
    let mut fire = Vec::new();
    let ctrl = key_down(0x11);
    let shift = key_down(0x10);
    let alt = key_down(0x12);
    for (i, b) in st.binds.iter().enumerate() {
        let pad_hit = pad_bind_fires(b.pad, pad, st.prev_pad);
        let key_now = b
            .key
            .is_some_and(|k| key_down(k.vk) && k.ctrl == ctrl && k.shift == shift && k.alt == alt);
        let key_hit = key_now && !st.prev_keys.get(i).copied().unwrap_or(false);
        if let Some(p) = st.prev_keys.get_mut(i) {
            *p = key_now;
        }
        if !menu_open
            && (pad_hit || key_hit)
            && let Some(a) = action_for(b.id)
        {
            fire.push(a);
        }
    }
    st.prev_pad = pad;
    fire
}

/// How many binds are set, for the menu's "Quick Shortcuts" row: `2 ON` or `NONE`.
pub fn summary() -> String {
    let mut g = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let st = g.get_or_insert_with(State::default);
    reload_if_changed(st);
    match st.binds.iter().filter(|b| b.pad != 0 || b.key.is_some()).count() {
        0 => "NONE".into(),
        n => format!("{n} ON"),
    }
}

pub fn any_active() -> bool {
    let mut g = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let st = g.get_or_insert_with(State::default);
    reload_if_changed(st);
    st.binds.iter().any(|b| b.pad != 0 || b.key.is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_pad_binds() {
        assert_eq!(parse_pad("LB + D-Down"), Some(PAD_LB | PAD_DPAD_DOWN));
        assert_eq!(parse_pad("lb+rb+d-down"), Some(PAD_LB | PAD_RB | PAD_DPAD_DOWN));
        assert_eq!(parse_pad("Off"), Some(0));
        assert_eq!(parse_pad("LB + Nope"), None);
    }

    #[test]
    fn parses_key_binds() {
        assert_eq!(parse_key("Ctrl+F2"), Some(Some(KeyBind { vk: 0x71, ctrl: true, shift: false, alt: false })));
        assert_eq!(parse_key("Numpad5"), Some(Some(KeyBind { vk: 0x65, ..KeyBind::default() })));
        assert_eq!(parse_key("Shift+Insert").unwrap().unwrap().vk, 0x2D);
        assert_eq!(parse_key("Off"), Some(None));
        assert_eq!(parse_key("Hyper+F2"), None);
    }

    #[test]
    fn default_file_round_trips() {
        let binds = parse_file(&render_default());
        assert_eq!(binds.len(), ACTIONS.len());
        assert_eq!(binds[0].pad, PAD_LB | PAD_DPAD_DOWN);
        assert!(binds[1..].iter().all(|b| b.pad == 0 && b.key.is_none()));
        assert!(ACTIONS.iter().all(|(id, _, _)| action_for(id).is_some()));
    }

    #[test]
    fn pad_bind_needs_a_fresh_press() {
        let bind = PAD_LB | PAD_DPAD_DOWN;
        assert!(pad_bind_fires(bind, bind, PAD_LB));
        assert!(!pad_bind_fires(bind, bind, bind), "held");
        assert!(!pad_bind_fires(bind, bind, bind | PAD_RB), "let go of RB");
        assert!(!pad_bind_fires(bind, bind | PAD_RB, PAD_LB), "extra button");
        assert!(!pad_bind_fires(0, 0, PAD_LB), "off");
    }

    #[test]
    fn m0_own_binds_are_refused() {
        assert!(clashes_with_m0(PAD_LB | PAD_DPAD_RIGHT));
        assert!(clashes_with_m0(PAD_LB | PAD_RB | PAD_DPAD_LEFT));
        assert!(!clashes_with_m0(PAD_LB | PAD_DPAD_DOWN));
    }
}
