//! Unified Controller & PlayStation DualShock 4 / DualSense Native HID Engine (`v1.0.0`).
//!
//! Powers BOTH the in-game M0 Mod Menu overlay (`src/lib.rs`, `src/menu.rs`) AND the desktop
//! companion launchers (`installer/src/app.rs`, `ui_render.rs`) with zero external crates:
//! - **Xbox / XInput** (`xinput1_4.dll` / `xinput1_3.dll` / `xinput9_1_0.dll`) — Xbox Series/One/360,
//!   DS4Windows, Steam Input, and XInput-compatible controllers.
//! - **Native Sony DualShock 4 & DualSense / Edge HID** (`VID 0x054C` via non-exclusive
//!   `FILE_SHARE_READ | FILE_SHARE_WRITE` overlapped `ReadFile` over USB and Bluetooth) — full
//!   button, D-Pad, analog stick, L2/R2 trigger, **Touchpad Click**, and **DualSense Mute** support
//!   without DS4Windows and without blocking GTA VI's native DualSense trigger handling.
//! - **DirectInput / Multimedia Joystick fallback** (`winmm.dll` `joyGetPosEx`) — catches third-party
//!   DirectInput / DualShock 3 / PlayStation-compatible controllers when neither XInput nor Sony HID
//!   is active.
//! - **Shared Hotkey Capture State Machine** (`PadCaptureState`) — supports any 2-to-3 button chord
//!   (e.g. `L1 + D-Right`, `L1 + R1`, `L3 + R3`, `LB + RB`) or safe single buttons (`Touchpad`,
//!   `Mute`, `Share/View`, `Options/Menu`, `L3`, `R3`) with automatic Xbox vs PlayStation labels.

use std::time::{Duration, Instant};

// ---------------------------------------------------------------------------
// Unified Controller Button Bitmask (bits 0..15 match XINPUT_GAMEPAD.wButtons)
// ---------------------------------------------------------------------------

pub const PAD_DPAD_UP: u32 = 0x0001;
pub const PAD_DPAD_DOWN: u32 = 0x0002;
pub const PAD_DPAD_LEFT: u32 = 0x0004;
pub const PAD_DPAD_RIGHT: u32 = 0x0008;
pub const PAD_START: u32 = 0x0010; // Xbox Menu / PS Options
pub const PAD_BACK: u32 = 0x0020; // Xbox View / PS Share/Create
pub const PAD_L3: u32 = 0x0040;
pub const PAD_R3: u32 = 0x0080;
pub const PAD_LB: u32 = 0x0100; // Xbox LB / PS L1
pub const PAD_RB: u32 = 0x0200; // Xbox RB / PS R1
pub const PAD_A: u32 = 0x1000; // Xbox A / PS Cross
pub const PAD_B: u32 = 0x2000; // Xbox B / PS Circle
pub const PAD_X: u32 = 0x4000; // Xbox X / PS Square
pub const PAD_Y: u32 = 0x8000; // Xbox Y / PS Triangle
pub const PAD_LT: u32 = 0x0001_0000; // Xbox LT / PS L2 (>55% pull)
pub const PAD_RT: u32 = 0x0002_0000; // Xbox RT / PS R2 (>55% pull)
pub const PAD_TOUCHPAD: u32 = 0x0004_0000; // DualShock 4 / DualSense Touchpad Click
pub const PAD_MUTE: u32 = 0x0008_0000; // DualSense Mic Mute

pub const PAD_ALL_VALID: u32 = 0x000F_F3FF;
pub const PAD_SAFE_SINGLE_MASK: u32 =
    PAD_TOUCHPAD | PAD_MUTE | PAD_BACK | PAD_START | PAD_L3 | PAD_R3;

pub const DEFAULT_OPEN_PAD: u32 = PAD_LB | PAD_DPAD_RIGHT; // 0x0108 (LB/L1 + D-Right)
pub const DEFAULT_TRAINER_PAD: u32 = PAD_LB | PAD_DPAD_UP; // 0x0101 (LB/L1 + D-Up)
pub const DEFAULT_WAYPOINT_PAD: u32 = PAD_LB | PAD_DPAD_LEFT; // 0x0104 (LB/L1 + D-Left)

pub const OPEN_PAD_CHOICES: &[u32] = &[
    PAD_LB | PAD_DPAD_RIGHT,
    PAD_LB | PAD_RB,
    PAD_L3 | PAD_R3,
    PAD_LB | PAD_BACK,
    PAD_RB | PAD_DPAD_RIGHT,
    PAD_BACK | PAD_START,
    PAD_TOUCHPAD,
    PAD_LB | PAD_TOUCHPAD,
    PAD_MUTE,
    0,
];

pub const TRAINER_PAD_CHOICES: &[u32] = &[
    PAD_LB | PAD_DPAD_UP,
    PAD_RB | PAD_DPAD_UP,
    PAD_LB | PAD_DPAD_DOWN,
    PAD_L3 | PAD_R3,
    PAD_LB | PAD_RB,
    PAD_TOUCHPAD,
    PAD_RB | PAD_TOUCHPAD,
    PAD_MUTE,
    PAD_BACK | PAD_START,
    0,
];

pub const WAYPOINT_PAD_CHOICES: &[u32] = &[
    PAD_LB | PAD_DPAD_LEFT,
    PAD_RB | PAD_DPAD_LEFT,
    PAD_LB | PAD_DPAD_DOWN,
    PAD_RB | PAD_DPAD_DOWN,
    PAD_L3 | PAD_DPAD_LEFT,
    PAD_TOUCHPAD,
    PAD_MUTE,
    0,
];

pub const DELIVER_VEH_PAD_CHOICES: &[u32] = &[
    0,
    PAD_RB | PAD_DPAD_DOWN,
    PAD_RB | PAD_DPAD_LEFT,
    PAD_RB | PAD_DPAD_RIGHT,
    PAD_RB | PAD_DPAD_UP,
    PAD_LB | PAD_DPAD_DOWN,
    PAD_L3 | PAD_DPAD_RIGHT,
    PAD_L3 | PAD_DPAD_DOWN,
    PAD_TOUCHPAD,
    PAD_MUTE,
];

const TRIGGER_DIGITAL_THRESHOLD: u8 = 140;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum ControllerKind {
    #[default]
    None = 0,
    XInput = 1,
    DualShock4Usb = 2,
    DualShock4Bt = 3,
    DualSenseUsb = 4,
    DualSenseBt = 5,
    DirectInput = 6,
}

