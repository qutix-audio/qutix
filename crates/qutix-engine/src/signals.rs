// SPDX-License-Identifier: GPL-3.0-or-later

//! Deterministic test signals. They are generated in code, so tests need no
//! input files and always start from the same audio.

use std::f64::consts::TAU;

fn frames(seconds: f64, sample_rate: u32) -> usize {
    (seconds * f64::from(sample_rate)).round() as usize
}

/// A sine wave.
pub fn sine(frequency: f64, amplitude: f64, seconds: f64, sample_rate: u32) -> Vec<f32> {
    let sr = f64::from(sample_rate);
    (0..frames(seconds, sample_rate))
        .map(|i| (amplitude * (TAU * frequency * i as f64 / sr).sin()) as f32)
        .collect()
}

/// A plucked-string-like note: the first harmonics of `frequency`, each fading
/// faster than the one below, with peaks below 0.8.
pub fn pluck(frequency: f64, seconds: f64, sample_rate: u32) -> Vec<f32> {
    let sr = f64::from(sample_rate);
    let harmonics = [
        (1.0, 0.5, 2.0),
        (2.0, 0.25, 3.0),
        (3.0, 0.12, 4.5),
        (4.0, 0.06, 6.0),
    ];
    (0..frames(seconds, sample_rate))
        .map(|i| {
            let t = i as f64 / sr;
            let sample: f64 = harmonics
                .iter()
                .map(|&(n, amp, decay)| amp * (-decay * t).exp() * (TAU * n * frequency * t).sin())
                .sum();
            sample as f32
        })
        .collect()
}

/// White noise from a fixed seed, between `-amplitude` and `amplitude`.
pub fn noise(amplitude: f32, seconds: f64, sample_rate: u32, seed: u64) -> Vec<f32> {
    let mut state = seed.max(1);
    (0..frames(seconds, sample_rate))
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            let unit = (state >> 40) as f32 / (1_u64 << 24) as f32;
            (unit * 2.0 - 1.0) * amplitude
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signals_have_the_requested_length() {
        assert_eq!(sine(440.0, 1.0, 0.5, 48_000).len(), 24_000);
        assert_eq!(pluck(110.0, 1.0, 44_100).len(), 44_100);
        assert_eq!(noise(1.0, 0.25, 48_000, 7).len(), 12_000);
    }

    #[test]
    fn signals_stay_in_range_and_are_deterministic() {
        let a = pluck(110.0, 1.0, 48_000);
        assert!(a.iter().all(|s| s.abs() < 0.8));
        assert_eq!(a, pluck(110.0, 1.0, 48_000));

        let n = noise(0.5, 0.1, 48_000, 42);
        assert!(n.iter().all(|s| s.abs() <= 0.5));
        assert_eq!(n, noise(0.5, 0.1, 48_000, 42));
        assert_ne!(n, noise(0.5, 0.1, 48_000, 43));
    }
}
