// SPDX-License-Identifier: GPL-3.0-or-later

//! # qutix-fx
//!
//! Efectos en vivo para instrumentos: cadenas de efectos por entrada, hosting
//! de plugins LV2 y efectos propios en Rust. Funciona suelto (modo pedalera) o
//! insertado en una pista del Studio.
//!
//! **Estado:** esqueleto. Se implementa en la fase 0. Por ahora contiene
//! [`Gain`], el efecto más simple posible, que sirve como ejemplo de cómo se
//! implementa el contrato [`Module`].

use qutix_core::{AudioConfig, Module, ModuleInfo, ParamAddress, ParamSpec, ProcessContext};

/// Descripción del módulo de efectos.
pub const INFO: ModuleInfo = ModuleInfo {
    id: "fx",
    name: "FX en vivo",
    description: "Cadenas de efectos en tiempo real para instrumentos",
};

/// Ganancia: multiplica la señal por un valor en decibeles.
///
/// Expone un único parámetro, `fx/<instancia>/gain/db`.
pub struct Gain {
    address: ParamAddress,
    gain_db: f32,
    gain_linear: f32,
}

impl Gain {
    /// Rango de ganancia en dB.
    pub const RANGE_DB: (f32, f32) = (-60.0, 12.0);

    /// Crea una ganancia para la instancia indicada, por ejemplo `guitarra`.
    ///
    /// Falla si el nombre de la instancia no es válido como segmento de
    /// dirección.
    pub fn new(instance: &str) -> Result<Self, qutix_core::AddressError> {
        let address = ParamAddress::parse(&format!("fx/{instance}/gain/db"))?;
        Ok(Self {
            address,
            gain_db: 0.0,
            gain_linear: 1.0,
        })
    }

    /// Ganancia actual en dB.
    pub fn gain_db(&self) -> f32 {
        self.gain_db
    }
}

fn db_to_linear(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

impl Module for Gain {
    fn info(&self) -> ModuleInfo {
        INFO
    }

    fn params(&self) -> Vec<ParamSpec> {
        vec![ParamSpec {
            address: self.address.clone(),
            name: "Ganancia".to_owned(),
            min: Self::RANGE_DB.0,
            max: Self::RANGE_DB.1,
            default: 0.0,
            unit: Some("dB".to_owned()),
        }]
    }

    fn prepare(&mut self, _config: &AudioConfig) {}

    fn set_param(&mut self, address: &ParamAddress, value: f32) -> bool {
        if *address != self.address {
            return false;
        }
        self.gain_db = value.clamp(Self::RANGE_DB.0, Self::RANGE_DB.1);
        self.gain_linear = db_to_linear(self.gain_db);
        true
    }

    fn process(&mut self, ctx: &mut ProcessContext<'_, '_>) {
        for (output, input) in ctx.outputs.iter_mut().zip(ctx.inputs.iter()) {
            for (out, &sample) in output.iter_mut().zip(input.iter()).take(ctx.frames) {
                *out = sample * self.gain_linear;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(gain: &mut Gain, input: &[f32]) -> Vec<f32> {
        let mut output = vec![0.0; input.len()];
        let inputs = [input];
        let mut outputs = [output.as_mut_slice()];
        let mut ctx = ProcessContext {
            inputs: &inputs,
            outputs: &mut outputs,
            frames: input.len(),
        };
        gain.process(&mut ctx);
        output
    }

    #[test]
    fn unity_gain_passes_audio_through() {
        let mut gain = Gain::new("guitarra").unwrap();
        assert_eq!(run(&mut gain, &[0.5, -0.25]), vec![0.5, -0.25]);
    }

    #[test]
    fn minus_six_db_roughly_halves_the_signal() {
        let mut gain = Gain::new("guitarra").unwrap();
        let address = ParamAddress::parse("fx/guitarra/gain/db").unwrap();
        assert!(gain.set_param(&address, -6.0));
        let out = run(&mut gain, &[1.0]);
        assert!((out[0] - 0.501).abs() < 0.001);
    }

    #[test]
    fn ignores_other_addresses_and_clamps_values() {
        let mut gain = Gain::new("guitarra").unwrap();
        let other = ParamAddress::parse("fx/bajo/gain/db").unwrap();
        assert!(!gain.set_param(&other, -6.0));

        let own = gain.params()[0].address.clone();
        gain.set_param(&own, 100.0);
        assert_eq!(gain.gain_db(), Gain::RANGE_DB.1);
    }

    #[test]
    fn rejects_invalid_instance_names() {
        assert!(Gain::new("Guitarra Eléctrica").is_err());
    }
}
