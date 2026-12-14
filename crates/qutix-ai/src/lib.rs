// SPDX-License-Identifier: GPL-3.0-or-later

//! # qutix-ai
//!
//! Convierte la voz en clips MIDI editables, siempre fuera del hilo de audio:
//!
//! - Beatbox a batería, con calibración personal.
//! - Tarareo a melodía.
//! - Voz a instrumento con curvas de expresión por nota (salida MPE).
//!
//! **Estado:** esqueleto. Se implementa en la fase 2.

use qutix_core::ModuleInfo;

/// Descripción del módulo de IA.
pub const INFO: ModuleInfo = ModuleInfo {
    id: "ai",
    name: "IA",
    description: "Transcripción de voz y beatbox a clips MIDI",
};
