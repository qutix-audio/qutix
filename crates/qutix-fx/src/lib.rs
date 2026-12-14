// SPDX-License-Identifier: GPL-3.0-or-later

//! # qutix-fx
//!
//! Live effects for instruments: effect chains per input, LV2 plugin hosting
//! and our own effects in Rust. Works standalone (pedalboard mode) or inserted
//! on a Studio track.
//!
//! **Status:** phase 0 in progress. For now it contains [`Gain`], the simplest
//! possible effect, which shows how the [`Module`] / [`Processor`] contract is
//! implemented.

use qutix_core::{
    AddressError, AudioConfig, Curve, Module, ModuleInfo, ParamAddress, ParamId, ParamKind,
    ParamSpec, ProcessContext, Processor, SmoothedParam,
};

/// Description of the effects module.
pub const INFO: ModuleInfo = ModuleInfo {
    id: "fx",
    name: "Live FX",
    description: "Real-time effect chains for instruments",
};

/// Gain: multiplies the signal by a value in decibels.
///
/// Exposes a single parameter, `fx/<instance>/gain/db`.
pub struct Gain {
    params: [ParamSpec; 1],
}

impl Gain {
    /// Identifier of the gain parameter, in dB.
    pub const DB: ParamId = ParamId(0);

    /// Lowest gain in dB.
    pub const MIN_DB: f32 = -60.0;

    /// Highest gain in dB.
    pub const MAX_DB: f32 = 12.0;

    /// Creates a gain for the given instance, for example `guitar`.
    ///
    /// Fails if the instance name is not a valid address segment.
    pub fn new(instance: &str) -> Result<Self, AddressError> {
        let address = ParamAddress::parse(&format!("fx/{instance}/gain/db"))?;
        Ok(Self {
            params: [ParamSpec {
                address,
                name: "Gain".to_owned(),
                kind: ParamKind::Continuous {
                    min: Self::MIN_DB,
                    max: Self::MAX_DB,
                    default: 0.0,
                    curve: Curve::Linear,
                },
                unit: Some("dB".to_owned()),
            }],
        })
    }
}

impl Module for Gain {
    fn info(&self) -> ModuleInfo {
        INFO
    }

    fn params(&self) -> &[ParamSpec] {
        &self.params
    }

    fn create_processor(&self, config: &AudioConfig) -> Box<dyn Processor> {
        let default_db = self.params[0].default_value();
        Box::new(GainProcessor {
            gain: SmoothedParam::new(db_to_linear(default_db), config.sample_rate),
            default_db,
        })
    }
}

/// Converts decibels to a linear factor.
pub fn db_to_linear(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

/// Audio side of [`Gain`].
pub struct GainProcessor {
    gain: SmoothedParam,
    default_db: f32,
}

impl Processor for GainProcessor {
    fn process(&mut self, ctx: &mut ProcessContext<'_, '_>) {
        let mut next = 0;
        for i in 0..ctx.frames {
            while let Some(change) = ctx.param_changes.get(next) {
                if change.offset as usize > i {
                    break;
                }
                if change.id == Gain::DB {
                    let db = change.value.clamp(Gain::MIN_DB, Gain::MAX_DB);
                    self.gain.set_target(db_to_linear(db));
                }
                next += 1;
            }
            let factor = self.gain.next_value();
            for (out, inp) in ctx.outputs.iter_mut().zip(ctx.inputs.iter()) {
                out[i] = inp[i] * factor;
            }
        }
    }

    fn reset(&mut self) {
        self.gain.set_immediate(db_to_linear(self.default_db));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use qutix_core::ParamChange;

    fn processor() -> Box<dyn Processor> {
        Gain::new("guitar")
            .unwrap()
            .create_processor(&AudioConfig::default())
    }

    fn run(p: &mut dyn Processor, input: &[f32], changes: &[ParamChange]) -> Vec<f32> {
        let mut output = vec![0.0; input.len()];
        let inputs = [input];
        let mut outputs = [output.as_mut_slice()];
        let mut ctx = ProcessContext {
            inputs: &inputs,
            outputs: &mut outputs,
            frames: input.len(),
            param_changes: changes,
        };
        p.process(&mut ctx);
        output
    }

    fn set_db(db: f32) -> ParamChange {
        ParamChange {
            id: Gain::DB,
            offset: 0,
            value: db,
        }
    }

    #[test]
    fn exposes_one_parameter_with_its_address() {
        let gain = Gain::new("guitar").unwrap();
        assert_eq!(gain.params().len(), 1);
        assert_eq!(gain.params()[0].address.as_str(), "fx/guitar/gain/db");
    }

    #[test]
    fn rejects_invalid_instance_names() {
        assert!(Gain::new("Electric Guitar").is_err());
    }

    #[test]
    fn minus_six_db_roughly_halves_the_signal_after_the_ramp() {
        let mut p = processor();
        let out = run(p.as_mut(), &[1.0; 2_000], &[set_db(-6.0)]);
        assert!((out[1_999] - 0.501).abs() < 0.001);
        assert!(
            out[0] > out[500] && out[500] > out[1_999],
            "the change is a ramp"
        );
    }

    #[test]
    fn reset_returns_to_unity_gain() {
        let mut p = processor();
        run(p.as_mut(), &[1.0; 2_000], &[set_db(-20.0)]);
        p.reset();
        assert_eq!(run(p.as_mut(), &[0.5], &[]), vec![0.5]);
    }

    proptest! {
        #[test]
        fn zero_db_leaves_the_signal_unchanged(input in prop::collection::vec(-1.0f32..1.0, 1..256)) {
            let mut p = processor();
            prop_assert_eq!(run(p.as_mut(), &input, &[]), input);
        }

        #[test]
        fn output_is_always_finite_and_bounded(
            input in prop::collection::vec(-1.0f32..1.0, 1..512),
            db in -1_000.0f32..1_000.0,
        ) {
            let mut p = processor();
            let out = run(p.as_mut(), &input, &[set_db(db)]);
            let max_gain = db_to_linear(Gain::MAX_DB);
            for (o, i) in out.iter().zip(&input) {
                prop_assert!(o.is_finite());
                prop_assert!(o.abs() <= i.abs() * max_gain + 1e-6);
            }
        }
    }
}
