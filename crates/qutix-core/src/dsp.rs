// SPDX-License-Identifier: GPL-3.0-or-later

//! Small real-time helpers for processors. Nothing here allocates after
//! construction.

/// Default smoothing time for continuous parameters, in milliseconds.
pub const DEFAULT_SMOOTHING_MS: f32 = 20.0;

/// A parameter value that moves towards its target in a linear ramp, so that
/// changes do not produce audible clicks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SmoothedParam {
    current: f32,
    target: f32,
    step: f32,
    remaining: u32,
    ramp_samples: u32,
}

impl SmoothedParam {
    /// Creates a value already settled at `initial`, with the default ramp
    /// length for the given sample rate.
    pub fn new(initial: f32, sample_rate: u32) -> Self {
        let mut param = Self {
            current: initial,
            target: initial,
            step: 0.0,
            remaining: 0,
            ramp_samples: 0,
        };
        param.set_ramp_ms(DEFAULT_SMOOTHING_MS, sample_rate);
        param
    }

    /// Changes the ramp length. A length of zero makes changes immediate.
    pub fn set_ramp_ms(&mut self, ms: f32, sample_rate: u32) {
        let samples = (ms.max(0.0) / 1000.0 * sample_rate as f32).round();
        self.ramp_samples = samples as u32;
    }

    /// Number of samples a full ramp takes.
    pub fn ramp_samples(&self) -> u32 {
        self.ramp_samples
    }

    /// Starts a ramp from the current value towards `target`.
    pub fn set_target(&mut self, target: f32) {
        self.target = target;
        if self.ramp_samples == 0 {
            self.current = target;
            self.remaining = 0;
            self.step = 0.0;
        } else {
            self.remaining = self.ramp_samples;
            self.step = (target - self.current) / self.ramp_samples as f32;
        }
    }

    /// Jumps to `value` without a ramp, for example after a reset.
    pub fn set_immediate(&mut self, value: f32) {
        self.current = value;
        self.target = value;
        self.remaining = 0;
        self.step = 0.0;
    }

    /// Advances one sample and returns the value for it.
    #[inline]
    pub fn next_value(&mut self) -> f32 {
        if self.remaining > 0 {
            self.remaining -= 1;
            // Computed from the target instead of accumulated, so rounding
            // errors do not build up over long ramps.
            self.current = self.target - self.step * self.remaining as f32;
        }
        self.current
    }

    /// Current value, without advancing.
    pub fn current(&self) -> f32 {
        self.current
    }

    /// Value the ramp is heading to.
    pub fn target(&self) -> f32 {
        self.target
    }

    /// Whether a ramp is in progress.
    pub fn is_smoothing(&self) -> bool {
        self.remaining > 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn ramp_takes_the_configured_time() {
        let mut p = SmoothedParam::new(0.0, 48_000);
        assert_eq!(p.ramp_samples(), 960);
        p.set_target(1.0);
        for _ in 0..959 {
            p.next_value();
        }
        assert!(p.is_smoothing());
        assert_eq!(p.next_value(), 1.0);
        assert!(!p.is_smoothing());
    }

    #[test]
    fn zero_length_ramp_is_immediate() {
        let mut p = SmoothedParam::new(0.0, 48_000);
        p.set_ramp_ms(0.0, 48_000);
        p.set_target(0.8);
        assert_eq!(p.next_value(), 0.8);
    }

    proptest! {
        #[test]
        fn never_jumps_more_than_one_step(
            start in -100.0f32..100.0,
            targets in prop::collection::vec(-100.0f32..100.0, 1..6),
            ms in 1.0f32..50.0,
        ) {
            let sr = 48_000;
            let mut p = SmoothedParam::new(start, sr);
            p.set_ramp_ms(ms, sr);
            let mut previous = p.current();
            for target in targets {
                p.set_target(target);
                let max_step = (target - p.current()).abs() / p.ramp_samples() as f32;
                for _ in 0..p.ramp_samples() {
                    let value = p.next_value();
                    prop_assert!(value.is_finite());
                    prop_assert!((value - previous).abs() <= max_step * 1.001 + 1e-4);
                    previous = value;
                }
                prop_assert_eq!(p.current(), target);
            }
        }
    }
}
