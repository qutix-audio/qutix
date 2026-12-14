// SPDX-License-Identifier: GPL-3.0-or-later

//! Contrato de módulo.
//!
//! **Borrador.** Este contrato se define en detalle en el documento de diseño
//! de la fase 0 (`docs/`). Lo que está acá alcanza para compilar el esqueleto y
//! probar la idea, y va a cambiar.
//!
//! # Reglas del hilo de audio
//!
//! [`Module::process`] y [`Module::set_param`] corren en el hilo de audio de
//! tiempo real. Ahí no se puede:
//!
//! - reservar ni liberar memoria (nada de `Vec::push`, `Box::new`, `String`);
//! - tomar locks ni esperar a otro hilo;
//! - leer o escribir disco, red o consola.
//!
//! Todo eso va en [`Module::prepare`] o en otros hilos.

use crate::address::ParamAddress;

/// Descripción fija de un módulo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModuleInfo {
    /// Identificador corto; es el primer segmento de sus direcciones.
    pub id: &'static str,
    /// Nombre visible en la interfaz.
    pub name: &'static str,
    /// Descripción de una línea.
    pub description: &'static str,
}

/// Configuración de audio con la que el núcleo prepara a los módulos.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioConfig {
    /// Frecuencia de muestreo en Hz, por ejemplo 48000.
    pub sample_rate: u32,
    /// Máximo de muestras por bloque que puede llegar a [`Module::process`].
    pub max_block_size: usize,
}

/// Un parámetro que el módulo expone al resto de Qutix.
#[derive(Debug, Clone, PartialEq)]
pub struct ParamSpec {
    /// Dirección pública del parámetro.
    pub address: ParamAddress,
    /// Nombre visible en la interfaz.
    pub name: String,
    /// Valor mínimo.
    pub min: f32,
    /// Valor máximo.
    pub max: f32,
    /// Valor inicial.
    pub default: f32,
    /// Unidad para mostrar, por ejemplo `dB` o `ms`.
    pub unit: Option<String>,
}

impl ParamSpec {
    /// Ajusta un valor al rango del parámetro.
    pub fn clamp(&self, value: f32) -> f32 {
        value.clamp(self.min, self.max)
    }
}

/// Lo que recibe un módulo en cada bloque de audio.
pub struct ProcessContext<'a, 'b> {
    /// Canales de entrada, cada uno con `frames` muestras.
    pub inputs: &'a [&'b [f32]],
    /// Canales de salida, cada uno con `frames` muestras.
    pub outputs: &'a mut [&'b mut [f32]],
    /// Cantidad de muestras por canal en este bloque.
    pub frames: usize,
}

/// El contrato que implementa cada módulo de Qutix.
pub trait Module: Send {
    /// Descripción fija del módulo.
    fn info(&self) -> ModuleInfo;

    /// Parámetros que expone el módulo.
    fn params(&self) -> Vec<ParamSpec>;

    /// Se llama antes de procesar y cada vez que cambia la configuración de
    /// audio. Es el lugar para reservar memoria.
    fn prepare(&mut self, config: &AudioConfig);

    /// Cambia un parámetro. Devuelve `false` si la dirección no es de este
    /// módulo. Corre en el hilo de audio.
    fn set_param(&mut self, address: &ParamAddress, value: f32) -> bool;

    /// Procesa un bloque de audio. Corre en el hilo de audio.
    fn process(&mut self, ctx: &mut ProcessContext<'_, '_>);
}
