//! Ref-Counted `EffectChannel` Arbitrator with lazy `VanillaBaseline` capture.
//!
//! Prevents shared-state collisions whenever multiple goofy/trip/chaos layers
//! mutate the same engine globals (`CTimeCycle` sky color, `cam_fov_deg`,
//! `fw_timer_time_scale`, `CPhysics` gravity, player scale, and body morph presets).
//!
//! Example:
//! - Player enables **Purple Drank (Lean)** (`TimeScale = 0.55x`).
//! - **Chaos Roulette** rolls **Super-Hot Time** (`TimeScale = 0.15x..1.0x`).
//! - When Super-Hot expires, the arbitrator automatically restores **0.55x** (Lean Mode),
//!   NOT naive `1.0x`, and only restores exact `VanillaBaseline` once every layer clears!

use std::collections::BTreeMap;

/// Shared engine channels governed by the arbitrator.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum EffectChannel {
    Sky,
    Fov,
    TimeScale,
    Gravity,
    Scale,
    Morphs,
}

/// Identifies an independent writer on an [`EffectChannel`].
///
/// Higher [`EffectSource::priority`] wins when multiple layers are active on the same channel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum EffectSource {
    UserBase,
    TripLean,
    TripAcid,
    TripBathSalts,
    SuperHot,
    FreakBodyPreset,
    ChaosSlot(u8),
}

impl EffectSource {
    #[inline]
    pub const fn priority(self) -> u8 {
        match self {
            Self::UserBase => 10,
            Self::TripLean => 20,
            Self::TripAcid => 25,
            Self::TripBathSalts => 30,
            Self::SuperHot => 35,
            Self::FreakBodyPreset => 40,
            Self::ChaosSlot(s) => 50u8.saturating_add(s),
        }
    }
}

/// Typed value written to a channel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ChannelValue {
    Sky(Option<[f32; 3]>),
    Fov(f32),
    TimeScale(f32),
    Gravity(f32),
    Scale(f32),
    MorphPreset(u8),
}

/// Lazily captured vanilla baseline per channel before the first active mutation.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VanillaBaseline {
    pub sky: Option<Option<[f32; 3]>>,
    pub fov: Option<f32>,
    pub time_scale: Option<f32>,
    pub gravity: Option<f32>,
    pub scale: Option<f32>,
    pub morph_preset: Option<u8>,
}

impl VanillaBaseline {
    #[inline]
    pub fn sky_or_default(&self) -> Option<[f32; 3]> {
        self.sky.unwrap_or(None)
    }

    #[inline]
    pub fn fov_or_default(&self) -> f32 {
        self.fov.unwrap_or(0.0)
    }

    #[inline]
    pub fn time_scale_or_default(&self) -> f32 {
        self.time_scale.unwrap_or(1.0)
    }

    #[inline]
    pub fn gravity_or_default(&self) -> f32 {
        self.gravity.unwrap_or(1.0)
    }

    #[inline]
    pub fn scale_or_default(&self) -> f32 {
        self.scale.unwrap_or(1.0)
    }

    #[inline]
    pub fn morph_preset_or_default(&self) -> u8 {
        self.morph_preset.unwrap_or(0)
    }
}

/// Resolved snapshot of every channel after an arbitration update.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ResolvedChannels {
    pub sky: Option<Option<[f32; 3]>>,
    pub fov: Option<f32>,
    pub time_scale: Option<f32>,
    pub gravity: Option<f32>,
    pub scale: Option<f32>,
    pub morph_preset: Option<u8>,
}

#[derive(Clone, Copy, Debug)]
struct LayerEntry<T> {
    val: T,
    seq: u64,
}

/// Priority-resolved, ref-counted arbitrator for all 6 shared goofy channels.
#[derive(Clone, Debug, Default)]
pub struct EffectArbitrator {
    seq: u64,
    baseline: VanillaBaseline,
    sky: BTreeMap<EffectSource, LayerEntry<Option<[f32; 3]>>>,
    fov: BTreeMap<EffectSource, LayerEntry<f32>>,
    time_scale: BTreeMap<EffectSource, LayerEntry<f32>>,
    gravity: BTreeMap<EffectSource, LayerEntry<f32>>,
    scale: BTreeMap<EffectSource, LayerEntry<f32>>,
    morphs: BTreeMap<EffectSource, LayerEntry<u8>>,
}

