// SPDX-License-Identifier: GPL-3.0-or-later

//! # qutix-deck
//!
//! DJ interface with up to 4 decks: tempo and key analysis, sync, cue points,
//! loops, per-deck effects and crossfader. Audio is streamed from disk with a
//! buffer, without loading whole tracks into memory.
//!
//! **Status:** skeleton. Implemented in phase 3.

use qutix_core::ModuleInfo;

/// Description of the decks module.
pub const INFO: ModuleInfo = ModuleInfo {
    id: "deck",
    name: "DJ decks",
    description: "Mix up to 4 synced tracks",
};
