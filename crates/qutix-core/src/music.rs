// SPDX-License-Identifier: GPL-3.0-or-later

//! Conceptos musicales básicos compartidos por todos los módulos.

use std::fmt;

/// Tempo en pulsos por minuto (BPM): la velocidad de un tema.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct Tempo(f64);

impl Tempo {
    /// Tempo mínimo aceptado.
    pub const MIN_BPM: f64 = 20.0;
    /// Tempo máximo aceptado.
    pub const MAX_BPM: f64 = 999.0;

    /// Crea un tempo si está dentro del rango aceptado.
    pub fn from_bpm(bpm: f64) -> Option<Self> {
        (Self::MIN_BPM..=Self::MAX_BPM)
            .contains(&bpm)
            .then_some(Self(bpm))
    }

    /// Pulsos por minuto.
    pub fn bpm(self) -> f64 {
        self.0
    }

    /// Duración de un pulso en segundos.
    pub fn beat_seconds(self) -> f64 {
        60.0 / self.0
    }

    /// Duración de un pulso en muestras, para una frecuencia de muestreo dada.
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

/// Compás: cuántos pulsos tiene cada grupo y qué figura vale un pulso.
///
/// En 4/4 hay 4 pulsos por compás y cada pulso es una negra.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TimeSignature {
    beats: u8,
    unit: u8,
}

impl TimeSignature {
    /// Crea un compás. La figura (`unit`) tiene que ser 1, 2, 4, 8, 16 o 32.
    pub fn new(beats: u8, unit: u8) -> Option<Self> {
        let valid_unit = unit.is_power_of_two() && unit <= 32;
        (beats > 0 && valid_unit).then_some(Self { beats, unit })
    }

    /// Pulsos por compás (el número de arriba).
    pub fn beats(self) -> u8 {
        self.beats
    }

    /// Figura que vale un pulso (el número de abajo).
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
    fn time_signature_validation() {
        assert_eq!(TimeSignature::default().to_string(), "4/4");
        assert!(TimeSignature::new(6, 8).is_some());
        assert!(TimeSignature::new(3, 5).is_none());
        assert!(TimeSignature::new(0, 4).is_none());
    }
}
