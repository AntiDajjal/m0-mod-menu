//! M0 "Leonida Chaos & Sandbox Engine" modular core (`trainer-engine/src/goofy/`).
//!
//! Splits comedy state machines cleanly out of `hook.rs`:
//! - [`arbitrator`]: Ref-counted `EffectChannel` arbitrator with lazy `VanillaBaseline`.
//! - [`entity_ring`]: `ManagedEntityRing` (`MAX_MANAGED_ENTITIES = 32`) lifecycle tracker.
//! - [`chaos`]: Multi-slot `ChaosScheduler` (`MAX_ACTIVE_SLOTS = 4`) + conflict groups + Leonida headlines.
//! - [`manifest`]: Canonical hash + `names.json` fallback manifest with graceful UI graying.
//! - [`PendingVehicleSetupQueue`]: 60-tick async state machine for `SpawnCursedRide`.

pub mod arbitrator;
pub mod chaos;
pub mod entity_ring;
pub mod manifest;

use std::collections::VecDeque;
use std::sync::Mutex;

pub use arbitrator::{
    ChannelValue, EffectArbitrator, EffectChannel, EffectSource, ResolvedChannels, VanillaBaseline,
};
pub use chaos::{
    ChaosEffectId, ChaosHudSlot, ChaosHudSnapshot, ChaosScheduler, ChaosSlot, ChaosTransition,
    ConflictGroup, MAX_ACTIVE_SLOTS, PHASE1_EFFECT_POOL,
};
pub use entity_ring::{
    MAX_MANAGED_ENTITIES, ManagedEntity, ManagedEntityKind, ManagedEntityRing,
};
pub use manifest::{GoofyManifest, ResolvedAnim, ResolvedHash32, ResolvedHash64, ResolvedItem};

/// Default timeout window (ticks) while waiting for an async vehicle spawn handle to settle.
pub const PENDING_VEHICLE_SETUP_TIMEOUT_TICKS: u16 = 60;

/// Full customization payload applied once a `SpawnCursedRide` vehicle handle settles.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CursedRideConfig {
    pub hash64: u64,
    pub power_mult: f32,
    pub plate: [u8; 8],
    pub rainbow_paint: bool,
    pub rainbow_neon: bool,
    pub horn_boost: bool,
    pub car_jump: bool,
    pub ramp_plow: bool,
    pub drive_water: bool,
    pub drift_ice: bool,
}

impl CursedRideConfig {
    pub fn plate_from_str(s: &str) -> [u8; 8] {
        let mut out = [0u8; 8];
        for (i, b) in s.bytes().take(8).enumerate() {
            out[i] = b;
        }
        out
    }

    pub fn plate_str(&self) -> &str {
        let len = self.plate.iter().position(|&b| b == 0).unwrap_or(8);
        std::str::from_utf8(&self.plate[..len]).unwrap_or("")
    }
}

/// Async vehicle-setup state entry polled in the main-thread tick loop until the spawned
/// RAGE vehicle handle settles, or dropped cleanly after [`PENDING_VEHICLE_SETUP_TIMEOUT_TICKS`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PendingVehicleSetup {
    pub ticket: u64,
    pub frames_left: u16,
    pub prev_veh_ptr: u64,
    pub config: CursedRideConfig,
}

/// Bounded queue of unsettled `SpawnCursedRide` customizations (max 4 concurrent entries).
#[derive(Clone, Debug, Default)]
pub struct PendingVehicleSetupQueue {
    next_ticket: u64,
    entries: VecDeque<PendingVehicleSetup>,
    timed_out_count: u64,
    completed_count: u64,
}

impl PendingVehicleSetupQueue {
    pub const fn new() -> Self {
        Self {
            next_ticket: 0,
            entries: VecDeque::new(),
            timed_out_count: 0,
            completed_count: 0,
        }
    }

