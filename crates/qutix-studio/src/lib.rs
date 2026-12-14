// SPDX-License-Identifier: GPL-3.0-or-later

//! # qutix-studio
//!
//! Producción musical basada en pistas y clips sobre una línea de tiempo:
//! tempo, compás y metrónomo; grabación de la señal limpia con efectos
//! aplicados aparte (re-amping); edición no destructiva; pistas MIDI con
//! instrumentos virtuales; exportación de temas a la biblioteca.
//!
//! **Estado:** esqueleto. Se implementa en la fase 1.

use qutix_core::ModuleInfo;

/// Descripción del módulo Studio.
pub const INFO: ModuleInfo = ModuleInfo {
    id: "studio",
    name: "Studio",
    description: "Producción musical con pistas y clips",
};