impl ControllerKind {
    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::XInput,
            2 => Self::DualShock4Usb,
            3 => Self::DualShock4Bt,
            4 => Self::DualSenseUsb,
            5 => Self::DualSenseBt,
            6 => Self::DirectInput,
            _ => Self::None,
        }
    }

    pub fn is_connected(self) -> bool {
        self != Self::None
    }

    pub fn is_playstation(self) -> bool {
        matches!(
            self,
            Self::DualShock4Usb | Self::DualShock4Bt | Self::DualSenseUsb | Self::DualSenseBt
        )
    }

    pub fn badge(self) -> &'static str {
        match self {
            Self::None => "No Controller",
            Self::XInput => "Xbox / XInput",
            Self::DualShock4Usb => "DualShock 4 (USB)",
            Self::DualShock4Bt => "DualShock 4 (BT)",
            Self::DualSenseUsb => "DualSense (USB)",
            Self::DualSenseBt => "DualSense (BT)",
            Self::DirectInput => "DirectInput Pad",
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct GamepadState {
    pub connected: bool,
    pub kind: ControllerKind,
    pub buttons: u32,
    pub lt: u8,
    pub rt: u8,
    pub lx: f32,
    pub ly: f32,
    pub rx: f32,
    pub ry: f32,
}

impl GamepadState {
    /// Returns the low 16-bit XInput-compatible button mask (`0..15`).
    #[inline]
    pub fn xinput_buttons(&self) -> u16 {
        (self.buttons & 0xFFFF) as u16
    }
}

/// Validates a controller hotkey bitmask:
/// - `0` (Off) is allowed when `allow_off` is true.
/// - Any 2-to-3 button chord is allowed (e.g. `L1 + D-Right`, `L1 + R1`, `L3 + R3`, `LB + A`).
/// - Single special non-navigation buttons (`Touchpad`, `Mute`, `Share/View`, `Options/Menu`,
///   `L3`, `R3`) are allowed standalone; bare face/D-Pad/bumper taps require a chord so in-game
///   movement & menu navigation never misfire.
pub fn is_safe_pad_bind(mask: u32, allow_off: bool) -> bool {
    if mask == 0 {
        return allow_off;
    }
    if (mask & !PAD_ALL_VALID) != 0 {
        return false;
    }
    let count = mask.count_ones();
    if (2..=3).contains(&count) {
        return true;
    }
    count == 1 && (mask & PAD_SAFE_SINGLE_MASK) != 0
}

/// Formats a unified controller bitmask into a human-readable Xbox or PlayStation DualShock/DualSense label.
pub fn pad_bind_display_name(mask: u32, playstation: bool) -> String {
    let clean = mask & PAD_ALL_VALID;
    if clean == 0 {
        return "Off".to_owned();
    }
    let ordered: &[(u32, &str, &str)] = &[
        (PAD_LB, "LB", "L1"),
        (PAD_RB, "RB", "R1"),
        (PAD_LT, "LT", "L2"),
        (PAD_RT, "RT", "R2"),
        (PAD_BACK, "View", "Share"),
        (PAD_START, "Menu", "Options"),
        (PAD_L3, "LS", "L3"),
        (PAD_R3, "RS", "R3"),
        (PAD_TOUCHPAD, "Touchpad", "Touchpad"),
        (PAD_MUTE, "Mute", "Mute"),
        (PAD_DPAD_UP, "D-Up", "D-Up"),
        (PAD_DPAD_DOWN, "D-Down", "D-Down"),
        (PAD_DPAD_LEFT, "D-Left", "D-Left"),
        (PAD_DPAD_RIGHT, "D-Right", "D-Right"),
        (PAD_A, "A", "Cross"),
        (PAD_B, "B", "Circle"),
        (PAD_X, "X", "Square"),
        (PAD_Y, "Y", "Triangle"),
    ];
    let mut parts = Vec::with_capacity(3);
    for &(bit, xb, ps) in ordered {
        if (clean & bit) != 0 {
            parts.push(if playstation { ps } else { xb });
        }
    }
    if parts.is_empty() {
        format!("0x{clean:04X}")
    } else {
        parts.join(" + ")
    }
}

/// Parses a controller hotkey string (`0x0108`, `L1 + D-Right`, `LB+RB`, `Touchpad`, `Off`) into a bitmask.
pub fn parse_pad_bind_name(raw: &str) -> Option<u32> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }
    if let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        return u32::from_str_radix(hex, 16)
            .ok()
            .filter(|&m| (m & !PAD_ALL_VALID) == 0);
    }
    let low = s.to_ascii_lowercase();
    if matches!(low.as_str(), "off" | "none" | "disabled" | "0") {
        return Some(0);
    }
    let mut mask = 0u32;
    for tok in low.split('+') {
        let k = tok.trim().replace([' ', '_', '-'], "");
        let bit = match k.as_str() {
            "lb" | "l1" | "leftbumper" | "leftshoulder" => PAD_LB,
            "rb" | "r1" | "rightbumper" | "rightshoulder" => PAD_RB,
            "lt" | "l2" | "lefttrigger" => PAD_LT,
            "rt" | "r2" | "righttrigger" => PAD_RT,
            "ls" | "l3" | "leftstick" | "leftthumb" => PAD_L3,
            "rs" | "r3" | "rightstick" | "rightthumb" => PAD_R3,
            "back" | "view" | "select" | "share" | "create" => PAD_BACK,
            "start" | "menu" | "options" => PAD_START,
            "touchpad" | "touch" | "pad" | "tp" => PAD_TOUCHPAD,
            "mute" | "mic" => PAD_MUTE,
            "dup" | "dpadup" | "up" => PAD_DPAD_UP,
            "ddown" | "dpaddown" | "down" => PAD_DPAD_DOWN,
            "dleft" | "dpadleft" | "left" => PAD_DPAD_LEFT,
            "dright" | "dpadright" | "right" => PAD_DPAD_RIGHT,
            "a" | "cross" => PAD_A,
            "b" | "circle" => PAD_B,
            "x" | "square" => PAD_X,
            "y" | "triangle" => PAD_Y,
            _ => return None,
        };
        mask |= bit;
    }
    (mask != 0).then_some(mask)
}

/// Cycles cleanly through curated controller hotkey choices, skipping active collisions.
pub fn cycle_pad_choice(cur: u32, dir: i32, choices: &[u32], avoid_a: u32, avoid_b: u32) -> u32 {
    if choices.is_empty() {
        return cur;
    }
    let step = if dir < 0 { -1isize } else { 1isize };
    let start = choices.iter().position(|&v| v == cur).unwrap_or(0) as isize;
    let n = choices.len() as isize;
    for k in 1..=n {
        let idx = (start + step * k).rem_euclid(n) as usize;
        let cand = choices[idx];
        if cand == 0 || (cand != avoid_a && cand != avoid_b) {
            return cand;
        }
    }
    cur
}

// ---------------------------------------------------------------------------
// Live Controller Hotkey Capture State Machine (Launcher + In-Game Shared)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PadCaptureEvent {
    Idle,
    Holding(u32),
    Committed(u32),
    TimedOut,
}

#[derive(Clone, Debug)]
pub struct PadCaptureState {
    active: bool,
    waiting_release: bool,
    peak_mask: u32,
    started_at: Instant,
    timeout: Option<Duration>,
}

impl Default for PadCaptureState {
    fn default() -> Self {
        Self::new()
    }
}

impl PadCaptureState {
    pub fn new() -> Self {
        Self {
            active: false,
            waiting_release: true,
            peak_mask: 0,
            started_at: Instant::now(),
            timeout: None,
        }
    }

    pub fn begin(&mut self, initial_mask: u32, timeout: Option<Duration>, now: Instant) {
        self.active = true;
        self.waiting_release = (initial_mask & PAD_ALL_VALID) != 0;
        self.peak_mask = 0;
        self.started_at = now;
        self.timeout = timeout;
    }

