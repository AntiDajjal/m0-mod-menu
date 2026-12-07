#[inline]
pub fn has_loaded_plugins() -> bool {
    false
}

pub fn tick_plugins() {}

pub fn update_world_snapshot(_ped: u64, _veh: u64, _xyz: Option<[f32; 3]>) {}
