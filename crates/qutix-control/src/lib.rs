// SPDX-License-Identifier: GPL-3.0-or-later

//! # qutix-control
//!
//! The Qutix control system: the event bus and three-layer mappings.
//!
//! 1. **Device profile** (TOML): describes a model's physical controls and the
//!    MIDI or HID messages they send.
//! 2. **Mapping** (TOML): connects controls to parameter addresses, with shift
//!    layers, curves and soft takeover.
//! 3. **Script** (TypeScript or JavaScript on QuickJS): only for what the
//!    declarative mapping cannot express.
//!
//! Keyboard, MIDI and HID controllers, GPIO and network are control sources
//! that go through the same bus.
//!
//! **Status:** skeleton. The bus and keyboard and GPIO mappings are
//! implemented in phase 0.

/// Planned kinds of control source.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SourceKind {
    /// Computer keyboard.
    Keyboard,
    /// MIDI controller.
    Midi,
    /// HID controller.
    Hid,
    /// Homemade controls wired to the Raspberry Pi's GPIO.
    Gpio,
    /// Remote control over the network (OSC or WebSocket).
    Network,
    /// A mapping script.
    Script,
}