    pub fn reset(&mut self) {
        self.active = false;
        self.waiting_release = false;
        self.peak_mask = 0;
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn feed(&mut self, raw_mask: u32, now: Instant) -> PadCaptureEvent {
        if !self.active {
            return PadCaptureEvent::Idle;
        }
        if let Some(lim) = self.timeout
            && self.peak_mask == 0
            && now.saturating_duration_since(self.started_at) >= lim
        {
            self.reset();
            return PadCaptureEvent::TimedOut;
        }
        let cur = raw_mask & PAD_ALL_VALID;
        if self.waiting_release {
            if cur == 0 {
                self.waiting_release = false;
            }
            return PadCaptureEvent::Idle;
        }
        if cur != 0 {
            let next = self.peak_mask | cur;
            if next.count_ones() <= 3 {
                self.peak_mask = next;
            }
            return PadCaptureEvent::Holding(self.peak_mask);
        }
        if self.peak_mask != 0 {
            let committed = self.peak_mask;
            self.reset();
            return PadCaptureEvent::Committed(committed);
        }
        PadCaptureEvent::Idle
    }
}

// ---------------------------------------------------------------------------
// Pure-Rust Sony DualShock 4 & DualSense HID Input Report Parsers
// ---------------------------------------------------------------------------

#[inline]
fn decode_sony_hat(nibble: u8) -> u32 {
    match nibble & 0x0F {
        0 => PAD_DPAD_UP,
        1 => PAD_DPAD_UP | PAD_DPAD_RIGHT,
        2 => PAD_DPAD_RIGHT,
        3 => PAD_DPAD_RIGHT | PAD_DPAD_DOWN,
        4 => PAD_DPAD_DOWN,
        5 => PAD_DPAD_DOWN | PAD_DPAD_LEFT,
        6 => PAD_DPAD_LEFT,
        7 => PAD_DPAD_LEFT | PAD_DPAD_UP,
        _ => 0,
    }
}

#[inline]
fn decode_sony_buttons(b0: u8, b1: u8, b2: u8, lt: u8, rt: u8, has_mute: bool) -> u32 {
    let mut m = decode_sony_hat(b0);
    if (b0 & 0x10) != 0 {
        m |= PAD_X; // Square
    }
    if (b0 & 0x20) != 0 {
        m |= PAD_A; // Cross
    }
    if (b0 & 0x40) != 0 {
        m |= PAD_B; // Circle
    }
    if (b0 & 0x80) != 0 {
        m |= PAD_Y; // Triangle
    }
    if (b1 & 0x01) != 0 {
        m |= PAD_LB; // L1
    }
    if (b1 & 0x02) != 0 {
        m |= PAD_RB; // R1
    }
    if (b1 & 0x04) != 0 || lt >= TRIGGER_DIGITAL_THRESHOLD {
        m |= PAD_LT; // L2
    }
    if (b1 & 0x08) != 0 || rt >= TRIGGER_DIGITAL_THRESHOLD {
        m |= PAD_RT; // R2
    }
    if (b1 & 0x10) != 0 {
        m |= PAD_BACK; // Share / Create
    }
    if (b1 & 0x20) != 0 {
        m |= PAD_START; // Options
    }
    if (b1 & 0x40) != 0 {
        m |= PAD_L3;
    }
    if (b1 & 0x80) != 0 {
        m |= PAD_R3;
    }
    if (b2 & 0x02) != 0 {
        m |= PAD_TOUCHPAD;
    }
    if has_mute && (b2 & 0x04) != 0 {
        m |= PAD_MUTE;
    }
    m
}

#[inline]
fn norm_u8_axis(v: u8, invert: bool) -> f32 {
    let raw = ((f32::from(v) - 127.5) / 127.5).clamp(-1.0, 1.0);
    if invert { -raw } else { raw }
}

/// Parses a Sony DualShock 4 HID input report (USB `0x01`, BT basic `0x01`, or BT full `0x11`).
pub fn parse_ds4_report(buf: &[u8]) -> Option<GamepadState> {
    if buf.is_empty() {
        return None;
    }
    let (off, kind) = match buf[0] {
        0x01 if buf.len() >= 10 => (0usize, ControllerKind::DualShock4Usb),
        0x11 if buf.len() >= 12 => (2usize, ControllerKind::DualShock4Bt),
        _ => return None,
    };
    let lx = norm_u8_axis(buf[off + 1], false);
    let ly = norm_u8_axis(buf[off + 2], true);
    let rx = norm_u8_axis(buf[off + 3], false);
    let ry = norm_u8_axis(buf[off + 4], true);
    let b0 = buf[off + 5];
    let b1 = buf[off + 6];
    let b2 = buf[off + 7];
    let lt = buf[off + 8];
    let rt = buf[off + 9];
    Some(GamepadState {
        connected: true,
        kind,
        buttons: decode_sony_buttons(b0, b1, b2, lt, rt, false),
        lt,
        rt,
        lx,
        ly,
        rx,
        ry,
    })
}

/// Parses a Sony DualSense / DualSense Edge HID input report
/// (USB `0x01` 64B, BT basic `0x01` 10B, or BT full `0x31` 78B).
pub fn parse_dualsense_report(buf: &[u8]) -> Option<GamepadState> {
    if buf.is_empty() {
        return None;
    }
    match buf[0] {
        0x01 if buf.len() >= 64 => {
            let lx = norm_u8_axis(buf[1], false);
            let ly = norm_u8_axis(buf[2], true);
            let rx = norm_u8_axis(buf[3], false);
            let ry = norm_u8_axis(buf[4], true);
            let lt = buf[5];
            let rt = buf[6];
            let b0 = buf[8];
            let b1 = buf[9];
            let b2 = buf[10];
            Some(GamepadState {
                connected: true,
                kind: ControllerKind::DualSenseUsb,
                buttons: decode_sony_buttons(b0, b1, b2, lt, rt, true),
                lt,
                rt,
                lx,
                ly,
                rx,
                ry,
            })
        }
        0x01 if buf.len() >= 10 => {
            // DualSense Bluetooth basic 10-byte report (identical layout to DS4 basic!)
            let lx = norm_u8_axis(buf[1], false);
            let ly = norm_u8_axis(buf[2], true);
            let rx = norm_u8_axis(buf[3], false);
            let ry = norm_u8_axis(buf[4], true);
            let b0 = buf[5];
            let b1 = buf[6];
            let b2 = buf[7];
            let lt = buf[8];
            let rt = buf[9];
            Some(GamepadState {
                connected: true,
                kind: ControllerKind::DualSenseBt,
                buttons: decode_sony_buttons(b0, b1, b2, lt, rt, false),
                lt,
                rt,
                lx,
                ly,
                rx,
                ry,
            })
        }
        0x31 if buf.len() >= 12 => {
            // DualSense Bluetooth enhanced 78-byte report (+1 byte offset vs USB 0x01)
            let lx = norm_u8_axis(buf[2], false);
            let ly = norm_u8_axis(buf[3], true);
            let rx = norm_u8_axis(buf[4], false);
            let ry = norm_u8_axis(buf[5], true);
            let lt = buf[6];
            let rt = buf[7];
            let b0 = buf[9];
            let b1 = buf[10];
            let b2 = buf[11];
            Some(GamepadState {
                connected: true,
                kind: ControllerKind::DualSenseBt,
                buttons: decode_sony_buttons(b0, b1, b2, lt, rt, true),
                lt,
                rt,
                lx,
                ly,
                rx,
                ry,
            })
        }
        _ => None,
    }
}

/// Checks if `(vid, pid)` is a known Sony DualShock 4 (`false`) or DualSense (`true`).
pub fn classify_sony_hid_product(vid: u32, pid: u32) -> Option<bool> {
    if vid != 0x054C {
        return None;
    }
    match pid {
        0x05C4 | 0x09CC | 0x0BA0 => Some(false), // DualShock 4 v1 / v2 / Wireless Adapter
        0x0CE6 | 0x0DF2 => Some(true),           // DualSense / DualSense Edge
        _ => None,
    }
}

#[inline]
fn find_ascii_ci_u16(hay: &[u16], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || hay.len() < needle.len() {
        return None;
    }
    let last = hay.len() - needle.len();
    for i in 0..=last {
        let mut ok = true;
        for j in 0..needle.len() {
            let cu = hay[i + j];
            if cu > 0x7F || !(cu as u8).eq_ignore_ascii_case(&needle[j]) {
                ok = false;
                break;
            }
        }
        if ok {
            return Some(i);
        }
    }
    None
}

/// Zero-allocation classifier for Windows HID device paths (`\\?\HID#VID_054C&PID_0CE6...`).
/// Returns `Some(true)` for DualSense / DualSense Edge, `Some(false)` for DualShock 4,
/// and `None` for all other devices.
pub fn classify_sony_hid_device_path_w(path_w: &[u16]) -> Option<bool> {
    let prefix = b"\\\\?\\hid#";
    if path_w.len() < 24 {
        return None;
    }
    for (i, &b) in prefix.iter().enumerate() {
        let cu = path_w[i];
        if cu > 0x7F || !(cu as u8).eq_ignore_ascii_case(&b) {
            return None;
        }
    }
    let rest = &path_w[prefix.len()..];
    let vid_pos = find_ascii_ci_u16(rest, b"vid_054c")?;
    let after_vid = &rest[vid_pos + 8..];
    if find_ascii_ci_u16(after_vid, b"pid_0ce6").is_some()
        || find_ascii_ci_u16(after_vid, b"pid_0df2").is_some()
    {
        return Some(true);
    }
    if find_ascii_ci_u16(after_vid, b"pid_05c4").is_some()
        || find_ascii_ci_u16(after_vid, b"pid_09cc").is_some()
        || find_ascii_ci_u16(after_vid, b"pid_0ba0").is_some()
    {
        return Some(false);
    }
    None
}

#[inline]
fn encode_sony_hat(dpad: u32) -> u8 {
    match dpad & 0x0F {
        PAD_DPAD_UP => 0,
        x if x == (PAD_DPAD_UP | PAD_DPAD_RIGHT) => 1,
        PAD_DPAD_RIGHT => 2,
        x if x == (PAD_DPAD_RIGHT | PAD_DPAD_DOWN) => 3,
        PAD_DPAD_DOWN => 4,
        x if x == (PAD_DPAD_DOWN | PAD_DPAD_LEFT) => 5,
        PAD_DPAD_LEFT => 6,
        x if x == (PAD_DPAD_LEFT | PAD_DPAD_UP) => 7,
        // CRITICAL: nibble 0x08 is neutral! Clearing to 0 would press D-Pad Up (Phone)!
        _ => 0x08,
    }
}

/// IEEE CRC32 for Sony DualShock 4 / DualSense Bluetooth input reports (`0xA1` prefix + `buf[..74]`).
#[inline]
fn sony_bt_input_crc32(report_without_crc: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    let update = |crc: &mut u32, byte: u8| {
        *crc ^= u32::from(byte);
        for _ in 0..8 {
            if (*crc & 1) != 0 {
                *crc = (*crc >> 1) ^ 0xEDB8_8320;
            } else {
                *crc >>= 1;
            }
        }
    };
    update(&mut crc, 0xA1);
    for &b in report_without_crc {
        update(&mut crc, b);
    }
    !crc
}

/// Masks suppressed controller buttons in-place inside a raw Sony DualShock 4 or DualSense HID
/// input report. Partial masks (such as `0x330F`) leave sticks, triggers, motion/touch sensors,
/// and output reports untouched; full isolation (`0xFFFF`) also neutralizes sticks (`0x80`) and
/// analog triggers (`0x00`).
///
/// Updates the trailing 4-byte Bluetooth CRC32 on 78-byte `0x11` / `0x31` reports **only** if the
/// incoming report already carried a valid CRC32.
pub fn mask_sony_hid_report_in_place(buf: &mut [u8], is_dualsense: bool, suppress_mask: u16) -> bool {
    if suppress_mask == 0 || buf.len() < 10 {
        return false;
    }
    let (stick_start, trig_idx, b0_idx, b1_idx, b2_idx, has_bt_crc) = if is_dualsense {
        match buf[0] {
            0x01 if buf.len() >= 64 => (1usize, (5usize, 6usize), 8usize, 9usize, 10usize, false),
            0x01 if buf.len() >= 10 => (1usize, (8usize, 9usize), 5usize, 6usize, 7usize, false),
            0x31 if buf.len() >= 12 => {
                (2usize, (6usize, 7usize), 9usize, 10usize, 11usize, buf.len() == 78)
            }
            _ => return false,
        }
    } else {
        match buf[0] {
            0x01 if buf.len() >= 10 => (1usize, (8usize, 9usize), 5usize, 6usize, 7usize, false),
            0x11 if buf.len() >= 12 => {
                (3usize, (10usize, 11usize), 7usize, 8usize, 9usize, buf.len() == 78)
            }
            _ => return false,
        }
    };

    let crc_was_valid = if has_bt_crc {
        let expected = sony_bt_input_crc32(&buf[..74]);
        let actual = u32::from_le_bytes([buf[74], buf[75], buf[76], buf[77]]);
        expected == actual
    } else {
        false
    };

    let rem_hat = decode_sony_hat(buf[b0_idx]) & !(u32::from(suppress_mask) & 0x000F);
    let mut b0 = (buf[b0_idx] & 0xF0) | encode_sony_hat(rem_hat);
    if (suppress_mask & 0x4000) != 0 {
        b0 &= !0x10; // Square / X
    }
    if (suppress_mask & 0x1000) != 0 {
        b0 &= !0x20; // Cross / A
    }
    if (suppress_mask & 0x2000) != 0 {
        b0 &= !0x40; // Circle / B
    }
    if (suppress_mask & 0x8000) != 0 {
        b0 &= !0x80; // Triangle / Y
    }
    buf[b0_idx] = b0;

    let mut b1 = buf[b1_idx];
    if (suppress_mask & 0x0100) != 0 {
        b1 &= !0x01; // L1 / LB
    }
    if (suppress_mask & 0x0200) != 0 {
        b1 &= !0x02; // R1 / RB
    }
    if (suppress_mask & 0x0020) != 0 {
        b1 &= !0x10; // Share / Back
    }
    if (suppress_mask & 0x0010) != 0 {
        b1 &= !0x20; // Options / Start
    }
    if (suppress_mask & 0x0040) != 0 {
        b1 &= !0x40; // L3
    }
    if (suppress_mask & 0x0080) != 0 {
        b1 &= !0x80; // R3
    }
    buf[b1_idx] = b1;

    if suppress_mask == 0xFFFF {
        buf[b1_idx] &= !0x0C; // L2 / R2 digital trigger bits
        // Clear PS + Touchpad click (+ Mute on DualSense only; bit 2 is frame counter on DS4).
        buf[b2_idx] &= if is_dualsense { !0x07 } else { !0x03 };
        // Neutralize analog sticks (0x80 center) and triggers (0x00 released).
        buf[stick_start] = 0x80;
        buf[stick_start + 1] = 0x80;
        buf[stick_start + 2] = 0x80;
        buf[stick_start + 3] = 0x80;
        buf[trig_idx.0] = 0x00;
        buf[trig_idx.1] = 0x00;
    }

    if has_bt_crc && crc_was_valid {
        let new_crc = sony_bt_input_crc32(&buf[..74]).to_le_bytes();
        buf[74..78].copy_from_slice(&new_crc);
    }
    true
}

// ---------------------------------------------------------------------------
// Win32 Unified Non-Blocking Gamepad Poller (XInput + Sony HID + WinMM fallback)
// ---------------------------------------------------------------------------

#[cfg(windows)]
mod win_poller {
    use super::*;
    use std::ffi::c_void;
    use std::sync::OnceLock;

