//! Multi-Slot Chaos Roulette Scheduler (`MAX_ACTIVE_SLOTS = 4`) with Conflict Groups,
//! Meta-Effects, and Leonida Breaking News Chyron headline synthesis.
//!
//! Built from day 1 for multi-slot overlapping chaos (`Classic` 1-slot or 3-slot,
//! `Insane` 4-slot, `Chill` 1-2 slot) while guaranteeing mutually exclusive channels
//! (`Sky`, `Time`, `Gravity`, `PedScale`, `Overlay`) never collide in simultaneous slots.

/// Maximum concurrent timed chaos slots supported by the scheduler & Vice Glass HUD stack.
pub const MAX_ACTIVE_SLOTS: usize = 4;

/// Conflict group preventing mutually exclusive effects from occupying simultaneous slots.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ConflictGroup {
    None,
    Sky,
    Time,
    Gravity,
    PedScale,
    Overlay,
}

/// All Phase-1 Chaos Roulette effects (24 gameplay effects + 3 Meta-Effects).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ChaosEffectId {
    // 24 Gameplay Effects (Phase 1)
    WhaleDrop,
    TwoHeadedGatorRain,
    WheelchairRain,
    TwerkFlashmob,
    PoleDanceFlashmob,
    NudistStreet,
    BlackHoleVortex,
    AntiGravTraffic,
    MayhemPinball,
    JumpAround,
    AcidSkyTrip,
    PurpleDrankSlowMo,
    SuperHotTime,
    TinyAntMan,
    GiantTitan,
    GigachadMorph,
    BalloonMorph,
    RandomCursedOutfit,
    TsunamiFlood,
    HurricaneWind,
    MoonGravity,
    YeetCarsSkyward,
    EveryoneSurrenders,
    BennyHillTurbo,
    FireworkRave,

    // Meta-Effects (Phase 1 foundation, expanded further in Phase 2)
    MetaComboTime,
    MetaClearActive,
    MetaRefillTimers,
}

pub const PHASE1_EFFECT_POOL: &[ChaosEffectId] = &[
    ChaosEffectId::WhaleDrop,
    ChaosEffectId::TwoHeadedGatorRain,
    ChaosEffectId::WheelchairRain,
    ChaosEffectId::TwerkFlashmob,
    ChaosEffectId::PoleDanceFlashmob,
    ChaosEffectId::NudistStreet,
    ChaosEffectId::BlackHoleVortex,
    ChaosEffectId::AntiGravTraffic,
    ChaosEffectId::MayhemPinball,
    ChaosEffectId::JumpAround,
    ChaosEffectId::AcidSkyTrip,
    ChaosEffectId::PurpleDrankSlowMo,
    ChaosEffectId::SuperHotTime,
    ChaosEffectId::TinyAntMan,
    ChaosEffectId::GiantTitan,
    ChaosEffectId::GigachadMorph,
    ChaosEffectId::BalloonMorph,
    ChaosEffectId::RandomCursedOutfit,
    ChaosEffectId::TsunamiFlood,
    ChaosEffectId::HurricaneWind,
    ChaosEffectId::MoonGravity,
    ChaosEffectId::YeetCarsSkyward,
    ChaosEffectId::EveryoneSurrenders,
    ChaosEffectId::BennyHillTurbo,
    ChaosEffectId::FireworkRave,
];

