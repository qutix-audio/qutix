// SPDX-License-Identifier: GPL-3.0-or-later

//! # qutix-ai
//!
//! Turns the voice into editable MIDI clips, always off the audio thread:
//!
//! - Beatbox to drums, with personal calibration.
//! - Humming to melody.
//! - Voice to instrument with per-note expression curves (MPE output).
//!
//! **Status:** skeleton. Implemented in phase 2.

use qutix_core::ModuleInfo;

/// Description of the AI module.
pub const INFO: ModuleInfo = ModuleInfo {
    id: "ai",
    name: "AI",
    description: "Voice and beatbox transcription to MIDI clips",
};