fn pick_winner<T: Copy>(map: &BTreeMap<EffectSource, LayerEntry<T>>) -> Option<T> {
    map.iter()
        .max_by_key(|(src, entry)| (src.priority(), entry.seq))
        .map(|(_, entry)| entry.val)
}

impl EffectArbitrator {
    pub const fn new() -> Self {
        Self {
            seq: 0,
            baseline: VanillaBaseline {
                sky: None,
                fov: None,
                time_scale: None,
                gravity: None,
                scale: None,
                morph_preset: None,
            },
            sky: BTreeMap::new(),
            fov: BTreeMap::new(),
            time_scale: BTreeMap::new(),
            gravity: BTreeMap::new(),
            scale: BTreeMap::new(),
            morphs: BTreeMap::new(),
        }
    }

    #[inline]
    fn next_seq(&mut self) -> u64 {
        self.seq = self.seq.wrapping_add(1);
        self.seq
    }

    /// Returns the captured vanilla baseline (for diagnostics & tests).
    pub fn baseline(&self) -> VanillaBaseline {
        self.baseline
    }

    /// Sets or updates a layer on `Sky` (lazily capturing `live_baseline` on first mutation).
    pub fn set_sky(
        &mut self,
        source: EffectSource,
        rgb: Option<[f32; 3]>,
        live_baseline: Option<[f32; 3]>,
    ) -> Option<[f32; 3]> {
        if self.sky.is_empty() && self.baseline.sky.is_none() {
            self.baseline.sky = Some(live_baseline);
        }
        let seq = self.next_seq();
        self.sky.insert(source, LayerEntry { val: rgb, seq });
        self.resolve_sky()
    }

    /// Sets or updates a layer on `Fov` (lazily capturing `live_baseline` on first mutation).
    pub fn set_fov(&mut self, source: EffectSource, fov: f32, live_baseline: f32) -> f32 {
        if self.fov.is_empty() && self.baseline.fov.is_none() {
            self.baseline.fov = Some(if live_baseline.is_finite() {
                live_baseline
            } else {
                0.0
            });
        }
        let seq = self.next_seq();
        self.fov.insert(
            source,
            LayerEntry {
                val: if fov.is_finite() { fov } else { 0.0 },
                seq,
            },
        );
        self.resolve_fov()
    }

    /// Sets or updates a layer on `TimeScale` (lazily capturing `live_baseline` on first mutation).
    pub fn set_time_scale(&mut self, source: EffectSource, scale: f32, live_baseline: f32) -> f32 {
        if self.time_scale.is_empty() && self.baseline.time_scale.is_none() {
            self.baseline.time_scale = Some(if live_baseline.is_finite() && live_baseline > 0.01 {
                live_baseline.clamp(0.05, 4.0)
            } else {
                1.0
            });
        }
        let seq = self.next_seq();
        let clamped = if scale.is_finite() {
            scale.clamp(0.05, 4.0)
        } else {
            1.0
        };
        self.time_scale
            .insert(source, LayerEntry { val: clamped, seq });
        self.resolve_time_scale()
    }

    /// Sets or updates a layer on `Gravity` (lazily capturing `live_baseline` on first mutation).
    pub fn set_gravity(&mut self, source: EffectSource, grav: f32, live_baseline: f32) -> f32 {
        if self.gravity.is_empty() && self.baseline.gravity.is_none() {
            self.baseline.gravity = Some(if live_baseline.is_finite() {
                live_baseline.clamp(0.02, 3.0)
            } else {
                1.0
            });
        }
        let seq = self.next_seq();
        let clamped = if grav.is_finite() {
            grav.clamp(0.02, 3.0)
        } else {
            1.0
        };
        self.gravity
            .insert(source, LayerEntry { val: clamped, seq });
        self.resolve_gravity()
    }

    /// Sets or updates a layer on `Scale` (lazily capturing `live_baseline` on first mutation).
    pub fn set_scale(&mut self, source: EffectSource, scale: f32, live_baseline: f32) -> f32 {
        if self.scale.is_empty() && self.baseline.scale.is_none() {
            self.baseline.scale = Some(if live_baseline.is_finite() && live_baseline > 0.1 {
                live_baseline.clamp(0.35, 3.0)
            } else {
                1.0
            });
        }
        let seq = self.next_seq();
        let clamped = if scale.is_finite() {
            scale.clamp(0.35, 3.0)
        } else {
            1.0
        };
        self.scale.insert(source, LayerEntry { val: clamped, seq });
        self.resolve_scale()
    }

