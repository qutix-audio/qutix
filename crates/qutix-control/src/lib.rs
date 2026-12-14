// SPDX-License-Identifier: GPL-3.0-or-later

//! # qutix-control
//!
//! Sistema de control de Qutix: el bus de eventos y los mappings en tres capas.
//!
//! 1. **Perfil de dispositivo** (TOML): describe los controles físicos de un
//!    modelo y los mensajes MIDI o HID que mandan.
//! 2. **Mapping** (TOML): conecta controles con direcciones de parámetros, con
//!    capas de shift, curvas y soft takeover.
//! 3. **Script** (TypeScript o JavaScript sobre QuickJS): solo para lo que el
//!    mapping declarativo no resuelve.
//!
//! Teclado, controladoras MIDI y HID, GPIO y red son fuentes de control que
//! pasan por el mismo bus.
//!
//! **Estado:** esqueleto. El bus y los mappings de teclado y GPIO se
//! implementan en la fase 0.

/// Tipos de fuente de control previstos.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SourceKind {
    /// Teclado de la computadora.
    Keyboard,
    /// Controladora MIDI.
    Midi,
    /// Controladora HID.
    Hid,
    /// Controles caseros conectados a los GPIO de la Raspberry Pi.
    Gpio,
    /// Control remoto por red (OSC o WebSocket).
    Network,
    /// Script de un mapping.
    Script,
}
