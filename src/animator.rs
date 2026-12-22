//! Frame-rate independent exponential damping animation engine shared by both the
//! M0 Mod Menu In-Game Overlay (60Hz / 144Hz / 300Hz) and Desktop Setup Launcher.
//!
//! Uses `value += (target - value) * (1.0 - (-speed * dt).exp())` so transitions behave
//! identically across every refresh rate with zero per-frame heap allocations.

use crate::menu::{BoostMenuState, ItemRight, MAX_VISIBLE_ROWS, SubmenuId};

/// Frame-rate independent exponential damping step.
/// Clamps `dt` to `[0.0, 0.05]` so momentary game hitches never cause wild overshoot.
#[inline]
pub fn damp(current: f32, target: f32, speed: f32, dt_secs: f32) -> f32 {
    if dt_secs <= 0.0 || speed <= 0.0 {
        return current;
    }
    let dt = dt_secs.min(0.05);
    let alpha = 1.0 - (-speed * dt).exp();
    let next = current + (target - current) * alpha;
    if (target - next).abs() < 0.0015 {
        target
    } else {
        next
    }
}

/// Stateful damped float channel.
#[derive(Clone, Copy, Debug)]
pub struct DampVal {
    pub cur: f32,
    pub target: f32,
    pub speed: f32,
}

impl DampVal {
    pub const fn new(initial: f32, speed: f32) -> Self {
        Self {
            cur: initial,
            target: initial,
            speed,
        }
    }

    #[inline]
    pub fn set_target(&mut self, target: f32) {
        self.target = target;
    }

    #[inline]
    pub fn snap(&mut self, value: f32) {
        self.cur = value;
        self.target = value;
    }

    #[inline]
    pub fn step(&mut self, dt_secs: f32) -> bool {
        let prev = self.cur;
        self.cur = damp(self.cur, self.target, self.speed, dt_secs);
        (self.cur - prev).abs() > 1e-5 || !self.is_settled()
    }

    #[inline]
    pub fn is_settled(&self) -> bool {
        (self.target - self.cur).abs() <= 0.0015
    }
}

/// Complete zero-allocation animation state for the In-Game Overlay.
#[derive(Clone, Debug)]
pub struct OverlayAnimator {
    /// Overlay open/close animation (`0.0 = closed`, `1.0 = fully open`, ~140ms transition).
    pub open_t: DampVal,
    /// Vertically sliding active row selection slot in visible-row coordinates (`0.0..MAX_VISIBLE_ROWS`).
    pub cursor_slot: DampVal,
    /// Horizontal sliding BOOST (`0.0`) <-> TRAINER (`1.0`) segmented pill.
    pub mode_tab: DampVal,
    /// Horizontal sliding sub-tab pill for categorized DLSS 5 Engine tabs (`0.0..=3.0`).
    pub dlss5_subtab: DampVal,
    /// Inspector cross-fade (`0.0 -> 1.0`) on item change.
    pub inspector_fade: DampVal,
    /// Per-visible-slot animated toggle switch thumb position (`0.0 = off`, `1.0 = on`).
    pub toggle_t: [f32; MAX_VISIBLE_ROWS],
    /// Per-visible-slot animated hybrid slider fill fraction (`0.0..=1.0`).
    pub slider_t: [f32; MAX_VISIBLE_ROWS],
    /// Gentle breathing phase (seconds) for the pulsing green `LIVE` indicator dot.
    pub pulse_secs: f32,
    last_submenu: Option<SubmenuId>,
    last_dlss5_tab: u8,
    last_cursor: usize,
    last_window_start: usize,
    last_open: bool,
    initialized: bool,
}

impl Default for OverlayAnimator {
    fn default() -> Self {
        Self::new()
    }
}

impl OverlayAnimator {
    pub const fn new() -> Self {
        Self {
            open_t: DampVal::new(0.0, 22.0), // ~136ms to 95% (matches 140ms target)
            cursor_slot: DampVal::new(0.0, 18.0),
            mode_tab: DampVal::new(0.0, 18.0),
            dlss5_subtab: DampVal::new(0.0, 18.0),
            inspector_fade: DampVal::new(1.0, 20.0),
            toggle_t: [0.0; MAX_VISIBLE_ROWS],
            slider_t: [0.0; MAX_VISIBLE_ROWS],
            pulse_secs: 0.0,
            last_submenu: None,
            last_dlss5_tab: 0,
            last_cursor: usize::MAX,
            last_window_start: 0,
            last_open: false,
            initialized: false,
        }
    }