impl ChaosEffectId {
    pub const fn label(self) -> &'static str {
        match self {
            Self::WhaleDrop => "WHALE DROP",
            Self::TwoHeadedGatorRain => "2-HEADED GATOR RAIN",
            Self::WheelchairRain => "WHEELCHAIR RAIN",
            Self::TwerkFlashmob => "TWERK FLASHMOB",
            Self::PoleDanceFlashmob => "POLE DANCE FLASHMOB",
            Self::NudistStreet => "NUDIST STREET",
            Self::BlackHoleVortex => "BLACK HOLE VORTEX",
            Self::AntiGravTraffic => "ANTI-GRAV TRAFFIC",
            Self::MayhemPinball => "PINBALL TRAFFIC",
            Self::JumpAround => "JUMP AROUND!",
            Self::AcidSkyTrip => "ACID SKY TRIP",
            Self::PurpleDrankSlowMo => "PURPLE DRANK 0.55x",
            Self::SuperHotTime => "SUPER-HOT TIME",
            Self::TinyAntMan => "TINY ANT-MAN",
            Self::GiantTitan => "GIANT TITAN",
            Self::GigachadMorph => "GIGACHAD MORPH",
            Self::BalloonMorph => "BALLOON UNIT",
            Self::RandomCursedOutfit => "CURSED DRIP SWAP",
            Self::TsunamiFlood => "TSUNAMI +15m",
            Self::HurricaneWind => "HURRICANE WIND",
            Self::MoonGravity => "MOON GRAVITY",
            Self::YeetCarsSkyward => "YEET ALL CARS",
            Self::EveryoneSurrenders => "MASS SURRENDER",
            Self::BennyHillTurbo => "BENNY HILL 2x",
            Self::FireworkRave => "FIREWORK RAVE",
            Self::MetaComboTime => "COMBO TIME (3x)",
            Self::MetaClearActive => "CLEAR ALL CHAOS",
            Self::MetaRefillTimers => "REFILL TIMERS",
        }
    }

    pub const fn headline(self) -> &'static str {
        match self {
            Self::WhaleDrop => "FLORIDA MAN SUMMONS HUMPBACK WHALE ON OCEAN BEACH",
            Self::TwoHeadedGatorRain => "GRASSRIVERS ALERT: TWO-HEADED GATORS RAINING FROM SKY",
            Self::WheelchairRain => "VICE DOT WARNING: ROCKET WHEELCHAIRS FALLING ON I-95",
            Self::TwerkFlashmob => "BREAKING: ENTIRE VICE CITY BLOCK ERUPTS INTO TWERK FLASHMOB",
            Self::PoleDanceFlashmob => "DELIGHTS CABARET ROUTINE SPILLS ONTO LEONIDA BOULEVARD",
            Self::NudistStreet => "HEATWAVE ADVISORY: LEONIDA DECLARES CLOTHING OPTIONAL",
            Self::BlackHoleVortex => "SCIENTISTS BAFFLED BY SINGULARITY ON OCEAN DRIVE",
            Self::AntiGravTraffic => "TRAFFIC UPDATE: CARS NOW FLOATING TOWARD LOW EARTH ORBIT",
            Self::MayhemPinball => "PORT GELLHORN DRIVERS SWITCH TO FULL PINBALL PHYSICS",
            Self::JumpAround => "SEISMIC ALERT: RESIDENTS UNABLE TO STOP JUMPING",
            Self::AcidSkyTrip => "WATER SUPPLY SPIKED: VICE SKY TURNS NEON PSYCHEDELIC",
            Self::PurpleDrankSlowMo => "PURPLE DRANK SPILL SLOWS LEONIDA TIME TO 0.55X",
            Self::SuperHotTime => "TIME ONLY MOVES WHEN FLORIDA MAN MOVES",
            Self::TinyAntMan => "LOCAL MAN SHRINKS TO 50% HEIGHT, STILL MENACING TRAFFIC",
            Self::GiantTitan => "225CM FLORIDA TITAN SPOTTED STOMPING DOWNTOWN",
            Self::GigachadMorph => "SUSPECT REACHES ILLEGAL SHOULDER-TO-WAIST RATIO",
            Self::BalloonMorph => "BUFFET INCIDENT LEAVES LOCAL MAN COMPLETELY SPHERICAL",
            Self::RandomCursedOutfit => "FASHION POLICE ISSUE APB FOR CURSED LEONIDA OUTFIT",
            Self::TsunamiFlood => "LEONIDA KEYS FLOOD: SEA LEVEL SURGES +15 METERS",
            Self::HurricaneWind => "CATEGORY 5 HURRICANE HITS VICE BEACH WITHOUT WARNING",
            Self::MoonGravity => "GRAVITY SUSPENDED ACROSS LEONIDA PENDING BUDGET VOTE",
            Self::YeetCarsSkyward => "VALET GONE WRONG: EVERY CAR LAUNCHED INTO STRATOSPHERE",
            Self::EveryoneSurrenders => "FLORIDA MAN STEPS OUTSIDE; ENTIRE STREET SURRENDERS",
            Self::BennyHillTurbo => "BENNY HILL PROTOCOL: LEONIDA RUNNING AT 2X TURBO SPEED",
            Self::FireworkRave => "UNAUTHORIZED FIREWORK BARRAGE LIGHTS UP VICE SKYLINE",
            Self::MetaComboTime => "CHAOS OVERLOAD: TRIPLE COMBO TIME ENGAGED!",
            Self::MetaClearActive => "EMERGENCY RESET: ALL ACTIVE CHAOS EFFECTS CLEARED",
            Self::MetaRefillTimers => "OVERTIME PROTOCOL: ALL CHAOS TIMERS REFILLED!",
        }
    }

    pub const fn conflict_group(self) -> ConflictGroup {
        match self {
            Self::AcidSkyTrip => ConflictGroup::Sky,
            Self::PurpleDrankSlowMo | Self::SuperHotTime | Self::BennyHillTurbo => {
                ConflictGroup::Time
            }
            Self::MoonGravity => ConflictGroup::Gravity,
            Self::TinyAntMan | Self::GiantTitan | Self::GigachadMorph | Self::BalloonMorph => {
                ConflictGroup::PedScale
            }
            _ => ConflictGroup::None,
        }
    }

    pub const fn is_timed(self) -> bool {
        matches!(
            self,
            Self::NudistStreet
                | Self::BlackHoleVortex
                | Self::AntiGravTraffic
                | Self::MayhemPinball
                | Self::JumpAround
                | Self::AcidSkyTrip
                | Self::PurpleDrankSlowMo
                | Self::SuperHotTime
                | Self::TinyAntMan
                | Self::GiantTitan
                | Self::GigachadMorph
                | Self::BalloonMorph
                | Self::TsunamiFlood
                | Self::HurricaneWind
                | Self::MoonGravity
                | Self::BennyHillTurbo
        )
    }

    pub const fn is_meta(self) -> bool {
        matches!(
            self,
            Self::MetaComboTime | Self::MetaClearActive | Self::MetaRefillTimers
        )
    }
}

