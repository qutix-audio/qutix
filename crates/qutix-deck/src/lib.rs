// SPDX-License-Identifier: GPL-3.0-or-later

//! # qutix-deck
//!
//! Interfaz de DJ de hasta 4 decks: análisis de tempo y tonalidad,
//! sincronización, cue points, loops, efectos por deck y crossfader. El audio
//! se lee desde disco con buffer, sin cargar temas enteros en memoria.
//!
//! **Estado:** esqueleto. Se implementa en la fase 3.

use qutix_core::ModuleInfo;

/// Descripción del módulo de decks.
pub const INFO: ModuleInfo = ModuleInfo {
    id: "deck",
    name: "Decks DJ",
    description: "Mezcla de hasta 4 temas sincronizados",
};