    type Handle = *mut c_void;
    const INVALID_HANDLE: Handle = (-1isize) as Handle;
    const GENERIC_READ: u32 = 0x8000_0000;
    const FILE_SHARE_READ: u32 = 0x0000_0001;
    const FILE_SHARE_WRITE: u32 = 0x0000_0002;
    const OPEN_EXISTING: u32 = 3;
    const FILE_FLAG_OVERLAPPED: u32 = 0x4000_0000;
    const ERROR_IO_PENDING: u32 = 997;
    const ERROR_IO_INCOMPLETE: u32 = 996;
    const RIM_TYPEHID: u32 = 2;
    const RIDI_DEVICENAME: u32 = 0x2000_0007;
    const RIDI_DEVICEINFO: u32 = 0x2000_000B;

    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    struct XInputGamepad {
        w_buttons: u16,
        b_left_trigger: u8,
        b_right_trigger: u8,
        s_thumb_lx: i16,
        s_thumb_ly: i16,
        s_thumb_rx: i16,
        s_thumb_ry: i16,
    }

    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    struct XInputState {
        dw_packet_number: u32,
        gamepad: XInputGamepad,
    }

    type XInputGetStateFn = unsafe extern "system" fn(u32, *mut XInputState) -> u32;

    fn resolve_xinput_get_state() -> Option<XInputGetStateFn> {
        use windows_sys::Win32::System::LibraryLoader::{
            GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
        };
        static FN: OnceLock<Option<XInputGetStateFn>> = OnceLock::new();
        *FN.get_or_init(|| unsafe {
            for dll in ["xinput1_4.dll\0", "xinput1_3.dll\0", "xinput9_1_0.dll\0"] {
                let wide: Vec<u16> = dll.encode_utf16().collect();
                let h = LoadLibraryExW(
                    wide.as_ptr(),
                    std::ptr::null_mut(),
                    LOAD_LIBRARY_SEARCH_SYSTEM32,
                );
                if !h.is_null()
                    && let Some(p) = GetProcAddress(h, b"XInputGetState\0".as_ptr())
                {
                    return Some(std::mem::transmute::<
                        unsafe extern "system" fn() -> isize,
                        XInputGetStateFn,
                    >(p));
                }
            }
            None
        })
    }

    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    struct JoyInfoEx {
        dw_size: u32,
        dw_flags: u32,
        dw_xpos: u32,
        dw_ypos: u32,
        dw_zpos: u32,
        dw_rpos: u32,
        dw_upos: u32,
        dw_vpos: u32,
        dw_buttons: u32,
        dw_button_number: u32,
        dw_pov: u32,
        dw_reserved1: u32,
        dw_reserved2: u32,
    }

    const _: () = assert!(std::mem::size_of::<JoyInfoEx>() == 52);

    type JoyGetPosExFn = unsafe extern "system" fn(u32, *mut JoyInfoEx) -> u32;