/// Active timed slot inside [`ChaosScheduler`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChaosSlot {
    pub slot_idx: u8,
    pub effect: ChaosEffectId,
    pub remaining_secs: f32,
    pub total_secs: f32,
}

/// Emitted by [`ChaosScheduler`] so `hook.rs` applies/reverts exact engine actions cleanly.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChaosTransition {
    Activate { slot: u8, effect: ChaosEffectId },
    Deactivate { slot: u8, effect: ChaosEffectId },
    InstantTrigger { effect: ChaosEffectId },
}

/// Single row in the Vice Glass Chaos HUD stack.
#[derive(Clone, Debug, PartialEq)]
pub struct ChaosHudSlot {
    pub label: String,
    pub remaining_secs: f32,
    pub total_secs: f32,
    pub is_instant: bool,
}

/// Lightweight telemetry snapshot consumed by `src/render.rs` (zero locks on hot path when inactive).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChaosHudSnapshot {
    pub enabled: bool,
    pub news_chyron: bool,
    pub interval_secs: u16,
    pub max_slots: u8,
    pub next_roll_secs: f32,
    pub total_rolled: u32,
    pub slots: Vec<ChaosHudSlot>,
    pub headline: String,
}

/// Deterministic PRNG multi-slot Chaos Roulette state machine.
#[derive(Clone, Debug)]
pub struct ChaosScheduler {
    pub enabled: bool,
    pub interval_secs: u16,
    pub max_slots: u8,
    pub news_chyron: bool,
    pub next_roll_in: f32,
    pub total_rolled: u32,
    rng_state: u64,
    last_rolled: Option<ChaosEffectId>,
    slots: Vec<ChaosSlot>,
    recent_instant: Option<(ChaosEffectId, f32)>,
    pending_combo_rolls: u8,
    combo_delay_secs: f32,
    headline: String,
}

impl Default for ChaosScheduler {
    fn default() -> Self {
        Self::new(fallback_seed())
    }
}

const fn fallback_seed() -> u64 {
    0x6D30_C4A0_5123_7766
}

impl ChaosScheduler {
    pub fn new(seed: u64) -> Self {
        Self {
            enabled: false,
            interval_secs: 25,
            max_slots: 1,
            news_chyron: true,
            next_roll_in: 25.0,
            total_rolled: 0,
            rng_state: if seed == 0 { fallback_seed() } else { seed },
            last_rolled: None,
            slots: Vec::with_capacity(MAX_ACTIVE_SLOTS),
            recent_instant: None,
            pending_combo_rolls: 0,
            combo_delay_secs: 0.0,
            headline: String::new(),
        }
    }