    /// Queues a cursed-ride configuration to be applied once a newly spawned vehicle handle settles.
    pub fn enqueue(&mut self, prev_veh_ptr: u64, config: CursedRideConfig) -> u64 {
        self.next_ticket = self.next_ticket.wrapping_add(1).max(1);
        while self.entries.len() >= 4 {
            self.entries.pop_front();
        }
        let ticket = self.next_ticket;
        self.entries.push_back(PendingVehicleSetup {
            ticket,
            frames_left: PENDING_VEHICLE_SETUP_TIMEOUT_TICKS,
            prev_veh_ptr,
            config,
        });
        ticket
    }

    /// Polls the front pending vehicle setup against the current settled vehicle pointer (`Some(ptr)`
    /// if a valid new vehicle handle is ready, or `None` if still streaming/settling).
    ///
    /// Returns `Some((veh_ptr, config))` when ready to apply customization; expires silently after
    /// `frames_left` reaches `0` with zero panics or leaked entries.
    pub fn poll_tick(&mut self, settled_veh_ptr: Option<u64>) -> Option<(u64, CursedRideConfig)> {
        let mut front = self.entries.pop_front()?;
        if let Some(veh) = settled_veh_ptr
            && veh > 0x10000
            && veh != front.prev_veh_ptr
        {
            self.completed_count += 1;
            return Some((veh, front.config));
        }
        if front.frames_left <= 1 {
            self.timed_out_count += 1;
            return None;
        }
        front.frames_left -= 1;
        self.entries.push_front(front);
        None
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    #[inline]
    pub fn timed_out_count(&self) -> u64 {
        self.timed_out_count
    }

    #[inline]
    pub fn completed_count(&self) -> u64 {
        self.completed_count
    }
}

/// Records the most recent Goofy action for instant `Ctrl + F6` repeat!
#[derive(Clone, Debug)]
pub struct LastGoofyAction {
    pub label: String,
    pub cmd: crate::hook::MainThreadCmd,
}

static LAST_GOOFY_ACTION: Mutex<Option<LastGoofyAction>> = Mutex::new(None);

/// Stores the latest repeatable Goofy action (invoked when player triggers a button or preset).
pub fn record_last_goofy_action(label: impl Into<String>, cmd: crate::hook::MainThreadCmd) {
    if let Ok(mut g) = LAST_GOOFY_ACTION.lock() {
        *g = Some(LastGoofyAction {
            label: label.into(),
            cmd,
        });
    }
}

/// Returns a clone of the last repeatable Goofy action, if any.
pub fn last_goofy_action() -> Option<LastGoofyAction> {
    LAST_GOOFY_ACTION
        .lock()
        .ok()
        .and_then(|g| g.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pending_vehicle_setup_times_out_cleanly() {
        let mut q = PendingVehicleSetupQueue::new();
        let cfg = CursedRideConfig {
            hash64: 0x7f6580222551992e,
            power_mult: 6.0,
            plate: CursedRideConfig::plate_from_str("YEET 69"),
            rainbow_paint: true,
            rainbow_neon: true,
            horn_boost: true,
            car_jump: true,
            ramp_plow: false,
            drive_water: false,
            drift_ice: false,
        };
        let ticket = q.enqueue(0x2000_0000, cfg);
        assert_eq!(ticket, 1);
        assert_eq!(q.len(), 1);

        // Poll 59 frames with unsettled handle (`None` or stale prev ptr): remains queued.
        for i in 0..59 {
            let probe = if i % 2 == 0 { None } else { Some(0x2000_0000) };
            assert!(q.poll_tick(probe).is_none());
            assert_eq!(q.len(), 1);
            assert_eq!(q.timed_out_count(), 0);
        }

        // Tick 60: times out cleanly without panicking or leaking queue entries!
        assert!(q.poll_tick(None).is_none());
        assert!(q.is_empty());
        assert_eq!(q.timed_out_count(), 1);
        assert_eq!(q.completed_count(), 0);

        // Verify happy-path settlement when a fresh handle settles on tick 3.
        let _ = q.enqueue(0x2000_0000, cfg);
        assert!(q.poll_tick(None).is_none());
        assert!(q.poll_tick(Some(0x2000_0000)).is_none());
        let settled = q.poll_tick(Some(0x3000_1234));
        assert_eq!(settled, Some((0x3000_1234, cfg)));
        assert!(q.is_empty());
        assert_eq!(q.completed_count(), 1);
    }
}