    /// Sets or updates a layer on `Morphs` (lazily capturing `live_baseline` on first mutation).
    pub fn set_morph_preset(&mut self, source: EffectSource, preset: u8, live_baseline: u8) -> u8 {
        if self.morphs.is_empty() && self.baseline.morph_preset.is_none() {
            self.baseline.morph_preset = Some(live_baseline);
        }
        let seq = self.next_seq();
        self.morphs.insert(source, LayerEntry { val: preset, seq });
        self.resolve_morph_preset()
    }

    /// Clears a single channel for `source` and returns the newly resolved value if `source` was present.
    pub fn clear_channel(&mut self, channel: EffectChannel, source: EffectSource) -> Option<ChannelValue> {
        match channel {
            EffectChannel::Sky => {
                self.sky.remove(&source)?;
                let v = self.resolve_sky();
                if self.sky.is_empty() {
                    self.baseline.sky = None;
                }
                Some(ChannelValue::Sky(v))
            }
            EffectChannel::Fov => {
                self.fov.remove(&source)?;
                let v = self.resolve_fov();
                if self.fov.is_empty() {
                    self.baseline.fov = None;
                }
                Some(ChannelValue::Fov(v))
            }
            EffectChannel::TimeScale => {
                self.time_scale.remove(&source)?;
                let v = self.resolve_time_scale();
                if self.time_scale.is_empty() {
                    self.baseline.time_scale = None;
                }
                Some(ChannelValue::TimeScale(v))
            }
            EffectChannel::Gravity => {
                self.gravity.remove(&source)?;
                let v = self.resolve_gravity();
                if self.gravity.is_empty() {
                    self.baseline.gravity = None;
                }
                Some(ChannelValue::Gravity(v))
            }
            EffectChannel::Scale => {
                self.scale.remove(&source)?;
                let v = self.resolve_scale();
                if self.scale.is_empty() {
                    self.baseline.scale = None;
                }
                Some(ChannelValue::Scale(v))
            }
            EffectChannel::Morphs => {
                self.morphs.remove(&source)?;
                let v = self.resolve_morph_preset();
                if self.morphs.is_empty() {
                    self.baseline.morph_preset = None;
                }
                Some(ChannelValue::MorphPreset(v))
            }
        }
    }

    /// Removes `source` across ALL 6 channels and returns only the channels that were affected.
    pub fn clear_source_all(&mut self, source: EffectSource) -> ResolvedChannels {
        let mut out = ResolvedChannels::default();
        if let Some(ChannelValue::Sky(v)) = self.clear_channel(EffectChannel::Sky, source) {
            out.sky = Some(v);
        }
        if let Some(ChannelValue::Fov(v)) = self.clear_channel(EffectChannel::Fov, source) {
            out.fov = Some(v);
        }
        if let Some(ChannelValue::TimeScale(v)) =
            self.clear_channel(EffectChannel::TimeScale, source)
        {
            out.time_scale = Some(v);
        }
        if let Some(ChannelValue::Gravity(v)) = self.clear_channel(EffectChannel::Gravity, source) {
            out.gravity = Some(v);
        }
        if let Some(ChannelValue::Scale(v)) = self.clear_channel(EffectChannel::Scale, source) {
            out.scale = Some(v);
        }
        if let Some(ChannelValue::MorphPreset(v)) =
            self.clear_channel(EffectChannel::Morphs, source)
        {
            out.morph_preset = Some(v);
        }
        out
    }

    /// Clears EVERY active layer on EVERY channel and returns the exact vanilla values to restore.
    pub fn sober_up_all(&mut self) -> ResolvedChannels {
        let out = ResolvedChannels {
            sky: Some(self.baseline.sky_or_default()),
            fov: Some(self.baseline.fov_or_default()),
            time_scale: Some(self.baseline.time_scale_or_default()),
            gravity: Some(self.baseline.gravity_or_default()),
            scale: Some(self.baseline.scale_or_default()),
            morph_preset: Some(self.baseline.morph_preset_or_default()),
        };
        self.sky.clear();
        self.fov.clear();
        self.time_scale.clear();
        self.gravity.clear();
        self.scale.clear();
        self.morphs.clear();
        self.baseline = VanillaBaseline::default();
        out
    }