    pub fn active_slots(&self) -> &[ChaosSlot] {
        &self.slots
    }

    /// Configures Chaos Roulette (`interval_secs` clamped `5..=120`, `max_slots` clamped `1..=MAX_ACTIVE_SLOTS`).
    /// When disabled, emits `Deactivate` for every active slot cleanly.
    pub fn configure(
        &mut self,
        enabled: bool,
        interval_secs: u16,
        max_slots: u8,
    ) -> Vec<ChaosTransition> {
        self.interval_secs = interval_secs.clamp(5, 120);
        self.max_slots = max_slots.clamp(1, MAX_ACTIVE_SLOTS as u8);
        if !enabled {
            self.enabled = false;
            self.pending_combo_rolls = 0;
            self.combo_delay_secs = 0.0;
            self.recent_instant = None;
            self.headline.clear();
            return self.clear_all_slots();
        }
        let was_enabled = self.enabled;
        self.enabled = true;
        let mut transitions = Vec::new();
        // Trim excess slots if user lowered `max_slots`.
        while self.slots.len() > self.max_slots as usize {
            if let Some(evicted) = self.evict_shortest_slot() {
                transitions.push(evicted);
            }
        }
        if !was_enabled {
            self.next_roll_in = self.interval_secs as f32;
            transitions.extend(self.roll_random_now());
        }
        transitions
    }

    /// Clears all active timed slots and emits their `Deactivate` transitions.
    pub fn clear_all_slots(&mut self) -> Vec<ChaosTransition> {
        let mut out = Vec::with_capacity(self.slots.len());
        for s in self.slots.drain(..) {
            out.push(ChaosTransition::Deactivate {
                slot: s.slot_idx,
                effect: s.effect,
            });
        }
        self.recent_instant = None;
        out
    }

    /// Refills every active slot's countdown timer to full duration.
    pub fn refill_all_timers(&mut self) {
        for s in &mut self.slots {
            s.remaining_secs = s.total_secs;
        }
    }

    fn next_u64(&mut self) -> u64 {
        // xorshift64*
        let mut x = self.rng_state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng_state = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn pick_next_effect(&mut self) -> ChaosEffectId {
        let n = PHASE1_EFFECT_POOL.len();
        for _ in 0..8 {
            let idx = (self.next_u64() as usize) % n;
            let cand = PHASE1_EFFECT_POOL[idx];
            if Some(cand) != self.last_rolled
                && !self.slots.iter().any(|s| s.effect == cand)
            {
                return cand;
            }
        }
        // Fallback linear scan if nearly all slots are filled.
        for &cand in PHASE1_EFFECT_POOL {
            if Some(cand) != self.last_rolled {
                return cand;
            }
        }
        PHASE1_EFFECT_POOL[0]
    }

    fn allocate_slot_index(&self) -> u8 {
        for idx in 0..MAX_ACTIVE_SLOTS as u8 {
            if !self.slots.iter().any(|s| s.slot_idx == idx) {
                return idx;
            }
        }
        0
    }

    fn evict_shortest_slot(&mut self) -> Option<ChaosTransition> {
        let (pos, _) = self
            .slots
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| {
                a.remaining_secs
                    .partial_cmp(&b.remaining_secs)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })?;
        let removed = self.slots.remove(pos);
        Some(ChaosTransition::Deactivate {
            slot: removed.slot_idx,
            effect: removed.effect,
        })
    }