    fn resolve_joy_get_pos_ex() -> Option<JoyGetPosExFn> {
        use windows_sys::Win32::System::LibraryLoader::{
            GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
        };
        static FN: OnceLock<Option<JoyGetPosExFn>> = OnceLock::new();
        *FN.get_or_init(|| unsafe {
            let wide: Vec<u16> = "winmm.dll\0".encode_utf16().collect();
            let h = LoadLibraryExW(
                wide.as_ptr(),
                std::ptr::null_mut(),
                LOAD_LIBRARY_SEARCH_SYSTEM32,
            );
            if h.is_null() {
                return None;
            }
            GetProcAddress(h, b"joyGetPosEx\0".as_ptr()).map(|p| {
                std::mem::transmute::<unsafe extern "system" fn() -> isize, JoyGetPosExFn>(p)
            })
        })
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct RawInputDeviceList {
        h_device: Handle,
        dw_type: u32,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct RidDeviceInfoHid {
        dw_vendor_id: u32,
        dw_product_id: u32,
        dw_version_number: u32,
        us_usage_page: u16,
        us_usage: u16,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct RidDeviceInfo {
        cb_size: u32,
        dw_type: u32,
        hid: RidDeviceInfoHid,
        _pad: [u32; 2], // matches 32-byte Win64 RID_DEVICE_INFO union size
    }

    #[repr(C)]
    struct Overlapped {
        internal: usize,
        internal_high: usize,
        offset: u32,
        offset_high: u32,
        h_event: Handle,
    }

    #[cfg(target_arch = "x86_64")]
    const _: () = {
        assert!(std::mem::size_of::<RawInputDeviceList>() == 16);
        assert!(std::mem::size_of::<RidDeviceInfo>() == 32);
        assert!(std::mem::size_of::<Overlapped>() == 32);
    };

    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetRawInputDeviceList(
            p_raw_input_device_list: *mut RawInputDeviceList,
            pui_num_devices: *mut u32,
            cb_size: u32,
        ) -> u32;
        fn GetRawInputDeviceInfoW(
            h_device: Handle,
            ui_command: u32,
            p_data: *mut c_void,
            pcb_size: *mut u32,
        ) -> u32;
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateFileW(
            lp_file_name: *const u16,
            dw_desired_access: u32,
            dw_share_mode: u32,
            lp_security_attributes: *const c_void,
            dw_creation_disposition: u32,
            dw_flags_and_attributes: u32,
            h_template_file: Handle,
        ) -> Handle;
        fn CreateEventW(
            lp_event_attributes: *const c_void,
            b_manual_reset: i32,
            b_initial_state: i32,
            lp_name: *const u16,
        ) -> Handle;
        fn ResetEvent(h_event: Handle) -> i32;
        fn ReadFile(
            h_file: Handle,
            lp_buffer: *mut c_void,
            n_number_of_bytes_to_read: u32,
            lp_number_of_bytes_read: *mut u32,
            lp_overlapped: *mut Overlapped,
        ) -> i32;
        fn GetOverlappedResult(
            h_file: Handle,
            lp_overlapped: *const Overlapped,
            lp_number_of_bytes_transferred: *mut u32,
            b_wait: i32,
        ) -> i32;
        fn CancelIoEx(h_file: Handle, lp_overlapped: *const Overlapped) -> i32;
        fn CloseHandle(h_object: Handle) -> i32;
        fn GetLastError() -> u32;
    }

    struct SonyHidHandle {
        handle: Handle,
        event: Handle,
        is_dualsense: bool,
        io_pending: bool,
        buf: Box<[u8; 128]>,
        ov: Box<Overlapped>,
        last_state: GamepadState,
    }

    // SAFETY: SonyHidHandle is owned exclusively by a single GamepadPoller instance.
    unsafe impl Send for SonyHidHandle {}

    impl SonyHidHandle {
        fn open_first() -> Option<Self> {
            unsafe {
                let mut count = 0u32;
                let elem_sz = std::mem::size_of::<RawInputDeviceList>() as u32;
                if GetRawInputDeviceList(std::ptr::null_mut(), &mut count, elem_sz) != 0
                    || count == 0
                {
                    return None;
                }
                let mut list = vec![
                    RawInputDeviceList {
                        h_device: std::ptr::null_mut(),
                        dw_type: 0,
                    };
                    count as usize
                ];
                let got = GetRawInputDeviceList(list.as_mut_ptr(), &mut count, elem_sz);
                if got == u32::MAX {
                    return None;
                }
                for dev in list.iter().take(got as usize) {
                    if dev.dw_type != RIM_TYPEHID {
                        continue;
                    }
                    let mut info: RidDeviceInfo = std::mem::zeroed();
                    info.cb_size = std::mem::size_of::<RidDeviceInfo>() as u32;
                    let mut info_sz = info.cb_size;
                    let r = GetRawInputDeviceInfoW(
                        dev.h_device,
                        RIDI_DEVICEINFO,
                        (&mut info as *mut RidDeviceInfo).cast(),
                        &mut info_sz,
                    );
                    if r == u32::MAX {
                        continue;
                    }
                    // Generic Desktop (0x01) Gamepad (0x05) or Joystick (0x04)
                    if info.hid.us_usage_page != 0x0001
                        || !matches!(info.hid.us_usage, 0x0004 | 0x0005)
                    {
                        continue;
                    }
                    let Some(is_dualsense) =
                        classify_sony_hid_product(info.hid.dw_vendor_id, info.hid.dw_product_id)
                    else {
                        continue;
                    };

                    let mut name_chars = 0u32;
                    let _ = GetRawInputDeviceInfoW(
                        dev.h_device,
                        RIDI_DEVICENAME,
                        std::ptr::null_mut(),
                        &mut name_chars,
                    );
                    if name_chars == 0 || name_chars > 1024 {
                        continue;
                    }
                    let mut name_w = vec![0u16; name_chars as usize + 1];
                    let got_n = GetRawInputDeviceInfoW(
                        dev.h_device,
                        RIDI_DEVICENAME,
                        name_w.as_mut_ptr().cast(),
                        &mut name_chars,
                    );
                    if got_n == u32::MAX {
                        continue;
                    }
                    // Strictly non-exclusive read-only open so GTA VI keeps full DualSense access!
                    let h = CreateFileW(
                        name_w.as_ptr(),
                        GENERIC_READ,
                        FILE_SHARE_READ | FILE_SHARE_WRITE,
                        std::ptr::null(),
                        OPEN_EXISTING,
                        FILE_FLAG_OVERLAPPED,
                        std::ptr::null_mut(),
                    );
                    if h.is_null() || h == INVALID_HANDLE {
                        continue;
                    }
                    let ev = CreateEventW(std::ptr::null(), 1, 0, std::ptr::null());
                    if ev.is_null() {
                        let _ = CloseHandle(h);
                        continue;
                    }
                    let default_kind = if is_dualsense {
                        ControllerKind::DualSenseUsb
                    } else {
                        ControllerKind::DualShock4Usb
                    };
                    let mut sony = Self {
                        handle: h,
                        event: ev,
                        is_dualsense,
                        io_pending: false,
                        buf: Box::new([0u8; 128]),
                        ov: Box::new(Overlapped {
                            internal: 0,
                            internal_high: 0,
                            offset: 0,
                            offset_high: 0,
                            h_event: ev,
                        }),
                        last_state: GamepadState {
                            connected: true,
                            kind: default_kind,
                            ..Default::default()
                        },
                    };
                    let _ = sony.poll();
                    return Some(sony);
                }
            }
            None
        }

        fn apply_report(&mut self, n: usize) {
            let slice = &self.buf[..n.min(self.buf.len())];
            let parsed = if self.is_dualsense {
                parse_dualsense_report(slice)
            } else {
                parse_ds4_report(slice)
            };
            if let Some(st) = parsed {
                self.last_state = st;
            }
        }

        /// Drains completed non-blocking HID reports; returns `false` if device disconnected.
        fn poll(&mut self) -> bool {
            unsafe {
                for _ in 0..8 {
                    if self.io_pending {
                        let mut transferred = 0u32;
                        let ok = GetOverlappedResult(
                            self.handle,
                            self.ov.as_ref(),
                            &mut transferred,
                            0,
                        );
                        if ok != 0 {
                            self.io_pending = false;
                            if transferred > 0 {
                                self.apply_report(transferred as usize);
                            }
                        } else {
                            let err = GetLastError();
                            if err == ERROR_IO_INCOMPLETE || err == ERROR_IO_PENDING {
                                return true;
                            }
                            self.io_pending = false;
                            return false;
                        }
                    }

                    let _ = ResetEvent(self.event);
                    self.ov.internal = 0;
                    self.ov.internal_high = 0;
                    self.ov.offset = 0;
                    self.ov.offset_high = 0;
                    self.ov.h_event = self.event;
                    let mut read_now = 0u32;
                    let ok = ReadFile(
                        self.handle,
                        self.buf.as_mut_ptr().cast(),
                        self.buf.len() as u32,
                        &mut read_now,
                        self.ov.as_mut(),
                    );
                    if ok != 0 {
                        if read_now > 0 {
                            self.apply_report(read_now as usize);
                        }
                    } else {
                        let err = GetLastError();
                        if err == ERROR_IO_PENDING {
                            self.io_pending = true;
                            return true;
                        }
                        return false;
                    }
                }
            }
            true
        }
    }

    impl Drop for SonyHidHandle {
        fn drop(&mut self) {
            unsafe {
                if !self.handle.is_null() && self.handle != INVALID_HANDLE {
                    if self.io_pending {
                        let _ = CancelIoEx(self.handle, self.ov.as_ref());
                        let mut dummy = 0u32;
                        let _ = GetOverlappedResult(self.handle, self.ov.as_ref(), &mut dummy, 1);
                        self.io_pending = false;
                    }
                    let _ = CloseHandle(self.handle);
                    self.handle = std::ptr::null_mut();
                }
                if !self.event.is_null() {
                    let _ = CloseHandle(self.event);
                    self.event = std::ptr::null_mut();
                }
            }
        }
    }

    /// Fast pure-RawInput check for attached third-party HID gamepads/joysticks (non-Sony,
    /// non-XInput-Microsoft) so `winmm.dll!joyGetPosEx` (which drags in legacy `DINPUT.DLL` and
    /// can race with early shader/input init) is NEVER loaded unless such a device exists.
    fn has_non_sony_hid_gamepad(skip_microsoft_xinput: bool) -> bool {
        unsafe {
            let mut count = 0u32;
            let elem_sz = std::mem::size_of::<RawInputDeviceList>() as u32;
            if GetRawInputDeviceList(std::ptr::null_mut(), &mut count, elem_sz) != 0 || count == 0 {
                return false;
            }
            let mut list = vec![
                RawInputDeviceList {
                    h_device: std::ptr::null_mut(),
                    dw_type: 0,
                };
                count as usize
            ];
            let got = GetRawInputDeviceList(list.as_mut_ptr(), &mut count, elem_sz);
            if got == u32::MAX {
                return false;
            }
            for dev in list.iter().take(got as usize) {
                if dev.dw_type != RIM_TYPEHID {
                    continue;
                }
                let mut info: RidDeviceInfo = std::mem::zeroed();
                info.cb_size = std::mem::size_of::<RidDeviceInfo>() as u32;
                let mut info_sz = info.cb_size;
                let r = GetRawInputDeviceInfoW(
                    dev.h_device,
                    RIDI_DEVICEINFO,
                    (&mut info as *mut RidDeviceInfo).cast(),
                    &mut info_sz,
                );
                if r == u32::MAX {
                    continue;
                }
                if info.hid.us_usage_page != 0x0001 || !matches!(info.hid.us_usage, 0x0004 | 0x0005)
                {
                    continue;
                }
                if info.hid.dw_vendor_id == 0x054C {
                    continue;
                }
                if skip_microsoft_xinput && info.hid.dw_vendor_id == 0x045E {
                    continue;
                }
                return true;
            }
        }
        false
    }

    pub struct GamepadPoller {
        xinput: Option<XInputGetStateFn>,
        joy: Option<JoyGetPosExFn>,
        joy_slot: Option<u32>,
        xinput_slot: Option<u32>,
        sony: Option<SonyHidHandle>,
        last_probe: Instant,
    }

    impl GamepadPoller {
        pub fn new() -> Self {
            Self {
                xinput: resolve_xinput_get_state(),
                // Lazily loaded ONLY if a third-party non-Sony HID gamepad is attached —
                // avoids pulling legacy DINPUT.DLL via winmm.dll!joyGetPosEx on VODKA 0.9.2+.
                joy: None,
                joy_slot: None,
                xinput_slot: None,
                sony: None,
                last_probe: Instant::now() - Duration::from_secs(5),
            }
        }

        pub fn poll(&mut self) -> GamepadState {
            let need_probe = self.last_probe.elapsed() >= Duration::from_millis(1200);
            if need_probe {
                self.last_probe = Instant::now();
            }

            // 1. Poll XInput (Xbox / DS4Windows / Steam Input)
            let mut xi_state: Option<GamepadState> = None;
            if let Some(xi) = self.xinput {
                let mut raw = XInputState::default();
                let mut ok = false;
                if let Some(slot) = self.xinput_slot {
                    if unsafe { xi(slot, &mut raw) } == 0 {
                        ok = true;
                    } else {
                        self.xinput_slot = None;
                    }
                } else if need_probe {
                    for slot in 0..4u32 {
                        let mut st = XInputState::default();
                        if unsafe { xi(slot, &mut st) } == 0 {
                            self.xinput_slot = Some(slot);
                            raw = st;
                            ok = true;
                            break;
                        }
                    }
                }
                if ok {
                    let mut btns = u32::from(raw.gamepad.w_buttons);
                    if raw.gamepad.b_left_trigger >= TRIGGER_DIGITAL_THRESHOLD {
                        btns |= PAD_LT;
                    }
                    if raw.gamepad.b_right_trigger >= TRIGGER_DIGITAL_THRESHOLD {
                        btns |= PAD_RT;
                    }
                    xi_state = Some(GamepadState {
                        connected: true,
                        kind: ControllerKind::XInput,
                        buttons: btns,
                        lt: raw.gamepad.b_left_trigger,
                        rt: raw.gamepad.b_right_trigger,
                        lx: (f32::from(raw.gamepad.s_thumb_lx) / 32767.0).clamp(-1.0, 1.0),
                        ly: (f32::from(raw.gamepad.s_thumb_ly) / 32767.0).clamp(-1.0, 1.0),
                        rx: (f32::from(raw.gamepad.s_thumb_rx) / 32767.0).clamp(-1.0, 1.0),
                        ry: (f32::from(raw.gamepad.s_thumb_ry) / 32767.0).clamp(-1.0, 1.0),
                    });
                }
            }

            // 2. Poll Native Sony DualShock 4 / DualSense HID (USB & Bluetooth)
            if self.sony.is_none() && need_probe {
                self.sony = SonyHidHandle::open_first();
            }
            let mut sony_state: Option<GamepadState> = None;
            if let Some(ref mut s) = self.sony {
                if s.poll() {
                    sony_state = Some(s.last_state);
                } else {
                    self.sony = None;
                }
            }

            match (sony_state, xi_state) {
                (Some(s), Some(x)) => GamepadState {
                    connected: true,
                    kind: s.kind, // Preserve PlayStation DualShock/DualSense identity + prompts!
                    buttons: s.buttons | x.buttons,
                    lt: s.lt.max(x.lt),
                    rt: s.rt.max(x.rt),
                    lx: if s.lx.abs() >= x.lx.abs() { s.lx } else { x.lx },
                    ly: if s.ly.abs() >= x.ly.abs() { s.ly } else { x.ly },
                    rx: if s.rx.abs() >= x.rx.abs() { s.rx } else { x.rx },
                    ry: if s.ry.abs() >= x.ry.abs() { s.ry } else { x.ry },
                },
                (Some(s), None) => s,
                (None, Some(x)) => x,
                (None, None) => self.poll_winmm_fallback(need_probe).unwrap_or_default(),
            }
        }

        fn decode_joy_info(ji: &JoyInfoEx) -> GamepadState {
            let mut m = 0u32;
            let b = ji.dw_buttons;
            // Standard PlayStation-style DirectInput mapping (Square/Cross/Circle/Triangle + L1..Touchpad)
            if (b & (1 << 0)) != 0 {
                m |= PAD_X;
            }
            if (b & (1 << 1)) != 0 {
                m |= PAD_A;
            }
            if (b & (1 << 2)) != 0 {
                m |= PAD_B;
            }
            if (b & (1 << 3)) != 0 {
                m |= PAD_Y;
            }
            if (b & (1 << 4)) != 0 {
                m |= PAD_LB;
            }
            if (b & (1 << 5)) != 0 {
                m |= PAD_RB;
            }
            if (b & (1 << 6)) != 0 {
                m |= PAD_LT;
            }
            if (b & (1 << 7)) != 0 {
                m |= PAD_RT;
            }
            if (b & (1 << 8)) != 0 {
                m |= PAD_BACK;
            }
            if (b & (1 << 9)) != 0 {
                m |= PAD_START;
            }
            if (b & (1 << 10)) != 0 {
                m |= PAD_L3;
            }
            if (b & (1 << 11)) != 0 {
                m |= PAD_R3;
            }
            if (b & (1 << 13)) != 0 {
                m |= PAD_TOUCHPAD;
            }
            if ji.dw_pov < 36000 {
                let deg = ji.dw_pov / 100;
                if deg <= 45 || deg >= 315 {
                    m |= PAD_DPAD_UP;
                }
                if (45..=135).contains(&deg) {
                    m |= PAD_DPAD_RIGHT;
                }
                if (135..=225).contains(&deg) {
                    m |= PAD_DPAD_DOWN;
                }
                if (225..=315).contains(&deg) {
                    m |= PAD_DPAD_LEFT;
                }
            }
            let norm16 = |v: u32, inv: bool| -> f32 {
                let r = ((v as f32 - 32767.5) / 32767.5).clamp(-1.0, 1.0);
                if inv { -r } else { r }
            };
            GamepadState {
                connected: true,
                kind: ControllerKind::DirectInput,
                buttons: m,
                lt: if (m & PAD_LT) != 0 { 255 } else { 0 },
                rt: if (m & PAD_RT) != 0 { 255 } else { 0 },
                lx: norm16(ji.dw_xpos, false),
                ly: norm16(ji.dw_ypos, true),
                rx: norm16(ji.dw_zpos, false),
                ry: norm16(ji.dw_rpos, true),
            }
        }

        fn poll_winmm_fallback(&mut self, need_probe: bool) -> Option<GamepadState> {
            const JOY_RETURNALL: u32 = 0x00FF;
            if let Some(slot) = self.joy_slot {
                let joy = self.joy?;
                let mut ji = JoyInfoEx {
                    dw_size: std::mem::size_of::<JoyInfoEx>() as u32,
                    dw_flags: JOY_RETURNALL,
                    ..Default::default()
                };
                if unsafe { joy(slot, &mut ji) } == 0 {
                    return Some(Self::decode_joy_info(&ji));
                }
                self.joy_slot = None;
                return None;
            }
            if !need_probe || !has_non_sony_hid_gamepad(self.xinput.is_some()) {
                return None;
            }
            if self.joy.is_none() {
                self.joy = resolve_joy_get_pos_ex();
            }
            let joy = self.joy?;
            for id in 0..4u32 {
                let mut ji = JoyInfoEx {
                    dw_size: std::mem::size_of::<JoyInfoEx>() as u32,
                    dw_flags: JOY_RETURNALL,
                    ..Default::default()
                };
                if unsafe { joy(id, &mut ji) } == 0 {
                    self.joy_slot = Some(id);
                    return Some(Self::decode_joy_info(&ji));
                }
            }
            None
        }
    }
}

#[cfg(windows)]
pub use win_poller::GamepadPoller;

#[cfg(not(windows))]
pub struct GamepadPoller;

#[cfg(not(windows))]
impl GamepadPoller {
    pub fn new() -> Self {
        Self
    }
    pub fn poll(&mut self) -> GamepadState {
        GamepadState::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ds4_usb_and_bt_reports_parse_buttons_dpad_and_touchpad() {
        // DS4 USB report (ID 0x01, 64 bytes): D-Right (2) + Cross (0x20), L1 (0x01) + Options (0x20), Touchpad (0x02)
        let mut usb = [0u8; 64];
        usb[0] = 0x01;
        usb[1] = 128;
        usb[2] = 128;
        usb[3] = 255; // RX right
        usb[4] = 0; // RY up
        usb[5] = 2 | 0x20;
        usb[6] = 0x01 | 0x20;
        usb[7] = 0x02;
        usb[8] = 200; // L2 analog
        let st = parse_ds4_report(&usb).expect("ds4 usb");
        assert_eq!(st.kind, ControllerKind::DualShock4Usb);
        assert_eq!(
            st.buttons,
            PAD_DPAD_RIGHT | PAD_A | PAD_LB | PAD_START | PAD_TOUCHPAD | PAD_LT
        );
        assert!(st.rx > 0.95 && st.ry > 0.95);

        // DS4 Bluetooth full report (ID 0x11, +2 byte offset): D-Up (0) + Triangle (0x80), R1 (0x02) + L3 (0x40) + R3 (0x80)
        let mut bt = [0u8; 78];
        bt[0] = 0x11;
        bt[3] = 128;
        bt[4] = 128;
        bt[5] = 128;
        bt[6] = 128;
        bt[7] = 0 | 0x80;
        bt[8] = 0x02 | 0x40 | 0x80;
        let st_bt = parse_ds4_report(&bt).expect("ds4 bt");
        assert_eq!(st_bt.kind, ControllerKind::DualShock4Bt);
        assert_eq!(st_bt.buttons, PAD_DPAD_UP | PAD_Y | PAD_RB | PAD_L3 | PAD_R3);
    }

    #[test]
    fn dualsense_usb_and_bt_reports_parse_touchpad_and_mute() {
        // DualSense USB (ID 0x01, 64B): L1 + D-Left + Touchpad + Mute
        let mut usb = [0u8; 64];
        usb[0] = 0x01;
        usb[1] = 128;
        usb[2] = 128;
        usb[3] = 128;
        usb[4] = 128;
        usb[8] = 6; // D-Left
        usb[9] = 0x01; // L1
        usb[10] = 0x02 | 0x04; // Touchpad + Mute
        let st = parse_dualsense_report(&usb).expect("dualsense usb");
        assert_eq!(st.kind, ControllerKind::DualSenseUsb);
        assert_eq!(st.buttons, PAD_LB | PAD_DPAD_LEFT | PAD_TOUCHPAD | PAD_MUTE);

        // DualSense BT enhanced (ID 0x31, 78B): L1 + R1 + Mute
        let mut bt = [0u8; 78];
        bt[0] = 0x31;
        bt[2] = 128;
        bt[3] = 128;
        bt[4] = 128;
        bt[5] = 128;
        bt[9] = 8; // neutral hat
        bt[10] = 0x01 | 0x02; // L1 + R1
        bt[11] = 0x04; // Mute
        let st_bt = parse_dualsense_report(&bt).expect("dualsense bt");
        assert_eq!(st_bt.kind, ControllerKind::DualSenseBt);
        assert_eq!(st_bt.buttons, PAD_LB | PAD_RB | PAD_MUTE);
    }

    #[test]
    fn pad_bind_formatting_parsing_and_capture_state_machine() {
        assert_eq!(pad_bind_display_name(DEFAULT_OPEN_PAD, false), "LB + D-Right");
        assert_eq!(pad_bind_display_name(DEFAULT_OPEN_PAD, true), "L1 + D-Right");
        assert_eq!(pad_bind_display_name(PAD_L3 | PAD_R3, true), "L3 + R3");
        assert_eq!(pad_bind_display_name(PAD_L3 | PAD_R3, false), "LS + RS");
        assert_eq!(pad_bind_display_name(PAD_TOUCHPAD, true), "Touchpad");
        assert_eq!(pad_bind_display_name(0, true), "Off");

        assert_eq!(parse_pad_bind_name("L1 + D-Right"), Some(DEFAULT_OPEN_PAD));
        assert_eq!(parse_pad_bind_name("LB+RB"), Some(PAD_LB | PAD_RB));
        assert_eq!(parse_pad_bind_name("Touchpad"), Some(PAD_TOUCHPAD));
        assert_eq!(parse_pad_bind_name("0x0108"), Some(DEFAULT_OPEN_PAD));
        assert_eq!(parse_pad_bind_name("Off"), Some(0));

        assert!(is_safe_pad_bind(DEFAULT_OPEN_PAD, false));
        assert!(is_safe_pad_bind(PAD_TOUCHPAD, false));
        assert!(is_safe_pad_bind(PAD_MUTE, false));
        assert!(is_safe_pad_bind(0, true));
        assert!(!is_safe_pad_bind(PAD_A, false)); // bare A/Cross blocked so menu select never breaks
        assert!(is_safe_pad_bind(PAD_LB | PAD_A, false)); // LB + A / L1 + Cross allowed!

        // Capture waits for initial held button to release, then accumulates chord until full release
        let t0 = Instant::now();
        let mut cap = PadCaptureState::new();
        cap.begin(PAD_A, Some(Duration::from_secs(7)), t0);
        assert_eq!(cap.feed(PAD_A, t0), PadCaptureEvent::Idle);
        assert_eq!(cap.feed(0, t0), PadCaptureEvent::Idle);
        assert_eq!(cap.feed(PAD_LB, t0), PadCaptureEvent::Holding(PAD_LB));
        assert_eq!(
            cap.feed(PAD_LB | PAD_RB, t0),
            PadCaptureEvent::Holding(PAD_LB | PAD_RB)
        );
        assert_eq!(
            cap.feed(PAD_RB, t0),
            PadCaptureEvent::Holding(PAD_LB | PAD_RB)
        );
        assert_eq!(cap.feed(0, t0), PadCaptureEvent::Committed(PAD_LB | PAD_RB));
    }

    #[test]
    fn classify_sony_hid_device_path_matches_ds4_and_dualsense_only() {
        let to_w = |s: &str| -> Vec<u16> { s.encode_utf16().collect() };
        assert_eq!(
            classify_sony_hid_device_path_w(&to_w(
                r"\\?\HID#VID_054C&PID_0CE6&MI_03#8&1234&0&0000#{4d1e55b2-f16f-11cf-88cb-001111000030}"
            )),
            Some(true)
        );
        assert_eq!(
            classify_sony_hid_device_path_w(&to_w(
                r"\\?\hid#vid_054c&pid_0df2&mi_03#8&abcd&0&0000#{4d1e55b2-f16f-11cf-88cb-001111000030}"
            )),
            Some(true)
        );
        assert_eq!(
            classify_sony_hid_device_path_w(&to_w(
                r"\\?\hid#vid_054c&pid_05c4#8&1234&0&0000#{4d1e55b2-f16f-11cf-88cb-001111000030}"
            )),
            Some(false)
        );
        assert_eq!(
            classify_sony_hid_device_path_w(&to_w(
                r"\\?\HID#VID_054C&PID_09CC&MI_03#8&1234&0&0000#{4d1e55b2-f16f-11cf-88cb-001111000030}"
            )),
            Some(false)
        );
        assert_eq!(
            classify_sony_hid_device_path_w(&to_w(
                r"\\?\HID#VID_054C&PID_0BA0&MI_03#8&1234&0&0000#{4d1e55b2-f16f-11cf-88cb-001111000030}"
            )),
            Some(false)
        );
        // Non-Sony HID and normal file paths must return None.
        assert_eq!(
            classify_sony_hid_device_path_w(&to_w(
                r"\\?\HID#VID_045E&PID_0B12#8&1234&0&0000#{4d1e55b2-f16f-11cf-88cb-001111000030}"
            )),
            None
        );
        assert_eq!(
            classify_sony_hid_device_path_w(&to_w(r"D:\GTA VI v1.0.2.1\Vodka\settings.ini")),
            None
        );
    }

    #[test]
    fn mask_sony_hid_report_neutralizes_dpad_up_without_zero_hat_bug_and_preserves_bt_crc() {
        // 1. DualSense USB (0x01, 64B): D-Up (0) + Cross (0x20) + Triangle (0x80), L1 (0x01) + Start (0x20), L2=200
        let mut ds_usb = [0u8; 64];
        ds_usb[0] = 0x01;
        ds_usb[1] = 200; // LX
        ds_usb[5] = 200; // L2
        ds_usb[8] = 0 | 0x20 | 0x80; // D-Up + Cross + Triangle
        ds_usb[9] = 0x01 | 0x20; // L1 + Options
        ds_usb[10] = 0x02; // Touchpad
        assert!(mask_sony_hid_report_in_place(&mut ds_usb, true, 0x330F));
        assert_eq!(ds_usb[8] & 0x0F, 0x08, "neutral hat MUST be 0x08, never 0 (D-Up)");
        let parsed = parse_dualsense_report(&ds_usb).expect("dualsense usb after mask");
        assert_eq!(parsed.buttons, PAD_Y | PAD_START | PAD_LT | PAD_TOUCHPAD);
        assert_eq!(parsed.lt, 200);
        assert!(parsed.lx > 0.5);

        // 2. DualSense BT (0x31, 78B) with valid CRC32: D-Up + Right (1) + Square (0x10) + Circle (0x40), R1 (0x02)
        let mut ds_bt = [0u8; 78];
        ds_bt[0] = 0x31;
        ds_bt[9] = 1 | 0x10 | 0x40;
        ds_bt[10] = 0x02;
        ds_bt[11] = 0x04; // Mute
        let orig_crc = sony_bt_input_crc32(&ds_bt[..74]).to_le_bytes();
        ds_bt[74..78].copy_from_slice(&orig_crc);
        assert!(mask_sony_hid_report_in_place(&mut ds_bt, true, 0x330F));
        assert_eq!(ds_bt[9] & 0x0F, 0x08);
        assert_eq!(
            u32::from_le_bytes([ds_bt[74], ds_bt[75], ds_bt[76], ds_bt[77]]),
            sony_bt_input_crc32(&ds_bt[..74]),
            "BT CRC32 must stay valid after masking"
        );
        let parsed_bt = parse_dualsense_report(&ds_bt).expect("dualsense bt after mask");
        assert_eq!(parsed_bt.buttons, PAD_X | PAD_MUTE);

        // 3. DS4 USB (0x01, 64B): full isolation (0xFFFF) clears buttons, Touchpad, sticks & triggers.
        let mut ds4_usb = [0u8; 64];
        ds4_usb[0] = 0x01;
        ds4_usb[1] = 250; // LX
        ds4_usb[2] = 10;  // LY
        ds4_usb[3] = 200; // RX
        ds4_usb[4] = 40;  // RY
        ds4_usb[5] = 0 | 0x10 | 0x20 | 0x40 | 0x80;
        ds4_usb[6] = 0x01 | 0x02 | 0x10 | 0x20 | 0x40 | 0x80;
        ds4_usb[7] = 0x03; // PS + Touchpad
        ds4_usb[8] = 255; // L2
        ds4_usb[9] = 180; // R2
        assert!(mask_sony_hid_report_in_place(&mut ds4_usb, false, 0xFFFF));
        assert_eq!(ds4_usb[5] & 0x0F, 0x08);
        assert_eq!(ds4_usb[6] & 0x0C, 0x00, "digital L2/R2 bits must be cleared under 0xFFFF");
        assert_eq!(&ds4_usb[1..5], &[0x80, 0x80, 0x80, 0x80]);
        assert_eq!(&ds4_usb[8..10], &[0x00, 0x00]);
        let parsed_ds4 = parse_ds4_report(&ds4_usb).expect("ds4 usb after full mask");
        assert_eq!(parsed_ds4.buttons, 0);
        assert_eq!(parsed_ds4.lt, 0);
        assert_eq!(parsed_ds4.rt, 0);
        assert!(parsed_ds4.lx.abs() < 0.01 && parsed_ds4.ly.abs() < 0.01);

        // 3b. DualSense BT (0x31, 78B): full isolation neutralizes sticks/triggers (incl. digital L2/R2) & preserves BT CRC32.
        let mut ds_bt_full = [0u8; 78];
        ds_bt_full[0] = 0x31;
        ds_bt_full[2] = 240;
        ds_bt_full[3] = 15;
        ds_bt_full[4] = 220;
        ds_bt_full[5] = 30;
        ds_bt_full[6] = 255;
        ds_bt_full[7] = 200;
        ds_bt_full[9] = 0 | 0x20;
        ds_bt_full[10] = 0x01 | 0x04 | 0x08; // L1 + digital L2/R2
        ds_bt_full[11] = 0x07; // PS + Touchpad + Mute
        let orig_full_crc = sony_bt_input_crc32(&ds_bt_full[..74]).to_le_bytes();
        ds_bt_full[74..78].copy_from_slice(&orig_full_crc);
        assert!(mask_sony_hid_report_in_place(&mut ds_bt_full, true, 0xFFFF));
        assert_eq!(&ds_bt_full[2..6], &[0x80, 0x80, 0x80, 0x80]);
        assert_eq!(&ds_bt_full[6..8], &[0x00, 0x00]);
        assert_eq!(ds_bt_full[10] & 0x0C, 0x00, "DualSense digital L2/R2 bits must be cleared under 0xFFFF");
        assert_eq!(ds_bt_full[11] & 0x07, 0x00, "DualSense PS/Touchpad/Mute must be cleared under 0xFFFF");
        assert_eq!(
            u32::from_le_bytes([ds_bt_full[74], ds_bt_full[75], ds_bt_full[76], ds_bt_full[77]]),
            sony_bt_input_crc32(&ds_bt_full[..74]),
            "DualSense BT CRC32 must stay valid after full masking"
        );
        let parsed_ds_bt_full = parse_dualsense_report(&ds_bt_full).expect("ds bt full mask");
        assert_eq!(parsed_ds_bt_full.buttons, 0);
        assert_eq!(parsed_ds_bt_full.lt, 0);
        assert_eq!(parsed_ds_bt_full.rt, 0);

        // 4. DS4 BT (0x11, 78B) with valid CRC32: D-Up (0) + Cross (0x20) + Triangle (0x80), L1 (0x01)
        let mut ds4_bt = [0u8; 78];
        ds4_bt[0] = 0x11;
        ds4_bt[7] = 0 | 0x20 | 0x80;
        ds4_bt[8] = 0x01;
        let orig_ds4_crc = sony_bt_input_crc32(&ds4_bt[..74]).to_le_bytes();
        ds4_bt[74..78].copy_from_slice(&orig_ds4_crc);
        assert!(mask_sony_hid_report_in_place(&mut ds4_bt, false, 0x330F));
        assert_eq!(ds4_bt[7] & 0x0F, 0x08);
        assert_eq!(
            u32::from_le_bytes([ds4_bt[74], ds4_bt[75], ds4_bt[76], ds4_bt[77]]),
            sony_bt_input_crc32(&ds4_bt[..74]),
            "DS4 BT CRC32 must stay valid after masking"
        );
        let parsed_ds4_bt = parse_ds4_report(&ds4_bt).expect("ds4 bt after mask");
        assert_eq!(parsed_ds4_bt.buttons, PAD_Y);

        // 4b. DS4 USB (0x01, 64B): full isolation clears PS/Touchpad (0x03) without wiping frame counter bit 2 (0x04).
        let mut ds4_cnt = [0u8; 64];
        ds4_cnt[0] = 0x01;
        ds4_cnt[6] = 0x0C; // digital L2/R2
        ds4_cnt[7] = 0x03 | 0x04; // PS + Touchpad + counter LSB
        assert!(mask_sony_hid_report_in_place(&mut ds4_cnt, false, 0xFFFF));
        assert_eq!(ds4_cnt[6] & 0x0C, 0x00);
        assert_eq!(ds4_cnt[7] & 0x07, 0x04, "DS4 frame counter bit 2 must stay intact");

        // 5. Diagonal D-Up+D-Right when only D-Up is masked should become D-Right (2).
        let mut diag = [0u8; 64];
        diag[0] = 0x01;
        diag[8] = 1; // D-Up | D-Right
        assert!(mask_sony_hid_report_in_place(&mut diag, true, 0x0001));
        assert_eq!(diag[8] & 0x0F, 2);
    }
}
