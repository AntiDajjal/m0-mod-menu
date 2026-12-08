//! Managed Entity Ring-Buffer (`MAX_MANAGED_ENTITIES = 32`).
//!
//! Tracks every chaos / sky-drop spawned ped and vehicle handle so repeated
//! `SkyDropPed` (whales/gators) or `SkyDropVehicles` (wheelchairs/taco vans)
//! can NEVER exhaust `ped_pool` or `vehicle_pool`. When capacity is exceeded,
//! the oldest tracked handles are automatically evicted into a cleanup queue.

use std::collections::VecDeque;

/// Hard cap on live chaos-managed entities tracked simultaneously.
pub const MAX_MANAGED_ENTITIES: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ManagedEntityKind {
    Ped,
    Vehicle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ManagedEntity {
    pub kind: ManagedEntityKind,
    pub ptr: u64,
    pub tag: &'static str,
}

/// Fixed-capacity ring buffer with deterministic FIFO eviction for cleanup.
#[derive(Clone, Debug, Default)]
pub struct ManagedEntityRing {
    active: VecDeque<ManagedEntity>,
    pending_cleanup: VecDeque<ManagedEntity>,
    evicted_total: u64,
}

impl ManagedEntityRing {
    pub const fn new() -> Self {
        Self {
            active: VecDeque::new(),
            pending_cleanup: VecDeque::new(),
            evicted_total: 0,
        }
    }

    /// Tracks a newly spawned chaos entity handle.
    ///
    /// - Ignores null/invalid pointers (`<= 0x10000`).
    /// - Deduplicates pointers already tracked (refreshing recency).
    /// - When at `MAX_MANAGED_ENTITIES`, evicts the oldest handle into `pending_cleanup`
    ///   and returns it immediately so the caller may schedule deferred destruction.
    pub fn push(
        &mut self,
        kind: ManagedEntityKind,
        ptr: u64,
        tag: &'static str,
    ) -> Option<ManagedEntity> {
        if ptr <= 0x10000 {
            return None;
        }
        if let Some(pos) = self.active.iter().position(|e| e.ptr == ptr) {
            self.active.remove(pos);
        }
        let mut evicted = None;
        while self.active.len() >= MAX_MANAGED_ENTITIES {
            if let Some(old) = self.active.pop_front() {
                self.pending_cleanup.push_back(old);
                self.evicted_total += 1;
                evicted = Some(old);
            }
        }
        self.active.push_back(ManagedEntity { kind, ptr, tag });
        evicted
    }

    /// Removes a specific pointer if it was already destroyed externally.
    pub fn remove_ptr(&mut self, ptr: u64) -> bool {
        if let Some(pos) = self.active.iter().position(|e| e.ptr == ptr) {
            self.active.remove(pos);
            true
        } else {
            false
        }
    }

    /// Drains all evicted handles waiting to be destroyed on the main thread.
    pub fn take_pending_cleanup(&mut self) -> Vec<ManagedEntity> {
        self.pending_cleanup.drain(..).collect()
    }

    /// Drains EVERY tracked and pending entity (called by `SoberUpAndResetGoofy`).
    pub fn drain_all(&mut self) -> Vec<ManagedEntity> {
        let mut all = Vec::with_capacity(self.pending_cleanup.len() + self.active.len());
        all.extend(self.pending_cleanup.drain(..));
        all.extend(self.active.drain(..));
        all
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.active.len()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.active.is_empty()
    }

    #[inline]
    pub fn pending_cleanup_len(&self) -> usize {
        self.pending_cleanup.len()
    }

    #[inline]
    pub fn evicted_total(&self) -> u64 {
        self.evicted_total
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn managed_entity_ring_evicts_oldest_handles_at_cap() {
        let mut ring = ManagedEntityRing::new();

        // Simulate 50 SkyDropPed spawns (`0x10_0001..=0x10_0032`).
        for i in 1u64..=50 {
            let ptr = 0x10_0000 + i;
            let _ = ring.push(ManagedEntityKind::Ped, ptr, "whale_drop");
            assert!(
                ring.len() <= MAX_MANAGED_ENTITIES,
                "active tracked entities must never exceed {MAX_MANAGED_ENTITIES}"
            );
        }

        assert_eq!(ring.len(), MAX_MANAGED_ENTITIES);
        assert_eq!(ring.evicted_total(), 18);
        assert_eq!(ring.pending_cleanup_len(), 18);

        let evicted = ring.take_pending_cleanup();
        assert_eq!(evicted.len(), 18);
        assert_eq!(evicted[0].ptr, 0x10_0001);
        assert_eq!(evicted[17].ptr, 0x10_0012);
        assert_eq!(ring.pending_cleanup_len(), 0);

        // Remaining active handles are the newest 32 (`0x10_0013..=0x10_0032`).
        let remaining = ring.drain_all();
        assert_eq!(remaining.len(), 32);
        assert_eq!(remaining[0].ptr, 0x10_0013);
        assert_eq!(remaining[31].ptr, 0x10_0032);
        assert!(ring.is_empty());
    }
}
