//! Zero-overhead Co-Op no-op stub for `hook.rs` (Co-Op is omitted from the streamlined built-in trainer).

#[derive(Clone, Debug, Default)]
pub struct LocalCoopFrame {
    pub ped_model: u64,
    pub pos: [f32; 3],
    pub vel: [f32; 3],
    pub heading_deg: f32,
    pub in_vehicle: bool,
    pub veh_model: u64,
    pub veh_pos: [f32; 3],
    pub veh_heading_deg: f32,
    pub weapon_hash: u32,
    pub weather_id: i32,
    pub hour: u8,
    pub minute: u8,
}

#[derive(Clone, Debug, Default)]
pub struct CoopPeerAction {
    pub peer_id: u32,
    pub ped_model: u64,
    pub in_vehicle: bool,
    pub veh_model: u64,
    pub weapon_hash: u32,
    pub applied_weapon_hash: u32,
    pub spawned_ped_ptr: u64,
    pub spawned_veh_ptr: u64,
    pub spawned_veh_model: u64,
    pub interp_pos: [f32; 3],
    pub interp_heading_deg: f32,
    pub interp_veh_pos: [f32; 3],
    pub interp_veh_heading_deg: f32,
}

#[derive(Clone, Debug, Default)]
pub struct CoopTickActions {
    pub peers: Vec<CoopPeerAction>,
    pub despawn_entities: Vec<u64>,
    pub sync_clock: Option<(i32, i32)>,
    pub sync_weather: Option<i32>,
}

#[inline]
pub fn is_active() -> bool {
    false
}

#[inline]
pub fn should_draw_nametags() -> bool {
    false
}

pub fn update_camera_cache(
    _pos: [f32; 3],
    _right: [f32; 3],
    _fwd: [f32; 3],
    _up: [f32; 3],
    _vfov_deg: f32,
) {
}

pub fn tick_network_and_peers(_local: &LocalCoopFrame) -> CoopTickActions {
    CoopTickActions::default()
}

pub fn set_peer_synced_state(
    _peer_id: u32,
    _ped_ptr: u64,
    _veh_ptr: u64,
    _veh_model: u64,
    _weapon_hash: u32,
) {
}

pub fn leave_lobby() -> Vec<u64> {
    Vec::new()
}

pub fn start_loopback_test_peer(_pos: [f32; 3], _model: u64) -> Result<(), String> {
    Ok(())
}

pub fn stop_loopback_test_peer() -> Vec<u64> {
    Vec::new()
}