    /// Triggers a specific effect (gameplay or meta-effect), honoring conflict groups & slot caps.
    pub fn trigger_effect(&mut self, effect: ChaosEffectId) -> Vec<ChaosTransition> {
        let mut out = Vec::new();
        self.last_rolled = Some(effect);
        self.total_rolled = self.total_rolled.saturating_add(1);
        self.headline = effect.headline().to_owned();

        match effect {
            ChaosEffectId::MetaClearActive => {
                out.extend(self.clear_all_slots());
                self.recent_instant = Some((effect, 5.0));
                return out;
            }
            ChaosEffectId::MetaRefillTimers => {
                self.refill_all_timers();
                self.recent_instant = Some((effect, 5.0));
                return out;
            }
            ChaosEffectId::MetaComboTime => {
                // Immediately fire 1 effect and schedule 2 more spaced 2s apart (3 total over 6s).
                self.pending_combo_rolls = self.pending_combo_rolls.saturating_add(2);
                self.combo_delay_secs = 2.0;
                self.recent_instant = Some((effect, 6.0));
                out.extend(self.roll_random_now());
                return out;
            }
            _ => {}
        }

        if !effect.is_timed() {
            self.recent_instant = Some((effect, 5.0));
            out.push(ChaosTransition::InstantTrigger { effect });
            return out;
        }

        // Timed effect: enforce conflict group exclusivity first!
        let grp = effect.conflict_group();
        if grp != ConflictGroup::None {
            let mut i = 0;
            while i < self.slots.len() {
                if self.slots[i].effect.conflict_group() == grp {
                    let evicted = self.slots.remove(i);
                    out.push(ChaosTransition::Deactivate {
                        slot: evicted.slot_idx,
                        effect: evicted.effect,
                    });
                } else {
                    i += 1;
                }
            }
        }
        // Also replace exact duplicate if already active.
        if let Some(pos) = self.slots.iter().position(|s| s.effect == effect) {
            let evicted = self.slots.remove(pos);
            out.push(ChaosTransition::Deactivate {
                slot: evicted.slot_idx,
                effect: evicted.effect,
            });
        }
        // Enforce active slot cap (`1..=MAX_ACTIVE_SLOTS`).
        let cap = (self.max_slots as usize).clamp(1, MAX_ACTIVE_SLOTS);
        while self.slots.len() >= cap {
            if let Some(evicted) = self.evict_shortest_slot() {
                out.push(evicted);
            } else {
                break;
            }
        }

        let slot_idx = self.allocate_slot_index();
        let dur = self.interval_secs.max(5) as f32;
        self.slots.push(ChaosSlot {
            slot_idx,
            effect,
            remaining_secs: dur,
            total_secs: dur,
        });
        out.push(ChaosTransition::Activate {
            slot: slot_idx,
            effect,
        });
        out
    }

    /// Rolls one random Phase-1 effect immediately (without immediate repeat).
    pub fn roll_random_now(&mut self) -> Vec<ChaosTransition> {
        let eff = self.pick_next_effect();
        self.trigger_effect(eff)
    }

    /// Advances active timers, combo bursts, and scheduled rolls by `dt_secs`.
    pub fn tick(&mut self, dt_secs: f32) -> Vec<ChaosTransition> {
        if !dt_secs.is_finite() || dt_secs <= 0.0 {
            return Vec::new();
        }
        let dt = dt_secs.min(2.0);
        let mut out = Vec::new();

        // Advance transient instant-banner countdown.
        if let Some((_, ref mut rem)) = self.recent_instant {
            *rem -= dt;
            if *rem <= 0.0 {
                self.recent_instant = None;
            }
        }

        // Advance active timed slots & expire cleanly.
        let mut i = 0;
        while i < self.slots.len() {
            self.slots[i].remaining_secs -= dt;
            if self.slots[i].remaining_secs <= 0.0 {
                let expired = self.slots.remove(i);
                out.push(ChaosTransition::Deactivate {
                    slot: expired.slot_idx,
                    effect: expired.effect,
                });
            } else {
                i += 1;
            }
        }

        // Step MetaComboTime rapid burst rolls.
        if self.pending_combo_rolls > 0 {
            self.combo_delay_secs -= dt;
            if self.combo_delay_secs <= 0.0 {
                self.pending_combo_rolls -= 1;
                self.combo_delay_secs = 2.0;
                out.extend(self.roll_random_now());
            }
        }

        // Step periodic Chaos Roulette timer if enabled.
        if self.enabled {
            self.next_roll_in -= dt;
            if self.next_roll_in <= 0.0 {
                self.next_roll_in = self.interval_secs.max(5) as f32;
                out.extend(self.roll_random_now());
            }
        }

        out
    }