    /// Snaps all channels directly to `state` (used for deterministic PNG snapshots & unit tests).
    pub fn snap_to(&mut self, state: &BoostMenuState) {
        let open_target = if state.open { 1.0 } else { 0.0 };
        self.open_t.snap(open_target);
        let (start, end) = state.visible_window();
        let slot = state.cursor.saturating_sub(start) as f32;
        self.cursor_slot.snap(slot);
        self.mode_tab
            .snap(if state.submenu.is_trainer() { 1.0 } else { 0.0 });
        self.dlss5_subtab.snap(state.active_subtab() as f32);
        self.inspector_fade.snap(1.0);
        for (s, idx) in (start..end).enumerate().take(MAX_VISIBLE_ROWS) {
            match &state.items[idx].right {
                ItemRight::Toggle(on) => self.toggle_t[s] = if *on { 1.0 } else { 0.0 },
                ItemRight::Slider { fraction, .. } => self.slider_t[s] = fraction.clamp(0.0, 1.0),
                _ => {}
            }
        }
        self.last_submenu = Some(state.submenu);
        self.last_dlss5_tab = state.active_subtab();
        self.last_cursor = state.cursor;
        self.last_window_start = start;
        self.last_open = state.open;
        self.initialized = true;
    }

    /// Advances all animations by `dt_secs` with exponential damping.
    /// Returns `true` if any animated visual channel changed on this frame.
    pub fn step(&mut self, state: &BoostMenuState, dt_secs: f32) -> bool {
        if !self.initialized {
            self.snap_to(state);
            return false;
        }
        let dt = dt_secs.clamp(0.0, 0.05);
        self.pulse_secs = (self.pulse_secs + dt) % 6.283_185_5;

        let open_target = if state.open { 1.0 } else { 0.0 };
        let opened_now = state.open && !self.last_open;
        self.last_open = state.open;
        self.open_t.set_target(open_target);

        let (start, end) = state.visible_window();
        let target_slot = state.cursor.saturating_sub(start) as f32;
        let cur_tab = state.active_subtab();
        let menu_switched = self.last_submenu != Some(state.submenu);
        let submenu_changed = menu_switched || self.last_dlss5_tab != cur_tab;

        if submenu_changed || opened_now {
            // Snap row pill cleanly when switching pages/opening so it doesn't fly across unrelated items.
            self.cursor_slot.snap(target_slot);
            self.inspector_fade.cur = 0.28;
            self.inspector_fade.set_target(1.0);
            for (s, idx) in (start..end).enumerate().take(MAX_VISIBLE_ROWS) {
                match &state.items[idx].right {
                    ItemRight::Toggle(on) => self.toggle_t[s] = if *on { 1.0 } else { 0.0 },
                    ItemRight::Slider { fraction, .. } => {
                        self.slider_t[s] = fraction.clamp(0.0, 1.0)
                    }
                    _ => {}
                }
            }
        } else {
            // Adjust smoothly if the scroll window shifted by N rows.
            if start != self.last_window_start {
                let shift = start as f32 - self.last_window_start as f32;
                self.cursor_slot.cur = (self.cursor_slot.cur - shift).clamp(0.0, MAX_VISIBLE_ROWS as f32);
                for (s, idx) in (start..end).enumerate().take(MAX_VISIBLE_ROWS) {
                    match &state.items[idx].right {
                        ItemRight::Toggle(on) => self.toggle_t[s] = if *on { 1.0 } else { 0.0 },
                        ItemRight::Slider { fraction, .. } => {
                            self.slider_t[s] = fraction.clamp(0.0, 1.0)
                        }
                        _ => {}
                    }
                }
            }
            self.cursor_slot.set_target(target_slot);
            if state.cursor != self.last_cursor {
                self.inspector_fade.cur = 0.35;
                self.inspector_fade.set_target(1.0);
            }
        }

        self.mode_tab
            .set_target(if state.submenu.is_trainer() { 1.0 } else { 0.0 });
        if menu_switched || opened_now {
            // Snap sub-tab indicator when entering a different menu (e.g. 4-tab -> 3-tab)
            self.dlss5_subtab.snap(cur_tab as f32);
        } else {
            self.dlss5_subtab.set_target(cur_tab as f32);
        }

        self.last_submenu = Some(state.submenu);
        self.last_dlss5_tab = cur_tab;
        self.last_cursor = state.cursor;
        self.last_window_start = start;

        let mut moved = false;
        moved |= self.open_t.step(dt);
        moved |= self.cursor_slot.step(dt);
        moved |= self.mode_tab.step(dt);
        moved |= self.dlss5_subtab.step(dt);
        moved |= self.inspector_fade.step(dt);

        if !state.open && self.open_t.cur <= 0.015 && !self.open_t.is_settled() {
            // Once the closing fade crosses the visibility cutoff (0.015), snap remaining
            // close channels to settled so `is_animating()` never stays stuck `true` when HUD is off.
            self.open_t.snap(0.0);
            self.cursor_slot.snap(target_slot);
            self.mode_tab
                .snap(if state.submenu.is_trainer() { 1.0 } else { 0.0 });
            self.dlss5_subtab.snap(cur_tab as f32);
            self.inspector_fade.snap(1.0);
            moved = true;
        }

        for (s, idx) in (start..end).enumerate().take(MAX_VISIBLE_ROWS) {
            match &state.items[idx].right {
                ItemRight::Toggle(on) => {
                    let tgt = if *on { 1.0 } else { 0.0 };
                    let prev = self.toggle_t[s];
                    self.toggle_t[s] = damp(prev, tgt, 20.0, dt);
                    if (self.toggle_t[s] - prev).abs() > 1e-4 {
                        moved = true;
                    }
                }
                ItemRight::Slider { fraction, .. } => {
                    let tgt = fraction.clamp(0.0, 1.0);
                    let prev = self.slider_t[s];
                    self.slider_t[s] = damp(prev, tgt, 20.0, dt);
                    if (self.slider_t[s] - prev).abs() > 1e-4 {
                        moved = true;
                    }
                }
                _ => {}
            }
        }

        moved
    }

