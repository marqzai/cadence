//! Spring-physics motion engine (semi-implicit Euler with fixed sub-stepping).
//! Preserves position and velocity on mid-flight target changes (interruptible),
//! clamps frame delta spikes, and respects `reduce_motion` accessibility preferences.

use eframe::egui;
use std::collections::HashMap;

/// Calibrated spring presets matching `behavior-tokens.experimental.json`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpringPreset {
    /// Critically damped (m=1, k=500, c=44.7) — toggles, focus, press scale.
    Precise,
    /// Snappy & responsive (m=1, k=400, c=34.0) — segmented pills, hover lifts.
    Responsive,
    /// Smooth spatial glide (m=1, k=240, c=28.0) — panels, drawers, toasts.
    Smooth,
    /// Subtle expressive bounce (m=1, k=210, c=15.0) — favorite star, confirmation pulse.
    Expressive,
}

impl SpringPreset {
    pub fn params(self) -> (f32, f32, f32) {
        match self {
            Self::Precise => (1.0, 500.0, 44.7),
            Self::Responsive => (1.0, 400.0, 34.0),
            Self::Smooth => (1.0, 240.0, 28.0),
            Self::Expressive => (1.0, 210.0, 15.0),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct SpringValue {
    pub position: f32,
    pub velocity: f32,
    pub target: f32,
    pub preset: SpringPreset,
}

impl SpringValue {
    pub fn new(initial: f32, preset: SpringPreset) -> Self {
        Self {
            position: initial,
            velocity: 0.0,
            target: initial,
            preset,
        }
    }

    pub fn set_target(&mut self, target: f32) {
        self.target = target;
    }

    pub fn is_settled(&self) -> bool {
        (self.position - self.target).abs() < 0.001 && self.velocity.abs() < 0.005
    }

    /// Advance the spring by `dt` seconds. Returns `true` if still in motion.
    pub fn step(&mut self, dt: f32, reduce_motion: bool) -> bool {
        if self.is_settled() {
            self.position = self.target;
            self.velocity = 0.0;
            return false;
        }
        if reduce_motion {
            // Crisp 150ms non-overshooting linear convergence.
            let step = (dt.clamp(0.0, 0.05) / 0.15).clamp(0.0, 1.0);
            let diff = self.target - self.position;
            if diff.abs() <= 0.002 || step >= 1.0 {
                self.position = self.target;
                self.velocity = 0.0;
                return false;
            }
            self.position += diff * (step * 2.5).min(1.0);
            self.velocity = 0.0;
            return !self.is_settled();
        }

        let (mass, stiffness, damping) = self.preset.params();
        let mut remaining = dt.clamp(0.0, 0.05);
        const SUBSTEP: f32 = 1.0 / 240.0;
        while remaining > 0.0 {
            let h = remaining.min(SUBSTEP);
            let force = -stiffness * (self.position - self.target) - damping * self.velocity;
            let accel = force / mass;
            self.velocity += accel * h;
            self.position += self.velocity * h;
            remaining -= h;
        }

        if self.is_settled() {
            self.position = self.target;
            self.velocity = 0.0;
            false
        } else {
            true
        }
    }
}

/// Keyed spring store owned by the application to drive fluid, interruptible UI animations.
#[derive(Default)]
pub struct MotionStore {
    springs: HashMap<egui::Id, SpringValue>,
    any_active: bool,
    dt: f32,
    reduce_motion: bool,
}

impl MotionStore {
    pub fn begin_frame(&mut self, dt: f32, reduce_motion: bool) {
        self.dt = dt.clamp(0.0001, 0.05);
        self.reduce_motion = reduce_motion;
        self.any_active = false;
    }

    /// Animate a named scalar toward `target` using the given spring preset.
    /// On first sight, initializes directly at `target` (no spurious entrance jump).
    pub fn animate(&mut self, id: egui::Id, target: f32, preset: SpringPreset) -> f32 {
        let entry = self.springs.entry(id).or_insert_with(|| SpringValue::new(target, preset));
        entry.preset = preset;
        entry.set_target(target);
        if entry.step(self.dt, self.reduce_motion) {
            self.any_active = true;
        }
        entry.position
    }

    /// Trigger a velocity impulse (e.g., favorite star bounce) on an existing or new spring.
    pub fn impulse(&mut self, id: egui::Id, rest: f32, velocity: f32, preset: SpringPreset) {
        if self.reduce_motion {
            return;
        }
        let entry = self.springs.entry(id).or_insert_with(|| SpringValue::new(rest, preset));
        entry.preset = preset;
        entry.target = rest;
        entry.velocity += velocity;
        self.any_active = true;
    }

    pub fn any_active(&self) -> bool {
        self.any_active
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_presets_converge_deterministically() {
        for preset in [SpringPreset::Precise, SpringPreset::Responsive, SpringPreset::Smooth, SpringPreset::Expressive] {
            let mut s = SpringValue::new(0.0, preset);
            s.set_target(1.0);
            let mut active = true;
            for _ in 0..300 {
                active = s.step(1.0 / 60.0, false);
                if !active {
                    break;
                }
            }
            assert!(!active, "{preset:?} did not settle within 5s");
            assert!((s.position - 1.0).abs() < 0.001);
            assert_eq!(s.velocity, 0.0);
        }
    }

    #[test]
    fn interruption_preserves_position_and_velocity() {
        let mut s = SpringValue::new(0.0, SpringPreset::Responsive);
        s.set_target(100.0);
        for _ in 0..5 {
            s.step(1.0 / 60.0, false);
        }
        let pos_before = s.position;
        let vel_before = s.velocity;
        assert!(pos_before > 0.0 && vel_before > 0.0);
        // Reverse target mid-flight
        s.set_target(0.0);
        assert_eq!(s.position, pos_before);
        assert_eq!(s.velocity, vel_before);
        // Should smoothly decelerate and return to 0 without NaN or discontinuity
        for _ in 0..240 {
            s.step(1.0 / 60.0, false);
        }
        assert!(s.position.is_finite());
        assert!(s.position.abs() < 0.01);
    }

    #[test]
    fn large_dt_spike_stays_stable() {
        let mut s = SpringValue::new(0.0, SpringPreset::Precise);
        s.set_target(1.0);
        s.step(5.0, false); // huge frame hitch
        assert!(s.position.is_finite());
        assert!(s.position >= 0.0 && s.position <= 1.5);
    }

    #[test]
    fn reduce_motion_never_overshoots() {
        let mut s = SpringValue::new(0.0, SpringPreset::Expressive);
        s.set_target(1.0);
        for _ in 0..60 {
            s.step(1.0 / 60.0, true);
            assert!(s.position >= 0.0 && s.position <= 1.0);
        }
        assert_eq!(s.position, 1.0);
    }
}