    #[inline]
    pub fn resolve_sky(&self) -> Option<[f32; 3]> {
        pick_winner(&self.sky).unwrap_or_else(|| self.baseline.sky_or_default())
    }

    #[inline]
    pub fn resolve_fov(&self) -> f32 {
        pick_winner(&self.fov).unwrap_or_else(|| self.baseline.fov_or_default())
    }

    #[inline]
    pub fn resolve_time_scale(&self) -> f32 {
        pick_winner(&self.time_scale).unwrap_or_else(|| self.baseline.time_scale_or_default())
    }

    #[inline]
    pub fn resolve_gravity(&self) -> f32 {
        pick_winner(&self.gravity).unwrap_or_else(|| self.baseline.gravity_or_default())
    }

    #[inline]
    pub fn resolve_scale(&self) -> f32 {
        pick_winner(&self.scale).unwrap_or_else(|| self.baseline.scale_or_default())
    }

    #[inline]
    pub fn resolve_morph_preset(&self) -> u8 {
        pick_winner(&self.morphs).unwrap_or_else(|| self.baseline.morph_preset_or_default())
    }

    pub fn active_layer_count(&self, channel: EffectChannel) -> usize {
        match channel {
            EffectChannel::Sky => self.sky.len(),
            EffectChannel::Fov => self.fov.len(),
            EffectChannel::TimeScale => self.time_scale.len(),
            EffectChannel::Gravity => self.gravity.len(),
            EffectChannel::Scale => self.scale.len(),
            EffectChannel::Morphs => self.morphs.len(),
        }
    }

    pub fn any_active(&self) -> bool {
        !self.sky.is_empty()
            || !self.fov.is_empty()
            || !self.time_scale.is_empty()
            || !self.gravity.is_empty()
            || !self.scale.is_empty()
            || !self.morphs.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arbitrator_resolves_overlapping_trips_and_restores_baseline() {
        let mut arb = EffectArbitrator::new();

        // Capture a non-trivial vanilla baseline (1.0x timescale, 1.0x gravity, None sky, 0.0 FOV).
        let ts_lean = arb.set_time_scale(EffectSource::TripLean, 0.55, 1.0);
        let grav_lean = arb.set_gravity(EffectSource::TripLean, 0.45, 1.0);
        let sky_lean = arb.set_sky(EffectSource::TripLean, Some([0.62, 0.16, 0.96]), None);
        assert!((ts_lean - 0.55).abs() < 1e-4);
        assert!((grav_lean - 0.45).abs() < 1e-4);
        assert_eq!(sky_lean, Some([0.62, 0.16, 0.96]));

        // Stack Super-Hot Time on top of Lean Mode (higher priority than TripLean).
        let ts_sh = arb.set_time_scale(EffectSource::SuperHot, 0.15, 0.55);
        assert!((ts_sh - 0.15).abs() < 1e-4);
        assert_eq!(arb.active_layer_count(EffectChannel::TimeScale), 2);

        // Disable Super-Hot Time: TimeScale MUST return to Lean's 0.55x, NOT naive 1.0x!
        let delta = arb.clear_source_all(EffectSource::SuperHot);
        assert!((delta.time_scale.unwrap() - 0.55).abs() < 1e-4);
        assert!((arb.resolve_time_scale() - 0.55).abs() < 1e-4);
        assert_eq!(arb.active_layer_count(EffectChannel::TimeScale), 1);

        // Stack Acid Sky + Chaos Slot FOV, then call SoberUpAndResetGoofy -> exact VanillaBaseline!
        let _ = arb.set_sky(EffectSource::TripAcid, Some([0.1, 0.9, 0.4]), None);
        let _ = arb.set_fov(EffectSource::ChaosSlot(0), 96.0, 0.0);
        let _ = arb.set_scale(EffectSource::FreakBodyPreset, 0.50, 1.0);
        let _ = arb.set_morph_preset(EffectSource::FreakBodyPreset, 4, 0);

        let restored = arb.sober_up_all();
        assert_eq!(restored.sky, Some(None));
        assert!((restored.fov.unwrap() - 0.0).abs() < 1e-4);
        assert!((restored.time_scale.unwrap() - 1.0).abs() < 1e-4);
        assert!((restored.gravity.unwrap() - 1.0).abs() < 1e-4);
        assert!((restored.scale.unwrap() - 1.0).abs() < 1e-4);
        assert_eq!(restored.morph_preset, Some(0));
        assert!(!arb.any_active());
    }
}
