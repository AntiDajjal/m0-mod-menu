use std::sync::atomic::{AtomicBool, AtomicI8, AtomicU32};

#[derive(Clone, Debug)]
pub struct SavedCoord {
    pub name: String,
    pub coords: [f32; 3],
}

/// Lock-free input/camera bridge read by `hook.rs` on the game's main simulation thread.
pub struct LiveBridge {
    pub menu_open: AtomicBool,
    pub aim_held: AtomicBool,
    pub pad_buttons: AtomicU32,
    pub pad_lt_u8: AtomicU32,
    pub pad_rt_u8: AtomicU32,
    pub pad_lx_bits: AtomicU32,
    pub pad_ly_bits: AtomicU32,
    pub freecam_roll_input: AtomicI8,
    // Default WASD + Space / Ctrl / Shift virtual keys for FreeCam & No-Clip
    pub fc_fwd_vk: AtomicU32,
    pub fc_back_vk: AtomicU32,
    pub fc_left_vk: AtomicU32,
    pub fc_right_vk: AtomicU32,
    pub fc_up_vk: AtomicU32,
    pub fc_down_vk: AtomicU32,
    pub fc_turbo_vk: AtomicU32,
}

pub static BRIDGE: LiveBridge = LiveBridge {
    menu_open: AtomicBool::new(false),
    aim_held: AtomicBool::new(false),
    pad_buttons: AtomicU32::new(0),
    pad_lt_u8: AtomicU32::new(0),
    pad_rt_u8: AtomicU32::new(0),
    pad_lx_bits: AtomicU32::new(0),
    pad_ly_bits: AtomicU32::new(0),
    freecam_roll_input: AtomicI8::new(0),
    fc_fwd_vk: AtomicU32::new(0x57),   // W
    fc_back_vk: AtomicU32::new(0x53),  // S
    fc_left_vk: AtomicU32::new(0x41),  // A
    fc_right_vk: AtomicU32::new(0x44), // D
    fc_up_vk: AtomicU32::new(0x20),    // Space
    fc_down_vk: AtomicU32::new(0x11),  // Ctrl
    fc_turbo_vk: AtomicU32::new(0x10), // Shift
};
