// SPDX-License-Identifier: GPL-3.0-or-later

//! # qutix-studio
//!
//! Music production based on tracks and clips on a timeline: tempo, time
//! signature and metronome; recording of the clean signal with effects applied
//! separately (re-amping); non-destructive editing; MIDI tracks with virtual
//! instruments; export of tracks to the library.
//!
//! **Status:** skeleton. Implemented in phase 1.

use qutix_core::ModuleInfo;

/// Description of the Studio module.
pub const INFO: ModuleInfo = ModuleInfo {
    id: "studio",
    name: "Studio",
    description: "Music production with tracks and clips",
};