    /// Builds a compact HUD snapshot (up to `MAX_ACTIVE_SLOTS = 4` bars + headline).
    pub fn hud_snapshot(&self) -> ChaosHudSnapshot {
        let mut bars = Vec::with_capacity(MAX_ACTIVE_SLOTS);
        for s in &self.slots {
            bars.push(ChaosHudSlot {
                label: s.effect.label().to_owned(),
                remaining_secs: s.remaining_secs.max(0.0),
                total_secs: s.total_secs.max(1.0),
                is_instant: false,
            });
        }
        if bars.len() < MAX_ACTIVE_SLOTS
            && let Some((eff, rem)) = self.recent_instant
        {
            bars.push(ChaosHudSlot {
                label: eff.label().to_owned(),
                remaining_secs: rem.max(0.0),
                total_secs: 5.0,
                is_instant: true,
            });
        }
        ChaosHudSnapshot {
            enabled: self.enabled || !bars.is_empty(),
            news_chyron: self.news_chyron,
            interval_secs: self.interval_secs,
            max_slots: self.max_slots,
            next_roll_secs: self.next_roll_in.max(0.0),
            total_rolled: self.total_rolled,
            slots: bars,
            headline: self.headline.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chaos_multi_slot_respects_conflict_groups_and_meta_effects() {
        let mut sched = ChaosScheduler::new(0x1337_CAFE);
        let _ = sched.configure(true, 30, MAX_ACTIVE_SLOTS as u8);
        let _ = sched.clear_all_slots();

        // Activate 4 compatible timed effects across 4 distinct conflict groups -> fills all 4 slots!
        let _ = sched.trigger_effect(ChaosEffectId::AcidSkyTrip); // Sky
        let _ = sched.trigger_effect(ChaosEffectId::PurpleDrankSlowMo); // Time
        let _ = sched.trigger_effect(ChaosEffectId::MoonGravity); // Gravity
        let _ = sched.trigger_effect(ChaosEffectId::TinyAntMan); // PedScale
        assert_eq!(sched.active_slots().len(), MAX_ACTIVE_SLOTS);

        // Trigger a conflicting Time effect (`SuperHotTime`): MUST evict `PurpleDrankSlowMo` so
        // two Time-group effects NEVER occupy simultaneous slots!
        let tr = sched.trigger_effect(ChaosEffectId::SuperHotTime);
        assert!(tr.iter().any(|t| matches!(
            t,
            ChaosTransition::Deactivate {
                effect: ChaosEffectId::PurpleDrankSlowMo,
                ..
            }
        )));
        let time_count = sched
            .active_slots()
            .iter()
            .filter(|s| s.effect.conflict_group() == ConflictGroup::Time)
            .count();
        assert_eq!(time_count, 1);

        // Trigger a conflicting PedScale effect (`GiantTitan`): MUST evict `TinyAntMan`!
        let tr2 = sched.trigger_effect(ChaosEffectId::GiantTitan);
        assert!(tr2.iter().any(|t| matches!(
            t,
            ChaosTransition::Deactivate {
                effect: ChaosEffectId::TinyAntMan,
                ..
            }
        )));
        assert_eq!(sched.active_slots().len(), MAX_ACTIVE_SLOTS);

        // Test MetaClearActive: emits Deactivate for every active slot & empties all slots.
        let cleared = sched.trigger_effect(ChaosEffectId::MetaClearActive);
        assert_eq!(cleared.len(), MAX_ACTIVE_SLOTS);
        assert!(sched.active_slots().is_empty());

        // Test MetaComboTime: rolls 1 immediately + 2 more over the next 4 seconds (3 total)!
        let rolled_before = sched.total_rolled;
        let _ = sched.trigger_effect(ChaosEffectId::MetaComboTime);
        let _ = sched.tick(2.1);
        let _ = sched.tick(2.1);
        // MetaComboTime itself + 3 rolled effects = +4 total_rolled!
        assert!(sched.total_rolled >= rolled_before + 4);
        assert!(sched.active_slots().len() <= MAX_ACTIVE_SLOTS);

        // Also test no immediate back-to-back duplicate roll across 40 consecutive rolls.
        let mut prev = None;
        for _ in 0..40 {
            let next = sched.pick_next_effect();
            if let Some(p) = prev {
                assert_ne!(next, p, "should never roll identical effect back-to-back");
            }
            sched.last_rolled = Some(next);
            prev = Some(next);
        }
    }
}