    /// True whenever the overlay has an active transition (including fade-out after closing).
    #[inline]
    pub fn is_animating(&self) -> bool {
        !self.open_t.is_settled()
            || !self.cursor_slot.is_settled()
            || !self.mode_tab.is_settled()
            || !self.dlss5_subtab.is_settled()
            || !self.inspector_fade.is_settled()
    }

    /// True if the menu should still be drawn on screen (open or mid fade-out).
    #[inline]
    pub fn is_visible(&self, menu_open: bool) -> bool {
        menu_open || self.open_t.cur > 0.015
    }

    /// Smooth pulsing intensity `[0.55 .. 1.0]` for the green `LIVE` indicator dot.
    #[inline]
    pub fn live_pulse(&self) -> f32 {
        0.775 + 0.225 * (self.pulse_secs * 3.2).sin()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exponential_damping_is_framerate_independent_60_144_300hz() {
        let simulate = |hz: usize| -> f32 {
            let mut v = 0.0f32;
            let dt = 1.0 / hz as f32;
            // Simulate exactly 0.14 seconds (140ms) at the given refresh rate.
            let steps = (0.14 * hz as f32).round() as usize;
            for _ in 0..steps {
                v = damp(v, 1.0, 18.0, dt);
            }
            v
        };
        let v60 = simulate(60);
        let v144 = simulate(144);
        let v300 = simulate(300);
        assert!(
            (v60 - v144).abs() < 0.025 && (v144 - v300).abs() < 0.015,
            "60Hz={v60}, 144Hz={v144}, 300Hz={v300}"
        );
        assert!(v300 > 0.90 && v300 <= 1.0);
    }

    #[test]
    fn closing_fade_snaps_settled_at_visibility_cutoff_so_animating_never_sticks() {
        let hw = crate::config::HardwareProfile::default();
        let mut cfg = crate::config::BoostConfig::for_hardware(&hw);
        cfg.hud_enabled = false;
        cfg.auto_open_banner_toast = false;
        let mut menu = BoostMenuState::new(cfg, hw);
        let mut anim = OverlayAnimator::new();

        menu.toggle_open();
        anim.snap_to(&menu);
        assert!(anim.is_visible(menu.open));
        assert!(!anim.is_animating());

        menu.toggle_open();
        // Advance 16ms steps until `open_t` crosses 0.015 (~140-250ms); animator must settle cleanly.
        for _ in 0..30 {
            let _ = anim.step(&menu, 0.016);
        }
        assert!(!anim.is_visible(menu.open));
        assert!(!anim.is_animating());
        assert_eq!(anim.open_t.cur, 0.0);
    }
}
