// SPDX-License-Identifier: GPL-3.0-or-later

//! Basic musical concepts shared by every module.

use std::fmt;

/// Tempo in beats per minute (BPM): the speed of a piece.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct Tempo(f64);

impl Tempo {
    /// Lowest accepted tempo.
    pub const MIN_BPM: f64 = 20.0;
    /// Highest accepted tempo.
    pub const MAX_BPM: f64 = 999.0;

    /// Creates a tempo if it is within the accepted range.
    pub fn from_bpm(bpm: f64) -> Option<Self> {
        (Self::MIN_BPM..=Self::MAX_BPM)
            .contains(&bpm)
            .then_some(Self(bpm))
    }

    /// Beats per minute.
    pub fn bpm(self) -> f64 {
        self.0
    }

    /// Length of one beat in seconds.
    pub fn beat_seconds(self) -> f64 {
        60.0 / self.0
    }

    /// Length of one beat in samples, for a given sample rate.
    pub fn beat_samples(self, sample_rate: u32) -> f64 {
        self.beat_seconds() * f64::from(sample_rate)
    }
}

impl Default for Tempo {
    fn default() -> Self {
        Self(120.0)
    }
}

impl fmt::Display for Tempo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:.1} BPM", self.0)
    }
}

/// Time signature: how many beats each bar has and which note value is one beat.
///
/// In 4/4 there are 4 beats per bar and each beat is a quarter note.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TimeSignature {
    beats: u8,
    unit: u8,
}

impl TimeSignature {
    /// Creates a time signature. The note value (`unit`) must be 1, 2, 4, 8, 16 or 32.
    pub fn new(beats: u8, unit: u8) -> Option<Self> {
        let valid_unit = unit.is_power_of_two() && unit <= 32;
        (beats > 0 && valid_unit).then_some(Self { beats, unit })
    }

    /// Beats per bar (the top number).
    pub fn beats(self) -> u8 {
        self.beats
    }

    /// Note value of one beat (the bottom number).
    pub fn unit(self) -> u8 {
        self.unit
    }
}

impl Default for TimeSignature {
    fn default() -> Self {
        Self { beats: 4, unit: 4 }
    }
}

impl fmt::Display for TimeSignature {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.beats, self.unit)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tempo_range_is_enforced() {
        assert!(Tempo::from_bpm(120.0).is_some());
        assert!(Tempo::from_bpm(10.0).is_none());
        assert!(Tempo::from_bpm(f64::NAN).is_none());
    }

    #[test]
    fn beat_length_at_120_bpm() {
        let tempo = Tempo::from_bpm(120.0).unwrap();
        assert_eq!(tempo.beat_seconds(), 0.5);
        assert_eq!(tempo.beat_samples(48_000), 24_000.0);
    }

    #[test]
    fn values_are_shown_the_usual_way() {
        assert_eq!(Tempo::default().to_string(), "120.0 BPM");
        assert_eq!(Tempo::from_bpm(97.5).unwrap().bpm(), 97.5);
        let waltz = TimeSignature::new(3, 4).unwrap();
        assert_eq!((waltz.beats(), waltz.unit()), (3, 4));
        assert_eq!(waltz.to_string(), "3/4");
    }

    #[test]
    fn time_signature_validation() {
        assert_eq!(TimeSignature::default().to_string(), "4/4");
        assert!(TimeSignature::new(6, 8).is_some());
        assert!(TimeSignature::new(3, 5).is_none());
        assert!(TimeSignature::new(0, 4).is_none());
    }
}
