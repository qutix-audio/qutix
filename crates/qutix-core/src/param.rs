// SPDX-License-Identifier: GPL-3.0-or-later

//! Parameters: how a module describes what can be controlled, and how changes
//! reach the audio thread.
//!
//! Outside the audio thread a parameter is known by its [`ParamAddress`].
//! Inside it, only by its [`ParamId`]: the parameter's index in
//! [`Module::params`](crate::Module::params). The engine routes each change to
//! the right processor, so a processor only ever sees its own identifiers.

use crate::address::ParamAddress;

/// Identifier of a parameter inside its module: its index in
/// [`Module::params`](crate::Module::params).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ParamId(pub u32);

/// How a normalized value (0 to 1) maps to a continuous parameter's range.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Curve {
    /// Evenly spread: the middle of the travel is the middle of the range.
    Linear,
    /// Evenly spread in ratios, for frequencies and times: the middle of the
    /// travel is the geometric mean of the range. Requires `min > 0`.
    Logarithmic,
}

/// What kind of value a parameter holds.
#[derive(Debug, Clone, PartialEq)]
pub enum ParamKind {
    /// A continuous value within a range.
    Continuous {
        /// Lowest value.
        min: f32,
        /// Highest value.
        max: f32,
        /// Initial value.
        default: f32,
        /// Mapping from normalized values.
        curve: Curve,
    },
    /// On or off.
    Toggle {
        /// Initial state.
        default: bool,
    },
    /// One option from a list, such as a distortion type.
    Choice {
        /// Option names, in order.
        options: Vec<String>,
        /// Index of the initial option.
        default: usize,
    },
    /// An action without a value, such as "tap tempo".
    Trigger,
}

/// A parameter a module exposes to the rest of Qutix.
#[derive(Debug, Clone, PartialEq)]
pub struct ParamSpec {
    /// Public address of the parameter.
    pub address: ParamAddress,
    /// Name shown in the interface.
    pub name: String,
    /// What kind of value it holds.
    pub kind: ParamKind,
    /// Unit to display, such as `dB` or `ms`.
    pub unit: Option<String>,
}

impl ParamSpec {
    /// The initial value as the `f32` that travels in a [`ParamChange`].
    ///
    /// Toggles are `0.0` or `1.0`, choices are the option index and triggers
    /// are `0.0`.
    pub fn default_value(&self) -> f32 {
        match &self.kind {
            ParamKind::Continuous { default, .. } => *default,
            ParamKind::Toggle { default } => f32::from(u8::from(*default)),
            ParamKind::Choice { default, .. } => *default as f32,
            ParamKind::Trigger => 0.0,
        }
    }

    /// Clamps a real value to what the parameter accepts.
    pub fn clamp(&self, value: f32) -> f32 {
        match &self.kind {
            ParamKind::Continuous { min, max, .. } => value.clamp(*min, *max),
            ParamKind::Toggle { .. } => f32::from(u8::from(value >= 0.5)),
            ParamKind::Choice { options, .. } => {
                let last = options.len().saturating_sub(1) as f32;
                value.round().clamp(0.0, last)
            }
            ParamKind::Trigger => 0.0,
        }
    }

    /// Converts a normalized value (0 to 1, as sent by knobs and mappings)
    /// into the parameter's real value.
    pub fn from_normalized(&self, normalized: f32) -> f32 {
        let n = normalized.clamp(0.0, 1.0);
        match &self.kind {
            ParamKind::Continuous {
                min, max, curve, ..
            } => match curve {
                Curve::Linear => min + (max - min) * n,
                Curve::Logarithmic => min * (max / min).powf(n),
            },
            ParamKind::Toggle { .. } => f32::from(u8::from(n >= 0.5)),
            ParamKind::Choice { options, .. } => {
                let last = options.len().saturating_sub(1) as f32;
                (n * last).round()
            }
            ParamKind::Trigger => 0.0,
        }
    }

    /// Converts a real value into a normalized one (0 to 1).
    pub fn to_normalized(&self, value: f32) -> f32 {
        let value = self.clamp(value);
        match &self.kind {
            ParamKind::Continuous {
                min, max, curve, ..
            } => match curve {
                Curve::Linear => (value - min) / (max - min),
                Curve::Logarithmic => (value / min).ln() / (max / min).ln(),
            },
            ParamKind::Toggle { .. } => value,
            ParamKind::Choice { options, .. } => {
                let last = options.len().saturating_sub(1) as f32;
                if last == 0.0 { 0.0 } else { value / last }
            }
            ParamKind::Trigger => 0.0,
        }
    }
}

/// A parameter change for one block, as it reaches a processor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParamChange {
    /// Which parameter changes.
    pub id: ParamId,
    /// Sample within the block where the change applies.
    pub offset: u32,
    /// New real value, already clamped.
    pub value: f32,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(kind: ParamKind) -> ParamSpec {
        ParamSpec {
            address: ParamAddress::parse("fx/test/param").unwrap(),
            name: "Test".to_owned(),
            kind,
            unit: None,
        }
    }

    #[test]
    fn linear_mapping_round_trips() {
        let p = spec(ParamKind::Continuous {
            min: -60.0,
            max: 12.0,
            default: 0.0,
            curve: Curve::Linear,
        });
        assert_eq!(p.from_normalized(0.0), -60.0);
        assert_eq!(p.from_normalized(1.0), 12.0);
        assert!((p.to_normalized(p.from_normalized(0.3)) - 0.3).abs() < 1e-6);
    }

    #[test]
    fn logarithmic_midpoint_is_the_geometric_mean() {
        let p = spec(ParamKind::Continuous {
            min: 20.0,
            max: 20_000.0,
            default: 1_000.0,
            curve: Curve::Logarithmic,
        });
        let middle = p.from_normalized(0.5);
        assert!((middle - 632.46).abs() < 0.1, "{middle}");
        assert!((p.to_normalized(middle) - 0.5).abs() < 1e-5);
    }

    #[test]
    fn toggles_and_choices_snap_to_valid_values() {
        let toggle = spec(ParamKind::Toggle { default: true });
        assert_eq!(toggle.default_value(), 1.0);
        assert_eq!(toggle.from_normalized(0.7), 1.0);
        assert_eq!(toggle.clamp(0.2), 0.0);

        let choice = spec(ParamKind::Choice {
            options: vec!["a".into(), "b".into(), "c".into()],
            default: 1,
        });
        assert_eq!(choice.from_normalized(1.0), 2.0);
        assert_eq!(choice.clamp(7.0), 2.0);
        assert_eq!(choice.to_normalized(1.0), 0.5);
    }

    #[test]
    fn out_of_range_values_are_clamped() {
        let p = spec(ParamKind::Continuous {
            min: 0.0,
            max: 1.0,
            default: 0.5,
            curve: Curve::Linear,
        });
        assert_eq!(p.clamp(3.0), 1.0);
        assert_eq!(p.from_normalized(-2.0), 0.0);
    }
}
